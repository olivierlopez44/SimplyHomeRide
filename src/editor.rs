//! Création et modification d'une séance : la saisie, telle que tapée, et sa conversion en blocs.
use crate::workout::{self, clock, FtpTest, Kind, Step, Workout};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Steady,
    Ramp,
    Free,
}
impl Shape {
    pub const LIST: [Shape; 3] = [Shape::Steady, Shape::Ramp, Shape::Free];
}
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Shape::Steady => "Constant",
            Shape::Ramp => "Progressif",
            Shape::Free => "Libre",
        })
    }
}

/// Un bloc en cours de saisie : les textes restent ce que l'utilisateur a tapé.
#[derive(Debug, Clone)]
pub struct Line {
    pub shape: Shape,
    pub dur: String,
    pub from: String,
    pub to: String,
    pub watts: bool,
    pub cadence: String,
    pub text: String,
}

fn show(v: f32) -> String {
    format!("{}", (v * 100.0).round() / 100.0).replace('.', ",")
}

fn number(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse().ok()
}

/// « 5 » et « 5:00 » font cinq minutes, « 0:30 » trente secondes.
fn seconds(s: &str) -> Option<f32> {
    let parts: Vec<u32> = s.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let total = match parts[..] {
        [m] => m.checked_mul(60)?,
        [m, s] if s < 60 => m.checked_mul(60)?.checked_add(s)?,
        [h, m, s] if m < 60 && s < 60 => h.checked_mul(3600)?.checked_add(m * 60 + s)?,
        _ => return None,
    };
    (total > 0).then_some(total as f32)
}

impl Line {
    fn new(shape: Shape, dur: &str, from: &str, to: &str) -> Self {
        Line { shape, dur: dur.into(), from: from.into(), to: to.into(), watts: false, cadence: String::new(), text: String::new() }
    }

    fn read(s: &Step) -> Self {
        let (shape, from, to, watts) = match s.kind {
            Kind::Power { from, to, abs } => {
                let unit = if abs { 1.0 } else { 100.0 };
                (if from == to { Shape::Steady } else { Shape::Ramp }, show(from * unit), show(to * unit), abs)
            }
            Kind::Free => (Shape::Free, "50".into(), "50".into(), false),
        };
        Line { shape, dur: clock(s.dur), from, to, watts, cadence: s.cadence.map_or(String::new(), |c| c.to_string()), text: s.text.clone().unwrap_or_default() }
    }

    pub fn step(&self) -> Result<Step, &'static str> {
        let dur = seconds(&self.dur).ok_or("Durée : 5:00 ou 0:30")?;
        let power = |s: &str| {
            let (max, unit, error) = if self.watts { (2000.0, 1.0, "De 0 à 2000 W") } else { (300.0, 100.0, "De 0 à 300 %") };
            number(s).filter(|v| (0.0..=max).contains(v)).map(|v| v / unit).ok_or(error)
        };
        let kind = match self.shape {
            Shape::Free => Kind::Free,
            Shape::Steady => power(&self.from).map(|p| Kind::Power { from: p, to: p, abs: self.watts })?,
            Shape::Ramp => Kind::Power { from: power(&self.from)?, to: power(&self.to)?, abs: self.watts },
        };
        let cadence = match self.cadence.trim() {
            "" => None,
            c => Some(c.parse().ok().filter(|c| (20..=250).contains(c)).ok_or("Cadence : 20 à 250")?),
        };
        Ok(Step { dur, kind, cadence, text: Some(self.text.trim().to_string()).filter(|t| !t.is_empty()) })
    }

    /// Change d'unité en gardant le même effort.
    fn convert(&mut self, ftp: f32) {
        let k = if self.watts { 100.0 / ftp } else { ftp / 100.0 };
        for s in [&mut self.from, &mut self.to] {
            if let Some(v) = number(s) {
                *s = format!("{:.0}", v * k);
            }
        }
        self.watts = !self.watts;
    }
}

/// Un bloc seul, ou un groupe de blocs répété.
#[derive(Debug, Clone)]
pub struct Item {
    /// Nombre de répétitions saisi ; rien pour un bloc seul.
    pub times: Option<String>,
    pub lines: Vec<Line>,
}

impl Item {
    fn one(l: Line) -> Self {
        Item { times: None, lines: vec![l] }
    }
    fn intervals() -> Self {
        Item { times: Some("4".into()), lines: vec![Line::new(Shape::Steady, "4:00", "100", "100"), Line::new(Shape::Steady, "3:00", "55", "55")] }
    }
    pub fn count(&self) -> Result<u32, &'static str> {
        self.times.as_ref().map_or(Ok(1), |t| t.parse().ok().filter(|n| (1..=200).contains(n)).ok_or("De 1 à 200 fois"))
    }
}

#[derive(Debug, Clone)]
pub enum Field {
    Shape(Shape),
    Dur(String),
    From(String),
    To(String),
    Unit,
    Cadence(String),
    Text(String),
}

/// Une modification. Les positions sont celles de l'élément, puis du bloc dans son groupe ;
/// sans bloc, c'est l'élément entier.
#[derive(Debug, Clone)]
pub enum Edit {
    Name(String),
    Description(String),
    Set(usize, usize, Field),
    Times(usize, String),
    Repeat(usize),
    Move(usize, Option<usize>, bool),
    Copy(usize, Option<usize>),
    Remove(usize, Option<usize>),
    /// Ajoute un bloc à la fin du groupe.
    Extend(usize),
    AddBlock,
    AddIntervals,
}

pub struct Editor {
    pub name: String,
    pub description: String,
    category: Option<String>,
    test: Option<FtpTest>,
    pub items: Vec<Item>,
    /// Fichier à remplacer ; rien pour une nouvelle séance ou une copie.
    pub path: Option<PathBuf>,
    /// Nom de la séance copiée.
    pub copied: Option<String>,
    pub changed: bool,
    /// On a demandé à sortir sans avoir enregistré.
    pub leaving: bool,
    pub error: Option<String>,
}

impl Editor {
    /// Un modèle à adapter : échauffement, intervalles, retour au calme.
    pub fn new() -> Self {
        Editor {
            name: String::new(),
            description: String::new(),
            category: None,
            test: None,
            items: vec![
                Item::one(Line::new(Shape::Ramp, "10:00", "50", "75")),
                Item::intervals(),
                Item::one(Line::new(Shape::Ramp, "5:00", "60", "40")),
            ],
            path: None,
            copied: None,
            changed: false,
            leaving: false,
            error: None,
        }
    }

    /// `path` : le fichier de l'utilisateur. Seul un `.json` est remplacé ; sinon on en fait une copie.
    pub fn open(w: &Workout, path: Option<PathBuf>) -> Self {
        let path = path.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")));
        let items = workout::fold(&w.steps).into_iter().map(|(n, steps)| Item {
            times: (n > 1).then(|| n.to_string()),
            lines: steps.iter().map(Line::read).collect(),
        });
        Editor {
            name: if path.is_some() { w.name.clone() } else { format!("{} (à moi)", w.name) },
            description: w.description.clone(),
            category: w.category.clone(),
            test: w.test,
            items: items.collect(),
            copied: path.is_none().then(|| w.name.clone()),
            path,
            ..Editor::new()
        }
    }

    pub fn apply(&mut self, e: Edit, ftp: f32) {
        (self.changed, self.leaving, self.error) = (true, false, None);
        let digits = |s: String, more: &str, max: usize| -> String { s.chars().filter(|c| c.is_ascii_digit() || more.contains(*c)).take(max).collect() };
        match e {
            Edit::Name(s) => self.name = s.chars().take(80).collect(),
            Edit::Description(s) => self.description = s,
            Edit::Set(i, j, f) => {
                let Some(l) = self.items.get_mut(i).and_then(|i| i.lines.get_mut(j)) else { return };
                match f {
                    Field::Shape(s) => l.shape = s,
                    Field::Dur(s) => l.dur = digits(s, ":", 8),
                    Field::From(s) => l.from = digits(s, ",.", 6),
                    Field::To(s) => l.to = digits(s, ",.", 6),
                    Field::Unit => l.convert(ftp),
                    Field::Cadence(s) => l.cadence = digits(s, "", 3),
                    Field::Text(s) => l.text = s,
                }
            }
            Edit::Times(i, s) => self.items[i].times = Some(digits(s, "", 3)),
            Edit::Repeat(i) => self.items[i].times = Some("2".into()),
            Edit::Move(i, None, up) => shift(&mut self.items, i, up),
            Edit::Move(i, Some(j), up) => shift(&mut self.items[i].lines, j, up),
            Edit::Copy(i, None) => self.items.insert(i + 1, self.items[i].clone()),
            Edit::Copy(i, Some(j)) => {
                let l = self.items[i].lines[j].clone();
                self.items[i].lines.insert(j + 1, l);
            }
            Edit::Remove(i, Some(j)) if self.items[i].lines.len() > 1 => {
                self.items[i].lines.remove(j);
            }
            Edit::Remove(i, _) => {
                self.items.remove(i);
            }
            Edit::Extend(i) => self.items[i].lines.push(Line::new(Shape::Steady, "5:00", "65", "65")),
            Edit::AddBlock => self.items.push(Item::one(Line::new(Shape::Steady, "5:00", "65", "65"))),
            Edit::AddIntervals => self.items.push(Item::intervals()),
        }
    }

    /// Les blocs valides, pour l'aperçu pendant la saisie.
    pub fn steps(&self) -> Vec<Step> {
        let item = |i: &Item| {
            let steps: Vec<Step> = i.lines.iter().filter_map(|l| l.step().ok()).collect();
            let n = steps.len() * i.count().unwrap_or(1) as usize;
            steps.into_iter().cycle().take(n).collect::<Vec<_>>()
        };
        self.items.iter().flat_map(item).collect()
    }

    /// Le fichier à écrire, relu comme le sera la séance.
    pub fn json(&self) -> Result<String, String> {
        if self.name.trim().is_empty() {
            return Err("Donne un nom à la séance.".into());
        }
        let mut groups = vec![];
        for i in &self.items {
            groups.push((i.count()?, i.lines.iter().map(Line::step).collect::<Result<Vec<_>, _>>()?));
        }
        let json = workout::write(self.name.trim(), self.description.trim(), &self.category, self.test, &groups);
        workout::parse_json(&json)?;
        Ok(json)
    }
}

fn shift<T>(v: &mut [T], i: usize, up: bool) {
    let to = if up { i.wrapping_sub(1) } else { i + 1 };
    if i < v.len() && to < v.len() {
        v.swap(i, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use std::path::Path;

    /// Ouvrir puis enregistrer ne change rien à la séance, et les répétitions sont regroupées.
    #[test]
    fn aller_retour_de_la_bibliotheque() {
        for e in library::read(Path::new("dossier-absent")) {
            let w = e.workout.unwrap();
            let ed = Editor::open(&w, Some("a.json".into()));
            let back = workout::parse_json(&ed.json().unwrap()).unwrap();
            assert_eq!((&back.name, &back.description, &back.category, back.test), (&w.name, &w.description, &w.category, w.test));
            assert_eq!(back.steps, w.steps, "{}", w.name);
            assert_eq!(ed.steps(), w.steps, "{}", w.name);
            println!("{:32} {:3} blocs, {:2} lignes", w.name, w.steps.len(), ed.items.iter().map(|i| i.lines.len()).sum::<usize>());
        }
    }

    #[test]
    fn saisie() {
        assert_eq!(["5", "5:30", "0:30", "1:05:00"].map(seconds), [Some(300.0), Some(330.0), Some(30.0), Some(3900.0)]);
        assert_eq!(["", "0", "5:75", "1:2:3:4", "99999999"].map(seconds), [None; 5]);

        let mut e = Editor::new();
        assert!(e.json().is_err(), "sans nom");
        e.apply(Edit::Name("Test".into()), 200.0);
        assert!(e.json().is_ok() && e.changed);
        // même effort dans l'autre unité, puis retour
        e.apply(Edit::Set(1, 0, Field::Unit), 200.0);
        assert_eq!((e.items[1].lines[0].from.as_str(), e.items[1].lines[0].watts), ("200", true));
        e.apply(Edit::Set(1, 0, Field::Unit), 200.0);
        assert_eq!(e.items[1].lines[0].from, "100");
        for bad in [Field::Dur("".into()), Field::From("400".into()), Field::Cadence("5".into())] {
            let good = e.items.clone();
            e.apply(Edit::Set(1, 0, bad.clone()), 200.0);
            assert!(e.json().is_err(), "{bad:?}");
            e.items = good;
        }
        e.apply(Edit::Times(1, "".into()), 200.0);
        assert!(e.json().is_err());
    }

    #[test]
    fn deplacer_copier_supprimer() {
        let mut e = Editor::new();
        let first = |e: &Editor| e.items.iter().map(|i| i.lines[0].from.clone()).collect::<Vec<_>>();
        e.apply(Edit::Move(0, None, true), 200.0);
        assert_eq!(first(&e), ["50", "100", "60"]);
        e.apply(Edit::Move(0, None, false), 200.0);
        assert_eq!(first(&e), ["100", "50", "60"]);
        e.apply(Edit::Copy(2, None), 200.0);
        e.apply(Edit::Move(0, Some(0), false), 200.0);
        assert_eq!(first(&e), ["55", "50", "60", "60"]);
        // le dernier bloc d'un groupe emporte le groupe
        e.apply(Edit::Remove(0, Some(0)), 200.0);
        assert_eq!(e.items.len(), 4);
        e.apply(Edit::Remove(0, Some(0)), 200.0);
        assert_eq!(first(&e), ["50", "60", "60"]);
        for _ in 0..3 {
            e.apply(Edit::Remove(0, None), 200.0);
        }
        e.name = "vide".into();
        assert!(e.json().is_err());
    }
}
