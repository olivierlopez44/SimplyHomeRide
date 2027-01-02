//! Déroulé d'une séance : temps, cible, pause automatique, protection anti-blocage, export TCX.
use crate::proto::Target;
use crate::workout::{normalized_power, Kind, Workout};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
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

impl Live {
    /// Après un arrêt, certains home trainers laissent la cadence à 0 alors qu'ils mesurent des watts :
    /// elle est alors inconnue, pas nulle, et ne doit pas déclencher l'anti-blocage.
    pub fn plausible(mut self) -> Self {
        if self.cadence == Some(0.0) && self.power.is_some_and(|p| p > 10.0) {
            self.cadence = None;
        }
        self
    }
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
    pub guard: Guard,
    wall: f32,
    idle: f32,
    slow: f32,
    fast: f32,
    since_sample: f32,
}

/// Protection anti-blocage, réglable.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guard {
    pub on: bool,
    /// Elle agit sous cette cadence…
    pub low: f32,
    /// … tenue pendant ce nombre de secondes,
    pub delay: f32,
    /// ramène la résistance à ce pourcentage de la cible,
    pub keep: f32,
    /// et la rend à partir de cette cadence.
    pub resume: f32,
}

impl Default for Guard {
    fn default() -> Self {
        Guard { on: true, low: 50.0, delay: 4.0, keep: 50.0, resume: 65.0 }
    }
}

impl Guard {
    /// La reprise reste au-dessus du déclenchement, sinon la résistance ferait le yoyo.
    pub fn valid(self) -> Self {
        let low = self.low.clamp(30.0, 80.0);
        Guard {
            on: self.on,
            low,
            delay: self.delay.clamp(1.0, 15.0),
            keep: self.keep.clamp(20.0, 90.0),
            resume: self.resume.clamp(low + 5.0, 100.0),
        }
    }
}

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
            guard: Guard::default(),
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

    /// Lâcher prise dans la partie dure d'un test en rampe le termine ; au début, ce n'est qu'un arrêt.
    fn exhausted(&self) -> bool {
        let ramp = |i: usize| matches!(self.workout.steps[i].kind, Kind::Power { from, to, .. } if to > from);
        self.workout.test.is_some()
            && self.workout.locate(self.pos).is_some_and(|(i, _)| ramp(i))
            && self.planned().is_some_and(|w| w > self.ftp * 0.9)
    }

    /// Cadence qui rend la résistance. Un bloc de force à 60 tr/min ne doit pas en demander 65.
    fn resume(&self) -> f32 {
        let g = self.guard;
        let asked = self.workout.locate(self.pos).and_then(|(i, _)| self.workout.steps[i].cadence);
        asked.map_or(g.resume, |c| g.resume.min((c as f32 - 5.0).max(g.low + 5.0)))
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
            // Home trainer muet : c'est une coupure, pas un abandon.
            if live.power.is_some() && self.exhausted() {
                self.skip(false);
            }
            return;
        }

        // Anti « spirale de la mort » : cadence trop basse, on allège jusqu'à ce qu'elle remonte.
        let resume = self.resume();
        match cad {
            Some(c) if self.erg && c < self.guard.low => {
                self.slow += dt;
                self.fast = 0.0;
            }
            Some(c) if c >= resume => {
                self.slow = 0.0;
                self.fast += dt;
            }
            Some(_) => self.fast = 0.0,
            None => {
                self.slow = 0.0;
                self.fast += dt;
            }
        }
        if self.slow > self.guard.delay {
            // La fin d'un test en rampe ne dépend pas de la protection.
            self.relieving = self.guard.on;
            if self.exhausted() {
                self.skip(false);
                return;
            }
        }
        if self.relieving && self.fast > 2.0 {
            self.relieving = false;
        }
        if self.relieving {
            self.relief = self.guard.keep / 100.0;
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
            // « + 0.0 » : une somme vide vaut -0, affiché « -0 kcal » avant le départ.
            kj: p.iter().sum::<f32>() / 1000.0 + 0.0,
            np,
            tss: p.len() as f32 / 36.0 * i * i,
            hr_max: hr.iter().copied().reduce(f32::max),
            hr: mean(hr),
            cadence: mean(self.samples.iter().filter_map(|s| s.live.cadence).filter(|c| *c > 0.0).collect()),
            power: mean(p).unwrap_or(0.0),
            meter: mean(b).zip(mean(a)),
        }
    }

    /// Moyenne des 5 dernières minutes, comme les courbes.
    pub fn recent(&self, get: fn(&Sample) -> Option<f32>) -> Option<f32> {
        let from = self.samples.last()?.wall - 300.0;
        let last = self.samples.iter().rev().take_while(|s| s.wall >= from).filter_map(get);
        let (sum, n) = last.fold((0.0, 0), |a, v| (a.0 + v, a.1 + 1));
        (n > 0).then(|| sum / n as f32)
    }

    /// Secondes avant le changement de bloc, dans les 5 dernières.
    pub fn ending(&self) -> Option<u32> {
        let (i, t) = self.workout.locate(self.pos).filter(|_| self.active())?;
        Some((self.workout.steps[i].dur - t).ceil() as u32).filter(|s| *s <= 5)
    }

    /// Moyenne depuis le début du bloc en cours, pour doser un effort sans cible.
    pub fn block_average(&self) -> Option<f32> {
        let start = self.workout.start_of(self.workout.locate(self.pos)?.0);
        let block = self.samples.iter().rev().take_while(|s| s.pos >= start && s.pos <= self.pos);
        let (sum, n) = block.fold((0.0, 0), |a, s| (a.0 + s.live.power.unwrap_or(0.0), a.1 + 1));
        (n > 0).then(|| sum / n as f32)
    }

    /// Résultat d'un test : (meilleure moyenne, FTP estimée). Seuls comptent les blocs libres et la
    /// rampe finale, pas l'échauffement ; un effort coupé par une pause ne vaut rien.
    pub fn estimate(&self) -> Option<(f32, f32)> {
        let t = self.workout.test?;
        // 1 % de marge : il peut manquer quelques mesures sur la durée exacte d'un bloc.
        let n = (t.secs - t.secs / 100).max(1);
        let measured = |s: &Sample| {
            let (i, _) = self.workout.locate(s.pos)?;
            let hard = match self.workout.steps[i].kind {
                Kind::Free => true,
                Kind::Power { from, to, .. } => i > 0 && to > from,
            };
            hard.then_some(i)
        };
        let mut sums = vec![0.0f64];
        for s in &self.samples {
            sums.push(sums[sums.len() - 1] + s.live.power.unwrap_or(0.0) as f64);
        }
        let best = (n..sums.len())
            .filter(|&e| {
                let (a, b) = (&self.samples[e - n], &self.samples[e - 1]);
                b.wall - a.wall < n as f32 + 5.0 && measured(a).is_some() && measured(a) == measured(b)
            })
            .map(|e| ((sums[e] - sums[e - n]) / n as f64) as f32)
            .reduce(f32::max)?;
        Some((best, (best * t.factor).round()))
    }

    /// Moyennes (home trainer, capteur) de chaque palier à puissance constante.
    pub fn levels(&self) -> Vec<(f32, f32)> {
        let steps = &self.workout.steps;
        let mut sums = vec![(0.0, 0.0, 0u32); steps.len()];
        for s in &self.samples {
            // Les 30 premières secondes servent à se stabiliser.
            let Some((i, _)) = self.workout.locate(s.pos).filter(|(_, t)| *t >= 30.0) else { continue };
            let flat = matches!(steps[i].kind, Kind::Power { from, to, .. } if from == to);
            if let (true, Some((p, m))) = (flat, s.live.power.zip(s.live.meter)) {
                sums[i] = (sums[i].0 + p, sums[i].1 + m, sums[i].2 + 1);
            }
        }
        // Moins d'une minute commune, ou un appareil resté à zéro : le palier ne dit rien.
        sums.into_iter().filter(|s| s.2 >= 60 && s.0 > 0.0 && s.1 > 0.0).map(|(p, m, n)| (p / n as f32, m / n as f32)).collect()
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

/// Correction (en %) qui aligne le capteur sur le home trainer, et variation de l'écart entre paliers (en points).
pub fn correction(levels: &[(f32, f32)]) -> Option<(f32, f32)> {
    let (p, m) = levels.iter().fold((0.0, 0.0), |a, l| (a.0 + l.0, a.1 + l.1));
    let gaps = || levels.iter().map(|(p, m)| (m / p - 1.0) * 100.0);
    let spread = gaps().reduce(f32::max)? - gaps().reduce(f32::min)?;
    Some(((p / m - 1.0) * 100.0, spread))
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
        assert_eq!(format!("{:.0}", s.summary().kj), "0");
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
    fn reprise_a_la_cadence_du_bloc() {
        let ride = |asked: Option<u32>, cadence: f32| {
            let mut s = s();
            s.workout.steps[0].cadence = asked;
            for (c, secs) in [(60.0, 10), (40.0, 6), (cadence, 20)] {
                for _ in 0..secs * 4 {
                    s.tick(0.25, l(150.0, c));
                }
            }
            s.target()
        };
        assert_eq!(ride(Some(60), 59.0), Target::Erg(200));
        assert_eq!(ride(Some(60), 52.0), Target::Erg(100));
        // sans consigne, ou avec une cadence normale : le réglage
        assert_eq!(ride(None, 59.0), Target::Erg(100));
        assert_eq!(ride(Some(90), 66.0), Target::Erg(200));
    }

    #[test]
    fn cadence_figee_apres_un_arret() {
        let mut s = s();
        for (p, c, secs) in [(200.0, 90.0, 10), (0.0, 0.0, 10), (150.0, 0.0, 20)] {
            for _ in 0..secs * 4 {
                s.tick(0.25, l(p, c).plausible());
            }
        }
        assert_eq!((s.state, s.relieving, s.target()), (State::Running, false, Target::Erg(200)));
        // à l'arrêt, le 0 est vrai ; une cadence basse aussi
        assert_eq!(l(0.0, 0.0).plausible().cadence, Some(0.0));
        assert_eq!(l(150.0, 30.0).plausible().cadence, Some(30.0));
    }

    #[test]
    fn protection_reglable() {
        let ride = |guard: Guard, cadence: f32, secs: usize| {
            let mut s = Session { guard, ..s() };
            for n in 0..(10 + secs) * 4 {
                s.tick(0.25, l(200.0, if n < 40 { 90.0 } else { cadence }));
            }
            s.target()
        };
        let g = Guard { low: 40.0, delay: 8.0, keep: 70.0, ..Default::default() };
        assert_eq!(ride(g, 42.0, 20), Target::Erg(200), "au-dessus du seuil choisi");
        assert_eq!(ride(g, 38.0, 7), Target::Erg(200), "avant le délai choisi");
        assert_eq!(ride(g, 38.0, 10), Target::Erg(140));
        assert_eq!(ride(Guard { on: false, ..g }, 38.0, 20), Target::Erg(200));
        // la reprise suit le déclenchement, et un fichier modifié à la main reste raisonnable
        assert_eq!(Guard { low: 70.0, ..Default::default() }.valid().resume, 75.0);
        assert_eq!(Guard { keep: 0.0, delay: -1.0, ..Default::default() }.valid(), Guard { keep: 20.0, delay: 1.0, ..Default::default() });
    }

    #[test]
    fn rampe_finie_sans_protection() {
        let mut s = ride_test("Test FTP : rampe", |_| l(0.0, 0.0));
        s.guard.on = false;
        s.pos = s.workout.start_of(2) + 900.0;
        for _ in 0..40 {
            s.tick(0.25, l(120.0, 40.0));
        }
        assert_eq!(s.workout.locate(s.pos).unwrap().0, 3);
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
    fn comparaison_par_palier() {
        let mut s = Session::new(parse_json(crate::store::COMPARISON).unwrap(), 200.0);
        while s.state != State::Done {
            let p = s.planned().unwrap();
            // capteur faux pendant la mise en place de chaque palier : ne doit pas compter
            let settling = s.workout.locate(s.pos).unwrap().1 < 29.0;
            s.tick(0.25, Live { meter: Some(if settling { 0.0 } else { p * 0.9 }), ..l(p, 90.0) });
        }
        let v = s.levels();
        assert_eq!(v.iter().map(|l| l.0.round()).collect::<Vec<_>>(), [100.0, 120.0, 140.0, 160.0]);
        let (c, spread) = correction(&v).unwrap();
        assert!((c - 11.11).abs() < 0.1 && spread < 0.1, "{c} {spread}");
        assert!((correction(&[(100.0, 95.0), (200.0, 180.0)]).unwrap().1 - 5.0).abs() < 0.01);
        assert_eq!(correction(&[]), None);
        // sans capteur, ou capteur muet : aucun palier
        s.samples.iter_mut().for_each(|x| x.live.meter = Some(0.0));
        assert!(s.levels().is_empty());
        s.samples.iter_mut().for_each(|x| x.live.meter = None);
        assert!(s.levels().is_empty());
    }

    /// Pédale tout le test proposé par la bibliothèque, avec la puissance donnée par `f`.
    fn ride_test(name: &str, f: impl Fn(&Session) -> Live) -> Session {
        let list = crate::workout::parse_list(include_str!("../seances/bibliotheque.json")).unwrap();
        let mut s = Session::new(list.into_iter().find(|w| w.name == name).unwrap(), 200.0);
        for _ in 0..40_000 {
            let live = f(&s);
            s.tick(0.25, live);
        }
        s
    }

    #[test]
    fn test_ftp_rampe() {
        // suit la rampe jusqu'à 300 W, puis lâche : pédales arrêtées, ou cadence effondrée
        for end in [l(0.0, 0.0), l(120.0, 40.0)] {
            let s = ride_test("Test FTP : rampe", |s| {
                let p = s.planned().unwrap_or(0.0);
                if s.state == State::Running && s.workout.locate(s.pos).unwrap().0 == 2 && p >= 300.0 { end } else { l(p.max(60.0), 90.0) }
            });
            assert_eq!(s.state, State::Done, "la fin de la rampe est sautée");
            // la rampe prend 12 W par minute : meilleure minute à 294 W
            let (best, ftp) = s.estimate().unwrap();
            assert!((best - 294.0).abs() < 1.5 && (ftp - 220.5).abs() < 1.5, "{best} {ftp}");
            assert!(s.samples.len() < 45 * 60 - 200);
        }
    }

    #[test]
    fn test_ftp_sans_erg() {
        let ride = |name: &str| {
            ride_test(name, |s| match s.planned() {
                Some(p) => l(p, 90.0),
                // les 5 minutes d'ouverture, plus fortes, ne comptent pas
                None => l(if s.workout.locate(s.pos).is_some_and(|(i, _)| s.workout.steps[i].dur == 300.0) { 350.0 } else { 260.0 }, 90.0),
            })
        };
        for (name, ftp) in [("Test FTP : 20 min", 247.0), ("Test FTP : 2 × 8 min", 234.0), ("Test FTP : 1 h", 260.0)] {
            let s = ride(name);
            assert_eq!(s.estimate(), Some((260.0, ftp)), "{name}");
            // abandon avant la fin du premier effort : pas de résultat
            let mut short = Session::new(s.workout.clone(), 200.0);
            let first = s.workout.steps.iter().position(|x| x.kind == Kind::Free && x.dur >= s.workout.test.unwrap().secs as f32).unwrap();
            short.samples = s.samples.iter().filter(|x| x.pos < s.workout.start_of(first) + s.workout.steps[first].dur * 0.9).copied().collect();
            assert_eq!(short.estimate(), None, "{name}");
        }
        // séance ordinaire : jamais d'estimation
        assert_eq!(ride("Seuil 2 × 20").estimate(), None);
    }

    #[test]
    fn arret_au_debut_de_la_rampe() {
        let mut s = ride_test("Test FTP : rampe", |_| l(0.0, 0.0));
        s.pos = s.workout.start_of(2) + 60.0;
        s.tick(0.25, l(100.0, 90.0));
        for _ in 0..40 {
            s.tick(0.25, l(0.0, 0.0));
        }
        assert_eq!((s.state, s.workout.locate(s.pos).unwrap().0), (State::AutoPause, 2));
        // coupure du home trainer en haut de la rampe : le test n'est pas fini non plus
        s.pos = s.workout.start_of(2) + 900.0;
        s.tick(0.25, l(270.0, 90.0));
        for _ in 0..40 {
            s.tick(0.25, Live::default());
        }
        assert_eq!((s.state, s.workout.locate(s.pos).unwrap().0), (State::AutoPause, 2));
    }

    #[test]
    fn avertit_avant_le_changement_de_bloc() {
        let mut s = s();
        let mut seen = vec![];
        for _ in 0..260 {
            s.tick(0.25, l(150.0, 90.0));
            seen.push(s.ending());
        }
        seen.dedup();
        assert_eq!(seen, [None, Some(5), Some(4), Some(3), Some(2), Some(1), None]);
        s.pos = 58.0;
        assert_eq!(s.ending(), Some(2));
        s.toggle_pause();
        assert_eq!(s.ending(), None, "rien pendant une pause");
    }

    #[test]
    fn moyenne_des_5_dernieres_minutes() {
        let mut s = s();
        assert_eq!(s.recent(|x| x.live.power), None);
        s.samples = (0..900).map(|n| Sample { wall: n as f32, pos: 0.0, live: l(if n < 500 { 100.0 } else { 200.0 }, 90.0) }).collect();
        assert_eq!(s.recent(|x| x.live.power), Some(200.0));
        assert!((s.summary().power - 144.4).abs() < 0.1);
        assert_eq!(s.recent(|x| x.live.meter), None);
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
