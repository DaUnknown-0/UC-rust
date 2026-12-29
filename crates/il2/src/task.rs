//! Coroutines as async functions. `tick()` runs once per frame on the main thread; a task that waits costs one poll.
use core::cell::{Cell, RefCell};
use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::rc::Rc;

struct Main<T>(T);
unsafe impl<T> Sync for Main<T> {}
type Job = Pin<Box<dyn Future<Output = ()>>>;
struct Entry { job: Job, stop: Rc<Cell<bool>>, alive: Option<Box<dyn Fn() -> bool>> }
static LIST: Main<RefCell<Vec<Entry>>> = Main(RefCell::new(Vec::new()));
static NEW: Main<RefCell<Vec<Entry>>> = Main(RefCell::new(Vec::new()));
static NOW: Main<Cell<(f32, f32)>> = Main(Cell::new((0.0, 0.0)));

/// Stops the task when asked. Dropping it lets the task run on.
#[derive(Clone)]
pub struct Task(Rc<Cell<bool>>);
impl Task { pub fn stop(&self) { self.0.set(true) } pub fn stopped(&self) -> bool { self.0.get() } }

pub fn spawn(f: impl Future<Output = ()> + 'static) -> Task { add(f, None) }
/// Ends with its owner, like a coroutine started on a MonoBehaviour.
pub fn spawn_while(alive: impl Fn() -> bool + 'static, f: impl Future<Output = ()> + 'static) -> Task { add(f, Some(Box::new(alive))) }
fn add(f: impl Future<Output = ()> + 'static, alive: Option<Box<dyn Fn() -> bool>>) -> Task {
    let stop = Rc::new(Cell::new(false));
    NEW.0.borrow_mut().push(Entry { job: Box::pin(f), stop: stop.clone(), alive });
    Task(stop)
}

/// Has any task been started yet?
pub fn waiting() -> bool { !LIST.0.borrow().is_empty() || !NEW.0.borrow().is_empty() }

/// `time`: Time.time, `delta`: Time.deltaTime of this frame.
pub fn tick(time: f32, delta: f32) {
    NOW.0.set((time, delta));
    let mut list = LIST.0.borrow_mut();
    list.append(&mut NEW.0.borrow_mut());
    if list.is_empty() { return; }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    list.retain_mut(|e| {
        if e.stop.get() || e.alive.as_ref().is_some_and(|a| !a()) { e.stop.set(true); return false; }
        match crate::hook::guard(|| e.job.as_mut().poll(&mut cx)) {
            Ok(Poll::Pending) => true,
            Ok(Poll::Ready(())) => { e.stop.set(true); false }
            Err(err) => { crate::log::error(&format!("task: {err}")); e.stop.set(true); false }
        }
    });
}
fn raw() -> RawWaker {
    const V: RawWakerVTable = RawWakerVTable::new(|_| raw(), |_| {}, |_| {}, |_| {});
    RawWaker::new(core::ptr::null(), &V)
}
pub fn time() -> f32 { NOW.0.get().0 }
pub fn delta() -> f32 { NOW.0.get().1 }

/// `yield return null`
pub fn next_frame() -> impl Future<Output = ()> { let mut first = true; core::future::poll_fn(move |_| if core::mem::take(&mut first) { Poll::Pending } else { Poll::Ready(()) }) }
/// `yield return new WaitForSeconds(s)`
pub fn wait(seconds: f32) -> impl Future<Output = ()> { let mut end = f32::NAN; core::future::poll_fn(move |_| { if end.is_nan() { end = time() + seconds; return Poll::Pending; } if time() >= end { Poll::Ready(()) } else { Poll::Pending } }) }
/// `while (!ready()) yield return null`
pub fn until(mut ready: impl FnMut() -> bool) -> impl Future<Output = ()> { core::future::poll_fn(move |_| if ready() { Poll::Ready(()) } else { Poll::Pending }) }
/// Calls `f` with 0..1 every frame for `seconds`, like Effects.Lerp.
pub async fn lerp(seconds: f32, mut f: impl FnMut(f32)) { let mut t = 0.0; while t < seconds { f(t / seconds); next_frame().await; t += delta(); } f(1.0); }
