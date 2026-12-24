//! État de l'application et réaction à chaque message.
use crate::ble::{self, Cmd, Device, Event, Link, Role};
use crate::diag::{Diag, Radio};
use crate::proto::Target;
use crate::session::{Live, Session, State};
use crate::store::{self, Settings};
use crate::workout::{self, Workout};
use iced::{event, keyboard, time, window, Size, Subscription, Task};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const FULL: Size = Size::new(1180.0, 760.0);
const MINI: Size = Size::new(560.0, 132.0);

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,
    Pick(usize),
    Import,
    OpenFolder,
    Reload,
    Ftp(String),
    Sensor(Role, Option<Device>),
    Demo,
    Diag,
    /// Lire les valeurs d'un appareil du diagnostic, ou arrêter.
    Read(Radio, String),
    Start,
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

pub struct Entry {
    pub path: PathBuf,
    pub workout: Result<Workout, String>,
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
    pub list: Vec<Entry>,
    pub picked: usize,
    pub ble: ble::Handle,
    pub demo: bool,
    pub diag: Option<Diag>,
    pub links: [Link; 3],
    pub control: bool,
    pub found: Vec<(Role, Device)>,
    pub ble_error: Option<String>,
    pub notice: Option<String>,
    pub sensors: Sensors,
    pub ride: Option<Session>,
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

fn with_window(f: impl Fn(window::Id) -> Task<Msg> + Send + 'static) -> Task<Msg> {
    window::latest().and_then(f)
}

impl App {
    pub fn new() -> (Self, Task<Msg>) {
        store::install_examples();
        let set = Settings::load();
        let mut app = App {
            ftp_text: format!("{:.0}", set.ftp),
            list: read_list(),
            picked: 0,
            ble: ble::bluetooth(set.devices()),
            demo: false,
            diag: None,
            links: links(&set),
            control: false,
            found: vec![],
            ble_error: None,
            notice: None,
            sensors: Sensors::default(),
            ride: None,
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
        (app, Task::none())
    }

    pub fn live(&self) -> Live {
        Live {
            power: self.sensors.power.get(),
            meter: self.sensors.meter.get(),
            cadence: self.sensors.cadence.get(),
            hr: self.sensors.strap.get().or(self.sensors.trainer_hr.get()),
            speed: self.sensors.speed.get(),
        }
    }

    fn poll(&mut self) {
        while let Ok(e) = self.ble.events.try_recv() {
            match e {
                Event::Found(r, d) => {
                    self.found.retain(|f| f.1.id != d.id);
                    self.found.push((r, d));
                }
                Event::Link(r, l) => self.links[r as usize] = l,
                Event::Control(c) => self.control = c,
                Event::Error(e) => self.ble_error = e,
                Event::Heart(h) => self.sensors.strap.set(h),
                Event::Meter(v) => {
                    self.sensors.meter.set(v);
                    self.sensors.meter_recent.push(v);
                }
                Event::Bike(b) => {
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
            }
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
        // Écriture à côté puis renommage : une coupure ne peut pas abîmer le fichier précédent.
        let tmp = path.with_extension("tmp");
        self.notice = std::fs::write(&tmp, r.tcx())
            .and_then(|_| std::fs::rename(&tmp, &path))
            .err()
            .map(|e| format!("Enregistrement impossible : {e}"));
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
                }
                // Borné : après une mise en veille, on ne rattrape pas le temps perdu.
                let dt = self.last.elapsed().as_secs_f32().min(2.0) * if self.demo { self.speed } else { 1.0 };
                self.last = Instant::now();
                let live = self.live();
                let mut target = Target::Idle;
                let mut save = false;
                if let Some(r) = &mut self.ride {
                    let before = r.state;
                    let mut left = dt;
                    while left > 0.0 {
                        let d = left.min(0.25);
                        r.tick(d, live);
                        left -= d;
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
            }
            Msg::Pick(i) => self.picked = i,
            Msg::Reload => {
                self.list = read_list();
                self.picked = self.picked.min(self.list.len().saturating_sub(1));
            }
            Msg::Import => {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Séances (JSON, Zwift)", &["json", "zwo"])
                    .set_title("Importer des séances")
                    .pick_files()
                {
                    let mut last = None;
                    self.notice = None;
                    for f in files {
                        match workout::load(&f).and_then(|_| store::import(&f)) {
                            Ok(p) => last = Some(p),
                            Err(e) => {
                                self.notice =
                                    Some(format!("{} : {e}", f.file_name().unwrap_or_default().to_string_lossy()))
                            }
                        }
                    }
                    self.list = read_list();
                    if let Some(i) = last.and_then(|p| self.list.iter().position(|e| e.path == p)) {
                        self.picked = i;
                    }
                }
            }
            Msg::OpenFolder => store::open(&store::dir("")),
            Msg::Ftp(s) => {
                self.ftp_text = s.chars().filter(char::is_ascii_digit).take(3).collect();
                if let Some(v) = self.ftp_text.parse::<f32>().ok().filter(|v| (50.0..=600.0).contains(v)) {
                    self.set.ftp = v;
                    self.set.save();
                }
            }
            Msg::Sensor(r, d) => {
                match r {
                    Role::Trainer => self.set.trainer = d.clone(),
                    Role::Heart => self.set.heart = d.clone(),
                    Role::Meter => self.set.meter = d.clone(),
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
                self.links = links(&self.set);
                self.ble = if self.demo {
                    ble::demo()
                } else {
                    ble::bluetooth(self.set.devices())
                };
            }
            Msg::Diag => self.diag = if self.diag.is_some() { None } else { Some(Diag::start()) },
            Msg::Read(r, id) => {
                if let Some(d) = &mut self.diag {
                    d.toggle(r, &id);
                }
            }
            Msg::Start => {
                if self.ready() && self.ride.is_none() {
                    if let Some(Ok(w)) = self.list.get(self.picked).map(|e| &e.workout) {
                        self.ride = Some(Session::new(w.clone(), self.set.ftp));
                        self.file = None;
                        self.notice = None;
                        self.last_save = Instant::now();
                    }
                }
            }
            Msg::Pause => {
                if let Some(r) = &mut self.ride {
                    r.toggle_pause()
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
                if self.fullscreen {
                    return self.update(Msg::Fullscreen);
                }
                return self.restore();
            }
            Msg::Drag => return with_window(window::drag),
            Msg::Resized(s) => self.size = s,
            Msg::Close => {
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
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) if status == event::Status::Ignored => {
                use keyboard::key::Named::*;
                match key.as_ref() {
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
}

fn read_list() -> Vec<Entry> {
    store::files().into_iter().map(|path| Entry { workout: workout::load(&path), path }).collect()
}
