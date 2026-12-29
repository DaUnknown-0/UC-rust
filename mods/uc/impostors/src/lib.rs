//! Unknown's Collection: the Impostors who kill in a way of their own. Each module is one role, with `create_options()`.
pub mod illusionist;
pub mod maniac;
pub mod poisoner;
pub mod saboteur;
pub mod shade;
pub mod silencer;
pub mod tesla;

use tor::{CustomRPC, MurderAttemptResult, RPCProcedure};
use uc_base::prelude::*;

uc_base::provide! { forget_body = |player| { poisoner::forget_body(player); shade::forget_body(player); }; }

/// Host: this kill happens for everybody, without the jump of the killer.
pub(crate) fn murder(killer: u8, victim: u8) {
    rpc::send_raw(CustomRPC::UncheckedMurderPlayer.0 as u8, -1, |w| for b in [killer, victim, 0] { w.Write_Byte(b); });
    RPCProcedure::uncheckedMurderPlayer(killer, victim, 0);
}
/// What the shields say, as The Other Roles asks them. A kill goes through when the question itself fails.
pub(crate) fn attempt(killer: PlayerControl, victim: PlayerControl, when_dead: bool, ignore_medic: bool) -> MurderAttemptResult {
    guard(|| tor::Helpers::checkMuderAttempt(killer, victim, false, true, when_dead, ignore_medic)).unwrap_or_else(|e| { error!("[Kill] the check of the shields failed: {e}"); MurderAttemptResult::PerformKill })
}
pub(crate) fn living() -> usize { now::players().into_iter().filter(|p| net::alive(*p)).count() }
/// A line in his own chat, only for him.
pub(crate) fn say(text: &str) { if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, text, true); } }
pub(crate) fn distance(a: PlayerControl, b: PlayerControl) -> f32 { (a.GetTruePosition() - b.GetTruePosition()).magnitude() }
