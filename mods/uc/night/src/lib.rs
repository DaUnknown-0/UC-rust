//! Unknown's Collection: the roles of the night. Each module is one role, with `create_options()`.
pub mod hunter;
pub mod necromancer;
pub mod pelican;
pub mod poltergeist;
pub mod stalker;
pub mod werewolf;

use uc_base::prelude::*;
fn may_kill(source: PlayerControl, target: PlayerControl) -> Option<bool> {
    if stalker::STALKER.is(source) { return Some(!source.same(target) && stalker::may_kill(target)); }
    if hunter::HUNTER.is(source) { return Some(hunter::may_kill(source, target)); }
    if pelican::PELICAN.is(source) { return Some(!source.same(target) && pelican::may_kill()); }
    None
}
common::for_others! { may_kill = may_kill; }
