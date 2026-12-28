use crate::{language, records, sys, Fail};
use std::path::{Path, PathBuf};

pub fn norm(p: &Path) -> String {
    let s = p.display().to_string().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    s.trim_end_matches('\\').to_string()
}

fn under(p: &str, base: &str) -> bool {
    !base.is_empty() && (p == base || p.starts_with(&format!("{base}\\")))
}

pub fn base(root: &Path) -> PathBuf {
    root.join("Kronos BO7")
}

pub fn game(base: &Path) -> PathBuf {
    base.join("cod25")
}

pub fn exe(base: &Path) -> PathBuf {
    game(base).join("cod25-cod.exe")
}

fn first_layout(root: &Path) -> PathBuf {
    root.join("BO7").join("cod25")
}

fn has_any(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
}

fn raised_by_hand(old: &Path) -> bool {
    let known = [records::FOLDER, "cod26", "steam_settings"];
    let game = |e: std::fs::DirEntry| !known.iter().any(|k| e.file_name().eq_ignore_ascii_case(k));
    !game_there(old) && std::fs::read_dir(old).is_ok_and(|d| d.flatten().any(game))
}

fn game_there(base: &Path) -> bool {
    has_any(&game(base))
}

fn settled(base: &Path) -> bool {
    game_there(base) || records::folder(base).exists()
}

fn stray_record(root: &Path) -> Option<PathBuf> {
    let (new, old) = (base(root), first_layout(root));
    if records::folder(&new).exists() || !game_there(&new) {
        return None;
    }
    let emptied = records::ours(&old) && !game_there(&old) && !raised_by_hand(&old);
    [(game(&new), records::ours(&game(&new))), (old, emptied)].into_iter().find(|c| c.1).map(|c| c.0)
}

pub fn old(root: &Path) -> Option<PathBuf> {
    let old = first_layout(root);
    (records::ours(&old) && !settled(&base(root))).then_some(old)
}

pub fn left_behind(root: &Path) -> Option<PathBuf> {
    let old = first_layout(root);
    (settled(&base(root)) && (game_there(&old) || raised_by_hand(&old)) && records::ours(&old)).then_some(old)
}

pub fn current(root: &Path) -> PathBuf {
    old(root).unwrap_or_else(|| base(root))
}

pub fn shown(root: &Path) -> PathBuf {
    let dir = current(root);
    if old(root).is_some_and(|o| raised_by_hand(&o)) { dir } else { game(&dir) }
}

fn holds_a_file(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| !e.file_type().is_ok_and(|t| t.is_dir()) || holds_a_file(&e.path())))
}

fn remove_empty(dir: &Path) {
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            remove_empty(&e.path());
        }
        let _ = std::fs::remove_dir(dir);
    }
}

pub fn drop_unused(base: &Path) {
    for dir in [base.join("cod26"), records::folder(base).join("staging").join("cod26")] {
        for _ in 0..5 {
            if !dir.exists() || holds_a_file(&dir) {
                break;
            }
            remove_empty(&dir);
            if dir.exists() {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    let _ = std::fs::remove_file(records::folder(base).join("depot.files"));
}

fn shift(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir(to);
    if !to.exists() {
        return std::fs::rename(from, to);
    }
    let mut inside: Vec<_> = std::fs::read_dir(from)?.flatten().map(|e| e.file_name()).collect();
    inside.sort_by_key(|n| (!n.eq_ignore_ascii_case("cod25"), n.eq_ignore_ascii_case(records::FOLDER)));
    for n in inside {
        let (a, b) = (from.join(&n), to.join(&n));
        let _ = std::fs::remove_dir(&b);
        if !b.exists() {
            std::fs::rename(a, b)?;
        }
    }
    let _ = std::fs::remove_dir(from);
    Ok(())
}

pub fn move_old(root: &Path) -> Result<bool, Fail> {
    let new = base(root);
    let blocked = |from: &Path| Fail::with("move_blocked", &[&from.display().to_string()]);
    let mut moved = false;
    if let Some(old) = old(root) {
        if sys::in_use(&exe(&old)) || sys::in_use(&old.join("cod25-cod.exe")) {
            return Err(Fail::new("game_open"));
        }
        if raised_by_hand(&old) {
            std::fs::create_dir_all(&new).map_err(|_| blocked(&old))?;
            let r = shift(&old, &game(&new));
            let _ = std::fs::remove_dir(&new);
            r.map_err(|_| blocked(&old))?;
        } else {
            shift(&old, &new).map_err(|_| blocked(&old))?;
            language::carry_over(&new, &game(&new));
        }
        moved = true;
    }
    if let Some(from) = stray_record(root) {
        std::fs::rename(records::folder(&from), records::folder(&new)).map_err(|_| blocked(&from))?;
        let _ = std::fs::remove_dir(&from);
        moved = true;
    }
    if moved {
        drop_unused(&new);
        let _ = std::fs::remove_dir(root.join("BO7"));
    }
    Ok(moved)
}

pub fn root_of(picked: &Path) -> PathBuf {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let up = |p: &Path| p.parent().map(Path::to_path_buf);
    let mut p = picked.to_path_buf();
    if name(&p) == "cod25" {
        if let Some(b) = up(&p).filter(|b| ["bo7", "kronos bo7", "cod25"].contains(&name(b).as_str())) {
            p = b;
        }
    }
    if name(&p) == "cod25" {
        if let Some(b) = up(&p).filter(|b| name(b) == "bo7") {
            p = b;
        }
    }
    let made_here = |root: &Path| name(&p) == "kronos bo7" || records::ours(&first_layout(root));
    match up(&p) {
        Some(root) if ["bo7", "kronos bo7"].contains(&name(&p).as_str()) && made_here(&root) => root,
        _ => picked.to_path_buf(),
    }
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
    let dir = base(root);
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

pub fn prepare(root: &Path) -> Result<(PathBuf, bool), Fail> {
    check(root)?;
    let moved = move_old(root)?;
    let dir = base(root);
    let shown = root.display().to_string();
    std::fs::create_dir_all(&dir).map_err(|_| Fail::with("place_write", &[&shown]))?;
    let probe = dir.join(".kronos-installer-check");
    std::fs::write(&probe, b"").map_err(|_| Fail::with("place_write", &[&shown]))?;
    let _ = std::fs::remove_file(&probe);
    if sys::in_use(&exe(&dir)) {
        return Err(Fail::new("game_open"));
    }
    drop_unused(&dir);
    Ok((dir, moved))
}

pub fn deleted(root: &Path) -> bool {
    let drive_is_there = root.ancestors().last().is_some_and(|d| d.is_dir());
    drive_is_there && !base(root).exists() && old(root).is_none()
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
        for inside in ["/g/Kronos BO7", "/g/kronos bo7/cod25"] {
            assert_eq!(root_of(&p(inside)), p("/g"));
        }
        for other in ["/g/bo7", "/g/BO7/cod25", "/g/BO7/cod25/cod25"] {
            assert_eq!(root_of(&p(other)), p(other));
        }
        assert_eq!(root_of(&p("/g")), p("/g"));
        assert_eq!(root_of(&p("/g/cod25")), p("/g/cod25"));
    }

    #[test]
    fn a_deleted_folder_is_noticed() {
        let root = std::env::temp_dir().join(format!("place_{}", std::process::id()));
        std::fs::create_dir_all(base(&root)).unwrap();
        assert!(!deleted(&root));
        std::fs::remove_dir_all(base(&root)).unwrap();
        assert!(deleted(&root));
        std::fs::remove_dir_all(&root).unwrap();
        assert!(deleted(&root));
        #[cfg(windows)]
        assert!(!deleted(Path::new(r"Q:\\Games")));
    }

    fn write(p: PathBuf, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn tree(dir: &Path) -> Vec<String> {
        let mut out = vec![];
        let mut left = vec![dir.to_path_buf()];
        while let Some(d) = left.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let rel = e.path().strip_prefix(dir).unwrap().display().to_string().replace('\\', "/");
                if e.path().is_dir() {
                    left.push(e.path());
                } else {
                    out.push(format!("{rel}={}", std::fs::read_to_string(e.path()).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    fn fresh(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("move_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn the_first_layout_moves_over_whole() {
        let root = fresh("whole");
        let old_dir = first_layout(&root);
        write(old_dir.join(".DepotDownloader/depot.config.kept"), "r");
        write(old_dir.join("cod25/cod25-cod.exe"), "exe");
        write(old_dir.join("cod25/kronos/mods/a.lua"), "mod");
        write(old_dir.join("steam_settings/force_language.txt"), "italian");
        std::fs::create_dir_all(old_dir.join("cod26/x")).unwrap();
        assert_eq!((current(&root), shown(&root), deleted(&root)), (old_dir.clone(), old_dir.join("cod25"), false));
        for inside in ["BO7", "BO7/cod25", "BO7/cod25/cod25"] {
            assert_eq!(root_of(&root.join(inside)), root);
        }
        write(base(&root).join("KronosLauncher.exe"), "launcher");
        std::fs::create_dir_all(game(&base(&root))).unwrap();
        assert!(move_old(&root).unwrap());
        assert_eq!(std::fs::read_to_string(base(&root).join("KronosLauncher.exe")).unwrap(), "launcher");
        std::fs::remove_file(base(&root).join("KronosLauncher.exe")).unwrap();
        assert_eq!(tree(&root), ["Kronos BO7/.DepotDownloader/depot.config.kept=r", "Kronos BO7/cod25/cod25-cod.exe=exe", "Kronos BO7/cod25/kronos/mods/a.lua=mod", "Kronos BO7/cod25/steam_settings/force_language.txt=italian"]);
        assert!(!root.join("BO7").exists() && !base(&root).join("cod26").exists() && !base(&root).join("steam_settings").exists());
        assert_eq!(shown(&root), root.join("Kronos BO7").join("cod25"));
        assert!(!move_old(&root).unwrap());
        std::fs::create_dir_all(&old_dir).unwrap();
        std::fs::rename(records::folder(&base(&root)), records::folder(&old_dir)).unwrap();
        assert!(move_old(&root).unwrap() && records::ours(&base(&root)) && !root.join("BO7").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_blocked_move_changes_nothing() {
        for by_hand in [false, true] {
            let root = fresh(&format!("blocked{by_hand}"));
            let old_dir = first_layout(&root);
            write(old_dir.join(".DepotDownloader/depot.config.kept"), "r");
            write(old_dir.join(if by_hand { "cod25-cod.exe" } else { "cod25/cod25-cod.exe" }), "exe");
            write(base(&root), "a file in the way");
            let before = tree(&root);
            assert_eq!(move_old(&root).unwrap_err().code, "move_blocked");
            assert_eq!((tree(&root), current(&root)), (before, old_dir));
            std::fs::remove_file(base(&root)).unwrap();
            assert!(move_old(&root).unwrap() && exe(&base(&root)).is_file());
            std::fs::remove_dir_all(&root).unwrap();
        }
    }

    #[test]
    fn a_layout_fixed_by_hand_moves_too() {
        let root = fresh("hand");
        let old_dir = first_layout(&root);
        write(old_dir.join(".DepotDownloader/depot.config.kept"), "r");
        write(old_dir.join("cod25-cod.exe"), "exe");
        write(old_dir.join("steam_settings/force_language.txt"), "german");
        write(root.join("BO7/notes.txt"), "mine");
        assert_eq!(shown(&root), old_dir);
        assert!(move_old(&root).unwrap());
        let want = ["BO7/notes.txt=mine", "Kronos BO7/.DepotDownloader/depot.config.kept=r", "Kronos BO7/cod25/cod25-cod.exe=exe", "Kronos BO7/cod25/steam_settings/force_language.txt=german"];
        assert_eq!(tree(&root), want);
        std::fs::rename(records::folder(&base(&root)), records::folder(&game(&base(&root)))).unwrap();
        assert!(move_old(&root).unwrap());
        assert_eq!(tree(&root), want);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn nothing_else_is_moved_or_lost() {
        let root = fresh("other");
        write(root.join("BO7/cod25/cod25-cod.exe"), "someone else's");
        write(root.join("BO7/cod25/.DepotDownloader/depot.config"), "from the bat files");
        let before = tree(&root);
        assert!(!move_old(&root).unwrap() && tree(&root) == before && current(&root) == base(&root));
        write(root.join("BO7/cod25/.DepotDownloader/depot.config.kept"), "r");
        write(root.join("Kronos BO7/cod25/a.ff"), "new");
        let before = tree(&root);
        assert!(!move_old(&root).unwrap() && tree(&root) == before && current(&root) == base(&root));
        assert_eq!(left_behind(&root), Some(first_layout(&root)));
        write(base(&root).join("cod26/real.ff"), "x");
        std::fs::create_dir_all(base(&root).join("cod26/empty")).unwrap();
        drop_unused(&base(&root));
        assert!(base(&root).join("cod26/real.ff").is_file() && base(&root).join("cod26/empty").exists());
        std::fs::remove_file(base(&root).join("cod26/real.ff")).unwrap();
        std::fs::create_dir_all(records::folder(&base(&root)).join("staging/cod26/a/b")).unwrap();
        drop_unused(&base(&root));
        assert!(!base(&root).join("cod26").exists() && !records::folder(&base(&root)).join("staging/cod26").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_folder_is_left_for_the_next_time() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = fresh("locked");
        let dir = base(&root).join("cod26");
        std::fs::create_dir_all(&dir).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).custom_flags(0x0200_0000).open(&dir).unwrap();
        drop_unused(&base(&root));
        println!("locked folder still there: {}", dir.exists());
        drop(held);
        drop_unused(&base(&root));
        assert!(!dir.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
