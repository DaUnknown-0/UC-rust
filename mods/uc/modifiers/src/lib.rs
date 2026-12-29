//! Unknown's Collection: the modifiers, the scene of an exile, and what a host tool can set for single players.
pub mod player_tuning;
pub mod void;
pub mod sleepwalker;
pub mod gambler;
pub mod last_words;
pub mod sixth_sense;
pub mod colorblind;
pub mod giant;
pub mod muddy_boots;
pub mod reactor_music;

use game::PlayerControl;
use uc_base::prelude::role;

/// The choice of three modifiers who may have them.
pub(crate) const WHO: &[&str] = &["Crew Only", "Crew & Impostor", "Anyone"];
pub(crate) fn may_be(who: i32, p: PlayerControl) -> bool { who == 2 || role::main_of(p).is_none_or(|i| !i.isNeutral()) && (who == 1 || !role::is_impostor(p)) }
