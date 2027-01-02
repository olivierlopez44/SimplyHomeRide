//! Séances : modèle interne, lecture JSON et import Zwift (.zwo).
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Puissance de `from` à `to` : fraction de FTP, ou watts si `abs`.
    Power { from: f32, to: f32, abs: bool },
    /// Pas de cible : home trainer en pente 0 %.
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub dur: f32,
    pub kind: Kind,
    pub cadence: Option<u32>,
    pub text: Option<String>,
}

impl Step {
    /// Cible en watts à la fraction `x` (0..1) du bloc.
    pub fn watts(&self, x: f32, ftp: f32) -> Option<f32> {
        match self.kind {
            Kind::Power { from, to, abs } => {
                let v = from + (to - from) * x.clamp(0.0, 1.0);
                Some(if abs { v } else { v * ftp })
            }
            Kind::Free => None,
        }
    }
    pub fn label(&self, ftp: f32) -> String {
        match (self.watts(0.0, ftp), self.watts(1.0, ftp)) {
            (Some(a), Some(b)) if (a - b).abs() < 1.0 => format!("{:.0} W", a),
            (Some(a), Some(b)) => format!("{:.0} → {:.0} W", a, b),
            _ => "libre".into(),
        }
    }
    /// La cible en % de FTP, pour un bloc écrit en watts.
    pub fn percent(&self, ftp: f32) -> String {
        match (self.watts(0.0, ftp), self.watts(1.0, ftp)) {
            (Some(a), Some(b)) if a == b => format!("{:.0} % FTP", a / ftp * 100.0),
            (Some(a), Some(b)) => format!("{:.0} → {:.0} %", a / ftp * 100.0, b / ftp * 100.0),
            _ => "libre".into(),
        }
    }
}

/// Durée affichée, à la seconde supérieure : `5:00`, `1:05:00`.
pub fn clock(s: f32) -> String {
    let s = s.max(0.0).ceil() as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Regroupe les motifs répétés : (nombre de fois, blocs du motif).
pub fn fold(steps: &[Step]) -> Vec<(usize, &[Step])> {
    /// Au-delà, mieux vaut montrer les répétitions à l'intérieur du motif.
    const LONGEST: usize = 6;
    let (mut out, mut i) = (vec![], 0);
    while i < steps.len() {
        let rest = &steps[i..];
        let (n, len) = (1..=LONGEST.min(rest.len()))
            .map(|l| (rest.chunks(l).take_while(|c| *c == &rest[..l]).count(), l))
            .max_by_key(|&(n, l)| ((n - 1) * l, std::cmp::Reverse(l)))
            .unwrap();
        out.push((n, &rest[..len]));
        i += n * len;
    }
    out
}

/// Test de FTP : meilleure moyenne sur `secs` secondes, multipliée par `factor`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FtpTest {
    #[serde(rename = "secondes")]
    pub secs: usize,
    #[serde(rename = "facteur")]
    pub factor: f32,
}

#[derive(Debug, Clone)]
pub struct Workout {
    pub name: String,
    pub description: String,
    pub category: Option<String>,
    pub test: Option<FtpTest>,
    pub steps: Vec<Step>,
}

impl Workout {
    pub fn total(&self) -> f32 {
        self.steps.iter().map(|s| s.dur).sum()
    }
    /// (index du bloc, secondes écoulées dans ce bloc)
    pub fn locate(&self, t: f32) -> Option<(usize, f32)> {
        let mut acc = 0.0;
        for (i, s) in self.steps.iter().enumerate() {
            if t < acc + s.dur {
                return Some((i, t - acc));
            }
            acc += s.dur;
        }
        None
    }
    pub fn start_of(&self, i: usize) -> f32 {
        self.steps[..i].iter().map(|s| s.dur).sum()
    }
    /// Charge théorique (TSS) et intensité, calculées sur la cible.
    pub fn load(&self, ftp: f32) -> (f32, f32) {
        let mut w = vec![];
        for s in &self.steps {
            let n = s.dur.round() as usize;
            for k in 0..n {
                w.push(s.watts(k as f32 / n as f32, ftp).unwrap_or(0.5 * ftp));
            }
        }
        let np = normalized_power(&w);
        let i = np / ftp;
        (w.len() as f32 / 36.0 * i * i, i)
    }
}

/// Puissance normalisée, à partir d'un point par seconde.
pub fn normalized_power(w: &[f32]) -> f32 {
    if w.is_empty() {
        return 0.0;
    }
    if w.len() < 30 {
        return w.iter().sum::<f32>() / w.len() as f32;
    }
    let mut sum: f64 = w[..30].iter().map(|x| *x as f64).sum();
    let mut acc = (sum / 30.0).powi(4);
    for i in 30..w.len() {
        sum += w[i] as f64 - w[i - 30] as f64;
        acc += (sum / 30.0).powi(4);
    }
    (acc / (w.len() - 29) as f64).powf(0.25) as f32
}

// ---------- JSON ----------

#[derive(Serialize, Deserialize)]
struct JWorkout {
    nom: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    categorie: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    test: Option<FtpTest>,
    blocs: Vec<JBloc>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Duree {
    Sec(f32),
    Txt(String),
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Unite {
    #[default]
    Ftp,
    Watts,
}
impl Unite {
    fn usual(&self) -> bool {
        *self == Unite::Ftp
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum JBloc {
    Bloc {
        duree: Duree,
        puissance: f32,
        #[serde(default, skip_serializing_if = "Unite::usual")]
        unite: Unite,
        #[serde(skip_serializing_if = "Option::is_none")]
        cadence: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        texte: Option<String>,
    },
    Rampe {
        duree: Duree,
        de: f32,
        a: f32,
        #[serde(default, skip_serializing_if = "Unite::usual")]
        unite: Unite,
        #[serde(skip_serializing_if = "Option::is_none")]
        cadence: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        texte: Option<String>,
    },
    Libre {
        duree: Duree,
        #[serde(skip_serializing_if = "Option::is_none")]
        cadence: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        texte: Option<String>,
    },
    Repeter {
        fois: u32,
        blocs: Vec<JBloc>,
    },
}

fn seconds(d: &Duree) -> Result<f32, String> {
    let v = match d {
        Duree::Sec(s) => *s,
        Duree::Txt(t) => {
            let mut acc = 0.0;
            for p in t.split(':') {
                let n: f32 = p.trim().parse().map_err(|_| format!("durée illisible : « {t} »"))?;
                acc = acc * 60.0 + n;
            }
            acc
        }
    };
    if v.is_finite() && v >= 1.0 {
        Ok(v)
    } else {
        Err("une durée doit être d'au moins 1 seconde".into())
    }
}

fn power(v: f32, u: Unite) -> Result<f32, String> {
    let max = if u == Unite::Ftp { 300.0 } else { 2000.0 };
    if !(0.0..=max).contains(&v) {
        return Err(match u {
            Unite::Ftp => format!("{v} % de FTP, c'est hors limites (ajoute \"unite\": \"watts\" si ce sont des watts)"),
            Unite::Watts => format!("{v} W, c'est hors limites"),
        });
    }
    Ok(if u == Unite::Ftp { v / 100.0 } else { v })
}

const MAX_STEPS: usize = 2000;

fn expand(blocs: &[JBloc], out: &mut Vec<Step>, depth: u32) -> Result<(), String> {
    if depth > 5 {
        return Err("trop de répétitions imbriquées".into());
    }
    for b in blocs {
        if out.len() > MAX_STEPS {
            return Err("séance trop longue".into());
        }
        match b {
            JBloc::Bloc { duree, puissance, unite, cadence, texte } => {
                let p = power(*puissance, *unite)?;
                out.push(Step {
                    dur: seconds(duree)?,
                    kind: Kind::Power { from: p, to: p, abs: *unite == Unite::Watts },
                    cadence: *cadence,
                    text: texte.clone(),
                });
            }
            JBloc::Rampe { duree, de, a, unite, cadence, texte } => out.push(Step {
                dur: seconds(duree)?,
                kind: Kind::Power { from: power(*de, *unite)?, to: power(*a, *unite)?, abs: *unite == Unite::Watts },
                cadence: *cadence,
                text: texte.clone(),
            }),
            JBloc::Libre { duree, cadence, texte } => {
                out.push(Step { dur: seconds(duree)?, kind: Kind::Free, cadence: *cadence, text: texte.clone() })
            }
            JBloc::Repeter { fois, blocs } => {
                for _ in 0..*fois {
                    expand(blocs, out, depth + 1)?;
                    if out.len() > MAX_STEPS {
                        return Err("séance trop longue".into());
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn parse_json(src: &str) -> Result<Workout, String> {
    build(serde_json::from_str(src.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?)
}

/// Plusieurs séances dans un tableau JSON.
pub fn parse_list(src: &str) -> Result<Vec<Workout>, String> {
    serde_json::from_str::<Vec<JWorkout>>(src).map_err(|e| e.to_string())?.into_iter().map(build).collect()
}

/// Le fichier JSON d'une séance : des groupes de blocs, chacun avec son nombre de répétitions.
pub fn write(name: &str, description: &str, category: &Option<String>, test: Option<FtpTest>, groups: &[(u32, Vec<Step>)]) -> String {
    let bloc = |s: &Step| {
        let (duree, cadence, texte) = (Duree::Txt(clock(s.dur)), s.cadence, s.text.clone());
        let Kind::Power { from, to, abs } = s.kind else { return JBloc::Libre { duree, cadence, texte } };
        let unite = if abs { Unite::Watts } else { Unite::Ftp };
        let v = |p: f32| if abs { p } else { (p * 10000.0).round() / 100.0 };
        if from == to {
            JBloc::Bloc { duree, puissance: v(from), unite, cadence, texte }
        } else {
            JBloc::Rampe { duree, de: v(from), a: v(to), unite, cadence, texte }
        }
    };
    let mut blocs = vec![];
    for (fois, steps) in groups {
        let inner = steps.iter().map(bloc);
        if *fois == 1 {
            blocs.extend(inner);
        } else {
            blocs.push(JBloc::Repeter { fois: *fois, blocs: inner.collect() });
        }
    }
    let j = JWorkout { nom: name.into(), description: description.into(), categorie: category.clone(), test, blocs };
    serde_json::to_string_pretty(&j).expect("séance en JSON")
}

fn build(j: JWorkout) -> Result<Workout, String> {
    let mut steps = vec![];
    expand(&j.blocs, &mut steps, 0)?;
    check(Workout { name: j.nom, description: j.description, category: j.categorie, test: j.test, steps })
}

fn check(w: Workout) -> Result<Workout, String> {
    if w.steps.is_empty() {
        return Err("la séance ne contient aucun bloc".into());
    }
    if w.test.is_some_and(|t| t.secs == 0 || !(0.0..=1.0).contains(&t.factor)) {
        return Err("test : « secondes » doit dépasser 0 et « facteur » être entre 0 et 1".into());
    }
    if w.total() > 12.0 * 3600.0 {
        return Err("la séance dépasse 12 heures".into());
    }
    Ok(w)
}

// ---------- ZWO ----------

pub fn parse_zwo(src: &str) -> Result<Workout, String> {
    let doc = roxmltree::Document::parse(src.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let text = |tag: &str| {
        doc.descendants().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).unwrap_or("").trim().to_string()
    };
    let root = doc.descendants().find(|n| n.has_tag_name("workout")).ok_or("pas de balise <workout>")?;
    let mut steps: Vec<Step> = vec![];
    for n in root.children().filter(|n| n.is_element()) {
        let get = |k: &str| -> Option<f32> {
            n.attributes().find(|a| a.name().eq_ignore_ascii_case(k)).and_then(|a| a.value().trim().parse::<f32>().ok()).filter(|v| v.is_finite())
        };
        let cadence = get("Cadence").map(|c| c as u32);
        let msg = n
            .children()
            .find(|c| c.tag_name().name().eq_ignore_ascii_case("textevent"))
            .and_then(|c| c.attribute("message"))
            .map(str::to_string);
        let p = |v: f32| v.clamp(0.0, 3.0);
        let mut push = |dur: f32, kind: Kind, cadence: Option<u32>, text: Option<String>| {
            if dur >= 1.0 {
                steps.push(Step { dur, kind, cadence, text });
            }
        };
        let dur = get("Duration").unwrap_or(0.0);
        let lo = get("PowerLow").or(get("Power")).unwrap_or(0.5);
        let hi = get("PowerHigh").or(get("Power")).unwrap_or(lo);
        let ramp = |a: f32, b: f32| Kind::Power { from: p(a), to: p(b), abs: false };
        match n.tag_name().name().to_ascii_lowercase().as_str() {
            "steadystate" => {
                let v = get("Power").unwrap_or((lo + hi) / 2.0);
                push(dur, ramp(v, v), cadence, msg)
            }
            // Les éditeurs ne s'accordent pas sur l'ordre low/high : on fixe le sens.
            "warmup" => push(dur, ramp(lo.min(hi), lo.max(hi)), cadence, msg),
            "cooldown" => push(dur, ramp(lo.max(hi), lo.min(hi)), cadence, msg),
            "ramp" => push(dur, ramp(lo, hi), cadence, msg),
            "freeride" | "maxeffort" => push(dur, Kind::Free, cadence, msg),
            "intervalst" => {
                let reps = get("Repeat").unwrap_or(1.0).clamp(0.0, 200.0) as u32;
                let on = get("OnPower").or(get("PowerOnHigh")).unwrap_or(1.0);
                let off = get("OffPower").or(get("PowerOffHigh")).unwrap_or(0.5);
                let coff = get("CadenceResting").map(|c| c as u32);
                for _ in 0..reps {
                    push(get("OnDuration").unwrap_or(0.0), ramp(on, on), cadence, msg.clone());
                    push(get("OffDuration").unwrap_or(0.0), ramp(off, off), coff, None);
                }
            }
            _ => {}
        }
    }
    let name = text("name");
    check(Workout { name: if name.is_empty() { "Séance Zwift".into() } else { name }, description: text("description"), category: None, test: None, steps })
}

pub fn load(path: &Path) -> Result<Workout, String> {
    let src = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("zwo") => parse_zwo(&src),
        _ => parse_json(&src),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_repetition_et_unites() {
        let w = parse_json(r#"{"nom":"t","blocs":[
            {"type":"rampe","duree":"10:00","de":50,"a":75},
            {"type":"repeter","fois":3,"blocs":[
              {"type":"bloc","duree":30,"puissance":280,"unite":"watts"},
              {"type":"libre","duree":"0:30"}]}]}"#).unwrap();
        assert_eq!(w.steps.len(), 7);
        assert_eq!(w.total(), 780.0);
        assert_eq!(w.steps[0].watts(0.5, 200.0), Some(125.0));
        assert_eq!(w.steps[1].watts(0.5, 200.0), Some(280.0));
        assert_eq!(w.steps[2].watts(0.5, 200.0), None);
        assert_eq!(w.locate(601.0), Some((1, 1.0)));
        assert_eq!(w.locate(780.0), None);
    }

    #[test]
    fn json_refuse_les_erreurs() {
        assert!(parse_json(r#"{"nom":"t","blocs":[]}"#).is_err());
        assert!(parse_json(r#"{"nom":"t","blocs":[{"type":"bloc","duree":60,"puissance":900}]}"#).is_err());
        assert!(parse_json(r#"{"nom":"t","blocs":[{"type":"bloc","duree":"abc","puissance":90}]}"#).is_err());
        assert!(parse_json(r#"{"nom":"t","blocs":[{"type":"repeter","fois":4000000000,"blocs":[{"type":"bloc","duree":60,"puissance":90}]}]}"#).is_err());
    }

    #[test]
    fn zwo() {
        let w = parse_zwo(r#"<workout_file><name>Z</name><workout>
            <Warmup Duration="600" PowerLow="0.25" PowerHigh="0.75"/>
            <IntervalsT Repeat="2" OnDuration="60" OffDuration="30" OnPower="1.2" OffPower="0.5" Cadence="100"/>
            <Cooldown Duration="300" PowerLow="0.75" PowerHigh="0.25"/></workout></workout_file>"#).unwrap();
        assert_eq!(w.steps.len(), 6);
        assert_eq!(w.steps[5].kind, Kind::Power { from: 0.75, to: 0.25, abs: false });
        assert_eq!(w.steps[1].cadence, Some(100));
        assert_eq!(w.steps[2].cadence, None);
    }

    #[test]
    fn puissance_normalisee_constante() {
        assert!((normalized_power(&vec![200.0; 600]) - 200.0).abs() < 0.1);
    }
}
