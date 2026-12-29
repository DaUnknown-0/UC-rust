//! Patches on game methods, with the rules of HarmonyX. All patches of one method share a single native detour. Around the
//! game's own code lies, from the outside in: our prefixes, the prefixes of Harmony (The Other Roles and the other mods), our
//! prefixes of low priority, the method, our postfixes of high priority, Harmony's postfixes, our postfixes.
//! A prefix that skips the method skips only the method: every other prefix and postfix still runs, as in HarmonyX.
//!
//! Every mod is a DLL of its own. At the start each one puts its patches on a list they all share (`OFFERS`); then, for every method, the DLL
//! with the first patch makes the one detour and calls the handlers of all of them, in the order the mods loaded.
use crate::api::{self, MethodInfo, Ptr};
use crate::meta::Method;
use crate::mods::{self, Mod};
use crate::share::{self, Place};
use crate::{host, log, x86, MainCell};
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// What a prefix decides: let the method run, or skip it (Harmony: `return false`).
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Flow { Run = 0, Skip = 1 }
pub use Flow::{Run, Skip};

/// Harmony priorities, written as `prefix @FIRST { }`. Equal priorities run in the order of the source files.
pub mod prio {
    pub const MAX: i32 = i32::MAX;
    pub const FIRST: i32 = 800;
    pub const VERY_HIGH: i32 = 700;
    pub const HIGH: i32 = 600;
    pub const ABOVE: i32 = 500;
    pub const NORMAL: i32 = 400;
    pub const BELOW: i32 = 300;
    pub const LOW: i32 = 200;
    pub const VERY_LOW: i32 = 100;
    pub const NEAR_LAST: i32 = 50;
    pub const LAST: i32 = 0;
}

/// One handler of a method, made by `patch!`.
pub struct Patch {
    pub method: &'static Method,
    pub name: &'static str,
    pub code: Code,
    /// Declared arguments (with `this`) and whether a result was declared: compared with the game at start.
    pub args: u32,
    pub result: bool,
    pub when: Option<fn() -> bool>,
    pub pre: Option<(i32, Before)>,
    pub post: Option<(i32, After)>,
    pub chain: AtomicPtr<Chain>,
    pub count: Count,
}
/// The handlers get the arguments and the result as one `#[repr(C)]` row. Another DLL may call them.
pub type Before = unsafe extern "C" fn(Ptr) -> Flow;
pub type After = unsafe extern "C" fn(Ptr);
/// The two functions with the method's own signature: around everything, and directly around the game's code.
pub struct Code { pub outer: *const (), pub inner: *const () }
unsafe impl Sync for Code {}

/// Measured time and errors of one patch.
pub struct Count { pub cycles: AtomicU64, pub calls: AtomicU64, errors: AtomicU32, listed: AtomicBool }
/// While measuring: the counters inside of handlers (steps of a routine), as they show up.
pub static STEPS: std::sync::Mutex<Vec<(&'static str, &'static Count)>> = std::sync::Mutex::new(Vec::new());
impl Count {
    pub const fn new() -> Self { Self { cycles: AtomicU64::new(0), calls: AtomicU64::new(0), errors: AtomicU32::new(0), listed: AtomicBool::new(false) } }
    /// Runs one handler: errors are caught and logged (the first five, then every thousandth), `other` is the answer then.
    #[inline(always)]
    pub fn run<R>(&self, name: &str, other: R, f: impl FnOnce() -> R) -> R {
        let t = if PROF.load(Relaxed) { OWN.enter() } else { 0 };
        let r = match guard(f) { Ok(r) => r, Err(e) => { self.failed(name, e); other } };
        if t != 0 { self.cycles.fetch_add(OWN.leave(t), Relaxed); self.calls.fetch_add(1, Relaxed); if !self.listed.load(Relaxed) { self.list(name); } }
        r
    }
    /// Only while measuring, where a few leaked bytes do not matter. Every counter that runs is a static.
    #[cold]
    #[inline(never)]
    fn list(&self, name: &str) {
        self.listed.store(true, Relaxed);
        STEPS.lock().unwrap().push((Box::leak(name.to_string().into_boxed_str()), unsafe { &*(self as *const Count) }));
    }
    #[cold]
    #[inline(never)]
    fn failed(&self, name: &str, e: String) { let n = self.errors.fetch_add(1, Relaxed); if n < 5 || n % 1000 == 0 { log::from(name, log::ERROR, &format!("{name}: {e}")); } }
}

/// The time in all handlers together, handlers inside handlers counted once.
/// Each DLL has its own sum, but only the outermost handler of all DLLs counts: their sums together are the time of all mods.
pub struct Own { depth: Place, pub count: Count }
pub static OWN: Own = Own { depth: Place::new("hook.depth/1"), count: Count::new() };
impl Own {
    fn enter(&self) -> u64 { self.depth.word().fetch_add(1, Relaxed); cycles() }
    fn leave(&self, t: u64) -> u64 { let d = cycles().wrapping_sub(t); if self.depth.word().fetch_sub(1, Relaxed) == 1 { self.count.cycles.fetch_add(d, Relaxed); self.count.calls.fetch_add(1, Relaxed); } d }
}
/// Measuring switch (RUSTMOD_PROF=1): counts the processor cycles spent in the mod's own part of every patch.
pub static PROF: AtomicBool = AtomicBool::new(false);

// C-unwind on both: a Rust panic passes through the C++ frame. Declared as "C" the compiler drops the catch around it.
extern "C-unwind" { fn il2_guard(body: unsafe extern "C-unwind" fn(Ptr), ctx: Ptr) -> Ptr; }

/// Runs `f` and turns a game exception or a Rust panic into an error text. The equivalent of try/catch in C#.
pub fn guard<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    struct Slot<F, R> { f: Option<F>, r: Option<R> }
    unsafe extern "C-unwind" fn run<F: FnOnce() -> R, R>(p: Ptr) { let s = &mut *(p as *mut Slot<F, R>); if let Some(f) = s.f.take() { s.r = Some(f()); } }
    let mut slot = Slot { f: Some(f), r: None };
    fn go<F: FnOnce() -> R, R>(s: &mut Slot<F, R>) -> Ptr { unsafe { il2_guard(run::<F, R>, s as *mut _ as Ptr) } }
    match catch_unwind(AssertUnwindSafe(|| go(&mut slot))) {
        Ok(e) if e.is_null() => slot.r.ok_or_else(|| "no result".to_string()),
        Ok(e) => Err(exception_text(e)),
        Err(p) => Err(p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into())),
    }
}
#[cold]
fn exception_text(e: Ptr) -> String {
    if e as usize == 1 { return "unknown game exception".into(); }
    let mut buf = [0u8; 1024];
    unsafe { api::format_exception(e, buf.as_mut_ptr(), buf.len() as i32) };
    let n = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

#[inline(always)]
pub fn cycles() -> u64 { unsafe { core::arch::x86::_rdtsc() } }

// ---------------------------------------------------------------------------------------------- one detour per method

/// One patch, as the other DLLs see it.
#[repr(C)]
struct Offer { info: *const MethodInfo, pre: Option<Before>, pre_prio: i32, post: Option<After>, post_prio: i32 }
unsafe impl Sync for Offer {}
static OFFERS: share::Chain<Offer> = share::Chain::new("hook.offers/1");
type Offered = &'static share::Knot<Offer>;

/// All patches of one method.
pub struct Chain {
    target: *const u8,
    info: *const MethodInfo,
    code: &'static Code,
    pre: Vec<Before>,
    late: Vec<Before>,
    early: Vec<After>,
    post: Vec<After>,
    /// The code below our detour: the game's method, or Harmony's wrapper around it.
    old: Cell<usize>,
    gate: Cell<*mut x86::Gate>,
    /// Where Harmony's wrapper keeps the address of the method it calls. Null without a wrapper.
    slot: Cell<*mut usize>,
    inner_old: Cell<usize>,
    inner_gate: Cell<*mut x86::Gate>,
    now: Cell<Call>,
}
#[derive(Clone, Copy)]
struct Call { frame: Ptr, skip: bool, reached: bool }
const IDLE: Call = Call { frame: core::ptr::null_mut(), skip: false, reached: false };
static SKIPPED: Place = Place::new("hook.skipped/1");
/// For a prefix of low priority, as its first question: somebody before it has already decided that the method does not run (Harmony: `__runOriginal`).
pub fn skipped() -> bool { SKIPPED.get() != 0 }
struct Back<'a>(&'a Cell<Call>, Call);
impl Drop for Back<'_> { fn drop(&mut self) { self.0.set(self.1) } }

impl Chain {
    #[inline(always)]
    pub fn old(&self) -> usize { self.old.get() }
    #[inline(always)]
    pub fn inner_old(&self) -> usize { self.inner_old.get() }
    #[inline(always)]
    unsafe fn before(list: &[Before], f: Ptr, mut run: bool) -> bool { for go in list { SKIPPED.set(!run as usize); run &= go(f) == Run; } run }
    #[inline(always)]
    unsafe fn after(list: &[After], f: Ptr) { for go in list { go(f) } }

    #[inline(always)]
    pub unsafe fn outer(&self, f: Ptr, call: impl FnOnce()) {
        let mut run = Self::before(&self.pre, f, true);
        if self.slot.get().is_null() {
            run = Self::before(&self.late, f, run);
            if run { call() }
            Self::after(&self.early, f);
        } else {
            let back = Back(&self.now, self.now.get());
            self.now.set(Call { frame: f, skip: !run, reached: false });
            call();
            let reached = self.now.get().reached;
            drop(back);
            if !reached { Self::before(&self.late, f, false); Self::after(&self.early, f); } // another mod's prefix skipped the method
        }
        Self::after(&self.post, f);
    }
    /// Called by Harmony's wrapper instead of the game's method. `result` copies the outer result into this call.
    #[inline(always)]
    pub unsafe fn inner(&self, f: Ptr, call: impl FnOnce(), result: impl FnOnce(Ptr)) {
        let now = self.now.get();
        let lost = now.frame.is_null(); // Harmony has just written over the outer detour: everything runs here until it is back
        self.now.set(Call { reached: !lost, ..now });
        if now.skip { result(now.frame); }
        let mut run = !now.skip && (!lost || Self::before(&self.pre, f, true));
        run = Self::before(&self.late, f, run);
        if run { let back = Back(&self.now, self.now.get()); self.now.set(IDLE); call(); drop(back); }
        Self::after(&self.early, f);
        if lost { Self::after(&self.post, f); }
    }

    unsafe fn place(&self) -> Result<(), String> {
        let gate = x86::gate(self.code.outer as usize, x86::goal(self.target))?;
        let before = self.old.get();
        x86::detour_with(self.target, gate as *const u8, |old| self.old.set(old as usize))?;
        // Whoever copied our first jump into a trampoline now passes straight on to the code below it.
        if !self.gate.get().is_null() { (*self.gate.get()).to = before; }
        self.gate.set(gate);
        Ok(())
    }
    unsafe fn renew(&self, wrappers: &[[usize; 2]]) {
        // A DLL that does not know the shared list (an older mod) may stand in front of us: as long as its line leads here, everything is in
        // place. Trading places instead would make the line longer each time.
        if !x86::passes(x86::goal(self.target), self.gate.get()) {
            if let Err(e) = self.place() { log::error(&format!("detour lost and not renewed: {e}")); }
        }
        if self.pre.is_empty() && self.late.is_empty() && self.early.is_empty() { return; }
        if self.slot.get().is_null() { if let Some(w) = wrappers.iter().find(|w| w[0] == self.info as usize) { self.slot.set(w[1] as *mut usize); } }
        let slot = self.slot.get();
        if !slot.is_null() && !x86::passes(*slot, self.inner_gate.get()) {
            match x86::gate(self.code.inner as usize, *slot) {
                Ok(gate) => {
                    let before = self.inner_old.replace(*slot);
                    *slot = gate as usize;
                    if let Some(g) = self.inner_gate.replace(gate).as_mut() { g.to = before; }
                }
                Err(e) => log::error(&format!("the inner call was not taken over: {e}")),
            }
        }
    }
}

struct Book { chains: Vec<&'static Chain>, epoch: i32, hold: bool }
static BOOK: MainCell<RefCell<Book>> = MainCell::new(RefCell::new(Book { chains: Vec::new(), epoch: -1, hold: false }));

/// The patches of this DLL that fit their methods, on the shared list.
static OFFERED: MainCell<RefCell<Vec<(Offered, &'static Patch)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Puts patches on the shared list and reports the ones that do not fit.
fn offer(patches: impl Iterator<Item = &'static Patch>) {
    for p in patches {
        match guard(|| p.method.get()).and_then(|m| fits(p, m).map(|_| m)) {
            Ok(info) => {
                let k = OFFERS.add(mods::plugin_of(p.name), Offer { info, pre: p.pre.map(|x| x.1), pre_prio: p.pre.map_or(0, |x| x.0), post: p.post.map(|x| x.1), post_prio: p.post.map_or(0, |x| x.0) });
                OFFERED.borrow_mut().push((k, p));
            }
            Err(e) => log::from(p.name, log::ERROR, &format!("patch {}: {e}", p.name)),
        }
    }
}
/// The detours for the methods whose first patch is one of ours, with the handlers of everybody.
fn install() {
    let mut groups: Vec<Vec<Offered>> = Vec::new();
    let mut at: std::collections::HashMap<*const (), usize> = Default::default();
    // the game uses one piece of code for several methods, so it goes by the code
    for o in OFFERS.sorted() { let i = *at.entry(unsafe { (*o.body.info).ptr } as *const ()).or_insert_with(|| { groups.push(Vec::new()); groups.len() - 1 }); groups[i].push(o); }
    let mine: std::collections::HashMap<*const share::Knot<Offer>, &'static Patch> = OFFERED.take().into_iter().map(|(k, p)| (k as *const _, p)).collect();
    for list in groups {
        let Some(&first) = mine.get(&(list[0] as *const _)) else { continue };
        fn pick<F: Copy>(list: &[Offered], f: impl Fn(&Offer) -> Option<(i32, F)>) -> Vec<F> { let mut v: Vec<_> = list.iter().filter_map(|k| f(&k.body)).collect(); v.sort_by_key(|x| core::cmp::Reverse(x.0)); v.into_iter().map(|x| x.1).collect() }
        let pre = |late: bool| pick(&list, |o| o.pre.map(|f| (o.pre_prio, f)).filter(|x| (x.0 < prio::NORMAL) == late));
        let post = |early: bool| pick(&list, |o| o.post.map(|f| (o.post_prio, f)).filter(|x| (x.0 > prio::NORMAL) == early));
        let info = list[0].body.info;
        let chain: &'static Chain = Box::leak(Box::new(Chain {
            target: unsafe { (*info).ptr as *const u8 }, info, code: &first.code, pre: pre(false), late: pre(true), early: post(true), post: post(false),
            old: Cell::new(0), gate: Cell::new(core::ptr::null_mut()), slot: Cell::new(core::ptr::null_mut()), inner_old: Cell::new(0), inner_gate: Cell::new(core::ptr::null_mut()), now: Cell::new(IDLE),
        }));
        first.chain.store(chain as *const _ as *mut _, Relaxed);
        match unsafe { chain.place() } {
            Ok(()) => BOOK.borrow_mut().chains.push(chain),
            Err(e) => log::from(first.name, log::ERROR, &format!("patch {} on {}: {e}", first.name, first.method.label())),
        }
    }
}
/// The declared signature against the game's: a forgotten result or argument would otherwise crash in the middle of a round.
fn fits(p: &Patch, m: *const MethodInfo) -> Result<(), String> {
    unsafe {
        let args = api::method_get_param_count(m) + api::method_is_instance(m) as u32;
        let result = api::type_get_type(api::method_get_return_type(m)) != 1;
        if args == p.args && result == p.result { return Ok(()); }
        Err(format!("{} takes {args} argument(s) with `this` and {} a result, the patch says {} and {}", p.method.label(), if result { "has" } else { "has not" }, p.args, p.result))
    }
}

/// Harmony builds wrappers late and writes over detours when it patches a method again: puts everything back in place. Cheap when nothing changed.
pub fn renew() {
    let Ok(mut book) = BOOK.try_borrow_mut() else { return };
    if book.hold { return; }
    let epoch = host::epoch();
    if epoch == book.epoch { return; }
    book.epoch = epoch;
    let wrappers = host::wrappers();
    for c in &book.chains { unsafe { c.renew(&wrappers) } }
}
/// (patched function, the code below our detour) of the i-th patched method.
pub fn detour(i: usize) -> Option<(usize, usize)> { BOOK.borrow().chains.get(i).map(|c| (c.target as usize, c.old())) }
/// The measuring tool puts its clocks outside of everything: no renewing from then on.
pub fn hold() { BOOK.borrow_mut().hold = true; }

/// One patch:
/// ```ignore
/// patch! { END = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool);
///     prefix { if frozen() { return Skip; } Run }
/// }
/// patch! { DONE = GameManager::M_CheckTaskCompletion, (this: GameManager) -> (result: bool);
///     when { enabled() }              // optional, asked once at start (Harmony: Prepare)
///     while { someone_has_it() }      // optional, asked at every call: a cheap test without which nothing below runs
///     state (was: bool);              // optional, Harmony's __state: Default::default() before the prefix
///     prefix @FIRST { was = result; result = false; Skip }
///     postfix @LAST { result = result && was; }
/// }
/// ```
/// It registers itself. Arguments and result can be assigned. `this` is absent for static methods, and every parameter of
/// the method and its result must be declared. `ref`/`out` parameters are pointers (`*mut T`).
#[macro_export]
macro_rules! patch {
    ($(#[$m:meta])* $v:vis $name:ident = $method:expr, ($($a:ident : $t:ty),* $(,)?) $(-> ($res:ident : $r:ty))? ;
        $(when $when:block)? $(while $while:block)? $(state ($st:ident : $stt:ty);)? $(prefix $(@$pp:ident)? $pre:block)? $(postfix $(@$qp:ident)? $post:block)?) => {
        $(#[$m])*
        #[allow(unused_mut, unused_variables, unused_assignments, unused_imports, clippy::too_many_arguments)]
        $v static $name: $crate::hook::Patch = {
            use $crate::{api::{MethodInfo, Ptr}, abi::Abi, hook::Flow::{self, Run, Skip}};
            #[repr(C)]
            struct Frame { $($a: <$t as Abi>::Raw,)* result_: <$crate::or_unit!($($r)?) as Abi>::Raw }
            unsafe extern "C-unwind" fn outer($($a: <$t as Abi>::Raw,)* method_info: *const MethodInfo) -> <$crate::or_unit!($($r)?) as Abi>::Raw {
                let mut f = Frame { $($a,)* result_: core::mem::zeroed() };
                let p = &raw mut f;
                let c = &*$name.chain.load(core::sync::atomic::Ordering::Relaxed);
                c.outer(p as Ptr, || {
                    let old: unsafe extern "C-unwind" fn($(<$t as Abi>::Raw,)* *const MethodInfo) -> <$crate::or_unit!($($r)?) as Abi>::Raw = core::mem::transmute(c.old());
                    (*p).result_ = old($((*p).$a,)* method_info);
                });
                (*p).result_
            }
            unsafe extern "C-unwind" fn inner($($a: <$t as Abi>::Raw,)* method_info: *const MethodInfo) -> <$crate::or_unit!($($r)?) as Abi>::Raw {
                let mut f = Frame { $($a,)* result_: core::mem::zeroed() };
                let p = &raw mut f;
                let c = &*$name.chain.load(core::sync::atomic::Ordering::Relaxed);
                c.inner(p as Ptr, || {
                    let old: unsafe extern "C-unwind" fn($(<$t as Abi>::Raw,)* *const MethodInfo) -> <$crate::or_unit!($($r)?) as Abi>::Raw = core::mem::transmute(c.inner_old());
                    (*p).result_ = old($((*p).$a,)* method_info);
                }, |from| (*p).result_ = (*(from as *const Frame)).result_);
                (*p).result_
            }
            $(static STATE: $crate::hook::States<$stt> = $crate::hook::States::new();)?
            #[inline(always)] fn awake() -> bool { $crate::part!(while $($while)?) }
            $crate::hook::Patch {
                method: $method, name: concat!(module_path!(), "::", stringify!($name)),
                code: $crate::hook::Code { outer: outer as *const (), inner: inner as *const () },
                args: 0 $(+ { let _ = stringify!($a); 1 })*, result: $crate::has!($($r)?),
                when: $crate::part!(when $($when)?),
                pre: $crate::part!(pre $name [$($a : $t),*] [$($res : $r)?] [$($st : $stt)?] $($(@$pp)? { if !awake() { return Run; } $pre })?),
                post: $crate::part!(post $name [$($a : $t),*] [$($res : $r)?] [$($st : $stt)?] $($(@$qp)? { if !awake() { return; } $post })?),
                chain: core::sync::atomic::AtomicPtr::new(core::ptr::null_mut()), count: $crate::hook::Count::new(),
            }
        };
        const _: () = { #[used] #[link_section = ".rmp$m"] static R: $crate::hook::Entry = $crate::hook::Entry::Game(&$name); };
    };
}
/// Pieces of `patch!`.
#[doc(hidden)]
#[macro_export]
macro_rules! part {
    (when) => { None };
    (when $b:block) => { Some({ fn when() -> bool { $b } when }) };
    (while) => { true };
    (while $b:block) => { $b };
    ($k:ident $name:ident [$($x:tt)*] [$($y:tt)*] [$($z:tt)*]) => { None };
    ($k:ident $name:ident [$($x:tt)*] [$($y:tt)*] [$($z:tt)*] $b:block) => { $crate::part!($k $name [$($x)*] [$($y)*] [$($z)*] @NORMAL $b) };
    (pre $name:ident [$($a:ident : $t:ty),*] [$($res:ident : $r:ty)?] [$($st:ident : $stt:ty)?] @$prio:ident $b:block) => {{
        unsafe extern "C" fn pre(p: Ptr) -> Flow {
            let f = &mut *(p as *mut Frame);
            $(let mut $a: $t = <$t as Abi>::from_raw(f.$a);)* $(let mut $res: $r = <$r as Abi>::from_raw(f.result_);)?
            $(let mut $st: $stt = Default::default();)?
            let go = $name.count.run($name.name, Run, || -> Flow { $b });
            $(f.$a = Abi::to_raw($a);)* $(f.result_ = Abi::to_raw($res);)? $(STATE.push($st);)?
            go
        }
        Some(($crate::hook::prio::$prio, pre as $crate::hook::Before))
    }};
    (post $name:ident [$($a:ident : $t:ty),*] [$($res:ident : $r:ty)?] [$($st:ident : $stt:ty)?] @$prio:ident $b:block) => {{
        unsafe extern "C" fn post(p: Ptr) {
            let f = &mut *(p as *mut Frame);
            $(let mut $a: $t = <$t as Abi>::from_raw(f.$a);)* $(let mut $res: $r = <$r as Abi>::from_raw(f.result_);)?
            $(let mut $st: $stt = STATE.pop();)?
            $name.count.run($name.name, (), || $b);
            $(f.$a = Abi::to_raw($a);)* $(f.result_ = Abi::to_raw($res);)?
        }
        Some(($crate::hook::prio::$prio, post as $crate::hook::After))
    }};
}
#[doc(hidden)]
#[macro_export]
macro_rules! has { () => { false }; ($t:ty) => { true }; }

/// What the prefix of a patch leaves for its postfix, one entry per running call.
pub struct States<T>(MainCell<RefCell<Vec<T>>>);
unsafe impl<T> Sync for States<T> {}
impl<T: Default + Clone> States<T> { pub fn peek(&self) -> T { self.0.borrow().last().cloned().unwrap_or_default() } }
impl<T: Default> States<T> {
    pub const fn new() -> Self { Self(MainCell::new(RefCell::new(Vec::new()))) }
    pub fn push(&self, v: T) { self.0.borrow_mut().push(v) }
    pub fn pop(&self) -> T { self.0.borrow_mut().pop().unwrap_or_default() }
}

// ---------------------------------------------------------------------------------------------- the list of all patches

/// Every `patch!`, `patch_tor!` and `own_..!` puts one of these into its own section of the DLL; the linker puts them side by side.
#[derive(Clone, Copy)]
#[repr(C, usize)]
pub enum Entry { None = 0, Game(&'static Patch), Net(&'static host::TorPatch), Frame(&'static crate::frame::FrameHook), Load(fn(), &'static str), Own(&'static [crate::own::Member]) }
#[used] #[link_section = ".rmp$a"] static FIRST_ENTRY: Entry = Entry::None;
#[used] #[link_section = ".rmp$z"] static LAST_ENTRY: Entry = Entry::None;
pub fn all() -> impl Iterator<Item = &'static Entry> {
    unsafe {
        // The compiler must not know that these are two single values, or it drops what lies between them.
        let (a, z) = std::hint::black_box((&raw const FIRST_ENTRY, &raw const LAST_ENTRY));
        core::slice::from_raw_parts(a, z.offset_from(a) as usize).iter().filter(|e| !matches!(e, Entry::None))
    }
}
/// What runs before `load()`: the parts of this mod, and with the first mod those that all share.
pub(crate) fn run_load(m: &Mod) {
    static FIRST: AtomicBool = AtomicBool::new(true);
    let first = FIRST.swap(false, Relaxed);
    for e in all() { if let Entry::Load(f, path) = e { if mods::belongs(path, m) || first && mods::shared(path) { if let Err(e) = guard(f) { log::from(path, log::ERROR, &format!("load: {e}")); } } } }
    LIST.borrow_mut().allow = if m.own == [""] { vec![""] } else { m.own.iter().copied().chain(SHARED).collect() };
}
/// The crates whose patches and frame hooks every mod may switch on.
const SHARED: [&str; 2] = ["common::", "season::"];
#[derive(Default)]
struct Wanted {
    /// The names the mod that is loading may switch on.
    allow: Vec<&'static str>,
    names: Vec<&'static str>, game: Vec<&'static Patch>, net: Vec<&'static host::TorPatch>,
}
static LIST: MainCell<RefCell<Wanted>> = MainCell::new(RefCell::new(Wanted { allow: Vec::new(), names: Vec::new(), game: Vec::new(), net: Vec::new() }));
/// Only patches and frame hooks whose name starts with one of these run ("ff_manager::"). For a mod that is switched off but
/// keeps a part alive, or needs little of what is shared. Call it before `install_all`.
pub fn only(names: &'static [&'static str]) { LIST.borrow_mut().allow = names.to_vec() }
/// The opposite: a part of the mod that is not needed this time. Call it before `install_all`.
pub fn without(name: &str) { LIST.borrow_mut().allow.retain(|p| !p.starts_with(name)) }
pub(crate) fn wanted(name: &str) -> bool { LIST.borrow().names.iter().any(|p| name.starts_with(p)) }
/// Switches on every patch of the mod that is loading. Those on .NET methods go in now, those on game methods when all mods are there: then
/// each method gets a single detour. Shared ones whose `when` says no are asked again by the next mod. Returns their number.
pub fn install_all() -> usize {
    let names = { let mut l = LIST.borrow_mut(); let a = std::mem::take(&mut l.allow); l.names.extend(&a); a };
    let mine = |name: &str| names.iter().any(|p| name.starts_with(p));
    let mut n = 0;
    host::batch(true);
    for e in all() {
        match e {
            Entry::Net(p) if mine(p.name) && !LIST.borrow().net.iter().any(|x| core::ptr::eq(*x, *p)) && asked(p.name, p.when) => if p.install() { LIST.borrow_mut().net.push(p); n += 1; },
            Entry::Game(p) if mine(p.name) && !LIST.borrow().game.iter().any(|x| core::ptr::eq(*x, *p)) && asked(p.name, p.when) => { LIST.borrow_mut().game.push(p); n += 1; }
            _ => {}
        }
    }
    crate::lap("patches chosen, .NET stubs");
    host::batch(false);
    crate::lap(".NET patches: Harmony");
    n
}
fn asked(name: &str, when: Option<fn() -> bool>) -> bool { when.is_none_or(|w| guard(w).unwrap_or_else(|e| { log::from(name, log::ERROR, &format!("{name}: {e}")); false })) }
/// Once every mod is loaded: what this DLL patches goes on the shared list, in the order of the source.
pub(crate) fn offer_all() {
    let l = std::mem::take(&mut LIST.borrow_mut().game);
    offer(all().filter_map(|e| if let Entry::Game(p) = e { l.iter().any(|x| core::ptr::eq(*x, *p)).then_some(*p) } else { None }));
    crate::lap("game patches offered");
}
/// Once every DLL has offered its patches: the detours.
pub(crate) fn place_all() { install(); crate::lap("game patches"); }

#[cfg(test)]
mod tests {
    use super::*;
    extern "C-unwind" { fn il2_test_throw(e: Ptr); }
    struct Count<'a>(&'a core::cell::Cell<u32>);
    impl Drop for Count<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1) } }
    #[test]
    fn game_exceptions_and_panics_are_caught() {
        std::panic::set_hook(Box::new(|_| {}));
        let dropped = core::cell::Cell::new(0);
        assert_eq!(guard(|| 5), Ok(5));
        let r = guard(|| { let _c = Count(&dropped); unsafe { il2_test_throw(core::ptr::null_mut()) }; 1 });
        assert_eq!(r, Err("unknown game exception".into()));
        let r = guard(|| { let _c = Count(&dropped); if std::hint::black_box(true) { panic!("own {}", 3) } 1 });
        assert_eq!(r, Err("own 3".into()));
        // nested: the inner guard handles it, the outer sees nothing
        assert_eq!(guard(|| guard(|| unsafe { il2_test_throw(core::ptr::null_mut()) }).is_err()), Ok(true));
        assert_eq!(dropped.get(), 2);
    }
}
