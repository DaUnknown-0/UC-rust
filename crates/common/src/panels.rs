//! Panels of the lobby. While one is open, and half a second after it closed, the start button of the game does nothing: a
//! click on a panel's button must never start the round behind it.

use game::*;
use il2::prelude::*;

struct Panel { name: &'static str, close: fn() }
struct State { all: RefCell<Vec<Panel>>, open: RefCell<Vec<Gc<GameObject>>>, closed: Cell<f32>, off: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), open: RefCell::new(Vec::new()), closed: Cell::new(-10.0), off: Cell::new(false) });

/// A panel that gives way to others: `on_load! { panels::register("stats", close); }`. `close` does nothing when it is not open.
pub fn register(name: &'static str, close: fn()) { S.all.borrow_mut().push(Panel { name, close }) }
/// Closes all other registered panels. Call it where a panel opens.
pub fn close_others(name: &str) { let list: Vec<_> = S.all.borrow().iter().filter(|p| p.name != name).map(|p| p.close).collect(); for close in list { if let Err(e) = guard(close) { warning!("panel: {e}"); } } }
/// Call it with the root of a new panel.
pub fn track(root: GameObject) { if root.alive() { S.open.borrow_mut().push(Gc::new(root)); } }
/// Call it from every close.
pub fn closed() { S.closed.set(engine::unscaled_time()) }
fn own_blocking() -> bool {
    if engine::unscaled_time() - S.closed.get() < 0.5 { return true; }
    let mut o = S.open.borrow_mut();
    if !o.is_empty() { o.retain(|p| p.get().alive()); }
    !o.is_empty()
}
crate::listeners! { fn blocks() -> bool; }
il2::on_load! { blocks::add(own_blocking); }
/// Is a panel of any of our mods in the way? Each mod holds the start button for its own.
pub fn blocking() -> bool { blocks::tell().into_iter().any(|b| b) }
patch! { START_BUTTON = GameStartManager::M_Update, (this: GameStartManager);
    postfix @LOW {
        let block = own_blocking();
        if !block && !S.off.get() { return; }
        let Some(c) = this.live().and_then(|t| t.StartButton().live()).and_then(|b| b.get::<Collider2D>().live()) else { return };
        if c.enabled() == block { c.set_enabled(!block); }
        S.off.set(block);
    }
}
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager);
    prefix { if !own_blocking() { return Run; } info!("[LobbyPanelGuard] start ignored: a lobby panel is open."); Skip }
}
