//! A guest must not play by the values in his own config. Every option reads this computer's config when it is created, and the host only
//! sends the ones he has. So joining as a guest puts the options of this mod on their defaults (in memory only, nothing is written or
//! sent), and what the host sends overwrites them. Opening an own lobby or freeplay later reads the config again; a guest who becomes
//! host of the same lobby keeps what is there. (Forgotten Fixes has a gate of its own instead.)
use super::{now, opt};
use game::*;
use il2::prelude::*;

/// Mod and name in the log.
static MODS: MainCell<RefCell<Vec<(u32, &'static str)>>> = MainCell::new(RefCell::new(Vec::new()));
/// The game in which the options were put on their defaults. None: they are those of the config.
static GUEST: MainCell<Cell<Option<i32>>> = MainCell::new(Cell::new(None));
/// For the mod that is loading. Call it once the options are created, before the patches go in.
pub fn guard_them(tag: &'static str) { MODS.borrow_mut().push((il2::host::plugin(), tag)) }

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { !MODS.borrow().is_empty() } postfix @FIRST {
    let Some(c) = now::client() else { return };
    let before = GUEST.get();
    // the same online game again: the old host has left and this player took over, the options stay as they are
    let took_over = c.NetworkMode() == NetworkModes::OnlineGame && before == Some(c.GameId());
    if !now::am_host() { GUEST.set(Some(c.GameId())); } else if !took_over { GUEST.set(None); }
    let mods = MODS.borrow().clone();
    for (plugin, tag) in mods { if let Err(e) = guard(|| joined(&opt::of(plugin), tag, before.is_some() && !took_over)) { error!("[{tag}] options: {e}"); } }
} }
fn joined(own: &[&'static opt::Opt], tag: &str, was_guest: bool) {
    if own.is_empty() { return; }
    if !now::am_host() {
        for o in own { o.opt().set_selection(o.opt().defaultSelection()); }
        return info!("[{tag}] guest: {} option(s) on defaults until the host sends them.", own.len());
    }
    if was_guest {
        for o in own { if let Err(e) = guard(|| from_config(o)) { warning!("[{tag}] option not set: {e}"); } }
        info!("[{tag}] hosting again: options read from the config.");
    }
    let mut changed: Vec<(i32, i32)> = own.iter().filter(|o| o.opt().selection() != o.opt().defaultSelection()).map(|o| (o.id(), o.opt().selection())).collect();
    changed.sort();
    info!("[{tag}] host: own settings apply, not on default: {}", changed.iter().map(|(id, v)| format!("{id}={v}")).collect::<Vec<_>>().join(", "));
}
fn from_config(o: &opt::Opt) {
    let entry = o.opt().entry();
    if !entry.is("BepInEx.Configuration.ConfigEntry{int}") { return; }
    let v = thunk!("get|BepInEx.Configuration.ConfigEntry{int}|Value" => i32, &entry => &Managed);
    o.opt().set_selection(v.clamp(0, (o.opt().selections().len() as i32 - 1).max(0)));
}
