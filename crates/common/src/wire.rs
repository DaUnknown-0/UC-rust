//! How one of our mods talks to another. Every mod is a DLL of its own with its own release, so a call from one to the other goes through a
//! C function whose place both find by name (`il2::share`). The name holds the form of every argument and of the result: with a mod in which
//! any of that is different the function simply is not there, and the caller goes on as if the other mod were missing.
//!
//! So a question that has been released is never changed. A new one gets a new name, and the old one goes on being answered: `contract.txt`
//! beside this crate lists them all, and a test compares.
//!
//! ```ignore
//! bridge! { /// Who has the role.
//!           fn holder(key: &str) -> Option<PlayerControl> = None; }           // the value while nobody answers
//! slot::holder.set(Some(find));                                              // the mod that answers
//! listeners! { /// This player just lost his role.
//!              fn lost(player: u8, cause: &str); }
//! lost::add(f);   lost::tell(3, "Eraser");
//! wire! { pub struct Entry { pub key: &'static str, pub name: String, pub team: Team } }
//! ```
use il2::hook::guard;
use il2::host::{Managed, Pass};
use il2::share;
use il2::MainCell;
use core::cell::{Cell, OnceCell};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A value on its way to another DLL. `Raw` is `#[repr(C)]`, `FORM` tells its form from every other.
pub trait Wire: Sized {
    type Raw: Copy;
    const FORM: u32;
    /// Hands the value over, with whatever belongs to it.
    fn give(self) -> Self::Raw;
    /// Takes it, once. None: something this version does not know.
    unsafe fn take(r: Self::Raw) -> Option<Self>;
}
pub const fn hash(s: &str) -> u32 { let (b, mut h, mut i) = (s.as_bytes(), 0x811C_9DC5u32, 0); while i < b.len() { h = (h ^ b[i] as u32).wrapping_mul(0x0100_0193); i += 1; } h }
pub const fn mix(a: u32, b: u32) -> u32 { (a.rotate_left(5) ^ b).wrapping_mul(0x9E37_79B1) }

impl Wire for () { type Raw = (); const FORM: u32 = 0; fn give(self) {} unsafe fn take(_: ()) -> Option<()> { Some(()) } }
/// Numbers, objects of the game, and handles of .NET or The Other Roles: as in `thunk!`.
macro_rules! pass { ($($t:ty),* $(,)?) => { $(impl Wire for $t { type Raw = <$t as Pass>::Raw; const FORM: u32 = mix(hash(stringify!($t)), <$t as Pass>::SIGN as u32); fn give(self) -> Self::Raw { il2::own::give_out(self) } unsafe fn take(r: Self::Raw) -> Option<Self> { Some(<$t as Pass>::take(r)) } })* } }
pass! { bool, u8, i32, u32, f32, usize, il2::math::Vector2, il2::math::Vector3, il2::math::Color, Managed, tor::RoleInfo, tor::CustomOption, tor::CustomButton }
pass! { game::PlayerControl, game::NetworkedPlayerInfo, game::ShipStatus, game::GameData, game::GameObject, game::Renderer, game::SpriteRenderer, game::Sprite, game::Texture, game::Texture2D, game::AudioClip, game::MessageReader }
/// Lent for the call.
macro_rules! lent { ($($t:ty),* $(,)?) => { $(impl<'a> Wire for &'a $t { type Raw = *const $t; const FORM: u32 = mix(hash("&"), <$t as Wire>::FORM); fn give(self) -> Self::Raw { self } unsafe fn take(r: Self::Raw) -> Option<Self> { r.as_ref() } })* } }
lent! { Managed, tor::CustomOption, tor::RoleInfo }

/// A piece of memory that is only looked at while the call runs. A text that lives as long as the game travels the same way.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Look<T> { at: *const T, len: usize }
impl<'a> Wire for &'a str {
    type Raw = Look<u8>;
    const FORM: u32 = hash("&str");
    fn give(self) -> Look<u8> { Look { at: self.as_ptr(), len: self.len() } }
    unsafe fn take(r: Look<u8>) -> Option<Self> { core::str::from_utf8(core::slice::from_raw_parts(r.at, r.len)).ok() }
}
impl<'a> Wire for &'a [i32] {
    type Raw = Look<i32>;
    const FORM: u32 = hash("&[i32]");
    fn give(self) -> Look<i32> { Look { at: self.as_ptr(), len: self.len() } }
    unsafe fn take(r: Look<i32>) -> Option<Self> { Some(core::slice::from_raw_parts(r.at, r.len)) }
}
/// Memory that changes hands: the DLL that made it frees it.
#[repr(C)]
pub struct Parcel<T> { at: *mut T, len: usize, room: usize, free: Option<unsafe extern "C" fn(*mut T, usize, usize)> }
impl<T> Clone for Parcel<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for Parcel<T> {}
impl<T: Copy> Parcel<T> {
    fn of(v: Vec<T>) -> Self {
        unsafe extern "C" fn free<T>(at: *mut T, len: usize, room: usize) { drop(Vec::from_raw_parts(at, len, room)) }
        let mut v = core::mem::ManuallyDrop::new(v);
        Parcel { at: v.as_mut_ptr(), len: v.len(), room: v.capacity(), free: Some(free::<T>) }
    }
    unsafe fn open(self) -> Vec<T> { let v = core::slice::from_raw_parts(self.at, self.len).to_vec(); if let Some(f) = self.free { f(self.at, self.len, self.room) } v }
}
impl Wire for String { type Raw = Parcel<u8>; const FORM: u32 = hash("String"); fn give(self) -> Self::Raw { Parcel::of(self.into_bytes()) } unsafe fn take(r: Self::Raw) -> Option<Self> { String::from_utf8(r.open()).ok() } }
impl<T: Wire> Wire for Vec<T> {
    type Raw = Parcel<T::Raw>;
    const FORM: u32 = mix(hash("Vec"), T::FORM);
    fn give(self) -> Self::Raw { Parcel::of(self.into_iter().map(T::give).collect()) }
    /// All or nothing, but every piece is taken: whatever belongs to it is freed.
    unsafe fn take(r: Self::Raw) -> Option<Self> { let l: Vec<Option<T>> = r.open().into_iter().map(|x| T::take(x)).collect(); l.into_iter().collect() }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Maybe<R: Copy> { there: u32, value: core::mem::MaybeUninit<R> }
impl<T: Wire> Wire for Option<T> {
    type Raw = Maybe<T::Raw>;
    const FORM: u32 = mix(hash("Option"), T::FORM);
    fn give(self) -> Self::Raw { match self { Some(v) => Maybe { there: 1, value: core::mem::MaybeUninit::new(v.give()) }, None => Maybe { there: 0, value: core::mem::MaybeUninit::zeroed() } } }
    unsafe fn take(r: Self::Raw) -> Option<Self> { if r.there == 0 { Some(None) } else { T::take(r.value.assume_init()).map(Some) } }
}
impl<A: Wire, B: Wire> Wire for (A, B) {
    type Raw = Both<A::Raw, B::Raw>;
    const FORM: u32 = mix(mix(hash("two"), A::FORM), B::FORM);
    fn give(self) -> Self::Raw { Both { a: self.0.give(), b: self.1.give() } }
    unsafe fn take(r: Self::Raw) -> Option<Self> { let (a, b) = (A::take(r.a), B::take(r.b)); Some((a?, b?)) }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Both<A: Copy, B: Copy> { a: A, b: B }

/// A question about an object of the game that the other side may ask as long as the call runs: `Ask::of(&|r| hidden(r))`.
#[repr(C)]
pub struct Ask<'a, T: Pass> { on: *const (), code: unsafe extern "C" fn(*const (), T::Raw) -> u32, lent: core::marker::PhantomData<&'a ()> }
impl<'a, T: Pass> Ask<'a, T> {
    pub fn of<F: Fn(T) -> bool>(f: &'a F) -> Self {
        unsafe extern "C" fn go<T: Pass, F: Fn(T) -> bool>(on: *const (), v: T::Raw) -> u32 { guard(|| (*(on as *const F))(T::take(v))).unwrap_or(false) as u32 }
        Ask { on: f as *const F as *const (), code: go::<T, F>, lent: core::marker::PhantomData }
    }
    pub fn ask(&self, v: T) -> bool { unsafe { (self.code)(self.on, v.give()) != 0 } }
}
impl<'a, T: Pass + Wire + 'static> Wire for Ask<'a, T> where <T as Pass>::Raw: 'static {
    type Raw = Ask<'static, T>;
    const FORM: u32 = mix(hash("Ask"), <T as Wire>::FORM);
    fn give(self) -> Self::Raw { Ask { on: self.on, code: self.code, lent: core::marker::PhantomData } }
    unsafe fn take(r: Self::Raw) -> Option<Self> { Some(Ask { on: r.on, code: r.code, lent: core::marker::PhantomData }) }
}
impl<T: Pass> Clone for Ask<'_, T> { fn clone(&self) -> Self { *self } }
impl<T: Pass> Copy for Ask<'_, T> {}

/// A type of ours that may cross: a struct whose fields may, or an enum without fields. An enum may grow at its end, a DLL that does not know the
/// new value does not hear of it; a struct may not grow.
#[macro_export]
macro_rules! wire {
    ($(#[$m:meta])* $v:vis struct $n:ident { $($(#[$fm:meta])* $fv:vis $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])* $v struct $n { $($(#[$fm])* $fv $f: $t),* }
        const _: () = {
            use $crate::wire::{hash, mix, Wire};
            #[repr(C)] #[derive(Clone, Copy)] pub struct Raw { $($f: <$t as Wire>::Raw),* }
            impl Wire for $n {
                type Raw = Raw;
                const FORM: u32 = { let mut h = hash(stringify!($n)); $(h = mix(mix(h, hash(stringify!($f))), <$t as Wire>::FORM);)* h };
                fn give(self) -> Raw { Raw { $($f: Wire::give(self.$f)),* } }
                unsafe fn take(r: Raw) -> Option<Self> { $(let $f = <$t as Wire>::take(r.$f);)* Some($n { $($f: $f?),* }) }
            }
        };
    };
    ($(#[$m:meta])* $v:vis enum $n:ident { $($(#[$fm:meta])* $f:ident),* $(,)? }) => {
        $(#[$m])* $v enum $n { $($(#[$fm])* $f),* }
        impl $crate::wire::Wire for $n {
            type Raw = u32;
            const FORM: u32 = $crate::wire::hash(stringify!($n));
            fn give(self) -> u32 { self as u32 }
            unsafe fn take(r: u32) -> Option<Self> { $(if r == $n::$f as u32 { return Some($n::$f); })* None }
        }
    };
}

/// What an answer looks like: 0 and the result, or one of these.
pub const FAILED: u32 = 1;
pub const UNKNOWN: u32 = 2;
/// The text of an error, when the answer is `FAILED`.
pub type Fault = Parcel<u8>;
/// The body of a function another DLL calls: takes the arguments, runs, hands the result over. Never lets a panic out.
#[doc(hidden)]
pub unsafe fn answer<R: Wire>(out: *mut R::Raw, fault: *mut Fault, f: impl FnOnce() -> Option<R>) -> u32 {
    match guard(f) {
        Ok(Some(r)) => { out.write(r.give()); 0 }
        Ok(None) => UNKNOWN,
        Err(e) => { fault.write(e.give()); FAILED }
    }
}
/// The other half: calls and takes the result. `Ok(None)`: the other version does not know what it was asked.
#[doc(hidden)]
pub unsafe fn question<R: Wire>(f: impl FnOnce(*mut R::Raw, *mut Fault) -> u32) -> Result<Option<R>, String> {
    let mut out = core::mem::MaybeUninit::<R::Raw>::zeroed();
    let mut fault = core::mem::MaybeUninit::<Fault>::zeroed();
    match f(out.as_mut_ptr(), fault.as_mut_ptr()) {
        0 => Ok(R::take(out.assume_init())),
        FAILED => Err(String::take(fault.assume_init()).unwrap_or_default()),
        _ => Ok(None),
    }
}
/// The name of a place: what it is, then its form.
pub fn place(name: &str, form: u32) -> String { format!("{name}#{form:08x}") }

/// The place of one question. `set` is for the mod that answers it.
pub struct Port<F: Copy + 'static> { name: &'static str, form: u32, code: *const (), here: MainCell<Cell<Option<F>>>, far: MainCell<OnceCell<&'static AtomicUsize>> }
unsafe impl<F: Copy + 'static> Sync for Port<F> {}
impl<F: Copy + 'static> Port<F> {
    /// `code`: the C function that answers for everybody else with what stands in `here`.
    pub const fn new(name: &'static str, form: u32, code: *const ()) -> Self { Port { name, form, code, here: MainCell::new(Cell::new(None)), far: MainCell::new(OnceCell::new()) } }
    fn word(&self) -> &'static AtomicUsize { self.far.get_or_init(|| share::word(&place(self.name, self.form))) }
    pub fn set(&self, f: Option<F>) { self.here.set(f); self.word().store(if f.is_some() { self.code as usize } else { 0 }, Relaxed) }
    #[inline(always)]
    pub fn get(&self) -> Option<F> { self.here.get() }
    /// The C function of another DLL, 0 without one.
    #[inline(always)]
    pub fn far(&self) -> usize { match self.far.get() { Some(w) => w.load(Relaxed), None => self.word().load(Relaxed) } }
    pub fn label(&self) -> String { place(self.name, self.form) }
}
/// Questions one mod answers for the others. In the DLL that answers it is a plain call.
#[macro_export]
macro_rules! bridge { ($($(#[$m:meta])* fn $n:ident($($a:ident : $t:ty),*) $(-> $r:ty)? = $d:expr;)*) => {
    #[doc(hidden)]
    #[allow(non_upper_case_globals, unused_imports, unused_mut, dead_code, clippy::unused_unit)]
    pub mod slot {
        use super::*;
        use $crate::wire::{answer, hash, mix, Fault, Port, Wire};
        $(pub static $n: Port<fn($($t),*) $(-> $r)?> = {
            type R = il2::or_unit!($($r)?);
            unsafe extern "C" fn code($($a: <$t as Wire>::Raw,)* out: *mut <R as Wire>::Raw, fault: *mut Fault) -> u32 {
                answer::<R>(out, fault, || { $(let $a = <$t as Wire>::take($a)?;)* Some($n.get()?($($a),*)) })
            }
            const FORM: u32 = { let mut h = hash("fn"); $(h = mix(h, <$t as Wire>::FORM);)* mix(h, <R as Wire>::FORM) };
            Port::new(concat!(module_path!(), "::", stringify!($n)), FORM, code as *const ())
        };)*
        /// The places of all of them, for the test that nothing released has changed.
        pub fn contract() -> Vec<String> { vec![$($n.label()),*] }
    }
    $($(#[$m])* #[allow(clippy::unused_unit)] pub fn $n($($a: $t),*) $(-> $r)? {
        type R = il2::or_unit!($($r)?);
        if let Some(f) = slot::$n.get() { return f($($a),*); }
        let far = slot::$n.far();
        if far == 0 { $(let _ = &$a;)* return $d; }
        let got = unsafe {
            let f: unsafe extern "C" fn($(<$t as $crate::wire::Wire>::Raw,)* *mut <R as $crate::wire::Wire>::Raw, *mut $crate::wire::Fault) -> u32 = core::mem::transmute(far);
            $crate::wire::question::<R>(|out, fault| f($($crate::wire::Wire::give($a),)* out, fault))
        };
        match got { Ok(Some(r)) => r, Ok(None) => $d, Err(e) => panic!("{e}") }
    })*
}; }

/// One listener on a shared list: the C function and the Rust function it calls.
#[repr(C)]
pub struct Ear { code: usize, f: usize }
pub struct Ears { name: &'static str, form: u32, list: MainCell<OnceCell<share::Chain<Ear>>> }
impl Ears {
    pub const fn new(name: &'static str, form: u32) -> Self { Ears { name, form, list: MainCell::new(OnceCell::new()) } }
    fn list(&self) -> &share::Chain<Ear> { self.list.get_or_init(|| share::Chain::new(Box::leak(self.label().into_boxed_str()))) }
    pub fn add(&self, code: usize, f: usize) { self.list().add(il2::host::plugin(), Ear { code, f }); }
    pub fn any(&self) -> bool { !self.list().is_empty() }
    pub fn all(&self) -> Vec<(usize, usize)> { self.list().sorted().iter().map(|k| (k.body.code, k.body.f)).collect() }
    pub fn label(&self) -> String { place(self.name, self.form) }
}
/// Functions of any mod that are all called, in the order the mods loaded: `lost::add(f)`, `lost::tell(player, cause)`, `lost::any()`.
/// `tell` gives back what they said. An error of one stays with it and goes to the log.
#[macro_export]
macro_rules! listeners { ($($(#[$m:meta])* fn $n:ident($($a:ident : $t:ty),*) $(-> $r:ty)?;)*) => { $(
    $(#[$m])*
    #[allow(unused_imports, unused_mut, dead_code)]
    pub mod $n {
        use super::*;
        use $crate::wire::{answer, hash, mix, question, Ears, Fault, Wire};
        // told to several: every one of them takes it
        const _: () = { $(assert!(!core::mem::needs_drop::<$t>(), "a listener gets what is lent or copied");)* };
        type R = il2::or_unit!($($r)?);
        type F = fn($($t),*) -> R;
        const FORM: u32 = { let mut h = hash("fn"); $(h = mix(h, <$t as Wire>::FORM);)* mix(h, <R as Wire>::FORM) };
        static EARS: Ears = Ears::new(concat!(module_path!(), "+"), FORM);
        unsafe extern "C" fn code(f: usize, $($a: <$t as Wire>::Raw,)* out: *mut <R as Wire>::Raw, fault: *mut Fault) -> u32 {
            answer::<R>(out, fault, || { $(let $a = <$t as Wire>::take($a)?;)* Some(core::mem::transmute::<usize, F>(f)($($a),*)) })
        }
        pub fn add(f: F) { EARS.add(code as *const () as usize, f as usize) }
        pub fn any() -> bool { EARS.any() }
        pub fn tell($($a: $t),*) -> Vec<R> {
            let mut all = Vec::new();
            if !any() { return all; }
            $(let $a = Wire::give($a);)*
            for (code, f) in EARS.all() {
                match unsafe { let go: unsafe extern "C" fn(usize, $(<$t as Wire>::Raw,)* *mut <R as Wire>::Raw, *mut Fault) -> u32 = core::mem::transmute(code); question::<R>(|out, fault| go(f, $($a,)* out, fault)) } {
                    Ok(Some(r)) => all.push(r), Ok(None) => {} Err(e) => il2::error!("[{}] a listener failed: {e}", stringify!($n)),
                }
            }
            all
        }
        #[doc(hidden)] pub fn contract() -> String { EARS.label() }
    }
)* }; }

/// A trait whose objects other mods can use: `add(&THING)` offers one, `all()` gives those of every mod, each behind the same trait.
#[macro_export]
macro_rules! shared_trait { ($(#[$m:meta])* pub trait $n:ident in $module:ident { $($(#[$fm:meta])* fn $f:ident(&self $(, $a:ident : $t:ty)*) $(-> $r:ty)?;)* }) => {
    $(#[$m])* pub trait $n: Sync { $($(#[$fm])* fn $f(&self $(, $a: $t)*) $(-> $r)?;)* }
    #[allow(clippy::unused_unit, unused_imports, unused_mut, dead_code)]
    pub mod $module {
        use super::*;
        use $crate::wire::{answer, hash, mix, place, question, Fault, Wire};
        use il2::share::Chain;
        #[repr(C)]
        pub struct Table { $($f: unsafe extern "C" fn(*const (), $(<$t as Wire>::Raw,)* *mut <il2::or_unit!($($r)?) as Wire>::Raw, *mut Fault) -> u32),* }
        /// `on`: where the reference to the object lies, in the DLL that made it.
        #[repr(C)]
        #[derive(Clone, Copy)]
        pub struct Face { on: *const (), table: *const Table }
        const FORM: u32 = { let mut h = hash(stringify!($n)); $(h = mix(h, hash(stringify!($f))); $(h = mix(h, <$t as Wire>::FORM);)* h = mix(h, <il2::or_unit!($($r)?) as Wire>::FORM);)* h };
        static TABLE: Table = Table { $($f: { unsafe extern "C" fn code(on: *const (), $($a: <$t as Wire>::Raw,)* out: *mut <il2::or_unit!($($r)?) as Wire>::Raw, fault: *mut Fault) -> u32 {
            answer::<il2::or_unit!($($r)?)>(out, fault, || { $(let $a = <$t as Wire>::take($a)?;)* Some((*(on as *const &'static dyn $n)).$f($($a),*)) })
        } code }),* };
        struct Far(Face);
        unsafe impl Sync for Far {}
        impl $n for Far { $(fn $f(&self $(, $a: $t)*) $(-> $r)? {
            match unsafe { let g = (*self.0.table).$f; question(|out, fault| g(self.0.on, $(Wire::give($a),)* out, fault)) } { Ok(Some(r)) => r, Ok(None) => panic!(concat!(stringify!($f), ": an answer of another version")), Err(e) => panic!("{e}") }
        })* }
        fn list() -> &'static Chain<Face> { static L: std::sync::OnceLock<Chain<Face>> = std::sync::OnceLock::new(); L.get_or_init(|| Chain::new(Box::leak(contract().into_boxed_str()))) }
        #[doc(hidden)] pub fn contract() -> String { place(module_path!(), FORM) }
        pub fn add(x: &'static dyn $n) { list().add(il2::host::plugin(), Face { on: Box::leak(Box::new(x)) as *const &'static dyn $n as *const (), table: &TABLE }); }
        pub fn any() -> bool { !list().is_empty() }
        /// In the order the mods loaded.
        pub fn all() -> Vec<&'static dyn $n> {
            type Seen = (usize, Vec<&'static dyn $n>);
            static SEEN: il2::MainCell<core::cell::RefCell<Seen>> = il2::MainCell::new(core::cell::RefCell::new((0, Vec::new())));
            let newest = list().iter().next().map_or(0, |k| k as *const _ as usize);
            let mut s = SEEN.borrow_mut();
            if s.0 != newest {
                let known: Vec<&'static dyn $n> = list().sorted().iter().map(|k| if core::ptr::eq(k.body.table, &TABLE) { unsafe { *(k.body.on as *const &'static dyn $n) } } else { Box::leak(Box::new(Far(k.body))) as &'static dyn $n }).collect();
                *s = (newest, known);
            }
            s.1.clone()
        }
        /// The same objects as another DLL sees them.
        #[cfg(test)] pub fn from_afar() -> Vec<&'static dyn $n> { list().sorted().iter().map(|k| Box::leak(Box::new(Far(k.body))) as &'static dyn $n).collect() }
    }
}; }

#[cfg(test)]
mod tests {
    use il2::prelude::*;
    crate::wire! { #[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Small, Large } }
    crate::wire! { #[derive(Clone, PartialEq, Debug)] pub struct Thing { pub key: &'static str, pub name: String, pub kind: Kind, pub of: Option<u8> } }
    crate::bridge! {
        fn things(from: u8, word: &str) -> Vec<Thing> = Vec::new();
        fn sum(of: &[i32], and: Option<f32>) -> f32 = -1.0;
        fn count(which: crate::wire::Ask<Vector2>) -> i32 = 0;
        fn nothing(at: Vector2) = ();
    }
    crate::listeners! { fn heard(what: Kind, text: &str); fn needs() -> bool; }
    crate::shared_trait! { pub trait Guest in guests { fn key(&self) -> &'static str; fn size(&self, of: u8) -> Option<i32>; fn fail(&self); } }
    /// Moves the answers out of this DLL: what is left is the C function.
    macro_rules! afar { ($n:ident, $f:expr) => { { slot::$n.set(Some($f)); let code = slot::$n.far(); assert!(code != 0); code } } }

    #[test]
    fn questions_across() {
        std::panic::set_hook(Box::new(|_| {}));
        assert!(things(1, "a").is_empty() && sum(&[1], None) == -1.0);
        let code = afar!(things, |from, word| (0..from).map(|i| Thing { key: "thing", name: format!("{word}{i}"), kind: if i == 0 { Kind::Small } else { Kind::Large }, of: (i > 0).then_some(i) }).collect());
        // as another DLL calls it: only the word in the shared place
        let far = |from: u8, word: &str| unsafe {
            let f: unsafe extern "C" fn(<u8 as super::Wire>::Raw, <&str as super::Wire>::Raw, *mut <Vec<Thing> as super::Wire>::Raw, *mut super::Fault) -> u32 = core::mem::transmute(code);
            super::question::<Vec<Thing>>(|o, e| f(super::Wire::give(from), super::Wire::give(word), o, e))
        };
        let got = far(2, "x").unwrap().unwrap();
        assert_eq!(got, things(2, "x"));
        assert_eq!((got[1].name.as_str(), got[1].kind, got[1].of), ("x1", Kind::Large, Some(1)));
        let code = afar!(sum, |of, and| if of.is_empty() { panic!("nothing to add") } else { of.iter().sum::<i32>() as f32 + and.unwrap_or(0.5) });
        let far = |of: &[i32], and: Option<f32>| unsafe {
            let f: unsafe extern "C" fn(<&[i32] as super::Wire>::Raw, <Option<f32> as super::Wire>::Raw, *mut f32, *mut super::Fault) -> u32 = core::mem::transmute(code);
            super::question::<f32>(|o, e| f(super::Wire::give(of), super::Wire::give(and), o, e))
        };
        assert_eq!((far(&[1, 2], None), far(&[1, 2], Some(1.0)), far(&[], None)), (Ok(Some(3.5)), Ok(Some(4.0)), Err("nothing to add".into())));
        slot::count.set(Some(|w| [v2(1.0, 0.0), v2(2.0, 0.0), v2(3.0, 0.0)].into_iter().filter(|v| w.ask(*v)).count() as i32));
        let least = 1.5;
        assert_eq!(count(crate::wire::Ask::of(&|v: Vector2| v.x > least)), 2);
        nothing(v2(0.0, 0.0));
        // another form is another place
        assert!(slot::things.label() != slot::sum.label() && slot::contract().len() == 4);
    }
    #[test]
    fn everybody_listens() {
        static SUM: MainCell<Cell<usize>> = MainCell::new(Cell::new(0));
        assert!(!heard::any() && needs::tell().is_empty());
        heard::add(|k, t| SUM.set(SUM.get() + t.len() + (k == Kind::Large) as usize * 10));
        heard::add(|_, _| SUM.set(SUM.get() + 100));
        heard::tell(Kind::Large, "abc");
        assert_eq!(SUM.get(), 113);
        needs::add(|| false); needs::add(|| true);
        assert_eq!(needs::tell(), [false, true]);
    }
    #[test]
    fn objects_across() {
        struct G(&'static str);
        impl Guest for G { fn key(&self) -> &'static str { self.0 } fn size(&self, of: u8) -> Option<i32> { (of > 1).then_some(of as i32 * 2) } fn fail(&self) { panic!("no {}", self.0) } }
        assert!(guests::all().is_empty());
        guests::add(&G("one")); guests::add(&G("two"));
        for l in [guests::all(), guests::from_afar()] {
            assert_eq!(l.iter().map(|g| g.key()).collect::<Vec<_>>(), ["one", "two"]);
            assert_eq!((l[1].size(1), l[1].size(4)), (None, Some(8)));
            assert_eq!(guard(|| l[0].fail()), Err("no one".into()));
        }
    }
}
