//! His traps: armed after a moment, invisible to the crew. Who steps on one stands still for some seconds, sees the trap of the Trapper, and limps
//! on afterwards when the settings say so. Each client looks after its own player.
use super::*;
use tor::{SoundEffectsManager, SubmergedCompatibility};

static MOST: Opt = Opt::new();
static STUN: Opt = Opt::new();
static HIT_IMPOSTORS: Opt = Opt::new();
static SEEN: Opt = Opt::new();
static LIMPS: Opt = Opt::new();
static SELF_LIMP: Opt = Opt::new();
static LIMP_SPEED: Opt = Opt::new();
static LIMP_TIME: Opt = Opt::new();
pub(super) static LIVING: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("saboteur_trap.png"), 115.0);
static LIMP_ICON: Icon = Icon::new(asset!("saboteur_selflimp.png"), 115.0);
static LOOP: Frames = art::frames("anim.saboteur_trap_f", 115.0);
static LAY: Button = Button::new(Spec {
    click: || if let Some(me) = now::me().filter(|_| may_lay() && allowed_here()) {
        let (id, at) = (T.next.get(), me.GetTruePosition());
        S.pay(&TRAP_COST);
        SABOTEUR.send(TRAP, |w| { w.Write_Int32(id); point(w, at); });
        place(id, at);
    },
    shown: || SABOTEUR.mine_alive() && may_lay(), usable: || buttons::i_can_move() && living() >= LIVING.num() as usize && allowed_here(), meeting_ends: Some(|| ()),
    icon: Some(&ICON), frames: Some(&LOOP), at: Grid::lowerRowLeft, key: KeyCode::C, text: "uc.ui.saboteur.button_trap", first: || 0.0, ..Spec::NONE
});
static LIMP_BUTTON: Button = Button::new(Spec {
    click: || { let on = !T.limping.get(); SABOTEUR.send(LIMP, |w| w.Write_Byte(on as u8)); limp(on); }, shown: || SABOTEUR.mine_alive() && SELF_LIMP.bool(), meeting_ends: Some(|| ()),
    icon: Some(&LIMP_ICON), at: Grid::upperRowLeft, key: KeyCode::H, text: "uc.ui.saboteur.button_limp", first: || -1.0, ..Spec::NONE
});
pub(super) fn create_options(k: Kind) {
    let limps = || With { parent: Some(LIMPS.opt()), ..With::NONE };
    MOST.number(1417, k, "Saboteur Max Active Traps", 1.0, 1.0, 5.0, 1.0, SABOTEUR.below());
    STUN.number(1418, k, "Saboteur Trap Stun Duration", 5.0, 1.0, 15.0, 1.0, SABOTEUR.below());
    HIT_IMPOSTORS.on_off(1419, k, "Traps Also Affect Other Impostors", false, SABOTEUR.below());
    SEEN.on_off(1420, k, "Other Impostors Can See Traps", false, SABOTEUR.below());
    LIMPS.on_off(1421, k, "Trapped Players Limp After Stun", false, SABOTEUR.below());
    SELF_LIMP.on_off(1422, k, "Saboteur Can Self-Limp", false, limps());
    LIMP_SPEED.number_from(1423, k, "Saboteur Limp Speed Multiplier", &[0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9], 5, limps());
    LIMP_TIME.number(1424, k, "Saboteur Limp Duration After Stun", 5.0, 1.0, 20.0, 1.0, limps());
    speed::add(|| T.limping.get() || !T.limp.borrow().is_empty(), |p| if limps_now(p) { LIMP_SPEED.num() } else { 1.0 });
}
pub(super) fn open() { LAY.open(); LIMP_BUTTON.open(); }

struct Trap { id: i32, at: Vector2, since: f32, picture: Option<Picture> }
/// Its picture in the world, gone with it.
struct Picture(fx::Part);
impl Drop for Picture { fn drop(&mut self) { if self.0.there() { UObject::Destroy(self.0.r.gameObject()); } } }
struct Caught { player: u8, at: Vector2, until: f32, _picture: Option<Picture> }
/// `held`: who stands in one. `limp`: until when. `limping`: he himself pretends.
struct Traps { all: RefCell<Vec<Trap>>, held: RefCell<Vec<Caught>>, limp: RefCell<BTreeMap<u8, f32>>, limping: Cell<bool>, next: Cell<i32> }
static T: MainCell<Traps> = MainCell::new(Traps { all: RefCell::new(Vec::new()), held: RefCell::new(Vec::new()), limp: RefCell::new(BTreeMap::new()), limping: Cell::new(false), next: Cell::new(0) });
const ARMED: f32 = 1.5;

fn may_lay() -> bool { S.tokens.get() >= TRAP_COST.num() as i32 && T.all.borrow().len() < MOST.num() as usize }
/// Not where a sabotage is repaired or the meeting is called: everybody has to go there.
fn allowed_here() -> bool {
    let room = now::hud().and_then(|h| h.roomTracker().live()).and_then(|r| r.LastRoom().live()).map(|r| r.RoomId());
    if matches!(room, Some(SystemTypes::Reactor | SystemTypes::Laboratory | SystemTypes::LifeSupp | SystemTypes::Cafeteria | SystemTypes::MeetingRoom)) { return false; }
    now::me().is_none_or(|m| !near_critical_spot(m.GetTruePosition(), 4.5))
}
/// The consoles of the great sabotages and the button for meetings.
struct Spots { ship: Gc<ShipStatus>, all: Vec<Vector2> }
static SPOTS: MainCell<RefCell<Option<Spots>>> = MainCell::new(RefCell::new(None));
uc_base::provide! { near_critical_spot = near_critical_spot; }
fn near_critical_spot(at: Vector2, distance: f32) -> bool {
    let Some(ship) = ShipStatus::Instance().live() else { return false };
    let mut spots = SPOTS.borrow_mut();
    if !spots.as_ref().is_some_and(|s| s.ship.same(ship)) {
        const GREAT: [TaskTypes; 3] = [TaskTypes::ResetReactor, TaskTypes::ResetSeismic, TaskTypes::StopCharles];
        let mut all: Vec<Vector2> = UObject::find_all::<Console>(false).iter().filter(|c| c.alive() && !c.TaskTypes().is_null() && c.TaskTypes().iter().any(|t| GREAT.contains(&t))).map(|c| c.transform().position().xy()).collect();
        all.extend(ship.EmergencyButton().live().map(|b| b.transform().position().xy()));
        *spots = Some(Spots { ship: Gc::new(ship), all });
    }
    spots.as_ref().is_some_and(|s| s.all.iter().any(|p| (*p - at).magnitude() < distance))
}
fn i_see() -> bool { SABOTEUR.mine() || SEEN.bool() && now::me().is_some_and(role::is_impostor) }
fn picture(at: Vector2, sprite: Sprite, private: bool) -> Picture {
    let p = fx::Part::new(GameObject::NULL, "SaboteurTrap", sprite);
    let go = p.r.gameObject();
    // on Submerged it has to go up and down with its floor
    SubmergedCompatibility::AddSubmergedComponent(go, "ElevatorMover");
    go.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.001));
    if private { stream::hide(go); }
    Picture(p)
}
pub(super) fn place(id: i32, at: Vector2) {
    T.next.set(id + 1);
    let picture = i_see().then(|| { let p = picture(at, ICON.get(), true); p.0.tint(Color::WHITE.alpha(0.0)); p.0.scale(0.5); MARK.play_private(0.6); p });
    T.all.borrow_mut().push(Trap { id, at, since: engine::time(), picture });
}
pub(super) fn caught(id: u8, trap: i32) {
    let Some(p) = now::player(id) else { return };
    let trap = { let mut all = T.all.borrow_mut(); let Some(i) = all.iter().position(|t| t.id == trap) else { return }; all.remove(i) };
    p.set_moveable(false);
    p.NetTransform().Halt();
    let picture = if now::mine(p) && !SABOTEUR.mine() {
        // he thinks of the Trapper
        SoundEffectsManager::play("trapperTrap", 0.8, false, false);
        Some(picture(trap.at, tor::Helpers::loadSpriteFromResources("TheOtherRoles.Resources.Trapper_Trap_Ingame.png", 300.0, true), false))
    } else if SABOTEUR.mine() {
        SNAP.play_at(trap.at, 0.8);
        zap(trap.at, 8, 0.35, 0.6);
        trap.picture
    } else { None };
    let until = engine::time() + STUN.num();
    if LIMPS.bool() { T.limp.borrow_mut().insert(id, until + LIMP_TIME.num()); }
    ports::trapped(id);
    T.held.borrow_mut().push(Caught { player: id, at: trap.at, until, _picture: picture });
}
fn let_go(h: &Caught) { if let Some(p) = now::player(h.player) { p.set_moveable(true); } }
pub(super) fn limp(on: bool) { T.limping.set(on) }
fn limps_now(p: PlayerControl) -> bool { LIMPS.bool() && T.limp.borrow().get(&p.PlayerId()).is_some_and(|t| engine::time() < *t) || T.limping.get() && SELF_LIMP.bool() && SABOTEUR.is(p) }
/// He died. Who stands in one is let go as well.
pub(super) fn forget() { if !T.all.borrow().is_empty() { clear(); } }
pub(super) fn clear() {
    for h in T.held.take() { let_go(&h); }
    T.all.take();
    T.limp.take();
    T.limping.set(false);
    T.next.set(0);
}
pub(super) fn tick() {
    let now = engine::time();
    if !T.held.borrow().is_empty() {
        let mut held = T.held.borrow_mut();
        for h in held.extract_if(.., |h| now >= h.until) { let_go(&h); if SABOTEUR.mine() { SNAP.play_at(h.at, 0.35); released(h.at); } }
    }
    if !T.limp.borrow().is_empty() { T.limp.borrow_mut().retain(|_, t| now < *t); }
    ring();
    if T.all.borrow().is_empty() || now::meeting() { return; }
    for t in T.all.borrow().iter() {
        let Some(p) = &t.picture else { continue };
        let grow = ((now - t.since) / 0.2).clamp(0.0, 1.0);
        let grow = grow * grow * (3.0 - 2.0 * grow);
        p.0.scale(fx::lerp(0.5, 1.0, grow));
        p.0.tint(Color::WHITE.alpha(if now - t.since < ARMED { grow.min(0.45 + 0.25 * (now * 4.0).sin()) } else { grow * 0.85 }));
    }
    let Some(me) = now::me().filter(|m| net::alive(*m) && m.CanMove() && !m.inVent()) else { return };
    if SABOTEUR.mine() || role::is_impostor(me) && !HIT_IMPOSTORS.bool() || living() < LIVING.num() as usize { return; }
    let reach = ShipStatus::Instance().live().and_then(|s| s.AllVents().iter().next()).and_then(|v| v.live()).map_or(0.55, |v| v.UsableDistance() / 2.0);
    let here = me.GetTruePosition();
    let hit = T.all.borrow().iter().find(|t| now - t.since >= ARMED && (t.at - here).magnitude() <= reach).map(|t| t.id);
    if let Some(trap) = hit { let id = me.PlayerId(); SABOTEUR.send(CAUGHT, |w| { w.Write_Byte(id); w.Write_Int32(trap); }); caught(id, trap); }
}
/// The ring in the corner of the button says whether he limps.
fn ring() {
    static RING: MainCell<RefCell<Option<fx::Part>>> = MainCell::new(RefCell::new(None));
    if !LIMP_BUTTON.visible() { return; }
    let Some(b) = LIMP_BUTTON.get().and_then(|b| b.actionButtonGameObject().live()) else { return };
    let mut r = RING.borrow_mut();
    if !r.as_ref().is_some_and(|r| r.there()) {
        let p = fx::Part::new(b, "SelfLimpIndicator", fx::ring());
        p.r.gameObject().set_layer(b.layer());
        p.at(v3(0.55, 0.55, -0.1));
        p.scale(0.35);
        *r = Some(p);
    }
    if let Some(r) = r.as_ref() { r.tint(if T.limping.get() { Color::new(1.0, 0.35, 0.95, 0.95) } else { Color::WHITE.alpha(0.18) }); }
}
fn released(at: Vector2) {
    fx::burst(fx::Burst { name: "SaboteurTrapRelease", at, z: -1.0, life: 0.3, count: 1, sprite: |_| fx::ring(), additive: true, private: true, ..fx::Burst::NONE }, |p, t, _| { p[0].scale(fx::lerp(0.5, 1.4, t)); p[0].tint(VIOLET.alpha(0.9 * (1.0 - t))); });
}
pub(super) fn state() -> String { format!("traps {} held {:?} limp {:?} limping {}", T.all.borrow().len(), T.held.borrow().iter().map(|h| h.player).collect::<Vec<_>>(), T.limp.borrow().keys().collect::<Vec<_>>(), T.limping.get()) }
