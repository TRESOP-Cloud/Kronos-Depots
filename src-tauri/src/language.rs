use crate::{depots, place, records, Fail};
use std::path::{Path, PathBuf};

pub const ENGLISH: &str = "en";

const NAMES: &[(&str, &str)] = &[
    (ENGLISH, "english"),
    ("it", "italian"),
    ("es", "spanish"),
    ("mx", "latam"),
    ("fr", "french"),
    ("de", "german"),
    ("pl", "polish"),
    ("br", "brazilian"),
    ("ru", "russian"),
    ("ar", "arabic"),
    ("ko", "koreana"),
    ("ja", "japanese"),
    ("zh", "schinese"),
    ("tw", "tchinese"),
    ("th", "thai"),
];

const ALSO: &[(&str, &str)] = &[("ko", "korean")];

#[derive(Debug, Clone, PartialEq)]
pub enum Forced {
    Missing,
    Known(&'static str),
    Other(String),
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("steam_settings").join("force_language.txt")
}

pub fn name_of(id: &str) -> Option<&'static str> {
    NAMES.iter().find(|n| n.0 == id).map(|n| n.1)
}

pub fn read(dir: &Path) -> Forced {
    let raw = match std::fs::read(path(dir)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Forced::Missing,
        Err(e) => return Forced::Other(e.to_string()),
    };
    let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').trim().to_string();
    match NAMES.iter().chain(ALSO).find(|n| n.1.eq_ignore_ascii_case(&text)) {
        Some(n) => Forced::Known(n.0),
        None => Forced::Other(text.chars().take(40).collect()),
    }
}

pub fn set(dir: &Path, id: &str) -> Result<(), Fail> {
    let fail = |e: std::io::Error| Fail::with("language_write", &[&e.to_string()]);
    let name = name_of(id).ok_or(Fail::new("language_other"))?;
    let p = path(dir);
    match read(dir) {
        Forced::Other(_) => return Err(Fail::new("language_other")),
        Forced::Missing if id == ENGLISH => return Ok(()),
        _ => {}
    }
    if id == ENGLISH {
        return std::fs::remove_file(&p).map_err(fail);
    }
    if std::fs::read(&p).is_ok_and(|old| old == name.as_bytes()) {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("steam_settings")).map_err(fail)?;
    std::fs::write(&p, name).map_err(fail)
}

pub fn carry_over(from: &Path, to: &Path) {
    if !matches!(read(from), Forced::Known(_)) {
        return;
    }
    match read(to) {
        Forced::Known(_) => {
            let _ = std::fs::remove_file(path(from));
        }
        Forced::Missing => {
            let _ = std::fs::create_dir_all(to.join("steam_settings"));
            let _ = std::fs::rename(path(from), path(to));
        }
        Forced::Other(_) => {}
    }
    let _ = std::fs::remove_dir(from.join("steam_settings"));
}

pub fn installed(dir: &Path) -> Vec<&'static str> {
    let done = records::finished(dir);
    depots::LANGS.iter().filter(|l| records::item_done(dir, &done, l.depots)).map(|l| l.id).collect()
}

pub fn wanted(picked: Option<&str>, now: &Forced, saved: &str, installed: &[&'static str]) -> &'static str {
    let have = |id: &str| installed.iter().copied().find(|i| *i == id);
    if let Some(id) = picked.and_then(have) {
        return id;
    }
    if let Forced::Known(id) = now {
        if *id == ENGLISH {
            return ENGLISH;
        }
        if let Some(id) = have(id) {
            return id;
        }
    }
    if let Some(id) = have(saved) {
        return id;
    }
    match installed {
        [only] if saved.is_empty() => only,
        _ => ENGLISH,
    }
}

pub fn settle(base: &Path, picked: Option<&str>, saved: &str) -> Result<&'static str, Fail> {
    let dir = place::game(base);
    let now = read(&dir);
    let have = installed(base);
    if let Forced::Known(id) = now {
        if picked.is_none() && id != saved && !have.contains(&id) {
            return Ok(id);
        }
    }
    let id = wanted(picked, &now, saved, &have);
    if now == Forced::Missing && id == ENGLISH {
        return Ok(id);
    }
    set(&dir, id).map(|_| id)
}

pub fn ahead(base: &Path, picks: &[String], saved: &str) -> Result<&'static str, Fail> {
    let dir = place::game(base);
    let mut have = installed(base);
    have.extend(depots::LANGS.iter().map(|l| l.id).filter(|l| picks.iter().any(|p| p == l)));
    let id = wanted(single_pick(picks), &read(&dir), saved, &have);
    if id == ENGLISH {
        return Ok(id);
    }
    set(&dir, id).map(|_| id)
}

pub fn single_pick(picks: &[String]) -> Option<&str> {
    let mut l = picks.iter().filter(|p| depots::LANGS.iter().any(|l| l.id == p.as_str()));
    match (l.next(), l.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_language_has_a_name() {
        assert_eq!(NAMES.len(), depots::LANGS.len() + 1);
        assert!(depots::LANGS.iter().all(|l| name_of(l.id).is_some()));
    }

    #[test]
    fn the_right_language_is_chosen() {
        let (m, it, es) = (Forced::Missing, Forced::Known("it"), Forced::Known("es"));
        assert_eq!(wanted(Some("it"), &m, "", &["it"]), "it");
        assert_eq!(wanted(Some("it"), &es, "es", &["it", "es"]), "it");
        assert_eq!(wanted(Some("it"), &m, "", &[]), "en");
        assert_eq!(wanted(None, &it, "", &["it", "es"]), "it");
        assert_eq!(wanted(None, &it, "it", &[]), "en");
        assert_eq!(wanted(None, &m, "it", &["it", "es"]), "it");
        assert_eq!(wanted(None, &m, "", &["it"]), "it");
        assert_eq!(wanted(None, &m, "", &["it", "es"]), "en");
        assert_eq!(wanted(None, &m, "en", &["it"]), "en");
        assert_eq!(wanted(None, &Forced::Known("en"), "it", &["it"]), "en");
    }

    #[test]
    fn only_its_own_file_is_touched() {
        let dir = std::env::temp_dir().join(format!("language_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        set(&dir, ENGLISH).unwrap();
        assert!(!dir.exists());
        set(&dir, "it").unwrap();
        assert_eq!(std::fs::read(path(&dir)).unwrap(), b"italian");
        let other = dir.join("steam_settings").join("force_steamid.txt");
        std::fs::write(&other, "1").unwrap();
        std::fs::write(path(&dir), "\u{feff}Italian\r\n").unwrap();
        assert_eq!(read(&dir), Forced::Known("it"));
        set(&dir, "it").unwrap();
        assert_eq!(std::fs::read(path(&dir)).unwrap(), b"italian");
        set(&dir, "ko").unwrap();
        assert_eq!(std::fs::read(path(&dir)).unwrap(), b"koreana");
        std::fs::write(path(&dir), "korean").unwrap();
        assert_eq!(read(&dir), Forced::Known("ko"));
        set(&dir, "ko").unwrap();
        assert_eq!(std::fs::read(path(&dir)).unwrap(), b"koreana");
        std::fs::write(path(&dir), "korean").unwrap();
        set(&dir, ENGLISH).unwrap();
        assert!(!path(&dir).exists());
        for odd in ["", "klingon"] {
            std::fs::write(path(&dir), odd).unwrap();
            assert_eq!(set(&dir, "it").unwrap_err().code, "language_other");
            assert_eq!(set(&dir, ENGLISH).unwrap_err().code, "language_other");
            assert_eq!(std::fs::read(path(&dir)).unwrap(), odd.as_bytes());
        }
        assert_eq!(std::fs::read(&other).unwrap(), b"1");
        assert_eq!(std::fs::read_dir(dir.join("steam_settings")).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
