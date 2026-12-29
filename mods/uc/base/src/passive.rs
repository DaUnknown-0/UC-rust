//! Neutral roles that hurt nobody are no killers: the Snitch must not point at them.
use crate::prelude::*;
use tor::Helpers;

/// For the Hunter as well: exactly one list.
pub fn is_passive(p: PlayerControl) -> bool { role::any(|r| r.is(p) && (r.def.passive)()) }
patch_tor! { KILLER = Helpers::M_isKiller, (p: PlayerControl) -> (result: bool); while { role::any_active() } postfix { if result && !role::is_impostor(p) && is_passive(p) { result = false; } } }
