//! Members of The Other Roles that live in Rust. The mods ask for them by text ("sget|TheOtherRoles.Sheriff|sheriff"); with the Rust port of
//! The Other Roles loaded the question is answered here, without it by .NET. The mods do not notice, the same DLL runs with both.
//!
//! * `own_statics!`: the static fields of a class. `own_class!`: a class with objects. `own_fn!`: a method, open for `patch_tor!`.
//! * An object is a counted node, its handle the address with bit 1 set. Handles of .NET never have that bit, so `Managed` tells them apart.
//! * Everything that leaves or enters goes through C functions with the types of `Pass`: other DLLs use it the same way.
use crate::api::{self, Ptr};
use crate::host::{self, Body, Handler, Managed, Pass, Slots, Text};
use crate::hook::{guard, Entry};
use crate::obj::Str;
use crate::{thunk, MainCell};
use core::cell::{Cell, RefCell, UnsafeCell};
use core::ffi::c_void;
use core::mem::{forget, size_of, ManuallyDrop};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};
use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------- is it switched on

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The Other Roles runs in Rust.
#[inline(always)]
pub fn active() -> bool { ACTIVE.load(Relaxed) }
/// What the DLL with The Other Roles gives to the DLLs of other mods: they ask it instead of looking into their own list.
#[repr(C)]
pub struct Table { find: unsafe extern "C" fn(Text) -> *const c_void, patch: unsafe extern "C" fn(u32, Text, *const Handler, *const Handler, *const Handler) -> i32, error: unsafe extern "C" fn(*mut u8, i32) -> i32,
    /// The .NET twin of one of our values or functions, as a new handle: .NET asks for it when it is handed one (Host.FromHandle).
    outside: unsafe extern "C" fn(usize) -> usize,
    /// The static fields of a class that hold an object: calls the function with name and handle, only lent.
    statics: unsafe extern "C" fn(Text, usize, unsafe extern "C" fn(usize, Text, usize)),
    /// Every static field of the class that points to this object becomes null.
    forget: unsafe extern "C" fn(Text, usize),
    /// How many bytes this table has. More may come after it, whoever asks for that looks here first.
    size: u32 }
static TABLE: Table = Table { find: directory, patch: patch_for, error: error_for, outside: outside_for, statics: statics_for, forget: forget_for, size: size_of::<Table>() as u32 };
static ELSEWHERE: AtomicPtr<Table> = AtomicPtr::new(core::ptr::null_mut());
#[inline]
fn elsewhere() -> Option<&'static Table> { unsafe { ELSEWHERE.load(Relaxed).as_ref() } }
/// Called by the port before any other mod loads: from here on the texts lead to Rust, in every DLL.
pub fn switch_on() { ACTIVE.store(true, Relaxed); if let Some(h) = host::api() { unsafe { *h.own = &TABLE; } } }
/// Every DLL asks this at its start.
pub(crate) fn look(h: &host::HostApi) {
    let t = unsafe { *h.own };
    if !t.is_null() && !active() { ELSEWHERE.store(t as *mut _, Relaxed); ACTIVE.store(true, Relaxed); }
}

// ---------------------------------------------------------------------------------------------- objects

const MARK: usize = 2;
/// A text for the other DLLs.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Name { ptr: *const u8, len: usize }
unsafe impl Sync for Name {}
impl Name { pub const fn new(s: &'static str) -> Self { Name { ptr: s.as_ptr(), len: s.len() } } }
impl core::ops::Deref for Name { type Target = str; #[inline(always)] fn deref(&self) -> &str { unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(self.ptr, self.len)) } } }
impl core::fmt::Display for Name { fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str(self) } }
/// What the nodes of one type have in common. It stands in every node, so any DLL can count and free it.
/// The DLLs are of different ages: this, `Head`, `Var`, `Value` and `Function` stay as they are. A new form needs a type with a new name, then an
/// older DLL takes it for an object it does not know, not for something else.
#[repr(C)]
pub struct Kind {
    /// The .NET name, for containers with the types of the elements in braces.
    pub name: Name,
    pub id: extern "C" fn() -> Name,
    pub free: unsafe extern "C" fn(*mut Head),
    /// Containers: how many elements.
    pub len: Option<unsafe extern "C" fn(*const Head) -> usize>,
    /// Containers of handles or texts: calls the function with each of them.
    pub each: Option<unsafe extern "C" fn(*const Head, usize, unsafe extern "C" fn(usize, usize))>,
    /// `Pass::SIGN` of the elements, 0 without any.
    pub sign: u8,
}
#[doc(hidden)]
pub extern "C" fn type_id<T: 'static>() -> Name { Name::new(core::any::type_name::<T>()) }
impl Kind {
    pub const fn new<T: 'static>(name: &'static str) -> Kind { Kind { name: Name::new(name), id: type_id::<T>, free: free::<T>, len: None, each: None, sign: 0 } }
    /// The function is the same one in the DLL that made it. Another DLL has compiled the type for itself: then the name decides.
    #[inline(always)]
    fn holds<T: 'static>(&self) -> bool { self.id as usize == type_id::<T> as *const () as usize || self.same_name(core::any::type_name::<T>()) }
    #[cold]
    #[inline(never)]
    fn same_name(&self, other: &str) -> bool { *(self.id)() == *other }
    /// The elements of a container, one word each.
    unsafe fn words(&self, h: *const Head, sign: u8) -> Option<Vec<usize>> {
        let each = self.each.filter(|_| self.sign == sign)?;
        unsafe extern "C" fn take(to: usize, word: usize) { (*(to as *mut Vec<usize>)).push(word) }
        let mut v = Vec::with_capacity(self.len.map_or(0, |f| f(h)));
        each(h, &raw mut v as usize, take);
        Some(v)
    }
}
#[repr(C)]
pub struct Head { count: Cell<usize>, kind: &'static Kind }
#[repr(C)]
struct Node<T> { head: Head, body: T }

#[inline(always)]
pub(crate) fn is_own(raw: usize) -> bool { raw & MARK != 0 }
/// The object belongs to Rust.
#[inline(always)]
pub fn is(h: &Managed) -> bool { is_own(h.raw()) }
#[inline(always)]
unsafe fn head<'a>(raw: usize) -> &'a Head { &*((raw & !MARK) as *const Head) }
#[inline(always)]
pub(crate) unsafe fn share(raw: usize) { let c = &head(raw).count; c.set(c.get() + 1); }
pub(crate) unsafe fn release(raw: usize) {
    let h = (raw & !MARK) as *mut Head;
    let left = (*h).count.get() - 1;
    (*h).count.set(left);
    if left == 0 { ((*h).kind.free)(h); }
}
pub unsafe extern "C" fn free<T>(h: *mut Head) { drop(Box::from_raw(h as *mut Node<T>)); }
/// The .NET name of the class, None for an object of .NET.
pub fn kind_of(h: &Managed) -> Option<&'static Kind> { if is(h) { Some(unsafe { head(h.raw()) }.kind) } else { None } }
pub fn make<T: 'static>(kind: &'static Kind, body: T) -> Managed {
    debug_assert!(kind.holds::<T>());
    Managed::from_raw(Box::into_raw(Box::new(Node { head: Head { count: Cell::new(1), kind }, body })) as usize | MARK)
}
/// What is behind the handle. Panics for null (as C# throws) and for something else.
#[inline]
pub fn body<T: 'static>(h: &Managed) -> &T {
    let raw = h.raw();
    if raw == 0 { crate::obj::null_reference(core::any::type_name::<T>()) }
    if !is_own(raw) || !unsafe { head(raw) }.kind.holds::<T>() { wrong::<T>(h) }
    unsafe { &(*((raw & !MARK) as *const Node<T>)).body }
}
#[cold]
#[inline(never)]
fn wrong<T>(h: &Managed) -> ! { panic!("{} is no {}", kind_of(h).map_or("a .NET object", |k| &k.name), core::any::type_name::<T>()) }

// ---------------------------------------------------------------------------------------------- variables

/// A field, static or in an object. Objects of the game stay alive while they stand here, handles are counted.
/// The value lies at the start: numbers are read and written directly by address.
#[repr(C)]
pub struct Var<T: Pass> { value: UnsafeCell<T>, handle: Cell<u32> }
unsafe impl<T: Pass> Sync for Var<T> {}
/// The type is a bare pointer to an object of the game.
const fn bare<T: Pass>() -> bool { matches!(T::SIGN, b'g' | b's') && size_of::<T>() == size_of::<Ptr>() }
impl<T: Pass> Var<T> {
    /// For an object of the game only with null (`PlayerControl::NULL`): at compile time there is none.
    pub const fn new(v: T) -> Self { Var { value: UnsafeCell::new(v), handle: Cell::new(0) } }
    pub fn holding(v: T) -> Self { let x = Var { value: UnsafeCell::new(v), handle: Cell::new(0) }; x.hold(); x }
    fn hold(&self) {
        if !bare::<T>() { return; }
        let p = unsafe { *(self.value.get() as *const Ptr) };
        let old = self.handle.replace(if p.is_null() { 0 } else { unsafe { api::gchandle_new(p, 0) } });
        if old != 0 { unsafe { api::gchandle_free(old) } }
    }
    pub fn set(&self, v: T) {
        if bare::<T>() && unsafe { *(self.value.get() as *const Ptr) == *(&raw const v as *const Ptr) } { return; }
        let old = unsafe { core::ptr::replace(self.value.get(), v) };
        self.hold();
        drop(old); // last: what it frees may read this field
    }
    pub fn at(&self) -> *mut u8 { self.value.get() as *mut u8 }
}
impl<T: Pass + Clone> Var<T> { #[inline(always)] pub fn get(&self) -> T { unsafe { (*self.value.get()).clone() } } }
/// What null and zero look like: every handle, object and number is all zeros then.
pub fn null<T: Pass>() -> T { const { assert!(!core::mem::needs_drop::<T>() || size_of::<T>() == size_of::<T::Raw>()) }; unsafe { core::mem::zeroed() } }
impl<T: Pass> Var<T> { /// `= null`, 0 or false
    pub fn clear(&self) { self.set(null()) } }
impl<T: Pass> Drop for Var<T> { fn drop(&mut self) { let h = self.handle.get(); if h != 0 { unsafe { api::gchandle_free(h) } } } }

/// Equals as the containers of .NET ask it: numbers by value, texts by content, objects by identity.
fn equal<T: Pass>(a: &T, b: &T) -> bool {
    let (x, y) = (a.give(), b.give());
    match T::SIGN {
        b'm' => Managed::same_raw(raw_word(&x), raw_word(&y)),
        b's' => { let (x, y) = (Str(raw_word(&x) as Ptr), Str(raw_word(&y) as Ptr)); x.0 == y.0 || !x.0.is_null() && !y.0.is_null() && x.units() == y.units() }
        _ => unsafe { core::slice::from_raw_parts(&raw const x as *const u8, size_of::<T::Raw>()) == core::slice::from_raw_parts(&raw const y as *const u8, size_of::<T::Raw>()) },
    }
}
fn raw_word<R: Copy>(r: &R) -> usize { debug_assert!(size_of::<R>() == size_of::<usize>()); unsafe { *(r as *const R as *const usize) } }

// ---------------------------------------------------------------------------------------------- across the border

/// Hands a value to the caller, a handle with it.
#[inline(always)]
pub fn give_out<T: Pass>(v: T) -> T::Raw { let r = v.give(); if T::SIGN == b'm' { forget(v); } r }
/// A value the caller keeps: a second handle for us.
#[inline(always)]
pub unsafe fn lent<T: Pass + Clone>(r: T::Raw) -> T { if T::SIGN == b'm' { (*ManuallyDrop::new(T::take(r))).clone() } else { T::take(r) } }
pub const fn slots<T: Pass>() -> usize { size_of::<T::Raw>().div_ceil(4) }

thread_local! { static ERROR: RefCell<Option<String>> = const { RefCell::new(None) }; }
/// The last error of a member of ours, asked once.
pub(crate) fn error() -> Option<String> {
    if let Some(t) = elsewhere() { let s = host::text(|p, n| unsafe { (t.error)(p, n) }); return (!s.is_empty()).then_some(s); }
    ERROR.with(|e| e.borrow_mut().take())
}
unsafe extern "C" fn error_for(to: *mut u8, cap: i32) -> i32 { ERROR.with(|e| {
    let mut e = e.borrow_mut();
    let Some(s) = &*e else { return 0 };
    let n = s.len();
    if n as i32 <= cap { core::ptr::copy_nonoverlapping(s.as_ptr(), to, n); *e = None; }   // too long: asked again with more room
    n as i32
}) }
#[cold]
#[inline(never)]
fn fail(e: String) { ERROR.with(|x| *x.borrow_mut() = Some(e)); if let Some(h) = host::api() { unsafe { *h.failed = 1; } } }
/// Runs a member for somebody outside: a panic may not leave a C function, the caller throws it again (`Thunk::check`).
#[inline(always)]
pub fn shell<T: Pass>(f: impl FnOnce() -> T) -> T::Raw { match guard(f) { Ok(v) => give_out(v), Err(e) => { fail(e); unsafe { core::mem::zeroed() } } } }

// ---------------------------------------------------------------------------------------------- the list of members

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Verb { Call, New, Get, Set, Sget, Sset, Addr, Own }
/// One member of a class, or one function of a container.
pub struct Member { pub what: &'static str, pub is: What }
#[derive(Clone, Copy)]
pub enum What {
    /// `sign`: result, then arguments, as in `Thunk`.
    Code { verb: Verb, code: *const (), sign: &'static [u8], hooks: Option<&'static Hooks> },
    Static { at: *const u8, sign: u8, size: u8, get: *const (), set: *const () },
    Field { at: u16, sign: u8, size: u8, get: *const (), set: *const () },
}
unsafe impl Sync for Member {}

/// How many bytes of a variable the host would hand over. A type of The Other Roles that lives in the game is kept with its handle behind the
/// pointer: only the pointer counts. 0: a nullable number, two words here and one outside (`Option<i32>::give`).
pub const fn lies<T: Pass>() -> u8 {
    if matches!(T::SIGN, b'g' | b's' | b'm') { return 4; }
    let (here, there) = (size_of::<T>(), size_of::<T::Raw>());
    if here == there || here < 4 && there == 4 { return here as u8; }
    assert!(T::SIGN == b'i' && here == size_of::<Option<i32>>() && there == 4);
    0
}
/// Where a value lies and how: enough to copy it into 4-byte slots.
#[derive(Clone, Copy)]
struct Place { at: usize, sign: u8, size: u8 }
impl Place {
    /// Writes the value as the host would: small numbers widened, `count` the size of a container.
    unsafe fn copy(&self, base: usize, count: bool, to: &mut *mut u32) {
        let from = (base + self.at) as *const u8;
        let n = if count { let h = *(from as *const usize); *to.cast::<usize>() = if h == 0 { 0 } else { (head(h).kind.len.expect("a container"))(&raw const *head(h)) }; 1 }
            else { match self.size { 0 => { **to = (*(from as *const Option<i32>)).give() as u32; 1 } 1 => { **to = *from as u32; 1 } 2 => { **to = *(from as *const u16) as u32; 1 } n => { core::ptr::copy_nonoverlapping(from as *const u32, *to, n as usize / 4); n as usize / 4 } } };
        *to = to.add(n);
    }
}
#[derive(Default)]
struct Index { code: HashMap<(Verb, &'static str), (usize, Vec<u8>)>, hooks: HashMap<&'static str, &'static Hooks>, statics: HashMap<&'static str, Place>, fields: HashMap<&'static str, Place>, short: HashMap<String, Vec<&'static str>> }
impl std::hash::Hash for Place { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { self.at.hash(h) } }
/// One way of writing for a text: `System.Action`, `System.Func{bool}` and `System.Nullable{X}` are also `action`, `ask` and `X?` here.
fn plain(what: &str) -> std::borrow::Cow<'_, str> {
    let Some(at) = what.rfind('|').filter(|at| what[*at..].contains("System.")) else { return what.into() };
    let arguments = what[at + 1..].replace("System.Func{bool}", "ask");
    let each = arguments.split(',').map(|a| if a == "System.Action" { "action".into() } else { a.strip_prefix("System.Nullable{").and_then(|r| r.strip_suffix('}')).map_or(a.into(), |r| format!("{r}?")) });
    format!("{}|{}", &what[..at], each.collect::<Vec<String>>().join(",")).into()
}
impl Index {
    fn add(&mut self, m: &'static Member) {
        // a field with the name of a keyword: `r#type`
        let m: &'static Member = if m.what.contains("|r#") { Box::leak(Box::new(Member { what: Box::leak(m.what.replace("|r#", "|").into_boxed_str()), is: m.is })) } else { m };
        let m: &'static Member = match plain(m.what) { std::borrow::Cow::Owned(what) if matches!(m.is, What::Code { verb: Verb::Call | Verb::New, .. }) => Box::leak(Box::new(Member { what: Box::leak(what.into_boxed_str()), is: m.is })), _ => m };
        match &m.is {
            What::Code { verb, code, sign, hooks } => {
                self.code.insert((*verb, m.what), (*code as usize, sign.to_vec()));
                if let Some(h) = hooks { self.hooks.insert(m.what, h); }
                if *verb == Verb::Call { if let Some(i) = m.what.rfind('|') { self.short.entry(m.what[..i].into()).or_default().push(m.what); } }
            }
            What::Static { at, sign, size, get, set } => {
                self.code.insert((Verb::Sget, m.what), (*get as usize, vec![*sign]));
                self.code.insert((Verb::Sset, m.what), (*set as usize, vec![b'v', *sign]));
                if !matches!(sign, b'm' | b'g' | b's') { self.code.insert((Verb::Addr, m.what), (*at as usize, vec![])); }
                self.statics.insert(m.what, Place { at: *at as usize, sign: *sign, size: *size });
            }
            What::Field { at, sign, size, get, set } => {
                self.code.insert((Verb::Get, m.what), (*get as usize, vec![*sign, b'm']));
                self.code.insert((Verb::Set, m.what), (*set as usize, vec![b'v', b'm', *sign]));
                self.fields.insert(m.what, Place { at: *at as usize, sign: *sign, size: *size });
            }
        }
    }
    /// The full text of a method, which may have been asked for without its arguments.
    fn full<'a>(&'a self, what: &'a str) -> Result<&'a str, String> {
        if what.matches('|').count() >= 2 { return Ok(what); }
        match self.short.get(what).map(Vec::as_slice) { Some([one]) => Ok(one), Some(v) => Err(format!("{what}: {} methods", v.len())), None => Ok(what) }
    }
    /// `{ get; set; }` is a field here: "Type|get_name|" reads it, "Type|set_name|type" writes it.
    fn property(&self, what: &str) -> Option<(usize, Vec<u8>)> {
        let (class, rest) = what.split_once('|')?;
        let name = rest.split('|').next()?;
        let (writes, field) = match name.strip_prefix("get_") { Some(n) => (false, n), None => (true, name.strip_prefix("set_")?) };
        let text = format!("{class}|{field}");
        let code: &HashMap<(Verb, &str), _> = &self.code;
        let [one, all] = if writes { [Verb::Set, Verb::Sset] } else { [Verb::Get, Verb::Sget] };
        code.get(&(one, text.as_str())).or_else(|| code.get(&(all, text.as_str()))).cloned()
    }
    fn place(&self, all: &HashMap<&'static str, Place>, what: &str, count: bool) -> Result<Place, String> {
        let p = *all.get(what).ok_or_else(|| format!("no field {what}"))?;
        if (p.sign == b'm') != count { return Err(format!("{what} {}", if count { "is no container" } else { "would need a handle" })); }
        Ok(p)
    }
}
static INDEX: MainCell<core::cell::OnceCell<Index>> = MainCell::new(core::cell::OnceCell::new());
fn index() -> &'static Index {
    INDEX.get_or_init(|| { let mut x = Index::default(); for e in crate::hook::all() { if let Entry::Own(list) = e { for m in *list { x.add(m); } } } x })
}

/// How many things are in a list of ours.
pub fn count_of(h: &Managed) -> Option<usize> { let k = kind_of(h)?; Some(unsafe { (k.len?)(head(h.raw())) }) }
/// The static fields of a class that hold an object: name and value, in the order of their names.
pub fn statics_of(class: &str) -> Vec<(String, Managed)> {
    if let Some(t) = elsewhere() {
        unsafe extern "C" fn take(to: usize, name: Text, h: usize) { (*(to as *mut Vec<(String, Managed)>)).push((name.get().into(), (*ManuallyDrop::new(Managed::from_raw(h))).clone())) }
        let mut v = Vec::new();
        unsafe { (t.statics)(class.into(), &raw mut v as usize, take) }
        return v;
    }
    let mut v: Vec<_> = index().statics.iter().filter(|(_, p)| p.sign == b'm').filter_map(|(k, p)| {
        let (_, name) = k.split_once('|').filter(|(c, _)| *c == class)?;
        let at = unsafe { &*(p.at as *const Managed) };
        (!at.is_null()).then(|| (name.to_string(), at.clone()))
    }).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
unsafe extern "C" fn statics_for(class: Text, to: usize, f: unsafe extern "C" fn(usize, Text, usize)) { for (name, v) in guard(|| statics_of(class.get())).unwrap_or_default() { f(to, name.as_str().into(), v.raw()) } }
unsafe extern "C" fn forget_for(class: Text, gone: usize) { let gone = ManuallyDrop::new(Managed::from_raw(gone)); let _ = guard(|| forget_statics(class.get(), &[&gone])); }
/// Every static field of the class that points to one of `gone` becomes null.
pub fn forget_statics(class: &str, gone: &[&Managed]) {
    if let Some(t) = elsewhere() { for g in gone { unsafe { (t.forget)(class.into(), g.raw()) } } return; }
    for (name, v) in statics_of(class) {
        if !gone.iter().any(|g| g.same(&v)) { continue; }
        let what = format!("{class}|{name}");
        let code: &HashMap<(Verb, &str), _> = &index().code;
        let Some((set, _)) = code.get(&(Verb::Sset, what.as_str())) else { continue };
        unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(usize)>(*set)(0); }
    }
}
/// `string.Join("|", list)`, None when it is not a list of texts only.
pub fn joined(list: &Managed) -> Option<String> {
    let k = kind_of(list)?;
    let h = unsafe { head(list.raw()) };
    let all: Vec<String> = if let Some(v) = unsafe { k.words(h, b'm') } { v.iter().map(|e| ManuallyDrop::new(Managed::from_raw(*e)).as_text()).collect::<Option<_>>()? }
        else if let Some(v) = unsafe { k.words(h, b's') } { v.iter().map(|e| Str(*e as Ptr).to_string()).collect() } else { return None };
    (!all.is_empty()).then(|| all.join("|"))
}

/// The answer to a text, or why there is none. `Ok(0)`: not ours, .NET is asked.
pub(crate) fn find(what: &str, sign: &[u8]) -> Result<usize, String> {
    if let Some(t) = elsewhere() {
        let p = unsafe { (t.find)(format!("{what}\n{}", String::from_utf8_lossy(sign)).as_str().into()) } as usize;
        let failed = unsafe { &mut *host::api().ok_or("no host")?.failed };
        return if p == 0 && *failed != 0 { *failed = 0; Err(error().unwrap_or_default()) } else { Ok(p) };
    }
    let Some((verb, rest)) = what.split_once('|') else { return Ok(0) };
    let x = index();
    let verb = match verb {
        "statics" => return together(x, None, rest),
        "fields" => { let (class, list) = rest.split_once('|').ok_or("fields: no list")?; return if x.fields.keys().any(|k| k.strip_prefix(class).is_some_and(|r| r.starts_with('|'))) { together(x, Some(class), list) } else { Ok(0) }; }
        "rows" => return rows(x, rest),
        "run" => return run(x, rest, sign),
        "call" => Verb::Call, "new" => Verb::New, "get" => Verb::Get, "set" => Verb::Set, "sget" => Verb::Sget, "sset" => Verb::Sset, "addr" => Verb::Addr, "own" => Verb::Own,
        _ => return Ok(0),
    };
    let written = if matches!(verb, Verb::Call | Verb::New) { plain(rest) } else { rest.into() };
    let rest = if verb == Verb::Call { x.full(&written)? } else { &written };
    let other = || match verb { Verb::Call => x.property(rest), Verb::Get if sign.len() == 1 => x.code.get(&(Verb::Sget, rest)).cloned(), _ => None }; // `get` reads a static one too
    let Some((code, has)) = x.code.get(&(verb, rest)).cloned().or_else(other) else { return Ok(0) };
    if !sign.is_empty() && !has.is_empty() && (sign.len() != has.len() || sign.iter().zip(&has).any(|(a, b)| a != b && *a != b'?' && *b != b'?')) {
        return Err(format!("{what}: result and arguments are {}, asked for {}", String::from_utf8_lossy(&has), String::from_utf8_lossy(sign)));
    }
    Ok(code)
}
/// `find` for the other DLLs.
unsafe extern "C" fn directory(what: Text) -> *const c_void {
    let all = what.get();
    let (what, sign) = all.split_once('\n').unwrap_or((all, ""));
    match guard(|| find(what, sign.as_bytes())).and_then(|r| r) { Ok(p) => p as *const c_void, Err(e) => { fail(e); core::ptr::null() } }
}

/// "run|Type|field": calls the function without arguments that lies in a field.
fn run(x: &'static Index, what: &str, sign: &[u8]) -> Result<usize, String> {
    let Some(p) = x.fields.get(what) else { return Ok(0) };
    unsafe fn of<'a>(at: usize, h: usize) -> Option<&'a Managed> { if is_own(h) { Some(&*(((h & !MARK) + size_of::<Head>() + at) as *const Managed)) } else { fail("null reference: run".into()); None } }
    unsafe extern "C" fn go(at: usize, h: usize) { if let Some(f) = of(at, h) { if let Err(e) = guard(|| call(f)) { fail(e) } } }
    unsafe extern "C" fn answers(at: usize, h: usize) -> u32 { of(at, h).map_or(0, |f| match guard(|| ask(f)) { Ok(yes) => yes as u32, Err(e) => { fail(e); 0 } }) }
    let code = match sign { b"vm" => go as *const () as usize, [_, b'm'] => answers as *const () as usize, _ => return Err(format!("run|{what}: asked for {}", String::from_utf8_lossy(sign))) };
    crate::x86::bound(code, p.at, 2)
}
/// "statics|Type.member,Type.member#" and "fields|Type|member,member#".
fn together(x: &'static Index, class: Option<&str>, list: &str) -> Result<usize, String> {
    let mut places: Vec<(Place, bool)> = Vec::new();
    for item in list.split(',') {
        let name = item.trim_end_matches('#');
        let count = item != name;
        let (all, key) = match class { Some(c) => (&x.fields, format!("{c}|{name}")), None => { let (t, m) = name.rsplit_once('.').ok_or("no class")?; (&x.statics, format!("{t}|{m}")) } };
        if class.is_none() && !all.contains_key(key.as_str()) && places.is_empty() && !list.contains("TheOtherRoles.") { return Ok(0); }
        places.push((x.place(all, &key, count)?, count));
    }
    unsafe extern "C" fn all(places: &Vec<(Place, bool)>, mut to: *mut u32) { for (p, count) in places { p.copy(0, *count, &mut to); } }
    unsafe extern "C" fn one(places: &Vec<(Place, bool)>, h: usize, mut to: *mut u32) {
        if !is_own(h) { return fail("null reference: fields".into()); }
        let base = (h & !MARK) + size_of::<Head>();
        for (p, count) in places { p.copy(base, *count, &mut to); }
    }
    let ctx = Box::leak(Box::new(places)) as *const _ as usize;
    crate::x86::bound(if class.is_none() { all as *const () as usize } else { one as *const () as usize }, ctx, if class.is_none() { 1 } else { 2 })
}

/// "rows|Type|list|Field,Field": one row per element of a static list. A field may be a property.
fn rows(x: &'static Index, rest: &str) -> Result<usize, String> {
    enum Part { Place(Place), Word(unsafe extern "C" fn(usize) -> u32), Float(unsafe extern "C" fn(usize) -> f32) }
    struct Rows { list: usize, parts: Option<Vec<Part>>, names: Vec<String>, x: &'static Index }
    impl Rows {
        fn parts(&mut self, class: &str) -> Result<(), String> {
            let find = |n: &String| -> Result<Part, String> {
                let key = format!("{class}|{n}");
                if self.x.fields.contains_key(key.as_str()) { return Ok(Part::Place(self.x.place(&self.x.fields, &key, false)?)); }
                let (code, sign) = self.x.code.get(&(Verb::Get, key.as_str())).ok_or_else(|| format!("no field {key}"))?;
                unsafe { Ok(match sign[0] { b'f' => Part::Float(core::mem::transmute::<usize, _>(*code)), b'i' | b'g' | b's' => Part::Word(core::mem::transmute::<usize, _>(*code)), _ => return Err(format!("{key} would need a handle")) }) }
            };
            self.parts = Some(self.names.iter().map(find).collect::<Result<_, _>>()?);
            Ok(())
        }
    }
    let mut p = rest.split('|');
    let (Some(t), Some(list), Some(names)) = (p.next(), p.next(), p.next()) else { return Err(format!("rows|{rest}")) };
    let Some(place) = x.statics.get(format!("{t}|{list}").as_str()) else { return Ok(0) };
    if place.sign != b'm' { return Err(format!("{t}|{list} is no list")); }
    unsafe extern "C" fn go(r: *mut Rows, mut to: *mut u32, cap: i32) -> i32 {
        let r = &mut *r;
        let h = *(r.list as *const usize);
        if !is_own(h) { return 0; }
        let kind = head(h).kind;
        let (Some(len), Some(all)) = (kind.len, kind.words(head(h), b'm')) else { fail(format!("rows: {} is no list of objects", kind.name)); return 0 };
        if r.parts.is_none() {
            let class = kind.name.split_once('{').and_then(|x| x.1.strip_suffix('}')).unwrap_or("");
            if let Err(e) = r.parts(class) { fail(e); return 0; }
        }
        let n = len(head(h)) as i32;
        if n > cap { return n; }
        let parts = r.parts.as_ref().unwrap();
        let words: usize = parts.iter().map(|p| if let Part::Place(p) = p { (p.size as usize).div_ceil(4).max(1) } else { 1 }).sum();
        for e in all {
            if e == 0 { core::ptr::write_bytes(to, 0, words); to = to.add(words); continue; }
            for p in parts {
                match p { Part::Place(p) => p.copy((e & !MARK) + size_of::<Head>(), false, &mut to), Part::Word(f) => { *to = f(e); to = to.add(1); } Part::Float(f) => { *(to as *mut f32) = f(e); to = to.add(1); } }
            }
        }
        n
    }
    let ctx = Box::into_raw(Box::new(Rows { list: place.at, parts: None, names: names.split(',').map(String::from).collect(), x })) as usize;
    crate::x86::bound(go as *const () as usize, ctx, 2)
}

// ---------------------------------------------------------------------------------------------- patches on our methods

#[derive(Clone, Copy)]
struct Hook { code: Body, priority: i32, owner: u32 }
#[derive(Default, Clone, Copy)]
struct Set { pre: &'static [Hook], post: &'static [Hook], fin: &'static [Hook] }
/// The place in a method of ours where `patch_tor!` hooks in, with the order of Harmony.
pub struct Hooks(Cell<Option<&'static Set>>);
unsafe impl Sync for Hooks {}
impl Default for Hooks { fn default() -> Self { Self::new() } }
impl Hooks {
    pub const fn new() -> Self { Hooks(Cell::new(None)) }
    #[inline(always)]
    pub fn any(&self) -> bool { self.0.get().is_some() }
    fn add(&self, owner: u32, pre: Option<Handler>, post: Option<Handler>, fin: Option<Handler>) {
        // The lists are few and short and live as long as the game: a new one each time, a running call keeps the old one.
        let with = |old: &'static [Hook], h: Option<Handler>| -> &'static [Hook] {
            let Some(h) = h else { return old };
            let at = old.iter().position(|x| x.priority < h.priority).unwrap_or(old.len());
            let mut v = old.to_vec();
            v.insert(at, Hook { code: h.code, priority: h.priority, owner });
            Vec::leak(v)
        };
        let s = self.0.get().copied().unwrap_or_default();
        self.0.set(Some(Box::leak(Box::new(Set { pre: with(s.pre, pre), post: with(s.post, post), fin: with(s.fin, fin) }))));
    }
    /// `room`: two slots for the error, the arguments, the result. Every prefix runs, also after one that skips the method.
    pub unsafe fn run(&self, room: *mut u32, call: impl FnOnce()) {
        let Some(s) = self.0.get() else { return call() };
        let args = Slots(room.add(2));
        let around = || {
            let mut go = true;
            for h in s.pre { go &= (h.code)(args) != 0; }
            if go { call() }
            for h in s.post { (h.code)(args); }
        };
        if s.fin.is_empty() { return around(); }
        let error = guard(around).err();
        if let Some(e) = &error { *(room as *mut *const u8) = e.as_ptr(); *room.add(1) = e.len() as u32; }
        let mut gone = error.is_none();
        for h in s.fin { gone |= (h.code)(Slots(room)) != 0; }
        if let (false, Some(e)) = (gone, error) { panic!("{e}") }
    }
    /// "owner:kind", as `host::patches`.
    fn owners(&self) -> Vec<(u32, &'static str)> {
        let s = self.0.get().copied().unwrap_or_default();
        [(s.pre, "prefix"), (s.post, "postfix"), (s.fin, "finalizer")].iter().flat_map(|(l, k)| l.iter().map(|h| (h.owner, *k))).collect()
    }
}
/// A `patch_tor!` on a method of ours. None: the method is not ours.
pub(crate) fn patch(owner: u32, target: &str, pre: Option<Handler>, post: Option<Handler>, fin: Option<Handler>) -> Option<Result<(), String>> {
    if let Some(t) = elsewhere() {
        let p = |h: &Option<Handler>| h.as_ref().map_or(core::ptr::null(), |h| h as *const Handler);
        return match unsafe { (t.patch)(owner, target.into(), p(&pre), p(&post), p(&fin)) } { 0 => None, 1 => Some(Ok(())), _ => Some(Err(error().unwrap_or_default())) };
    }
    let x = index();
    let target = &*plain(target);
    let full = match x.full(target) { Ok(f) => f, Err(e) => return Some(Err(e)) };
    let hooks = x.hooks.get(full)?;
    hooks.add(owner, pre, post, fin);
    Some(Ok(()))
}
unsafe extern "C" fn patch_for(owner: u32, target: Text, pre: *const Handler, post: *const Handler, fin: *const Handler) -> i32 {
    match patch(owner, target.get(), pre.as_ref().copied(), post.as_ref().copied(), fin.as_ref().copied()) {
        None => 0, Some(Ok(())) => 1, Some(Err(e)) => { ERROR.with(|x| *x.borrow_mut() = Some(e)); 2 }
    }
}
pub fn patched(target: &str) -> Vec<(u32, &'static str)> { index().hooks.get(target).map_or(Vec::new(), |h| h.owners()) }

/// A method of The Other Roles in Rust. `= call X::M_name`: the text of the method, `new "Type|arguments"`: a constructor, `get`, `set`, `sget`,
/// `sset "Type|name"`: a property. Our own code calls it like any function, the patches of the mods run either way.
/// ```ignore
/// own_fn! { pub fn checkMurderAttempt = call Helpers::M_checkMurderAttempt; (killer: PlayerControl, target: PlayerControl, blockRewind: bool) -> MurderAttemptResult { .. } }
/// ```
#[macro_export]
macro_rules! own_fn {
    ($(#[$m:meta])* $v:vis fn $name:ident = $verb:ident $what:expr; ($($a:ident : $t:ty),* $(,)?) $(-> $r:ty)? $body:block) => {
        $(#[$m])*
        #[allow(unused_mut, unused_variables, clippy::too_many_arguments, clippy::let_unit_value)]
        $v fn $name($($a: $t),*) $(-> $r)? {
            use $crate::{host::{Pass, Slots}, own::{self, Hooks, Member, What}, hook::Entry};
            type R = $crate::or_unit!($($r)?);
            fn body($(mut $a: $t),*) -> R $body
            static HOOKS: Hooks = Hooks::new();
            unsafe extern "C" fn code($($a: <$t as Pass>::Raw),*) -> <R as Pass>::Raw { own::shell::<R>(|| $name($(own::lent::<$t>($a)),*)) }
            static MEMBER: [Member; 1] = [Member { what: $what, is: What::Code { verb: $crate::own_verb!($verb), code: code as *const (), sign: &[<R as Pass>::SIGN $(, <$t as Pass>::SIGN)*], hooks: Some(&HOOKS) } }];
            #[used] #[link_section = ".rmp$m"] static ENTRY: Entry = Entry::Own(&MEMBER);
            if !HOOKS.any() { return body($($a),*); }
            const N: usize = 2 $(+ own::slots::<$t>())* + own::slots::<R>();
            let mut room = [0u32; N];
            unsafe {
                let first = Slots(room.as_mut_ptr().add(2));
                let mut at = first;
                $(at.put::<$t>($a);)*
                let result = at;
                HOOKS.run(room.as_mut_ptr(), || {
                    let mut at = first;
                    $(let $a: $t = at.lent();)*
                    let r = body($($a),*);
                    let mut to = result;
                    let _ = to.next::<R>();
                    let mut to = result;
                    to.put::<R>(r);
                });
                let mut at = first;
                $(let _ = at.next::<$t>();)*
                at.next::<R>()
            }
        }
    };
}
#[doc(hidden)]
#[macro_export]
macro_rules! own_verb { (call) => { $crate::own::Verb::Call }; (new) => { $crate::own::Verb::New }; (get) => { $crate::own::Verb::Get }; (set) => { $crate::own::Verb::Set }; (sget) => { $crate::own::Verb::Sget }; (sset) => { $crate::own::Verb::Sset }; }

// ---------------------------------------------------------------------------------------------- classes

#[doc(hidden)] pub trait Spot { type T: Pass + Clone + 'static; fn var() -> &'static Var<Self::T>; }
#[doc(hidden)] pub unsafe extern "C" fn sget<S: Spot>() -> <S::T as Pass>::Raw { give_out(S::var().get()) }
#[doc(hidden)] pub unsafe extern "C" fn sset<S: Spot>(v: <S::T as Pass>::Raw) { S::var().set(lent(v)) }
#[inline(always)]
unsafe fn field<'a, B: 'static, T: Pass, const AT: usize>(h: usize) -> Option<&'a Var<T>> {
    if !is_own(h) || !head(h).kind.holds::<B>() { fail(format!("{}: {}", if h == 0 { "null reference" } else { "another object" }, core::any::type_name::<B>())); return None; }
    Some(&*(((h & !MARK) + size_of::<Head>() + AT) as *const Var<T>))
}
#[doc(hidden)] pub unsafe extern "C" fn fget<B: 'static, T: Pass + Clone, const AT: usize>(h: usize) -> T::Raw { match field::<B, T, AT>(h) { Some(v) => give_out(v.get()), None => core::mem::zeroed() } }
#[doc(hidden)] pub unsafe extern "C" fn fset<B: 'static, T: Pass + Clone, const AT: usize>(h: usize, v: T::Raw) { if let Some(x) = field::<B, T, AT>(h) { x.set(lent(v)) } }

/// The static fields of a class: a module with one `Var` each, with the value C# starts with.
/// ```ignore
/// own_statics! { pub mod Sheriff = "TheOtherRoles.Sheriff" { sheriff: PlayerControl = PlayerControl::NULL, cooldown: f32 = 30.0 } }
/// Sheriff::cooldown.get()
/// ```
/// `in crate::names;` in front: where the types come from, when a class of the same name stands beside the module.
#[macro_export]
macro_rules! own_statics {
    ($(#[$m:meta])* $v:vis mod $n:ident = $class:literal { $($f:tt)* }) => { $crate::own_statics! { in super; $(#[$m])* $v mod $n = $class { $($f)* } } };
    (in $names:path; $(#[$m:meta])* $v:vis mod $n:ident = $class:literal { $($f:ident : $t:ty = $e:expr),* $(,)? }) => {
        $(#[$m])*
        #[allow(non_upper_case_globals, non_snake_case, unused_imports)]
        $v mod $n {
            use $names::*;
            use $crate::own::{Member, Spot, Var, What};
            $(pub static $f: Var<$t> = Var::new($e);)*
            #[allow(non_camel_case_types)] mod spot { $(pub struct $f;)* }
            $(impl Spot for spot::$f { type T = $t; fn var() -> &'static Var<$t> { &$f } })*
            static MEMBERS: &[Member] = &[$(Member { what: concat!($class, "|", stringify!($f)), is: What::Static { at: &raw const $f as *const u8, sign: <$t as $crate::host::Pass>::SIGN, size: $crate::own::lies::<$t>(),
                get: $crate::own::sget::<spot::$f> as *const (), set: $crate::own::sset::<spot::$f> as *const () } }),*];
            #[used] #[link_section = ".rmp$m"] static ENTRY: $crate::hook::Entry = $crate::hook::Entry::Own(MEMBERS);
        }
    };
}
/// A class with objects: the struct behind the handle type of crate `tor`.
/// ```ignore
/// own_class! { pub struct ButtonBody: CustomButton = "TheOtherRoles.Objects.CustomButton" { Timer: f32 = 0.0, buttonText: Str = Str::NULL } }
/// let b = ButtonBody { ..Default::default() }.make();         // a CustomButton
/// ButtonBody::of(&b).Timer.set(3.0);
/// ```
#[macro_export]
macro_rules! own_class {
    ($(#[$m:meta])* $v:vis struct $n:ident : $h:ident = $class:literal { $($f:ident : $t:ty = $e:expr),* $(,)? }) => {
        $(#[$m])*
        #[allow(non_snake_case)]
        #[repr(C)]
        $v struct $n { $(pub $f: $crate::own::Var<$t>),* }
        impl Default for $n { fn default() -> Self { $n { $($f: $crate::own::Var::holding($e)),* } } }
        impl $n {
            pub const KIND: &'static $crate::own::Kind = &$crate::own::Kind::new::<$n>($class);
            pub fn make(self) -> $h { $h($crate::own::make(Self::KIND, self)) }
            #[inline] pub fn of(h: &$h) -> &$n { $crate::own::body(&h.0) }
        }
        const _: () = {
            use $crate::own::{Member, What};
            static MEMBERS: &[Member] = &[$(Member { what: concat!($class, "|", stringify!($f)), is: What::Field { at: core::mem::offset_of!($n, $f) as u16, sign: <$t as $crate::host::Pass>::SIGN, size: $crate::own::lies::<$t>(),
                get: $crate::own::fget::<$n, $t, { core::mem::offset_of!($n, $f) }> as *const (), set: $crate::own::fset::<$n, $t, { core::mem::offset_of!($n, $f) }> as *const () } }),*];
            #[used] #[link_section = ".rmp$m"] static ENTRY: $crate::hook::Entry = $crate::hook::Entry::Own(MEMBERS);
        };
    };
}

// ---------------------------------------------------------------------------------------------- containers

/// List, array and HashSet. In order, like .NET as long as nothing was removed from a set.
pub struct Items<E: Pass>(pub RefCell<Vec<Var<E>>>);
pub struct Pairs<K: Pass, E: Pass>(pub RefCell<Vec<(Var<K>, Var<E>)>>);
impl<E: Pass + Clone + 'static> Items<E> {
    pub fn of(v: impl IntoIterator<Item = E>) -> Self { Items(RefCell::new(v.into_iter().map(Var::holding).collect())) }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn get(&self, i: usize) -> E { self.0.borrow()[i].get() }
    pub fn set(&self, i: usize, v: E) { self.0.borrow()[i].set(v) }
    pub fn to_vec(&self) -> Vec<E> { self.0.borrow().iter().map(Var::get).collect() }
    fn at(&self, v: &E) -> Option<usize> { self.0.borrow().iter().position(|x| equal(unsafe { &*x.value.get() }, v)) }
    pub fn contains(&self, v: &E) -> bool { self.at(v).is_some() }
    pub fn any(&self, f: impl FnMut(&E) -> bool) -> bool { self.to_vec().iter().any(f) }
    pub fn find(&self, mut f: impl FnMut(&E) -> bool) -> Option<E> { self.to_vec().into_iter().find(|x| f(x)) }
    pub fn find_last(&self, mut f: impl FnMut(&E) -> bool) -> Option<E> { self.to_vec().into_iter().rev().find(|x| f(x)) }
    pub fn push(&self, v: E) { self.0.borrow_mut().push(Var::holding(v)) }
    /// What is taken out is freed after the list is free again: its end may look at the list.
    pub fn remove_at(&self, i: usize) { let old = self.0.borrow_mut().remove(i); drop(old); }
    pub fn remove(&self, v: &E) -> bool { match self.at(v) { Some(i) => { self.remove_at(i); true } None => false } }
    pub fn clear(&self) { let old = self.0.take(); drop(old); }
    pub const fn kind(name: &'static str) -> Kind { Kind { len: Some(Self::count), each: if matches!(E::SIGN, b'm' | b's') { Some(Self::each) } else { None }, sign: E::SIGN, ..Kind::new::<Self>(name) } }
    unsafe extern "C" fn count(h: *const Head) -> usize { (*(h as *const Node<Self>)).body.len() }
    unsafe extern "C" fn each(h: *const Head, to: usize, f: unsafe extern "C" fn(usize, usize)) { for x in (*(h as *const Node<Self>)).body.0.borrow().iter() { f(to, *(x.at() as *const usize)) } }
}
impl<K: Pass + Clone + 'static, E: Pass + Clone + 'static> Pairs<K, E> {
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    fn at(&self, k: &K) -> Option<usize> { self.0.borrow().iter().position(|x| equal(unsafe { &*x.0.value.get() }, k)) }
    pub fn has(&self, k: &K) -> bool { self.at(k).is_some() }
    pub fn get(&self, k: &K) -> Option<E> { self.at(k).map(|i| self.0.borrow()[i].1.get()) }
    pub fn set(&self, k: K, v: E) { match self.at(&k) { Some(i) => self.0.borrow()[i].1.set(v), None => self.0.borrow_mut().push((Var::holding(k), Var::holding(v))) } }
    pub fn remove(&self, k: &K) -> bool { match self.at(k) { Some(i) => { let old = self.0.borrow_mut().remove(i); drop(old); true } None => false } }
    pub fn clear(&self) { let old = self.0.take(); drop(old); }
    pub const fn kind(name: &'static str) -> Kind { Kind { len: Some(Self::count), ..Kind::new::<Self>(name) } }
    unsafe extern "C" fn count(h: *const Head) -> usize { (*(h as *const Node<Self>)).body.len() }
}
/// The functions of the containers for everybody else, by "own|<type>|<name>".
#[doc(hidden)]
pub mod boxed {
    use super::*;
    unsafe fn on<'a, T: 'static>(h: &'a usize) -> &'a T { body(&*(h as *const usize as *const Managed)) }
    fn index(i: i32, n: usize) -> usize { if i < 0 || i as usize >= n { panic!("index {i} of {n}") } i as usize }
    unsafe fn store<E: Pass + Clone>(v: &Var<E>, to: &mut *mut u32) { (*to as *mut E::Raw).write_unaligned(give_out(v.get())); *to = to.add(slots::<E>()); }
    type I<E> = Items<E>;
    pub unsafe extern "C" fn len<E: Pass + Clone + 'static>(h: usize) -> i32 { shell(|| on::<I<E>>(&h).len() as i32) }
    pub unsafe extern "C" fn get<E: Pass + Clone + 'static>(h: usize, i: i32) -> E::Raw { shell(|| { let l = on::<I<E>>(&h); l.get(index(i, l.len())) }) }
    pub unsafe extern "C" fn set<E: Pass + Clone + 'static>(h: usize, i: i32, v: E::Raw) { shell(|| { let l = on::<I<E>>(&h); let i = index(i, l.len()); l.0.borrow()[i].set(lent(v)) }) }
    pub unsafe extern "C" fn add<E: Pass + Clone + 'static>(h: usize, v: E::Raw) { shell(|| on::<I<E>>(&h).push(lent(v))) }
    pub unsafe extern "C" fn add_new<E: Pass + Clone + 'static>(h: usize, v: E::Raw) -> u32 { shell(|| { let (l, v) = (on::<I<E>>(&h), lent(v)); let new = !l.contains(&v); if new { l.push(v); } new }) }
    pub unsafe extern "C" fn insert<E: Pass + Clone + 'static>(h: usize, i: i32, v: E::Raw) { shell(|| { let l = on::<I<E>>(&h); let i = index(i, l.len() + 1); l.0.borrow_mut().insert(i, Var::holding(lent(v))) }) }
    pub unsafe extern "C" fn remove<E: Pass + Clone + 'static>(h: usize, v: E::Raw) -> u32 { shell(|| on::<I<E>>(&h).remove(&lent(v))) }
    pub unsafe extern "C" fn remove_at<E: Pass + Clone + 'static>(h: usize, i: i32) { shell(|| { let l = on::<I<E>>(&h); l.remove_at(index(i, l.len())) }) }
    pub unsafe extern "C" fn contains<E: Pass + Clone + 'static>(h: usize, v: E::Raw) -> u32 { shell(|| on::<I<E>>(&h).contains(&lent(v))) }
    pub unsafe extern "C" fn clear<E: Pass + Clone + 'static>(h: usize) { shell(|| on::<I<E>>(&h).clear()) }
    pub unsafe extern "C" fn all<E: Pass + Clone + 'static>(h: usize, mut to: *mut u32, cap: i32) -> i32 { shell(|| { let l = on::<I<E>>(&h).0.borrow(); if l.len() as i32 <= cap { for v in l.iter() { store(v, &mut to) } } l.len() as i32 }) }
    type P<K, E> = Pairs<K, E>;
    pub unsafe extern "C" fn d_len<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize) -> i32 { shell(|| on::<P<K, E>>(&h).len() as i32) }
    pub unsafe extern "C" fn d_has<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize, k: K::Raw) -> u32 { shell(|| on::<P<K, E>>(&h).has(&lent(k))) }
    pub unsafe extern "C" fn d_get<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize, k: K::Raw) -> E::Raw { shell(|| on::<P<K, E>>(&h).get(&lent(k)).expect("the key is not in the dictionary")) }
    pub unsafe extern "C" fn d_set<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize, k: K::Raw, v: E::Raw) { shell(|| on::<P<K, E>>(&h).set(lent(k), lent(v))) }
    pub unsafe extern "C" fn d_remove<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize, k: K::Raw) -> u32 { shell(|| on::<P<K, E>>(&h).remove(&lent(k))) }
    pub unsafe extern "C" fn d_clear<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize) { shell(|| on::<P<K, E>>(&h).clear()) }
    pub unsafe extern "C" fn d_all<K: Pass + Clone + 'static, E: Pass + Clone + 'static>(h: usize, mut to: *mut u32, cap: i32) -> i32 { shell(|| { let l = on::<P<K, E>>(&h).0.borrow(); if l.len() as i32 <= cap { for (k, v) in l.iter() { store(k, &mut to); store(v, &mut to) } } l.len() as i32 }) }
}
/// Registers the functions of a container type, used by the macros of crate `tor`.
#[doc(hidden)]
#[macro_export]
macro_rules! own_container {
    (@of $f:ident [$($a:ty),*]) => { $crate::own::boxed::$f::<$($a),*> };
    (@list $what:expr, $a:tt, $body:ty, [$($name:literal $f:ident $r:ty $(, $t:ty)*;)*]) => {
        const _: () = {
            use $crate::{host::Pass, own::{self, Member, Verb, What}};
            static KIND: own::Kind = <$body>::kind($what);
            unsafe extern "C" fn new() -> usize { let h = own::make::<$body>(&KIND, <$body>::empty()); let r = h.raw(); core::mem::forget(h); r }
            static MEMBERS: &[Member] = &[
                Member { what: concat!($what, "|new"), is: What::Code { verb: Verb::Own, code: new as *const (), sign: b"m", hooks: None } },
                $(Member { what: concat!($what, "|", $name), is: What::Code { verb: Verb::Own, code: $crate::own_container!(@of $f $a) as *const (), sign: &[<$r as Pass>::SIGN, b'm' $(, <$t as Pass>::SIGN)*], hooks: None } }),*
            ];
            #[used] #[link_section = ".rmp$m"] static ENTRY: $crate::hook::Entry = $crate::hook::Entry::Own(MEMBERS);
        };
    };
    (items $what:expr, $e:ty) => { $crate::own_container!(@list $what, [$e], $crate::own::Items<$e>, [
        "len" len i32; "get" get $e, i32; "set" set (), i32, $e; "add" add (), $e; "insert" insert (), i32, $e; "remove" remove bool, $e; "remove_at" remove_at (), i32; "contains" contains bool, $e; "clear" clear (); "all" all i32, usize, i32;]); };
    (set $what:expr, $e:ty) => { $crate::own_container!(@list $what, [$e], $crate::own::Items<$e>, [
        "len" len i32; "add" add_new bool, $e; "remove" remove bool, $e; "contains" contains bool, $e; "clear" clear (); "all" all i32, usize, i32;]); };
    (dict $what:expr, $k:ty, $e:ty) => { $crate::own_container!(@list $what, [$k, $e], $crate::own::Pairs<$k, $e>, [
        "len" d_len i32; "has" d_has bool, $k; "get" d_get $e, $k; "set" d_set (), $k, $e; "remove" d_remove bool, $k; "clear" d_clear (); "all" d_all i32, usize, i32;]); };
}
impl<E: Pass + Clone + 'static> Items<E> { #[doc(hidden)] pub fn empty() -> Self { Items(RefCell::new(Vec::new())) } }
impl<K: Pass + Clone + 'static, E: Pass + Clone + 'static> Pairs<K, E> { #[doc(hidden)] pub fn empty() -> Self { Pairs(RefCell::new(Vec::new())) } }

// ---------------------------------------------------------------------------------------------- plain values as objects

/// A text or a number where .NET has `object`: the choices of a setting.
#[repr(C, u32)]
pub enum Value { Text(Var<Str>), Int(i32), Float(f32), Bool(bool), /** Vector3? */ At(crate::math::Vector3) }
static VALUE: Kind = Kind::new::<Value>("a value");
impl Value {
    pub fn text(s: Str) -> Managed { make(&VALUE, Value::Text(Var::holding(s))) }
    pub fn object(self) -> Managed { make(&VALUE, self) }
}
pub fn value(h: &Managed) -> Option<&Value> { if kind_of(h).is_some_and(|k| k.holds::<Value>()) { Some(body(h)) } else { None } }
/// The same value in .NET. None: there is nothing to translate.
pub(crate) fn outside(h: &Managed) -> Option<Managed> {
    if !is(h) { return None; }
    Some(match value(h) { Some(Value::Text(s)) => Managed::text(&s.get().to_string()), Some(Value::Int(i)) => Managed::int(*i), Some(Value::Float(f)) => Managed::float(*f), Some(Value::Bool(b)) => Managed::bool(*b),
        Some(Value::At(_)) => panic!("a place is only known in Rust"),
        None if kind_of(h).is_some_and(|k| k.holds::<Function>()) => body::<Function>(h).outside(),
        None => panic!("{} is only known in Rust", kind_of(h).map_or("", |k| &*k.name)) })
}
unsafe extern "C" fn outside_for(h: usize) -> usize {
    let h = core::mem::ManuallyDrop::new(Managed::from_raw(h));
    match guard(|| outside(&h)) { Ok(Some(o)) => core::mem::ManuallyDrop::new(o).raw(), Ok(None) => 0, Err(e) => { crate::log::error(&e); 0 } }
}
/// ToString(): .NET writes the numbers, with the comma or point of the language.
pub(crate) fn show(h: &Managed) -> String { match value(h) { Some(Value::Text(s)) => s.get().to_string(), Some(Value::At(v)) => format!("({:.2}, {:.2}, {:.2})", v.x, v.y, v.z), Some(_) => outside(h).map_or_else(String::new, |x| x.show()), None => kind_of(h).map_or("", |k| &*k.name).into() } }
pub(crate) fn is_a(h: &Managed, k: &Kind, kind: &str) -> bool {
    match value(h) { Some(v) => matches!((v, kind), (Value::Text(_), "string" | "System.String") | (Value::Int(_), "int" | "System.Int32") | (Value::Float(_), "float" | "System.Single") | (Value::Bool(_), "bool" | "System.Boolean")),
        None => if k.holds::<Function>() { let f: &Function = body(h); *f.kind == *kind || matches!((&*f.kind, kind), ("action", "System.Action") | ("System.Action", "action") | ("ask", "System.Func{bool}") | ("System.Func{bool}", "ask")) } else { *k.name == *kind } }
}

// ---------------------------------------------------------------------------------------------- System.Action, System.Func

/// A function handed over as a delegate: `host::action`, `host::func_bool` and `net_fn!` make these when The Other Roles is ours.
#[repr(C)]
pub struct Function { kind: Name, code: usize, ctx: usize, form: Form, /** The same as a delegate, made when .NET asks for it, null before */ net: Cell<usize> }
impl Drop for Function { fn drop(&mut self) { drop(Managed::from_raw(self.net.take())) } }
#[derive(Clone, Copy, PartialEq)]
#[repr(u32)]
pub(crate) enum Form { Action = 0, Ask = 1, Slots = 2 }
/// The few texts that name kinds of functions, kept once.
fn kept(kind: &str) -> Name {
    static ALL: MainCell<RefCell<Vec<&'static str>>> = MainCell::new(RefCell::new(Vec::new()));
    let mut all = ALL.borrow_mut();
    if let Some(k) = all.iter().find(|k| **k == kind) { return Name::new(k); }
    let k: &'static str = Box::leak(kind.to_string().into_boxed_str());
    all.push(k);
    Name::new(k)
}
static FUNCTION: Kind = Kind::new::<Function>("a function");
pub(crate) fn function(kind: &str, code: usize, ctx: usize, form: Form) -> Managed { make(&FUNCTION, Function { kind: kept(kind), code, ctx, form, net: Cell::new(0) }) }
/// `onClick?.Invoke()`: nothing for null.
pub fn call(f: &Managed) {
    if f.is_null() { return; }
    if !is(f) { return thunk!("call|System.Action|Invoke|" => (), f => &Managed); }
    let f: &Function = body(f);
    match f.form { Form::Slots => unsafe { let go: unsafe extern "C" fn(usize, Slots) = core::mem::transmute(f.code); go(f.ctx, Slots(core::ptr::NonNull::dangling().as_ptr())) }, _ => unsafe { let go: unsafe extern "C" fn(usize) = core::mem::transmute(f.code); go(f.ctx) } }
}
/// Func<bool>
pub fn ask(f: &Managed) -> bool {
    if !is(f) { return thunk!("call|System.Func{bool}|Invoke|" => bool, f => &Managed); }
    let g: &Function = body(f);
    match g.form { Form::Ask => unsafe { let go: unsafe extern "C" fn(usize) -> i32 = core::mem::transmute(g.code); go(g.ctx) != 0 }, _ => unsafe { let mut r = [0u32; 1]; g.slots()(g.ctx, Slots(r.as_mut_ptr())); r[0] as u8 != 0 } }
}
impl Function {
    pub fn kind(&self) -> &str { &self.kind }
    #[doc(hidden)] pub fn slots(&self) -> unsafe extern "C" fn(usize, Slots) { assert!(self.form == Form::Slots, "{}: called with arguments", self.kind); unsafe { core::mem::transmute(self.code) } }
    #[doc(hidden)] pub fn ctx(&self) -> usize { self.ctx }
    fn outside(&self) -> Managed {
        if self.net.get() == 0 { self.net.set(give_out(match self.form { Form::Slots => host::delegate_of_net(&self.kind, self.code, self.ctx), f => host::action_of_net(self.code, self.ctx, f == Form::Ask) })); }
        unsafe { lent::<Managed>(self.net.get()) }
    }
}
/// Calls a delegate, one of ours or one of .NET: `net_call!("System.Func{int,string}", &f => Str, 5 => i32)`.
#[macro_export]
macro_rules! net_call { ($kind:literal, $f:expr => $r:ty $(, $a:expr => $t:ty)* $(,)?) => {{
    let f: &$crate::host::Managed = $f;
    if $crate::own::is(f) {
        let g: &$crate::own::Function = $crate::own::body(f);
        let mut room = [0u32; 1 $(+ $crate::own::slots::<$t>())* + $crate::own::slots::<$r>()];
        #[allow(unused_unsafe)]
        unsafe {
            let first = $crate::host::Slots(room.as_mut_ptr());
            #[allow(unused_mut)] let mut at = first;
            $(at.put::<$t>($a);)*
            g.slots()(g.ctx(), first);
            at.next::<$r>()
        }
    } else { $crate::thunk!(concat!("call|", $kind, "|Invoke") => $r, f => &$crate::host::Managed $(, $a => $t)*) }
}}; }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::HostApi;

    /// What DLLs of different ages hand each other lies where it always did. More may only come at the end.
    #[cfg(target_pointer_width = "32")]
    #[test]
    fn nothing_moves() {
        use core::mem::{offset_of, size_of};
        assert_eq!([offset_of!(HostApi, version), offset_of!(HostApi, failed), offset_of!(HostApi, bind), offset_of!(HostApi, patch), offset_of!(HostApi, wrappers), offset_of!(HostApi, delegate), offset_of!(HostApi, own), offset_of!(HostApi, slot)], [0, 4, 44, 52, 76, 84, 88, 92]);
        assert_eq!([offset_of!(Table, find), offset_of!(Table, patch), offset_of!(Table, error), offset_of!(Table, outside), offset_of!(Table, statics), offset_of!(Table, forget), offset_of!(Table, size)], [0, 4, 8, 12, 16, 20, 24]);
        assert_eq!([offset_of!(Kind, name), offset_of!(Kind, id), offset_of!(Kind, free), offset_of!(Kind, len), offset_of!(Kind, each), offset_of!(Kind, sign), size_of::<Head>()], [0, 8, 12, 16, 20, 24, 8]);
    }

    /// As much of a host as the texts need: the error flag. Everything else ends the test.
    /// One test at a time: they share the flag.
    fn setup() -> std::sync::MutexGuard<'static, ()> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            extern "C" fn nobody() { panic!("the host was asked") }
            let words = size_of::<HostApi>() / 4;
            let api = Vec::leak(vec![nobody as *const () as usize; words]);
            api[1] = Box::leak(Box::new(0i32)) as *mut i32 as usize;
            unsafe extern "C" fn slot(name: Text) -> *const core::sync::atomic::AtomicUsize { crate::share::alone(name.get()) }
            api[core::mem::offset_of!(HostApi, slot) / 4] = slot as *const () as usize;
            api[core::mem::offset_of!(HostApi, own) / 4] = Box::leak(Box::new(0usize)) as *mut usize as usize;
            host::set(api.as_ptr() as *const HostApi);
            std::panic::set_hook(Box::new(|_| {}));
            switch_on();
        });
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub struct Thing(Managed);
    impl Clone for Thing { fn clone(&self) -> Self { Thing(self.0.clone()) } }
    impl Pass for Thing { const SIGN: u8 = b'm'; type Raw = usize; fn give(&self) -> usize { self.0.raw() } fn take(r: usize) -> Self { Thing(Managed::from_raw(r)) } }
    own_class! { struct ThingBody: Thing = "Own.Thing" { on: bool = true, size: f32 = 1.5, near: Thing = Thing(Managed::NULL), number: i32 = 7 } }
    own_statics! { mod Hall = "Own.Hall" { lit: bool = false, guest: Guest = Guest(crate::obj::Gc::empty(crate::obj::Obj::NULL)), key: Option<i32> = None, height: f32 = 2.5, first: Thing = Thing(Managed::NULL), all: Thing = Thing(Managed::NULL), id: u8 = 255 } }
    /// An object of the game with its handle: two words here, one for everybody else
    pub struct Guest(crate::obj::Gc<crate::obj::Obj>);
    impl Clone for Guest { fn clone(&self) -> Self { Guest(self.0.clone()) } }
    impl Pass for Guest { const SIGN: u8 = b'g'; type Raw = Ptr; fn give(&self) -> Ptr { self.0.get().0 } fn take(r: Ptr) -> Self { Guest(crate::obj::Gc::new(crate::obj::Obj(r))) } }
    own_container!(items "Own.List{Own.Thing}", Thing);
    own_container!(dict "Own.Map{byte,float}", u8, f32);
    own_fn! { fn grow = call "Own.Hall|grow|Own.Thing,float"; (what: Thing, by: f32) -> f32 {
        let t = ThingBody::of(&what);
        if by < 0.0 { panic!("it can not shrink"); }
        t.size.set(t.size.get() + by);
        t.size.get()
    } }
    own_fn! { fn area = get "Own.Thing|Area"; (this: Thing) -> f32 { let s = ThingBody::of(&this).size.get(); s * s } }
    fn refs(t: &Thing) -> usize { unsafe { head(t.0.raw()) }.count.get() }

    #[test]
    fn texts_lead_to_rust() {
        let _one = setup();
        assert_eq!(thunk!("sget|Own.Hall|height" => f32), 2.5);
        thunk!("sset|Own.Hall|lit" => (), true => bool);
        assert!(Hall::lit.get());
        assert_eq!(unsafe { *(crate::addr!("addr|Own.Hall|height") as *const f32) }, 2.5);
        let t = ThingBody { number: Var::new(3), ..Default::default() }.make();
        assert_eq!((thunk!("get|Own.Thing|number" => i32, &t.0 => &Managed), thunk!("get|Own.Thing|size" => f32, &t.0 => &Managed), thunk!("get|Own.Thing|Area" => f32, &t.0 => &Managed)), (3, 1.5, 2.25));
        // the same as a property
        assert_eq!(thunk!("call|Own.Thing|get_number|" => i32, &t.0 => &Managed), 3);
        thunk!("call|Own.Thing|set_number|int" => (), &t.0 => &Managed, 5 => i32);
        assert_eq!((ThingBody::of(&t).number.get(), thunk!("call|Own.Hall|get_id|" => u8)), (5, 255));
        thunk!("set|Own.Thing|size" => (), &t.0 => &Managed, 4.0 => f32);
        assert_eq!(ThingBody::of(&t).size.get(), 4.0);
        // a second thing in its field: one more handle, given back when it is replaced
        let near = ThingBody::default().make();
        thunk!("set|Own.Thing|near" => (), &t.0 => &Managed, &near.0 => &Managed);
        assert_eq!(refs(&near), 2);
        let again = thunk!("get|Own.Thing|near" => Managed, &t.0 => &Managed);
        assert!(again.same(&near.0) && refs(&near) == 3);
        drop(again);
        thunk!("set|Own.Thing|near" => (), &t.0 => &Managed, &Managed::NULL => &Managed);
        assert_eq!(refs(&near), 1);
        // the last handle takes what stands in the fields with it
        ThingBody::of(&t).near.set(near.clone());
        drop(t);
        assert_eq!(refs(&near), 1);
        // a wrong type and a missing member
        assert!(guard(|| thunk!("get|Own.Thing|number" => f32, &near.0 => &Managed)).unwrap_err().contains("asked for"));
        assert!(guard(|| thunk!("get|Own.Thing|number" => i32, &Managed::NULL => &Managed)).unwrap_err().contains("null reference"));
    }
    #[test]
    fn many_at_once() {
        let _one = setup();
        crate::statics! { struct Many { lit: i32 = "Own.Hall.id", guest: usize = "Own.Hall.guest", height: f32 = "Own.Hall.height", n: i32 = "Own.Hall.all#" } }
        crate::fields! { struct Few of "Own.Thing" { number: i32 = "number", on: i32 = "on", size: f32 = "size" } }
        let m = Many::read();
        assert_eq!((m.lit, m.guest, m.height, m.n), (255, 0, 2.5, 0));
        crate::statics! { struct Nullable { key: i32 = "Own.Hall.key", n: i32 = "Own.Hall.all#" } }
        let n = Nullable::read();
        assert_eq!((n.key, n.n), (i32::MIN, 0));
        Hall::key.set(Some(7));
        assert_eq!(Nullable::read().key, 7);
        Hall::key.set(None);
        let list = Thing(thunk!("own|Own.List{Own.Thing}|new" => Managed));
        for i in 0..40 { let t = ThingBody { number: Var::new(i), ..Default::default() }.make(); thunk!("own|Own.List{Own.Thing}|add" => (), &list.0 => &Managed, &t.0 => &Managed); assert_eq!(refs(&t), 2); }
        Hall::all.set(list.clone());
        assert_eq!(Many::read().n, 40);
        let third = thunk!("own|Own.List{Own.Thing}|get" => Managed, &list.0 => &Managed, 3 => i32);
        let f = Few::of(&third);
        assert_eq!((f.number, f.on, f.size), (3, 1, 1.5));
        #[repr(C)] #[derive(Clone, Copy)] struct Row { number: i32, area: f32, on: u32 }
        static ROWS: crate::host::Rows<Row> = crate::host::Rows::new("rows|Own.Hall|all|number,Area,on");
        let mut sum = 0;
        ROWS.each(|r| { assert!((r.area, r.on) == (2.25, 1)); sum += r.number; });
        assert_eq!(sum, 780);
        assert!(thunk!("own|Own.List{Own.Thing}|remove" => bool, &list.0 => &Managed, &third => &Managed));
        assert!(!thunk!("own|Own.List{Own.Thing}|contains" => bool, &list.0 => &Managed, &third => &Managed));
        assert_eq!(unsafe { head(third.raw()) }.count.get(), 1);
        assert!(guard(|| thunk!("own|Own.List{Own.Thing}|get" => Managed, &list.0 => &Managed, 39 => i32)).err().unwrap().contains("index 39 of 39"));
        let map = Thing(thunk!("own|Own.Map{byte,float}|new" => Managed));
        thunk!("own|Own.Map{byte,float}|set" => (), &map.0 => &Managed, 4 => u8, 0.5 => f32);
        thunk!("own|Own.Map{byte,float}|set" => (), &map.0 => &Managed, 4 => u8, 0.75 => f32);
        assert_eq!((thunk!("own|Own.Map{byte,float}|len" => i32, &map.0 => &Managed), thunk!("own|Own.Map{byte,float}|get" => f32, &map.0 => &Managed, 4 => u8)), (1, 0.75));
        Hall::all.set(Thing(Managed::NULL));
    }
    crate::patch_tor! { FIRST = "Own.Hall|grow", (what: Thing, by: f32) -> (result: f32); prefix @FIRST { by *= 2.0; if by > 50.0 { result = -1.0; return Skip; } Run } postfix { result += 100.0; } }
    crate::patch_tor! { LAST = "Own.Hall|grow|Own.Thing,float", (what: Thing, by: f32) -> (result: f32); prefix @LAST { by += 1.0; Run } finalizer |e| { if e.is_some() { result = 0.5; } true } }
    #[test]
    fn patches_go_around() {
        let _one = setup();
        let t = ThingBody::default().make();
        assert_eq!(grow(t.clone(), 1.0), 2.5);
        assert!(guard(|| grow(t.clone(), -1.0)).is_err());
        assert!(guard(|| thunk!("call|Own.Hall|grow" => f32, &t.0 => &Managed, -1.0 => f32)).unwrap_err().contains("it can not shrink"));
        assert!(FIRST.install() && LAST.install());
        assert_eq!(grow(t.clone(), 1.0), 105.5);                                                     // 2.5 + (1 * 2 + 1), then + 100
        assert_eq!(thunk!("call|Own.Hall|grow|Own.Thing,float" => f32, &t.0 => &Managed, 1.0 => f32), 108.5);
        assert_eq!(grow(t.clone(), 30.0), 99.0);                                                     // skipped, the postfix still runs
        assert_eq!(grow(t.clone(), -3.0), 0.5);                                                      // the error is swallowed
        assert_eq!((refs(&t), patched("Own.Hall|grow|Own.Thing,float").len()), (1, 4));
    }
    #[test]
    fn values() {
        let _one = setup();
        let (f, i) = (Value::Float(0.5).object(), Value::Int(4).object());
        assert_eq!((f.as_float(), f.as_int(), i.as_int(), i.as_text()), (Some(0.5), None, Some(4), None));
        assert!(f.is("float") && !f.is("string") && i.is("System.Int32") && Managed::NULL.as_float().is_none());
    }
    #[test]
    fn functions() {
        let _one = setup();
        use std::sync::atomic::AtomicUsize;
        static HITS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn hit(n: usize) { HITS.fetch_add(n, Relaxed); }
        extern "C" fn yes(n: usize) -> i32 { (n == 5) as i32 }
        let f = host::action(hit, 3);
        call(&f); call(&f.clone()); call(&Managed::NULL);
        assert_eq!(HITS.load(Relaxed), 6);
        assert!(ask(&host::func_bool(yes, 5)) && !ask(&host::func_bool(yes, 6)));
        let g = crate::net_fn!("System.Func{int,float,float}", |a: i32, b: f32| -> f32 { a as f32 * b });
        assert_eq!(crate::net_call!("System.Func{int,float,float}", &g => f32, 3 => i32, 1.5 => f32), 4.5);
        let h = crate::net_fn!("ask", | | -> bool { true });
        assert!(ask(&h));
        call(&crate::net_fn!("action", | | { HITS.fetch_add(10, Relaxed); }));
        assert_eq!(HITS.load(Relaxed), 16);
    }
}
