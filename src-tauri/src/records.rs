use crate::{depots, watch};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const FOLDER: &str = ".DepotDownloader";
const PAYLOAD: u32 = 0x71F6_17D0;
const END: u32 = 0x32C4_15AB;
const DIR_FLAG: u64 = 64;
const LINK_FLAG: u64 = 512;
const BIG: u64 = 1 << 20;
const NOT_WRITTEN_YET: u64 = 64 << 20;
pub const UNFINISHED: u64 = u64::MAX;

pub fn folder(dir: &Path) -> PathBuf {
    dir.join(FOLDER)
}
pub fn config_path(dir: &Path) -> PathBuf {
    folder(dir).join("depot.config")
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..70).step_by(7) {
        let x = *b.get(*i)?;
        *i += 1;
        if shift < 64 {
            v |= ((x & 0x7f) as u64) << shift;
        }
        if x & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

struct Field<'a> {
    id: u64,
    num: u64,
    bytes: Option<&'a [u8]>,
}

fn fields(b: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let key = varint(b, &mut i)?;
        let id = key >> 3;
        let mut take = |n: usize| {
            let s = b.get(i..i.checked_add(n)?)?;
            i += n;
            Some(s)
        };
        match key & 7 {
            0 => {
                let num = varint(b, &mut i)?;
                out.push(Field { id, num, bytes: None });
            }
            1 => {
                let num = u64::from_le_bytes(take(8)?.try_into().ok()?);
                out.push(Field { id, num, bytes: None });
            }
            2 => {
                let n = varint(b, &mut i)? as usize;
                let s = b.get(i..i.checked_add(n)?)?;
                i += n;
                out.push(Field { id, num: 0, bytes: Some(s) });
            }
            5 => {
                let num = u32::from_le_bytes(take(4)?.try_into().ok()?) as u64;
                out.push(Field { id, num, bytes: None });
            }
            _ => return None,
        }
    }
    Some(out)
}

pub fn parse_config(raw: &[u8]) -> Option<BTreeMap<u32, u64>> {
    let mut out = BTreeMap::new();
    if raw.is_empty() {
        return Some(out);
    }
    let mut data = vec![];
    flate2::read::DeflateDecoder::new(raw).read_to_end(&mut data).ok()?;
    for f in fields(&data)? {
        let Some(entry) = f.bytes.filter(|_| f.id == 1) else { continue };
        let (mut depot, mut manifest) = (0u32, 0u64);
        for e in fields(entry)? {
            match e.id {
                1 => depot = e.num as u32,
                2 => manifest = e.num,
                _ => {}
            }
        }
        out.insert(depot, manifest);
    }
    Some(out)
}

fn put_varint(mut n: u64, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub fn build_config(done: &BTreeMap<u32, u64>) -> std::io::Result<Vec<u8>> {
    let mut data = vec![];
    for (depot, manifest) in done {
        let mut entry = vec![8];
        put_varint(*depot as u64, &mut entry);
        entry.push(16);
        put_varint(*manifest, &mut entry);
        data.push(10);
        put_varint(entry.len() as u64, &mut data);
        data.extend(entry);
    }
    let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
    z.write_all(&data)?;
    z.finish()
}

fn kept_path(dir: &Path) -> PathBuf {
    folder(dir).join("depot.config.kept")
}

fn read_kept(dir: &Path) -> Option<BTreeMap<u32, u64>> {
    parse_config(&std::fs::read(kept_path(dir)).ok()?).filter(|m| !m.is_empty())
}

fn write_whole(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let part = p.with_extension("part");
    let mut f = std::fs::File::create(&part)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&part, p)
}

pub fn finished(dir: &Path) -> BTreeMap<u32, u64> {
    let Ok(raw) = std::fs::read(config_path(dir)) else { return BTreeMap::new() };
    parse_config(&raw).filter(|m| !m.is_empty()).or_else(|| read_kept(dir)).unwrap_or_default()
}

pub fn ours(dir: &Path) -> bool {
    kept_path(dir).is_file() || running_path(dir).is_file()
}

fn running_path(dir: &Path) -> PathBuf {
    folder(dir).join("depot.config.running")
}

fn write_kept(dir: &Path, done: &BTreeMap<u32, u64>) {
    if let Ok(data) = build_config(done) {
        let _ = write_whole(&kept_path(dir), &data);
    }
}

pub fn keep(dir: &Path) {
    let done = finished(dir);
    if !done.is_empty() {
        write_kept(dir, &done);
    }
}

pub fn begin(dir: &Path) {
    let done = finished(dir);
    if folder(dir).is_dir() {
        write_kept(dir, &done);
        let _ = std::fs::write(running_path(dir), b"");
    }
}

pub fn mark(dir: &Path, depot: u32, manifest: u64) {
    if running_path(dir).is_file() {
        let mut done = read_kept(dir).unwrap_or_default();
        done.insert(depot, manifest);
        write_kept(dir, &done);
    }
}

pub fn restore(dir: &Path) -> bool {
    let p = config_path(dir);
    let running = running_path(dir).is_file();
    let raw = std::fs::read(&p).ok();
    let read = raw.as_deref().map(|r| parse_config(r).filter(|m| !m.is_empty()));
    let lost = matches!(read, Some(None));
    if !lost && !running {
        return false;
    }
    let kept = read_kept(dir).unwrap_or_default();
    let now = read.flatten().unwrap_or_default();
    let mut done = now.clone();
    for (d, m) in &kept {
        if done.get(d).is_none_or(|x| *x == UNFINISHED) {
            done.insert(*d, *m);
        }
    }
    let ok = done == now || build_config(&done).and_then(|data| write_whole(&p, &data)).is_ok();
    if ok && running {
        let _ = std::fs::remove_file(running_path(dir));
    }
    lost && ok && !kept.is_empty()
}

pub fn set_aside_damaged(dir: &Path) -> bool {
    let p = config_path(dir);
    let Ok(raw) = std::fs::read(&p) else { return false };
    if parse_config(&raw).is_some() {
        return false;
    }
    let mut n = 1;
    loop {
        let to = folder(dir).join(format!("depot.config.damaged{n}"));
        if !to.exists() {
            return std::fs::rename(&p, &to).is_ok();
        }
        n += 1;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub sha: Vec<u8>,
}

impl Entry {
    pub fn key(&self) -> String {
        self.name.to_lowercase()
    }
    pub fn same(&self, other: &Entry) -> bool {
        self.size == other.size && self.sha == other.sha
    }
    pub fn there(&self, dir: &Path) -> bool {
        std::fs::metadata(dir.join(&self.name)).is_ok_and(|m| m.is_file() && m.len() == self.size)
    }
}

pub fn manifest_path(dir: &Path, depot: u32, manifest: u64) -> PathBuf {
    folder(dir).join(format!("{depot}_{manifest}.manifest"))
}

pub fn parse_manifest(b: &[u8]) -> Option<Vec<Entry>> {
    let word = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let mut i = 0;
    let mut files = None;
    while let Some(magic) = word(i) {
        if magic == END {
            break;
        }
        let len = word(i + 4)? as usize;
        i += 8;
        let block = b.get(i..i.checked_add(len)?)?;
        i += len;
        if magic != PAYLOAD {
            continue;
        }
        let mut v = vec![];
        for f in fields(block)? {
            let Some(m) = f.bytes.filter(|_| f.id == 1) else { continue };
            let (mut name, mut size, mut flags, mut sha) = (String::new(), 0, 0, vec![]);
            for e in fields(m)? {
                match (e.id, e.bytes) {
                    (1, Some(s)) => name = String::from_utf8_lossy(s).trim_end_matches('\0').replace('\\', "/"),
                    (2, None) => size = e.num,
                    (3, None) => flags = e.num,
                    (5, Some(s)) => sha = s.to_vec(),
                    _ => {}
                }
            }
            if flags & (DIR_FLAG | LINK_FLAG) == 0 && !name.is_empty() {
                v.push(Entry { name, size, sha });
            }
        }
        files = Some(v);
    }
    files
}

pub fn files_of(dir: &Path, depot: u32, manifest: u64) -> Option<Vec<Entry>> {
    parse_manifest(&std::fs::read(manifest_path(dir, depot, manifest)).ok()?)
}

pub fn depot_done(dir: &Path, done: &BTreeMap<u32, u64>, depot: u32, manifest: u64) -> bool {
    if done.get(&depot) != Some(&manifest) {
        return false;
    }
    match files_of(dir, depot, manifest) {
        Some(files) => files.iter().filter(|f| f.size >= BIG).all(|f| dir.join(&f.name).is_file()),
        None => dir.is_dir(),
    }
}

pub fn item_done(dir: &Path, done: &BTreeMap<u32, u64>, wanted: &[(u32, u64)]) -> bool {
    wanted.iter().all(|(d, m)| ready(dir, done, *d, *m))
}

pub fn ready(dir: &Path, done: &BTreeMap<u32, u64>, depot: u32, manifest: u64) -> bool {
    let mut all = depots::versions(depot);
    all.push((depot, manifest));
    let there = |d: &(u32, u64)| depot_done(dir, done, d.0, d.1);
    let halfway = all.len() > 1 && all.iter().any(|d| done.get(&d.0) == Some(&UNFINISHED));
    if depots::NOT_IN_EVERY_EDITION.contains(&depot) && done.get(&depot) != Some(&UNFINISHED) && refused(dir).contains(&depot) {
        return true;
    }
    !halfway && (all.iter().any(there) || depots::japan_for(depot).iter().any(there))
}

fn refused_path(dir: &Path) -> PathBuf {
    folder(dir).join("depot.refused")
}

pub fn refused(dir: &Path) -> BTreeSet<u32> {
    let text = std::fs::read_to_string(refused_path(dir)).unwrap_or_default();
    let all: BTreeSet<u32> = text.lines().filter_map(|l| l.trim().parse().ok()).collect();
    let fits = |d: &u32| depots::NOT_IN_EVERY_EDITION.contains(d) || depots::versions(*d).iter().any(|o| !all.contains(&o.0));
    all.iter().copied().filter(fits).collect()
}

pub fn keep_refused(dir: &Path, list: &BTreeSet<u32>) {
    let text: String = list.iter().map(|d| format!("{d}\n")).collect();
    let _ = if list.is_empty() { std::fs::remove_file(refused_path(dir)) } else { write_whole(&refused_path(dir), text.as_bytes()) };
}

pub fn drop_unfinished(dir: &Path, refused: &BTreeSet<u32>) {
    let mut done = finished(dir);
    let cut: Vec<u32> = refused.iter().copied().filter(|d| done.get(d) == Some(&UNFINISHED)).collect();
    for d in &cut {
        done.remove(d);
        for (other, _) in depots::versions(*d).into_iter().chain(depots::japan_for(*d)) {
            done.remove(&other);
        }
    }
    if !cut.is_empty() && build_config(&done).and_then(|data| write_whole(&config_path(dir), &data)).is_ok() {
        write_kept(dir, &done);
    }
}

fn undecided(dir: &Path, done: &BTreeMap<u32, u64>) -> (HashMap<String, Entry>, Vec<Entry>) {
    let mut whole: HashMap<String, Entry> = HashMap::new();
    let mut other = vec![];
    for (depot, manifest) in depots::every() {
        let state = done.get(&depot);
        if state != Some(&manifest) && state != Some(&UNFINISHED) {
            continue;
        }
        for f in files_of(dir, depot, manifest).unwrap_or_default() {
            if state == Some(&UNFINISHED) {
                other.push(f);
            } else if let Some(old) = whole.insert(f.key(), f.clone()).filter(|old| !old.same(&f)) {
                other.push(old);
            }
        }
    }
    (whole, other)
}

pub fn left_to_download(dir: &Path, wanted: &[(u32, u64)]) -> Option<(u64, bool)> {
    let done = finished(dir);
    let (mut whole, other) = undecided(dir, &done);
    for f in &other {
        if whole.get(&f.key()).is_some_and(|w| !w.same(f)) {
            whole.remove(&f.key());
        }
    }
    let mut last = HashMap::new();
    for (d, m) in wanted {
        last.extend(files_of(dir, *d, *m)?.into_iter().map(|f| (f.key(), (f, (*d, *m)))));
    }
    let (mut left, mut sure) = (0, true);
    for part in wanted {
        let (mut certain, mut doubtful, mut absent) = (0, 0, 0);
        for (key, (f, _)) in last.iter().filter(|(_, (_, owner))| owner == part) {
            if whole.get(key).is_some_and(|w| w.same(f)) && f.there(dir) {
                certain += f.size;
            } else if dir.join(&f.name).exists() {
                doubtful += f.size;
            } else {
                absent += f.size;
            }
        }
        let good = watch::left_off(dir, part.0, part.1).saturating_sub(certain + absent + NOT_WRITTEN_YET).min(doubtful);
        left += absent + doubtful - good;
        sure = sure && doubtful == 0;
    }
    Some((left, sure))
}

pub fn space_needed(dir: &Path, depots: &[(u32, u64)]) -> Option<u64> {
    let mut last = HashMap::new();
    for (d, m) in depots {
        last.extend(files_of(dir, *d, *m)?.into_iter().map(|f| (f.key(), f)));
    }
    let have = |f: &Entry| std::fs::metadata(dir.join(&f.name)).map_or(0, |x| x.len());
    Some(last.values().map(|f| f.size.saturating_sub(have(f))).sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_record_comes_back() {
        let dir = std::env::temp_dir().join(format!("record_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(folder(&dir)).unwrap();
        let done = BTreeMap::from([(4098669, 6526385639908902861), (4098668, 70898899935997720)]);
        let good = build_config(&done).unwrap();
        assert_eq!(parse_config(&good), Some(done.clone()));
        std::fs::write(config_path(&dir), &good).unwrap();
        assert!(!restore(&dir));
        begin(&dir);
        mark(&dir, 4098668, UNFINISHED);
        assert_eq!(finished(&dir), done);
        for bad in [&good[..0], &good[..5], &good[..good.len() - 1], b"\xff\xff"] {
            std::fs::write(config_path(&dir), bad).unwrap();
            assert_eq!(finished(&dir), BTreeMap::from([(4098669, 6526385639908902861), (4098668, UNFINISHED)]));
            assert!(restore(&dir));
            assert_eq!(parse_config(&std::fs::read(config_path(&dir)).unwrap()), Some(finished(&dir)));
        }
        std::fs::remove_file(config_path(&dir)).unwrap();
        assert!(finished(&dir).is_empty() && !restore(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_cut_off_run_only_loses_the_depot_it_was_on() {
        let dir = std::env::temp_dir().join(format!("cut_off_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(folder(&dir)).unwrap();
        let put = |m: &[(u32, u64)]| std::fs::write(config_path(&dir), build_config(&m.iter().copied().collect()).unwrap()).unwrap();
        put(&[(1, 11), (2, 22), (3, 33), (9, 5)]);
        begin(&dir);
        put(&[(1, UNFINISHED), (2, UNFINISHED), (3, UNFINISHED), (4, UNFINISHED), (9, 5)]);
        mark(&dir, 1, UNFINISHED);
        put(&[(1, 11), (2, UNFINISHED), (3, UNFINISHED), (4, UNFINISHED), (9, 5)]);
        mark(&dir, 1, 11);
        mark(&dir, 2, UNFINISHED);
        assert!(!restore(&dir));
        let want = BTreeMap::from([(1, 11), (2, UNFINISHED), (3, 33), (4, UNFINISHED), (9, 5)]);
        assert_eq!(finished(&dir), want);
        assert!(!restore(&dir));
        put(&[(3, UNFINISHED)]);
        assert!(!restore(&dir));
        assert_eq!(finished(&dir).get(&3), Some(&UNFINISHED));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
