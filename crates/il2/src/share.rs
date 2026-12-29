//! Places in memory that all native DLLs share. Every mod is a DLL of its own and carries its own copy of the common crates, so whatever two of
//! them must agree on goes through here: one word per name, zero at first, for as long as the game runs.
//!
//! The name says what lies there and how: `"hook.offers/1"`. When the meaning or the form changes, the name changes with it, and a mod of another
//! version finds an empty place instead of something it misreads. What a word points to is `#[repr(C)]`, functions are `extern "C"`, and a panic
//! never leaves a function that another DLL calls.
use crate::host;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};

/// A shared word: `static OFFERS: Place = Place::new("hook.offers/1");`
pub struct Place { name: &'static str, at: AtomicPtr<AtomicUsize> }
impl Place {
    pub const fn new(name: &'static str) -> Self { Place { name, at: AtomicPtr::new(core::ptr::null_mut()) } }
    #[inline(always)]
    pub fn word(&self) -> &'static AtomicUsize { let p = self.at.load(Relaxed); if p.is_null() { self.find() } else { unsafe { &*p } } }
    #[cold]
    #[inline(never)]
    fn find(&self) -> &'static AtomicUsize { let w = word(self.name); self.at.store(w as *const _ as *mut _, Relaxed); w }
    #[inline(always)]
    pub fn get(&self) -> usize { self.word().load(Relaxed) }
    #[inline(always)]
    pub fn set(&self, v: usize) { self.word().store(v, Relaxed) }
}
/// The word with this name. For names made at run time; look it up once and keep it.
pub fn word(name: &str) -> &'static AtomicUsize {
    if let Some(h) = host::api() { unsafe { &*(h.slot)(name.into()) } } else { alone(name) }
}
/// Without a host (unit tests) this DLL is alone.
pub(crate) fn alone(name: &str) -> &'static AtomicUsize {
    static ALONE: std::sync::Mutex<Vec<(String, &'static AtomicUsize)>> = std::sync::Mutex::new(Vec::new());
    let mut all = ALONE.lock().unwrap();
    if let Some(w) = all.iter().find(|w| w.0 == name) { return w.1; }
    let w: &'static AtomicUsize = Box::leak(Box::new(AtomicUsize::new(0)));
    all.push((name.into(), w));
    w
}

/// For work that shared code has to do once, not once per DLL: true for the DLL that asks first, and for that one every time.
pub fn claim(name: &str) -> bool {
    static ME: AtomicUsize = AtomicUsize::new(0);
    let me = &raw const ME as usize;
    word(name).compare_exchange(0, me, Relaxed, Relaxed).map_or_else(|who| who == me, |_| true)
}

/// One entry of a shared list. It lives as long as the game. `body` may grow at its end: `size` says how much of it the maker knew.
#[repr(C)]
pub struct Knot<T> { next: AtomicPtr<Knot<T>>, pub size: u32, pub plugin: u32, pub body: T }
/// A list all DLLs add to and read: `static RUNNERS: Chain<Runner> = Chain::new("frame.runners/1");`
pub struct Chain<T: 'static> { first: Place, kind: core::marker::PhantomData<fn() -> T> }
impl<T: 'static> Chain<T> {
    pub const fn new(name: &'static str) -> Self { Chain { first: Place::new(name), kind: core::marker::PhantomData } }
    /// `plugin`: BepInEx' number of the mod it belongs to. Mods are numbered in the order they load.
    pub fn add(&self, plugin: u32, body: T) -> &'static Knot<T> {
        let k: &'static Knot<T> = Box::leak(Box::new(Knot { next: AtomicPtr::new(core::ptr::null_mut()), size: core::mem::size_of::<T>() as u32, plugin, body }));
        let first = self.first.word();
        let mut old = first.load(Acquire);
        loop {
            k.next.store(old as *mut _, Relaxed);
            match first.compare_exchange(old, k as *const _ as usize, Release, Acquire) { Ok(_) => return k, Err(now) => old = now }
        }
    }
    /// The newest first. Whoever needs an order sorts by `plugin`.
    pub fn iter(&self) -> impl Iterator<Item = &'static Knot<T>> {
        let mut at = self.first.word().load(Acquire) as *const Knot<T>;
        core::iter::from_fn(move || { let k = unsafe { at.as_ref()? }; at = k.next.load(Acquire); Some(k) })
    }
    #[inline(always)]
    pub fn is_empty(&self) -> bool { self.first.get() == 0 }
    /// In the order the mods loaded, and those of one mod in the order they were added.
    pub fn sorted(&self) -> Vec<&'static Knot<T>> { let mut v: Vec<_> = self.iter().collect(); v.reverse(); v.sort_by_key(|k| k.plugin); v }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_and_lists() {
        static A: Place = Place::new("test.a/1");
        static B: Place = Place::new("test.a/1");
        static C: Place = Place::new("test.a/2");
        A.set(5);
        assert_eq!((B.get(), C.get()), (5, 0));
        static ONE: Chain<u32> = Chain::new("test.list/1");
        static SAME: Chain<u32> = Chain::new("test.list/1");
        assert!(ONE.is_empty());
        ONE.add(4, 40); SAME.add(2, 20); ONE.add(4, 41); SAME.add(1, 10);
        assert_eq!(SAME.sorted().iter().map(|k| k.body).collect::<Vec<_>>(), [10, 20, 40, 41]);
        assert_eq!(ONE.iter().next().unwrap().body, 10);
        assert!(claim("test.work/1") && claim("test.work/1"));
        word("test.work/2").store(1, Relaxed);
        assert!(!claim("test.work/2"));
    }
}
