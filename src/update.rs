//! Mise à jour : dernière version publiée sur GitHub, et son installation.
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Nouveautés de chaque version, la plus récente d'abord.
pub const NEWS: &str = include_str!("../CHANGELOG.md");
const LATEST: &str = "https://api.github.com/repos/olivierlopez44/SimplyHomeRide/releases/latest";
/// Rien n'est ouvert ni installé depuis une autre adresse.
const SITE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/");

#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub version: String,
    pub page: String,
    setup: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    browser_download_url: String,
}

fn numbers(v: &str) -> Option<Vec<u32>> {
    v.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect()
}

fn newer(json: &[u8], current: &str) -> Option<Update> {
    let r: Release = serde_json::from_slice(json).ok()?;
    if numbers(&r.tag_name)? <= numbers(current)? {
        return None;
    }
    let setup = r.assets.into_iter().map(|a| a.browser_download_url).find(|u| u.ends_with("-setup.exe"))?;
    (setup.starts_with(SITE) && r.html_url.starts_with(SITE)).then(|| Update {
        version: r.tag_name.trim_start_matches('v').into(),
        page: r.html_url,
        setup,
    })
}

/// curl est fourni avec Windows 10 et 11 ; il vérifie le certificat et refuse un fichier incomplet.
fn curl(url: &str, secs: u32, to: Option<&Path>) -> Result<Vec<u8>, String> {
    let exe = std::env::var_os("SystemRoot").map_or("curl".into(), |r| PathBuf::from(r).join("System32").join("curl.exe"));
    let mut c = Command::new(exe);
    c.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--max-time", &secs.to_string()]);
    if let Some(p) = to {
        c.arg("--output").arg(p);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(NO_WINDOW);
    }
    let out = c.arg(url).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

/// Version plus récente que celle-ci. Sans connexion, on n'en parle pas.
pub fn check() -> Option<Update> {
    newer(&curl(LATEST, 15, None).ok()?, VERSION)
}

/// L'appli a été installée ; la version portable, elle, se remplace à la main.
pub fn installed() -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name("uninstall.exe").exists())
}

pub fn download(u: &Update) -> Result<PathBuf, String> {
    let to = std::env::temp_dir().join("SimplyHomeRide-setup.exe");
    curl(&u.setup, 600, Some(&to)).map(|_| to)
}

/// Installe sans question, sans recréer les raccourcis, puis relance l'appli.
pub fn install(setup: &Path) -> Result<(), String> {
    Command::new(setup).args(["/P", "/R", "/NS"]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, site: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"{SITE}tag/{tag}","assets":[
            {{"browser_download_url":"{site}download/{tag}/simplyhomeride-{tag}-windows-portable.exe"}},
            {{"browser_download_url":"{site}download/{tag}/simplyhomeride_x64-setup.exe"}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn version_plus_recente() {
        let u = newer(&release("v0.10.0", SITE), "0.9.1").unwrap();
        assert_eq!(u.version, "0.10.0");
        assert!(u.setup.ends_with("-setup.exe"));
        for old in ["v0.9.1", "v0.9.0", "v0.10.0-beta", "test"] {
            assert_eq!(newer(&release(old, SITE), "0.9.1"), None, "{old}");
        }
        assert_eq!(newer(&release("v1.0.0", "https://example.com/"), "0.9.1"), None, "autre site");
        assert_eq!(newer(b"{\"message\":\"Not Found\"}", "0.9.1"), None);
    }

    #[test]
    fn nouveautes_a_jour() {
        let first = NEWS.lines().find_map(|l| l.strip_prefix("## "));
        assert_eq!(first, Some(VERSION), "ajoute la version de Cargo.toml en tête de CHANGELOG.md");
    }
}
