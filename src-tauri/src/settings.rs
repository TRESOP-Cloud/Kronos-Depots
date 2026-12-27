use crate::limit::Wait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub root: String,
    pub user: String,
    pub method: String,
    pub lang: String,
    pub picks: Vec<String>,
    pub notice_read: bool,
    pub used: bool,
    pub game_lang: String,
    pub wait: Option<Wait>,
}

pub fn home() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("KronosInstaller")
}

pub fn load(home: &Path) -> Settings {
    std::fs::read(home.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(home: &Path, s: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(home)?;
    let tmp = home.join("settings.json.new");
    std::fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
    std::fs::rename(&tmp, home.join("settings.json"))
}
