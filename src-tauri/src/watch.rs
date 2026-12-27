use crate::records::{self, Entry};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

const LATELY: Duration = Duration::from_secs(2);
const MEMORY: Duration = Duration::from_secs(60);
const A_LITTLE: u64 = 1 << 20;
const IN_FLIGHT: u64 = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Io {
    pub at: Instant,
    pub read: u64,
    pub wrote: u64,
}

#[derive(Default)]
pub struct Watch {
    files: HashMap<String, u64>,
    full: u64,
    here: HashSet<String>,
    new: HashSet<String>,
    begun: HashSet<String>,
    first: Option<Io>,
    base: Option<Io>,
    lately: VecDeque<Io>,
    exact: Option<u64>,
    sure: u64,
    left_off: u64,
    proven: bool,
    from: Option<u64>,
    pub downloading: bool,
    pub good: u64,
}

fn key(dir: &Path, path: &str) -> String {
    let flat = |t: &str| t.replace('\\', "/").to_lowercase();
    let (dir, path) = (flat(&dir.display().to_string()), flat(path));
    path.strip_prefix(&dir).unwrap_or(&path).trim_start_matches('/').to_string()
}

impl Watch {
    pub fn new(mine: &[Entry], later: &HashSet<String>, here: &HashSet<String>, left_off: u64) -> Watch {
        let files: HashMap<String, u64> = mine.iter().map(|f| (f.key(), f.size)).filter(|f| !later.contains(&f.0)).collect();
        Watch {
            here: files.keys().filter(|k| here.contains(*k)).cloned().collect(),
            files,
            full: mine.iter().map(|f| f.size).sum(),
            left_off,
            ..Default::default()
        }
    }

    pub fn line(&mut self, dir: &Path, t: &str) {
        if let Some(p) = t.strip_prefix("Pre-allocating ") {
            let k = key(dir, p);
            self.here.remove(&k);
            self.new.insert(k.clone());
            self.begun.insert(k);
        } else if let Some(p) = t.strip_prefix("Validating ") {
            let k = key(dir, p);
            self.here.insert(k.clone());
            self.begun.insert(k);
        } else if let Some((n, p)) = t.trim_start().split_once("% ") {
            let Ok(n) = n.trim().parse::<f64>() else { return };
            self.exact = Some((n.min(100.0) / 100.0 * self.full as f64) as u64);
            self.proven = self.proven || self.new.contains(&key(dir, p));
        }
    }

    pub fn to_check(&self) -> u64 {
        self.here.iter().filter_map(|k| self.files.get(k)).sum()
    }

    pub fn checked(&self) -> u64 {
        let read = self.lately.back().zip(self.first).map_or(0, |(n, f)| n.read.saturating_sub(f.read));
        read.min(self.to_check())
    }

    pub fn missing(&self) -> u64 {
        self.new.iter().filter_map(|k| self.files.get(k)).sum()
    }

    pub fn fetched(&self) -> u64 {
        self.from.zip(self.lately.back()).map_or(0, |(f, n)| n.wrote.saturating_sub(f))
    }

    fn all_begun(&self) -> bool {
        self.files.keys().all(|k| self.begun.contains(k))
    }

    pub fn tick(&mut self, before: Option<Io>, now: Io) {
        let first = *self.first.get_or_insert(before.unwrap_or(now));
        self.lately.push_back(now);
        while self.lately.len() > 2 && now.at - self.lately[1].at >= LATELY {
            self.lately.pop_front();
        }
        let old = self.lately[0];
        let (read, wrote) = (now.read.saturating_sub(old.read), now.wrote.saturating_sub(old.wrote));
        let was = self.downloading;
        let expect = self.to_check();
        let all_read = now.read.saturating_sub(first.read) >= expect / 50 * 49;
        let read = if all_read { now.read.saturating_sub(before.unwrap_or(now).read) } else { read };
        if self.proven {
            self.downloading = true;
        } else if !self.all_begun() || (expect > 0 && read > A_LITTLE) {
            self.downloading = false;
        } else if wrote > 0 || all_read {
            self.downloading = true;
        }
        if let Some(b) = self.exact.take() {
            self.sure = b;
            self.base = Some(now);
        }
        if self.downloading && !was {
            self.base = Some(now);
            self.from.get_or_insert(now.wrote);
            self.sure = self.sure.max(self.left_off.min(self.to_check()));
        }
        let since = if self.downloading { self.base.map_or(0, |b| now.wrote.saturating_sub(b.wrote)) } else { 0 };
        let good = self.sure + since;
        if good > self.good || good + IN_FLIGHT < self.good {
            self.good = good;
        }
    }
}

#[derive(Default)]
pub struct Pace {
    seen: VecDeque<Io>,
}

impl Pace {
    pub fn add(&mut self, now: Io) {
        self.seen.push_back(now);
        while self.seen.front().is_some_and(|f| now.at - f.at > MEMORY) {
            self.seen.pop_front();
        }
    }
    pub fn clear(&mut self) {
        self.seen.clear();
    }
    pub fn seconds(&self, bytes: u64, steady: Duration) -> u64 {
        let (Some(a), Some(b)) = (self.seen.front(), self.seen.back()) else { return 0 };
        let (time, wrote) = (b.at - a.at, b.wrote.saturating_sub(a.wrote));
        if time < steady || wrote == 0 {
            return 0;
        }
        (bytes as f64 / wrote as f64 * time.as_secs_f64()).ceil() as u64
    }
}

fn note(dir: &Path) -> std::path::PathBuf {
    records::folder(dir).join("depot.progress")
}

pub fn left_off(dir: &Path, depot: u32, manifest: u64) -> u64 {
    let text = std::fs::read_to_string(note(dir)).unwrap_or_default();
    let n: Vec<u64> = text.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    if n.len() == 3 && n[0] == depot as u64 && n[1] == manifest { n[2] } else { 0 }
}

pub fn keep(dir: &Path, depot: u32, manifest: u64, good: u64) {
    let _ = std::fs::write(note(dir), format!("{depot} {manifest} {good}\n"));
}

pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(note(dir));
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    fn entry(name: &str, mb: u64) -> Entry {
        Entry { name: name.into(), size: mb * MB, sha: vec![] }
    }

    struct Clock {
        now: Io,
        before: Option<Io>,
    }
    impl Clock {
        fn new() -> Clock {
            Clock { now: Io { at: Instant::now(), read: 7 * MB, wrote: 3 * MB }, before: None }
        }
        fn go(&mut self, w: &mut Watch, read: u64, wrote: u64) {
            self.before = Some(self.now);
            self.now = Io { at: self.now.at + Duration::from_millis(500), read: self.now.read + read * MB, wrote: self.now.wrote + wrote * MB };
            w.tick(self.before, self.now);
        }
    }

    fn start(files: &[Entry], here: &[&str], left_off: u64) -> (Watch, Clock) {
        let here = here.iter().map(|h| h.to_string()).collect();
        (Watch::new(files, &HashSet::new(), &here, left_off * MB), Clock::new())
    }

    #[test]
    fn blank_files_are_checked_but_never_counted_as_downloaded() {
        let files = [entry("a/one", 60_000), entry("a/two", 80_000)];
        let (mut w, mut c) = start(&files, &["a/one", "a/two"], 540);
        assert_eq!(w.to_check(), 140_000 * MB);
        w.line(Path::new("D:\\G"), "Validating D:\\G\\a\\one");
        w.line(Path::new("D:\\G"), "Validating D:\\G\\a\\two");
        for n in 1..=140 {
            c.go(&mut w, 1000, 0);
            assert_eq!((w.downloading, w.good), (false, 0), "{n}");
            assert_eq!(w.checked(), n * 1000 * MB);
        }
        for _ in 0..6 {
            c.go(&mut w, 0, 2);
        }
        assert!(w.downloading);
        assert!(w.good >= 540 * MB && w.good <= 552 * MB, "{}", w.good / MB);
        w.line(Path::new("D:\\G"), " 43.00% D:\\G\\a\\one");
        c.go(&mut w, 0, 2);
        assert_eq!(w.good / MB, 60_200);
    }

    #[test]
    fn a_mostly_finished_one_counts_only_what_passed() {
        let files = [entry("a", 900), entry("b", 90), entry("c", 10)];
        let (mut w, mut c) = start(&files, &["a", "b", "c"], 0);
        for f in ["a", "b", "c"] {
            w.line(Path::new("D:\\G"), &format!("Validating D:\\G\\{f}"));
        }
        c.go(&mut w, 100, 0);
        w.line(Path::new("D:\\G"), "  1.00% D:\\G\\c");
        c.go(&mut w, 400, 0);
        assert_eq!((w.good, w.downloading), (10 * MB, false));
        w.line(Path::new("D:\\G"), " 91.00% D:\\G\\a");
        c.go(&mut w, 500, 0);
        assert_eq!((w.good, w.downloading), (910 * MB, false));
        for _ in 0..5 {
            c.go(&mut w, 0, 1);
        }
        assert!(w.downloading && w.good > 910 * MB && w.good < 916 * MB);
    }

    #[test]
    fn a_repair_copies_first_and_then_downloads() {
        let files = [entry("a", 1000), entry("b", 1000)];
        let (mut w, mut c) = start(&files, &["a", "b"], 0);
        for f in ["a", "b"] {
            w.line(Path::new("D:\\G"), &format!("Validating D:\\G\\{f}"));
        }
        for _ in 0..4 {
            c.go(&mut w, 500, 0);
        }
        for _ in 0..4 {
            c.go(&mut w, 250, 250);
            assert!(!w.downloading);
        }
        for _ in 0..6 {
            c.go(&mut w, 0, 1);
        }
        assert!(w.downloading);
    }

    #[test]
    fn a_new_one_downloads_at_once() {
        let files = [entry("a", 100), entry("b", 100)];
        let (mut w, mut c) = start(&files, &[], 0);
        w.line(Path::new("D:\\G"), "Pre-allocating D:\\G\\a");
        c.go(&mut w, 0, 0);
        assert!(!w.downloading && w.to_check() == 0);
        w.line(Path::new("D:\\G"), "Pre-allocating D:\\G\\b");
        c.go(&mut w, 0, 0);
        c.go(&mut w, 0, 5);
        assert!(w.downloading);
        assert_eq!(w.good, 5 * MB);
        let mut p = Pace::default();
        for _ in 0..25 {
            p.add(c.now);
            c.go(&mut w, 0, 5);
        }
        assert_eq!(p.seconds(100 * MB, Duration::from_secs(10)), 10);
        assert_eq!(p.seconds(100 * MB, Duration::from_secs(20)), 0);
        p.clear();
        assert_eq!(p.seconds(100 * MB, Duration::ZERO), 0);
    }
}
