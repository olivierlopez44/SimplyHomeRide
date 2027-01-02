//! Diagnostic : écoute de tous les appareils de sport à portée (Bluetooth, Wi-Fi, clé ANT+).
//! Les appareils qui ne sont pas de sport sont ignorés. Rien n'est piloté ; on ne se connecte
//! à un appareil que pour lire ses valeurs, à la demande.
use crate::app::Reading;
use crate::ble::{self, Device, Res, Role};
use crate::proto::{self, u16id, BikeData};
use btleplug::api::{Central, CentralEvent, CentralState, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Peripheral};
use futures::{future::join_all, FutureExt, StreamExt};
use nusb::transfer::{Bulk, In, Out};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Radio {
    Ble,
    Net,
    Ant,
}

/// De quoi lire les valeurs. L'ANT+ les diffuse à tous : rien à ouvrir.
#[derive(Debug, Clone)]
pub enum Source {
    Ble(Peripheral),
    Net(SocketAddr),
    Ant,
}

#[derive(Debug)]
pub struct Seen {
    pub radio: Radio,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub info: String,
    pub at: Instant,
    pub source: Source,
}

/// Dernières valeurs reçues ; chacune s'efface après quelques secondes de silence.
#[derive(Debug, Default)]
struct Values {
    power: Reading,
    cadence: Reading,
    speed: Reading,
    hr: Reading,
}

#[derive(Debug)]
pub struct Entry {
    pub seen: Seen,
    /// Pourquoi la lecture s'est arrêtée.
    pub error: Option<String>,
    values: Values,
    task: Option<JoinHandle<()>>,
}

impl Entry {
    pub fn reading(&self) -> bool {
        self.task.is_some()
    }
    pub fn values(&self) -> BikeData {
        let v = &self.values;
        BikeData { speed: v.speed.get(), cadence: v.cadence.get(), power: v.power.get(), hr: v.hr.get() }
    }
}

enum Event {
    /// Écoute en cours, ou raison pour laquelle elle est impossible.
    State(Radio, Result<(), String>),
    Seen(Seen),
    /// Appareil Bluetooth non reconnu : identifiant, puis nom et services.
    Other(String, String),
    Values(Radio, String, BikeData),
    Failed(Radio, String, String),
}

pub struct Diag {
    /// Une entrée par `Radio` ; `None` tant que l'écoute n'a pas commencé.
    pub states: [Option<Result<(), String>>; 3],
    pub seen: Vec<Entry>,
    /// Appareils Bluetooth ignorés, pour le fichier de diagnostic : un home trainer peut s'y cacher.
    pub others: BTreeMap<String, String>,
    events: Receiver<Event>,
    tx: Sender<Event>,
    rt: Option<tokio::runtime::Runtime>,
}

impl Drop for Diag {
    fn drop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}

impl Diag {
    pub fn start() -> Self {
        Self::listen(true)
    }

    /// Clé ANT+ seule, en secours pendant les séances.
    pub fn ant() -> Self {
        Self::listen(false)
    }

    fn listen(all: bool) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("runtime tokio");
        let (tx, events) = std::sync::mpsc::channel();
        if all {
            rt.spawn(forever(Radio::Ble, tx.clone(), bluetooth));
            rt.spawn(forever(Radio::Net, tx.clone(), network));
        }
        rt.spawn(forever(Radio::Ant, tx.clone(), ant));
        Diag { states: [None, None, None], seen: vec![], others: BTreeMap::new(), events, tx, rt: Some(rt) }
    }

    pub fn poll(&mut self) {
        while let Ok(e) = self.events.try_recv() {
            match e {
                Event::State(r, s) => self.states[r as usize] = Some(s),
                Event::Seen(s) => match self.find(s.radio, &s.id) {
                    Some(old) => old.seen = s,
                    None => self.seen.push(Entry { seen: s, error: None, values: Values::default(), task: None }),
                },
                Event::Other(id, what) => {
                    self.others.insert(id, what);
                }
                Event::Values(r, id, b) => {
                    if let Some(e) = self.find(r, &id) {
                        e.seen.at = Instant::now();
                        let v = &mut e.values;
                        for (to, new) in
                            [(&mut v.power, b.power), (&mut v.cadence, b.cadence), (&mut v.speed, b.speed), (&mut v.hr, b.hr)]
                        {
                            if let Some(x) = new {
                                to.set(x);
                            }
                        }
                    }
                }
                Event::Failed(r, id, why) => {
                    if let Some(e) = self.find(r, &id) {
                        e.task = None;
                        e.error = Some(why);
                    }
                }
            }
        }
    }

    /// Dernières valeurs ANT+ d'un de ces appareils, reconnu au numéro inscrit dans son nom.
    pub fn ant_backup(&self, role: Role, devices: &[&Device]) -> Option<BikeData> {
        let kind = match role {
            Role::Trainer => ANT_TRAINER,
            Role::Heart => ANT_HEART,
            Role::Meter => ANT_POWER,
        };
        let e = self.seen.iter().find(|e| {
            let n = e.seen.id.strip_prefix(kind).and_then(|n| n.trim().parse().ok());
            e.seen.radio == Radio::Ant && n.is_some_and(|n| devices.iter().any(|d| has_number(&d.name, n)))
        })?;
        Some(e.values()).filter(|v| *v != BikeData::default())
    }

    fn find(&mut self, r: Radio, id: &str) -> Option<&mut Entry> {
        self.seen.iter_mut().find(|e| e.seen.radio == r && e.seen.id == id)
    }

    /// Commence à lire les valeurs d'un appareil, ou le libère.
    pub fn toggle(&mut self, r: Radio, id: &str) {
        let (tx, rt) = (self.tx.clone(), self.rt.as_ref().map(|rt| rt.handle().clone()));
        let (Some(e), Some(rt)) = (self.find(r, id), rt) else { return };
        e.error = None;
        if let Some(t) = e.task.take() {
            t.abort();
            e.values = Values::default();
            return;
        }
        let (source, id) = (e.seen.source.clone(), id.to_string());
        e.task = Some(rt.spawn(async move {
            let send = |b| {
                let _ = tx.send(Event::Values(r, id.clone(), b));
            };
            let end = match source {
                Source::Ble(p) => read_ble(p, send).await,
                Source::Net(a) => read_net(a, send).await,
                Source::Ant => Ok(()),
            };
            if let Err(e) = end {
                let _ = tx.send(Event::Failed(r, id.clone(), e.to_string()));
            }
        }));
    }
}

/// Relance l'écoute sans fin : une clé branchée ou un Bluetooth rallumé est repris tout seul.
async fn forever<F, Fut>(radio: Radio, ev: Sender<Event>, listen: F)
where
    F: Fn(Sender<Event>) -> Fut,
    Fut: std::future::Future<Output = Res<()>>,
{
    loop {
        if let Err(e) = listen(ev.clone()).await {
            let _ = ev.send(Event::State(radio, Err(e.to_string())));
            sleep(Duration::from_secs(2)).await;
        }
    }
}

/// Écoute simulée, pour les images du manuel.
#[cfg(test)]
impl Diag {
    pub fn fake<const N: usize>(list: [(Radio, &str, &str, &str, BikeData); N]) -> Self {
        let (tx, events) = std::sync::mpsc::channel();
        let mut d = Diag { states: [Some(Ok(())), Some(Ok(())), Some(Ok(()))], seen: vec![], others: BTreeMap::new(), events, tx, rt: None };
        for (radio, name, kind, info, v) in list {
            let seen = Seen { radio, id: name.into(), name: name.into(), kind: kind.into(), info: info.into(), at: Instant::now(), source: Source::Ant };
            d.tx.send(Event::Seen(seen)).unwrap();
            d.tx.send(Event::Values(radio, name.into(), v)).unwrap();
        }
        d.poll();
        d
    }
}

// ---------- Valeurs ----------

const C_CSC: Uuid = u16id(0x2A5B);
const C_RSC: Uuid = u16id(0x2A53);
/// Les mesures lisibles, en Bluetooth comme en Wi-Fi.
const MEASURES: [Uuid; 5] = [proto::C_BIKE_DATA, proto::C_POWER, proto::C_HR, C_CSC, C_RSC];

/// Derniers compteurs de tours (tours, instant en 1/1024 s) : la vitesse vient de leur écart.
#[derive(Default)]
struct Counters {
    wheel: Option<(u16, u16)>,
    crank: Option<(u16, u16)>,
}

fn per_min(last: &mut Option<(u16, u16)>, revs: u16, at: u16) -> Option<f32> {
    let (r, t) = last.replace((revs, at))?;
    let dt = at.wrapping_sub(t);
    (dt > 0).then(|| revs.wrapping_sub(r) as f32 * 61440.0 / dt as f32)
}

/// km/h, pour une roue de 700 × 25 (2,105 m).
fn wheel_speed(rpm: f32) -> f32 {
    rpm * 2.105 * 0.06
}

fn le16(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn measure(id: Uuid, b: &[u8], c: &mut Counters) -> BikeData {
    let mut d = BikeData::default();
    match id {
        proto::C_BIKE_DATA => return proto::bike_data(b),
        proto::C_HR => d.hr = proto::heart_rate(b),
        proto::C_POWER => {
            d.power = proto::meter_power(b);
            let f = le16(b, 0).unwrap_or(0);
            // champs facultatifs avant les tours de manivelle : équilibre, couple, tours de roue
            let i = 4 + [(0, 1), (2, 2), (4, 6)].iter().filter(|x| f & (1 << x.0) != 0).map(|x| x.1).sum::<usize>();
            if f & (1 << 5) != 0 {
                d.cadence = le16(b, i).zip(le16(b, i + 2)).and_then(|(r, t)| per_min(&mut c.crank, r, t));
            }
        }
        C_CSC => {
            let f = b.first().copied().unwrap_or(0);
            if f & 1 != 0 {
                d.speed = le16(b, 1).zip(le16(b, 5)).and_then(|(r, t)| per_min(&mut c.wheel, r, t)).map(wheel_speed);
            }
            if f & 2 != 0 {
                let i = if f & 1 != 0 { 7 } else { 1 };
                d.cadence = le16(b, i).zip(le16(b, i + 2)).and_then(|(r, t)| per_min(&mut c.crank, r, t));
            }
        }
        C_RSC => d.speed = le16(b, 1).map(|v| v as f32 / 256.0 * 3.6),
        _ => {}
    }
    d
}

/// Libère l'appareil dans tous les cas, y compris quand la lecture est interrompue.
struct Release(Peripheral);
impl Drop for Release {
    fn drop(&mut self) {
        let _ = self.0.disconnect().now_or_never();
    }
}

async fn read_ble(p: Peripheral, send: impl Fn(BikeData)) -> Res<()> {
    let p = Release(p);
    ble::open(&p.0).await?;
    let mut data = p.0.notifications().await?;
    let mut any = false;
    for c in p.0.characteristics().iter().filter(|c| MEASURES.contains(&c.uuid)) {
        any |= p.0.subscribe(c).await.is_ok();
    }
    if !any {
        return Err("Aucune valeur lisible sur cet appareil".into());
    }
    let mut counters = Counters::default();
    loop {
        let n = timeout(Duration::from_secs(30), data.next()).await.map_err(|_| "Plus de mesures")?.ok_or("Liaison coupée")?;
        send(measure(n.uuid, &n.value, &mut counters));
    }
}

/// Dialogue « Direct Connect » : les services Bluetooth du home trainer, transportés en TCP.
pub struct Tnp {
    tcp: TcpStream,
    seq: u8,
    /// Reçu, pas encore découpé en messages.
    buf: Vec<u8>,
    /// Mesures arrivées pendant l'attente d'une réponse.
    waiting: VecDeque<(Uuid, Vec<u8>)>,
}

const TNP_SERVICES: u8 = 1;
const TNP_CHARACTERISTICS: u8 = 2;
const TNP_READ: u8 = 3;
const TNP_WRITE: u8 = 4;
const TNP_ENABLE: u8 = 5;
const TNP_NOTIFICATION: u8 = 6;

impl Tnp {
    /// Se connecte et donne les mesures et commandes disponibles.
    pub async fn open(to: SocketAddr) -> Res<(Self, Vec<Uuid>)> {
        let tcp = timeout(Duration::from_secs(5), TcpStream::connect(to)).await.map_err(|_| "Connexion impossible")??;
        tcp.set_nodelay(true)?;
        let mut t = Tnp { tcp, seq: 0, buf: vec![], waiting: VecDeque::new() };
        let mut has = vec![];
        for s in t.ask(TNP_SERVICES, &[]).await?.unwrap_or_default().chunks_exact(16) {
            let list = t.ask(TNP_CHARACTERISTICS, s).await?.unwrap_or_default();
            // service, puis (mesure, propriétés) × n
            for c in list.get(16..).unwrap_or_default().chunks_exact(17) {
                has.push(Uuid::from_slice(&c[..16])?);
            }
        }
        Ok((t, has))
    }

    /// Prochain message : (type, numéro, résultat, données). Interruptible sans rien perdre.
    async fn next(&mut self) -> Res<(u8, u8, u8, Vec<u8>)> {
        loop {
            if let [_, kind, seq, code, hi, lo, rest @ ..] = &self.buf[..] {
                let n = u16::from_be_bytes([*hi, *lo]) as usize;
                if let Some(data) = rest.get(..n) {
                    let m = (*kind, *seq, *code, data.to_vec());
                    self.buf.drain(..6 + n);
                    return Ok(m);
                }
            }
            if self.tcp.read_buf(&mut self.buf).await? == 0 {
                return Err("Liaison coupée".into());
            }
        }
    }

    /// Prochaine mesure. Interruptible sans rien perdre.
    pub async fn notification(&mut self) -> Res<(Uuid, Vec<u8>)> {
        loop {
            if let Some(n) = self.waiting.pop_front() {
                return Ok(n);
            }
            let m = self.next().await?;
            self.keep(m)?;
        }
    }

    fn keep(&mut self, (kind, _, _, data): (u8, u8, u8, Vec<u8>)) -> Res<()> {
        if let (TNP_NOTIFICATION, Some((id, value))) = (kind, data.split_at_checked(16)) {
            self.waiting.push_back((Uuid::from_slice(id)?, value.to_vec()));
        }
        Ok(())
    }

    /// Envoie une demande et attend sa réponse ; `None` si elle est refusée.
    async fn ask(&mut self, kind: u8, data: &[u8]) -> Res<Option<Vec<u8>>> {
        self.seq = self.seq.wrapping_add(1);
        let mut m = vec![1, kind, self.seq, 0, 0, data.len() as u8];
        m.extend(data);
        self.tcp.write_all(&m).await?;
        let seq = self.seq;
        timeout(Duration::from_secs(5), async {
            loop {
                let m = self.next().await?;
                if (m.0, m.1) == (kind, seq) {
                    return Ok((m.2 == 0).then_some(m.3));
                }
                self.keep(m)?;
            }
        })
        .await
        .map_err(|_| "Le home trainer ne répond pas")?
    }

    /// Demande à recevoir une mesure ; `false` si c'est refusé.
    pub async fn enable(&mut self, id: Uuid) -> Res<bool> {
        Ok(self.ask(TNP_ENABLE, &[id.as_bytes(), &[1][..]].concat()).await?.is_some())
    }

    pub async fn read(&mut self, id: Uuid) -> Res<Option<Vec<u8>>> {
        Ok(self.ask(TNP_READ, id.as_bytes()).await?.and_then(|d| d.get(16..).map(<[u8]>::to_vec)))
    }

    pub async fn write(&mut self, id: Uuid, value: &[u8]) -> Res<()> {
        self.ask(TNP_WRITE, &[id.as_bytes(), value].concat()).await?.ok_or("commande refusée")?;
        Ok(())
    }
}

async fn read_net(to: SocketAddr, send: impl Fn(BikeData)) -> Res<()> {
    let (mut t, has) = Tnp::open(to).await?;
    let mut any = false;
    for id in has.into_iter().filter(|id| MEASURES.contains(id)) {
        any |= t.enable(id).await?;
    }
    if !any {
        return Err("Aucune valeur lisible sur cet appareil".into());
    }
    let mut counters = Counters::default();
    loop {
        let (id, value) = timeout(Duration::from_secs(30), t.notification()).await.map_err(|_| "Plus de mesures")??;
        send(measure(id, &value, &mut counters));
    }
}

// ---------- Bluetooth ----------

/// Tacx FE-C sur Bluetooth, antérieur à FTMS.
const SVC_TACX: Uuid = Uuid::from_u128(0x6E40FEC1_B5A3_F393_E0A9_E50E24DCCA9E);

const SPORT: [(Uuid, &str); 6] = [
    (proto::SVC_FTMS, "Home trainer (FTMS)"),
    (SVC_TACX, "Home trainer (Tacx, non pilotable ici)"),
    (proto::SVC_POWER, "Puissance"),
    (proto::SVC_HR, "Cardio"),
    (u16id(0x1816), "Vitesse / cadence"),
    (u16id(0x1814), "Course à pied"),
];

fn kinds(services: &[Uuid]) -> String {
    SPORT.iter().filter(|k| services.contains(&k.0)).map(|k| k.1).collect::<Vec<_>>().join(", ")
}

/// Type d'un appareil Bluetooth, ou `None` si ce n'est pas du sport.
fn ble_kind(name: &str, services: &[Uuid]) -> Option<String> {
    let k = kinds(services);
    if !k.is_empty() {
        return Some(k);
    }
    ble::guess(name, services).map(|r| {
        match r {
            Role::Trainer => "Home trainer (d’après son nom)",
            Role::Heart => "Cardio (d’après son nom)",
            Role::Meter => "Puissance (d’après son nom)",
        }
        .into()
    })
}

/// Sans arrêt explicite, Windows garde la recherche active une fois l'écran fermé.
struct StopScan<'a>(&'a Adapter);
impl Drop for StopScan<'_> {
    fn drop(&mut self) {
        let _ = self.0.stop_scan().now_or_never();
    }
}

async fn bluetooth(ev: Sender<Event>) -> Res<()> {
    let adapter = ble::find_adapter().await?;
    let mut events = adapter.events().await?;
    loop {
        adapter.start_scan(ScanFilter::default()).await?;
        let _stop = StopScan(&adapter);
        let _ = ev.send(Event::State(Radio::Ble, Ok(())));
        // Relancée régulièrement : sous Windows, la recherche finit parfois par ne plus rien voir.
        let since = Instant::now();
        while let Some(left) = Duration::from_secs(30).checked_sub(since.elapsed()) {
            let id = match timeout(left, events.next()).await {
                Err(_) => break,
                Ok(None) => return Err("recherche Bluetooth interrompue".into()),
                Ok(Some(CentralEvent::StateUpdate(CentralState::PoweredOff))) => return Err("Bluetooth éteint".into()),
                Ok(Some(CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id))) => id,
                _ => continue,
            };
            let Ok(p) = adapter.peripheral(&id).await else { continue };
            let Ok(Some(pr)) = p.properties().await else { continue };
            let name = pr.local_name.unwrap_or_default();
            let id = id.to_string();
            let Some(kind) = ble_kind(&name, &pr.services) else {
                if !name.is_empty() {
                    let services: Vec<_> = pr.services.iter().map(proto::short).collect();
                    let _ = ev.send(Event::Other(id, format!("{name} | {}", services.join(" "))));
                }
                continue;
            };
            let _ = ev.send(Event::Seen(Seen {
                radio: Radio::Ble,
                name: if name.is_empty() { id.clone() } else { name },
                id,
                kind,
                info: pr.rssi.map_or(String::new(), signal),
                at: Instant::now(),
                source: Source::Ble(p),
            }));
        }
    }
}

fn signal(dbm: i16) -> String {
    let s = match dbm {
        -65.. => "fort",
        -80.. => "correct",
        _ => "faible",
    };
    format!("signal {s} ({dbm} dBm)")
}

// ---------- Wi-Fi ----------

/// « Direct Connect » : le service mDNS commun aux home trainers Wi-Fi et Ethernet.
const TNP: &str = "_wahoo-fitness-tnp";

fn question(service: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for l in [service, "_tcp", "local"] {
        q.push(l.len() as u8);
        q.extend(l.as_bytes());
    }
    // PTR, classe IN, réponse directe souhaitée
    q.extend([0, 0, 12, 0x80, 1]);
    q
}

async fn network(ev: Sender<Event>) -> Res<()> {
    discover(|Found { name, services, .. }, at| {
        let k = kinds(&services);
        let _ = ev.send(Event::Seen(Seen {
            radio: Radio::Net,
            id: format!("{}{name}", ble::WIFI),
            name,
            kind: if k.is_empty() { "Home trainer (Direct Connect)".into() } else { k },
            info: at.ip().to_string(),
            at: Instant::now(),
            source: Source::Net(at),
        }));
    })
    .await?;
    let _ = ev.send(Event::State(Radio::Net, Ok(())));
    Ok(())
}

/// Une question sur chaque carte réseau, puis trois secondes d'écoute. Partir d'un port
/// quelconque fait répondre en direct : pas de règle de pare-feu à ajouter.
pub async fn discover(found: impl Fn(Found, SocketAddr)) -> Res<()> {
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "0.0.0.0".into());
    let ips: Vec<_> = tokio::net::lookup_host((host, 0)).await?.filter(|a| a.is_ipv4()).collect();
    let asked = join_all(ips.into_iter().map(|ip| ask(ip, &found))).await;
    if !asked.contains(&true) {
        return Err("Aucun réseau disponible".into());
    }
    Ok(())
}

async fn ask(ip: SocketAddr, found: &impl Fn(Found, SocketAddr)) -> bool {
    let Ok(s) = UdpSocket::bind(ip).await else { return false };
    if s.send_to(&question(TNP), ("224.0.0.251", 5353)).await.is_err() {
        return false;
    }
    let since = Instant::now();
    let mut buf = [0u8; 9000];
    while let Some(left) = Duration::from_secs(3).checked_sub(since.elapsed()) {
        let Ok(Ok((n, from))) = timeout(left, s.recv_from(&mut buf)).await else { break };
        for f in answers(&buf[..n], TNP) {
            let at = SocketAddr::new(from.ip(), f.port);
            found(f, at);
        }
    }
    // Garde le rythme si l'écoute s'est arrêtée sur une erreur.
    sleep(Duration::from_secs(3).saturating_sub(since.elapsed())).await;
    true
}

/// Nom DNS commençant en `i`, et position de ce qui le suit.
fn dns_name(b: &[u8], mut i: usize) -> Option<(Vec<String>, usize)> {
    let (mut labels, mut after) = (vec![], None);
    // Borné : des renvois peuvent tourner en rond.
    for _ in 0..64 {
        let n = *b.get(i)? as usize;
        match n {
            0 => return Some((labels, after.unwrap_or(i + 1))),
            1..=63 => {
                labels.push(String::from_utf8_lossy(b.get(i + 1..i + 1 + n)?).into_owned());
                i += n + 1;
            }
            0xC0.. => {
                after.get_or_insert(i + 2);
                i = (n & 0x3F) << 8 | *b.get(i + 1)? as usize;
            }
            _ => return None,
        }
    }
    None
}

/// Un appareil annoncé, avec ses services Bluetooth équivalents et son port TCP.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub services: Vec<Uuid>,
    port: u16,
}

/// Appareils annoncés dans une réponse mDNS.
fn answers(b: &[u8], service: &str) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let mut ports: Vec<(String, u16)> = vec![];
    let mut texts: Vec<(String, Vec<Uuid>)> = vec![];
    let _ = (|| -> Option<()> {
        let short = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]));
        let records = (6..12).step_by(2).filter_map(short).map(usize::from).sum::<usize>();
        let mut i = 12;
        for _ in 0..short(4)? {
            i = dns_name(b, i)?.1 + 4;
        }
        for _ in 0..records {
            let (name, at) = dns_name(b, i)?;
            let data = at + 10;
            i = data + short(at + 8)? as usize;
            let is = |l: Option<&String>| l.is_some_and(|l| l.eq_ignore_ascii_case(service));
            match short(at)? {
                12 if is(name.first()) => {
                    let who = dns_name(b, data)?.0.into_iter().next()?;
                    if !out.iter().any(|o| o.name == who) {
                        // 36866 : port habituel, si la réponse ne le précise pas
                        out.push(Found { name: who, services: vec![], port: 36866 });
                    }
                }
                33 if is(name.get(1)) => ports.push((name[0].clone(), short(data + 4)?)),
                16 if is(name.get(1)) => {
                    let mut t = b.get(data..i)?;
                    while let Some((n, rest)) = t.split_first() {
                        let (one, next) = rest.split_at_checked(*n as usize)?;
                        t = next;
                        if let Some(l) = String::from_utf8_lossy(one).strip_prefix("ble-service-uuids=") {
                            let ids = l.split(',').filter_map(|u| u16::from_str_radix(u.trim().trim_start_matches("0x"), 16).ok());
                            texts.push((name[0].clone(), ids.map(u16id).collect()));
                        }
                    }
                }
                _ => {}
            }
        }
        Some(())
    })();
    for f in &mut out {
        if let Some(t) = texts.iter().find(|t| t.0 == f.name) {
            f.services = t.1.clone();
        }
        if let Some(p) = ports.iter().find(|p| p.0 == f.name) {
            f.port = p.1;
        }
    }
    out
}

// ---------- ANT+ ----------

/// Clé de réseau ANT+, celle de tous les récepteurs ANT+.
const ANT_KEY: [u8; 8] = [0xB9, 0xA5, 0x21, 0xFB, 0xBD, 0x72, 0xC3, 0x45];

const ANT_POWER: &str = "Puissance";
const ANT_TRAINER: &str = "Home trainer (FE-C)";
const ANT_HEART: &str = "Cardio";

/// `HRMPro+:728517`, `ASSIOMA64189U`, `ELITE AVANTI 06981 W` : le numéro ANT+ est dans le nom.
fn has_number(name: &str, n: u32) -> bool {
    name.split(|c: char| !c.is_ascii_digit()).any(|d| d.parse() == Ok(n))
}

/// Attente après une commande : la remise à zéro est plus longue.
pub fn ant_pause(frame: &[u8]) -> Duration {
    Duration::from_millis(if frame[2] == 0x4A { 600 } else { 30 })
}

fn ant_frame(id: u8, data: &[u8]) -> Vec<u8> {
    let mut f = vec![0xA4, data.len() as u8, id];
    f.extend(data);
    f.push(f.iter().fold(0, |a, x| a ^ x));
    f
}

/// Extrait la prochaine trame complète et valide : (type, données).
fn ant_next(buf: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    loop {
        let start = buf.iter().position(|x| *x == 0xA4).unwrap_or(buf.len());
        buf.drain(..start);
        let len = *buf.get(1)? as usize + 4;
        if buf.len() < len {
            return None;
        }
        if buf[..len].iter().fold(0, |a, x| a ^ x) == 0 {
            let f: Vec<u8> = buf.drain(..len).collect();
            return Some((f[2], f[3..len - 1].to_vec()));
        }
        // Faux début de trame : on reprend à l'octet suivant.
        buf.drain(..1);
    }
}

/// Numéro et type de l'émetteur, joints à chaque mesure par les messages étendus.
fn ant_device(id: u8, d: &[u8]) -> Option<(u32, u8, &'static str)> {
    let [_, _, _, _, _, _, _, _, _, flag, lo, hi, kind, trans, ..] = *d else { return None };
    if !matches!(id, 0x4E | 0x4F) || flag & 0x80 == 0 {
        return None;
    }
    // le bit 7 du type signale seulement un appairage en cours
    let kind = kind & 0x7F;
    let label = match kind {
        11 => ANT_POWER,
        17 => ANT_TRAINER,
        120 => ANT_HEART,
        121 => "Vitesse et cadence",
        122 => "Cadence",
        123 => "Vitesse",
        124 => "Course à pied",
        16 => "Télécommande",
        34 => "Dérailleur électronique",
        35 => "Éclairage vélo",
        40 => "Radar vélo",
        127 => "Température corporelle",
        _ => "Autre capteur ANT+",
    };
    Some((u32::from(trans >> 4) << 16 | u32::from(hi) << 8 | u32::from(lo), kind, label))
}

/// Valeurs d'une page ANT+ de 8 octets, selon le type de capteur.
fn ant_values(kind: u8, p: &[u8], c: &mut Counters) -> BikeData {
    let mut d = BikeData::default();
    let Some(p) = p.first_chunk::<8>() else { return d };
    let at = |i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
    // 0xFF : cadence non mesurée
    let cadence = |v: u8| (v != 0xFF).then_some(v as f32);
    match (kind, p[0]) {
        (11, 0x10) => (d.power, d.cadence) = (Some(at(6) as f32), cadence(p[3])),
        (17, 0x19) => {
            let w = at(5) & 0x0FFF;
            (d.power, d.cadence) = ((w != 0x0FFF).then_some(w as f32), cadence(p[2]));
        }
        (17, 0x10) => d.speed = (at(4) != 0xFFFF).then(|| at(4) as f32 * 0.0036),
        (120, _) => d.hr = (p[7] > 0).then_some(p[7] as f32),
        (121, _) => {
            d.cadence = per_min(&mut c.crank, at(2), at(0));
            d.speed = per_min(&mut c.wheel, at(6), at(4)).map(wheel_speed);
        }
        (122, _) => d.cadence = per_min(&mut c.crank, at(6), at(4)),
        (123, _) => d.speed = per_min(&mut c.wheel, at(6), at(4)).map(wheel_speed),
        _ => {}
    }
    d
}

async fn ant(ev: Sender<Event>) -> Res<()> {
    let key = nusb::list_devices()
        .await?
        .find(|d| d.vendor_id() == 0x0FCF && matches!(d.product_id(), 0x1008 | 0x1009))
        .ok_or("Aucune clé USB ANT+ branchée")?;
    let network = [&[0], &ANT_KEY[..]].concat();
    let setup: [(u8, &[u8]); 7] = [
        (0x4A, &[0]),             // remise à zéro
        (0x46, &network),         // clé du réseau 0
        (0x42, &[0, 0, 0]),       // canal 0, en réception, réseau 0
        (0x51, &[0, 0, 0, 0, 0]), // tous numéros, tous types
        (0x45, &[0, 57]),         // 2457 MHz
        (0x66, &[0, 1]),          // messages étendus
        (0x5B, &[0]),             // écoute permanente
    ];
    let setup = setup.map(|(id, data)| ant_frame(id, data));
    let mut input = AntInput::default();
    #[cfg(windows)]
    if key.driver().is_some_and(|d| d.eq_ignore_ascii_case("libusb0")) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reading = tokio::task::spawn_blocking(move || crate::libusb0::listen(&setup, tx));
        let mut ok = false;
        while let Some(b) = rx.recv().await {
            if !std::mem::replace(&mut ok, true) {
                let _ = ev.send(Event::State(Radio::Ant, Ok(())));
            }
            input.read(&b, &ev)?;
        }
        return reading.await?.map_err(|e| format!("Clé ANT+ : {e}").into());
    }
    let busy = |e: nusb::Error| {
        format!("Clé ANT+ vue mais inaccessible : ferme Zwift et Garmin Express. Sinon, son pilote n’est pas WinUSB. ({e})")
    };
    let usb = key.open().await.map_err(busy)?;
    let iface = usb.claim_interface(0).await.map_err(busy)?;
    let mut tx = iface.endpoint::<Bulk, Out>(0x01)?;
    let mut rx = iface.endpoint::<Bulk, In>(0x81)?;
    for _ in 0..4 {
        rx.submit(rx.allocate(rx.max_packet_size()));
    }
    for f in setup {
        let pause = ant_pause(&f);
        tx.submit(f.into());
        timeout(Duration::from_secs(1), tx.next_complete()).await?.into_result()?;
        sleep(pause).await;
    }
    let _ = ev.send(Event::State(Radio::Ant, Ok(())));
    loop {
        let c = rx.next_complete().await;
        c.status?;
        input.read(&c.buffer[..c.actual_len], &ev)?;
        rx.submit(rx.allocate(rx.max_packet_size()));
    }
}

/// Ce que la clé a reçu, remis en trames puis en valeurs.
#[derive(Default)]
struct AntInput {
    buf: Vec<u8>,
    counters: HashMap<(u8, u32), Counters>,
}

impl AntInput {
    fn read(&mut self, bytes: &[u8], ev: &Sender<Event>) -> Res<()> {
        self.buf.extend_from_slice(bytes);
        while let Some((id, d)) = ant_next(&mut self.buf) {
            // Réponse à une commande : canal, commande, résultat (0 = succès)
            if let (0x40, [_, cmd @ 0x42..=0x66, err @ 1..=255, ..]) = (id, &d[..]) {
                return Err(format!("La clé ANT+ refuse la commande {cmd:#04x} (erreur {err})").into());
            }
            if let Some((n, kind, label)) = ant_device(id, &d) {
                let id = format!("{label} {n}");
                let _ = ev.send(Event::Seen(Seen {
                    radio: Radio::Ant,
                    id: id.clone(),
                    name: format!("N° {n}"),
                    kind: label.into(),
                    info: String::new(),
                    at: Instant::now(),
                    source: Source::Ant,
                }));
                let v = ant_values(kind, &d[1..], self.counters.entry((kind, n)).or_default());
                let _ = ev.send(Event::Values(Radio::Ant, id, v));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_le_sport_est_garde() {
        assert_eq!(ble_kind("JBL Flip", &[u16id(0x180F)]), None);
        assert_eq!(ble_kind("", &[]), None);
        assert_eq!(ble_kind("X", &[proto::SVC_POWER, proto::SVC_FTMS]).unwrap(), "Home trainer (FTMS), Puissance");
        assert!(ble_kind("KICKR 1234", &[]).unwrap().starts_with("Home trainer"));
        assert_eq!(ble::guess("KICKR 1234", &[proto::SVC_POWER]), Some(Role::Trainer));
        assert_eq!(ble::guess("X", &[proto::SVC_POWER]), Some(Role::Meter));
    }

    #[test]
    fn reponse_mdns() {
        let mut p = question(TNP);
        (p[7], p[11]) = (1, 2);
        // PTR : nom renvoyé vers la question (12), valeur « KICKR 1 » + renvoi
        p.extend([0xC0, 12, 0, 12, 0, 1, 0, 0, 0, 9, 0, 10, 7]);
        let who = p.len() - 1;
        p.extend(b"KICKR 1");
        p.extend([0xC0, 12]);
        // TXT rattaché au même appareil
        let txt = b"ble-service-uuids=0x1826,0x1818";
        p.extend([0xC0, who as u8, 0, 16, 0, 1, 0, 0, 0, 9, 0, txt.len() as u8 + 1, txt.len() as u8]);
        p.extend(txt);
        // SRV : priorité, poids, port 4660, cible vide
        p.extend([0xC0, who as u8, 0, 33, 0, 1, 0, 0, 0, 9, 0, 7, 0, 0, 0, 0, 0x12, 0x34, 0]);
        let services = vec![proto::SVC_FTMS, proto::SVC_POWER];
        assert_eq!(answers(&p, TNP), vec![Found { name: "KICKR 1".into(), services, port: 0x1234 }]);
        assert_eq!(answers(&p, "_ipp"), vec![]);
        // tronquée n'importe où, ou renvoi circulaire : pas de panique
        for n in 0..p.len() {
            answers(&p[..n], TNP);
        }
        assert_eq!(dns_name(&[0xC0, 0], 0), None);
    }

    #[test]
    fn trames_ant() {
        assert_eq!(ant_frame(0x4A, &[0]), [0xA4, 1, 0x4A, 0, 0xEF]);
        let data = [0, 1, 2, 3, 4, 5, 6, 7, 8, 0x80, 0x39, 0x30, 11 | 0x80, 0x15];
        // parasite, faux début, puis une trame reçue en deux morceaux
        let mut buf = vec![7, 0xA4, 1, 9, 9, 9];
        let f = ant_frame(0x4E, &data);
        buf.extend(&f[..6]);
        assert_eq!(ant_next(&mut buf), None);
        buf.extend(&f[6..]);
        let (id, d) = ant_next(&mut buf).unwrap();
        assert_eq!(ant_device(id, &d), Some((0x1_3039, 11, "Puissance")));
        assert!(buf.is_empty());
        assert_eq!(ant_device(0x4E, &data[..9]), None);
        assert_eq!(ant_device(0x40, &data), None);
    }

    #[test]
    fn secours_ant() {
        assert!(has_number("HRMPro+:728517", 728517) && has_number("ASSIOMA64189U", 64189));
        assert!(has_number("ELITE AVANTI 06981 W", 6981) && !has_number("AVANTI", 6981) && !has_number("X 16981", 6981));
        let mut d = Diag::listen(false);
        let (tx, rx) = std::sync::mpsc::channel();
        d.events = rx;
        let mut input = AntInput::default();
        // puissance du capteur n° 64189, puis celle du home trainer n° 6981 : à ne pas confondre
        for (n, w) in [(64189u16, 200u8), (6981, 150)] {
            let [lo, hi] = n.to_le_bytes();
            input.read(&ant_frame(0x4E, &[0, 0x10, 1, 0xFF, 90, 0, 0, w, 0, 0x80, lo, hi, 11, 5]), &tx).unwrap();
        }
        d.poll();
        let dev = |name: &str| Device { id: String::new(), name: name.into() };
        let (pedals, bike) = (dev("ASSIOMA64189U"), dev("ELITE AVANTI 06981 W"));
        assert_eq!(d.ant_backup(Role::Meter, &[&pedals]).unwrap().power, Some(200.0));
        assert_eq!(d.ant_backup(Role::Heart, &[&pedals]), None);
        assert_eq!(d.ant_backup(Role::Trainer, &[&bike]), None);
    }

    #[test]
    fn valeurs_ant() {
        let mut c = Counters::default();
        let v = ant_values(11, &[0x10, 1, 0xFF, 90, 0, 0, 0x2C, 0x01], &mut c);
        assert_eq!(v, BikeData { power: Some(300.0), cadence: Some(90.0), ..Default::default() });
        // les 4 bits hauts de la puissance FE-C sont des indicateurs d'état
        let v = ant_values(17, &[0x19, 1, 0xFF, 0, 0, 0xFA, 0x30, 0x20], &mut c);
        assert_eq!(v, BikeData { power: Some(250.0), ..Default::default() });
        assert_eq!(ant_values(17, &[0x10, 25, 0, 0, 0x10, 0x27, 0, 0], &mut c).speed, Some(36.0));
        assert_eq!(ant_values(120, &[4, 0, 0, 0, 0, 0, 9, 142], &mut c).hr, Some(142.0));
        assert_eq!(ant_values(120, &[4, 0], &mut c), BikeData::default());
    }

    #[test]
    fn cadence_par_compteurs() {
        let mut c = Counters::default();
        let mut csc = |revs: u16, at: u16| {
            let b = [&[2u8][..], &revs.to_le_bytes(), &at.to_le_bytes()].concat();
            measure(C_CSC, &b, &mut c).cadence
        };
        assert_eq!(csc(65535, 65000), None);
        // 3 tours en 2 s, avec les deux compteurs qui repassent par zéro
        assert_eq!(csc(2, 65000u16.wrapping_add(2048)), Some(90.0));
        // manivelle arrêtée : même instant répété
        assert_eq!(csc(2, 65000u16.wrapping_add(2048)), None);
        // puissance avec équilibre, couple et tours de manivelle
        let mut c = Counters::default();
        let f: u16 = 1 | 1 << 2 | 1 << 5;
        let p = |revs: u8, at: u16| [&f.to_le_bytes()[..], &[200, 0, 50, 9, 9, revs, 0], &at.to_le_bytes()].concat();
        assert_eq!(measure(proto::C_POWER, &p(1, 0), &mut c).power, Some(200.0));
        assert_eq!(measure(proto::C_POWER, &p(2, 1024), &mut c).cadence, Some(60.0));
        assert_eq!(measure(proto::C_POWER, &p(3, 2048)[..8], &mut c).cadence, None);
    }

    /// Faux home trainer Wi-Fi sur ce PC, qui suit la spécification du protocole.
    #[tokio::test]
    async fn lecture_wifi() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let to = l.local_addr().unwrap();
        tokio::spawn(async move {
            let mut s = l.accept().await.unwrap().0;
            let (svc, bike, ctl) = (proto::SVC_FTMS.as_bytes(), proto::C_BIKE_DATA.as_bytes(), proto::C_CONTROL.as_bytes());
            loop {
                let mut h = [0u8; 6];
                if s.read_exact(&mut h).await.is_err() {
                    return;
                }
                let mut d = vec![0; h[5] as usize];
                s.read_exact(&mut d).await.unwrap();
                let r = match h[1] {
                    1 => svc.to_vec(),
                    2 => [&svc[..], ctl, &[2], bike, &[4]].concat(),
                    5 => {
                        assert_eq!(d, [&bike[..], &[1]].concat(), "seule la mesure est demandée");
                        d[..16].to_vec()
                    }
                    k => panic!("demande inattendue {k}"),
                };
                s.write_all(&[&[1, h[1], h[2], 0, 0, r.len() as u8][..], &r].concat()).await.unwrap();
                if h[1] == 5 {
                    // sans vitesse, puissance 210 W
                    let v = [&bike[..], &[0x41, 0, 210, 0]].concat();
                    s.write_all(&[&[1, 6, 0, 0, 0, v.len() as u8][..], &v].concat()).await.unwrap();
                }
            }
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let read = read_net(to, |v| tx.send(v).unwrap());
        let _ = timeout(Duration::from_millis(500), read).await;
        assert_eq!(rx.try_recv().unwrap().power, Some(210.0));
    }

    /// Écoute réelle de 20 s : `cargo test -- --ignored --nocapture ecoute`
    #[test]
    #[ignore]
    fn ecoute_reelle() {
        let mut d = Diag::start();
        std::thread::sleep(Duration::from_secs(20));
        d.poll();
        println!("{:?}", d.states);
        for s in &d.seen {
            println!("{s:?}");
        }
        assert!(d.states.iter().all(Option::is_some));
    }
}
