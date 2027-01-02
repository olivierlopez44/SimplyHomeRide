//! Journal des événements, et fichier de diagnostic à transmettre. Rien n'est envoyé d'ici.
use crate::app::App;
use crate::ble::{Link, Role, ROLES};
use crate::diag::Radio;
use crate::{store, update};
use std::collections::HashMap;
use std::fmt::{Display, Write as _};
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const NAME: &str = "journal.txt";
/// Au-delà, le journal est mis de côté au lancement suivant.
const MAX: u64 = 500_000;
/// Lignes du journal reprises dans le fichier de diagnostic.
const LINES: usize = 2000;

struct Journal {
    file: File,
    errors: HashMap<String, Instant>,
}

static JOURNAL: OnceLock<Mutex<Journal>> = OnceLock::new();

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Appelé par `main` seulement : sans cela, rien n'est écrit, notamment pendant les tests.
pub fn open() {
    let path = store::dir("").join(NAME);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&path, path.with_file_name("journal-ancien.txt"));
    }
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = JOURNAL.set(Mutex::new(Journal { file, errors: HashMap::new() }));
    }
    note(format!("--- Lancement, version {}", update::VERSION));
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        note(format!("PLANTAGE : {p}"));
        usual(p);
    }));
}

pub fn note(what: impl Display) {
    if let Some(Ok(mut j)) = JOURNAL.get().map(Mutex::lock) {
        let _ = writeln!(j.file, "{} {what}", now());
    }
}

/// Un capteur absent échoue en boucle : la même erreur n'est écrite que toutes les 5 minutes.
pub fn error(what: impl Display) {
    let what = what.to_string();
    if let Some(Ok(mut j)) = JOURNAL.get().map(Mutex::lock) {
        if j.errors.get(&what).is_some_and(|t| t.elapsed() < Duration::from_secs(300)) {
            return;
        }
        j.errors.insert(what.clone(), Instant::now());
    }
    note(what);
}

/// Les dernières lignes d'un texte.
fn tail(s: &str, n: usize) -> &str {
    s.trim_end().rmatch_indices('\n').nth(n - 1).map_or(s, |(i, _)| &s[i + 1..])
}

fn windows() -> String {
    let mut c = std::process::Command::new("cmd");
    c.args(["/c", "ver"]);
    store::no_window(&mut c);
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

impl App {
    /// Ni poids, ni FC max, ni chemin de dossier : le fichier part chez quelqu'un d'autre.
    fn report(&self) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "SimplyHomeRide {} : diagnostic du {}", update::VERSION, now());
        let _ = writeln!(o, "{}", windows());
        let _ = writeln!(o, "Version installée : {} | démo : {}", if update::installed() { "oui" } else { "non, portable" }, self.demo);
        let _ = writeln!(o, "FTP : {:.0} W | {:?}", self.set.ftp, self.set.guard);

        let _ = writeln!(o, "\n== Capteurs choisis ==");
        for (r, d) in ROLES.into_iter().zip(self.set.devices()) {
            let name = d.map_or("aucun".into(), |d| format!("{} ({})", d.name, if d.wifi() { "Wi-Fi" } else { "Bluetooth" }));
            let link = &self.links[r as usize];
            let refused = r == Role::Trainer && *link == Link::Connected && !self.control;
            let _ = writeln!(o, "{r:?} : {name} | {link:?}{}", if refused { ", pilotage non accordé" } else { "" });
        }
        if let Some(d) = &self.set.secours {
            let _ = writeln!(o, "Secours : {}{}", d.name, if self.spare { " (utilisé)" } else { "" });
        }
        if let Some(e) = &self.ble_error {
            let _ = writeln!(o, "{e}");
        }

        if let Some(d) = &self.diag {
            for (radio, name) in [(Radio::Ble, "Bluetooth"), (Radio::Net, "Wi-Fi"), (Radio::Ant, "ANT+")] {
                let state = match &d.states[radio as usize] {
                    None => "démarrage",
                    Some(Ok(())) => "à l'écoute",
                    Some(Err(e)) => e,
                };
                let _ = writeln!(o, "\n== {name} : {state} ==");
                for e in d.seen.iter().filter(|e| e.seen.radio == radio) {
                    let s = &e.seen;
                    let _ = writeln!(
                        o,
                        "{} | {} | {} | vu il y a {} s | {} | {}",
                        s.name,
                        s.kind,
                        s.info,
                        s.at.elapsed().as_secs(),
                        e.values().text(),
                        e.error.as_deref().unwrap_or("")
                    );
                }
            }
            let _ = writeln!(o, "\n== Appareils Bluetooth non reconnus (nom, services annoncés) ==");
            for other in d.others.values() {
                let _ = writeln!(o, "{other}");
            }
        }

        let log = std::fs::read(store::dir("").join(NAME)).unwrap_or_default();
        let _ = writeln!(o, "\n== Journal ==\n{}", tail(&String::from_utf8_lossy(&log), LINES));
        o
    }

    pub fn write_report(&self) -> std::io::Result<PathBuf> {
        let when = chrono::Local::now().format("%Y-%m-%d_%Hh%M%S");
        let path = store::dir("").join(format!("diagnostic_{when}.txt"));
        // Marque UTF-8 : sans elle, certains lecteurs abîment les accents.
        std::fs::write(&path, format!("\u{feff}{}", self.report().replace('\n', "\r\n")))?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dernieres_lignes() {
        assert_eq!(tail("a\nb\nc\n", 2), "b\nc\n");
        assert_eq!(tail("a\nb\n", 2), "a\nb\n");
        assert_eq!(tail("", 2), "");
    }
}
