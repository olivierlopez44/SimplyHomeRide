//! État de l'application et réaction à chaque message.
use crate::ble::{self, Cmd, Device, Event, Link, Role};
use crate::diag::{Diag, Radio};
use crate::editor::{Edit, Editor};
use crate::journal;
use crate::library::{self, Entry, Filter, Sort, Span};
use crate::proto::{BikeData, Target};
use crate::session::{Guard, Live, Session, State};
use crate::store::{self, Settings};
use crate::style::Look;
use crate::update::{self, Update};
use crate::workout::{self, Workout};
use iced::{event, keyboard, time, window, Size, Subscription, Task};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(test)]
#[path = "manuel.rs"]
mod manuel;

pub const FULL: Size = Size::new(1180.0, 760.0);
const MINI: Size = Size::new(560.0, 132.0);

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,
    Pick(usize),
    Category(String),
    Span(Span),
    Sort(Sort),
    Import,
    /// Fichiers choisis ; vide si annulé.
    Files(Vec<PathBuf>),
    ChangeFolder,
    Folder(Option<PathBuf>),
    OpenFolder,
    Reload,
    /// Nouvelle séance.
    Create,
    /// Modifier la séance choisie, ou une copie si elle n'est pas à l'utilisateur.
    Modify,
    Edit(Edit),
    SaveWorkout,
    /// Quitter l'éditeur ; à confirmer si la saisie serait perdue.
    Leave,
    Stay,
    /// Champ suivant ou précédent.
    Focus(bool),
    Ftp(String),
    Weight(String),
    HrMax(String),
    Look(Look),
    Beep(bool),
    Guard(Guard),
    Updates(bool),
    /// Nouvelle version trouvée au démarrage.
    Found(Option<Update>),
    Update,
    /// Installeur téléchargé.
    Downloaded(Result<PathBuf, String>),
    /// Ouvrir ou fermer « Quoi de neuf ».
    News,
    Sensor(Role, Option<Device>),
    Demo,
    /// Ouvrir ou fermer les réglages.
    Settings,
    Diag,
    /// Écrire le fichier de diagnostic à transmettre.
    Report,
    /// Ouvrir dans le navigateur le manuel embarqué.
    Help,
    /// Lire les valeurs d'un appareil du diagnostic, ou arrêter.
    Read(Radio, String),
    Start,
    Compare,
    Pause,
    Skip(bool),
    Bias(f32),
    Erg,
    Stop,
    Home,
    Mini,
    Fullscreen,
    Drag,
    Escape,
    Resized(Size),
    Close,
    Quit,
}

/// Une mesure et l'instant où elle a été reçue.
#[derive(Debug, Default, Clone, Copy)]
pub struct Reading(Option<(f32, Instant)>);
impl Reading {
    pub fn set(&mut self, v: f32) {
        self.0 = Some((v, Instant::now()));
    }
    pub fn get(&self) -> Option<f32> {
        self.0.filter(|r| r.1.elapsed() < Duration::from_secs(5)).map(|r| r.0)
    }
}

/// Moyenne glissante sur 3 s.
#[derive(Default)]
pub struct Smooth(Vec<(Instant, f32)>);
impl Smooth {
    fn push(&mut self, v: f32) {
        self.0.retain(|r| r.0.elapsed() < Duration::from_secs(4));
        self.0.push((Instant::now(), v));
    }
    pub fn get(&self) -> Option<f32> {
        let v: Vec<f32> = self.0.iter().filter(|r| r.0.elapsed() < Duration::from_secs(3)).map(|r| r.1).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
    }
}

#[derive(Default)]
pub struct Sensors {
    pub power: Reading,
    pub cadence: Reading,
    pub speed: Reading,
    pub strap: Reading,
    pub trainer_hr: Reading,
    pub meter: Reading,
    /// dernières puissances (home trainer, capteur), pour un affichage lissé sur 3 s
    pub recent: Smooth,
    pub meter_recent: Smooth,
}

pub struct App {
    pub set: Settings,
    pub ftp_text: String,
    pub weight_text: String,
    pub hr_max_text: String,
    pub list: Vec<Entry>,
    pub filter: Filter,
    pub picked: usize,
    /// Le sélecteur de fichiers est ouvert.
    importing: bool,
    pub ble: ble::Handle,
    pub demo: bool,
    pub settings: bool,
    pub news: bool,
    pub edit: Option<Editor>,
    pub newer: Option<Update>,
    pub downloading: bool,
    pub diag: Option<Diag>,
    /// Ce qu'a donné l'écriture du fichier de diagnostic.
    pub report: Option<String>,
    /// Clé ANT+ ; fermée quand le diagnostic s'en sert.
    ant: Option<Diag>,
    /// Dernière mesure reçue par la liaison principale de chaque capteur.
    heard: [Option<Instant>; 3],
    /// Le home trainer passe par `Settings::secours`.
    pub spare: bool,
    /// Depuis quand le home trainer n'est plus relié.
    lost: Instant,
    pub links: [Link; 3],
    pub control: bool,
    pub found: Vec<(Role, Device)>,
    pub ble_error: Option<String>,
    pub notice: Option<String>,
    pub sensors: Sensors,
    pub ride: Option<Session>,
    /// La séance en cours compare le capteur au home trainer.
    pub comparing: bool,
    pub file: Option<PathBuf>,
    pub last: Instant,
    pub last_save: Instant,
    pub mini: bool,
    pub fullscreen: bool,
    pub size: Size,
    pub speed: f32,
}

fn links(set: &Settings) -> [Link; 3] {
    set.devices().map(|d| if d.is_some() { Link::Searching } else { Link::None })
}

/// Vide tant que la FTP n'a pas été saisie, pour ne pas faire passer 250 W pour la sienne.
fn ftp_text(set: &Settings) -> String {
    if set.ftp_set { format!("{:.0}", set.ftp) } else { String::new() }
}

fn with_window(f: impl Fn(window::Id) -> Task<Msg> + Send + 'static) -> Task<Msg> {
    window::latest().and_then(f)
}

impl App {
    pub fn new() -> (Self, Task<Msg>) {
        let mut set = Settings::load();
        set.look.apply();
        let news = set.version.as_deref() != Some(update::VERSION);
        if news {
            set.version = Some(update::VERSION.into());
            set.save();
        }
        let mut app = App {
            ftp_text: ftp_text(&set),
            weight_text: set.weight.map_or(String::new(), |w| w.to_string().replace('.', ",")),
            hr_max_text: set.hr_max.map_or(String::new(), |h| format!("{h:.0}")),
            list: library::read(&set.folder()),
            filter: Filter::default(),
            picked: 0,
            importing: false,
            ble: ble::bluetooth(set.devices()),
            demo: false,
            settings: false,
            news,
            edit: None,
            newer: None,
            downloading: false,
            diag: None,
            report: None,
            ant: None,
            heard: [None; 3],
            spare: false,
            lost: Instant::now(),
            links: links(&set),
            control: false,
            found: vec![],
            ble_error: None,
            notice: None,
            sensors: Sensors::default(),
            ride: None,
            comparing: false,
            file: None,
            last: Instant::now(),
            last_save: Instant::now(),
            mini: false,
            fullscreen: false,
            size: FULL,
            speed: std::env::var("SIMPLYHOMERIDE_VITESSE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            set,
        };
        if std::env::args().any(|a| a == "--demo") {
            let _ = app.update(Msg::Demo);
        }
        let check = if app.set.updates {
            Task::perform(async { tokio::task::spawn_blocking(update::check).await.ok().flatten() }, Msg::Found)
        } else {
            Task::none()
        };
        (app, check)
    }

    pub fn live(&self) -> Live {
        Live {
            power: self.sensors.power.get(),
            meter: self.sensors.meter.get(),
            cadence: self.sensors.cadence.get(),
            hr: self.sensors.strap.get().or(self.sensors.trainer_hr.get()),
            speed: self.sensors.speed.get(),
        }
        .plausible()
    }

    /// Le home trainer, par la liaison en cours d'utilisation.
    pub fn trainer(&self) -> Option<&Device> {
        if self.spare { self.set.secours.as_ref() } else { self.set.trainer.as_ref() }
    }

    /// Valeurs reçues en ANT+ pour ce capteur.
    pub fn backup(&self, r: Role) -> Option<BikeData> {
        let source = self.diag.as_ref().or(self.ant.as_ref()).filter(|_| !self.demo)?;
        let s = &self.set;
        let devices: Vec<_> = match r {
            Role::Trainer => s.trainer.iter().chain(&s.secours).collect(),
            Role::Heart => s.heart.iter().collect(),
            Role::Meter => s.meter.iter().collect(),
        };
        source.ant_backup(r, &devices)
    }

    /// Remplace par l'ANT+ les capteurs muets sur leur liaison principale.
    fn fill(&mut self) {
        for r in ble::ROLES {
            if self.heard[r as usize].is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                continue;
            }
            let Some(b) = self.backup(r) else { continue };
            match r {
                Role::Trainer => self.bike(b),
                Role::Heart => b.hr.into_iter().for_each(|h| self.sensors.strap.set(h)),
                Role::Meter => b.power.into_iter().for_each(|v| self.meter(v)),
            }
        }
    }

    fn bike(&mut self, b: BikeData) {
        let s = &mut self.sensors;
        if let Some(v) = b.power {
            s.power.set(v);
            s.recent.push(v);
        }
        if let Some(v) = b.cadence {
            s.cadence.set(v)
        }
        if let Some(v) = b.speed {
            s.speed.set(v)
        }
        if let Some(v) = b.hr {
            s.trainer_hr.set(v)
        }
    }

    fn meter(&mut self, v: f32) {
        self.sensors.meter.set(v);
        self.sensors.meter_recent.push(v);
    }

    /// Retient l'autre liaison du home trainer choisi, dès qu'elle est connue.
    fn find_spare(&mut self) {
        let Some(t) = self.set.trainer.as_ref().filter(|_| !self.spare) else { return };
        let twins: Vec<_> = self.found.iter().filter(|f| f.0 == Role::Trainer && t.twin(&f.1)).map(|f| &f.1).collect();
        let secours = match twins[..] {
            [one] if self.set.secours.is_none() => Some(one.clone()),
            [] | [_] => return,
            // Plusieurs modèles identiques dans la pièce : l'un d'eux est au voisin, on s'en passe.
            _ => None,
        };
        if secours != self.set.secours {
            self.set.secours = secours;
            self.set.save();
        }
    }

    /// Home trainer perdu trop longtemps : on essaie l'autre liaison. Une seule à la fois, car elle pilote.
    fn switch(&mut self) {
        if self.links[0] == Link::Connected || self.demo {
            self.lost = Instant::now();
            return;
        }
        // Le Bluetooth met jusqu'à 27 s à se connecter.
        let patience = if self.trainer().is_some_and(Device::wifi) { 12 } else { 30 };
        if self.set.trainer.is_some() && self.set.secours.is_some() && self.lost.elapsed() > Duration::from_secs(patience) {
            self.spare = !self.spare;
            journal::note(format!("Home trainer : essai de {:?}", self.trainer().map(|d| &d.name)));
            self.lost = Instant::now();
            self.control = false;
            self.links[0] = Link::Searching;
            let _ = self.ble.cmd.send(Cmd::Select(Role::Trainer, self.trainer().cloned()));
        }
    }

    fn poll(&mut self) {
        while let Ok(e) = self.ble.events.try_recv() {
            match e {
                Event::Found(r, d) => {
                    if !self.found.iter().any(|f| f.1.id == d.id) {
                        journal::note(format!("Vu : {r:?} {} ({})", d.name, if d.wifi() { "Wi-Fi" } else { "Bluetooth" }));
                        self.found.push((r, d));
                        self.find_spare();
                    }
                }
                Event::Link(r, l) => {
                    let old = std::mem::replace(&mut self.links[r as usize], l);
                    let now = &self.links[r as usize];
                    // Seules les connexions et les coupures comptent, pas chaque tentative.
                    if (old == Link::Connected) != (*now == Link::Connected) {
                        journal::note(format!("{r:?} : {old:?} -> {now:?}"));
                    }
                }
                Event::Control(c) => {
                    if std::mem::replace(&mut self.control, c) != c {
                        journal::note(format!("Pilotage du home trainer : {}", if c { "accordé" } else { "perdu" }));
                    }
                }
                Event::Error(e) => {
                    if e != self.ble_error {
                        journal::note(e.as_deref().unwrap_or("Bluetooth disponible"));
                    }
                    self.ble_error = e;
                }
                Event::Heart(h) => {
                    self.heard[Role::Heart as usize] = Some(Instant::now());
                    self.sensors.strap.set(h)
                }
                Event::Meter(v) => {
                    self.heard[Role::Meter as usize] = Some(Instant::now());
                    self.meter(v);
                }
                Event::Bike(b) => {
                    self.heard[Role::Trainer as usize] = Some(Instant::now());
                    self.bike(b);
                }
            }
        }
    }

    /// La séance choisie reste parmi celles que le filtre montre.
    fn repick(&mut self) {
        let shown = self.filter.apply(&self.list, self.set.ftp);
        if !shown.iter().any(|r| r.0 == self.picked) {
            self.picked = shown.first().map_or(self.picked, |r| r.0);
        }
    }

    fn save(&mut self) {
        self.last_save = Instant::now();
        let Some(r) = &self.ride else { return };
        // Les séances simulées ne sont pas enregistrées.
        if self.demo || r.samples.len() < 10 {
            return;
        }
        let path = self
            .file
            .get_or_insert_with(|| {
                let when = r.started.with_timezone(&chrono::Local).format("%Y-%m-%d_%Hh%M%S");
                store::dir("activites").join(format!("{when}.tcx"))
            })
            .clone();
        self.notice = store::replace(&path, &r.tcx()).err().map(|e| format!("Enregistrement impossible : {e}"));
    }

    /// Relit les séances et choisit celle de ce fichier.
    fn show(&mut self, p: Option<PathBuf>) {
        self.list = library::read(&self.set.folder());
        self.filter = Filter::default();
        if let Some(i) = p.and_then(|p| self.list.iter().position(|e| e.path.as_ref() == Some(&p))) {
            self.picked = i;
        }
    }

    fn begin(&mut self, w: Workout, comparing: bool) {
        if self.can_start() && self.ride.is_none() {
            journal::note(format!("Séance « {} », FTP {:.0} W{}", w.name, self.set.ftp, if self.demo { ", démo" } else { "" }));
            let mut r = Session::new(w, self.set.ftp);
            r.guard = self.set.guard;
            self.ride = Some(r);
            self.comparing = comparing;
            self.file = None;
            self.notice = None;
            self.last_save = Instant::now();
        }
    }

    fn restore(&mut self) -> Task<Msg> {
        if !self.mini {
            return Task::none();
        }
        self.mini = false;
        with_window(|id| {
            Task::batch([
                window::set_level(id, window::Level::Normal),
                window::toggle_decorations(id),
                window::resize(id, FULL),
            ])
        })
    }

    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::Tick => {
                self.poll();
                if let Some(d) = &mut self.diag {
                    d.poll();
                } else if !self.demo {
                    self.ant.get_or_insert_with(Diag::ant).poll();
                }
                self.fill();
                self.switch();
                // Borné : après une mise en veille, on ne rattrape pas le temps perdu.
                let dt = self.last.elapsed().as_secs_f32().min(2.0) * if self.demo { self.speed } else { 1.0 };
                self.last = Instant::now();
                let live = self.live();
                let mut target = Target::Idle;
                let mut save = false;
                if let Some(r) = &mut self.ride {
                    let (before, relieving) = (r.state, r.relieving);
                    let ending = r.ending();
                    let mut left = dt;
                    while left > 0.0 {
                        let d = left.min(0.25);
                        r.tick(d, live);
                        left -= d;
                    }
                    if before != r.state {
                        journal::note(format!("Séance à {:.0} s : {before:?} -> {:?}, {live:?}", r.pos, r.state));
                    }
                    if relieving != r.relieving {
                        journal::note(format!("Séance à {:.0} s : résistance {}", r.pos, if r.relieving { "allégée" } else { "rendue" }));
                    }
                    if self.set.beep && r.ending() != ending && r.ending().is_some_and(|s| s <= 3) {
                        store::beep();
                    }
                    target = r.target();
                    save = before != r.state && matches!(r.state, State::Done | State::Paused | State::AutoPause)
                        || r.active() && self.last_save.elapsed() > Duration::from_secs(60);
                }
                if save {
                    self.save();
                }
                self.ble.target.send_if_modified(|t| std::mem::replace(t, target) != target);
                store::keep_awake(self.ride.as_ref().is_some_and(|r| r.state != State::Done));
                if self.importing {
                    return with_window(|id| {
                        window::raw_id::<Msg>(id).then(|h| {
                            store::enable_window(h);
                            Task::none()
                        })
                    });
                }
            }
            Msg::Pick(i) => self.picked = i,
            Msg::Category(c) => {
                self.filter.category = c;
                self.repick();
            }
            Msg::Span(s) => {
                self.filter.span = s;
                self.repick();
            }
            Msg::Sort(s) => self.filter.sort = s,
            Msg::Reload => {
                self.list = library::read(&self.set.folder());
                self.picked = self.picked.min(self.list.len().saturating_sub(1));
            }
            Msg::Import => {
                if std::mem::replace(&mut self.importing, true) {
                    return Task::none();
                }
                // Sans attendre ici, sinon l'interface se fige ; rattaché à la fenêtre, sinon il peut s'ouvrir derrière.
                return with_window(|id| {
                    window::run(id, |w| {
                        rfd::AsyncFileDialog::new()
                            .add_filter("Séances (JSON, Zwift)", &["json", "zwo"])
                            .set_title("Importer des séances")
                            .set_parent(&w)
                            .pick_files()
                    })
                    .then(Task::future)
                    .map(|f| Msg::Files(f.unwrap_or_default().iter().map(|f| f.path().into()).collect()))
                });
            }
            Msg::ChangeFolder => {
                if std::mem::replace(&mut self.importing, true) {
                    return Task::none();
                }
                return with_window(|id| {
                    window::run(id, |w| {
                        rfd::AsyncFileDialog::new().set_title("Dossier des séances").set_parent(&w).pick_folder()
                    })
                    .then(Task::future)
                    .map(|f| Msg::Folder(f.map(|f| f.path().into())))
                });
            }
            Msg::Folder(d) => {
                self.importing = false;
                if d.is_some() {
                    self.set.seances = d;
                    self.set.save();
                    self.notice = None;
                    self.list = library::read(&self.set.folder());
                    self.filter = Filter::default();
                    self.picked = 0;
                }
            }
            Msg::Files(files) => {
                self.importing = false;
                if !files.is_empty() {
                    let mut last = None;
                    self.notice = None;
                    for f in files {
                        match workout::load(&f).and_then(|_| store::import(&f, &self.set.folder())) {
                            Ok(p) => last = Some(p),
                            Err(e) => {
                                self.notice =
                                    Some(format!("{} : {e}", f.file_name().unwrap_or_default().to_string_lossy()))
                            }
                        }
                    }
                    self.show(last);
                }
            }
            Msg::Create => self.edit = Some(Editor::new()),
            Msg::Modify => {
                if let Some(Entry { path, workout: Ok(w) }) = self.list.get(self.picked) {
                    self.edit = Some(Editor::open(w, path.clone()));
                }
            }
            Msg::Edit(e) => {
                let Some(ed) = &mut self.edit else { return Task::none() };
                let added = matches!(e, Edit::AddBlock | Edit::AddIntervals);
                ed.apply(e, self.set.ftp);
                if added {
                    return iced::widget::operation::snap_to_end(crate::view::edit::BLOCKS);
                }
            }
            Msg::SaveWorkout => {
                let folder = self.set.folder();
                let Some(ed) = &mut self.edit else { return Task::none() };
                let Ok(json) = ed.json() else { return Task::none() };
                let p = ed.path.clone().unwrap_or_else(|| store::new_workout(&folder, &ed.name));
                match store::replace(&p, &json) {
                    Ok(()) => {
                        self.edit = None;
                        self.show(Some(p));
                    }
                    Err(e) => ed.error = Some(format!("Enregistrement impossible : {e}")),
                }
            }
            Msg::Leave => match &mut self.edit {
                Some(e) if e.changed && !e.leaving => e.leaving = true,
                _ => self.edit = None,
            },
            Msg::Stay => self.edit.iter_mut().for_each(|e| e.leaving = false),
            Msg::Focus(back) => {
                use iced::widget::operation::{focus_next, focus_previous};
                return if back { focus_previous() } else { focus_next() };
            }
            Msg::OpenFolder => store::open(&store::dir("")),
            Msg::Ftp(s) => {
                self.ftp_text = s.chars().filter(char::is_ascii_digit).take(3).collect();
                if let Some(v) = self.ftp_text.parse::<f32>().ok().filter(|v| (50.0..=600.0).contains(v)) {
                    self.set.ftp = v;
                    self.set.ftp_set = true;
                    self.set.save();
                }
            }
            Msg::Weight(s) => {
                self.weight_text = s.chars().filter(|c| c.is_ascii_digit() || [',', '.'].contains(c)).take(5).collect();
                self.set.weight = store::parse_weight(&self.weight_text);
                self.set.save();
            }
            Msg::HrMax(s) => {
                self.hr_max_text = s.chars().filter(char::is_ascii_digit).take(3).collect();
                self.set.hr_max = store::parse_hr_max(&self.hr_max_text);
                self.set.save();
            }
            Msg::Look(l) => {
                l.apply();
                self.set.look = l;
                self.set.save();
            }
            Msg::Beep(on) => {
                self.set.beep = on;
                self.set.save();
                if on {
                    // pour l'entendre tout de suite
                    store::beep();
                }
            }
            Msg::Guard(g) => {
                self.set.guard = g.valid();
                self.set.save();
            }
            Msg::Updates(on) => {
                self.set.updates = on;
                self.set.save();
            }
            Msg::Found(u) => self.newer = u,
            Msg::Update => {
                let Some(u) = self.newer.clone().filter(|_| !self.downloading) else { return Task::none() };
                if !update::installed() {
                    store::open(u.page.as_ref());
                    return Task::none();
                }
                self.downloading = true;
                self.notice = None;
                let get = async move { tokio::task::spawn_blocking(move || update::download(&u)).await };
                return Task::perform(get, |r| Msg::Downloaded(r.unwrap_or_else(|e| Err(e.to_string()))));
            }
            Msg::Downloaded(r) => {
                self.downloading = false;
                // Une séance a pu démarrer, ou être en cours d'écriture : on ne la coupe pas.
                if self.ride.is_none() && self.edit.is_none() {
                    match r.and_then(|p| update::install(&p)) {
                        Ok(()) => return self.update(Msg::Close),
                        Err(e) => {
                            journal::error(format!("Mise à jour : {e}"));
                            self.notice = Some(format!("Mise à jour impossible : {e}"));
                        }
                    }
                }
            }
            Msg::News => self.news = !self.news,
            Msg::Sensor(r, d) => {
                // L'ancien reste proposé : il n'est pas sûr qu'il soit annoncé de nouveau.
                let spare = if r == Role::Trainer { self.set.secours.take() } else { None };
                for old in self.set.devices()[r as usize].take().into_iter().chain(spare) {
                    self.found.retain(|f| f.1.id != old.id);
                    self.found.push((r, old));
                }
                match r {
                    Role::Trainer => self.set.trainer = d.clone(),
                    Role::Heart => self.set.heart = d.clone(),
                    Role::Meter => self.set.meter = d.clone(),
                }
                if r == Role::Trainer {
                    self.spare = false;
                    self.lost = Instant::now();
                    self.find_spare();
                }
                self.set.save();
                self.links[r as usize] = if d.is_some() { Link::Searching } else { Link::None };
                let _ = self.ble.cmd.send(Cmd::Select(r, d));
            }
            Msg::Demo => {
                self.demo = !self.demo;
                self.found.clear();
                self.sensors = Sensors::default();
                self.control = false;
                self.ble_error = None;
                self.spare = false;
                self.heard = [None; 3];
                self.links = links(&self.set);
                self.ble = if self.demo {
                    ble::demo()
                } else {
                    ble::bluetooth(self.set.devices())
                };
            }
            Msg::Settings => {
                self.settings = !self.settings;
                // une saisie invalide n'a pas été retenue
                self.ftp_text = ftp_text(&self.set);
            }
            Msg::Help => match store::manual() {
                Ok(p) => store::open(&p),
                Err(e) => self.notice = Some(format!("Manuel impossible à ouvrir : {e}")),
            },
            Msg::Report => {
                self.report = Some(match self.write_report() {
                    Ok(p) => {
                        store::reveal(&p);
                        format!("Fichier créé : {}. Joins-le à un message.", p.display())
                    }
                    Err(e) => format!("Fichier impossible à créer : {e}"),
                });
            }
            Msg::Diag => {
                self.ant = None;
                self.report = None;
                self.diag = if self.diag.is_some() { None } else { Some(Diag::start()) };
            }
            Msg::Read(r, id) => {
                if let Some(d) = &mut self.diag {
                    d.toggle(r, &id);
                }
            }
            Msg::Start => {
                if let Some(Ok(w)) = self.list.get(self.picked).map(|e| &e.workout) {
                    self.begin(w.clone(), false);
                }
            }
            Msg::Compare => {
                if let Ok(w) = workout::parse_json(store::COMPARISON) {
                    self.begin(w, true);
                }
            }
            Msg::Pause => {
                if let Some(r) = &mut self.ride {
                    r.toggle_pause();
                    journal::note(format!("Séance à {:.0} s : bouton pause -> {:?}", r.pos, r.state));
                }
            }
            Msg::Skip(b) => {
                if let Some(r) = &mut self.ride {
                    r.skip(b);
                    if r.state == State::Done {
                        self.save();
                    }
                }
            }
            Msg::Bias(d) => {
                if let Some(r) = &mut self.ride {
                    r.bias = ((r.bias + d) * 100.0).round().clamp(50.0, 150.0) / 100.0;
                }
            }
            Msg::Erg => {
                if let Some(r) = &mut self.ride {
                    r.erg = !r.erg
                }
            }
            Msg::Stop => {
                if let Some(r) = &mut self.ride {
                    r.state = State::Done;
                    journal::note(format!("Séance à {:.0} s : bouton Terminer", r.pos));
                    self.save();
                    return self.restore();
                }
            }
            Msg::Home => {
                self.save();
                self.ride = None;
                return self.restore();
            }
            Msg::Mini => {
                if self.ride.is_none() {
                    return Task::none();
                }
                if self.mini {
                    return self.restore();
                }
                self.mini = true;
                let was_full = std::mem::take(&mut self.fullscreen);
                return with_window(move |id| {
                    let leave =
                        if was_full { window::set_mode(id, window::Mode::Windowed) } else { window::maximize(id, false) };
                    leave.chain(Task::batch([
                        window::toggle_decorations(id),
                        window::resize(id, MINI),
                        window::set_level(id, window::Level::AlwaysOnTop),
                    ]))
                });
            }
            Msg::Fullscreen => {
                let back = self.restore();
                self.fullscreen = !self.fullscreen;
                let mode = if self.fullscreen { window::Mode::Fullscreen } else { window::Mode::Windowed };
                return back.chain(with_window(move |id| window::set_mode(id, mode)));
            }
            Msg::Escape => {
                self.diag = None;
                self.settings = false;
                self.news = false;
                if self.fullscreen {
                    return self.update(Msg::Fullscreen);
                }
                return self.restore();
            }
            Msg::Drag => return with_window(window::drag),
            Msg::Resized(s) => self.size = s,
            Msg::Close => {
                // Une première fois, on prévient que la saisie serait perdue.
                if let Some(e) = self.edit.as_mut().filter(|e| e.changed && !e.leaving) {
                    e.leaving = true;
                    return Task::none();
                }
                self.save();
                // On relâche le home trainer avant de partir.
                let _ = self.ble.target.send(Target::Idle);
                self.ride = None;
                return Task::perform(tokio::time::sleep(Duration::from_millis(700)), |_| Msg::Quit);
            }
            Msg::Quit => return iced::exit(),
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        let keys = event::listen_with(|e, status, _| match e {
            iced::Event::Window(window::Event::Resized(s)) => Some(Msg::Resized(s)),
            iced::Event::Window(window::Event::CloseRequested) => Some(Msg::Close),
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) if status == event::Status::Ignored => {
                use keyboard::key::Named::*;
                match key.as_ref() {
                    keyboard::Key::Named(Tab) => Some(Msg::Focus(modifiers.shift())),
                    keyboard::Key::Named(Space) => Some(Msg::Pause),
                    keyboard::Key::Named(F11) => Some(Msg::Fullscreen),
                    keyboard::Key::Named(Escape) => Some(Msg::Escape),
                    keyboard::Key::Named(ArrowUp) => Some(Msg::Bias(0.02)),
                    keyboard::Key::Named(ArrowDown) => Some(Msg::Bias(-0.02)),
                    keyboard::Key::Named(ArrowRight) => Some(Msg::Skip(false)),
                    keyboard::Key::Named(ArrowLeft) => Some(Msg::Skip(true)),
                    keyboard::Key::Character("m") => Some(Msg::Mini),
                    _ => None,
                }
            }
            _ => None,
        });
        Subscription::batch([time::every(Duration::from_millis(250)).map(|_| Msg::Tick), keys])
    }

    pub fn ready(&self) -> bool {
        self.links[0] == Link::Connected
    }

    /// La démo se passe de FTP ; une vraie séance serait bien trop dure avec celle d'un autre.
    pub fn can_start(&self) -> bool {
        self.ready() && (self.demo || self.set.ftp_set)
    }
}
