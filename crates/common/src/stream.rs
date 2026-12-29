//! What only the local player may see or hear is announced to Unknown's Smokescreen, so the stream window leaves it out.
//! Without that mod every call here does nothing. Call `hide` once, right after creating the object.
use game::*;
use il2::host::{data, Managed};
use il2::prelude::*;

fn known(key: &str, kind: &str) -> Option<Managed> { let h = data(key); h.is(kind).then_some(h) }
/// The whole tree below `root`, also parts added later.
pub fn hide(root: GameObject) {
    if !root.alive() { return; }
    if let Some(f) = known("UnknownsSmokescreen.HideTree", "System.Action{UnityEngine.GameObject}") { let _ = guard(|| thunk!("call|System.Action{UnityEngine.GameObject}|Invoke" => (), &f => &Managed, root => GameObject)); }
}
pub fn hide_renderer(r: impl Is<Renderer>) {
    let r: Renderer = r.up();
    if !r.alive() { return; }
    if let Some(f) = known("UnknownsSmokescreen.HideRenderer", "System.Action{UnityEngine.Renderer}") { let _ = guard(|| thunk!("call|System.Action{UnityEngine.Renderer}|Invoke" => (), &f => &Managed, r => Renderer)); }
}
/// True: do not play a sound that only this player hears (it would give the role away).
pub fn mute_sound() -> bool { known("UnknownsSmokescreen.MutePrivateSounds", "ask").is_some_and(|f| guard(|| thunk!("call|ask|Invoke" => bool, &f => &Managed)).unwrap_or(false)) }
