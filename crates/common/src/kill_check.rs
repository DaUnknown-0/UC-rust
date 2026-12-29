//! With The Other Roles in C# our patches on its kill check run through Harmony. The runtime may compile that method anew and then calls it without
//! the patches (tiered compilation). A canary shows whether they still run; if not, .NET sets the jump again. Every shield that hangs on the kill
//! check (unbroken armor, sweets, cookies, mistletoe, a blessing) asks this one guard. With The Other Roles in Rust nothing can be lost and
//! nothing here does anything.
//! ```ignore
//! if somebody_has_a_shield { kill_check::watch("the treats"); }          // as often as you like, it looks every ten seconds
//! kill_check::ensure("the candy shields (kill button)", false);          // right now, before it counts
//! if !kill_check::lost() { return; }                                     // the postfix has decided, the fallback has nothing to do
//! ```
use game::*;
use il2::prelude::*;
use il2::host;
use tor::Helpers;

struct State { calls: Cell<u32>, probe: Cell<f32>, retry: Cell<f32>, fails: Cell<u32>, heals: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { calls: Cell::new(0), probe: Cell::new(0.0), retry: Cell::new(0.0), fails: Cell::new(0), heals: Cell::new(0) });
fn hangs() -> bool { host::api().is_some() && !il2::own::active() }
patch_tor! { CANARY = Helpers::M_checkMuderAttempt, (); when { hangs() } postfix @FIRST { S.calls.set(S.calls.get().wrapping_add(1)); } }

/// The switch of Forgotten Fixes ("DetourWatchdog/GuardKillCheck").
pub fn allow(on: bool) { OFF.set(!on as usize); }
/// It counts for all our mods.
static OFF: il2::share::Place = il2::share::Place::new("killcheck.off/1");
/// Do the patches still run? None: the check itself failed, or there is no player yet.
fn alive() -> Option<bool> {
    if !hangs() { return Some(true); }
    let me = crate::now::me()?;
    let before = S.calls.get();
    // without a killer the check has nothing to decide and changes nothing
    let ok = guard(|| Helpers::checkMuderAttempt(PlayerControl::NULL, me, false, false, false, false)).is_ok();
    if S.calls.get() != before { Some(true) } else if ok { Some(false) } else { None }
}
/// The patches do not run at this moment: only then a fallback at the kill button has to decide itself.
pub fn lost() -> bool { alive() == Some(false) }
/// Looks every ten seconds, whoever asks.
pub fn watch(who: &str) -> bool {
    let t = engine::real_time();
    if t < S.probe.get() { return false; }
    S.probe.set(t + 10.0);
    ensure(who, false)
}
/// Heals the kill check when its patches are lost, with `always` also when that is unknown. True: it was set again.
pub fn ensure(who: &str, always: bool) -> bool {
    let t = engine::real_time();
    if OFF.get() != 0 || !hangs() || t < S.retry.get() { return false; }
    let before = alive();
    if before == Some(true) || before.is_none() && !always { return false; }
    let failed = || { S.fails.set(S.fails.get() + 1); S.retry.set(t + if S.fails.get() >= 5 { 60.0 } else { 2.0 }); };
    let old = match guard(|| thunk!("call|TorRust.Detours|Renew" => Str, Str::new(Helpers::M_checkMuderAttempt) => Str).to_string()) {
        Ok(s) => s,
        Err(e) => { failed(); warning!("[KillCheckGuard] refresh for {who} failed (attempt {}): {e}", S.fails.get()); return false; }
    };
    S.heals.set(S.heals.get() + 1);
    let after = alive();
    if after == Some(false) { failed(); } else { S.fails.set(0); }
    info!("[KillCheckGuard] detour on checkMuderAttempt was {}, set again for {who} (#{}), now {}; old detour: {old}",
        if before.is_some() { "dropped" } else { "unknown" }, S.heals.get(), match after { Some(true) => "alive", Some(false) => "still dropped", None => "unknown" });
    true
}
il2::on_test! {
    // killcheck: do the patches on the kill check of The Other Roles run?
    "killcheck" => |_| format!("hangs {} alive {:?} calls {} heals {}", hangs(), alive(), S.calls.get(), S.heals.get());
}
