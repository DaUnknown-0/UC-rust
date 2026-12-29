//! The player who stands next to him, with an outline: the target of a button.
//! ```ignore
//! static AIM: Aim = Aim::new(|| MIXER.mine_alive() && LEFT.get() > 0, COLOR);
//! // in create_options():  AIM.open();      then  AIM.get()
//! ```
//! Spared are those whom the shields of Forgotten Fixes protect as newcomers, and whoever `not` names.
use crate::prelude::*;
use tor::{List_PlayerControl, PlayerControlFixedUpdatePatch as Tor};

pub struct Aim { on: fn() -> bool, color: Color, crew_only: bool, not: fn(PlayerControl) -> bool, who: MainCell<Held<PlayerControl>> }
static ALL: MainCell<RefCell<Vec<&'static Aim>>> = MainCell::new(RefCell::new(Vec::new()));
impl Aim {
    pub const fn new(on: fn() -> bool, color: Color) -> Aim { Aim { on, color, crew_only: false, not: |_| false, who: MainCell::new(Held::new(PlayerControl::NULL)) } }
    pub const fn sparing(mut self, not: fn(PlayerControl) -> bool) -> Aim { self.not = not; self }
    /// Not at an Impostor.
    pub const fn at_crew(mut self) -> Aim { self.crew_only = true; self }
    /// Once, when the mod loads.
    pub fn open(&'static self) { ALL.borrow_mut().push(self) }
    pub fn get(&self) -> Option<PlayerControl> { self.who.get().live() }
    pub fn id(&self) -> Option<u8> { self.get().map(|p| p.PlayerId()) }
    pub fn clear(&self) { self.who.set(PlayerControl::NULL) }
}
// The Other Roles looks for its targets here, and takes the outlines of the last step away before.
patch! { LOOK = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { now::in_round() } postfix {
    if !now::me().is_some_and(|m| m.same(this)) { return; }
    let mut i = 0;
    loop {
        let Some(a) = ALL.borrow().get(i).copied() else { return };
        i += 1;
        a.clear();
        if now::meeting_or_exile() || !(a.on)() { continue; }
        let spared = List_PlayerControl::new();
        for p in now::players() { if p.alive() && (shields::newcomer(p.PlayerId()) || (a.not)(p)) { spared.add(&p); } }
        let t = Tor::setTarget(a.crew_only, false, &spared, PlayerControl::NULL);
        a.who.set(t);
        if t.alive() { Tor::setPlayerOutline(t, a.color); }
    }
} }
/// How far a kill reaches with the settings of this game.
pub fn kill_range() -> f32 {
    let (ranges, o) = (GameOptionsData::KillDistances(), GameOptionsManager::Instance().currentNormalGameOptions());
    if ranges.is_null() || o.is_null() { 2.0 } else { ranges.get(o.KillDistance().clamp(0, 2) as usize) }
}
/// The player next to him right now, without an outline: only for the moment of a question.
pub fn nearest(not: fn(PlayerControl) -> bool) -> Option<PlayerControl> {
    let spared = List_PlayerControl::new();
    for p in now::players() { if p.alive() && not(p) { spared.add(&p); } }
    Tor::setTarget(false, false, &spared, PlayerControl::NULL).live()
}
