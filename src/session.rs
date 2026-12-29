//! Déroulé d'une séance : temps, cible, pause automatique, protection anti-blocage, export TCX.
use crate::proto::Target;
use crate::workout::{normalized_power, Workout};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    /// Attend le premier coup de pédale.
    Ready,
    Running,
    AutoPause,
    Paused,
    Done,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Live {
    /// Puissance du home trainer : la seule qui compte pour l'ERG, le bilan et l'export.
    pub power: Option<f32>,
    /// Capteur de puissance, pour comparaison.
    pub meter: Option<f32>,
    pub cadence: Option<f32>,
    pub hr: Option<f32>,
    pub speed: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    /// secondes réelles depuis le départ
    pub wall: f32,
    /// position dans la séance
    pub pos: f32,
    pub live: Live,
}

pub struct Session {
    pub workout: Workout,
    pub ftp: f32,
    pub state: State,
    pub pos: f32,
    pub bias: f32,
    pub erg: bool,
    pub samples: Vec<Sample>,
    pub started: DateTime<Utc>,
    /// Allègement de la cible (1 = cible normale).
    pub relief: f32,
    pub relieving: bool,
    wall: f32,
    idle: f32,
    slow: f32,
    fast: f32,
    since_sample: f32,
}

const LOW_CADENCE: f32 = 50.0;
const OK_CADENCE: f32 = 65.0;

impl Session {
    pub fn new(workout: Workout, ftp: f32) -> Self {
        Session {
            workout,
            ftp,
            state: State::Ready,
            pos: 0.0,
            bias: 1.0,
            erg: true,
            samples: vec![],
            started: Utc::now(),
            relief: 0.6,
            relieving: false,
            wall: 0.0,
            idle: 0.0,
            slow: 0.0,
            fast: 0.0,
            since_sample: 1.0,
        }
    }

    pub fn active(&self) -> bool {
        self.state == State::Running
    }

    /// Cible de la séance (avant allègement), en watts.
    pub fn planned(&self) -> Option<f32> {
        let (i, t) = self.workout.locate(self.pos)?;
        let s = &self.workout.steps[i];
        s.watts(t / s.dur, self.ftp).map(|w| w * self.bias)
    }

    /// Consigne à envoyer au home trainer.
    pub fn target(&self) -> Target {
        if self.state == State::Done || !self.erg {
            return Target::Free;
        }
        let easy = (self.ftp * 0.4).round();
        match (self.state, self.planned()) {
            (State::Running, Some(w)) => Target::Erg((w * self.relief).round().clamp(0.0, 2000.0) as i16),
            (State::Running, None) => Target::Free,
            _ => Target::Erg(easy as i16),
        }
    }

    pub fn toggle_pause(&mut self) {
        self.state = match self.state {
            State::Paused => State::Ready,
            State::Done => State::Done,
            // Avant le départ, il n'y a rien à mettre en pause.
            State::Ready => State::Ready,
            _ => State::Paused,
        };
        self.relief = 0.6;
        self.idle = 0.0;
    }

    pub fn skip(&mut self, back: bool) {
        let Some((i, t)) = self.workout.locate(self.pos) else { return };
        self.pos = if back {
            // au-delà de 5 s, on revient d'abord au début du bloc
            if t > 5.0 || i == 0 { self.workout.start_of(i) } else { self.workout.start_of(i - 1) }
        } else {
            self.workout.start_of(i) + self.workout.steps[i].dur
        };
        if self.workout.locate(self.pos).is_none() {
            self.state = State::Done;
        }
    }

    pub fn tick(&mut self, dt: f32, live: Live) {
        let cad = live.cadence;
        let pedalling = live.power.unwrap_or(0.0) > 10.0 || cad.unwrap_or(0.0) > 20.0;
        if !self.samples.is_empty() {
            self.wall += dt;
        }
        match self.state {
            State::Done | State::Paused => return,
            State::Ready | State::AutoPause => {
                if pedalling {
                    self.state = State::Running;
                    self.idle = 0.0;
                    self.relief = 0.6;
                } else {
                    return;
                }
            }
            State::Running => {}
        }

        self.idle = if pedalling { 0.0 } else { self.idle + dt };
        if self.idle > 3.0 {
            self.state = State::AutoPause;
            self.relieving = false;
            return;
        }

        // Anti « spirale de la mort » : cadence trop basse, on allège jusqu'à ce qu'elle remonte.
        match cad {
            Some(c) if self.erg && c < LOW_CADENCE => {
                self.slow += dt;
                self.fast = 0.0;
            }
            Some(c) if c >= OK_CADENCE => {
                self.slow = 0.0;
                self.fast += dt;
            }
            Some(_) => self.fast = 0.0,
            None => {
                self.slow = 0.0;
                self.fast += dt;
            }
        }
        if self.slow > 4.0 {
            self.relieving = true;
        }
        if self.relieving && self.fast > 2.0 {
            self.relieving = false;
        }
        if self.relieving {
            self.relief = 0.5;
        } else {
            self.relief = (self.relief + 0.08 * dt).min(1.0);
        }

        self.since_sample += dt;
        if self.since_sample >= 1.0 {
            self.since_sample = (self.since_sample - 1.0).min(1.0);
            if self.samples.is_empty() {
                self.started = Utc::now();
            }
            self.samples.push(Sample { wall: self.wall, pos: self.pos, live });
        }

        self.pos += dt;
        if self.workout.locate(self.pos).is_none() {
            self.pos = self.workout.total();
            self.state = State::Done;
        }
    }

    pub fn summary(&self) -> Summary {
        let p: Vec<f32> = self.samples.iter().map(|s| s.live.power.unwrap_or(0.0)).collect();
        let mean = |v: Vec<f32>| if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) };
        let np = normalized_power(&p);
        let hr: Vec<f32> = self.samples.iter().filter_map(|s| s.live.hr).collect();
        let i = np / self.ftp;
        // Comparés sur les seules secondes où les deux ont mesuré.
        let (a, b): (Vec<f32>, Vec<f32>) = self.samples.iter().filter_map(|s| s.live.power.zip(s.live.meter)).unzip();
        Summary {
            secs: p.len() as f32,
            kj: p.iter().sum::<f32>() / 1000.0,
            np,
            tss: p.len() as f32 / 36.0 * i * i,
            hr_max: hr.iter().copied().reduce(f32::max),
            hr: mean(hr),
            cadence: mean(self.samples.iter().filter_map(|s| s.live.cadence).filter(|c| *c > 0.0).collect()),
            power: mean(p).unwrap_or(0.0),
            meter: mean(b).zip(mean(a)),
        }
    }

    pub fn tcx(&self) -> String {
        let iso = |s: f32| {
            (self.started + Duration::milliseconds((s * 1000.0) as i64)).to_rfc3339_opts(SecondsFormat::Millis, true)
        };
        let sum = self.summary();
        let mut dist = 0.0f64;
        let mut pts = String::new();
        for s in &self.samples {
            dist += s.live.speed.unwrap_or(0.0) as f64 / 3.6;
            let _ = write!(pts, "<Trackpoint><Time>{}</Time><DistanceMeters>{:.1}</DistanceMeters>", iso(s.wall), dist);
            if let Some(h) = s.live.hr {
                let _ = write!(pts, "<HeartRateBpm><Value>{:.0}</Value></HeartRateBpm>", h);
            }
            if let Some(c) = s.live.cadence {
                let _ = write!(pts, "<Cadence>{:.0}</Cadence>", c.min(254.0));
            }
            if let Some(p) = s.live.power {
                let _ = write!(pts, "<Extensions><ns3:TPX><ns3:Watts>{:.0}</ns3:Watts></ns3:TPX></Extensions>", p);
            }
            pts.push_str("</Trackpoint>\n");
        }
        let hr = match (sum.hr, sum.hr_max) {
            (Some(a), Some(m)) => format!(
                "<AverageHeartRateBpm><Value>{a:.0}</Value></AverageHeartRateBpm><MaximumHeartRateBpm><Value>{m:.0}</Value></MaximumHeartRateBpm>"
            ),
            _ => String::new(),
        };
        let esc = self.workout.name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<TrainingCenterDatabase xmlns="http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2" xmlns:ns3="http://www.garmin.com/xmlschemas/ActivityExtension/v2">
<Activities><Activity Sport="Biking"><Id>{id}</Id><Lap StartTime="{id}"><TotalTimeSeconds>{secs:.0}</TotalTimeSeconds><DistanceMeters>{dist:.1}</DistanceMeters><Calories>{kcal:.0}</Calories>{hr}<Intensity>Active</Intensity><TriggerMethod>Manual</TriggerMethod><Track>
{pts}</Track></Lap><Notes>{esc}</Notes></Activity></Activities></TrainingCenterDatabase>
"#,
            id = iso(0.0),
            secs = sum.secs,
            kcal = sum.kj,
        )
    }
}

pub struct Summary {
    pub secs: f32,
    pub power: f32,
    /// Moyennes du capteur et du home trainer, sur les mesures communes.
    pub meter: Option<(f32, f32)>,
    pub np: f32,
    /// Travail mécanique. Vaut aussi les kcal dépensées : 1 kJ ≈ 1 kcal (rendement ~24 %).
    pub kj: f32,
    pub tss: f32,
    pub hr: Option<f32>,
    pub hr_max: Option<f32>,
    pub cadence: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workout::parse_json;

    fn s() -> Session {
        Session::new(
            parse_json(r#"{"nom":"A & B","blocs":[{"type":"bloc","duree":60,"puissance":100},{"type":"bloc","duree":60,"puissance":50}]}"#).unwrap(),
            200.0,
        )
    }
    fn l(p: f32, c: f32) -> Live {
        Live { power: Some(p), meter: None, cadence: Some(c), hr: Some(140.0), speed: Some(36.0) }
    }

    #[test]
    fn attend_puis_demarre() {
        let mut s = s();
        for _ in 0..40 {
            s.tick(0.25, l(0.0, 0.0));
        }
        assert_eq!((s.state, s.pos), (State::Ready, 0.0));
        assert_eq!(s.target(), Target::Erg(80));
        for _ in 0..40 {
            s.tick(0.25, l(150.0, 90.0));
        }
        assert_eq!(s.state, State::Running);
        assert!((s.pos - 10.0).abs() < 0.01);
        assert_eq!(s.target(), Target::Erg(200));
    }

    #[test]
    fn pause_auto_et_perte_de_connexion() {
        let mut s = s();
        for _ in 0..40 {
            s.tick(0.25, l(150.0, 90.0));
        }
        for _ in 0..40 {
            s.tick(0.25, Live::default());
        }
        assert_eq!(s.state, State::AutoPause);
        let p = s.pos;
        s.tick(0.25, l(100.0, 80.0));
        assert_eq!(s.state, State::Running);
        assert!(s.pos - p < 0.5);
        assert!(s.relief < 0.7, "reprise en douceur");
    }

    #[test]
    fn anti_spirale() {
        let mut s = s();
        for _ in 0..60 {
            s.tick(0.25, l(200.0, 90.0));
        }
        for _ in 0..20 {
            s.tick(0.25, l(200.0, 42.0));
        }
        assert_eq!(s.target(), Target::Erg(100));
        for _ in 0..60 {
            s.tick(0.25, l(120.0, 85.0));
        }
        assert_eq!(s.target(), Target::Erg(200));
    }

    #[test]
    fn pause_manuelle_ne_repart_pas_seule() {
        let mut s = s();
        s.tick(0.25, l(150.0, 90.0));
        s.toggle_pause();
        let p = s.pos;
        s.tick(0.25, l(150.0, 90.0));
        assert_eq!((s.state, s.pos), (State::Paused, p));
        s.toggle_pause();
        s.tick(0.25, l(150.0, 90.0));
        assert_eq!(s.state, State::Running);
    }

    #[test]
    fn va_au_bout_et_exporte() {
        let mut s = s();
        for _ in 0..600 {
            s.tick(0.25, l(150.0, 90.0));
        }
        assert_eq!(s.state, State::Done);
        assert!((119..=121).contains(&s.samples.len()), "{}", s.samples.len());
        let x = s.tcx();
        let d = roxmltree::Document::parse(&x).expect("XML valide");
        assert_eq!(d.descendants().filter(|n| n.has_tag_name("Trackpoint")).count(), s.samples.len());
        assert!(x.contains("A &amp; B"));
        assert!((s.summary().power - 150.0).abs() < 0.1);
        // Horodatages strictement croissants
        assert!(s.samples.windows(2).all(|w| w[1].wall > w[0].wall));
    }

    #[test]
    fn capteur_compare_sans_toucher_a_l_erg() {
        let (mut seul, mut avec) = (s(), s());
        for n in 0..80 {
            let l = l(200.0, 90.0);
            seul.tick(0.25, l);
            // le capteur ne démarre qu'à mi-parcours
            avec.tick(0.25, Live { meter: (n >= 40).then_some(220.0), ..l });
            assert_eq!(seul.target(), avec.target());
        }
        assert_eq!(seul.summary().meter, None);
        assert_eq!(avec.summary().meter, Some((220.0, 200.0)));
        assert_eq!(avec.summary().power, 200.0);
        // le capteur seul ne lance pas la séance
        let mut s = s();
        s.tick(0.25, Live { meter: Some(220.0), ..Default::default() });
        assert_eq!(s.state, State::Ready);
    }

    #[test]
    fn sauts_de_bloc() {
        let mut s = s();
        s.skip(false);
        assert_eq!(s.pos, 60.0);
        s.skip(true);
        assert_eq!(s.pos, 0.0);
        s.skip(false);
        s.skip(false);
        assert_eq!(s.state, State::Done);
    }
}
