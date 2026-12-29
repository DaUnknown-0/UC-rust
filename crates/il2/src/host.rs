//! The managed side: BepInEx (log, config, paths) and everything that lives in .NET, above all The Other Roles.
//! `TorRustHost.dll` hands over this table at start.
use crate::{own, thunk};
use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::Relaxed};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text { pub ptr: *const u8, pub len: i32 }
impl Text { /// Only while the caller still holds the text.
    pub unsafe fn get<'a>(self) -> &'a str { if self.len <= 0 { "" } else { core::str::from_utf8(core::slice::from_raw_parts(self.ptr, self.len as usize)).unwrap_or("") } } }
impl From<&str> for Text { fn from(s: &str) -> Self { Text { ptr: s.as_ptr(), len: s.len() as i32 } } }

#[repr(C)]
pub struct HostApi {
    pub version: u32,
    /// Set to 1 by a thunk whose managed side threw. Checked and cleared after every call.
    pub failed: *mut i32,
    pub log: unsafe extern "C" fn(u32, u32, *const u8, i32),
    pub last_error: unsafe extern "C" fn(*mut u8, i32) -> i32,
    pub path: unsafe extern "C" fn(i32, *mut u8, i32) -> i32,
    pub cfg_bind: unsafe extern "C" fn(u32, Text, Text, Text, Text, i32, Text) -> u32,
    pub cfg_get: unsafe extern "C" fn(u32, *mut u8, i32) -> i32,
    pub cfg_set: unsafe extern "C" fn(u32, Text),
    pub manager: unsafe extern "C" fn(u32, u32, i32, f32, f32, f32, Text, Text, Text),
    pub free: unsafe extern "C" fn(usize),
    pub clone: unsafe extern "C" fn(usize) -> usize,
    pub bind: unsafe extern "C" fn(Text) -> *const c_void,
    pub action: unsafe extern "C" fn(*const c_void, usize, i32) -> usize,
    pub patch: unsafe extern "C" fn(u32, Text, *const Handler, *const Handler, *const Handler) -> i32,
    pub same: unsafe extern "C" fn(usize, usize) -> i32,
    pub data_get: unsafe extern "C" fn(Text) -> usize,
    pub data_set: unsafe extern "C" fn(Text, usize),
    pub batch: unsafe extern "C" fn(i32),
    pub epoch: unsafe extern "C" fn() -> i32,
    pub wrappers: unsafe extern "C" fn(*mut [usize; 2], i32) -> i32,
    /// Counts up with every change of a setting, whoever made it.
    pub cfg_serial: *const i32,
    pub delegate: unsafe extern "C" fn(Text, usize, usize) -> usize,
    /// A place for all DLLs: where The Other Roles in Rust answers, null while there is only the original.
    pub own: *mut *const own::Table,
    /// Since version 2: the word with this name that all DLLs share, see `share.rs`.
    pub slot: unsafe extern "C" fn(Text) -> *const AtomicUsize,
    // Only ever add here, at the end, and count `HOST` up: a host may be newer than the mod, and a mod newer than the host says so.
}
/// The host this DLL needs at least.
pub const HOST: u32 = 2;

static API: AtomicPtr<HostApi> = AtomicPtr::new(core::ptr::null_mut());
static PLUGIN: AtomicU32 = AtomicU32::new(0);
pub(crate) fn set(api: *const HostApi) { API.store(api as *mut _, Relaxed); }
/// Is the host new enough for this DLL? Asked before anything else: an older table ends earlier.
pub(crate) unsafe fn fits(api: *const HostApi) -> Result<(), String> { let v = (*api).version; if v >= HOST { Ok(()) } else { Err(format!("TorRustHost.dll is too old for this mod (it is number {v}, {HOST} is needed). Update the Rust mods.")) } }
pub(crate) fn set_plugin(n: u32) { PLUGIN.store(n, Relaxed); }
#[inline]
pub fn api() -> Option<&'static HostApi> { unsafe { API.load(Relaxed).as_ref() } }
/// The mod that is loading right now, later the first one of this DLL.
pub fn plugin() -> u32 { PLUGIN.load(Relaxed) }
fn need() -> &'static HostApi { api().expect("host not connected") }

pub(crate) fn text(f: impl Fn(*mut u8, i32) -> i32) -> String {
    let mut buf = vec![0u8; 512];
    loop {
        let n = f(buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        if n <= buf.len() { buf.truncate(n); return String::from_utf8_lossy(&buf).into_owned(); }
        buf.resize(n, 0);
    }
}
#[derive(Clone, Copy)]
pub enum Dir { Config = 0, Plugins = 1, BepInEx = 2, Game = 3 }
pub fn path(d: Dir) -> std::path::PathBuf { text(|p, n| unsafe { (need().path)(d as i32, p, n) }).into() }

// ---------------------------------------------------------------------------------------------- config

/// A setting in the mod's own .cfg file: a real BepInEx entry, so the file format, the comments and the mod manager stay as they are.
pub struct Setting<T> { handle: u32, value: core::cell::RefCell<T>, seen: core::cell::Cell<i32> }
pub trait CfgValue: Clone + 'static {
    const KIND: i32;
    /// How the default is written in `cfg!`.
    type Const: Copy + 'static;
    fn of(c: Self::Const) -> Self;
    fn show(&self) -> String;
    fn read(s: &str) -> Option<Self>;
}
impl CfgValue for bool { const KIND: i32 = 0; type Const = bool; fn of(c: bool) -> bool { c } fn show(&self) -> String { if *self { "true".into() } else { "false".into() } } fn read(s: &str) -> Option<Self> { Some(s.trim().eq_ignore_ascii_case("true")) } }
impl CfgValue for i32 { const KIND: i32 = 1; type Const = i32; fn of(c: i32) -> i32 { c } fn show(&self) -> String { self.to_string() } fn read(s: &str) -> Option<Self> { s.trim().parse().ok() } }
impl CfgValue for f32 { const KIND: i32 = 2; type Const = f32; fn of(c: f32) -> f32 { c } fn show(&self) -> String { self.to_string() } fn read(s: &str) -> Option<Self> { s.trim().parse().ok() } }
impl CfgValue for String { const KIND: i32 = 3; type Const = &'static str; fn of(c: &'static str) -> String { c.into() } fn show(&self) -> String { self.clone() } fn read(s: &str) -> Option<Self> { Some(s.into()) } }
fn cfg_serial() -> i32 { unsafe { *need().cfg_serial } }
impl<T: CfgValue> Setting<T> {
    pub fn bind(section: &str, key: &str, default: T, about: &str) -> Self { Self::bind_range(section, key, default, about, "") }
    /// `range`: "0;100" (AcceptableValueRange), or empty.
    pub fn bind_range(section: &str, key: &str, default: T, about: &str, range: &str) -> Self { Self::bind_for(plugin(), section, key, default, about, range) }
    fn bind_for(plugin: u32, section: &str, key: &str, default: T, about: &str, range: &str) -> Self {
        let d = default.show();
        let make = |range: &str| unsafe {
            let handle = (need().cfg_bind)(plugin, section.into(), key.into(), d.as_str().into(), about.into(), T::KIND, range.into());
            let f = need().failed;
            if *f != 0 { *f = 0; None } else { Some(handle) }
        };
        // a wrong range must not cost the setting, nor be taken for the failure of the next call
        let handle = make(range).or_else(|| { crate::log::error(&format!("setting {section}/{key} (range \"{range}\"): {}", last_error())); make("") }).unwrap_or_else(|| panic!("setting {section}/{key}: {}", last_error()));
        let s = Setting { handle, value: core::cell::RefCell::new(default), seen: core::cell::Cell::new(0) };
        s.reload();
        s
    }
    pub fn handle(&self) -> u32 { self.handle }
    /// The value now, also after the mod manager or another mod changed it.
    #[inline]
    pub fn get(&self) -> T { if self.seen.get() != cfg_serial() { self.reload(); } self.value.borrow().clone() }
    #[cold]
    pub fn reload(&self) { self.seen.set(cfg_serial()); if let Some(v) = T::read(&text(|p, n| unsafe { (need().cfg_get)(self.handle, p, n) })) { *self.value.borrow_mut() = v; } }
    pub fn set(&self, v: T) { let s = v.show(); *self.value.borrow_mut() = v; unsafe { (need().cfg_set)(self.handle, s.as_str().into()) } }
}
unsafe impl<T> Sync for Setting<T> {}
unsafe impl<T> Send for Setting<T> {}

/// A setting as a static, made by `cfg!`. Bound when the mod loads.
pub struct Cfg<T: CfgValue> { pub module: &'static str, pub section: &'static str, pub key: &'static str, pub default: T::Const, pub about: &'static str, pub range: &'static str, pub cell: crate::MainCell<core::cell::OnceCell<Setting<T>>> }
impl<T: CfgValue> Cfg<T> {
    pub fn setting(&self) -> &Setting<T> { self.cell.get_or_init(|| Setting::bind_for(crate::mods::plugin_of(self.module), self.section, self.key, T::of(self.default), self.about, self.range)) }
    #[inline]
    pub fn get(&self) -> T { match self.cell.get() { Some(s) => s.get(), None => self.setting().get() } }
    pub fn set(&self, v: T) { self.setting().set(v) }
    pub fn handle(&self) -> u32 { self.setting().handle() }
}
/// ```ignore
/// cfg! { pub SHOW: bool = ("Status", "Show", true, "Show the line"); }
/// cfg! { VOLUME: i32 = ("Music", "Volume", 60, "Volume in percent") in "0;100"; }     // AcceptableValueRange
/// ```
/// `SHOW.get()`, `SHOW.set(v)`. Types: bool, i32, f32, String, KeyCode.
/// A section `"@treats|Trick or Treat"` lies in a file of its own next to the mod's: `<guid>.treats.cfg`.
#[macro_export]
macro_rules! cfg { ($($(#[$m:meta])* $v:vis $name:ident : $t:ty = ($section:expr, $key:expr, $default:expr, $about:expr $(,)?) $(in $range:expr)?;)*) => {$(
    $(#[$m])*
    $v static $name: $crate::host::Cfg<$t> = $crate::host::Cfg { module: module_path!(), section: $section, key: $key, default: $default, about: $about, range: $crate::text_or_empty!($($range)?), cell: $crate::MainCell::new(core::cell::OnceCell::new()) };
    $crate::on_load! { $name.setting(); }
)*}; }
#[doc(hidden)]
#[macro_export]
macro_rules! text_or_empty { () => { "" }; ($e:expr) => { $e }; }
/// Runs when the DLL is loaded, before `load()`, in no fixed order. For things that only have to exist.
#[macro_export]
macro_rules! on_load { ($($body:tt)*) => { const _: () = { fn start() { $($body)* } #[used] #[link_section = ".rmp$m"] static R: $crate::hook::Entry = $crate::hook::Entry::Load(start, module_path!()); }; } }

/// Entry in the mod manager of Forgotten Fixes.
pub fn register_in_manager(enabled: &Setting<bool>, running: bool, color: crate::math::Color, owner: &str, repo: &str, version: [i32; 4]) { register(enabled.handle(), running, color, owner, repo, version) }
/// A mod that cannot be switched off.
pub fn register_always_on(color: crate::math::Color, owner: &str, repo: &str, version: [i32; 4]) { register(0, true, color, owner, repo, version) }
fn register(enabled: u32, running: bool, color: crate::math::Color, owner: &str, repo: &str, version: [i32; 4]) {
    let version = version.map(|n| n.to_string()).join(".");
    unsafe { (need().manager)(plugin(), enabled, running as i32, color.r, color.g, color.b, owner.into(), repo.into(), version.as_str().into()) }
}

// ---------------------------------------------------------------------------------------------- managed objects

/// A .NET object held through a GCHandle, or an object of `own`. Clone makes a second handle.
pub struct Managed(usize);
impl Managed {
    pub fn is_null(&self) -> bool { self.0 == 0 }
    pub fn raw(&self) -> usize { self.0 }
    pub fn from_raw(h: usize) -> Self { Managed(h) }
    pub const NULL: Managed = Managed(0);
    /// ReferenceEquals: two handles may point at one object.
    pub fn same(&self, o: &Managed) -> bool { Self::same_raw(self.0, o.0) }
    pub(crate) fn same_raw(a: usize, b: usize) -> bool { a == b || (a != 0 && b != 0 && !own::is_own(a) && !own::is_own(b) && unsafe { (need().same)(a, b) != 0 }) }
}
impl Drop for Managed { fn drop(&mut self) { if self.0 != 0 { if own::is_own(self.0) { unsafe { own::release(self.0) } } else if let Some(h) = api() { unsafe { (h.free)(self.0) } } } } }
impl Clone for Managed { fn clone(&self) -> Self { if self.0 == 0 { Managed(0) } else if own::is_own(self.0) { unsafe { own::share(self.0) } Managed(self.0) } else { unsafe { Managed((need().clone)(self.0)) } } } }
unsafe impl Send for Managed {}
unsafe impl Sync for Managed {}

/// System.Action / Func<bool> made from a Rust function. `ctx` is handed back to it.
pub fn action(f: extern "C" fn(usize), ctx: usize) -> Managed { if own::active() { return own::function("action", f as *const () as usize, ctx, own::Form::Action); } action_of_net(f as *const () as usize, ctx, false) }
pub fn func_bool(f: extern "C" fn(usize) -> i32, ctx: usize) -> Managed { if own::active() { return own::function("ask", f as *const () as usize, ctx, own::Form::Ask); } action_of_net(f as *const () as usize, ctx, true) }
pub(crate) fn action_of_net(code: usize, ctx: usize, asks: bool) -> Managed { unsafe { Managed((need().action)(code as *const c_void, ctx, asks as i32)) } }

#[doc(hidden)]
pub fn delegate(kind: &str, code: unsafe extern "C" fn(usize, Slots), ctx: usize) -> Managed {
    if own::active() { return own::function(kind, code as *const () as usize, ctx, own::Form::Slots); }
    delegate_of_net(kind, code as *const () as usize, ctx)
}
pub(crate) fn delegate_of_net(kind: &str, code: usize, ctx: usize) -> Managed {
    let h = Managed(unsafe { (need().delegate)(kind.into(), code, ctx) });
    if h.is_null() { panic!("delegate {kind}: {}", last_error()); }
    h
}
/// A .NET delegate made from a closure, for other mods and for The Other Roles:
/// `net_fn!("System.Func{int,string}", |id: i32| -> Str { Str::new("x") })`. It lives as long as the game.
#[macro_export]
macro_rules! net_fn { ($kind:expr, |$($a:ident : $t:ty),* $(,)?| $(-> $r:ty)? $body:block) => {{
    fn make<F: Fn($($t),*) -> $crate::or_unit!($($r)?) + 'static>(f: F) -> $crate::host::Managed {
        unsafe extern "C" fn go<F: Fn($($t),*) -> $crate::or_unit!($($r)?)>(f: usize, s: $crate::host::Slots) {
            #[allow(unused_mut)]
            #[allow(unused_mut, unused_variables)] let mut at = s;
            $(let $a: $t = at.next();)*
            match $crate::hook::guard(|| (*(f as *const F))($($a),*)) {
                Ok(_r) => { $(at.put::<$r>(_r);)? }
                Err(e) => { $crate::log::error(&format!("callback {}: {e}", $kind)); $((at.0 as *mut <$r as $crate::host::Pass>::Raw).write_unaligned(core::mem::zeroed());)? }
            }
        }
        $crate::host::delegate($kind, go::<F>, Box::into_raw(Box::new(f)) as usize)
    }
    make(move |$($a: $t),*| $(-> $r)? { $body })
}}; }

/// Plain values as .NET objects, for AppDomain data.
impl Managed {
    pub fn text(v: &str) -> Managed { thunk!("call|TorRust.Box|Text" => Managed, crate::obj::Str::new(v) => crate::obj::Str) }
    pub fn int(v: i32) -> Managed { thunk!("call|TorRust.Box|Int" => Managed, v => i32) }
    pub fn float(v: f32) -> Managed { thunk!("call|TorRust.Box|Float" => Managed, v => f32) }
    pub fn bool(v: bool) -> Managed { thunk!("call|TorRust.Box|Bool" => Managed, v => bool) }
    /// The object as a string, None when it is something else.
    pub fn as_text(&self) -> Option<String> { if self.0 == 0 { return None; } if let Some(v) = own::value(self) { return match v { own::Value::Text(s) => Some(s.get().to_string()), _ => None }; } let s = thunk!("call|TorRust.Box|AsText" => crate::obj::Str, self => &Managed); if crate::obj::Ref::is_null(s) { None } else { Some(s.to_string()) } }
    /// ToString()
    pub fn show(&self) -> String { if self.0 == 0 { String::new() } else if own::is(self) { own::show(self) } else { thunk!("call|TorRust.Box|Show" => crate::obj::Str, self => &Managed).to_string() } }
    pub fn as_int(&self) -> Option<i32> { if self.0 == 0 { return None; } if let Some(v) = own::value(self) { return match v { own::Value::Int(i) => Some(*i), own::Value::Bool(b) => Some(*b as i32), _ => None }; } let v = thunk!("call|TorRust.Box|AsInt" => i32, self => &Managed, i32::MIN => i32); if v == i32::MIN { None } else { Some(v) } }
    pub fn as_float(&self) -> Option<f32> { if self.0 == 0 { return None; } if let Some(v) = own::value(self) { return match v { own::Value::Float(f) => Some(*f), _ => None }; } let v = thunk!("call|TorRust.Box|AsFloat" => f32, self => &Managed, f32::MIN => f32); if v == f32::MIN { None } else { Some(v) } }
    pub fn as_bool(&self) -> bool { self.as_int() == Some(1) }
    /// `x is T`, with a type text as in `thunk!`: `h.is("System.Action{UnityEngine.GameObject}")`
    pub fn is(&self, kind: &str) -> bool { if let Some(k) = own::kind_of(self) { return own::is_a(self, k, kind); } self.0 != 0 && thunk!("call|TorRust.Box|Is" => bool, self => &Managed, crate::obj::Str::new(kind) => crate::obj::Str) }
}

/// Function made by the host for one managed member. See `managed!`.
/// `sign` says how the Rust side sees the result and the arguments (`Pass::SIGN`), the host refuses when .NET sees them differently.
pub struct Thunk { what: &'static str, sign: &'static [u8], cell: AtomicUsize }
impl Thunk {
    pub const fn new(what: &'static str) -> Self { Self::typed(what, &[]) }
    pub const fn typed(what: &'static str, sign: &'static [u8]) -> Self { Self { what, sign, cell: AtomicUsize::new(0) } }
    #[inline(always)]
    pub fn get(&self) -> usize { let p = self.cell.load(Relaxed); if p != 0 { p } else { self.find() } }
    #[cold]
    #[inline(never)]
    fn find(&self) -> usize {
        if own::active() { match own::find(self.what, self.sign) { Ok(0) => {} Ok(p) => { self.cell.store(p, Relaxed); return p; } Err(e) => panic!("managed member not found: {} ({e})", self.what) } }
        let what = if self.sign.is_empty() { self.what.to_string() } else { format!("{}\n{}", self.what, String::from_utf8_lossy(self.sign)) };
        let p = unsafe { (need().bind)(what.as_str().into()) } as usize;
        if p == 0 { panic!("managed member not found: {} ({})", self.what, last_error()); }
        self.cell.store(p, Relaxed);
        p
    }
    #[inline(always)]
    pub fn check(&self) { unsafe { let f = need().failed; if *f != 0 { *f = 0; self.threw() } } }
    #[cold]
    #[inline(never)]
    fn threw(&self) -> ! { panic!("{}: {}", self.what, last_error()) }
}
pub fn last_error() -> String { if let Some(e) = own::error() { return e; } text(|p, n| unsafe { (need().last_error)(p, n) }) }

/// Values that go into and come out of managed members.
pub trait Pass {
    type Raw: Copy;
    /// v nothing, i number of up to 4 bytes, f float, 8 number of 8 bytes, 2 3 4 struct of so many floats, s string, g object of the game,
    /// m .NET object as a handle, ? not known. Taking a game object for a handle destroys the .NET heap, hence the check in `Thunk`.
    const SIGN: u8;
    /// false for `&T`: those go in only. A handler that declares one as its parameter does not compile.
    const TAKEN: bool = true;
    fn give(&self) -> Self::Raw; fn take(r: Self::Raw) -> Self;
}
macro_rules! pass { ($($s:literal: $($t:ty),*;)*) => { $($(impl Pass for $t { const SIGN: u8 = $s; type Raw = <$t as crate::abi::Abi>::Raw; #[inline(always)] fn give(&self) -> Self::Raw { crate::abi::Abi::to_raw(*self) } #[inline(always)] fn take(r: Self::Raw) -> Self { crate::abi::Abi::from_raw(r) } })*)* } }
pass! {
    b'v': (); b'i': bool, u8, i8, u16, i16, i32, u32; b'f': f32; b'8': f64, i64, u64; b'g': crate::obj::Obj; b's': crate::obj::Str;
    b'2': crate::math::Vector2; b'3': crate::math::Vector3; b'4': crate::math::Vector4, crate::math::Color, crate::math::Quaternion, crate::math::Rect;
}
/// Four bytes, travels like a number.
impl Pass for crate::math::Color32 { const SIGN: u8 = b'i'; type Raw = u32; #[inline(always)] fn give(&self) -> u32 { unsafe { core::mem::transmute(*self) } } #[inline(always)] fn take(r: u32) -> Self { unsafe { core::mem::transmute(r) } } }
impl Pass for usize { const SIGN: u8 = b'?'; type Raw = usize; #[inline(always)] fn give(&self) -> usize { *self } #[inline(always)] fn take(r: usize) -> Self { r } }
impl<T: Copy> Pass for crate::obj::Arr<T> { const SIGN: u8 = b'g'; type Raw = crate::api::Ptr; #[inline(always)] fn give(&self) -> crate::api::Ptr { self.0 } #[inline(always)] fn take(r: crate::api::Ptr) -> Self { unsafe { core::mem::transmute(r) } } }
impl<T> Pass for crate::obj::List<T> { const SIGN: u8 = b'g'; type Raw = crate::api::Ptr; #[inline(always)] fn give(&self) -> crate::api::Ptr { self.0 } #[inline(always)] fn take(r: crate::api::Ptr) -> Self { unsafe { core::mem::transmute(r) } } }
impl Pass for Managed { const SIGN: u8 = b'm'; type Raw = usize; #[inline(always)] fn give(&self) -> usize { self.0 } #[inline(always)] fn take(r: usize) -> Self { Managed(r) } }
impl Pass for &Managed { const TAKEN: bool = false; const SIGN: u8 = b'm'; type Raw = usize; #[inline(always)] fn give(&self) -> usize { self.0 } #[inline(always)] fn take(_: usize) -> Self { unreachable!() } }
/// Nullable of a 4-byte number or enum (KeyCode?).
impl Pass for Option<i32> { const SIGN: u8 = b'i'; type Raw = i32; #[inline(always)] fn give(&self) -> i32 { self.unwrap_or(i32::MIN) } #[inline(always)] fn take(r: i32) -> Self { if r == i32::MIN { None } else { Some(r) } } }

/// Members of .NET types. The part before `|` says what to make:
/// `sget`/`sset` static field or property, `get`/`set` instance, `call` method (argument types after the name), `new` constructor.
/// ```ignore
/// managed! {
///     fn buttons() -> Managed = "sget|TheOtherRoles.Objects.CustomButton|buttons";
///     fn set_offset(button: &Managed, to: Vector3) = "set|TheOtherRoles.Objects.CustomButton|PositionOffset";
/// }
/// ```
#[macro_export]
macro_rules! managed {
    ($($(#[$m:meta])* $v:vis fn $name:ident($($a:ident : $t:ty),* $(,)?) $(-> $r:ty)? = $what:literal;)*) => {$(
        $(#[$m])*
        #[allow(clippy::too_many_arguments)]
        $v fn $name($($a: $t),*) $(-> $r)? {
            type R = $crate::or_unit!($($r)?);
            static T: $crate::host::Thunk = $crate::host::Thunk::typed($what, &[<R as $crate::host::Pass>::SIGN $(, <$t as $crate::host::Pass>::SIGN)*]);
            unsafe {
                let f: unsafe extern "C" fn($(<$t as $crate::host::Pass>::Raw),*) -> <R as $crate::host::Pass>::Raw = core::mem::transmute(T.get());
                let value = f($($crate::host::Pass::give(&$a)),*);
                T.check();
                <R as $crate::host::Pass>::take(value)
            }
        }
    )*};
}
/// One pass over a static .NET list: the host writes a row of 4-byte slots per item (numbers, structs of numbers, game objects).
/// One call for the whole list, where single thunks would cost one call per item and field.
/// `static ROWS: Rows<Row> = Rows::new("rows|Type|list|Field,Field")`, `Row` is `#[repr(C)]` with the same fields; bool and byte are u32.
pub struct Rows<R> { thunk: Thunk, row: core::marker::PhantomData<fn() -> R> }
impl<R: Copy> Rows<R> {
    pub const fn new(what: &'static str) -> Self { Self { thunk: Thunk::new(what), row: core::marker::PhantomData } }
    pub fn each(&self, f: impl FnMut(&R)) {
        const { assert!(core::mem::align_of::<R>() <= 4) }
        let mut small = [0u32; 1024];
        let mut big: Vec<u32>;
        let mut room = &mut small[..];
        let call: unsafe extern "C" fn(*mut u32, i32) -> i32 = unsafe { core::mem::transmute(self.thunk.get()) };
        let n = loop {
            let n = unsafe { call(room.as_mut_ptr(), (room.len() * 4 / core::mem::size_of::<R>()) as i32) };
            self.thunk.check();
            if n as usize * core::mem::size_of::<R>() <= room.len() * 4 { break n as usize; }
            big = vec![0; n as usize * core::mem::size_of::<R>() / 4];
            room = &mut big[..];
        };
        unsafe { core::slice::from_raw_parts(room.as_ptr() as *const R, n) }.iter().for_each(f)
    }
}
/// Many values of .NET in one call. `R` is `#[repr(C)]` with one field per member in the same order (bool, byte and enums as i32 or u32).
/// `Together::new("statics|Type.member,Type.member#")`: static fields, `#` for the Count of a container (0 for null).
/// `Together::new("fields|Type|member,member")`: fields of one object. Normally made by `statics!` and `fields!`.
pub struct Together<R> { thunk: Thunk, row: core::marker::PhantomData<fn() -> R> }
impl<R: Copy> Together<R> {
    pub const fn new(what: &'static str) -> Self { const { assert!(core::mem::align_of::<R>() <= 4) } Self { thunk: Thunk::new(what), row: core::marker::PhantomData } }
    #[inline]
    pub fn read(&self) -> R {
        let mut r = core::mem::MaybeUninit::<R>::zeroed();
        unsafe { let f: unsafe extern "C" fn(*mut R) = core::mem::transmute(self.thunk.get()); f(r.as_mut_ptr()); self.thunk.check(); r.assume_init() }
    }
    #[inline]
    pub fn of(&self, o: &Managed) -> R {
        let mut r = core::mem::MaybeUninit::<R>::zeroed();
        unsafe { let f: unsafe extern "C" fn(usize, *mut R) = core::mem::transmute(self.thunk.get()); f(o.raw(), r.as_mut_ptr()); self.thunk.check(); r.assume_init() }
    }
}
/// The struct and the question for `Together` from one list, so that they cannot differ.
/// ```ignore
/// statics! { pub struct Roles { sheriff: PlayerControl = "TheOtherRoles.Sheriff.sheriff", traps: i32 = "TheOtherRoles.Objects.Trap.traps#" } }
/// let r = Roles::read();
/// ```
#[macro_export]
macro_rules! statics { ($(#[$m:meta])* $v:vis struct $n:ident { $($f:ident : $t:ty = $what:literal),* $(,)? }) => {
    $(#[$m])* #[repr(C)] #[derive(Clone, Copy)] $v struct $n { $(pub $f: $t),* }
    impl $n { pub fn read() -> $n { static T: $crate::host::Together<$n> = $crate::host::Together::new(concat!("statics|", $crate::list!($($what),*))); T.read() } }
}; }
/// The same for the fields of one .NET object: `fields! { struct Row of "Type" { timer: f32 = "Timer" } }`, `Row::of(&handle)`.
#[macro_export]
macro_rules! fields { ($(#[$m:meta])* $v:vis struct $n:ident of $of:literal { $($f:ident : $t:ty = $what:literal),* $(,)? }) => {
    $(#[$m])* #[repr(C)] #[derive(Clone, Copy)] $v struct $n { $(pub $f: $t),* }
    impl $n { pub fn of(o: &$crate::host::Managed) -> $n { static T: $crate::host::Together<$n> = $crate::host::Together::new(concat!("fields|", $of, "|", $crate::list!($($what),*))); T.of(o) } }
}; }
#[doc(hidden)]
#[macro_export]
macro_rules! list { ($a:literal $(, $b:literal)*) => { concat!($a $(, ",", $b)*) }; }
/// Who patches a .NET method through Harmony: "owner:kind", kind is prefix, postfix, finalizer or transpiler.
pub fn patches(target: &str) -> Vec<String> { thunk!("call|TorRust.Box|Patches" => crate::obj::Str, crate::obj::Str::new(target) => crate::obj::Str).to_string().split('|').filter(|s| !s.is_empty()).map(String::from).collect() }
/// One member of a .NET type, as an expression: `thunk!("get|Type|field" => Result, value => Type, ...)`.
#[macro_export]
macro_rules! thunk {
    ($what:expr => $r:ty $(, $a:expr => $t:ty)* $(,)?) => {{
        static T: $crate::host::Thunk = $crate::host::Thunk::typed($what, &[<$r as $crate::host::Pass>::SIGN $(, <$t as $crate::host::Pass>::SIGN)*]);
        #[allow(unused_unsafe)]
        unsafe {
            let f: unsafe extern "C" fn($(<$t as $crate::host::Pass>::Raw),*) -> <$r as $crate::host::Pass>::Raw = core::mem::transmute(T.get());
            let value = f($(<$t as $crate::host::Pass>::give(&$a)),*);
            T.check();
            <$r as $crate::host::Pass>::take(value)
        }
    }};
}
/// Address of a static number, flag or plain struct of a .NET class: fixed for the whole run, so reading it is one load.
#[macro_export]
macro_rules! addr { ($what:expr) => {{ static T: $crate::host::Thunk = $crate::host::Thunk::new($what); T.get() as *mut u8 }}; }

/// References to game objects travel as pointers.
#[macro_export]
macro_rules! pass_ref { ($($t:ty),* $(,)?) => { $(impl $crate::host::Pass for $t { const SIGN: u8 = b'g'; type Raw = $crate::api::Ptr; #[inline(always)] fn give(&self) -> $crate::api::Ptr { self.0 } #[inline(always)] fn take(r: $crate::api::Ptr) -> Self { Self(r) } })* } }

// ---------------------------------------------------------------------------------------------- patches on managed methods

/// Arguments of a patched .NET method: 4-byte slots, `this` first, then the arguments, the result last.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Slots(pub *mut u32);
const fn slots<T>() -> usize { core::mem::size_of::<T>().div_ceil(4) }
impl Slots {
    #[inline(always)]
    pub unsafe fn next<T: Pass>(&mut self) -> T { const { assert!(T::TAKEN, "a parameter of a handler is the type itself, not a reference") }; let v = (self.0 as *const T::Raw).read_unaligned(); self.0 = self.0.add(slots::<T::Raw>()); T::take(v) }
    /// The next value, which stays in its place.
    #[inline(always)]
    pub unsafe fn lent<T: Pass + Clone>(&mut self) -> T { let v = (self.0 as *const T::Raw).read_unaligned(); self.0 = self.0.add(slots::<T::Raw>()); own::lent::<T>(v) }
    /// A finalizer's first two slots: the text of the exception.
    pub unsafe fn error<'a>(&self) -> Option<&'a str> {
        let (p, n) = (*self.0 as *const u8, *self.0.add(1) as usize);
        if p.is_null() { None } else { Some(core::str::from_utf8_unchecked(core::slice::from_raw_parts(p, n))) }
    }
    /// Writes the value back; a handle goes back to the host with it.
    #[inline(always)]
    pub unsafe fn put<T: Pass>(&mut self, v: T) { (self.0 as *mut T::Raw).write_unaligned(v.give()); self.0 = self.0.add(slots::<T::Raw>()); core::mem::forget(v); }
}
pub type Body = unsafe extern "C" fn(Slots) -> i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Handler { pub code: Body, pub priority: i32 }
/// A Harmony patch on a .NET method, made by `patch_tor!`. A game method can be named as well: that is the way to a finalizer
/// around The Other Roles' part of it, or to a place in between two Harmony patches.
pub struct TorPatch { pub name: &'static str, pub target: &'static str, pub when: Option<fn() -> bool>, pub pre: Option<Handler>, pub post: Option<Handler>, pub fin: Option<Handler>, pub count: crate::hook::Count }
impl TorPatch {
    pub fn install(&self) -> bool {
        if own::active() { match own::patch(crate::mods::plugin_of(self.name), self.target, self.pre, self.post, self.fin) {
            None => {} Some(Ok(())) => return true, Some(Err(e)) => { crate::log::from(self.name, crate::log::ERROR, &format!("patch {} on {}: {e}", self.name, self.target)); return false; }
        } }
        let p = |h: &Option<Handler>| h.as_ref().map_or(core::ptr::null(), |h| h as *const Handler);
        let ok = unsafe { (need().patch)(crate::mods::plugin_of(self.name), self.target.into(), p(&self.pre), p(&self.post), p(&self.fin)) } != 0;
        if !ok { crate::log::from(self.name, crate::log::ERROR, &format!("patch {} on {}: {}", self.name, self.target, last_error())); }
        ok
    }
}
/// Between true and false every patched .NET method is built once, after its last patch.
pub fn batch(open: bool) { unsafe { (need().batch)(open as i32) } }
/// Grows with every method Harmony builds.
pub fn epoch() -> i32 { unsafe { (need().epoch)() } }
/// For every game method with Harmony patches: its MethodInfo, and the place where the wrapper keeps the address of the game's code.
pub fn wrappers() -> Vec<[usize; 2]> {
    let mut v = vec![[0; 2]; 2048];
    loop {
        let n = unsafe { (need().wrappers)(v.as_mut_ptr(), v.len() as i32) } as usize;
        if n <= v.len() { v.truncate(n); return v; }
        v.resize(n, [0; 2]);
    }
}

/// A patch on a method of The Other Roles (or any .NET method), same shape as `patch!`:
/// ```ignore
/// patch_tor! { GUESS = Helpers::M_checkMurderAttempt, (killer: PlayerControl, target: PlayerControl, block: bool, bodies: bool) -> (result: MurderAttemptResult);
///     when { .. }  while { .. }  state (x: T);                        // optional, as in patch!
///     prefix @LAST { if shielded(target) { result = MurderAttemptResult::SuppressKill; return Skip; } Run }
///     postfix { ... }
///     finalizer |error| { if let Some(e) = error { warning!("{e}"); } true }   // true swallows the exception
/// }
/// ```
/// For instance methods the first argument is the object (`this: CustomButton`). All arguments can be assigned.
#[macro_export]
macro_rules! patch_tor {
    ($(#[$m:meta])* $v:vis $name:ident = $target:expr, ($($a:ident : $t:ty),* $(,)?) $(-> ($res:ident : $r:ty))? ;
        $(when $when:block)? $(while $while:block)? $(state ($st:ident : $stt:ty);)? $(prefix $(@$pp:ident)? $pre:block)? $(postfix $(@$qp:ident)? $post:block)? $(finalizer $(@$fp:ident)? |$e:ident| $fin:block)?) => {
        $(#[$m])*
        #[allow(unused_mut, unused_variables, unused_assignments, unused_imports)]
        $v static $name: $crate::host::TorPatch = {
            use $crate::{host::{Handler, Slots}, hook::Flow::{self, Run, Skip}};
            $(static STATE: $crate::hook::States<$stt> = $crate::hook::States::new();)?
            #[inline(always)] fn awake() -> bool { $crate::part!(while $($while)?) }
            $crate::host::TorPatch {
                name: concat!(module_path!(), "::", stringify!($name)), target: $target, when: $crate::part!(when $($when)?),
                pre: $crate::tor_part!(pre $name [$($a : $t),*] [$($res : $r)?] [$($st : $stt)?] $($(@$pp)? { if !awake() { return Run; } $pre })?),
                post: $crate::tor_part!(post $name [$($a : $t),*] [$($res : $r)?] [$($st : $stt)?] $($(@$qp)? { if !awake() { return; } $post })?),
                fin: $crate::tor_part!(fin $name [$($a : $t),*] [$($res : $r)?] [$($st : $stt)?] $($(@$fp)? |$e| { if !awake() { return false; } $fin })?),
                count: $crate::hook::Count::new(),
            }
        };
        const _: () = { #[used] #[link_section = ".rmp$m"] static R: $crate::hook::Entry = $crate::hook::Entry::Net(&$name); };
    };
}
#[doc(hidden)]
#[macro_export]
macro_rules! tor_part {
    ($k:ident $name:ident [$($x:tt)*] [$($y:tt)*] [$($z:tt)*]) => { None };
    (fin $name:ident [$($x:tt)*] [$($y:tt)*] [$($z:tt)*] |$e:ident| $b:block) => { $crate::tor_part!(fin $name [$($x)*] [$($y)*] [$($z)*] @NORMAL |$e| $b) };
    ($k:ident $name:ident [$($x:tt)*] [$($y:tt)*] [$($z:tt)*] $b:block) => { $crate::tor_part!($k $name [$($x)*] [$($y)*] [$($z)*] @NORMAL $b) };
    (pre $name:ident [$($a:ident : $t:ty),*] [$($res:ident : $r:ty)?] [$($st:ident : $stt:ty)?] @$prio:ident $body:block) => {{
        unsafe extern "C" fn pre(s: Slots) -> i32 {
            #[allow(unused_mut, unused_variables)] let mut at = s;
            $(let mut $a: $t = at.next();)* $(let mut $res: $r = at.next();)?
            $(let mut $st: $stt = Default::default();)?
            let go = $name.count.run($name.name, Run, || -> Flow { $body });
            #[allow(unused_mut, unused_variables)] let mut at = s;
            $(at.put($a);)* $(at.put($res);)? $(STATE.push($st);)?
            (go == Run) as i32
        }
        Some(Handler { code: pre, priority: $crate::hook::prio::$prio })
    }};
    (post $name:ident [$($a:ident : $t:ty),*] [$($res:ident : $r:ty)?] [$($st:ident : $stt:ty)?] @$prio:ident $body:block) => {{
        unsafe extern "C" fn post(s: Slots) -> i32 {
            #[allow(unused_mut, unused_variables)] let mut at = s;
            $(let mut $a: $t = at.next();)* $(let mut $res: $r = at.next();)?
            $(let mut $st: $stt = if $name.fin.is_some() { STATE.peek() } else { STATE.pop() };)?
            $name.count.run($name.name, (), || $body);
            #[allow(unused_mut, unused_variables)] let mut at = s;
            $(at.put($a);)* $(at.put($res);)?
            1
        }
        Some(Handler { code: post, priority: $crate::hook::prio::$prio })
    }};
    (fin $name:ident [$($a:ident : $t:ty),*] [$($res:ident : $r:ty)?] [$($st:ident : $stt:ty)?] @$prio:ident |$e:ident| $body:block) => {{
        unsafe extern "C" fn fin(s: Slots) -> i32 {
            let $e: Option<&str> = s.error();
            let first = Slots(s.0.add(2));
            let mut at = first;
            $(let mut $a: $t = at.next();)* $(let mut $res: $r = at.next();)?
            $(let mut $st: $stt = STATE.pop();)?
            let swallow: bool = $name.count.run($name.name, false, || $body);
            let mut at = first;
            $(at.put($a);)* $(at.put($res);)?
            swallow as i32
        }
        Some(Handler { code: fin, priority: $crate::hook::prio::$prio })
    }};
}

/// Values other mods share through the AppDomain (`AppDomain.CurrentDomain.GetData/SetData`).
pub fn data(key: &str) -> Managed { unsafe { Managed((need().data_get)(key.into())) } }
/// Other mods read these: a value of ours goes out as one of .NET.
pub fn set_data(key: &str, value: &Managed) { let out = own::outside(value); let value = out.as_ref().unwrap_or(value); unsafe { (need().data_set)(key.into(), value.0) } }
