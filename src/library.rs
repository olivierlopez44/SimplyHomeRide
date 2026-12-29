//! Liste des séances : dossier de l'utilisateur et bibliothèque intégrée, avec filtres et tri.
use crate::store;
use crate::workout::{self, Workout};
use std::fmt;
use std::path::{Path, PathBuf};

pub struct Entry {
    /// Rien pour une séance de la bibliothèque.
    pub path: Option<PathBuf>,
    pub workout: Result<Workout, String>,
}

/// Les séances du dossier, puis la bibliothèque.
pub fn read(folder: &Path) -> Vec<Entry> {
    let library = workout::parse_list(include_str!("../seances/bibliotheque.json")).expect("bibliothèque intégrée");
    let mut list: Vec<Entry> =
        store::files(folder).into_iter().map(|p| Entry { workout: workout::load(&p), path: Some(p) }).collect();
    // Les premières versions copiaient quatre de ces séances dans le dossier : on ne les montre pas deux fois.
    list.retain(|e| !e.workout.as_ref().is_ok_and(|w| library.iter().any(|l| l.name == w.name && l.steps == w.steps)));
    list.extend(library.into_iter().map(|w| Entry { path: None, workout: Ok(w) }));
    list
}

pub const ALL: &str = "Toutes";
pub const MINE: &str = "Mes séances";

/// Choix proposés : tout, le dossier, puis chaque catégorie rencontrée.
pub fn categories(list: &[Entry]) -> Vec<String> {
    let mut v = vec![ALL.to_string(), MINE.to_string()];
    for c in list.iter().filter_map(|e| e.workout.as_ref().ok()?.category.as_ref()) {
        if !v.contains(c) {
            v.push(c.clone());
        }
    }
    v
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Span {
    All,
    Short,
    Medium,
    Long,
}
impl Span {
    pub const LIST: [Span; 4] = [Span::All, Span::Short, Span::Medium, Span::Long];
    fn has(self, seconds: f32) -> bool {
        match self {
            Span::All => true,
            Span::Short => seconds <= 3600.0,
            Span::Medium => seconds > 3600.0 && seconds <= 5400.0,
            Span::Long => seconds > 5400.0,
        }
    }
}
impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Span::All => "Toutes durées",
            Span::Short => "Jusqu'à 1 h",
            Span::Medium => "1 h à 1 h 30",
            Span::Long => "Plus de 1 h 30",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sort {
    Default,
    Duration,
    Load,
    Intensity,
}
impl Sort {
    pub const LIST: [Sort; 4] = [Sort::Default, Sort::Duration, Sort::Load, Sort::Intensity];
}
impl fmt::Display for Sort {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Sort::Default => "Tri : mes séances d'abord",
            Sort::Duration => "Tri : durée",
            Sort::Load => "Tri : charge (TSS)",
            Sort::Intensity => "Tri : intensité",
        })
    }
}

pub struct Filter {
    pub category: String,
    pub span: Span,
    pub sort: Sort,
}
impl Default for Filter {
    fn default() -> Self {
        Filter { category: ALL.into(), span: Span::All, sort: Sort::Default }
    }
}

impl Filter {
    fn keeps(&self, e: &Entry) -> bool {
        let w = e.workout.as_ref().ok();
        (match self.category.as_str() {
            ALL => true,
            MINE => e.path.is_some(),
            c => w.is_some_and(|w| w.category.as_deref() == Some(c)),
        }) && w.map_or(self.span == Span::All, |w| self.span.has(w.total()))
    }

    /// Séances à montrer, dans l'ordre : position dans `list` et (charge, intensité).
    /// Un test dépend de l'effort fourni : sans charge prévisible, il va à la fin comme un fichier illisible.
    pub fn apply(&self, list: &[Entry], ftp: f32) -> Vec<(usize, (f32, f32))> {
        let load = |e: &Entry| e.workout.as_ref().ok().filter(|w| w.test.is_none()).map_or((f32::MAX, f32::MAX), |w| w.load(ftp));
        let mut v: Vec<_> = list.iter().enumerate().filter(|(_, e)| self.keeps(e)).map(|(i, e)| (i, load(e))).collect();
        let key = |&(i, (tss, intensity)): &(usize, (f32, f32))| match self.sort {
            Sort::Default => 0.0,
            // Un fichier illisible va à la fin.
            Sort::Duration => list[i].workout.as_ref().map_or(f32::MAX, Workout::total),
            Sort::Load => tss,
            Sort::Intensity => intensity,
        };
        v.sort_by(|a, b| key(a).total_cmp(&key(b)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibliotheque_valide() {
        let list = read(Path::new("dossier-absent"));
        for e in &list {
            let w = e.workout.as_ref().unwrap();
            let (tss, i) = w.load(250.0);
            println!("{:10} {:32} {:4.0} min  TSS {tss:3.0}  {:3.0} %", w.category.as_deref().unwrap(), w.name, w.total() / 60.0, i * 100.0);
            assert!((2400.0..=7200.0).contains(&w.total()), "{} : durée", w.name);
            // Sous 50 tr/min, la protection anti-blocage couperait la résistance.
            assert!(w.steps.iter().all(|s| s.cadence.is_none_or(|c| c >= 60)), "{} : cadence", w.name);
        }
        let mut names: Vec<_> = list.iter().map(|e| &e.workout.as_ref().unwrap().name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), list.len());
    }

    #[test]
    fn filtre_et_tri() {
        let entry = |mine: bool, cat: &str, min: u32, p: u32| Entry {
            path: mine.then(PathBuf::new),
            workout: workout::parse_json(&format!(
                r#"{{"nom":"t"{cat},"blocs":[{{"type":"bloc","duree":"{min}:00","puissance":{p}}}]}}"#
            )),
        };
        let list = [
            entry(true, "", 90, 60),
            Entry { path: Some(PathBuf::new()), workout: Err("illisible".into()) },
            entry(false, r#","categorie":"Montagne""#, 61, 90),
            entry(false, r#","categorie":"PMA""#, 60, 80),
        ];
        let ids = |category: &str, span, sort| -> Vec<usize> {
            Filter { category: category.into(), span, sort }.apply(&list, 250.0).iter().map(|r| r.0).collect()
        };
        assert_eq!(categories(&list), [ALL, MINE, "Montagne", "PMA"]);
        assert_eq!(ids(ALL, Span::All, Sort::Default), [0, 1, 2, 3]);
        assert_eq!(ids(MINE, Span::All, Sort::Default), [0, 1]);
        assert_eq!(ids("Montagne", Span::All, Sort::Default), [2]);
        assert!(ids("Montagne", Span::Short, Sort::Default).is_empty());
        assert_eq!(ids(ALL, Span::Short, Sort::Default), [3]);
        assert_eq!(ids(ALL, Span::Medium, Sort::Default), [0, 2]);
        assert_eq!(ids(ALL, Span::All, Sort::Duration), [3, 2, 0, 1]);
        assert_eq!(ids(ALL, Span::All, Sort::Load), [0, 3, 2, 1]);
        assert_eq!(ids(ALL, Span::All, Sort::Intensity), [0, 3, 2, 1]);
    }

    #[test]
    fn anciens_exemples_pas_en_double() {
        let d = std::env::temp_dir().join(format!("simplyhomeride-liste-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let copy = |p: u32| {
            format!(
                r#"{{"nom":"Endurance 1 h","blocs":[{{"type":"rampe","duree":"10:00","de":45,"a":65}},
                {{"type":"bloc","duree":"42:00","puissance":{p},"cadence":90,"texte":"Respire par le nez si tu peux"}},
                {{"type":"rampe","duree":"8:00","de":60,"a":40}}]}}"#
            )
        };
        std::fs::write(d.join("copie.json"), copy(68)).unwrap();
        std::fs::write(d.join("modifiee.json"), copy(70)).unwrap();
        let mine: Vec<_> = read(&d).into_iter().filter_map(|e| e.path).collect();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(mine, [d.join("modifiee.json")]);
    }
}
