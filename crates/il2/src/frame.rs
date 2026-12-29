//! Work that runs once per frame, whatever scene is shown: `every_frame!` (with the Update of all scripts) and `late_frame!`
//! (LateUpdate). It hangs in Unity's own player loop, so no game method and no component is needed for it.
use crate::api::{self, Ptr};
use crate::hook::{self, Count, Entry};
use crate::meta::{ClassRef, Icall};
use crate::obj::{Arr, Delegate, Gc, Ref};
use crate::{delegate, host, log, share, task, MainCell};
use core::cell::{Cell, OnceCell, RefCell};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// `turns`: how many frames lie between two calls (1, 2, 4, 8 or 16).
pub struct FrameHook { pub name: &'static str, pub late: bool, pub turns: usize, pub when: Option<fn() -> bool>, pub run: fn(), pub count: Count, pub awake: AtomicBool }
impl FrameHook {
    /// Something has begun that this hook looks after: it runs in every frame from now on, as long as it says `stay()`.
    pub fn wake(&'static self) { if self.turns > 1 && !self.awake.swap(true, Relaxed) { AWAKE.borrow_mut()[self.late as usize].push(self); } }
}
/// Hooks with turns that run in every frame at the moment.
static AWAKE: MainCell<RefCell<[Vec<&'static FrameHook>; 2]>> = MainCell::new(RefCell::new([Vec::new(), Vec::new()]));
static STAY: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Said by a hook with turns while it has something to do: its next call comes in the next frame.
pub fn stay() { STAY.set(true) }

/// ```ignore
/// every_frame! { TICK; when { enabled() }  { if HudManager::exists() { update() } } }   // `when` is optional, asked once at start
/// every_frame! { GLOW @4; while { ON.get() }  { glow() } }                              // `while` is optional, asked every time
/// every_frame! { TICK @8; { if window.is_none() { return; } stay(); window.keys() } }    // every eighth frame, unless it stays
/// ```
/// A look that nearly always finds nothing should have turns: touching its code and data costs a third of a microsecond.
#[macro_export]
macro_rules! every_frame { ($name:ident $(@ $n:literal)? ; $(when $when:block)? $(while $while:block)? $run:block) => { $crate::frame_hook!($name, false, [$($n)?], [$($when)?], [$($while)?], $run); } }
/// The same after all Updates (LateUpdate).
#[macro_export]
macro_rules! late_frame { ($name:ident $(@ $n:literal)? ; $(when $when:block)? $(while $while:block)? $run:block) => { $crate::frame_hook!($name, true, [$($n)?], [$($when)?], [$($while)?], $run); } }
#[doc(hidden)]
#[macro_export]
macro_rules! frame_hook {
    ($name:ident, $late:expr, [$($n:literal)?], [$($when:block)?], [$($while:block)?], $run:block) => {
        static $name: $crate::frame::FrameHook = $crate::frame::FrameHook {
            name: concat!(module_path!(), "::", stringify!($name)), late: $late, turns: { let n: usize = 1 $(* $n)?; assert!(matches!(n, 1 | 2 | 4 | 8 | 16)); n }, when: $crate::part!(when $($when)?),
            run: { #[allow(unused_imports)] use $crate::frame::stay; fn run() { if !$crate::part!(while $($while)?) { return; } $run } run }, count: $crate::hook::Count::new(), awake: core::sync::atomic::AtomicBool::new(false),
        };
        const _: () = { #[used] #[link_section = ".rmp$m"] static R: $crate::hook::Entry = $crate::hook::Entry::Frame(&$name); };
    };
}

static AT_END: MainCell<RefCell<Vec<Box<dyn FnOnce()>>>> = MainCell::new(RefCell::new(Vec::new()));
/// Once, when this frame is drawn and before it is shown (`WaitForEndOfFrame`): only then the picture on the screen can be read.
pub fn at_end(f: impl FnOnce() + 'static) { AT_END.borrow_mut().push(Box::new(f)) }
fn end() { if AT_END.borrow().is_empty() { return; } let l = AT_END.take(); for f in l { if let Err(e) = hook::guard(f) { log::error(&format!("end of frame: {e}")); } } }

const TURNS: usize = 16;
/// The hooks of one phase of the frame: the ones that always run, and who has his turn in which frame.
#[derive(Default)]
struct Plan { always: Vec<&'static FrameHook>, turns: [Vec<&'static FrameHook>; TURNS] }
impl Plan {
    fn add(&mut self, h: &'static FrameHook) {
        if h.turns == 1 { return self.always.push(h); }
        // The first turn goes to the frame with the fewest others
        let first = (0..h.turns).min_by_key(|t| self.turns[*t].len()).unwrap_or(0);
        for t in (first..TURNS).step_by(h.turns) { self.turns[t].push(h); }
    }
}
static PLAN: MainCell<OnceCell<[Plan; 2]>> = MainCell::new(OnceCell::new());
static TURN: MainCell<Cell<usize>> = MainCell::new(Cell::new(0));
static SECOND: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static TASKS: Count = Count::new();
/// Measured parts without a patch of their own. The first one is the total of the mod.
pub fn counts() -> &'static [(&'static str, &'static Count)] { static C: [(&str, &Count); 2] = [("*", &hook::OWN.count), ("tasks", &TASKS)]; &C }

static TIME: Icall = Icall::new("UnityEngine.Time::get_time\0");
static DELTA: Icall = Icall::new("UnityEngine.Time::get_deltaTime\0");
static REAL: Icall = Icall::new("UnityEngine.Time::get_realtimeSinceStartup\0");
/// Which part of the frame it is, and the three clocks of Unity, read once for all.
#[repr(C)]
struct Frame { phase: u32, time: f32, delta: f32, real: f32 }
const UPDATE: u32 = 0;
const LATE: u32 = 1;
const END: u32 = 2;
/// Every DLL puts its work on this list, the one that loaded first hangs in the player loop and calls them all.
type Runner = extern "C" fn(&Frame);
static RUNNERS: share::Chain<Runner> = share::Chain::new("frame.runners/1");
static ORDER: MainCell<OnceCell<Vec<Runner>>> = MainCell::new(OnceCell::new());
extern "C" fn ours(f: &Frame) { match f.phase { UPDATE => run(false, f), LATE => run(true, f), END => end(), _ => {} } }
fn all(phase: u32) {
    let clock = |i: &Icall| if phase == UPDATE { number(i) } else { 0.0 };
    let f = Frame { phase, time: clock(&TIME), delta: clock(&DELTA), real: clock(&REAL) };
    for r in ORDER.get_or_init(|| RUNNERS.sorted().iter().map(|k| k.body).collect()) { r(&f) }
}
fn number(f: &Icall) -> f32 { unsafe { core::mem::transmute::<usize, unsafe extern "C" fn() -> f32>(f.get())() } }

fn run(late: bool, frame: &Frame) {
    let plan = &PLAN.get_or_init(|| {
        let mut v = [Plan::default(), Plan::default()];
        for e in hook::all() { if let Entry::Frame(h) = e { if hook::wanted(h.name) && h.when.map_or(true, |w| hook::guard(w).unwrap_or(false)) { v[h.late as usize].add(h); } } }
        v
    })[late as usize];
    if !late {
        let now = frame.real;
        if (now - SECOND.get()).abs() >= 1.0 { SECOND.set(now); hook::renew(); }
        TASKS.run("tasks", (), || task::tick(frame.time, frame.delta));
        TURN.set(TURN.get().wrapping_add(1));
    }
    for h in &plan.always { go(h); }
    for h in &plan.turns[TURN.get() % TURNS] {
        if h.awake.load(Relaxed) { continue; }
        STAY.set(false);
        go(h);
        if STAY.get() { h.wake(); }
    }
    // The list may grow while they run; who came in this very frame is called at once
    let mut i = 0;
    loop {
        let Some(h) = AWAKE.borrow()[late as usize].get(i).copied() else { break };
        STAY.set(false);
        go(h);
        if STAY.get() { i += 1; } else { h.awake.store(false, Relaxed); AWAKE.borrow_mut()[late as usize].retain(|x| !core::ptr::eq(*x, h)); }
    }
}
fn go(h: &'static FrameHook) { h.count.run(h.name, (), h.run) }

#[repr(C)]
#[derive(Clone, Copy)]
struct Step { kind: Ptr, update: Ptr, function: usize, condition: usize, below: i32 }
static C_SYSTEM: ClassRef = ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine.LowLevel\0", "PlayerLoopSystem\0");
static C_UPDATE: ClassRef = ClassRef::nested(&C_SYSTEM, "UpdateFunction\0");
static C_STEP: ClassRef = ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine.LowLevel\0", "PlayerLoopSystemInternal\0");
static GET: Icall = Icall::new("UnityEngine.LowLevel.PlayerLoop::GetCurrentPlayerLoopInternal\0");
static SET: Icall = Icall::new("UnityEngine.LowLevel.PlayerLoop::SetPlayerLoopInternal\0");

fn name(kind: Ptr) -> String {
    if kind.is_null() { return String::new(); }
    // Il2CppReflectionType: the object header, then the Il2CppType*
    unsafe { core::ffi::CStr::from_ptr(api::class_get_name(api::class_from_type(*(kind as *const Ptr).add(2)))).to_string_lossy().into_owned() }
}

/// Called when all plugins are loaded.
pub(crate) fn offer() { RUNNERS.add(host::plugin(), ours); }
/// Called when every DLL is on the list: the first one hangs into the player loop.
pub(crate) fn start() {
    if RUNNERS.sorted().first().is_none_or(|k| k.body as usize != ours as *const () as usize) { return; }
    if let Err(e) = hook::guard(|| unsafe { insert() }) { log::error(&format!("player loop: {e}")); }
}
unsafe fn insert() {
    let get: unsafe extern "C-unwind" fn() -> Ptr = core::mem::transmute(GET.get());
    let set: unsafe extern "C-unwind" fn(Ptr) = core::mem::transmute(SET.get());
    let mut steps: Vec<Step> = Arr::<Step>::from_ptr(get()).slice().to_vec();
    // The entry is a tree written out in a row: every step is followed by the `below` steps under it. Step 0 is the root.
    for (step, f) in [("ScriptRunBehaviourUpdate", (|| all(UPDATE)) as fn()), ("ScriptRunBehaviourLateUpdate", || all(LATE)), ("PlayerSendFrameComplete", || all(END))] {
        let at = steps.iter().position(|s| name(s.kind) == step).expect("step not found") + 1;
        let d = delegate::action0(&C_UPDATE, f);
        keep(d);
        for i in 0..at { if i + steps[i].below as usize + 1 >= at && steps[i].below > 0 { steps[i].below += 1; } }
        steps.insert(at, Step { kind: C_SYSTEM.object(), update: d.0, function: 0, condition: 0, below: 0 });
    }
    let list = Arr::<Step>::from_ptr(api::array_new(C_STEP.get(), steps.len()));
    for (i, s) in steps.iter().enumerate() {
        list.put(i, Step { kind: core::ptr::null_mut(), update: core::ptr::null_mut(), ..*s });
        let at = list.slice().as_ptr().add(i) as *mut Step;
        api::gc_wbarrier_set_field(list.0, &raw mut (*at).kind, s.kind);
        api::gc_wbarrier_set_field(list.0, &raw mut (*at).update, s.update);
    }
    set(list.0);
}
fn keep(d: Delegate) { core::mem::forget(Gc::new(d)); }
