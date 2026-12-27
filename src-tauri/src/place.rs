use crate::{sys, Fail};
use std::path::{Path, PathBuf};

pub fn norm(p: &Path) -> String {
    let s = p.display().to_string().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    s.trim_end_matches('\\').to_string()
}

fn under(p: &str, base: &str) -> bool {
    !base.is_empty() && (p == base || p.starts_with(&format!("{base}\\")))
}

pub fn game_dir(root: &Path) -> PathBuf {
    root.join("BO7").join("cod25")
}

pub fn root_of(picked: &Path) -> PathBuf {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let up = |p: &Path| p.parent().map(Path::to_path_buf);
    let mut p = picked.to_path_buf();
    if name(&p) == "cod25" {
        if let Some(b) = up(&p).filter(|b| name(b) == "bo7") {
            p = b;
        }
    }
    if name(&p) == "bo7" {
        if let Some(b) = up(&p) {
            p = b;
        }
    }
    p
}

fn nearest(p: &Path) -> PathBuf {
    let mut d = p.to_path_buf();
    while !d.exists() {
        match d.parent() {
            Some(u) => d = u.to_path_buf(),
            None => break,
        }
    }
    d
}

fn rule(p: &str, personal: &[String], system: &[String]) -> Option<&'static str> {
    if p.contains("steam") {
        return Some("place_steam");
    }
    if p.split('\\').any(|c| c.contains("onedrive")) {
        return Some("place_onedrive");
    }
    if personal.iter().any(|b| under(p, b)) {
        return Some("place_personal");
    }
    if system.iter().any(|b| under(p, b)) {
        return Some("place_system");
    }
    None
}

pub fn check(root: &Path) -> Result<(), Fail> {
    if !root.is_absolute() {
        return Err(Fail::new("place_other"));
    }
    let personal: Vec<String> = sys::personal_folders().iter().map(|p| norm(p)).collect();
    let system: Vec<String> = sys::system_folders().iter().map(|p| norm(p)).collect();
    let dir = game_dir(root);
    let near = nearest(&dir);
    let real = std::fs::canonicalize(&near).unwrap_or(near);
    for p in [norm(root), norm(&real)] {
        if let Some(code) = rule(&p, &personal, &system) {
            return Err(Fail::new(code));
        }
    }
    if sys::small_files_only(&real) {
        return Err(Fail::new("place_fat"));
    }
    Ok(())
}

pub fn prepare(root: &Path) -> Result<PathBuf, Fail> {
    check(root)?;
    let dir = game_dir(root);
    let shown = root.display().to_string();
    std::fs::create_dir_all(&dir).map_err(|_| Fail::with("place_write", &[&shown]))?;
    let probe = dir.join(".kronos-installer-check");
    std::fs::write(&probe, b"").map_err(|_| Fail::with("place_write", &[&shown]))?;
    let _ = std::fs::remove_file(&probe);
    if sys::in_use(&dir.join("cod25-cod.exe")) {
        return Err(Fail::new("game_open"));
    }
    Ok(dir)
}

pub fn deleted(root: &Path) -> bool {
    let drive_is_there = root.ancestors().last().is_some_and(|d| d.is_dir());
    drive_is_there && !game_dir(root).exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let per = vec![r"c:\users\a\desktop".to_string(), r"c:\users\a\documents".into()];
        let sys = vec![r"c:\windows".to_string(), r"c:\program files".into(), r"c:\program files (x86)".into()];
        let r = |p: &str| rule(&norm(Path::new(p)), &per, &sys);
        assert_eq!(r(r"D:\Games\COD"), None);
        assert_eq!(r(r"D:\"), None);
        assert_eq!(r(r"D:\SteamLibrary\x"), Some("place_steam"));
        assert_eq!(r(r"C:\Program Files (x86)\Steam"), Some("place_steam"));
        assert_eq!(r(r"C:\Users\a\OneDrive - Work\x"), Some("place_onedrive"));
        assert_eq!(r(r"C:\Users\A\Desktop"), Some("place_personal"));
        assert_eq!(r(r"C:/Users/A/Documents/cod/"), Some("place_personal"));
        assert_eq!(r(r"C:\Users\A\Desktop2"), None);
        assert_eq!(r(r"C:\Program Files\COD"), Some("place_system"));
        assert_eq!(r(r"\\?\C:\Windows\COD"), Some("place_system"));
    }
    #[test]
    fn picks_inside_the_game_go_up() {
        let s = std::path::MAIN_SEPARATOR;
        let p = |x: &str| PathBuf::from(x.replace('/', &s.to_string()));
        assert_eq!(root_of(&p("/g/BO7/cod25")), p("/g"));
        assert_eq!(root_of(&p("/g/bo7")), p("/g"));
        assert_eq!(root_of(&p("/g")), p("/g"));
        assert_eq!(root_of(&p("/g/cod25")), p("/g/cod25"));
    }

    #[test]
    fn a_deleted_folder_is_noticed() {
        let root = std::env::temp_dir().join(format!("place_{}", std::process::id()));
        std::fs::create_dir_all(game_dir(&root)).unwrap();
        assert!(!deleted(&root));
        std::fs::remove_dir_all(game_dir(&root)).unwrap();
        assert!(deleted(&root));
        std::fs::remove_dir_all(&root).unwrap();
        assert!(deleted(&root));
        #[cfg(windows)]
        assert!(!deleted(Path::new(r"Q:\\Games")));
    }
}
