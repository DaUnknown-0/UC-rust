//! The Paramedic (Crewmate): brings the victim of a fresh kill back when he reaches the body in time. The killer learns that somebody came
//! back, never who. He asks, the host looks at everything once more and tells all clients.
use uc_base::prelude::*;
use tor::{Helpers, Lovers};

pub static PARAMEDIC: Role = Role::new(Def { key: "paramedic", module: 225, color: COLOR, draft: 222, on_set: |_, _| S.left.set(USES.num().round() as i32), on_reset: reset, on_message: receive, ..Def::CREW });
const COLOR: Color = Color::rgb(1.0, 0.45, 0.30);
static WINDOW: Opt = Opt::new();
static USES: Opt = Opt::new();
static TELL_KILLER: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("paramedic_revive.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(b) = S.body.get().live() { ask(b.ParentId()); BUTTON.restart(); }, shown: || PARAMEDIC.mine_alive() && S.left.get() > 0,
    usable: || { look(); buttons::i_can_move() && S.body.get().alive() }, icon: Some(&ICON), at: Grid::lowerRowRight, key: KeyCode::F, text: "uc.ui.paramedic.button", cooldown: || 2.0, first: || 0.0, ..Spec::NONE
});
const ASK: u8 = 1;
const REVIVE: u8 = 2;
/// `kills`: victim, killer and time of every kill of the round.
struct State { left: Cell<i32>, kills: RefCell<BTreeMap<u8, (u8, f32)>>, body: Held<DeadBody>, look_at: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { left: Cell::new(0), kills: RefCell::new(BTreeMap::new()), body: Held::new(DeadBody::NULL), look_at: Cell::new(0.0) });

pub fn create_options() {
    PARAMEDIC.options(1740, 6.0);
    WINDOW.number(1742, Kind::Crewmate, "Revive Window After The Kill (s)", 10.0, 5.0, 30.0, 1.0, PARAMEDIC.below());
    USES.number(1743, Kind::Crewmate, "Paramedic Revives Per Game", 1.0, 1.0, 3.0, 1.0, PARAMEDIC.below());
    TELL_KILLER.on_off(1744, Kind::Crewmate, "The Killer Learns Someone Came Back", true, PARAMEDIC.below());
    BUTTON.open();
}
uc_base::provide! { revive_window = || if S.left.get() > 0 && PARAMEDIC.living().is_some() { WINDOW.num() } else { 0.0 }; }
fn reset() { S.left.set(0); S.kills.borrow_mut().clear(); S.body.set(DeadBody::NULL); }
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { PARAMEDIC.active() } postfix {
    if now::dead(target) { S.kills.borrow_mut().insert(target.PlayerId(), (if this.alive() { this.PlayerId() } else { NOBODY }, engine::time())); }
} }
fn age(victim: u8) -> f32 { S.kills.borrow().get(&victim).map_or(f32::MAX, |k| engine::time() - k.1) }

/// The nearest body he can still help, five times a second.
fn look() {
    let t = engine::time();
    if t < S.look_at.get() && t > S.look_at.get() - 1.0 { return; }
    S.look_at.set(t + 0.2);
    let me = now::me().filter(|p| net::alive(*p) && !now::meeting_or_exile() && S.left.get() > 0 && !S.kills.borrow().is_empty());
    let found = me.and_then(|me| {
        let (from, reach) = (me.GetTruePosition(), me.MaxReportDistance());
        places::bodies().into_iter().filter(|b| !b.Reported() && age(b.ParentId()) <= WINDOW.num()).map(|b| (from.distance(b.TruePosition()), b))
            .filter(|(far, b)| *far <= reach && places::free_line(from, b.TruePosition())).min_by(|a, b| a.0.total_cmp(&b.0))
    });
    S.body.set(found.map_or(DeadBody::NULL, |f| f.1));
}
fn ask(victim: u8) { if now::am_host() { decide(victim) } else { PARAMEDIC.send(ASK, |w| w.Write_Byte(victim)) } }
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let victim = r.ReadByte();
    match what {
        ASK => if now::am_host() && net::require_owner_or_host(sender, PARAMEDIC.holder().unwrap_or(PlayerControl::NULL), "Paramedic.Request") { decide(victim) },
        REVIVE => { let at = v2(r.ReadSingle(), r.ReadSingle()); if net::require_host(sender, "Paramedic.Revive") { came_back(victim, at); } }
        _ => {}
    }
}
/// Host. One second more than on the button, for the way of the message.
fn decide(victim: u8) {
    let body = places::body_of(victim);
    let dead = now::player(victim).and_then(now::data).is_some_and(|d| d.IsDead() && !d.Disconnected());
    let no = if PARAMEDIC.living().is_none() { "no living Paramedic" } else if S.left.get() <= 0 { "no revives left" } else if now::meeting_or_exile() { "meeting running" }
        else if !dead { "victim not dead" } else if body.is_none() { "no body" } else if age(victim) > WINDOW.num() + 1.0 { "too late" } else { "" };
    let Some(b) = body.filter(|_| no.is_empty()) else { return rlog!("[Paramedic] revive of player {victim} refused: {no}.") };
    let at = b.TruePosition();
    PARAMEDIC.send(REVIVE, |w| { w.Write_Byte(victim); w.Write_Single(at.x); w.Write_Single(at.y); });
    came_back(victim, at);
}
/// On every client, whatever its own meeting says: the host has decided. A Lover who died of grief comes back as well, that costs nothing.
fn came_back(victim: u8, at: Vector2) {
    let Some(p) = now::player(victim).filter(|p| now::dead(*p)) else { return };
    let killer = |of: u8| S.kills.borrow().get(&of).map(|k| k.0);
    let killed_by = killer(victim);
    let partner = partner(victim).filter(|l| killer(l.PlayerId()) == Some(l.PlayerId()));
    stand_up(p, at);
    S.left.set((S.left.get() - 1).max(0));
    if let Some((l, b)) = partner.filter(|l| now::dead(*l)).and_then(|l| Some((l, places::body_of(l.PlayerId())?))) { stand_up(l, b.TruePosition()); rlog!("[Paramedic] {} came back with his partner.", people::name(l)); }
    let Some(me) = now::me() else { return };
    if PARAMEDIC.mine() { Helpers::showFlash(COLOR, 1.0, &trf("uc.ui.paramedic.saved", &[&people::name(p)])); }
    if TELL_KILLER.bool() && killed_by == Some(me.PlayerId()) && victim != me.PlayerId() { Helpers::showFlash(Color::WHITE.alpha(0.6), 1.5, &tr("uc.ui.paramedic.killer_hint")); }
    rlog!("[Paramedic] {} revived, {} left.", people::name(p), S.left.get());
}
fn partner(of: u8) -> Option<PlayerControl> {
    let (a, b) = (Lovers::lover1().live()?, Lovers::lover2().live()?);
    if a.PlayerId() == of { Some(b) } else if b.PlayerId() == of { Some(a) } else { None }
}
fn stand_up(p: PlayerControl, at: Vector2) {
    let (id, impostor) = (p.PlayerId(), role::is_impostor(p));
    p.Revive();
    RoleManager::Instance().SetRole(p, if impostor { RoleTypes::Impostor } else { RoleTypes::Crewmate });
    places::remove_body(id);
    if let Some(g) = GameData::Instance().live() { g.RecomputeTaskCounts(); }
    ports::forget_death(id);
    S.kills.borrow_mut().remove(&id);
    // everybody moves himself: his ghost may have walked away
    if now::me().is_some_and(|m| m.same(p)) { p.NetTransform().RpcSnapTo(at); Helpers::showFlash(COLOR, 1.5, &tr("uc.ui.paramedic.revived")); }
}
