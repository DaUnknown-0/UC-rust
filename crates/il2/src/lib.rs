//! Rust runtime for BepInEx/il2cpp mods of Among Us 4.7.0 (32 bit).
pub mod abi;
pub mod api;
pub mod ask;
pub mod delegate;
pub mod frame;
pub mod hook;
pub mod host;
pub mod log;
pub mod math;
pub mod meta;
pub mod mods;
pub mod obj;
pub mod own;
pub mod share;
pub mod task;
pub mod testing;
#[doc(hidden)]
pub mod x86;

/// State of the main thread in a `static`. Unity calls every patch on that thread; background work must use its own types.
pub struct MainCell<T>(T);
impl<T> MainCell<T> { pub const fn new(v: T) -> Self { Self(v) } }
impl<T> core::ops::Deref for MainCell<T> { type Target = T; #[inline(always)] fn deref(&self) -> &T { &self.0 } }
unsafe impl<T> Sync for MainCell<T> {}

pub mod prelude {
    pub use crate::MainCell;
    pub use core::cell::{Cell, RefCell};
    pub use crate::abi::Abi;
    pub use crate::hook::{guard, Flow, Patch, Run, Skip};
    pub use crate::host::{Managed, Rows, Setting};
    pub use crate::math::*;
    pub use crate::obj::{Arr, Delegate, Dict, Gc, Held, IntoStr, Is, List, Obj, Ref, Set, Str, Typed};
    pub use crate::{error, every_frame, icall, late_frame, info, managed, patch, patch_tor, thunk, warning};
}

/// One mod is being loaded. The first one connects the DLL to the game and the host.
#[doc(hidden)]
pub unsafe fn load(table: &'static [mods::Mod], api: *const host::HostApi, plugin: u32, name: host::Text) -> i32 {
    let go = || -> Result<(), String> {
        let first = host::api().is_none();
        host::set(api);
        host::set_plugin(plugin);
        unsafe { host::fits(api) }?;
        if first {
            own::look(unsafe { &*api });
            crate::api::load().map_err(|e| format!("{e} is missing"))?;
            hook::PROF.store(std::env::var_os("RUSTMOD_PROF").is_some(), core::sync::atomic::Ordering::Relaxed);
            std::panic::set_hook(Box::new(|_| {}));
        }
        let m = mods::begin(table, unsafe { name.get() }, plugin)?;
        lap("");
        hook::run_load(m);
        lap("on_load");
        hook::guard(m.load).map_err(|e| format!("load: {e}"))
    };
    match go() { Ok(()) => 1, Err(e) => { log::error(&e); 0 } }
}
/// All plugins are loaded: this DLL says what it wants. The host asks every DLL this before the first one gets to `go`.
#[doc(hidden)]
pub fn ready() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        host::set_plugin(mods::speaker());
        hook::offer_all();
        frame::offer();
    });
}
/// Everybody has said what he wants. Harmony has built its wrappers, our detours go on top.
#[doc(hidden)]
pub fn go() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        hook::place_all();
        hook::renew();
        frame::start();
        // the first mod tells the switch between C# and Rust that the main menu stands (`Started` in the host)
        if mods::first() == 0 { task::spawn(async { while !thunk!("call|TorRust.Started|Look" => bool) { task::wait(1.0).await; } }); }
    });
}

/// The version of a mod, from the file `version.txt` in its folder: `il2::version(include_str!("../version.txt"))`. Three numbers for
/// a full version, a fourth for the test versions after it. Who plays with whom goes by it, so `tools/versions.py` sees to it that it goes
/// up with every change to the mod or to a crate it uses: the same number is always the same mod.
pub const fn version(text: &str) -> [i32; 4] {
    let (t, mut v, mut n, mut i) = (text.as_bytes(), [0; 4], 0, 0);
    while i < t.len() {
        match t[i] { d @ b'0'..=b'9' => v[n] = v[n] * 10 + (d - b'0') as i32, b'.' => n += 1, _ => break }
        i += 1;
    }
    assert!((n == 2 || n == 3) && i > 4, "three or four numbers");
    v
}

/// With RUSTMOD_PROF=1: logs how long the part of the start since the last call took.
pub fn lap(what: &str) {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if !hook::PROF.load(core::sync::atomic::Ordering::Relaxed) { return; }
    let last = LAST.lock().unwrap().replace(std::time::Instant::now());
    if let Some(t) = last { log::info(&format!("[lap] {what}: {:.1} ms", t.elapsed().as_secs_f64() * 1e3)); }
}

/// Exports the entry points of a DLL with one mod: `rustmod!(load);`. `load` runs when BepInEx loads the plugin and calls `hook::install_all()`.
#[macro_export]
macro_rules! rustmod { ($load:path) => { $crate::rustmods! { "" [""] => $load; } }; }
/// The same with several mods, each with the assembly of its loader and the beginnings of its crate names:
/// `rustmods! { "UsefulTORStuff" ["ff_"] => ff_main::load; "HostFixPlugin" ["hosttools"] => hosttools::load; }`
#[macro_export]
macro_rules! rustmods {
    ($($(#[$only:meta])* $name:literal [$($own:literal),*] => $load:path;)*) => {
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_load(api: *const $crate::host::HostApi, plugin: u32, name: $crate::host::Text) -> i32 {
            static MODS: &[$crate::mods::Mod] = &[$($(#[$only])* $crate::mods::Mod { name: $name, own: &[$($own),*], load: $load }),*];
            $crate::load(MODS, api, plugin, name)
        }
        #[no_mangle]
        pub extern "C" fn rustmod_ready() { $crate::ready(); }
        #[no_mangle]
        pub extern "C" fn rustmod_go() { $crate::go(); }
        /// (line, its length, answer, capacity) -> length of the answer: `testing.rs`.
        #[cfg(debug_assertions)]
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_test(line: *const u8, n: u32, out: *mut u8, cap: u32) -> i32 {
            let answer = $crate::testing::run(&String::from_utf8_lossy(core::slice::from_raw_parts(line, n as usize)));
            let k = answer.len().min(cap as usize);
            core::ptr::copy_nonoverlapping(answer.as_ptr(), out, k);
            k as i32
        }
        #[no_mangle]
        pub extern "C" fn rustmod_hold() { $crate::hook::hold(); }
        /// (index, name buffer, capacity, cycles, calls) -> name length, -1 past the end. Reading resets the counters.
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_prof(i: u32, name: *mut u8, cap: u32, cycles: *mut u64, calls: *mut u64) -> i32 {
            use $crate::hook::Entry;
            use core::sync::atomic::Ordering::Relaxed;
            let own = $crate::frame::counts();
            let i = i as usize;
            let (label, count) = if i < own.len() { own[i] } else {
                match $crate::hook::all().nth(i - own.len()) { Some(Entry::Game(p)) => (p.name, &p.count), Some(Entry::Net(p)) => (p.name, &p.count), Some(Entry::Frame(p)) => (p.name, &p.count), Some(_) => return 0,
                    None => match $crate::hook::STEPS.lock().unwrap().get(i - own.len() - $crate::hook::all().count()) { Some(s) => *s, None => return -1 } }
            };
            let n = label.len().min(cap as usize);
            core::ptr::copy_nonoverlapping(label.as_ptr(), name, n);
            *cycles = count.cycles.swap(0, Relaxed);
            *calls = count.calls.swap(0, Relaxed);
            n as i32
        }
        /// (index, patched function, the code below this mod's patches) -> 0 past the end. For the measuring tool.
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_patch(i: u32, target: *mut usize, old: *mut usize) -> i32 {
            match $crate::hook::detour(i as usize) { Some((t, o)) => { *target = t; *old = o; 1 } None => 0 }
        }
    };
}
