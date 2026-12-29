//! Sixth Sense (modifier): the edges of the screen throb when somebody near could kill right now. Every killer says so himself, because
//! only his own client knows the time on his button.
use uc_base::prelude::*;

pub static SIXTH_SENSE: Role = Role::new(Def {
    key: "sixth_sense", module: 223, color: EMBER, base: RoleId(234), candidate: crate::last_words::crew, on_set: |_, _| forget(), on_reset: forget,
    on_message: |what, r, sender| if what == READY {
        let (id, on) = (r.ReadByte(), r.ReadBoolean());
        if net::require_owner_or_host(sender, now::player(id).unwrap_or(PlayerControl::NULL), "SixthSense.Ready") { mark(id, on); }
    }, ..Def::MODIFIER
});
const EMBER: Color = Color::rgb(1.0, 0.52, 0.16);
const READY: u8 = 1;
static RANGE: Opt = Opt::new();
static JACKAL: Opt = Opt::new();
static GROWS: Opt = Opt::new();
/// `told`: what the others know about me.
struct State { ready: RefCell<BTreeSet<u8>>, told: Cell<Option<bool>>, next: Cell<f32>, shown: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { ready: RefCell::new(BTreeSet::new()), told: Cell::new(None), next: Cell::new(0.0), shown: Cell::new(0.0) });
static GLOW: fx::Vignette = fx::Vignette::new("SixthSense", EMBER);

pub fn create_options() {
    SIXTH_SENSE.options(1680, 5.0);
    RANGE.number(1682, Kind::Modifier, "Sixth Sense Range", 3.0, 1.0, 8.0, 0.5, SIXTH_SENSE.below());
    JACKAL.on_off(1683, Kind::Modifier, "Sixth Sense Detects Jackal And Sidekick", true, SIXTH_SENSE.below());
    GROWS.on_off(1684, Kind::Modifier, "Pulse Grows With Proximity", true, SIXTH_SENSE.below());
}
fn forget() { S.ready.borrow_mut().clear(); S.told.set(None); S.shown.set(0.0); GLOW.set(0.0); }
fn mark(id: u8, on: bool) { let mut r = S.ready.borrow_mut(); if on { r.insert(id); } else { r.remove(&id); } }

// ---- the killer: is my button ready?

/// None: I am nobody who kills with a button of his own.
fn can_kill() -> Option<bool> {
    let me = now::me().filter(|p| net::alive(*p))?;
    let cuffs = tor::TheOtherRoles_Deputy::handcuffedKnows();
    let cuffed = !cuffs.is_null() && cuffs.get(&me.PlayerId()).is_some_and(|t| t > 0.0);
    let ready = |b: tor::CustomButton| !b.is_null() && b.Timer() <= 0.0;
    if role::is_impostor(me) {
        if me.same(tor::TheOtherRoles_Janitor::janitor()) { return None; }
        if cuffed { return Some(false); }
        if me.same(tor::Vampire::vampire()) { return Some(ready(tor::HudManagerStartPatch::vampireKillButton()) && !tor::Vampire::bitten().alive()); }
        let godfather = tor::TheOtherRoles_Godfather::godfather();
        if me.same(tor::TheOtherRoles_Mafioso::mafioso()) && godfather.alive() && !now::dead(godfather) { return None; }
        return Some(me.killTimer() <= 0.0);
    }
    if !JACKAL.bool() { return None; }
    let button: fn() -> tor::CustomButton = if me.same(tor::Jackal::jackal()) { tor::HudManagerStartPatch::jackalKillButton } else if me.same(tor::Sidekick::sidekick()) && tor::Sidekick::canKill() { tor::HudManagerStartPatch::sidekickKillButton } else { return None };
    Some(!cuffed && ready(button()))
}
fn tell() {
    let now = can_kill();
    let send = match now { Some(on) => S.told.get() != Some(on), None => S.told.get() == Some(true) };
    S.told.set(now);
    if !send { return; }
    let (Some(me), on) = (now::me(), now == Some(true)) else { return };
    let id = me.PlayerId();
    SIXTH_SENSE.send(READY, |w| { w.Write_Byte(id); w.Write(on); });
    mark(id, on);
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SIXTH_SENSE.active() } postfix { forget(); } }

// ---- the carrier

/// 0 to 1: how strong it is felt.
fn felt() -> f32 {
    if !SIXTH_SENSE.mine_alive() || now::meeting_or_exile() || !ShipStatus::Instance().alive() { return 0.0; }
    let Some(me) = now::me() else { return 0.0 };
    let (at, range) = (me.GetTruePosition(), RANGE.num().max(0.5));
    let ids: Vec<u8> = S.ready.borrow().iter().copied().filter(|id| *id != me.PlayerId()).collect();
    ids.into_iter().filter_map(now::player).filter(|p| net::alive(*p)).map(|p| p.GetTruePosition().distance(at)).filter(|d| *d <= range).map(|d| strength(d, range, GROWS.bool())).fold(0.0, f32::max)
}
fn strength(d: f32, range: f32, grows: bool) -> f32 { if grows { (1.0 - d / range) * 0.75 + 0.25 } else { 1.0 } }
/// Two beats like a heart, 0.9 a second.
fn beat(time: f32) -> f32 {
    let t = (time * 0.9).fract();
    let at = |middle: f32, wide: f32| (-((t - middle) / wide).powi(2)).exp();
    at(0.10, 0.07).max(0.7 * at(0.32, 0.08))
}
every_frame! { TICK; while { SIXTH_SENSE.active() } {
    let t = engine::time();
    if t >= S.next.get() { S.next.set(t + 0.2); if !now::meeting_or_exile() { tell(); } }
    let (to, shown) = (felt(), S.shown.get());
    let shown = fx::towards(shown, to, engine::delta_time() * if to > shown { 2.5 } else { 1.5 });
    S.shown.set(shown);
    GLOW.set(if shown > 0.001 { shown * (0.16 + 0.30 * beat(t)) } else { 0.0 });
} }

il2::on_test! {
    // sense: who is ready, and what is felt here; sense <player> <0|1>: as if his client had said so
    "sense" => |a| { if let [id, on] = a { mark(id.parse().unwrap_or(NOBODY), *on == "1"); } format!("mine {} i can kill {:?} ready {:?} felt {:.2} shown {:.2}", SIXTH_SENSE.mine(), can_kill(), S.ready.borrow(), felt(), S.shown.get()) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearer_is_stronger() {
        assert_eq!((strength(0.0, 3.0, true), strength(3.0, 3.0, true), strength(2.0, 3.0, false)), (1.0, 0.25, 1.0));
        assert!(beat(0.1 / 0.9) > 0.99 && beat(0.7 / 0.9) < 0.01);
    }
}
