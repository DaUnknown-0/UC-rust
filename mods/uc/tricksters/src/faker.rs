//! The Faker (Impostor): lays the body of somebody who lives, by default his own. Whoever reports it calls a real meeting; it is gone when the
//! real one dies, when its time is over and with every meeting.
use uc_base::prelude::*;
use tor::{Helpers, RPCProcedure};

pub static FAKER: Role = Role::new(Def { key: "faker", module: 231, draft: 229, on_set: |_, _| { clear(); LEFT.set(USES.num() as i32); }, on_reset: clear, on_message: receive, ..Def::IMPOSTOR });
static COOLDOWN: Opt = Opt::new();
static USES: Opt = Opt::new();
static LIFETIME: Opt = Opt::new();
static OWN: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("faker_fakebody.png"), 115.0);
static SWAP: Icon = Icon::new(asset!("faker_swap.png"), 115.0);
static LOOP: Frames = art::frames("anim.faker_fakebody_f", 115.0);
static SWAP_LOOP: Frames = art::frames("anim.faker_swap_f", 115.0);
static LAY: Button = Button::new(Spec {
    click: || if let (Some(me), Some(who)) = (now::me(), planned()) {
        let at = me.GetTruePosition();
        FAKER.send(PLACE, |w| { w.Write_Byte(who); w.Write_Single(at.x); w.Write_Single(at.y); });
        lay(who, at);
        CHOSEN.set(None);
        LAY.restart();
    },
    shown, usable: || buttons::i_can_move() && !now::meeting_or_exile() && planned().is_some(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::upperRowLeft, key: KeyCode::F, text: "uc.ui.faker.button",
    cooldown: || COOLDOWN.num(), ..Spec::NONE
});
static PICK: Button = Button::new(Spec {
    click: next, shown, usable: || buttons::i_can_move() && !now::meeting_or_exile(), meeting_ends: Some(|| ()), icon: Some(&SWAP), frames: Some(&SWAP_LOOP), at: Grid::upperRowFarLeft, key: KeyCode::H,
    text: "uc.ui.faker.button_self", first: || 0.0, ..Spec::NONE
});
const PLACE: u8 = 1;
/// A body cannot lie further away from him than this. His place on this screen can lag behind, so it is asked again for a second.
const REACH: f32 = 4.0;
static LEFT: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
static CHOSEN: MainCell<Cell<Option<u8>>> = MainCell::new(Cell::new(None));
struct Fake { who: u8, body: Gc<DeadBody>, until: f32 }
static FAKES: MainCell<RefCell<Vec<Fake>>> = MainCell::new(RefCell::new(Vec::new()));
static WAITING: MainCell<RefCell<Vec<(u8, Vector2, f32)>>> = MainCell::new(RefCell::new(Vec::new()));

pub fn create_options() {
    FAKER.options_as(1794, 6.0, 30.0, "");
    let k = Kind::Impostor;
    COOLDOWN.number(1796, k, "Fake Body Cooldown (s)", 30.0, 10.0, 90.0, 5.0, FAKER.below());
    USES.number(1797, k, "Fake Bodies Per Game", 2.0, 1.0, 5.0, 1.0, FAKER.below());
    LIFETIME.number(1798, k, "Fake Body Lifetime (s)", 40.0, 10.0, 120.0, 5.0, FAKER.below());
    OWN.on_off(1799, k, "Faker Can Report His Own Fake Body", false, FAKER.below());
    LAY.open();
    PICK.open();
}
fn receive(_: u8, r: MessageReader, sender: PlayerControl) {
    let (who, at) = (r.ReadByte(), v2(r.ReadSingle(), r.ReadSingle()));
    if !net::require_owner_or_host(sender, FAKER.holder().unwrap_or(PlayerControl::NULL), "Faker.Place") { return; }
    if near(at) { lay(who, at); } else { WAITING.borrow_mut().push((who, at, engine::time() + 1.0)); }
}
fn near(at: Vector2) -> bool { FAKER.holder().is_some_and(|p| (p.GetTruePosition() - at).magnitude() <= REACH) }
fn lies(who: u8) -> bool { FAKES.borrow().iter().any(|f| f.who == who) }
fn lay(who: u8, at: Vector2) {
    if !FAKER.active() || now::meeting_or_exile() || LEFT.get() <= 0 { return; }
    let (Some(victim), Some(prefab)) = (now::player(who).filter(|p| net::alive(*p)), GameManager::Instance().live().and_then(|m| m.DeadBodyPrefab().live())) else { return };
    remove(who);
    let b = UObject::Instantiate(prefab).obj().cast::<DeadBody>();
    b.set_enabled(false);
    b.set_ParentId(who);
    for r in b.bodyRenderers().iter() { if r.alive() { victim.SetPlayerMaterialColors(r); } }
    if let Some(r) = b.bloodSplatter().live() { victim.SetPlayerMaterialColors(r); }
    b.transform().set_position(v3(at.x, at.y, at.y / 1000.0));
    b.set_enabled(true);
    FAKES.borrow_mut().push(Fake { who, body: Gc::new(b), until: engine::time() + LIFETIME.num() });
    LEFT.set(LEFT.get() - 1);
    FAKER.did(What::BodyLaid, FAKER.holder(), who, at);
}
fn remove(who: u8) { let gone: Vec<Fake> = FAKES.borrow_mut().extract_if(.., |f| f.who == who).collect(); for f in gone { destroy(&f); } }
fn destroy(f: &Fake) { if let Some(b) = f.body.live() { b.gameObject().SetActive(false); UObject::Destroy(b.gameObject()); } }
fn clear() { WAITING.borrow_mut().clear(); CHOSEN.set(None); for f in FAKES.take() { destroy(&f); } }

// ---- whose body

fn shown() -> bool { LEFT.get() > 0 && FAKER.mine_alive() }
/// The chosen one, else he himself. None when his body lies there already.
fn planned() -> Option<u8> { CHOSEN.get().filter(|id| now::player(*id).is_some_and(net::alive) && !lies(*id)).or_else(|| Some(FAKER.id()).filter(|id| !lies(*id))) }
fn next() {
    let mut l: Vec<u8> = now::players().into_iter().filter(|p| net::alive(*p)).map(|p| p.PlayerId()).filter(|id| !lies(*id)).collect();
    l.sort();
    if l.is_empty() { return; }
    CHOSEN.set(Some(l[planned().and_then(|p| l.iter().position(|id| *id == p)).map_or(0, |i| (i + 1) % l.len())]));
}
il2::every_frame! { TICK @8; while { FAKER.active() } {
    let t = engine::time();
    if !WAITING.borrow().is_empty() {
        let ready: Vec<_> = WAITING.borrow_mut().extract_if(.., |(_, at, until)| t >= *until || near(*at)).collect();
        for (who, at, _) in ready { lay(who, at); }
    }
    if !FAKES.borrow().is_empty() {
        let over: Vec<u8> = FAKES.borrow().iter().filter(|f| t >= f.until || !f.body.alive() || !now::player(f.who).is_some_and(net::alive)).map(|f| f.who).collect();
        for who in over { remove(who); }
    }
    if !PICK.visible() { return; }
    let who = planned();
    PICK.label(&match who.and_then(now::player) {
        None => "-".into(),
        Some(_) if who == Some(FAKER.id()) => tr("uc.ui.faker.button_self"),
        Some(p) => Helpers::cs(now::color(p), &people::name(p)).to_string(),
    });
} }

// ---- what others do with it

patch! { DIED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { !FAKES.borrow().is_empty() } postfix @FIRST { if now::dead(target) { remove(target.PlayerId()); } } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { FAKER.active() } postfix { clear(); } }
fn fake_of_the_living(who: u8) -> bool { lies(who) && now::player(who).is_some_and(net::alive) }
/// He cannot report what he laid himself.
fn refused(who: PlayerControl, body: NetworkedPlayerInfo) -> bool { FAKER.is(who) && body.alive() && fake_of_the_living(body.PlayerId()) && !OWN.bool() && !now::free_play() }
patch! { ASKED = PlayerControl::M_CmdReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { !FAKES.borrow().is_empty() } prefix { if refused(this, target) { Skip } else { Run } } }
patch! { REPORTED = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { !FAKES.borrow().is_empty() } prefix { if refused(this, target) { Skip } else { Run } } }
patch_tor! { CLEANED = RPCProcedure::M_cleanBody, (player: u8, cleaner: u8); while { !FAKES.borrow().is_empty() } prefix { if fake_of_the_living(player) { remove(player); Skip } else { Run } } }
il2::on_test! { "fakes" => |_| format!("left {} planned {:?} lying {:?}", LEFT.get(), planned(), FAKES.borrow().iter().map(|f| f.who).collect::<Vec<_>>()); }
