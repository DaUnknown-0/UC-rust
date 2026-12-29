//! Who sent a message. Never take a sender out of the payload: any client can write any number there.
use super::now;
use game::*;
use il2::prelude::*;

/// Client id of the owner of the object the message arrived on, -1 without a sender.
pub fn client_id(sender: PlayerControl) -> i32 { if sender.alive() { sender.OwnerId() } else { -1 } }
pub fn alive(sender: PlayerControl) -> bool { now::data(sender).is_some_and(|d| !d.IsDead() && !d.Disconnected()) }
pub fn is_host(sender: PlayerControl) -> bool { sender.alive() && now::client().is_some_and(|c| c.HostId() == sender.OwnerId()) }
/// Host side: the sender stands within reach of a point. `slack` covers what a player walks while the message travels (usually 2).
pub fn near(sender: PlayerControl, point: Vector2, reach: f32, slack: f32) -> bool { alive(sender) && (sender.GetTruePosition() - point).magnitude() <= reach + slack }
fn id(p: PlayerControl) -> String { if p.alive() { p.PlayerId().to_string() } else { "?".into() } }
/// Guard for messages only the host may send; logs what it refuses.
pub fn require_host(sender: PlayerControl, what: &str) -> bool {
    if is_host(sender) { return true; }
    warning!("[{}] host-only message '{what}' from non-host player {} (owner {}) - ignored.", super::rpc::tag(), id(sender), client_id(sender));
    false
}
/// Guard for messages of the owner of a role. The host is accepted too: his fallbacks act for the owner.
pub fn require_owner_or_host(sender: PlayerControl, owner: PlayerControl, what: &str) -> bool {
    if is_host(sender) || (owner.alive() && sender.alive() && owner.PlayerId() == sender.PlayerId()) { return true; }
    crate::rlog!("[{}] owner-only message '{what}' from player {} (owner is {}) - ignored.", super::rpc::tag(), id(sender), if owner.alive() { owner.PlayerId().to_string() } else { "none".into() });
    false
}
