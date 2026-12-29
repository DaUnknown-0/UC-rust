//! The Scout (Crewmate): for some seconds he is hard to see, fast, and the lights do not hinder him.
use uc_base::prelude::*;
use uc_base::vision::{self, Stage};

pub static SCOUT: Role = Role::new(Def { key: "scout", module: 203, color: TEAL, draft: 212, on_set: |_, _| clear(), on_reset: clear, on_message: receive, ..Def::CREW });
const TEAL: Color = Color::rgb(0.25, 0.85, 0.70);
static SECONDS: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static FASTER: Opt = Opt::new();
static VISIBLE: Opt = Opt::new();
static WHOOSH: Cue = Cue::new("scout_whoosh", asset!("scout_whoosh.ogg"));
static ICON: Icon = Icon::new(asset!("scout_transparent.png"), 115.0);
static LOOP: Frames = art::frames("anim.scout_transparent_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: begin, shown: || SCOUT.mine_alive(), usable: || buttons::i_can_move() && !S.on.get(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::lowerRowCenter, key: KeyCode::F, text: "uc.ui.scout.button_scout",
    cooldown: || COOLDOWN.num(), meeting_ends: Some(|| if SCOUT.mine() { if S.on.get() { end() } else { BUTTON.restart() } }), ..Spec::NONE
});
const BEGIN: u8 = 1;
const END: u8 = 2;
const ALPHA: u8 = 3;
/// `to`: how visible the others shall see him, `now`: how visible he is on this client, None: not written since the last change.
struct State { on: Cell<bool>, until: Cell<f32>, to: Cell<f32>, now: Cell<f32>, written: Cell<Option<f32>> }
static S: MainCell<State> = MainCell::new(State { on: Cell::new(false), until: Cell::new(0.0), to: Cell::new(1.0), now: Cell::new(1.0), written: Cell::new(None) });

pub fn create_options() {
    SCOUT.options(1530, 6.0);
    SECONDS.number(1532, Kind::Crewmate, "Scout Ability Duration", 10.0, 5.0, 30.0, 1.0, SCOUT.below());
    COOLDOWN.number(1533, Kind::Crewmate, "Scout Ability Cooldown", 25.0, 10.0, 60.0, 1.0, SCOUT.below());
    FASTER.number(1534, Kind::Crewmate, "Scout Speed Multiplier", 1.5, 1.0, 2.5, 0.25, SCOUT.below());
    VISIBLE.number(1535, Kind::Crewmate, "Scout Transparency (%)", 30.0, 0.0, 100.0, 10.0, SCOUT.below());
    BUTTON.open();
    speed::add(|| S.on.get(), |p| if SCOUT.is(p) { FASTER.num() } else { 1.0 });
    vision::add(|| S.on.get(), Stage::Full(|p, _| SCOUT.is(p) && net::alive(p)));
}
fn on(on: bool) { if S.on.replace(on) != on { uc_base::mirror!("Scout|abilityActive", on => bool); } }
fn clear() { on(false); S.until.set(0.0); S.to.set(1.0); S.now.set(1.0); S.written.set(None); }

/// Only he hears and sees it: a sound at his place would tell others where he is, through walls.
fn whoosh(volume: f32) { if let Some(p) = SCOUT.holder().filter(|_| SCOUT.mine()) { let at = p.GetTruePosition(); WHOOSH.play_at(at, volume); fx::poof(at, TEAL); } }
fn begin() { if !S.on.get() { SCOUT.send(BEGIN, |_| ()); began(); } }
fn began() {
    on(true);
    S.until.set(engine::time() + SECONDS.num());
    whoosh(0.7);
    if SCOUT.mine() {
        let a = (VISIBLE.num() / 100.0).clamp(0.0, 1.0);
        SCOUT.send(ALPHA, |w| w.Write_Single(a));
        S.to.set(a);
    }
}
fn end() { SCOUT.send(END, |_| ()); ended(); }
uc_base::answers! { "clean.scout" => |_| { if S.on.get() { end(); } String::new() }; }
fn ended() {
    on(false);
    whoosh(0.4);
    if SCOUT.mine() { S.now.set(1.0); }
    BUTTON.restart();
    S.to.set(1.0);
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let alpha = if what == ALPHA { r.ReadSingle() } else { 1.0 };
    if !net::require_owner_or_host(sender, SCOUT.holder().unwrap_or(PlayerControl::NULL), "Scout") { return; }
    match what { BEGIN => began(), END => ended(), ALPHA => S.to.set(alpha), _ => {} }
}
il2::every_frame! { FADE @8; while { SCOUT.active() } {
    let Some(p) = SCOUT.holder() else { return };
    // the host ends it for a Scout who has left
    if S.on.get() && engine::time() >= S.until.get() && (SCOUT.mine() || now::am_host()) { end(); }
    if S.on.get() { BUTTON.set_timer((S.until.get() - engine::time()).max(0.0)); }
    let a = fx::lerp(S.now.get(), S.to.get(), engine::delta_time() * 8.0);
    S.now.set(a);
    let near = |x: f32| (x - 1.0).abs() < 1e-3;
    // fully visible and written once: from here on his looks belong to the others again
    if near(a) && S.written.get().is_some_and(near) { return; }
    S.written.set(Some(if near(a) { 1.0 } else { a }));
    looks::set_alpha(p, if near(a) { 1.0 } else { a });
    stay();
} }
