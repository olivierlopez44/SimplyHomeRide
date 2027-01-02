//! Liaison Bluetooth : recherche, connexion et reconnexion permanente de chaque capteur.
//! Chaque capteur a sa propre tâche : le cardio qui décroche ne gêne pas le home trainer.
use crate::diag::Tnp;
use crate::journal;
use crate::proto::{self, BikeData, Target};
use crate::wifi;
use btleplug::api::{Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, ValueNotification, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::{stream::BoxStream, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{interval, sleep, timeout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Trainer,
    Heart,
    /// Capteur de puissance : mesuré et comparé, jamais utilisé pour piloter l'ERG.
    Meter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Adresse Bluetooth, ou `WIFI` suivi du nom sur le réseau.
    pub id: String,
    pub name: String,
}

pub const WIFI: &str = "wifi:";

impl Device {
    pub fn wifi(&self) -> bool {
        self.id.starts_with(WIFI)
    }
    /// Le même home trainer par l'autre liaison : `AVANTI` et `ELITE AVANTI 06981 W`.
    pub fn twin(&self, o: &Device) -> bool {
        self.wifi() != o.wifi() && (self.name.contains(&o.name) || o.name.contains(&self.name))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    None,
    Searching,
    Connecting,
    Connected,
}

pub enum Event {
    Found(Role, Device),
    Link(Role, Link),
    Bike(BikeData),
    Heart(f32),
    Meter(f32),
    /// Le home trainer accepte (ou non) d'être piloté.
    Control(bool),
    Error(Option<String>),
}

pub enum Cmd {
    Select(Role, Option<Device>),
}

pub struct Handle {
    pub events: std::sync::mpsc::Receiver<Event>,
    pub cmd: mpsc::UnboundedSender<Cmd>,
    pub target: watch::Sender<Target>,
    rt: Option<tokio::runtime::Runtime>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Ne pas attendre une connexion en cours : l'interface se figerait.
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}

fn start<F, Fut>(f: F) -> Handle
where
    F: FnOnce(Sender<Event>, mpsc::UnboundedReceiver<Cmd>, watch::Receiver<Target>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime tokio");
    let (etx, events) = std::sync::mpsc::channel();
    let (cmd, crx) = mpsc::unbounded_channel();
    let (target, trx) = watch::channel(Target::Idle);
    rt.spawn(f(etx, crx, trx));
    Handle { events, cmd, target, rt: Some(rt) }
}

/// Les capteurs voulus, dans l'ordre de `ROLES`.
pub fn bluetooth(wanted: [Option<Device>; 3]) -> Handle {
    start(move |e, c, t| connect(e, c, t, wanted))
}

pub fn demo() -> Handle {
    start(simulate)
}

pub const ROLES: [Role; 3] = [Role::Trainer, Role::Heart, Role::Meter];

pub fn guess(name: &str, services: &[uuid::Uuid]) -> Option<Role> {
    if services.contains(&proto::SVC_FTMS) {
        return Some(Role::Trainer);
    }
    if services.contains(&proto::SVC_HR) {
        return Some(Role::Heart);
    }
    // Windows ne remonte pas toujours les services annoncés : on se rabat sur le nom.
    let n = name.to_ascii_uppercase();
    let any = |l: &[&str]| l.iter().any(|k| n.contains(k));
    if any(&["AVANTI", "SUITO", "DIRETO", "JUSTO", "KICKR", "TACX"]) {
        Some(Role::Trainer)
    } else if any(&["HRM", "TICKR", "POLAR", "COOSPO", "HEART", "MAGENE H"]) {
        Some(Role::Heart)
    // Après les noms : un home trainer annonce aussi ce service.
    } else if services.contains(&proto::SVC_POWER)
        || any(&["ASSIOMA", "QUARQ", "STAGES", "4IIII", "ROTOR", "SRM", "POWER2MAX", "INPEAK", "RALLY", "VECTOR"])
    {
        Some(Role::Meter)
    } else {
        None
    }
}

/// Une montre change d'adresse : son nom suffit. Pas pour un home trainer, car deux modèles identiques
/// dans la même pièce portent parfois le même nom, et on piloterait celui du voisin.
fn same(role: Role, wanted: &Device, id: &str, name: &str) -> bool {
    wanted.id == id || role != Role::Trainer && wanted.name == name
}

/// Le Wi-Fi a sa propre tâche : une panne de Bluetooth n'y touche pas.
async fn connect(
    ev: Sender<Event>,
    mut cmd: mpsc::UnboundedReceiver<Cmd>,
    target: watch::Receiver<Target>,
    wanted: [Option<Device>; 3],
) {
    let (tx, rx) = mpsc::unbounded_channel();
    let (net, chosen) = watch::channel(wanted[Role::Trainer as usize].clone());
    tokio::spawn(wifi::run(ev.clone(), chosen, target.clone()));
    tokio::spawn(manager(ev, rx, target, wanted));
    while let Some(Cmd::Select(r, d)) = cmd.recv().await {
        if r == Role::Trainer {
            let _ = net.send(d.clone());
        }
        let _ = tx.send(Cmd::Select(r, d));
    }
}

async fn manager(
    ev: Sender<Event>,
    mut cmd: mpsc::UnboundedReceiver<Cmd>,
    target: watch::Receiver<Target>,
    mut wanted: [Option<Device>; 3],
) {
    let mut tasks: [Option<JoinHandle<()>>; 3] = [None, None, None];
    loop {
        match find_adapter().await {
            Ok(a) => {
                let _ = ev.send(Event::Error(None));
                let e = search(&a, &ev, &mut cmd, &target, &mut wanted, &mut tasks).await;
                for t in tasks.iter_mut() {
                    if let Some(t) = t.take() {
                        t.abort();
                    }
                }
                let Err(e) = e else { return };
                let _ = ev.send(Event::Error(Some(format!("Bluetooth : {e}"))));
            }
            Err(e) => {
                let _ = ev.send(Event::Error(Some(e)));
            }
        }
        sleep(Duration::from_secs(3)).await;
        while let Ok(Cmd::Select(r, d)) = cmd.try_recv() {
            wanted[r as usize] = d;
        }
    }
}

pub async fn find_adapter() -> Result<Adapter, String> {
    let m = Manager::new().await.map_err(|e| format!("Bluetooth indisponible ({e})"))?;
    let l = m.adapters().await.map_err(|e| format!("Bluetooth indisponible ({e})"))?;
    l.into_iter().next().ok_or_else(|| "Aucun adaptateur Bluetooth. Est-il activé dans Windows ?".into())
}

/// Ne rend `Ok` que si l'interface a disparu ; une erreur fait repartir de zéro.
async fn search(
    adapter: &Adapter,
    ev: &Sender<Event>,
    cmd: &mut mpsc::UnboundedReceiver<Cmd>,
    target: &watch::Receiver<Target>,
    wanted: &mut [Option<Device>; 3],
    tasks: &mut [Option<JoinHandle<()>>; 3],
) -> Result<(), btleplug::Error> {
    let mut known: Vec<(Role, String)> = vec![];
    let mut scanning = false;
    let mut scan_since = Instant::now();
    let mut tick = interval(Duration::from_millis(700));
    loop {
        tokio::select! {
            c = cmd.recv() => {
                let Some(Cmd::Select(r, d)) = c else { return Ok(()) };
                if wanted[r as usize] != d {
                    if let Some(t) = tasks[r as usize].take() { t.abort(); }
                    let _ = ev.send(Event::Link(r, if d.is_some() { Link::Searching } else { Link::None }));
                    // L'ancien appareil doit être libéré, sinon il reste occupé.
                    if let Some(old) = wanted[r as usize].take() {
                        for p in adapter.peripherals().await? {
                            if p.id().to_string() == old.id { let _ = timeout(Duration::from_secs(3), p.disconnect()).await; }
                        }
                    }
                    wanted[r as usize] = d;
                }
            }
            _ = tick.tick() => {
                for t in tasks.iter_mut() {
                    if t.as_ref().is_some_and(|t| t.is_finished()) { *t = None; }
                }
                // On cherche tant qu'il manque un capteur choisi ; hors séance, aussi pour ceux
                // qui ne le sont pas encore. La recherche est relancée
                // régulièrement : sous Windows, elle finit parfois par ne plus rien voir.
                let idle = *target.borrow() == Target::Idle;
                let missing = (0..tasks.len()).any(|r| tasks[r].is_none() && wanted[r].as_ref().map_or(idle, |w| !w.wifi()));
                if scanning && (!missing || scan_since.elapsed() > Duration::from_secs(30)) {
                    let _ = adapter.stop_scan().await;
                    scanning = false;
                }
                if missing && !scanning {
                    adapter.start_scan(ScanFilter::default()).await?;
                    scanning = true;
                    scan_since = Instant::now();
                }
                if !missing { continue; }

                for p in adapter.peripherals().await? {
                    let Ok(Some(pr)) = p.properties().await else { continue };
                    let name = pr.local_name.clone().unwrap_or_default();
                    let id = p.id().to_string();
                    let Some(role) = guess(&name, &pr.services) else { continue };
                    let name = if name.is_empty() { id.clone() } else { name };
                    if !known.iter().any(|k| k.0 == role && k.1 == id) {
                        known.push((role, id.clone()));
                        let _ = ev.send(Event::Found(role, Device { id: id.clone(), name: name.clone() }));
                    }
                    let r = role as usize;
                    let hit = wanted[r].as_ref().is_some_and(|w| same(role, w, &id, &name));
                    if hit && tasks[r].is_none() {
                        let _ = ev.send(Event::Link(role, Link::Connecting));
                        tasks[r] = Some(tokio::spawn(link(p, role, ev.clone(), target.clone())));
                    }
                }
                // Certaines clés Bluetooth ne remontent presque aucune annonce : un capteur déjà choisi
                // est aussi appelé directement à son adresse.
                #[cfg(windows)]
                for role in ROLES {
                    let r = role as usize;
                    let Some(w) = wanted[r].as_ref().filter(|_| tasks[r].is_none()) else { continue };
                    let Ok(id) = w.id.parse::<btleplug::api::BDAddr>() else { continue };
                    let p = adapter.add_peripheral(&id.into()).await?;
                    tasks[r] = Some(tokio::spawn(link(p, role, ev.clone(), target.clone())));
                }
            }
        }
    }
}

async fn link(p: Peripheral, role: Role, ev: Sender<Event>, target: watch::Receiver<Target>) {
    let r = match role {
        Role::Trainer => trainer(&p, &ev, target).await,
        // Une ceinture envoie une mesure par seconde : 8 s de silence = liaison morte.
        Role::Heart => listen(&p, &ev, role, proto::C_HR, 8, |b| proto::heart_rate(b).map(Event::Heart)).await,
        // Certains capteurs de puissance se taisent en roue libre : on patiente davantage.
        Role::Meter => listen(&p, &ev, role, proto::C_POWER, 30, |b| proto::meter_power(b).map(Event::Meter)).await,
    };
    let _ = timeout(Duration::from_secs(3), p.disconnect()).await;
    if role == Role::Trainer {
        let _ = ev.send(Event::Control(false));
    }
    let _ = ev.send(Event::Link(role, Link::Searching));
    if let Err(e) = r {
        journal::error(format!("{role:?} Bluetooth : {e}"));
    }
    sleep(Duration::from_secs(1)).await;
}

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub async fn open(p: &Peripheral) -> Res<()> {
    if !p.is_connected().await? {
        timeout(Duration::from_secs(15), p.connect()).await??;
    }
    timeout(Duration::from_secs(12), p.discover_services()).await??;
    Ok(())
}

fn find(p: &Peripheral, id: uuid::Uuid) -> Option<Characteristic> {
    p.characteristics().into_iter().find(|c| c.uuid == id)
}

/// Précise ce que l'appareil propose, pour comprendre pourquoi il ne convient pas.
fn lacks(p: &Peripheral, what: &str) -> String {
    let s: Vec<_> = p.services().iter().map(|s| proto::short(&s.uuid)).collect();
    format!("{what} (services : {})", s.join(" "))
}

/// Capteur qui ne fait qu'émettre : cardio ou puissance.
async fn listen(
    p: &Peripheral,
    ev: &Sender<Event>,
    role: Role,
    id: uuid::Uuid,
    silence: u64,
    decode: fn(&[u8]) -> Option<Event>,
) -> Res<()> {
    open(p).await?;
    let c = find(p, id).ok_or_else(|| lacks(p, "mesure absente de cet appareil"))?;
    let mut data = p.notifications().await?;
    p.subscribe(&c).await?;
    let _ = ev.send(Event::Link(role, Link::Connected));
    loop {
        let n = timeout(Duration::from_secs(silence), data.next()).await?.ok_or("liaison coupée")?;
        if n.uuid == id {
            if let Some(e) = decode(&n.value) {
                let _ = ev.send(e);
            }
        }
    }
}

pub fn power_range(b: &[u8]) -> Option<(i16, i16)> {
    let [a, b, c, d, ..] = *b else { return None };
    let r = (i16::from_le_bytes([a, b]), i16::from_le_bytes([c, d]));
    (r.0 < r.1).then_some(r)
}

async fn trainer(p: &Peripheral, ev: &Sender<Event>, target: watch::Receiver<Target>) -> Res<()> {
    open(p).await?;
    let bike = find(p, proto::C_BIKE_DATA).ok_or_else(|| lacks(p, "pas de données vélo FTMS"))?;
    let ctl = find(p, proto::C_CONTROL).ok_or_else(|| lacks(p, "home trainer non pilotable en FTMS"))?;
    let data = p.notifications().await?;
    p.subscribe(&ctl).await?;
    p.subscribe(&bike).await?;
    if let Some(s) = find(p, proto::C_STATUS) {
        let _ = p.subscribe(&s).await;
    }
    let mut range = None;
    if let Some(c) = find(p, proto::C_POWER_RANGE) {
        if let Ok(Ok(b)) = timeout(Duration::from_secs(3), p.read(&c)).await {
            range = power_range(&b);
        }
    }
    drive(Pipe::Ble(p.clone(), ctl, data), range.unwrap_or((0, 2000)), ev, &target).await
}

/// Liaison ouverte avec un home trainer.
pub enum Pipe {
    Ble(Peripheral, Characteristic, BoxStream<'static, ValueNotification>),
    Net(Tnp),
}

impl Pipe {
    /// Prochaine mesure. Interruptible sans rien perdre.
    async fn next(&mut self) -> Res<(uuid::Uuid, Vec<u8>)> {
        match self {
            Pipe::Ble(_, _, data) => Ok(data.next().await.map(|n| (n.uuid, n.value)).ok_or("liaison coupée")?),
            Pipe::Net(t) => t.notification().await,
        }
    }
    /// Commande de pilotage.
    async fn write(&mut self, b: &[u8]) -> Res<()> {
        match self {
            Pipe::Ble(p, ctl, _) => Ok(timeout(Duration::from_secs(4), p.write(ctl, b, WriteType::WithResponse)).await??),
            Pipe::Net(t) => t.write(proto::C_CONTROL, b).await,
        }
    }
}

/// Pilote le home trainer jusqu'à la coupure. `range` : puissances acceptées.
pub async fn drive(mut pipe: Pipe, range: (i16, i16), ev: &Sender<Event>, target: &watch::Receiver<Target>) -> Res<()> {
    let _ = ev.send(Event::Link(Role::Trainer, Link::Connected));

    // En Wi-Fi les mesures arrivent sans cesse : inutile d'attendre autant pour passer au secours.
    let silence = Duration::from_secs(if matches!(pipe, Pipe::Net(_)) { 10 } else { 20 });
    let mut owned = false;
    let mut applied: Option<Target> = None;
    let mut last_write = Instant::now() - Duration::from_secs(10);
    let mut last_data = Instant::now();
    let mut tick = interval(Duration::from_millis(250));
    loop {
        tokio::select! {
            n = pipe.next() => {
                let (id, value) = n?;
                if id == proto::C_BIKE_DATA {
                    last_data = Instant::now();
                    let _ = ev.send(Event::Bike(proto::bike_data(&value)));
                } else if id == proto::C_CONTROL {
                    // Réponse : 0x80, commande concernée, résultat (1 = succès, 5 = contrôle non accordé)
                    if let [0x80, op, res, ..] = value[..] {
                        match (op, res) {
                            (0x00, 1) => {
                                owned = true;
                                applied = None;
                                let _ = ev.send(Event::Control(true));
                                pipe.write(&proto::START).await?;
                                last_write = Instant::now();
                            }
                            (_, 5) => { owned = false; let _ = ev.send(Event::Control(false)); }
                            (_, 1) => {}
                            _ => journal::error(format!("Home trainer : commande {op:#04x} refusée, code {res}")),
                        }
                    }
                } else if id == proto::C_STATUS && value.first() == Some(&0xFF) {
                    // Une autre appli a pris la main : on la redemande.
                    owned = false;
                    let _ = ev.send(Event::Control(false));
                }
            }
            _ = tick.tick() => {
                if last_data.elapsed() > silence { return Err("plus de données".into()); }
                let since = last_write.elapsed();
                if !owned {
                    if since > Duration::from_secs(3) {
                        pipe.write(&proto::REQUEST_CONTROL).await?;
                        last_write = Instant::now();
                    }
                } else if since > Duration::from_millis(450) {
                    let want = match *target.borrow() {
                        Target::Erg(w) => Target::Erg(w.clamp(range.0, range.1)),
                        t => t,
                    };
                    if applied != Some(want) {
                        pipe.write(&want.encode()).await?;
                        applied = Some(want);
                        last_write = Instant::now();
                    }
                }
            }
        }
    }
}

/// Home trainer et cycliste simulés, pour essayer l'appli sans monter sur le vélo.
async fn simulate(ev: Sender<Event>, mut cmd: mpsc::UnboundedReceiver<Cmd>, target: watch::Receiver<Target>) {
    for r in ROLES {
        let _ = ev.send(Event::Link(r, Link::Connected));
    }
    let _ = ev.send(Event::Control(true));
    let speed: f32 = std::env::var("SIMPLYHOMERIDE_VITESSE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let mut tick = interval(Duration::from_millis(250));
    let (mut p, mut h, mut t) = (90.0f32, 95.0f32, 0.0f32);
    loop {
        tokio::select! {
            c = cmd.recv() => if c.is_none() { return },
            _ = tick.tick() => {
                t += 0.25;
                let goal = match *target.borrow() { Target::Erg(w) => w as f32, _ => 110.0 };
                let k = (0.3 * speed).min(1.0);
                p += (goal - p) * k;
                let noise = (t * 2.3).sin() * 4.0 + (t * 5.1).sin() * 3.0 + (t * 0.7).cos() * 3.0;
                h += (82.0 + p * 0.36 - h) * (0.006 * speed).min(1.0);
                let cadence = 89.0 + (t * 0.31).sin() * 3.0 + (t * 1.7).sin() * 1.5;
                let _ = ev.send(Event::Bike(BikeData {
                    speed: Some(18.0 + p * 0.07), cadence: Some(cadence), power: Some((p + noise).max(0.0)), hr: None,
                }));
                let _ = ev.send(Event::Meter((p * 1.03 + noise * 0.5).max(0.0)));
                if (t * 4.0) as u32 % 4 == 0 { let _ = ev.send(Event::Heart(h.round())); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pas_le_home_trainer_du_voisin() {
        let mine = Device { id: "AA:01".into(), name: "AVANTI".into() };
        assert!(same(Role::Trainer, &mine, "AA:01", "AVANTI"));
        assert!(!same(Role::Trainer, &mine, "AA:02", "AVANTI"));
        assert!(same(Role::Heart, &mine, "AA:02", "AVANTI"));
    }
}
