use crate::engine::{percent, State};
use crate::tool;
use std::path::Path;

const KEEP: usize = 300;

pub struct Hide {
    pub user: String,
    pub folders: Vec<String>,
    pub names: Vec<String>,
}

fn same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || (matches!(a, '/' | '\\') && matches!(b, '/' | '\\'))
}

pub fn swap(text: &str, what: &str, with: &str, word: bool) -> String {
    let what: Vec<char> = what.trim().chars().collect();
    let text: Vec<char> = text.chars().collect();
    if what.is_empty() {
        return text.into_iter().collect();
    }
    let part = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        let end = i + what.len();
        let hit = end <= text.len() && text[i..end].iter().zip(&what).all(|(a, b)| same(*a, *b));
        let inside = word && ((part(what.first()) && i > 0 && part(text.get(i - 1))) || (part(what.last()) && part(text.get(end))));
        if hit && !inside {
            out.push_str(with);
            i = end;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

fn no_mail(line: &str) -> String {
    let mail = |w: &str| w.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'));
    line.split(' ').map(|w| if mail(w) { "<email>" } else { w }).collect::<Vec<_>>().join(" ")
}

pub fn clean(text: &str, hide: &Hide) -> String {
    let mut t = text.to_string();
    let mut folders: Vec<&String> = hide.folders.iter().filter(|f| f.trim().len() > 3).collect();
    folders.sort_by_key(|f| std::cmp::Reverse(f.len()));
    for f in folders {
        t = swap(&t, f.trim_end_matches(['/', '\\']), "<folder>", true);
    }
    t = swap(&t, &hide.user, "<username>", true);
    for n in &hide.names {
        t = swap(&t, n, "<name>", true);
    }
    t.lines().map(no_mail).collect::<Vec<_>>().join("\n")
}

pub fn build(version: &str, s: &State, lines: &[String], hide: &Hide) -> String {
    let mut head = vec![format!("Kronos Installer {version}, DepotDownloader {}", tool::VERSION)];
    let how = if s.running { "running" } else if s.ok { "finished" } else { "ended early" };
    head.push(format!("{} {how}, depot {} ({} of {}), {:.1}%", s.kind, s.depot, s.step, s.steps, s.pct));
    if let Some(f) = s.end.as_ref().filter(|_| !s.ok) {
        head.push(format!("Reason: {} {}", f.code, f.args.join(" ")).trim_end().to_string());
    }
    let quiet = |l: &&String| percent(l).is_none() && !l.starts_with("Validating ") && !l.starts_with("Pre-allocating ");
    let recent = lines.len().saturating_sub(5);
    let mut kept: Vec<&String> = lines[..recent].iter().filter(quiet).chain(&lines[recent..]).collect();
    kept.drain(..kept.len().saturating_sub(KEEP));
    let body: Vec<&str> = kept.into_iter().map(|l| l.as_str()).collect();
    clean(&format!("{}\n\n{}", head.join("\n"), body.join("\n")), hide)
}

pub fn hide_from(user: &str, folders: &[&Path]) -> Hide {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.trim().is_empty());
    let home = var("USERPROFILE");
    let mut names: Vec<String> = ["USERNAME", "COMPUTERNAME"].into_iter().filter_map(var).collect();
    names.extend(home.as_deref().and_then(|h| h.rsplit(['/', '\\']).next()).map(str::to_string));
    Hide { user: user.into(), folders: folders.iter().map(|f| f.display().to_string()).chain(home).collect(), names }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fail;

    #[test]
    fn nothing_personal_is_copied() {
        let hide = Hide {
            user: "Made_Up.Player".into(),
            folders: vec!["D:\\Pat Doe\\Games\\BO7\\cod25".into(), "D:\\Pat Doe\\Games".into(), "C:\\Users\\patdo".into(), "D:\\".into()],
            names: vec!["patdo".into(), "PATS-PC".into()],
        };
        let mut lines: Vec<String> = [
            "Enter account password for \"made_up.player\":",
            "Logging 'Made_Up.Player' into Steam3... Done!",
            "STEAM GUARD! Please enter the auth code sent to the email at p***t@mail.com:",
            "Manifest from c:\\users\\PatDo\\AppData\\Local\\KronosInstaller",
            "Validating D:/pat doe/games/bo7/cod25/data/a.xpak",
            "Encountered error for D:\\Pat Doe\\Games\\BO7\\cod25\\data\\b.ff on Pats-PC",
            "Depot 4098669 - Downloaded 5 bytes (9 bytes uncompressed)",
        ].map(String::from).to_vec();
        for i in 0..400 {
            lines.push(format!("{:6.2}% D:\\Pat Doe\\Games\\BO7\\cod25\\data\\{i}.ff", i as f64 / 4.0));
        }
        let s = State { kind: "install", step: 2, steps: 6, depot: 4098669, pct: 12.5, end: Some(Fail::with("folder_blocked", &["D:\\Pat Doe\\Games"])), ..Default::default() };
        let r = build("1.0.0", &s, &lines, &hide);
        for bad in ["made_up", "player", "pat doe", "patdo", "pats-pc", "mail.com", "p***t"] {
            assert!(!r.to_lowercase().contains(bad), "{bad} in {r}");
        }
        assert!(r.contains("Reason: folder_blocked <folder>") && r.contains("<folder>\\data\\b.ff on <name>") && r.contains("Depot 4098669 - Downloaded 5"));
        assert!(r.contains("99.75% <folder>\\data\\399.ff") && !r.contains("\\100.ff"));
        assert_eq!(swap("depot e and deed", "e", "*", true), "depot * and deed");
        assert_eq!(clean("Steam said İx no", &Hide { user: "ix".into(), folders: vec![], names: vec![] }), "Steam said İx no");
    }
}
