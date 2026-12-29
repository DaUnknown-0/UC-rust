//! The Siphoner (Crewmate): while he drains, an Impostor near him has to wait longer for his next kill, and with the option for his next
//! sabotage too. The button starts it, the host does the sums, a ring of dots shows him the range.
use uc_base::prelude::*;
use tor::{HudManagerStartPatch, SoundEffectsManager, Vampire};

pub static SIPHONER: Role = Role::new(Def { key: "siphoner", module: 196, color: CYAN, draft: 205, on_reset: || { ON.set(false); LAST.set(0.0); hide(); }, on_message: receive, ..Def::CREW });
const CYAN: Color = Color::rgb(0.30, 0.80, 0.90);
static RANGE: Opt = Opt::new();
static PENALTY: Opt = Opt::new();
static EVERY: Opt = Opt::new();
static CLOSER: Opt = Opt::new();
static WARN: Opt = Opt::new();
static SABOTAGE: Opt = Opt::new();
static HOLD: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static START: Cue = Cue::new("siphoner_drain", asset!("siphoner_drain.ogg"));
static STOP: Cue = Cue::new("siphoner_stop", asset!("siphoner_stop.ogg"));
static ICON: Icon = Icon::new(asset!("siphoner_drain.png"), 115.0);
static LOOP: Frames = art::frames("anim.siphoner_drain_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || if SIPHONER.mine() { switch(true) }, shown: || SIPHONER.mine_alive(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::lowerRowCenter, key: KeyCode::F, text: "uc.ui.siphoner.button_drain",
    cooldown: || COOLDOWN.num(), first: || 5.0, effect: Some((|| SECONDS.num(), || if ON.get() { switch(false) })),
    meeting_ends: Some(|| { if ON.get() && SIPHONER.mine() { switch(false); } BUTTON.end_effect(); BUTTON.restart(); }), ..Spec::NONE
});
const DRAIN: u8 = 1;
const HOLD_SABOTAGE: u8 = 2;
const SWITCH: u8 = 3;
static ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static LAST: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

pub fn create_options() {
    SIPHONER.options(1460, 6.0);
    let crew = Kind::Crewmate;
    RANGE.number(1462, crew, "Siphoner Drain Range", 2.0, 0.5, 5.0, 0.25, SIPHONER.below());
    PENALTY.number(1463, crew, "Siphoner Kill-Cooldown Added Per Tick", 3.0, 0.5, 15.0, 0.5, SIPHONER.below());
    EVERY.number(1464, crew, "Siphoner Drain Tick Interval", 2.0, 0.5, 10.0, 0.5, SIPHONER.below());
    CLOSER.on_off(1465, crew, "Siphoner Drain Stronger When Closer", true, SIPHONER.below());
    WARN.on_off(1466, crew, "Drained Impostor Sees A Warning", true, SIPHONER.below());
    SABOTAGE.on_off(1467, crew, "Siphoner Also Drains Sabotage Power", true, SIPHONER.below());
    HOLD.number(1468, crew, "Sabotage Blocked While Draining (sec)", 8.0, 1.0, 30.0, 1.0, With { parent: Some(SABOTAGE.opt()), ..With::NONE });
    SECONDS.number(1550, crew, "Siphoner Drain Duration", 10.0, 3.0, 30.0, 1.0, SIPHONER.below());
    COOLDOWN.number(1469, crew, "Siphoner Drain Cooldown", 20.0, 5.0, 60.0, 2.5, SIPHONER.below());
    BUTTON.open();
}

fn switch(on: bool) { SIPHONER.send(SWITCH, |w| w.Write_Byte(on as u8)); switched(on); }
fn switched(on: bool) {
    ON.set(on);
    if !on { LAST.set(0.0); }
    if SIPHONER.mine() { if on { &START } else { &STOP }.play_private(0.6); }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    match what {
        SWITCH => { let on = r.ReadBoolean(); if net::require_owner_or_host(sender, SIPHONER.holder().unwrap_or(PlayerControl::NULL), "Siphoner.Switch") { switched(on); } }
        DRAIN => { let (id, seconds) = (r.ReadByte(), r.ReadSingle()); if net::require_host(sender, "Siphoner.Drain") { drained(id, seconds); } }
        HOLD_SABOTAGE => { let seconds = r.ReadSingle(); if net::require_host(sender, "Siphoner.Hold") { hold(seconds); } }
        _ => {}
    }
}
/// On the screen of the Impostor. The Vampire bites with a button of his own.
fn drained(id: u8, seconds: f32) {
    let Some(me) = now::me().filter(|m| m.PlayerId() == id) else { return };
    me.SetKillTimer(me.killTimer() + seconds);
    if Vampire::vampire().same(me) { let b = HudManagerStartPatch::vampireKillButton(); if !b.is_null() { b.set_Timer(b.MaxTimer().min(b.Timer().max(0.0) + seconds)); } }
    if WARN.bool() { SoundEffectsManager::play("vampireBite", 0.8, false, false); }
}
/// Forgotten Fixes shows it at the sabotage button.
fn hold(seconds: f32) { host::set_data("TORMods.SiphonerSabotageBlockUntil", &Managed::float(engine::time() + seconds)); }

il2::every_frame! { DRAINS @8; while { ON.get() } {
    ring();
    stay();
    if !now::am_host() || now::meeting_or_exile() || engine::time() - LAST.get() < EVERY.num() { return; }
    let Some(s) = SIPHONER.living() else { return };
    LAST.set(engine::time());
    let (here, range) = (s.GetTruePosition(), RANGE.num());
    let mut any = false;
    for p in now::players().into_iter().filter(|p| net::alive(*p) && role::is_impostor(*p)) {
        let far = (p.GetTruePosition() - here).magnitude();
        if far > range { continue; }
        any = true;
        let seconds = PENALTY.num() * if CLOSER.bool() { (2.0 - far / range.max(0.01)).clamp(1.0, 2.0) } else { 1.0 };
        SIPHONER.send(DRAIN, |w| { w.Write_Byte(p.PlayerId()); w.Write_Single(seconds); });
        drained(p.PlayerId(), seconds);
    }
    if any && SABOTAGE.bool() {
        let seconds = HOLD.num();
        if let Some(s) = sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage) { if s.Timer() < seconds { s.set_Timer(seconds); } }
        SIPHONER.send(HOLD_SABOTAGE, |w| w.Write_Single(seconds));
        hold(seconds);
    }
} }

// ---- the ring around him, for himself only

const DOTS: usize = 14;
static RING: MainCell<RefCell<Option<(Gc<GameObject>, Vec<fx::Part>)>>> = MainCell::new(RefCell::new(None));
fn hide() { if let Some((go, _)) = RING.borrow_mut().take() { if go.alive() { UObject::Destroy(*go); } } }
fn ring() {
    let Some(me) = now::me().filter(|_| SIPHONER.mine_alive() && !now::meeting_or_exile()) else { return hide() };
    if RING.borrow().as_ref().is_none_or(|r| !r.0.alive()) { let go = fx::root("SiphonerRangeRing", me.GetTruePosition(), -1.3); stream::hide(go); let dots = fx::parts(go, DOTS, |_| fx::dot()); *RING.borrow_mut() = Some((Gc::new(go), dots)); }
    let (ring, at, t) = (RING.borrow(), me.GetTruePosition(), engine::time());
    let Some((go, dots)) = ring.as_ref() else { return };
    go.transform().set_position(v3(at.x, at.y, -1.3));
    let r = RANGE.num().max(0.1) * (0.94 + 0.06 * (t * 3.0).sin());
    for (i, d) in dots.iter().enumerate() {
        let a = i as f32 / DOTS as f32 * std::f32::consts::TAU + t * 0.5;
        d.at(v3(a.cos() * r, a.sin() * r, 0.0));
        d.scale(0.15);
        d.tint(CYAN.alpha(0.30 + 0.14 * (t * 5.0 + i as f32 * 2.1).sin().abs()));
    }
}
// the drain has ended: the ring goes with the next look
il2::every_frame! { OVER @16; while { !ON.get() && RING.borrow().is_some() } { hide(); } }
