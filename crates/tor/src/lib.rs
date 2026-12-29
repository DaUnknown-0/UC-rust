//! The .NET classes of The Other Roles. `gen.rs` is generated, names are the C# names.
//! A class is a handle (`CustomButton`): Clone makes a second handle, Drop frees it, `is_null()` and `same()` replace == null and ==.
//! Static members are functions of the type (`Sheriff::sheriff()`), instance members methods (`button.Timer()`, `button.set_Timer(1.0)`).
//! Static numbers and flags cost one load, everything else a call into .NET (about 15 ns): keep results instead of asking twice.
#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, clippy::all)]
use game::*;
use il2::host::Pass;
use il2::own;
use il2::prelude::*;
use il2::{addr, thunk};

/// A handle type for one .NET class.
#[macro_export]
macro_rules! handle {
    ($n:ident, $what:literal) => {
        #[doc = $what]
        #[derive(Clone)]
        pub struct $n(pub il2::host::Managed);
        impl $n {
            pub const NULL: $n = $n(il2::host::Managed::NULL);
            #[inline] pub fn is_null(&self) -> bool { self.0.is_null() }
            /// ReferenceEquals
            pub fn same(&self, o: &$n) -> bool { self.0.same(&o.0) }
            /// None for null
            pub fn some(self) -> Option<$n> { if self.is_null() { None } else { Some(self) } }
        }
        impl il2::host::Pass for $n { const SIGN: u8 = b'm'; type Raw = usize; #[inline(always)] fn give(&self) -> usize { self.0.raw() } #[inline(always)] fn take(r: usize) -> Self { $n(il2::host::Managed::from_raw(r)) } }
        impl il2::host::Pass for &$n { const TAKEN: bool = false; const SIGN: u8 = b'm'; type Raw = usize; #[inline(always)] fn give(&self) -> usize { self.0.raw() } #[inline(always)] fn take(_: usize) -> Self { unreachable!() } }
    };
}

/// A component The Other Roles adds itself: an object of the game, kept as long as this lives.
#[macro_export]
macro_rules! object {
    ($n:ident, $what:literal) => {
        #[doc = $what]
        #[derive(Clone)]
        pub struct $n(pub il2::obj::Gc<il2::obj::Obj>);
        impl $n {
            pub const NULL: $n = $n(il2::obj::Gc::empty(il2::obj::Obj::NULL));
            #[inline] pub fn is_null(&self) -> bool { self.0.get().0.is_null() }
            pub fn same(&self, o: &$n) -> bool { self.0.get().0 == o.0.get().0 }
            /// None for null
            pub fn some(self) -> Option<$n> { if self.is_null() { None } else { Some(self) } }
        }
        impl il2::host::Pass for $n { const SIGN: u8 = b'g'; type Raw = il2::api::Ptr; #[inline(always)] fn give(&self) -> il2::api::Ptr { self.0.get().0 } #[inline(always)] fn take(r: il2::api::Ptr) -> Self { $n(il2::obj::Gc::new(il2::obj::Obj(r))) } }
        impl il2::host::Pass for &$n { const TAKEN: bool = false; const SIGN: u8 = b'g'; type Raw = il2::api::Ptr; #[inline(always)] fn give(&self) -> il2::api::Ptr { self.0.get().0 } #[inline(always)] fn take(_: il2::api::Ptr) -> Self { unreachable!() } }
    };
}

/// One element as the host writes it: padded to whole 4-byte slots.
#[doc(hidden)]
#[repr(C, align(4))]
#[derive(Clone, Copy)]
pub struct Slot<S: Copy>(pub S);
#[doc(hidden)]
pub fn copy_all<S: Copy>(f: usize, h: usize) -> Vec<S> {
    let f: unsafe extern "C" fn(usize, *mut S, i32) -> i32 = unsafe { core::mem::transmute(f) };
    let mut v: Vec<S> = Vec::with_capacity(32);
    loop {
        let n = unsafe { f(h, v.as_mut_ptr(), v.capacity() as i32) } as usize;
        if n <= v.capacity() { unsafe { v.set_len(n) }; return v; }
        v.reserve(n);
    }
}

/// Copies a .NET container, `N` handles or references per element. `t` is an `all|` thunk.
pub fn copy<const N: usize>(t: &'static il2::host::Thunk, list: &Managed) -> Vec<[usize; N]> {
    if list.is_null() { return Vec::new(); }
    let v = copy_all::<[usize; N]>(t.get(), list.raw());
    t.check();
    v
}
/// `new()` in C#: an empty container of the type that is asked for.
pub trait Empty { fn empty() -> Self; }
/// The text behind a reference, "" for null.
pub fn text(s: Str) -> String { if s.is_null() { String::new() } else { s.to_string() } }

/// A container function: in Rust for one of ours, otherwise in .NET.
macro_rules! both { ($h:expr, $what:literal, $own:literal, $net:expr => $r:ty $(, $a:expr => $t:ty)*) => {
    if own::is($h) { thunk!(concat!("own|", $what, "|", $own) => $r, $h => &Managed $(, $a => $t)*) } else { thunk!($net => $r, $h => &Managed $(, $a => $t)*) }
}; }
macro_rules! make { ($what:literal) => { if own::active() { thunk!(concat!("own|", $what, "|new") => Managed) } else { thunk!(concat!("new|", $what, "|") => Managed) } }; }
macro_rules! items { ($n:ident, $e:ty, $what:literal) => {
    handle!($n, $what);
    impl $n {
        /// Copy of all elements, one call.
        pub fn to_vec(&self) -> Vec<$e> {
            if self.is_null() { return Vec::new(); }
            static T: il2::host::Thunk = il2::host::Thunk::new(concat!("all|", $what));
            static O: il2::host::Thunk = il2::host::Thunk::new(concat!("own|", $what, "|all"));
            let t = if own::is(&self.0) { &O } else { &T };
            let v = copy_all::<Slot<<$e as Pass>::Raw>>(t.get(), self.0.raw());
            t.check();
            v.into_iter().map(|s| <$e as Pass>::take(s.0)).collect()
        }
    }
}; }
macro_rules! list { ($n:ident, $e:ty, $what:literal) => {
    items!($n, $e, $what);
    il2::own_container!(items $what, $e);
    impl Empty for $n { fn empty() -> $n { $n::new() } }
    impl $n {
        pub fn new() -> $n { $n(make!($what)) }
        pub fn len(&self) -> usize { if self.is_null() { 0 } else { both!(&self.0, $what, "len", concat!("get|", $what, "|Count") => i32) as usize } }
        pub fn get(&self, i: usize) -> $e { both!(&self.0, $what, "get", concat!("call|", $what, "|get_Item") => $e, i as i32 => i32) }
        pub fn set(&self, i: usize, v: &$e) { both!(&self.0, $what, "set", concat!("call|", $what, "|set_Item") => (), i as i32 => i32, Raw(v.give()) => Raw<$e>) }
        pub fn add(&self, v: &$e) { both!(&self.0, $what, "add", concat!("call|", $what, "|Add") => (), Raw(v.give()) => Raw<$e>) }
        pub fn insert(&self, i: usize, v: &$e) { both!(&self.0, $what, "insert", concat!("call|", $what, "|Insert") => (), i as i32 => i32, Raw(v.give()) => Raw<$e>) }
        pub fn remove(&self, v: &$e) -> bool { both!(&self.0, $what, "remove", concat!("call|", $what, "|Remove") => bool, Raw(v.give()) => Raw<$e>) }
        pub fn remove_at(&self, i: usize) { both!(&self.0, $what, "remove_at", concat!("call|", $what, "|RemoveAt") => (), i as i32 => i32) }
        pub fn contains(&self, v: &$e) -> bool { both!(&self.0, $what, "contains", concat!("call|", $what, "|Contains") => bool, Raw(v.give()) => Raw<$e>) }
        pub fn clear(&self) { both!(&self.0, $what, "clear", concat!("call|", $what, "|Clear") => ()) }
        /// One of ours, without the way over the texts: for The Other Roles in Rust itself.
        pub fn own(&self) -> &own::Items<$e> { own::body(&self.0) }
        /// One of ours with these elements.
        pub fn made(items: impl IntoIterator<Item = $e>) -> $n { let n = $n(thunk!(concat!("own|", $what, "|new") => Managed)); for v in items { n.own().push(v); } n }
    }
}; }
macro_rules! array { ($n:ident, $e:ty, $what:literal) => {
    items!($n, $e, $what);
    il2::own_container!(items $what, $e);
    impl $n {
        pub fn len(&self) -> usize { if self.is_null() { 0 } else { both!(&self.0, $what, "len", concat!("get|", $what, "|Length") => i32) as usize } }
        pub fn own(&self) -> &own::Items<$e> { own::body(&self.0) }
        /// One of ours with these elements.
        pub fn made(items: impl IntoIterator<Item = $e>) -> $n { let n = $n(thunk!(concat!("own|", $what, "|new") => Managed)); for v in items { n.own().push(v); } n }
    }
}; }
#[allow(unused_macros)]
macro_rules! set { ($n:ident, $e:ty, $what:literal) => {
    items!($n, $e, $what);
    il2::own_container!(set $what, $e);
    impl Empty for $n { fn empty() -> $n { $n::new() } }
    impl $n {
        pub fn new() -> $n { $n(make!($what)) }
        pub fn len(&self) -> usize { if self.is_null() { 0 } else { both!(&self.0, $what, "len", concat!("get|", $what, "|Count") => i32) as usize } }
        pub fn add(&self, v: &$e) -> bool { both!(&self.0, $what, "add", concat!("call|", $what, "|Add") => bool, Raw(v.give()) => Raw<$e>) }
        pub fn remove(&self, v: &$e) -> bool { both!(&self.0, $what, "remove", concat!("call|", $what, "|Remove") => bool, Raw(v.give()) => Raw<$e>) }
        pub fn contains(&self, v: &$e) -> bool { both!(&self.0, $what, "contains", concat!("call|", $what, "|Contains") => bool, Raw(v.give()) => Raw<$e>) }
        pub fn clear(&self) { both!(&self.0, $what, "clear", concat!("call|", $what, "|Clear") => ()) }
        pub fn own(&self) -> &own::Items<$e> { own::body(&self.0) }
        /// One of ours with these elements.
        pub fn made(items: impl IntoIterator<Item = $e>) -> $n { let n = $n(thunk!(concat!("own|", $what, "|new") => Managed)); for v in items { n.own().push(v); } n }
    }
}; }
macro_rules! dict { ($n:ident, $k:ty, $e:ty, $what:literal) => {
    handle!($n, $what);
    il2::own_container!(dict $what, $k, $e);
    impl Empty for $n { fn empty() -> $n { $n::new() } }
    impl $n {
        pub fn new() -> $n { $n(make!($what)) }
        pub fn len(&self) -> usize { if self.is_null() { 0 } else { both!(&self.0, $what, "len", concat!("get|", $what, "|Count") => i32) as usize } }
        pub fn has(&self, k: &$k) -> bool { both!(&self.0, $what, "has", concat!("call|", $what, "|ContainsKey") => bool, Raw(k.give()) => Raw<$k>) }
        pub fn get(&self, k: &$k) -> Option<$e> { if !self.has(k) { return None; } Some(both!(&self.0, $what, "get", concat!("call|", $what, "|get_Item") => $e, Raw(k.give()) => Raw<$k>)) }
        pub fn set(&self, k: &$k, v: &$e) { both!(&self.0, $what, "set", concat!("call|", $what, "|set_Item") => (), Raw(k.give()) => Raw<$k>, Raw(v.give()) => Raw<$e>) }
        pub fn remove(&self, k: &$k) -> bool { both!(&self.0, $what, "remove", concat!("call|", $what, "|Remove") => bool, Raw(k.give()) => Raw<$k>) }
        pub fn clear(&self) { both!(&self.0, $what, "clear", concat!("call|", $what, "|Clear") => ()) }
        pub fn to_vec(&self) -> Vec<($k, $e)> {
            if self.is_null() { return Vec::new(); }
            static T: il2::host::Thunk = il2::host::Thunk::new(concat!("all|", $what));
            static O: il2::host::Thunk = il2::host::Thunk::new(concat!("own|", $what, "|all"));
            let t = if own::is(&self.0) { &O } else { &T };
            #[repr(C)] #[derive(Clone, Copy)] struct P(Slot<<$k as Pass>::Raw>, Slot<<$e as Pass>::Raw>);
            let v = copy_all::<P>(t.get(), self.0.raw());
            t.check();
            v.into_iter().map(|p| (<$k as Pass>::take(p.0.0), <$e as Pass>::take(p.1.0))).collect()
        }
        pub fn own(&self) -> &own::Pairs<$k, $e> { own::body(&self.0) }
    }
}; }
impl Array_Str { pub fn of(items: &[&str]) -> Array_Str { if own::active() { return Array_Str::made(items.iter().map(|x| Str::new(x))); } thunk!("call|TorRust.Box|Split" => Array_Str, Str::new(&items.join("\u{1}")) => Str) } }
impl Array_u8 { pub fn of(bytes: &[u8]) -> Array_u8 { if own::active() { return Array_u8::made(bytes.iter().copied()); } let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect(); Array_u8(thunk!("call|System.Convert|FromHexString|string" => Managed, Str::new(&hex) => Str)) } }
/// A borrowed value on its way into .NET: passed as it is, never freed here.
struct Raw<T: Pass>(T::Raw);
impl<T: Pass> Pass for Raw<T> { const SIGN: u8 = T::SIGN; type Raw = T::Raw; fn give(&self) -> T::Raw { self.0 } fn take(r: T::Raw) -> Self { Raw(r) } }

include!("gen.rs");

// ---------------------------------------------------------------------------------------------- pairs, which the generator leaves out
// `TasksHandler.taskInfo`: done, all
handle!(Tuple_i32_i32, "System.Tuple{int,int}");
// Somebody who died, and where: what the Medium talks to.
handle!(Tuple_DeadPlayer_Vector3, "System.Tuple{TheOtherRoles.DeadPlayer,UnityEngine.Vector3}");
list!(List_Tuple_DeadPlayer_Vector3, Tuple_DeadPlayer_Vector3, "System.Collections.Generic.List{System.Tuple{TheOtherRoles.DeadPlayer,UnityEngine.Vector3}}");
// Player and role
handle!(Tuple_u8_u8, "System.Tuple{byte,byte}");
handle!(Tuple_Vector3_bool, "System.Tuple{UnityEngine.Vector3,bool}");
list!(List_Tuple_u8_u8, Tuple_u8_u8, "System.Collections.Generic.List{System.Tuple{byte,byte}}");
impl Array_Managed {
    /// `new object[] { "a", "b" }`: an array of texts as one of objects.
    pub fn texts(list: &[&str]) -> Array_Managed {
        if own::active() { Array_Managed::made(list.iter().map(|s| own::Value::text(Str::new(s)))) } else { Array_Managed(Array_Str::of(list).0) }
    }
}
