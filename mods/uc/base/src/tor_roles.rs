//! The roles of The Other Roles that can change hands: side, chance in the settings, and whether a new one can begin with it in the middle of a
//! round. Not those that need something from the start of it (Lawyer, Snitch, Spy, Deputy ...).
use crate::prelude::*;
use tor::{CustomOption, CustomOptionHolder as O, RoleInfo};

pub struct TorRole { pub id: RoleId, pub side: Side, rate: fn() -> CustomOption, pub in_pool: bool }
impl TorRole {
    pub fn rate(&self) -> i32 { let o = (self.rate)(); if o.is_null() { 0 } else { o.getSelection() } }
    pub fn name(&self) -> String { name_of(self.id) }
}
pub fn name_of(id: RoleId) -> String { RoleInfo::allRoleInfos().to_vec().into_iter().find(|i| !i.is_null() && i.roleId() == id).map_or_else(|| format!("{id:?}"), |i| i.name().to_string()) }
macro_rules! table { ($($side:ident $pool:literal: $($id:ident $rate:ident),*;)*) => { pub static ALL: &[TorRole] = &[$($(TorRole { id: RoleId::$id, side: Side::$side, rate: O::$rate, in_pool: $pool }),*),*]; }; }
table! {
    Crew true: Mayor mayorSpawnRate, Portalmaker portalmakerSpawnRate, Engineer engineerSpawnRate, Lighter lighterSpawnRate, Detective detectiveSpawnRate, TimeMaster timeMasterSpawnRate, Medic medicSpawnRate,
        Swapper swapperSpawnRate, Seer seerSpawnRate, Hacker hackerSpawnRate, Tracker trackerSpawnRate, Medium mediumSpawnRate, Trapper trapperSpawnRate, SecurityGuard securityGuardSpawnRate, Sheriff sheriffSpawnRate;
    Crew false: Snitch snitchSpawnRate, Spy spySpawnRate, Deputy deputySpawnRate, NiceGuesser guesserSpawnRate;
    Impostor true: Morphling morphlingSpawnRate, Camouflager camouflagerSpawnRate, Vampire vampireSpawnRate, Eraser eraserSpawnRate, Trickster tricksterSpawnRate, Cleaner cleanerSpawnRate, Warlock warlockSpawnRate,
        BountyHunter bountyHunterSpawnRate, Witch witchSpawnRate, Ninja ninjaSpawnRate, Bomber bomberSpawnRate, Yoyo yoyoSpawnRate;
    Impostor false: EvilGuesser guesserSpawnRate;
    Neutral true: Jester jesterSpawnRate, Arsonist arsonistSpawnRate, Vulture vultureSpawnRate, Thief thiefSpawnRate, Jackal jackalSpawnRate;
    Neutral false: Sidekick jackalSpawnRate, Lawyer lawyerSpawnRate, Prosecutor lawyerSpawnRate, Pursuer lawyerSpawnRate;
}
pub fn find(id: RoleId) -> Option<&'static TorRole> { ALL.iter().find(|r| r.id == id) }
