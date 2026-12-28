use crate::records::Entry;
use crate::watch::{self, Io, Pace, Watch};
use crate::{depots, language, place, records, sys, tool, Fail};
use serde::Serialize;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEEP_LINES: usize = 1500;
const SPARE_SPACE: u64 = 1 << 30;
const RETRIES: u32 = 3;
const SECRET: usize = 4;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct State {
    pub running: bool,
    pub kind: &'static str,
    pub phase: &'static str,
    pub step: usize,
    pub steps: usize,
    pub item: &'static str,
    pub depot: u32,
    pub pct: f64,
    pub got: u64,
    pub total: u64,
    pub speed: u64,
    pub left: u64,
    pub checked: u64,
    pub to_check: u64,
    pub busy: &'static str,
    pub prompt: &'static str,
    pub wrong_code: bool,
    pub done: bool,
    pub ok: bool,
    pub end: Option<Fail>,
}

#[derive(Default)]
struct Run {
    state: State,
    lines: VecDeque<String>,
    stdin: Option<ChildStdin>,
    stop: bool,
    hide: Vec<String>,
    language: Option<String>,
}

pub struct Job {
    pub tool: PathBuf,
    pub root: PathBuf,
    pub picks: Vec<String>,
    pub user: String,
    pub code: bool,
    pub password: String,
    pub game_lang: String,
}

pub enum Event {
    State(State),
    Line(String),
}
pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone)]
pub struct Engine {
    run: Arc<Mutex<Run>>,
    emit: Emit,
    pub retry_wait: Duration,
    pub steady: Duration,
}

#[derive(Clone)]
pub struct Step {
    pub item: &'static str,
    pub depot: u32,
    pub manifest: u64,
}

pub fn plan(picks: &[String]) -> Vec<Step> {
    let mut out: Vec<Step> = vec![];
    for i in depots::MODES.iter().chain(depots::LANGS) {
        if !picks.iter().any(|p| p == i.id) {
            continue;
        }
        for (depot, manifest) in i.depots {
            if !out.iter().any(|s| s.depot == *depot) {
                out.push(Step { item: i.id, depot: *depot, manifest: *manifest });
            }
        }
    }
    out
}

fn account(v: &mut Vec<String>, user: &str, code: bool) {
    v.extend(["-username".into(), user.into(), "-remember-password".into()]);
    if code {
        v.push("-no-mobile".into());
    }
}

const LEAVE_OUT: &str = "cod26";

fn without_unused(dir: &Path, wanted: &[(u32, u64)]) -> Vec<String> {
    if records::has_files_in(dir, wanted, LEAVE_OUT) != Some(false) {
        return vec![];
    }
    let list = records::write_list(dir, &format!("regex:^(?!{LEAVE_OUT}(/|$))"));
    list.map(|p| vec!["-filelist".into(), p.display().to_string()]).unwrap_or_default()
}

fn language_text(dir: &Path, set: Result<&'static str, Fail>) -> Result<Option<String>, Fail> {
    let file = language::path(&place::game(dir)).display().to_string();
    match set {
        Ok(language::ENGLISH) => Ok(None),
        Ok(id) => Ok(Some(format!("The game's language is set to {} in {file}", language::name_of(id).unwrap_or_default()))),
        Err(f) if f.code == "language_other" => Ok(Some(format!("{file} has something else in it, so it was left alone."))),
        Err(f) => Err(f),
    }
}

fn args_for(dir: &Path, wanted: &[(u32, u64)], how: &str, user: &str, code: bool) -> Vec<String> {
    let mut v: Vec<String> = vec!["-app".into(), depots::APP_ID.to_string(), "-depot".into()];
    v.extend(wanted.iter().map(|w| w.0.to_string()));
    v.push("-manifest".into());
    v.extend(wanted.iter().map(|w| w.1.to_string()));
    v.extend(["-dir".into(), dir.display().to_string(), how.into()]);
    account(&mut v, user, code);
    v
}

pub fn download_args(dir: &Path, wanted: &[(u32, u64)], user: &str, code: bool) -> Vec<String> {
    args_for(dir, wanted, "-validate", user, code)
}

pub fn list_args(dir: &Path, wanted: &[(u32, u64)], user: &str, code: bool) -> Vec<String> {
    args_for(dir, wanted, "-manifest-only", user, code)
}

fn started(t: &str) -> Option<u32> {
    t.strip_prefix("Downloading depot ")?.trim().parse().ok()
}

fn refused(t: &str) -> Option<u32> {
    t.strip_prefix("Depot ")?.strip_suffix(" is not available from this account.")?.parse().ok()
}

fn completed(t: &str) -> Option<u32> {
    t.strip_prefix("Depot ")?.split_once(" - Downloaded ")?.0.parse().ok()
}

fn other_version(steps: &[Step], done: &BTreeMap<u32, u64>) -> bool {
    steps.iter().any(|s| done.get(&s.depot).is_some_and(|m| *m != s.manifest && *m != records::UNFINISHED))
}

fn last_owner(files: &[Vec<Entry>]) -> HashMap<String, usize> {
    files.iter().enumerate().flat_map(|(n, list)| list.iter().map(move |f| (f.key(), n))).collect()
}

fn to_run(dir: &Path, steps: &[Step], done: &BTreeMap<u32, u64>, refused: &BTreeSet<u32>, forced: &BTreeSet<u32>, verify: bool) -> Vec<(Step, bool)> {
    let every = |s: &[Step]| s.iter().map(|s| (s.clone(), true)).collect();
    let mut list = vec![];
    for i in depots::MODES.iter().chain(depots::LANGS) {
        for (depot, manifest) in &depots::with_japan(i) {
            let picked = steps.iter().any(|s| s.depot == *depot);
            if !picked && !i.depots.iter().any(|d| d.0 == *depot) {
                continue;
            }
            if list.iter().any(|(s, ..): &(Step, bool, Vec<Entry>)| s.depot == *depot) || refused.contains(depot) || !(picked || done.get(depot) == Some(manifest)) {
                continue;
            }
            match records::files_of(dir, *depot, *manifest) {
                Some(files) => list.push((Step { item: i.id, depot: *depot, manifest: *manifest }, picked, files)),
                None if picked => return every(steps),
                None => {}
            }
        }
    }
    let all = verify || other_version(steps, done);
    let files: Vec<Vec<Entry>> = list.iter_mut().map(|l| std::mem::take(&mut l.2)).collect();
    let owner = last_owner(&files);
    let mut need: Vec<bool> = list.iter().map(|(s, picked, _)| *picked && (all || forced.contains(&s.depot) || done.get(&s.depot) != Some(&s.manifest))).collect();
    for f in list.iter().zip(&files).filter(|(l, _)| l.1).flat_map(|(_, files)| files) {
        let n = owner[&f.key()];
        if !need[n] && files[n].iter().any(|x| x.key() == f.key() && !x.there(dir)) {
            need[n] = true;
        }
    }
    let mut written: HashMap<String, &Entry> = HashMap::new();
    for n in 0..files.len() {
        need[n] = need[n] || files[n].iter().any(|f| written.get(&f.key()).is_some_and(|w| !w.same(f)));
        if need[n] {
            written.extend(files[n].iter().map(|f| (f.key(), f)));
        }
    }
    list.into_iter().zip(need).filter(|(l, need)| l.1 || *need).map(|(l, need)| (l.0, need)).collect()
}

pub fn size_left(dir: &Path, picks: &[String]) -> Option<u64> {
    let done = records::finished(dir);
    let refused = records::refused(dir);
    let steps: Vec<Step> = plan(picks).into_iter().filter(|s| !refused.contains(&s.depot)).collect();
    let run = to_run(dir, &steps, &done, &refused, &BTreeSet::new(), false);
    let wanted: Vec<(u32, u64)> = run.iter().filter(|(_, need)| *need).map(|(s, _)| (s.depot, s.manifest)).collect();
    records::bytes_to_fetch(dir, &wanted)
}

fn prompt_of(t: &str) -> Option<&'static str> {
    let l = t.trim_start().to_lowercase();
    if l.starts_with("enter account password for") {
        Some("password")
    } else if l.starts_with("steam guard! use the steam mobile app") {
        Some("phone")
    } else if l.contains("auth") && l.contains("code sent to") && l.contains("email") {
        Some("email")
    } else if l.contains("please enter your 2") && l.contains("factor auth code") {
        Some("code")
    } else {
        None
    }
}

fn asks_inline(t: &str) -> bool {
    t.trim_end().ends_with(':')
}

pub fn percent(t: &str) -> Option<f64> {
    let (n, rest) = t.trim_start().split_once('%')?;
    if !rest.starts_with(' ') {
        return None;
    }
    n.parse::<f64>().ok().filter(|p| (0.0..=100.5).contains(p))
}

fn trouble(t: &str) -> Option<Fail> {
    let has = |s: &str| t.contains(s);
    if has("Failed to authenticate with Steam") || has("Unable to login to Steam3") {
        return Some(if has("InvalidPassword") {
            Fail::new("bad_password")
        } else if has("RateLimitExceeded") || has("Throttle") {
            Fail::new("too_many_tries")
        } else if has("Expired") || has("FileNotFound") || has("Timeout") {
            Fail::new("sign_in_expired")
        } else {
            Fail::with("sign_in_failed", &[t.rsplit(':').next().unwrap_or(t).trim()])
        });
    }
    if has("Access token was rejected") {
        return Some(Fail::new("saved_sign_in_old"));
    }
    if t.starts_with("App ") && has("is not available from this account") {
        return Some(Fail::new("not_owned"));
    }
    if has("Failed to allocate file") || has("Failed to resize file") || has("not enough space on the disk") {
        return Some(Fail::new("disk_full"));
    }
    if has("Could not connect to Steam after") {
        return Some(Fail::new("no_connection"));
    }
    if has("No valid depot key") || has("not listed for app") || has("Unable to download manifest") || has("No manifest request code") {
        return Some(Fail::new("version_gone"));
    }
    if has("UnauthorizedAccessException") || has("Access to the path") {
        return Some(Fail::new("write_blocked"));
    }
    None
}

fn can_retry(code: &str) -> bool {
    matches!(code, "no_connection" | "step_failed" | "saved_sign_in_old")
}

fn spawn_fail(e: std::io::Error) -> Fail {
    match e.raw_os_error() {
        Some(2) | Some(3) if cfg!(windows) => Fail::new("tool_missing"),
        Some(5) | Some(225) | Some(226) | Some(1260) | Some(4551) if cfg!(windows) => Fail::new("tool_blocked"),
        _ => Fail::with("tool_start", &[&e.to_string()]),
    }
}

#[derive(Default)]
struct Meter {
    last: Option<Io>,
    speed: f64,
    pace: Pace,
    noted: Option<Instant>,
}

struct Part {
    item: &'static str,
    depot: u32,
    manifest: u64,
    size: u64,
    before: u64,
    span: (f64, f64),
    checking: bool,
}

struct Pass<'a> {
    job: &'a Job,
    dir: &'a Path,
    parts: Vec<Part>,
    total: u64,
    on: Cell<Option<usize>>,
    done: RefCell<BTreeSet<u32>>,
    steps: &'a [Step],
    before: BTreeMap<u32, u64>,
    expected: Option<BTreeSet<u32>>,
    asked: RefCell<Vec<u32>>,
    refused: RefCell<BTreeSet<u32>>,
    judged: Cell<bool>,
    halt: RefCell<Option<Fail>>,
    here: RefCell<HashSet<String>>,
    watch: RefCell<Watch>,
}

impl Pass<'_> {
    fn part(&self) -> Option<&Part> {
        self.on.get().map(|n| &self.parts[n])
    }
    fn look_around(&self) {
        let mut here = self.here.borrow_mut();
        here.clear();
        for p in &self.parts {
            let files = records::files_of(self.dir, p.depot, p.manifest).unwrap_or_default();
            here.extend(files.iter().filter(|f| self.dir.join(&f.name).is_file()).map(|f| f.key()));
        }
    }
    fn watch_part(&self, n: usize) -> Watch {
        let (asked, refused) = (self.asked.borrow(), self.refused.borrow());
        let files = |p: &Part| records::files_of(self.dir, p.depot, p.manifest).unwrap_or_default();
        let later = self.parts[n + 1..].iter().filter(|p| asked.contains(&p.depot) && !refused.contains(&p.depot));
        let later = later.flat_map(|p| files(p).into_iter().map(|f| f.key())).collect();
        let p = &self.parts[n];
        Watch::new(&files(p), &later, &self.here.borrow(), watch::left_off(self.dir, p.depot, p.manifest))
    }
    fn to_fetch(&self) -> u64 {
        let Some(on) = self.on.get() else { return 0 };
        let done = self.done.borrow();
        let w = self.watch.borrow();
        let part = &self.parts[on];
        let now = if part.checking { w.missing().saturating_sub(w.fetched()) } else { part.size.saturating_sub(w.good) };
        now + self.parts[on + 1..].iter().filter(|p| !p.checking && !done.contains(&p.depot)).map(|p| p.size).sum::<u64>()
    }
    fn judge(&self) -> Result<(), Fail> {
        let (asked, refused) = (self.asked.borrow(), self.refused.borrow());
        let given = |d: u32| if asked.contains(&d) { !refused.contains(&d) } else { self.before.get(&d).is_some_and(|m| *m != records::UNFINISHED) };
        let mut missing: Vec<&str> = vec![];
        for s in self.steps.iter().filter(|s| refused.contains(&s.depot)) {
            let spare = depots::NOT_IN_EVERY_EDITION;
            if spare.contains(&s.depot) {
                let copies = depots::copies(s.item);
                let unasked = |c: &(u32, &str)| !asked.contains(&c.0) && self.steps.iter().any(|x| x.depot == c.0);
                if copies.iter().any(|c| c.1 == "world" && unasked(c)) {
                    return Err(Fail::with("ask_region", &[s.item]));
                }
                let world = copies.iter().any(|c| c.1 == "world" && given(c.0));
                let elsewhere = copies.iter().any(|c| c.1 != "world" && given(c.0)) || depots::japan(s.item).is_some_and(|j| given(j.0));
                if !world && (elsewhere || missing.contains(&s.item)) {
                    continue;
                }
            }
            let others: Vec<u32> = depots::versions(s.depot).iter().map(|o| o.0).collect();
            if others.iter().any(|d| given(*d)) {
                continue;
            }
            let all = depots::find(s.item).map(|i| i.depots).unwrap_or_default();
            let mut rest = all.iter().map(|d| d.0).filter(|d| *d != s.depot && !others.contains(d));
            let names = std::iter::once(&s.depot).chain(&others).map(|d| d.to_string()).collect::<Vec<_>>().join(", ");
            if !all.iter().any(|d| given(d.0)) {
                return Err(Fail::new("not_owned"));
            }
            if others.is_empty() || !rest.all(|d| given(d) || spare.contains(&d)) {
                return Err(Fail::with("depot_refused", &[&names, s.item]));
            }
            if !missing.contains(&s.item) {
                missing.push(s.item);
            }
        }
        if !missing.is_empty() {
            return Err(Fail::with("region_missing", &missing));
        }
        match &self.expected {
            Some(e) if *e != *refused => Err(Fail::new("other_region")),
            _ => Ok(()),
        }
    }
    fn every(&self) -> Vec<(u32, u64)> {
        self.parts.iter().map(|p| (p.depot, p.manifest)).collect()
    }
    fn left(&self) -> Vec<(u32, u64)> {
        let done = self.done.borrow();
        self.parts.iter().filter(|p| !done.contains(&p.depot)).map(|p| (p.depot, p.manifest)).collect()
    }
}

impl Engine {
    pub fn new(emit: Emit) -> Self {
        Engine { run: Default::default(), emit, retry_wait: Duration::from_secs(10), steady: Duration::from_secs(10) }
    }

    pub fn state(&self) -> State {
        self.run.lock().unwrap().state.clone()
    }
    pub fn lines(&self) -> Vec<String> {
        self.run.lock().unwrap().lines.iter().cloned().collect()
    }

    fn change(&self, f: impl FnOnce(&mut State)) {
        let mut r = self.run.lock().unwrap();
        let old = r.state.clone();
        f(&mut r.state);
        if r.state != old {
            let s = r.state.clone();
            drop(r);
            (self.emit)(Event::State(s));
        }
    }
    fn line(&self, t: &str) {
        let mut r = self.run.lock().unwrap();
        let mut t = t.to_string();
        for h in &r.hide {
            t = t.replace(h, "***");
        }
        r.lines.push_back(t.clone());
        while r.lines.len() > KEEP_LINES {
            r.lines.pop_front();
        }
        drop(r);
        (self.emit)(Event::Line(t));
    }
    fn stopping(&self) -> bool {
        self.run.lock().unwrap().stop
    }

    pub fn answer(&self, text: &str) -> Result<(), Fail> {
        let mut r = self.run.lock().unwrap();
        if !matches!(r.state.prompt, "password" | "code" | "email") {
            return Err(Fail::new("not_waiting"));
        }
        let secret = r.state.prompt == "password";
        let t = text.trim_end_matches(['\r', '\n']);
        let t = if secret { t } else { t.trim() };
        if t.is_empty() || t.contains(['\r', '\n']) {
            return Err(Fail::new("not_waiting"));
        }
        let Some(si) = r.stdin.as_mut() else { return Err(Fail::new("not_waiting")) };
        si.write_all(format!("{t}\n").as_bytes()).and_then(|_| si.flush()).map_err(|_| Fail::new("not_waiting"))?;
        if t.len() >= SECRET {
            r.hide.push(t.to_string());
        }
        r.state.prompt = "";
        r.state.wrong_code = false;
        let s = r.state.clone();
        drop(r);
        (self.emit)(Event::State(s));
        Ok(())
    }

    pub fn stop(&self) {
        self.run.lock().unwrap().stop = true;
    }

    pub fn start(&self, job: Job) -> Result<(), Fail> {
        if self.state().running {
            return Err(Fail::new("already_running"));
        }
        let user = job.user.trim();
        if user.is_empty() || user.starts_with('-') || user.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') {
            return Err(Fail::new("bad_username"));
        }
        if job.password.contains(['\r', '\n']) {
            return Err(Fail::new("bad_password"));
        }
        let steps = plan(&job.picks);
        if steps.is_empty() {
            return Err(Fail::new("nothing_picked"));
        }
        tool::check(&job.tool)?;
        let (dir, moved) = place::prepare(&job.root)?;
        let done = records::finished(&dir);
        let verify = steps.iter().all(|s| records::ready(&dir, &done, s.depot, s.manifest));
        {
            let mut r = self.run.lock().unwrap();
            if r.state.running {
                return Err(Fail::new("already_running"));
            }
            *r = Run { hide: Some(job.password.trim().to_string()).filter(|p| p.len() >= SECRET).into_iter().collect(), ..Default::default() };
            r.state = State { running: true, kind: if verify { "verify" } else { "install" }, phase: "start", steps: steps.len(), ..Default::default() };
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let mut job = job;
            job.user = job.user.trim().to_string();
            sys::stay_awake(true);
            if moved {
                me.line(&format!("Moved the files you already had to {}", place::game(&dir).display()));
            }
            if let Some(old) = place::left_behind(&job.root) {
                me.line(&format!("There is another copy of the game in {}. This app doesn't use it or delete it.", old.display()));
            }
            let r = me.work(&mut job, &dir, &steps);
            records::restore(&dir);
            place::drop_unused(&dir);
            sys::stay_awake(false);
            me.run.lock().unwrap().hide.clear();
            let end = match &r {
                Ok(()) => Fail::new(if verify { "end_verified" } else { "end_installed" }),
                Err(f) => f.clone(),
            };
            me.change(|s| {
                s.running = false;
                s.done = true;
                s.ok = r.is_ok();
                s.prompt = "";
                s.busy = "";
                s.speed = 0;
                s.left = 0;
                if r.is_ok() {
                    s.pct = 100.0;
                    s.got = s.total;
                }
                s.end = Some(end);
            });
        });
        Ok(())
    }

    fn work(&self, job: &mut Job, dir: &Path, steps: &[Step]) -> Result<(), Fail> {
        let mut password = Some(std::mem::take(&mut job.password)).filter(|p| !p.is_empty());
        let mut refused = records::refused(dir);
        let mut told = BTreeSet::new();
        let mut changes = 0;
        let mut also = BTreeSet::new();
        let mut steps = steps.to_vec();
        while let Err(f) = self.fetch(job, dir, &steps, &mut password, &mut refused, &mut told, &also) {
            changes += 1;
            if f.code == "ask_region" && f.args.iter().any(|m| also.insert(m.clone())) {
                continue;
            }
            if f.code == "region_missing" && self.use_japan(dir, &mut steps, &f.args, &mut refused) {
                continue;
            }
            if f.code != "other_region" || changes > 3 {
                return Err(if f.code == "other_region" { Fail::with("step_failed", &[&steps[0].depot.to_string()]) } else { f });
            }
        }
        self.settle(job, dir)
    }

    fn use_japan(&self, dir: &Path, steps: &mut Vec<Step>, modes: &[String], refused: &mut BTreeSet<u32>) -> bool {
        let found: Vec<(u32, u64)> = modes.iter().filter_map(|m| depots::japan(m)).collect();
        if found.len() < modes.len() {
            return false;
        }
        for (depot, manifest) in found {
            let theirs = |s: &Step| depots::japan_for(s.depot).is_some_and(|j| j.0 == depot);
            let Some(item) = steps.iter().find(|s| theirs(s)).map(|s| s.item) else { return false };
            let others: BTreeSet<u32> = steps.iter().filter(|s| theirs(s)).map(|s| s.depot).collect();
            records::drop_unfinished(dir, &others);
            refused.retain(|d| !others.contains(d));
            steps.retain(|s| !others.contains(&s.depot));
            steps.push(Step { item, depot, manifest });
            self.line(&format!("Steam gives this account the Japanese version, depot {depot}."));
        }
        steps.sort_by_key(|s| depots::place_of(s.depot));
        true
    }

    fn learn(&self, pass: &Pass, refused: &mut BTreeSet<u32>, told: &mut BTreeSet<u32>) {
        if !pass.judged.get() || pass.judge().is_err_and(|f| f.code != "other_region") {
            return;
        }
        for d in pass.asked.borrow().iter() {
            refused.remove(d);
        }
        refused.extend(pass.refused.borrow().iter().filter(|d| depots::can_be_refused(**d)));
        records::keep_refused(pass.dir, refused);
        for d in pass.refused.borrow().iter() {
            if depots::NOT_IN_EVERY_EDITION.contains(d) && told.insert(*d) {
                self.line(&format!("This account's edition of the game was sold without depot {d}, so the install carries on without it."));
            }
            let mine = depots::versions(*d).into_iter().find(|o| !refused.contains(&o.0));
            if let Some((other, _)) = mine.filter(|_| told.insert(*d)) {
                self.line(&format!("Depot {d} is another region's version of {other}. Steam gives this account {other}, so nothing is missing."));
            }
        }
    }

    fn fetch(&self, job: &Job, dir: &Path, picked: &[Step], password: &mut Option<String>, refused: &mut BTreeSet<u32>, told: &mut BTreeSet<u32>, also: &BTreeSet<String>) -> Result<(), Fail> {
        let asked_too = |s: &Step| also.contains(s.item) && depots::region(s.depot).is_some();
        if !records::restore(dir) && records::set_aside_damaged(dir) {
            self.line("The download record was damaged, so every file is checked again.");
        }
        let verify = self.state().kind == "verify";
        records::drop_unfinished(dir, refused);
        let done = records::finished(dir);
        let todo: Vec<(u32, u64)> = picked.iter().filter(|s| done.get(&s.depot) != Some(&s.manifest) || asked_too(s)).map(|s| (s.depot, s.manifest)).collect();
        if todo.iter().any(|(d, m)| !refused.contains(d) && records::files_of(dir, *d, *m).is_none()) {
            self.change(|s| s.phase = "sizes");
            let pass = self.pass(job, dir, &[], picked, &done, None);
            *pass.asked.borrow_mut() = todo.iter().map(|w| w.0).collect();
            let r = self.tries(&pass, &list_args(dir, &todo, &job.user, job.code), password);
            for (d, m) in &todo {
                let _ = std::fs::remove_file(dir.join(format!("manifest_{d}_{m}.txt")));
            }
            r?;
            self.learn(&pass, refused, told);
            records::drop_unfinished(dir, refused);
        }
        let done = records::finished(dir);
        let steps: Vec<Step> = picked.iter().filter(|s| !refused.contains(&s.depot)).cloned().collect();
        let asks: Vec<(u32, u64)> = picked.iter().filter(|s| refused.contains(&s.depot)).map(|s| (s.depot, s.manifest)).collect();
        if self.stopping() {
            return Err(Fail::new("stopped"));
        }
        let forced = steps.iter().filter(|s| asked_too(s)).map(|s| s.depot).collect();
        let run = to_run(dir, &steps, &done, refused, &forced, verify);
        let expected = asks.iter().map(|a| a.0).collect();
        let pass = self.pass(job, dir, &run, picked, &done, Some(expected));
        let together = other_version(&steps, &done);
        self.change(|s| s.steps = run.len());
        if let (Some(bytes), Some(free)) = (records::bytes_to_fetch(dir, &pass.left()), sys::free_space(dir)) {
            if bytes > 0 && bytes + SPARE_SPACE > free {
                return Err(Fail::with("no_space", &[&bytes.to_string(), &free.to_string()]));
            }
        }
        let mut left = RETRIES;
        loop {
            if pass.left().is_empty() {
                break;
            }
            let wanted = if together { pass.every() } else { pass.left() };
            let first = wanted[0];
            if self.stopping() {
                return Err(Fail::new("stopped"));
            }
            self.change(|s| {
                s.phase = "start";
                s.busy = "";
                s.left = 0;
                s.total = pass.total;
            });
            let from = self.state().pct;
            let mut asked: Vec<(u32, u64)> = wanted.iter().chain(&asks).copied().collect();
            asked.sort_by_key(|a| depots::place_of(a.0));
            *pass.asked.borrow_mut() = asked.iter().map(|a| a.0).collect();
            let mut args = download_args(dir, &asked, &job.user, job.code);
            args.extend(without_unused(dir, &wanted));
            let mut r = self.tries(&pass, &args, password);
            self.learn(&pass, refused, told);
            let now = records::finished(dir);
            pass.done.borrow_mut().retain(|d| !wanted.iter().any(|w| w.0 == *d && now.get(d) != Some(&w.1)));
            let rest = pass.left();
            if r.is_ok() {
                if let Some(miss) = rest.first() {
                    r = Err(Fail::with("step_failed", &[&miss.0.to_string()]));
                }
            }
            if rest.len() < wanted.len() || self.state().pct > from + 0.5 {
                left = RETRIES;
            }
            match r {
                Ok(()) => break,
                Err(f) if can_retry(f.code) && left > 0 && !self.stopping() => {
                    let longer = [6, 3, 1][(left as usize - 1).min(2)];
                    left -= 1;
                    let _ = records::set_aside_damaged(dir);
                    self.change(|s| {
                        s.busy = "waiting";
                        s.speed = 0;
                    });
                    let until = Instant::now() + self.retry_wait * longer;
                    while Instant::now() < until && !self.stopping() {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
                Err(f) if f.code == "step_failed" => return Err(Fail::with("step_failed", &[&pass.part().map_or(first.0, |p| p.depot).to_string()])),
                Err(f) => return Err(f),
            }
        }
        records::keep(dir);
        Ok(())
    }

    fn settle(&self, job: &Job, dir: &Path) -> Result<(), Fail> {
        let verify = self.state().kind == "verify";
        let picked = language::single_pick(&job.picks).filter(|_| !verify);
        self.tell_language(language_text(dir, language::settle(dir, picked, &job.game_lang))?);
        Ok(())
    }

    fn tell_language(&self, text: Option<String>) {
        if text.is_some() && self.run.lock().unwrap().language != text {
            self.line(text.as_deref().unwrap_or_default());
            self.run.lock().unwrap().language = text;
        }
    }

    fn pass<'a>(&self, job: &'a Job, dir: &'a Path, run: &[(Step, bool)], steps: &'a [Step], done: &BTreeMap<u32, u64>, expected: Option<BTreeSet<u32>>) -> Pass<'a> {
        let files: Vec<Vec<Entry>> = run.iter().map_while(|(s, _)| records::files_of(dir, s.depot, s.manifest)).collect();
        let known = files.len() == run.len();
        let owner = last_owner(&files);
        let size = |n: usize| files[n].iter().filter(|f| owner[&f.key()] == n).map(|f| f.size).sum();
        let sizes: Vec<u64> = (0..run.len()).map(|n| if known { size(n) } else { 0 }).collect();
        let total: u64 = sizes.iter().sum();
        let mut before = 0;
        let mut parts = vec![];
        for (n, ((s, _), size)) in run.iter().zip(sizes).enumerate() {
            let span = if total > 0 {
                (before as f64 / total as f64, size as f64 / total as f64)
            } else {
                (n as f64 / run.len() as f64, 1.0 / run.len() as f64)
            };
            let checking = done.get(&s.depot) == Some(&s.manifest);
            parts.push(Part { item: s.item, depot: s.depot, manifest: s.manifest, size, before, span, checking });
            before += size;
        }
        let skipped = run.iter().filter(|(_, need)| !need).map(|(s, _)| s.depot).collect();
        Pass {
            job,
            dir,
            parts,
            total,
            on: Cell::new(None),
            done: RefCell::new(skipped),
            steps,
            before: done.clone(),
            expected,
            asked: RefCell::default(),
            refused: RefCell::default(),
            judged: Cell::new(false),
            halt: RefCell::new(None),
            here: RefCell::default(),
            watch: RefCell::default(),
        }
    }

    fn tries(&self, pass: &Pass, args: &[String], password: &mut Option<String>) -> Result<(), Fail> {
        match self.recorded(pass, args, password) {
            Err(f) if f.code == "saved_sign_in_old" && !self.stopping() => self.recorded(pass, args, password),
            r => r,
        }
    }

    fn recorded(&self, pass: &Pass, args: &[String], password: &mut Option<String>) -> Result<(), Fail> {
        pass.on.set(None);
        pass.look_around();
        pass.refused.borrow_mut().clear();
        pass.judged.set(false);
        *pass.halt.borrow_mut() = None;
        records::begin(pass.dir);
        let r = self.once(pass, args, password);
        records::restore(pass.dir);
        r
    }

    fn once(&self, pass: &Pass, args: &[String], password: &mut Option<String>) -> Result<(), Fail> {
        if self.stopping() {
            return Err(Fail::new("stopped"));
        }
        let leash = sys::Leash::new();
        let mut child = tool::command(&pass.job.tool)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(spawn_fail)?;
        if let Some(l) = &leash {
            l.hold(&child);
        }
        self.run.lock().unwrap().stdin = child.stdin.take();
        let (tx, rx) = channel::<(usize, Vec<u8>)>();
        let pipes: [Box<dyn Read + Send>; 2] = [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
        for (k, mut p) in pipes.into_iter().enumerate() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = p.read(&mut buf) {
                    if n == 0 || tx.send((k, buf[..n].to_vec())).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut held = [Vec::<u8>::new(), Vec::new()];
        let mut found: Option<Fail> = None;
        let mut seen = 0.0f64;
        let mut meter = Meter::default();
        let mut killed = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok((k, data)) => {
                    held[k].extend(data);
                    while let Some(i) = held[k].iter().position(|b| *b == b'\n' || *b == b'\r') {
                        let raw: Vec<u8> = held[k].drain(..=i).collect();
                        self.read_line(pass, &String::from_utf8_lossy(&raw[..i]), true, password, &mut found, &mut seen);
                    }
                    let rest = String::from_utf8_lossy(&held[k]).to_string();
                    if asks_inline(&rest) && prompt_of(&rest).is_some() {
                        held[k].clear();
                        self.read_line(pass, &rest, false, password, &mut found, &mut seen);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if (self.stopping() || pass.halt.borrow().is_some()) && !killed {
                let _ = child.kill();
                killed = true;
            }
            self.measure(pass, &child, seen, &mut meter);
        }
        for h in held {
            self.read_line(pass, &String::from_utf8_lossy(&h), true, password, &mut found, &mut seen);
        }
        self.run.lock().unwrap().stdin = None;
        let status = child.wait();
        if let Some(p) = pass.part().filter(|p| pass.watch.borrow().downloading && !pass.done.borrow().contains(&p.depot)) {
            watch::keep(pass.dir, p.depot, p.manifest, pass.watch.borrow().good);
        }
        self.change(|s| {
            s.prompt = "";
            s.wrong_code = false;
        });
        if self.stopping() {
            return Err(Fail::new("stopped"));
        }
        if !pass.judged.get() && !pass.refused.borrow().is_empty() && found.is_none() {
            self.decide(pass);
        }
        if let Some(f) = pass.halt.take() {
            return Err(f);
        }
        match status {
            Ok(s) if s.success() => match found {
                Some(f) if f.code == "not_owned" || f.code == "version_gone" => Err(f),
                _ => Ok(()),
            },
            _ => Err(found.unwrap_or_else(|| Fail::with("step_failed", &[&self.state().depot.to_string()]))),
        }
    }

    fn decide(&self, pass: &Pass) {
        pass.judged.set(true);
        let mut r = pass.judge();
        if r.is_ok() && pass.expected.is_some() && self.state().kind == "install" {
            let job = pass.job;
            r = language_text(pass.dir, language::ahead(pass.dir, &job.picks, &job.game_lang)).map(|t| self.tell_language(t));
        }
        *pass.halt.borrow_mut() = r.err();
    }

    fn read_line(&self, pass: &Pass, text: &str, whole: bool, password: &mut Option<String>, found: &mut Option<Fail>, seen: &mut f64) {
        let t = text.trim_end();
        if t.trim().is_empty() {
            return;
        }
        let ask = prompt_of(t);
        if ask == Some("password") && !whole {
            self.line(t);
            if let Some(p) = password.take() {
                if let Some(si) = self.run.lock().unwrap().stdin.as_mut() {
                    let _ = si.write_all(format!("{p}\n").as_bytes());
                    let _ = si.flush();
                }
                return;
            }
            self.change(|s| s.prompt = "password");
            return;
        }
        if let Some(kind) = ask {
            self.line(t);
            self.change(|s| s.prompt = kind);
            return;
        }
        if t.contains("2-factor auth code you have provided is incorrect") {
            self.change(|s| s.wrong_code = true);
        }
        if t.trim() == "Done!" || t.starts_with("Got ") || t.starts_with("Using Steam3 suggested") {
            self.change(|s| {
                s.prompt = "";
                s.wrong_code = false;
            });
        }
        if pass.halt.borrow().is_some() {
            return;
        }
        if t.starts_with("Warning: Unable to load filelist") {
            *pass.halt.borrow_mut() = Some(Fail::with("step_failed", &[&pass.steps[0].depot.to_string()]));
        }
        if let Some(d) = refused(t) {
            pass.refused.borrow_mut().insert(d);
        }
        if t.starts_with("Processing depot ") && !pass.judged.get() {
            self.decide(pass);
        }
        if let Some(n) = started(t).and_then(|d| pass.parts.iter().position(|p| p.depot == d)) {
            let p = &pass.parts[n];
            records::mark(pass.dir, p.depot, records::UNFINISHED);
            *pass.watch.borrow_mut() = pass.watch_part(n);
            pass.on.set(Some(n));
            *seen = 0.0;
            self.change(|s| {
                s.phase = "files";
                s.busy = "";
                s.left = 0;
                s.checked = 0;
                s.to_check = pass.watch.borrow().to_check();
                s.step = n + 1;
                s.item = p.item;
                s.depot = p.depot;
                s.got = s.got.max(p.before);
                s.pct = s.pct.max(p.span.0 * 100.0);
            });
        }
        if let Some(p) = completed(t).and_then(|d| pass.parts.iter().find(|p| p.depot == d)) {
            records::mark(pass.dir, p.depot, p.manifest);
            pass.done.borrow_mut().insert(p.depot);
            watch::forget(pass.dir);
            self.change(|s| {
                s.pct = s.pct.max((p.span.0 + p.span.1) * 100.0);
                s.got = s.got.max(p.before + p.size);
            });
        }
        pass.watch.borrow_mut().line(pass.dir, t);
        if let Some(p) = percent(t) {
            *seen = seen.max(p.min(100.0) / 100.0);
        }
        if let Some(f) = trouble(t) {
            let weak = found.as_ref().is_none_or(|x| x.code == "step_failed");
            if weak {
                *found = Some(f);
            }
        }
        self.line(t);
    }

    fn measure(&self, pass: &Pass, child: &Child, seen: f64, meter: &mut Meter) {
        let at = Instant::now();
        let before = meter.last;
        if before.is_some_and(|l| at - l.at < Duration::from_millis(500)) {
            return;
        }
        let (read, wrote) = sys::disk_use(child).unwrap_or_else(|| before.map_or((0, 0), |l| (l.read, l.wrote)));
        let now = Io { at, read, wrote };
        meter.last = Some(now);
        let (Some(part), Some(before)) = (pass.part(), before) else { return };
        let mut w = pass.watch.borrow_mut();
        let was = w.downloading;
        w.tick(Some(before), now);
        let (downloading, good, checked, to_check) = (w.downloading, w.good.min(part.size), w.checked(), w.to_check());
        let missing = w.missing().min(part.size);
        let fetched = w.fetched().min(missing);
        drop(w);
        if downloading {
            if was {
                let rate = now.wrote.saturating_sub(before.wrote) as f64 / (now.at - before.at).as_secs_f64();
                meter.speed = if meter.speed == 0.0 { rate } else { meter.speed * 0.8 + rate * 0.2 };
            }
            meter.pace.add(now);
            if meter.noted.is_none_or(|n| n.elapsed() > Duration::from_secs(5)) {
                meter.noted = Some(at);
                watch::keep(pass.dir, part.depot, part.manifest, good);
            }
        } else if to_check > 0 {
            meter.speed = 0.0;
            meter.pace.clear();
        }
        let known = if part.checking {
            let there = part.size - missing;
            fetched + if to_check > 0 { (checked as f64 / to_check as f64 * there as f64) as u64 } else { 0 }
        } else {
            good
        };
        let known = known.max((seen * part.size as f64) as u64 * u64::from(part.checking)).min(part.size / 1000 * 999);
        let share = if part.size > 0 { known as f64 / part.size as f64 } else { seen };
        let left = if downloading && !(part.checking && missing == 0) { meter.pace.seconds(pass.to_fetch(), self.steady) } else { 0 };
        self.change(|s| {
            let (pct, got) = ((part.span.0 + part.span.1 * share) * 100.0, part.before + known);
            let back = got + (64 << 20) < s.got;
            if back || pct > s.pct {
                s.pct = pct.min(100.0);
            }
            if back || got > s.got {
                s.got = got;
            }
            s.busy = if downloading { "download" } else if to_check > 0 { "check" } else { "" };
            s.speed = if downloading { meter.speed as u64 } else { 0 };
            s.checked = checked;
            s.to_check = to_check;
            s.left = left;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pick_has_the_bat_arguments() {
        let all: Vec<String> = depots::MODES.iter().chain(depots::LANGS).map(|i| i.id.to_string()).collect();
        assert_eq!(plan(&all).len(), 86);
        assert_eq!(plan(&all)[0].depot, 2278284);
        for i in depots::MODES.iter().chain(depots::LANGS) {
            let p = plan(&[i.id.to_string()]);
            assert_eq!(p.len(), i.depots.len());
            let wanted: Vec<(u32, u64)> = p.iter().map(|s| (s.depot, s.manifest)).collect();
            assert_eq!(wanted, i.depots);
            let ids = |f: fn(&(u32, u64)) -> String| i.depots.iter().map(f).collect::<Vec<_>>().join(" ");
            let a = download_args(Path::new("X"), &wanted, "me", false).join(" ");
            assert_eq!(a, format!("-app 1938090 -depot {} -manifest {} -dir X -validate -username me -remember-password", ids(|d| d.0.to_string()), ids(|d| d.1.to_string())));
            assert!(download_args(Path::new("X"), &wanted, "me", true).ends_with(&["-no-mobile".to_string()]));
        }
        let longest: usize = download_args(Path::new("X"), &plan(&all).iter().map(|s| (s.depot, s.manifest)).collect::<Vec<_>>(), "me", true).iter().map(|a| a.len() + 3).sum();
        assert!(longest < 8000);
        assert_eq!(depots::MODE_BUTTONS, ["cp", "mp", "zm", "wz"]);
    }

    #[test]
    fn prompts_come_from_depotdownloader_text() {
        assert_eq!(prompt_of("Enter account password for \"me\": "), Some("password"));
        assert_eq!(prompt_of("STEAM GUARD! Use the Steam Mobile App to confirm your sign in..."), Some("phone"));
        assert_eq!(prompt_of("STEAM GUARD! Please enter your 2-factor auth code from your authenticator app: "), Some("code"));
        assert_eq!(prompt_of("STEAM GUARD! Please enter the auth code sent to the email at a***@b.c: "), Some("email"));
        assert_eq!(prompt_of("Please enter your 2 factor auth code from your authenticator app: "), Some("code"));
        assert_eq!(prompt_of("Please enter the authentication code sent to your email address: "), Some("email"));
        assert_eq!(prompt_of("This account is protected by Steam Guard."), None);
        assert_eq!(prompt_of("The previous 2-factor auth code you have provided is incorrect."), None);
        assert_eq!(prompt_of("Logging 'me' into Steam3..."), None);
        assert_eq!(percent(" 42.50% D:\\x"), Some(42.5));
        assert_eq!(percent("100.00% D:\\x"), Some(100.0));
        assert_eq!(percent("Pre-allocating 5% x"), None);
        assert_eq!(started("Downloading depot 4098669"), Some(4098669));
        assert_eq!(started("Downloading depot 4098669 manifest"), None);
        assert_eq!(completed("Depot 4098669 - Downloaded 5 bytes (9 bytes uncompressed)"), Some(4098669));
        assert_eq!(completed("Depot 4098669 is not available from this account."), None);
    }
}
