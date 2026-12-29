//! The Illusionist (Impostor): records his own way and plays it back as a second self, with a shield that no kill gets through.
//! Whoever tries loses his kill cooldown. The clone runs on every screen by itself, only the way is sent.
mod clone;
use uc_base::prelude::*;
use tor::{Cleaner, CustomButton, HudManagerStartPatch as Hud, Jackal, Mini, Ninja, TheOtherRoles_Sheriff as Sheriff, Sidekick, Thief, Vampire, Warlock, Witch};

pub static ILLUSIONIST: Role = Role::new(Def { key: "illusionist", module: 195, draft: 204, on_set: |_, _| { WAY.borrow_mut().clear(); RECORDING.set(None); }, on_reset: || { WAY.borrow_mut().clear(); INCOMING.borrow_mut().clear(); RECORDING.set(None); clone::remove(); }, on_message: receive, ..Def::IMPOSTOR });
static LENGTH: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static PENALTY: Opt = Opt::new();
static SHIELD: Opt = Opt::new();
static RECORD_ICON: Icon = Icon::new(asset!("illusionist_record.png"), 115.0);
static PLAY_ICON: Icon = Icon::new(asset!("illusionist_playback.png"), 115.0);
static RECORD_LOOP: Frames = art::frames("anim.illusionist_record_f", 115.0);
static PLAY_LOOP: Frames = art::frames("anim.illusionist_playback_f", 115.0);
static CLICK: Cue = Cue::new("illusionist_record", asset!("illusionist_record.ogg"));
static DENIED: Cue = Cue::new("illusionist_deny", asset!("illusionist_deny.ogg"));
static RECORD: Button = Button::new(Spec {
    click: || { CLICK.play_private(0.6); if RECORDING.take().is_some() { return; } WAY.borrow_mut().clear(); RECORDING.set(Some((engine::time(), 0.0))); }, shown: || ILLUSIONIST.mine_alive(), meeting_ends: Some(|| ()),
    icon: Some(&RECORD_ICON), frames: Some(&RECORD_LOOP), at: Grid::lowerRowLeft, key: KeyCode::R, text: "uc.ui.illusionist.button_record", first: || 0.0, ..Spec::NONE
});
static PLAY: Button = Button::new(Spec {
    click: || { let way = WAY.borrow().clone(); if RECORDING.get().is_none() && !way.is_empty() { send(&way); clone::spawn(way); PLAY.restart(); } }, shown: || ILLUSIONIST.mine_alive() && RECORDING.get().is_none() && !WAY.borrow().is_empty(), meeting_ends: Some(|| ()),
    icon: Some(&PLAY_ICON), frames: Some(&PLAY_LOOP), at: Grid::lowerRowCenter, text: "uc.ui.illusionist.button_playback", cooldown: || COOLDOWN.num(), ..Spec::NONE
});
const SPAWN: u8 = 1;
const FLASH: u8 = 2;
const DESPAWN: u8 = 3;
/// Seconds between two points of the way.
pub(self) const STEP: f32 = 0.1;
/// A place and whether he was in a vent there.
type Way = Vec<(Vector2, bool)>;
static WAY: MainCell<RefCell<Way>> = MainCell::new(RefCell::new(Vec::new()));
/// (since when, time of the last point)
static RECORDING: MainCell<Cell<Option<(f32, f32)>>> = MainCell::new(Cell::new(None));
/// A way that arrives in several messages.
static INCOMING: MainCell<RefCell<Way>> = MainCell::new(RefCell::new(Vec::new()));

pub fn create_options() {
    ILLUSIONIST.options(1450, 6.0);
    let k = Kind::Impostor;
    LENGTH.number(1452, k, "Illusionist Max Recording Length", 8.0, 2.0, 20.0, 1.0, ILLUSIONIST.below());
    COOLDOWN.number(1453, k, "Illusionist Playback Cooldown", 30.0, 10.0, 90.0, 2.5, ILLUSIONIST.below());
    PENALTY.on_off(1454, k, "Blocked Kill Costs The Killer A Cooldown", true, ILLUSIONIST.below());
    SHIELD.on_off(1455, k, "Clone Shield Visible To Everyone", true, ILLUSIONIST.below());
    RECORD.open();
    PLAY.open();
}
/// 80 points are nearly 1 KB, more would not fit into one packet.
fn send(way: &Way) {
    let parts = way.len().div_ceil(80);
    for (i, part) in way.chunks(80).enumerate() {
        ILLUSIONIST.send(SPAWN, |w| {
            w.Write(i == 0);
            w.Write(i + 1 == parts);
            w.Write_Int32(part.len() as i32);
            for (p, vent) in part { w.Write_Single(p.x); w.Write_Single(p.y); w.Write(*vent); }
        });
    }
}
uc_base::answers! { "clean.illusionist" => |_| { ILLUSIONIST.send(DESPAWN, |_| ()); clone::vanish(); String::new() }; }
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let owner = || ILLUSIONIST.holder().unwrap_or(PlayerControl::NULL);
    match what {
        SPAWN => {
            let (first, last, n) = (r.ReadBoolean(), r.ReadBoolean(), r.ReadInt32().clamp(0, 200));
            let part: Way = (0..n).map(|_| (v2(r.ReadSingle(), r.ReadSingle()), r.ReadBoolean())).collect();
            if !net::require_owner_or_host(sender, owner(), "Illusionist.SpawnClone") { return; }
            let mut way = INCOMING.borrow_mut();
            if first { way.clear(); }
            if way.len() < 1000 { way.extend(part); }
            if last { let way = std::mem::take(&mut *way); clone::spawn(way); }
        }
        // whoever can kill can also run into the shield
        FLASH => if net::is_host(sender) || net::alive(sender) && (role::is_impostor(sender) || KILLERS.iter().any(|k| (k.owner)().same(sender))) || net::require_owner_or_host(sender, owner(), "Illusionist.Flash") { blocked(); },
        DESPAWN => if net::require_owner_or_host(sender, owner(), "Illusionist.Despawn") { clone::vanish(); },
        _ => {}
    }
}
fn blocked() { clone::flash(); if ILLUSIONIST.mine() { if let Some(at) = clone::place() { DENIED.play_at(at, 0.8); } } }

static REC: fx::Badge = fx::Badge::new("IllusionistRecordIndicator", v3(-2.4, -2.9, -50.0), 2.0);
il2::every_frame! { TAPE @4; {
    let Some((since, mut last)) = RECORDING.get() else { return REC.hide() };
    stay();
    let (t, me) = (engine::time(), now::me().filter(|_| ILLUSIONIST.mine_alive() && !now::meeting()));
    let Some(me) = me else { RECORDING.set(None); return REC.hide() };
    if t - last >= STEP {
        WAY.borrow_mut().push((me.GetTruePosition(), me.inVent()));
        last = if t - last >= 2.0 * STEP { t } else { last + STEP };
    }
    RECORDING.set(if t - since >= LENGTH.num() { None } else { Some((since, last)) });
    REC.show(&tr("uc.ui.illusionist.record_indicator"), Color::rgb(1.0, 0.15, 0.15).alpha(fx::lerp(0.45, 1.0, 0.5 + 0.5 * (t * 6.0).sin())));
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { RECORDING.set(None); clone::remove(); } }

// ---- a kill on the clone: the normal button, and those of The Other Roles

/// The clone stands nearer than the real target and within reach.
fn in_the_way(target: PlayerControl) -> bool {
    let (Some(at), Some(me)) = (clone::solid(), now::me().filter(|m| m.CanMove() && !now::i_am_dead())) else { return false };
    let here = me.GetTruePosition();
    let far = (at - here).magnitude();
    far <= uc_base::aim::kill_range() && target.live().is_none_or(|t| far <= (t.GetTruePosition() - here).magnitude())
}
fn hits() { ILLUSIONIST.send(FLASH, |_| ()); blocked(); }
patch! { KILL = KillButton::M_DoClick, (this: KillButton); while { clone::solid().is_some() } prefix @HIGH {
    let Some(me) = now::me() else { return Run };
    if this.isCoolingDown() || !in_the_way(this.currentTarget()) { return Run; }
    hits();
    if PENALTY.bool() { cools_down(me); }
    this.SetTarget(PlayerControl::NULL);
    Skip
} }
/// As after a blank of the Pursuer.
fn cools_down(me: PlayerControl) {
    let seconds = GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown();
    me.SetKillTimer(seconds);
    let own = |b: CustomButton| if !b.is_null() { let t = b.MaxTimer(); b.set_Timer(t); me.set_killTimer(t); };
    if Cleaner::cleaner().same(me) { own(Hud::cleanerCleanButton()) }
    else if Warlock::warlock().same(me) { own(Hud::warlockCurseButton()) }
    else if Mini::mini().same(me) { me.SetKillTimer(seconds * if Mini::isGrownUp() { 0.66 } else { 2.0 }) }
    else if Witch::witch().same(me) { own(Hud::witchSpellButton()) }
    else if Ninja::ninja().same(me) { own(Hud::ninjaButton()) }
}
struct Killer { button: fn() -> CustomButton, target: fn() -> PlayerControl, owner: fn() -> PlayerControl }
static KILLERS: [Killer; 5] = [
    Killer { button: Hud::sheriffKillButton, target: Sheriff::currentTarget, owner: Sheriff::sheriff },
    Killer { button: Hud::jackalKillButton, target: Jackal::currentTarget, owner: Jackal::jackal },
    Killer { button: Hud::sidekickKillButton, target: Sidekick::currentTarget, owner: Sidekick::sidekick },
    Killer { button: Hud::vampireKillButton, target: Vampire::currentTarget, owner: Vampire::vampire },
    Killer { button: Hud::thiefKillButton, target: Thief::currentTarget, owner: Thief::thief },
];
// they light up beside the clone as well
patch! { HUD = HudManager::M_Start, (this: HudManager); postfix @LAST {
    for k in &KILLERS {
        let b = (k.button)();
        if b.is_null() { continue; }
        let usable = b.CouldUse();
        b.set_CouldUse(&net_fn!("ask", | | -> bool { usable.is_null() || il2::own::ask(&usable) || clone::solid().is_some() && in_the_way((k.target)()) }));
    }
} }
patch_tor! { CLICKED = CustomButton::M_onClickEvent, (this: CustomButton); while { clone::solid().is_some() } prefix @FIRST {
    if this.Timer() >= 0.0 { return Run; }
    let Some(k) = KILLERS.iter().find(|k| (k.button)().same(&this)) else { return Run };
    if !now::me().is_some_and(|m| (k.owner)().same(m)) || !in_the_way((k.target)()) { return Run; }
    hits();
    if PENALTY.bool() { this.set_Timer(this.MaxTimer()); }
    Skip
} }
il2::on_test! { "clone" => |_| format!("way {} recording {} at {:?} solid {}", WAY.borrow().len(), RECORDING.get().is_some(), clone::place().map(|p| (p.x, p.y)), clone::solid().is_some()); }
