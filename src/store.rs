//! Dossiers, réglages et petites fonctions système.
use crate::ble::Device;
use crate::session::Guard;
use crate::style::Look;
use crate::update::VERSION;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ftp: f32,
    /// La FTP a été saisie. Absent des réglages d'avant la 0.5.2, où elle l'était déjà.
    #[serde(default = "yes")]
    pub ftp_set: bool,
    /// Facultatif, en kg : sert seulement à afficher les W/kg.
    pub weight: Option<f32>,
    /// Facultative, en bpm : repères et couleurs du cardio.
    pub hr_max: Option<f32>,
    pub look: Look,
    /// Bips avant un changement de bloc.
    pub beep: bool,
    pub guard: Guard,
    /// Chercher une nouvelle version au démarrage.
    pub updates: bool,
    /// Dernière version lancée ; absente des réglages d'avant la 0.4.0.
    #[serde(default)]
    pub version: Option<String>,
    pub trainer: Option<Device>,
    pub heart: Option<Device>,
    pub meter: Option<Device>,
    /// Même home trainer par l'autre liaison (Wi-Fi ou Bluetooth), si la première tombe.
    pub secours: Option<Device>,
    /// Dossier des séances choisi ; sinon celui de l'appli.
    pub seances: Option<PathBuf>,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings { ftp: 250.0, ftp_set: false, weight: None, hr_max: None, look: Look::default(), beep: true, guard: Guard::default(), updates: true, version: Some(VERSION.into()), trainer: None, heart: None, meter: None, secours: None, seances: None }
    }
}

const WEIGHTS: std::ops::RangeInclusive<f32> = 30.0..=250.0;

const HR_MAX: std::ops::RangeInclusive<f32> = 100.0..=230.0;

/// FC max saisie ; rien si elle est vide ou invraisemblable.
pub fn parse_hr_max(s: &str) -> Option<f32> {
    s.parse().ok().filter(|h| HR_MAX.contains(h))
}

/// FC max à proposer après une séance : un record si elle est déjà réglée, sinon seulement
/// après un test, car une séance facile donnerait une valeur bien trop basse.
pub fn new_hr_max(seen: Option<f32>, set: Option<f32>, test: bool) -> Option<f32> {
    seen.filter(|s| HR_MAX.contains(s) && set.map_or(test, |m| *s > m))
}

/// Poids saisi, avec une virgule ou un point ; rien s'il est vide ou invraisemblable.
pub fn parse_weight(s: &str) -> Option<f32> {
    s.replace(',', ".").parse().ok().filter(|w| WEIGHTS.contains(w))
}

/// Dossier de l'appli dans `docs`. Celui de l'ancien nom, Moulinette, est renommé ; s'il est
/// bloqué (ouvert ailleurs), on continue dedans plutôt que de repartir sans réglages.
fn home(docs: &Path) -> PathBuf {
    let (new, old) = (docs.join("SimplyHomeRide"), docs.join("Moulinette"));
    if !new.exists() && old.exists() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

/// `Documents/SimplyHomeRide/<sub>`, créé au besoin.
pub fn dir(sub: &str) -> PathBuf {
    // Choisi une fois : le dossier ne doit pas changer pendant une séance.
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    let docs = || dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(|| ".".into());
    // Un autre dossier, pour essayer l'appli sans toucher à ses propres réglages.
    let chosen = || std::env::var_os("SIMPLYHOMERIDE_DOSSIER").map(PathBuf::from);
    let mut d = HOME.get_or_init(|| chosen().unwrap_or_else(|| home(&docs()))).clone();
    if !sub.is_empty() {
        d = d.join(sub);
    }
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Settings = std::fs::read_to_string(dir("").join("reglages.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !(50.0..=600.0).contains(&s.ftp) {
            s.ftp = 250.0;
        }
        s.weight = s.weight.filter(|w| WEIGHTS.contains(w));
        s.hr_max = s.hr_max.filter(|h| HR_MAX.contains(h));
        s.guard = s.guard.valid();
        s
    }
    /// Dans l'ordre de `ble::ROLES`.
    pub fn devices(&self) -> [Option<Device>; 3] {
        [self.trainer.clone(), self.heart.clone(), self.meter.clone()]
    }
    pub fn folder(&self) -> PathBuf {
        self.seances.clone().unwrap_or_else(|| dir("seances"))
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir("").join("reglages.json"), s);
        }
    }
}

/// Lancée par le bouton « Comparer les capteurs », donc absente de la liste des séances.
pub const COMPARISON: &str = include_str!("../seances/comparaison.json");

/// Les séances du dossier `d`, sans ses sous-dossiers.
pub fn files(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["json", "zwo"].contains(&e.to_ascii_lowercase().as_str()))
        })
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v
}

/// Copie un fichier dans le dossier des séances, sans jamais écraser.
pub fn import(p: &Path, d: &Path) -> Result<PathBuf, String> {
    if p.parent() == Some(d) {
        return Ok(p.into());
    }
    let to = free(d, &p.file_stem().unwrap_or_default().to_string_lossy(), &p.extension().unwrap_or_default().to_string_lossy());
    std::fs::copy(p, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// Premier nom libre dans `d` : `nom.json`, puis `nom 2.json`…
fn free(d: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut to = d.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while to.exists() {
        to = d.join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    to
}

/// Fichier d'une nouvelle séance, d'après son nom, sans ce que Windows refuse.
pub fn new_workout(d: &Path, name: &str) -> PathBuf {
    let stem: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let stem = stem.trim_matches([' ', '.']);
    free(d, if stem.is_empty() { "seance" } else { stem }, "json")
}

/// Écrit à côté puis renomme : une coupure ne peut pas abîmer le fichier précédent.
pub fn replace(p: &Path, content: &str) -> std::io::Result<()> {
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, content).and_then(|_| std::fs::rename(&tmp, p))
}

pub fn open(p: &Path) {
    let prog = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = std::process::Command::new(prog).arg(p).spawn();
}

include!(concat!(env!("OUT_DIR"), "/manuel.rs"));

/// Écrit sur le disque le manuel embarqué, pour le navigateur. Renvoie la page à ouvrir.
pub fn manual() -> std::io::Result<PathBuf> {
    write_manual(&dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("SimplyHomeRide").join("manuel"))
}

fn write_manual(d: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(d.join("films"))?;
    for (name, bytes) in MANUAL {
        std::fs::write(d.join(name), bytes)?;
    }
    Ok(d.join("index.html"))
}

/// Ouvre l'Explorateur avec ce fichier sélectionné.
pub fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(not(windows))]
    p.parent().into_iter().for_each(open);
}

/// Sans cela, une console apparaît un instant.
pub fn no_window(_c: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        _c.creation_flags(NO_WINDOW);
    }
}

/// Empêche l'écran de s'éteindre pendant la séance.
#[cfg(windows)]
pub fn keep_awake(on: bool) {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM_AND_DISPLAY: u32 = 0x1 | 0x2;
    unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM_AND_DISPLAY } else { CONTINUOUS }) };
}
#[cfg(not(windows))]
pub fn keep_awake(_: bool) {}

/// Bip court, sans attendre qu'il finisse.
#[cfg(windows)]
pub fn beep() {
    #[link(name = "kernel32")]
    extern "system" {
        fn Beep(hertz: u32, ms: u32) -> i32;
    }
    std::thread::spawn(|| unsafe { Beep(880, 120) });
}
#[cfg(not(windows))]
pub fn beep() {}

/// Le sélecteur de fichiers désactive la fenêtre. S'il ne répond jamais (un logiciel tiers peut
/// remplacer celui de Windows), l'appli serait bloquée : on la réactive.
#[cfg(windows)]
pub fn enable_window(hwnd: u64) {
    #[link(name = "user32")]
    extern "system" {
        fn EnableWindow(hwnd: isize, on: i32) -> i32;
    }
    unsafe { EnableWindow(hwnd as isize, 1) };
}
#[cfg(not(windows))]
pub fn enable_window(_: u64) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn poids_facultatif() {
        assert_eq!(parse_weight("72,5"), Some(72.5));
        assert_eq!(parse_weight("72."), Some(72.0));
        assert_eq!([parse_weight(""), parse_weight("7"), parse_weight("7,2,5")], [None; 3]);
        // réglages d'une version précédente, sans poids, bips ni protection
        let s: Settings = serde_json::from_str(r#"{"ftp":210.0}"#).unwrap();
        assert_eq!((s.ftp, s.weight, s.beep, s.guard), (210.0, None, true, Guard::default()));
        // FTP déjà saisie dans une ancienne version, à demander à la première installation
        assert!(s.ftp_set && !Settings::default().ftp_set);
        // « Quoi de neuf » s'ouvre après une mise à jour, pas à la première installation
        assert_eq!((s.version, Settings::default().version.as_deref()), (None, Some(VERSION)));
    }

    #[test]
    fn fc_max() {
        assert_eq!([parse_hr_max("185"), parse_hr_max("18"), parse_hr_max("")], [Some(185.0), None, None]);
        // déjà réglée : seul un record est proposé
        assert_eq!(new_hr_max(Some(188.0), Some(185.0), false), Some(188.0));
        assert_eq!(new_hr_max(Some(185.0), Some(185.0), true), None);
        // jamais réglée : seulement après un test
        assert_eq!(new_hr_max(Some(150.0), None, false), None);
        assert_eq!(new_hr_max(Some(182.0), None, true), Some(182.0));
        // parasite de la ceinture
        assert_eq!(new_hr_max(Some(240.0), Some(185.0), false), None);
    }

    /// Chaque film cité par la page est embarqué avec toutes ses images, et inversement.
    #[test]
    fn manuel_complet() {
        let d = std::env::temp_dir().join(format!("simplyhomeride-manuel-{}", std::process::id()));
        let page = fs::read_to_string(write_manual(&d).unwrap()).unwrap();
        let mut expected = vec!["index.html".to_string()];
        for film in page.split("data-film=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
            let steps = fs::read_to_string(d.join(format!("films/{film}.js"))).unwrap_or_else(|_| panic!("film {film} absent"));
            expected.push(format!("films/{film}.js"));
            expected.extend((1..=steps.matches("\"texte\"").count()).map(|n| format!("films/{film}-{n}.png")));
        }
        let mut embedded: Vec<String> = MANUAL.iter().map(|m| m.0.to_string()).collect();
        (expected.sort(), embedded.sort());
        assert_eq!(expected, embedded);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn nouvelle_seance_sans_ecraser() {
        let d = std::env::temp_dir().join(format!("simplyhomeride-seance-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = new_workout(&d, "Seuil 3/4 : dur ?");
        assert_eq!(p, d.join("Seuil 3-4 - dur -.json"));
        replace(&p, "a").unwrap();
        assert_eq!(new_workout(&d, "Seuil 3/4 : dur ?"), d.join("Seuil 3-4 - dur - 2.json"));
        replace(&p, "b").unwrap();
        assert_eq!((fs::read_to_string(&p).unwrap().as_str(), fs::read_dir(&d).unwrap().count()), ("b", 1));
        assert_eq!(new_workout(&d, ".."), d.join("seance.json"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn reprend_l_ancien_dossier() {
        let docs = std::env::temp_dir().join(format!("simplyhomeride-test-{}", std::process::id()));
        let (new, old) = (docs.join("SimplyHomeRide"), docs.join("Moulinette"));
        fs::create_dir_all(old.join("seances")).unwrap();
        fs::write(old.join("reglages.json"), "ftp").unwrap();
        // bloqué par un fichier ouvert : on reste dans l'ancien
        #[cfg(windows)]
        {
            let _open = fs::File::open(old.join("reglages.json")).unwrap();
            assert_eq!(home(&docs), old);
        }
        assert_eq!(home(&docs), new);
        assert_eq!(fs::read_to_string(new.join("reglages.json")).unwrap(), "ftp");
        assert!(new.join("seances").exists() && !old.exists());
        // les deux existent : le nouveau n'est jamais écrasé
        fs::create_dir_all(&old).unwrap();
        assert_eq!(home(&docs), new);
        assert!(new.join("reglages.json").exists());
        fs::remove_dir_all(&docs).unwrap();
    }
}
