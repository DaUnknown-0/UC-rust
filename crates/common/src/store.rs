//! Large pictures and sounds that are not in the DLL. They lie in a folder of BepInEx and come from the asset repository of the mod.
//!
//! At the start every file is compared with the catalog (size, SHA-256) in the background; what is missing or different is loaded again, and
//! files the catalog does not know are deleted, in that folder only. Hashing everything reads some hundred megabytes, so what was found right
//! is written down with its time stamp and hashed again only once a week. Only files that are right are read, and every read compares size and
//! time stamp once more. A missing file gives None: show the substitute and ask `waiting()` whether it may still arrive.
//! ```ignore
//! pub static ASSETS: Store = Store::new(Setup { name: "Unknown's Atlas", tag: "Atlas/Assets", folder: "atlas-assets", repo: "UnknownsAtlas-Assets",
//!     agent: "..", catalog: include_str!("../res/catalog.txt"), rank: |_| 0, packed: false, quiet: |_| false });
//! ASSETS.open();                       // when the mod loads
//! ASSETS.read("museum_floor_0.atx")
//! ```
//! `packed: true` when the catalog lists packages (.hwp) instead of single files: `read`, `exists`, `pending` and `names` then take the name of
//! a file inside ("hats.hw_santa_1.png"), `path`, `ready`, `all_ready` and `when_ready` the name of a package or the beginning of it.
//! Catalog: `python tools/catalog.py <C# catalog> <file>`, the first line is the tag of the repository, then `name|size|sha256`.
use super::download;
use game::engine;
use il2::host::{self, Dir};
use il2::prelude::*;
use il2::task;
use kit::http::Progress;
use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering::Relaxed, Arc};

const PARALLEL: usize = 4;
const TRIES: u8 = 4;
/// Seconds before try 2, 3, 4.
const PAUSE: [f32; 4] = [0.0, 10.0, 30.0, 60.0];
/// So many failures in a row without a single success: the source is out of reach, nothing more is asked in this session.
const GIVE_UP: u32 = 12;
const FULL_CHECK_DAYS: i64 = 7;
/// Next to the packages: what was found right.
const STAMPS: &str = "verified.txt";
const DAY: i64 = 864_000_000_000;

#[derive(Clone, Copy)]
pub struct Setup {
    /// The mod as the player reads it, and its name in the log.
    pub name: &'static str, pub tag: &'static str,
    pub folder: &'static str, pub repo: &'static str, pub agent: &'static str, pub catalog: &'static str,
    /// The lowest number is loaded first.
    pub rank: fn(&str) -> u8,
    /// The files are packages.
    pub packed: bool,
    /// Nobody waits for this one: it does not count in the line that says how far the downloads are.
    pub quiet: fn(&str) -> bool,
}
/// Size and time stamp of a file when it was found right.
type Stamp = (u64, i64);
/// What is inside a package: name to place and length. Empty for a single file.
type Index = Arc<HashMap<String, (u64, u32)>>;
type Right = (Stamp, Index);
#[derive(Clone, Copy)]
struct Item { name: &'static str, size: u64, sha: &'static str, extra: Option<Extra> }
/// Not from the catalog but found while the game runs: where it comes from and where it lies.
#[derive(Clone, Copy)]
struct Extra { url: &'static str, path: &'static str }
impl Item { fn path(&self, folder: &Path) -> PathBuf { self.extra.map_or_else(|| folder.join(self.name), |e| e.path.into()) } }
struct File { item: Item, right: Option<Right>, gone: bool, checked: bool, tries: u8, retry_at: f32, wanted: bool, progress: Arc<Progress> }
struct State { setup: Setup, version: &'static str, files: Vec<File>, by_name: HashMap<&'static str, usize>, known: Arc<Known>, queue: Vec<usize>, active: usize, checking: bool, loaded: u32, streak: u32, warned: bool, summed_up: bool, board: bool, arrived: Vec<fn(&str)>, waiting: Vec<(String, fn())> }
/// Where the files of another mod lie, which of them are on their way, and whether all with this beginning are there.
#[derive(Clone, Copy)]
pub struct Lender { pub path: fn(&str) -> Option<PathBuf>, pub waiting: fn(&str) -> bool, pub all_ready: fn(&str) -> bool }
/// The files of one mod. Empty until `open`.
pub struct Store { setup: Setup, lender: MainCell<Cell<Option<Lender>>>, state: MainCell<RefCell<Option<State>>>, board_at: MainCell<Cell<f32>>, from: MainCell<RefCell<Option<String>>> }
static OPEN: MainCell<RefCell<Vec<&'static Store>>> = MainCell::new(RefCell::new(Vec::new()));

// ---- looking at files, on any thread

/// What was found right in an earlier session: name to time stamp and checksum. Same file as the C# mods write.
#[derive(Default)]
struct Known { since: i64, files: HashMap<String, (i64, String)> }
impl Known {
    fn parse(text: &str, now: i64) -> Option<Known> {
        let mut l = text.lines();
        let since: i64 = l.next()?.trim().parse().ok()?;
        if !(0..=FULL_CHECK_DAYS * DAY).contains(&(now - since)) { return None; }
        let files = l.filter_map(|l| { let mut p = l.split('|'); Some((p.next()?.to_string(), (p.next()?.parse().ok()?, p.next()?.to_string()))) }).collect();
        Some(Known { since, files })
    }
    /// The mods with packages keep theirs next to them, with tabs and the size: name, size, time stamp, checksum.
    fn parse_packed(text: &str, now: i64) -> Option<Known> {
        let since = text.lines().find_map(|l| l.strip_prefix("#full\t")?.trim().parse().ok())?;
        if !(0..=FULL_CHECK_DAYS * DAY).contains(&(now - since)) { return None; }
        let files = text.lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.to_string(), (p.nth(1)?.parse().ok()?, p.next()?.to_string()))) }).collect();
        Some(Known { since, files })
    }
    fn text_packed<'a>(since: i64, files: impl Iterator<Item = (&'a str, Stamp, &'a str)>) -> String { files.map(|(n, (size, at), sha)| format!("{n}\t{size}\t{at}\t{sha}\r\n")).collect::<String>() + &format!("#full\t{since}\r\n") }
    fn text<'a>(since: i64, files: impl Iterator<Item = (&'a str, i64, &'a str)>) -> String { files.fold(format!("{since}\r\n"), |mut t, (n, at, sha)| { t += &format!("{n}|{at}|{sha}\r\n"); t }) }
}
/// Ticks of .NET: 100 ns since the year 1.
fn ticks(filetime: u64) -> i64 { filetime as i64 + 504_911_232_000_000_000 }
fn now_ticks() -> i64 { kit::Clock::utc().seconds() * 10_000_000 + 621_355_968_000_000_000 }
fn stamp(p: &Path) -> Option<Stamp> { let m = std::fs::metadata(p).ok()?; Some((m.file_size(), ticks(m.last_write_time()))) }
fn hash(p: &Path) -> Option<String> {
    use std::io::Read;
    let (mut f, mut h, mut b) = (std::fs::File::open(p).ok()?, kit::Hash::new(), vec![0u8; 1 << 16]);
    loop { match f.read(&mut b).ok()? { 0 => return Some(kit::hex(&h.done())), n => h.add(&b[..n]) } }
}
/// One file against the catalog. A wrong one is deleted, the download replaces it. `quick`: only by its time stamp, nothing is read or deleted.
fn check(folder: &Path, i: &Item, known: &Known, packed: bool, quick: bool) -> Option<Right> {
    let p = i.path(folder);
    let s = stamp(&p)?;
    let index = |s: Stamp| if packed { read_index(&p, s.0).map(|x| (s, Arc::new(x))) } else { Some((s, Index::default())) };
    let noted = s.0 == i.size && known.files.get(i.name).is_some_and(|(at, sha)| *at == s.1 && sha == i.sha);
    let right = if noted { index(s) } else if quick { return None } else if s.0 == i.size && hash(&p)?.eq_ignore_ascii_case(i.sha) { index(stamp(&p)?) } else { None };
    if right.is_none() && !quick { let _ = std::fs::remove_file(&p); }
    right
}
/// Package: "HWP1", number of files, for each the length of its name (u16), the name, its place (u64) and length (u32).
fn read_index(p: &Path, size: u64) -> Option<HashMap<String, (u64, u32)>> {
    use std::io::Read;
    let mut f = std::io::BufReader::new(std::fs::File::open(p).ok()?);
    let mut take = |n: usize| { let mut b = vec![0u8; n]; f.read_exact(&mut b).ok().map(|()| b) };
    if take(4)? != b"HWP1" { return None; }
    let n = u32::from_le_bytes(take(4)?.try_into().ok()?);
    (0..n).map(|_| {
        let l = u16::from_le_bytes(take(2)?.try_into().ok()?);
        let name = String::from_utf8(take(l.into())?).ok()?;
        let (at, len) = (u64::from_le_bytes(take(8)?.try_into().ok()?), u32::from_le_bytes(take(4)?.try_into().ok()?));
        (at.checked_add(len.into())? <= size).then_some((name, (at, len)))
    }).collect()
}
/// Deletes every file in the folder that the catalog does not list: number and bytes.
fn clean(folder: &Path, items: &[Item]) -> (usize, u64) {
    let names: std::collections::HashSet<String> = items.iter().map(|i| i.name.to_ascii_lowercase()).chain([STAMPS.to_string()]).collect();
    let Ok(dir) = std::fs::read_dir(folder) else { return (0, 0) };
    dir.flatten().filter(|e| !names.contains(&e.file_name().to_string_lossy().to_ascii_lowercase())).filter_map(|e| {
        let m = e.metadata().ok().filter(|m| m.is_file())?;
        std::fs::remove_file(e.path()).ok().map(|()| m.len())
    }).fold((0, 0), |(n, bytes), b| (n + 1, bytes + b))
}
fn parse(catalog: &'static str) -> (&'static str, Vec<Item>) {
    let mut l = catalog.lines();
    (l.next().unwrap_or(""), l.filter_map(|l| { let mut p = l.split('|'); Some(Item { name: p.next()?, size: p.next()?.parse().ok()?, sha: p.next()?, extra: None }) }).collect())
}

// ---- for the mod

fn folder(setup: &Setup) -> PathBuf { host::path(Dir::BepInEx).join(setup.folder) }
fn stamps(setup: &Setup) -> PathBuf { if setup.packed { return folder(setup).join(STAMPS); } host::path(Dir::BepInEx).join("cache").join(format!("{}.verified", setup.folder)) }
impl File { fn new(item: Item, right: Option<Right>) -> File { File { item, checked: right.is_some(), right, gone: false, tries: 0, retry_at: 0.0, wanted: false, progress: Arc::default() } } }
fn source(s: &Setup, version: &str) -> String { format!("https://raw.githubusercontent.com/{}/{}/{version}/files/", super::REPO_OWNER, s.repo) }
/// Where a file lies inside its package. For reading it on another thread: ask here for the place, read it there.
pub struct Place { path: PathBuf, at: u64, len: u32 }
impl Place {
    pub fn read(&self) -> Option<Vec<u8>> {
        use std::io::{Read, Seek, SeekFrom};
        let (mut f, mut b) = (std::fs::File::open(&self.path).ok()?, vec![0u8; self.len as usize]);
        f.seek(SeekFrom::Start(self.at)).and_then(|_| f.read_exact(&mut b)).ok().map(|()| b)
    }
}
/// `Store::shelf`
#[derive(Default)]
pub struct Shelf(Vec<Board>);
struct Board { path: PathBuf, stamp: Stamp, index: Index, fine: Cell<Option<bool>> }
impl Shelf {
    /// As `Store::place`. Whether a package is still the one that was checked is asked once.
    pub fn place(&self, name: &str) -> Option<Place> {
        self.0.iter().find_map(|b| {
            let (at, len) = *b.index.get(name)?;
            let fine = b.fine.get().unwrap_or_else(|| { let f = stamp(&b.path) == Some(b.stamp); b.fine.set(Some(f)); f });
            fine.then(|| Place { path: b.path.clone(), at, len })
        })
    }
}
impl Store {
    pub const fn new(setup: Setup) -> Store { Store { setup, lender: MainCell::new(Cell::new(None)), state: MainCell::new(RefCell::new(None)), board_at: MainCell::new(Cell::new(0.0)), from: MainCell::new(RefCell::new(None)) } }
    /// Instead of `open`: another mod looks after these files, it is asked for each of them.
    pub fn borrow_from(&'static self, l: Lender) { self.lender.set(Some(l)) }
    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> Option<R> { self.state.borrow_mut().as_mut().map(f) }
    /// When the mod loads: checks everything and loads what is missing.
    pub fn open(&'static self) {
        let setup = self.setup;
        let (version, items) = parse(setup.catalog);
        let dir = folder(&setup);
        if let Err(e) = std::fs::create_dir_all(&dir) { warning!("[{}] folder: {e}", setup.tag); }
        let read = std::fs::read_to_string(stamps(&setup)).ok().and_then(|t| if setup.packed { Known::parse_packed(&t, now_ticks()) } else { Known::parse(&t, now_ticks()) });
        let known = Arc::new(read.unwrap_or_else(|| Known { since: now_ticks(), files: HashMap::new() }));
        // costumes and maps are asked for right at the start: what was fine last time and has not changed since is there at once
        let files = items.iter().map(|i| { let right = if setup.packed { check(&dir, i, &known, true, true) } else { None }; File::new(*i, right) }).collect();
        let by_name = items.iter().enumerate().map(|(n, i)| (i.name, n)).collect();
        *self.state.borrow_mut() = Some(State { setup, version, files, by_name, known: known.clone(), queue: Vec::new(), active: 0, checking: true, loaded: 0, streak: 0, warned: false, summed_up: false, board: false, arrived: Vec::new(), waiting: Vec::new() });
        OPEN.borrow_mut().push(self);
        task::spawn(async move {
            let begin = engine::real_time();
            let found = kit::work(move || (clean(&dir, &items), items.iter().map(|i| check(&dir, i, &known, setup.packed, false)).collect::<Vec<_>>())).await;
            self.with(|s| s.checking = false);
            let ((gone, bytes), found) = match found { Ok(f) => f, Err(e) => return warning!("[{}] check failed: {e}", setup.tag) };
            if gone > 0 { info!("[{}] cleanup: removed {gone} file(s) not in catalog {version} ({} KB)", setup.tag, bytes / 1024); }
            let (n, bad) = self.with(|s| {
                for (i, right) in found.into_iter().enumerate() {
                    let f = &mut s.files[i];
                    // a file that was read in the meantime has been checked then
                    if !f.checked { (f.right, f.checked) = (right, true); }
                    if s.files[i].right.is_none() && !s.files[i].gone { s.want(i); }
                }
                (s.files.len(), s.queue.len())
            }).unwrap_or_default();
            let ms = ((engine::real_time() - begin) * 1000.0) as i32;
            if bad == 0 { info!("[{}] start: all {n} files present and verified ({ms} ms)", setup.tag); }
            else { info!("[{}] start: {}/{n} verified, {bad} missing or changed ({ms} ms), loading from {}", setup.tag, n - bad, self.source(version)); }
            self.write_down();
            self.settle();
        });
    }
    /// The file, when it is there and right. For reading it on another thread: ask here for the path, open it there.
    pub fn path(&'static self, name: &str) -> Option<PathBuf> { if let Some(l) = self.lender.get() { return (l.path)(name); } self.with(|s| { let i = *s.by_name.get(name)?; s.right(i).then(|| s.files[i].item.path(&folder(&s.setup))) }).flatten() }
    /// The whole file, or the file of this name inside one of the packages.
    pub fn read(&'static self, name: &str) -> Option<Vec<u8>> {
        if self.setup.packed { self.place(name)?.read() } else { std::fs::read(self.path(name)?).ok() }
    }
    /// What came later (a costume from the net, an update) wins over the catalog.
    pub fn place(&'static self, name: &str) -> Option<Place> {
        self.with(|s| {
            let dir = folder(&s.setup);
            (0..s.files.len()).rev().find_map(|i| {
                let (at, len) = *s.files[i].right.as_ref()?.1.get(name)?;
                s.right(i).then(|| Place { path: s.files[i].item.path(&dir), at, len })
            })
        }).flatten()
    }
    /// What is inside of the packages right now, for looking up and reading hundreds of files on another thread.
    pub fn shelf(&'static self) -> Shelf {
        self.with(|s| {
            let dir = folder(&s.setup);
            Shelf(s.files.iter().rev().filter_map(|f| f.right.as_ref().map(|r| Board { path: f.item.path(&dir), stamp: r.0, index: r.1.clone(), fine: Cell::new(None) })).collect())
        }).unwrap_or_default()
    }
    pub fn exists(&'static self, name: &str) -> bool { self.place(name).is_some() }
    /// Not there, but a package is still missing that may bring it: draw the substitute and ask again later.
    pub fn pending(&'static self, name: &str) -> bool { !self.exists(name) && self.with(|s| s.files.iter().any(|f| f.item.extra.is_none() && f.right.is_none() && (s.checking || f.tries < TRIES))).unwrap_or(false) }
    /// Not there, and it will not come in this session.
    pub fn hopeless(&'static self, name: &str) -> bool { if self.with(|s| s.setup.packed).unwrap_or(false) { !self.exists(name) && !self.pending(name) } else { !self.ready(name) && !self.waiting(name) } }
    /// Test switch of the mods with packages (config "Assets/DownloadSource"): loads from here instead. Only a server on this machine or another
    /// state of the same repository. Before `open`.
    pub fn load_from(&self, url: &str) {
        let mut u = url.trim().to_string();
        if u.is_empty() { return; }
        if !u.ends_with('/') { u.push('/'); }
        if u.starts_with(&format!("https://raw.githubusercontent.com/{}/{}/", super::REPO_OWNER, self.setup.repo)) || u.starts_with("http://127.0.0.1:") { *self.from.borrow_mut() = Some(u); }
        else { warning!("[{}] download source '{u}' ignored (only the asset repository or a local test server)", self.setup.tag); }
    }
    /// What `load_from` has set.
    pub fn other_source(&self) -> Option<String> { self.from.borrow().clone() }
    pub fn folder(&self) -> PathBuf { folder(&self.setup) }
    fn source(&self, version: &str) -> String { self.from.borrow().clone().unwrap_or_else(|| source(&self.setup, version)) }
    /// The files inside of the packages that are there, `of` one package or ("") of all.
    pub fn names(&'static self, of: &str) -> Vec<String> { self.with(|s| s.files.iter().filter(|f| of.is_empty() || f.item.name == of).filter_map(|f| f.right.as_ref()).flat_map(|r| r.1.keys().cloned()).collect()).unwrap_or_default() }
    /// Runs now or as soon as all packages whose name begins like this are there.
    pub fn when_ready(&'static self, prefix: &str, f: fn()) { self.with(|s| s.waiting.push((prefix.to_string(), f))); self.settle(); }
    fn settle(&'static self) {
        let due: Vec<_> = self.with(|s| { let (due, rest) = std::mem::take(&mut s.waiting).into_iter().partition(|(p, _)| s.complete(p)); s.waiting = rest; due }).unwrap_or_default();
        for (prefix, f) in due { if let Err(e) = guard(f) { error!("[{}] start of {prefix}* failed: {e}", self.with(|s| s.setup.tag).unwrap_or("")); } }
    }
    /// A package that is not in the catalog: it is checked and, if need be, loaded from `url` to `path`. A known name keeps its first checksum.
    pub fn add_extra(&'static self, name: &str, size: u64, sha: &str, url: &str, path: &Path) {
        let keep = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
        let new = self.with(|s| {
            if let Some(&i) = s.by_name.get(name) {
                if s.files[i].item.sha != sha { warning!("[{}] {name} is listed twice with different checksums, keeping the first", s.setup.tag); }
                return None;
            }
            let item = Item { name: keep(name), size, sha: keep(sha), extra: Some(Extra { url: keep(url), path: keep(&path.to_string_lossy()) }) };
            s.files.push(File::new(item, None));
            s.by_name.insert(item.name, s.files.len() - 1);
            Some((s.files.len() - 1, item, folder(&s.setup), s.known.clone(), s.setup.packed))
        }).flatten();
        let Some((i, item, dir, known, packed)) = new else { return };
        task::spawn(async move {
            let right = kit::work(move || check(&dir, &item, &known, packed, false)).await.ok().flatten();
            let there = self.with(|s| { let f = &mut s.files[i]; f.checked = true; f.right = right; let there = f.right.is_some(); if !there && !f.gone { s.want(i); } there }).unwrap_or(false);
            if there { self.settle(); }
        });
    }
    /// Takes such a package out again. Its file stays where it is.
    pub fn remove_extra(&'static self, name: &str) {
        self.with(|s| {
            let Some(&i) = s.by_name.get(name).filter(|i| s.files[**i].item.extra.is_some()) else { return };
            s.by_name.remove(name);
            s.queue.retain(|q| *q != i);
            let f = &mut s.files[i];
            (f.gone, f.right, f.wanted) = (true, None, false);
        });
    }
    pub fn ready(&'static self, name: &str) -> bool { self.path(name).is_some() }
    /// Not there yet, but it may still arrive in this session.
    pub fn waiting(&'static self, name: &str) -> bool { if let Some(l) = self.lender.get() { return (l.waiting)(name); } self.with(|s| s.by_name.get(name).copied().is_some_and(|i| !s.right(i) && (s.checking || s.files[i].tries < TRIES || s.queue.contains(&i)))).unwrap_or(false) }
    /// All files whose name begins like this are there.
    pub fn all_ready(&'static self, prefix: &str) -> bool { if let Some(l) = self.lender.get() { return (l.all_ready)(prefix); } self.with(|s| s.complete(prefix)).unwrap_or(false) }
    /// Names and checksums of the catalog, sorted by name.
    pub fn listed(&'static self, prefix: &str) -> Vec<(&'static str, &'static str)> { self.with(|s| { let mut l: Vec<_> = s.files.iter().map(|f| (f.item.name, f.item.sha)).filter(|f| f.0.starts_with(prefix)).collect(); l.sort(); l }).unwrap_or_default() }
    /// Files that are there, and all of them.
    pub fn count(&'static self) -> (usize, usize) { self.with(|s| (s.files.iter().filter(|f| f.right.is_some()).count(), s.files.len())).unwrap_or_default() }
    /// Everything has been tried, and something is still missing.
    pub fn gave_up(&'static self) -> bool { self.with(|s| s.summed_up).unwrap_or(false) }
    /// Runs with the name of every file that was loaded.
    pub fn on_arrival(&'static self, f: fn(&str)) { self.with(|s| s.arrived.push(f)); }
}

impl State {
    fn complete(&mut self, prefix: &str) -> bool { (0..self.files.len()).all(|i| self.files[i].gone || !self.files[i].item.name.starts_with(prefix) || self.right(i)) }
    fn want(&mut self, i: usize) { if !self.queue.contains(&i) { self.queue.push(i); self.files[i].wanted = true; } }
    /// Right when it was hashed, and neither size nor time stamp changed since. A single file the check at the start has not reached yet is
    /// checked here, a package (big) is waited for.
    fn right(&mut self, i: usize) -> bool {
        let (dir, packed) = (folder(&self.setup), self.setup.packed);
        let f = &mut self.files[i];
        match &f.right {
            None if f.checked || packed => return false,
            None => f.right = check(&dir, &f.item, &self.known, packed, false),
            Some((s, _)) if stamp(&f.item.path(&dir)) == Some(*s) => return true,
            Some(_) if packed => f.right = None,
            Some(_) => f.right = check(&dir, &f.item, &Known::default(), packed, false),
        }
        f.checked = true;
        let right = f.right.is_some();
        if !right && !self.checking { self.want(i); }
        right
    }
}

// ---- loading

every_frame! { LOAD @8; when { !OPEN.borrow().is_empty() } {
    for i in 0..OPEN.borrow().len() {
        let store = OPEN.borrow()[i];
        for i in store.with(|s| s.next()).unwrap_or_default() { task::spawn(store.fetch(i)); }
        store.board();
    }
} }
impl State {
    /// What may start now.
    fn next(&mut self) -> Vec<usize> {
        let mut l = Vec::new();
        if self.queue.is_empty() { return l; }
        let now = engine::real_time();
        while self.active < PARALLEL {
            let open = self.queue.iter().enumerate().filter(|(_, i)| self.files[**i].retry_at <= now);
            let Some((at, _)) = open.min_by_key(|(_, i)| (self.setup.rank)(self.files[**i].item.name)) else { break };
            let i = self.queue.remove(at);
            if self.files[i].tries >= TRIES { continue; }
            self.files[i].tries += 1;
            self.active += 1;
            l.push(i);
        }
        l
    }
}
impl Store {
    async fn fetch(&'static self, i: usize) {
        let setup = self.setup;
        let Some((version, item, progress)) = self.with(|s| { let f = &s.files[i]; f.progress.done.store(0, Relaxed); (s.version, f.item, f.progress.clone()) }) else { return };
        let url = item.extra.map_or_else(|| self.source(version) + &download::escape(item.name), |e| e.url.into());
        let done = kit::work(move || {
            let path = item.path(&folder(&setup));
            download::to_file(&url, &path, item.size, item.sha, setup.agent, Some(&progress))?;
            let s = stamp(&path).ok_or("the file is gone")?;
            Ok((s, if setup.packed { Arc::new(read_index(&path, s.0).ok_or("package index unreadable")?) } else { Index::default() }))
        }).await.and_then(|r: Result<Right, String>| r);
        let tag = setup.tag;
        let arrived = self.with(|s| {
            s.active -= 1;
            let f = &mut s.files[i];
            match &done {
                _ if f.gone => {}
                Ok(right) => { (f.right, f.checked) = (Some(right.clone()), true); s.loaded += 1; s.streak = 0; }
                // a costume from the net that is not in the repository (yet): only this one is given up
                Err(e) if item.extra.is_some() && download::pointless(e) => { f.tries = TRIES; warning!("[{tag}] {}: {e}, skipped until the next start", item.name); }
                Err(e) => {
                    f.progress.done.store(0, Relaxed);
                    s.streak += 1;
                    if !std::mem::replace(&mut s.warned, true) { warning!("[{tag}] download failed ({}: {e}); retrying in the background, further failures are only counted", item.name); }
                    if s.loaded == 0 && (s.streak >= GIVE_UP || setup.packed && download::pointless(e)) { for q in std::mem::take(&mut s.queue) { s.files[q].tries = TRIES; } s.files[i].tries = TRIES; }
                    let f = &mut s.files[i];
                    if f.tries < TRIES { f.retry_at = engine::real_time() + PAUSE[f.tries as usize]; s.queue.push(i); }
                }
            }
            s.arrived.clone()
        }).unwrap_or_default();
        if done.is_ok() { for f in arrived { if let Err(e) = guard(|| f(item.name)) { warning!("[{tag}] arrival of {}: {e}", item.name); } } self.settle(); }
        let idle = self.with(|s| s.active == 0 && s.queue.is_empty()).unwrap_or(false);
        if !idle { return; }
        self.write_down();
        let (there, all) = self.count();
        if there == all { info!("[{tag}] all {all} files ready ({} downloaded since start)", self.with(|s| s.loaded).unwrap_or(0)); }
        else if !self.with(|s| s.checking || std::mem::replace(&mut s.summed_up, true)).unwrap_or(true) {
            warning!("[{tag}] {}/{all} files could not be downloaded from {}; what needs them is left out until the next start", all - there, self.source(version));
        }
    }
    /// Remembers what is right, for the next start.
    fn write_down(&'static self) {
        let Some((to, text)) = self.with(|s| {
            let right = s.files.iter().filter_map(|f| f.right.as_ref().map(|r| (f.item.name, r.0, f.item.sha)));
            (stamps(&s.setup), if s.setup.packed { Known::text_packed(s.known.since, right) } else { Known::text(s.known.since, right.map(|(n, s, sha)| (n, s.1, sha))) })
        }) else { return };
        task::spawn(async move { let _ = kit::work(move || { let _ = to.parent().map(std::fs::create_dir_all); std::fs::write(to, text) }).await; });
    }
    /// Twice a second while something loads: how much of what this session has to load is there.
    fn board(&'static self) {
        let setup = &self.setup;
        let Some((busy, shown)) = self.with(|s| (s.active > 0 || !s.queue.is_empty(), s.board)) else { return };
        if !busy {
            if shown { self.with(|s| { s.board = false; for f in &mut s.files { f.wanted = false; } }); download::finished(setup.name); }
            return;
        }
        let now = engine::real_time();
        if now < self.board_at.get() { return; }
        self.board_at.set(now + 0.5);
        let (done, total) = self.with(|s| {
            s.board = true;
            s.files.iter().filter(|f| f.wanted && !(setup.quiet)(f.item.name)).fold((0, 0), |(d, t), f| (d + if f.right.is_some() { f.item.size } else { f.progress.done.load(Relaxed).min(f.item.size) }, t + f.item.size))
        }).unwrap_or_default();
        if done < total { download::report(setup.name, done, total) } else { download::finished(setup.name) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_stamps() {
        let (tag, l) = parse("v4\na.png|10|00ff\nb c.ogg|20|11ee\n");
        assert_eq!((tag, l.len(), l[1].name, l[1].size, l[1].sha), ("v4", 2, "b c.ogg", 20, "11ee"));
        let t = Known::text(5 * DAY, [("a.png", 7, "00ff")].into_iter());
        let k = Known::parse(&t, 6 * DAY).unwrap();
        assert_eq!((k.since, k.files["a.png"].clone()), (5 * DAY, (7, "00ff".into())));
        assert!(Known::parse(&t, 13 * DAY).is_none() && Known::parse(&t, 4 * DAY).is_none() && Known::parse("x", 0).is_none());
    }
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fn item(name: &'static str, size: u64, sha: &'static str) -> Item { Item { name, size, sha, extra: None } }
    #[test]
    fn files() {
        let d = std::env::temp_dir().join(format!("store_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (n, t) in [("right", "abc"), ("wrong", "abd"), ("other", "x"), (STAMPS, "")] { std::fs::write(d.join(n), t).unwrap(); }
        let items = [item("right", 3, ABC), item("wrong", 3, ABC)];
        let look = |i: &Item, k: &Known, quick| check(&d, i, k, false, quick).map(|r| r.0);
        assert_eq!(clean(&d, &items), (1, 1));
        assert!(look(&items[0], &Known::default(), true).is_none() && look(&items[1], &Known::default(), true).is_none() && d.join("wrong").exists());
        assert_eq!(look(&items[0], &Known::default(), false), stamp(&d.join("right")));
        assert!(look(&items[1], &Known::default(), false).is_none() && !d.join("wrong").exists());
        // the time stamp of an earlier check is enough
        std::fs::write(d.join("right"), "xyz").unwrap();
        let at = stamp(&d.join("right")).unwrap().1;
        assert!(look(&items[0], &Known { since: 0, files: [("right".to_string(), (at, ABC.to_string()))].into() }, true).is_some());
        assert!((now_ticks() - at).abs() < 60 * 10_000_000);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn packages() {
        let entry = |n: &str, at: u64, len: u32| [&(n.len() as u16).to_le_bytes()[..], n.as_bytes(), &at.to_le_bytes(), &len.to_le_bytes()].concat();
        let head = 8 + 2 * 14 + "a.png".len() + "b.png".len();
        let pack = |second: u32| [&b"HWP1"[..], &2u32.to_le_bytes(), &entry("a.png", head as u64, 2), &entry("b.png", head as u64 + 2, second), b"xyz"].concat();
        let p = std::env::temp_dir().join(format!("store_pack_{}.hwp", std::process::id()));
        std::fs::write(&p, pack(1)).unwrap();
        let x = read_index(&p, head as u64 + 3).unwrap();
        let read = |n: &str| { let (at, len) = x[n]; Place { path: p.clone(), at, len }.read().unwrap() };
        assert_eq!((x.len(), read("a.png"), read("b.png")), (2, b"xy".to_vec(), b"z".to_vec()));
        let board = |stamp| Board { path: p.clone(), stamp, index: Arc::new(x.clone()), fine: Cell::new(None) };
        let shelf = Shelf(vec![board((1, 1)), board(stamp(&p).unwrap())]);
        assert_eq!((shelf.place("b.png").and_then(|p| p.read()), shelf.place("c.png").is_none()), (Some(b"z".to_vec()), true));
        std::fs::write(&p, pack(2)).unwrap();
        assert!(read_index(&p, head as u64 + 3).is_none());
        std::fs::remove_file(&p).unwrap();
        let t = Known::text_packed(DAY, [("a.hwp", (3, 7), ABC)].into_iter());
        assert_eq!(t, format!("a.hwp\t3\t7\t{ABC}\r\n#full\t{DAY}\r\n"));
        assert_eq!(Known::parse_packed(&t, 2 * DAY).unwrap().files["a.hwp"], (7, ABC.to_string()));
    }
}
