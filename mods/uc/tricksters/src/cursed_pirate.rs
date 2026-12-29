//! The Cursed Pirate (Impostor): dead, he points his spyglass at somebody and the living Impostors see where that player is, for a few seconds.
//! Only with a second Impostor in the round.
use uc_base::prelude::*;
use tor::{Jackal, PlayerControlFixedUpdatePatch as Tor, Sidekick, Spy};

pub static PIRATE: Role = Role::new(Def { key: "cursed_pirate", module: 234, draft: 227, gate: |_| enough(), on_set: |_, _| clear(), on_reset: clear, on_message: receive, ..Def::IMPOSTOR });
const GOLD: Color = Color::rgb(1.0, 0.78, 0.2);
const RANGE: f32 = 3.0;
static SECONDS: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static MARKS: Opt = Opt::new();
static CHILL: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("cursedpirate_spyglass.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(p) = TARGET.get().live() { USED.set(USED.get() + 1); let id = p.PlayerId(); PIRATE.send(MARK, |w| w.Write_Byte(id)); marked(id); BUTTON.restart(); },
    shown: aiming, usable: || TARGET.get().alive() && mates(), icon: Some(&ICON), at: Grid::upperRowCenter, key: KeyCode::F, text: "uc.ui.cursedpirate.button", cooldown: || COOLDOWN.num(), first: || 0.0, ..Spec::NONE
});
const MARK: u8 = 1;
static USED: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
static TOLD: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static TARGET: MainCell<Held<PlayerControl>> = MainCell::new(Held::new(PlayerControl::NULL));
struct Mark { who: u8, until: f32, arrow: fx::Pointer, dot: Gc<SpriteRenderer> }
static SEEN: MainCell<RefCell<Vec<Mark>>> = MainCell::new(RefCell::new(Vec::new()));
uc_base::provide! { enough_impostors = enough; }

pub fn create_options() {
    PIRATE.options(1774, 6.0);
    let k = Kind::Impostor;
    SECONDS.number(1776, k, "Marked Player Shown For (s)", 4.0, 2.0, 8.0, 1.0, PIRATE.below());
    COOLDOWN.number(1777, k, "Spyglass Cooldown", 25.0, 10.0, 45.0, 2.5, PIRATE.below());
    MARKS.choice(1778, k, "Marks Per Game", &["Unlimited", "1", "2", "3", "5", "10"], PIRATE.below());
    CHILL.on_off(1779, k, "The Marked Player Feels A Chill", false, PIRATE.below());
    BUTTON.open();
}
fn enough() -> bool { now::players().into_iter().filter(|p| role::is_impostor(*p)).count() >= 2 }
fn mates() -> bool { now::players().into_iter().any(|p| net::alive(p) && role::is_impostor(p) && !PIRATE.is(p)) }
/// Nobody whom the Impostors take for one of theirs.
fn prey(p: PlayerControl) -> bool { net::alive(p) && !role::is_impostor(p) && !Spy::spy().same(p) && !(Sidekick::wasTeamRed() && Sidekick::sidekick().same(p)) && !(Jackal::wasTeamRed() && Jackal::jackal().same(p)) }
fn aiming() -> bool { PIRATE.mine() && now::i_am_dead() && !now::meeting_or_exile() && (MARKS.sel() == 0 || (USED.get() as f32) < MARKS.num()) }
fn receive(_: u8, r: MessageReader, sender: PlayerControl) {
    let who = r.ReadByte();
    if net::require_owner_or_host(sender, PIRATE.holder().unwrap_or(PlayerControl::NULL), "CursedPirate.Mark") { marked(who); }
}
fn marked(who: u8) {
    if !PIRATE.holder().is_some_and(now::dead) || now::meeting_or_exile() { return; }
    let (Some(t), Some(me)) = (now::player(who).filter(|p| prey(*p)), now::me()) else { return };
    if net::alive(me) && role::is_impostor(me) {
        let mut l = SEEN.borrow_mut();
        l.retain(|m| m.who != who || { drop_mark(m); false });
        l.push(Mark { who, until: engine::time() + SECONDS.num(), arrow: fx::Pointer::new(), dot: Gc::new(SpriteRenderer::NULL) });
    } else if me.same(t) && CHILL.bool() {
        tor::Helpers::showFlash(Color::rgb(0.55, 0.8, 1.0), 0.8, "");
        say("uc.ui.cursedpirate.chill");
    }
}
fn say(key: &str) { if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, &tr(key), true); } }
fn drop_mark(m: &Mark) { m.arrow.remove(); if let Some(d) = m.dot.live() { UObject::Destroy(d.gameObject()); } }
fn clear() { USED.set(0); TOLD.set(false); TARGET.set(PlayerControl::NULL); forget(); }
fn forget() { for m in SEEN.take() { drop_mark(&m); } }

il2::every_frame! { SPYGLASS @8; while { PIRATE.mine() } {
    if !TOLD.get() && now::i_am_dead() && !now::meeting_or_exile() { TOLD.set(true); say("uc.ui.cursedpirate.cursed"); }
    let me = now::me().filter(|_| aiming());
    if me.is_some() { stay(); }
    let near = me.map(|m| m.GetTruePosition()).and_then(|at| now::players().into_iter().filter(|p| prey(*p)).map(|p| (p, (p.GetTruePosition() - at).magnitude())).filter(|p| p.1 < RANGE).min_by(|a, b| a.1.total_cmp(&b.1)));
    TARGET.set(near.map_or(PlayerControl::NULL, |n| n.0));
    if let Some((p, _)) = near { Tor::setPlayerOutline(p, GOLD); }
} }
il2::every_frame! { ARROWS @4; while { !SEEN.borrow().is_empty() } {
    stay();
    let (t, i_see) = (engine::time(), now::me().is_some_and(net::alive) && !now::meeting_or_exile());
    SEEN.borrow_mut().retain(|m| {
        let p = now::player(m.who).filter(|p| i_see && t < m.until && net::alive(*p));
        match p { Some(p) => m.arrow.point(p.transform().position().xy(), GOLD), None => drop_mark(m) }
        p.is_some()
    });
} }
patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour); while { !SEEN.borrow().is_empty() } postfix {
    let (Some(ship), Some(here)) = (ShipStatus::Instance().live(), this.HerePoint().live()) else { return };
    for m in SEEN.borrow_mut().iter_mut() {
        let Some(p) = now::player(m.who) else { continue };
        if !m.dot.alive() { let d = game::instantiate(here, here.transform().parent()); d.set_enabled(true); stream::hide(d.gameObject()); p.SetPlayerMaterialColors(d); m.dot = Gc::new(d); }
        let at = p.transform().position() * (1.0 / ship.MapScale());
        m.dot.transform().set_localPosition(v3(at.x * ship.transform().localScale().x.signum(), at.y, -2.2));
    }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { PIRATE.active() } postfix { forget(); } }
il2::on_test! { "spyglass" => |_| format!("aiming {} target {:?} used {} seen {:?}", aiming(), TARGET.get().live().map(|p| p.PlayerId()), USED.get(), SEEN.borrow().iter().map(|m| m.who).collect::<Vec<_>>()); }
