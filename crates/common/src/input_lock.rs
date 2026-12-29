//! While a text is being typed into one of our panels, the game sees no keys at all. Below the engine functions, so it also
//! covers other mods. Our own code reads the keys inside `input_lock::own(|| ..)`.
use il2::meta::Icall;
use il2::prelude::*;
use il2::share::Place;
use core::sync::atomic::Ordering::Relaxed;
use std::cell::OnceCell;

struct State { old: OnceCell<[usize; 11]>, empty: OnceCell<Gc<Str>> }
static S: MainCell<State> = MainCell::new(State { old: OnceCell::new(), empty: OnceCell::new() });
// One lock for all our mods, each a DLL of its own.
/// Points to the name of the owner, 0 without one.
static OWNER: Place = Place::new("input.owner/1");
/// How many of us are reading the keys for themselves right now.
static OWN: Place = Place::new("input.own/1");
#[repr(C)] struct Name { at: *const u8, len: usize }
/// Who holds the lock. Only the owner may release it.
pub fn owner() -> Option<&'static str> { unsafe { (OWNER.get() as *const Name).as_ref().map(|n| core::str::from_utf8_unchecked(core::slice::from_raw_parts(n.at, n.len))) } }
pub fn engaged() -> bool { OWNER.get() != 0 }
/// The real keys for our own reading.
pub fn own<R>(f: impl FnOnce() -> R) -> R { struct Back; impl Drop for Back { fn drop(&mut self) { OWN.word().fetch_sub(1, Relaxed); } } OWN.word().fetch_add(1, Relaxed); let _back = Back; f() }
crate::bridge! {
    /// The player can switch the lock off, in Forgotten Fixes.
    fn allowed() -> bool = true;
}
/// `f` says whether the lock is on.
pub fn allow(f: fn() -> bool) { slot::allowed.set(Some(f)) }
/// Does nothing while somebody else holds the lock, and when the player switched it off.
pub fn engage(owner: &'static str) {
    if engaged() || !allowed() { return; }
    S.old.get_or_init(install);
    OWNER.set(Box::leak(Box::new(Name { at: owner.as_ptr(), len: owner.len() })) as *const Name as usize);
}
pub fn release() { OWNER.set(0) }
#[inline(always)]
fn shut() -> bool { OWNER.get() != 0 && OWN.get() == 0 }
fn old(i: usize) -> usize { S.old.get().map_or(0, |o| o[i]) }

macro_rules! hooks { ($($i:literal $name:literal ($($a:ident : $t:ty),*) -> $r:ty = $none:expr;)*) => {
    fn install() -> [usize; 11] {
        [$({
            unsafe extern "C" fn hook($($a: $t),*) -> $r { if shut() { return $none; } let f: unsafe extern "C" fn($($t),*) -> $r = core::mem::transmute(old($i)); f($($a),*) }
            static AT: Icall = Icall::new(concat!("UnityEngine.Input::", $name, "\0"));
            match guard(|| unsafe { il2::x86::detour(AT.get() as *const u8, hook as *const u8) }) { Ok(Ok(old)) => old as usize, Ok(Err(e)) | Err(e) => { warning!("input lock: {} {e} - that input stays live", $name); 0 } }
        }),*]
    }
}; }
hooks! {
    0 "GetKeyInt" (k: i32) -> u8 = 0;
    1 "GetKeyDownInt" (k: i32) -> u8 = 0;
    2 "GetKeyUpInt" (k: i32) -> u8 = 0;
    3 "get_anyKey" () -> u8 = 0;
    4 "get_anyKeyDown" () -> u8 = 0;
    5 "GetButton" (n: usize) -> u8 = 0;
    6 "GetButtonDown" (n: usize) -> u8 = 0;
    7 "GetButtonUp" (n: usize) -> u8 = 0;
    8 "GetAxis" (n: usize) -> f32 = 0.0;
    9 "GetAxisRaw" (n: usize) -> f32 = 0.0;
    10 "get_inputString" () -> usize = S.empty.get_or_init(|| Gc::new(Str::new(""))).get().0 as usize;
}
