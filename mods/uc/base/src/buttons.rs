//! Buttons of roles on the grid of The Other Roles.
//! ```ignore
//! static BUTTON: Button = Button::new(Spec {
//!     click: vanish, shown: || SCOUT.mine_alive(), usable: || buttons::i_can_move(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::upperRowLeft, key: KeyCode::F,
//!     cooldown: || COOLDOWN.num(), effect: Some((|| SECONDS.num(), appear)), ..Spec::NONE });
//! // in create_options():  BUTTON.open();
//! ```
//! The button is built with every new HUD, starts with `first` seconds, and gets its full cooldown after a meeting. `effect`: seconds and what
//! happens at their end; then the cooldown starts by itself. Without an effect the click calls `BUTTON.restart()` itself when it did something.
//! A role that lies on another one (modifiers) puts `free_place: true`: it takes the first place that is free right now.
use crate::prelude::*;
use il2::hook::Count;
pub use tor::CustomButton_ButtonPositions as Grid;
use tor::CustomButton;

#[derive(Clone, Copy)]
pub struct Spec {
    pub click: fn(), pub shown: fn() -> bool, pub usable: fn() -> bool,
    /// Every button after a meeting. None: the cooldown starts.
    pub meeting_ends: Option<fn()>,
    pub icon: Option<&'static Icon>,
    /// Shown when `icon` is not there.
    pub fallback: fn() -> Sprite,
    /// Plays while the button can be used.
    pub frames: Option<&'static common::assets::Frames>,
    pub at: fn() -> Vector3, pub free_place: bool, pub key: KeyCode,
    /// Key of the text below, "" for none.
    pub text: &'static str,
    pub cooldown: fn() -> f32, pub first: fn() -> f32,
    pub effect: Option<(fn() -> f32, fn())>,
    /// Gives the role away: not in the stream window.
    pub private: bool,
}
impl Spec {
    pub const NONE: Spec = Spec {
        click: || (), shown: || false, usable: i_can_move, meeting_ends: None, icon: None, fallback: || Sprite::NULL, frames: None, at: Grid::lowerRowRight, free_place: false, key: KeyCode::F, text: "",
        cooldown: || 0.0, first: || 10.0, effect: None, private: true,
    };
}
/// The picture of the kill button, for a role without one of its own.
pub fn kill_picture() -> Sprite { now::hud().and_then(|h| h.KillButton().live()).and_then(|k| k.graphic().live()).map_or(Sprite::NULL, |g| g.sprite()) }
pub fn i_can_move() -> bool { now::me().is_some_and(|p| p.CanMove()) }

pub struct Button { spec: Spec, b: MainCell<RefCell<Option<CustomButton>>>, object: MainCell<Held<GameObject>>, ready_since: MainCell<Cell<Option<f32>>>, frame: MainCell<Cell<usize>>, count: Count }
static ALL: MainCell<RefCell<Vec<&'static Button>>> = MainCell::new(RefCell::new(Vec::new()));
extern "C" fn click(b: usize) { let b = of(b); b.count.run(b.name(), (), b.spec.click) }
extern "C" fn shown(b: usize) -> i32 { let b = of(b); b.count.run(b.name(), false, b.spec.shown) as i32 }
extern "C" fn usable(b: usize) -> i32 { let b = of(b); b.count.run(b.name(), false, b.spec.usable) as i32 }
extern "C" fn after_meeting(b: usize) { let b = of(b); b.count.run(b.name(), (), || match b.spec.meeting_ends { Some(f) => f(), None => { b.end_effect(); b.restart(); } }) }
extern "C" fn effect_over(b: usize) { let b = of(b); b.count.run(b.name(), (), || { b.restart(); if let Some((_, end)) = b.spec.effect { end(); } }) }
fn of(b: usize) -> &'static Button { unsafe { &*(b as *const Button) } }

impl Button {
    pub const fn new(spec: Spec) -> Button { Button { spec, b: MainCell::new(RefCell::new(None)), object: MainCell::new(Held::new(GameObject::NULL)), ready_since: MainCell::new(Cell::new(None)), frame: MainCell::new(Cell::new(usize::MAX)), count: Count::new() } }
    fn name(&self) -> &'static str { if self.spec.text.is_empty() { "role button" } else { self.spec.text } }
    /// Once, when the mod loads.
    pub fn open(&'static self) { ALL.borrow_mut().push(self) }
    fn build(&'static self, hud: HudManager) {
        let s = &self.spec;
        let icon = s.icon.map_or(Sprite::NULL, |i| i.get()).live().unwrap_or_else(s.fallback);
        let id = self as *const Button as usize;
        let (click, shown, usable, meeting) = (host::action(click, id), host::func_bool(shown, id), host::func_bool(usable, id), host::action(after_meeting, id));
        let (at, key, text) = ((s.at)(), if s.key == KeyCode::None { None } else { Some(s.key.0) }, if s.text.is_empty() { String::new() } else { tr(s.text) });
        let b = match s.effect {
            Some((seconds, _)) => CustomButton::new_Action_Func_Func_Action_Sprite_Vector3_HudManager_Nullable_Boolean_Single_Action_Boolean_String(&click, &shown, &usable, &meeting, icon, at, hud, key, true, seconds(), &host::action(effect_over, id), false, text.as_str()),
            None => CustomButton::new(&click, &shown, &usable, &meeting, icon, at, hud, key, false, text.as_str()),
        };
        b.set_MaxTimer((s.cooldown)());
        b.set_Timer((s.first)());
        let go = b.actionButtonGameObject();
        if s.private { stream::hide(go); }
        self.object.set(go);
        self.ready_since.set(None);
        self.frame.set(usize::MAX);
        crate::facade::button(s.text, &b);
        *self.b.borrow_mut() = Some(b);
    }
    /// The button itself. None before there is a HUD.
    pub fn get(&self) -> Option<CustomButton> { self.b.borrow().clone() }
    fn with<R>(&self, f: impl FnOnce(&CustomButton) -> R) -> Option<R> { self.get().map(|b| f(&b)) }
    /// On screen right now.
    pub fn visible(&self) -> bool { engine::active_self(self.object.get()) }
    pub fn timer(&self) -> f32 { self.with(|b| b.Timer()).unwrap_or(0.0) }
    pub fn set_timer(&self, seconds: f32) { self.with(|b| b.set_Timer(seconds)); }
    /// The cooldown from now on, without starting it.
    pub fn set_cooldown(&self, seconds: f32) { self.with(|b| b.set_MaxTimer(seconds)); }
    pub fn restart(&self) { self.with(|b| b.set_Timer(b.MaxTimer())); }
    pub fn effect_runs(&self) -> bool { self.with(|b| b.isEffectActive()).unwrap_or(false) }
    /// Ends a running effect and starts the cooldown. What `effect` says about the end does not happen.
    pub fn end_effect(&self) {
        self.with(|b| if b.isEffectActive() {
            b.set_isEffectActive(false);
            b.set_Timer(b.MaxTimer());
            if let Some(a) = b.actionButton().live() { a.cooldownTimerText().set_color(Palette::EnabledColor()); }
        });
    }
    /// The effect did not happen after all or lasts another time: call it in the click.
    pub fn set_effect(&self, seconds: f32) { self.with(|b| { b.set_HasEffect(seconds > 0.0); b.set_EffectDuration(seconds); }); }
    pub fn label(&self, text: &str) { self.with(|b| if !b.buttonText().is(text) { b.set_buttonText(text) }); }
    /// How often it can still be used, behind its text. (The number in the corner, `SetUsesRemaining`, does not exist on the button The Other Roles copies.)
    pub fn uses(&self, left: i32) { self.label(&format!("{} {left}", tr(self.spec.text))); }
    pub fn picture(&self, s: Sprite) { self.with(|b| b.set_Sprite(s)); }
    pub fn place(&self, at: Vector3) { self.with(|b| b.set_PositionOffset(at)); }

    fn turn(&self, b: &CustomButton, t: f32) {
        if self.spec.free_place { free_place(b); }
        let Some(frames) = self.spec.frames else { return };
        // The Other Roles has already asked whether it can be used and made it grey
        let ready = b.Timer() <= 0.0 && !b.isEffectActive() && { let m = b.actionButtonMat(); !m.alive() || m.GetFloat_Int32(CustomButton::Desat()) < 0.5 };
        if !ready { self.ready_since.set(None); }
        let since = if ready { let s = self.ready_since.get().unwrap_or(t); self.ready_since.set(Some(s)); t - s } else { 0.0 };
        let i = (since * FPS) as usize % frames.count();
        if i == self.frame.get() { return; }
        let s = frames.get(i);
        if s.alive() { b.set_Sprite(s); self.frame.set(i); }
    }
}
const FPS: f32 = 14.0;
patch! { HUD = HudManager::M_Start, (this: HudManager); postfix @LOW {
    let l = ALL.borrow().clone();
    for b in l { if let Err(e) = guard(|| b.build(this)) { error!("[Buttons] {}: {e}", b.spec.text); } }
} }
every_frame! { ANIMATE @2; {
    if !now::in_round() { return; }
    let t = engine::time();
    let mut i = 0;
    loop {
        let Some(b) = ALL.borrow().get(i).copied() else { return };
        i += 1;
        if b.spec.frames.is_none() && !b.spec.free_place { continue; }
        if b.visible() { if let Some(c) = b.get() { b.turn(&c, t); } }
    }
} }

// ---- a place that is free

fn same(a: Vector3, b: Vector3) -> bool { (a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() < 0.25 }
/// Where buttons stand right now, those of the game as well: they are no CustomButtons but share the grid.
fn taken(b: &CustomButton) -> Vec<Vector3> {
    let mut l: Vec<Vector3> = CustomButton::buttons().to_vec().iter().filter(|x| !x.is_null() && !x.same(b) && !x.mirror() && engine::active_self(x.actionButtonGameObject())).map(|x| x.PositionOffset()).collect();
    let Some(hud) = now::hud() else { return l };
    let Some(anchor) = hud.UseButton().live().map(|u| u.transform().localPosition()) else { return l };
    let vanilla: [ActionButton; 5] = [hud.ImpostorVentButton().up(), hud.SabotageButton().up(), hud.AbilityButton().up(), hud.PetButton().up(), hud.KillButton().up()];
    l.extend(vanilla.into_iter().filter(|v| v.alive() && v.isActiveAndEnabled()).map(|v| v.transform().localPosition() - anchor));
    l
}
/// Another button stands there right now.
pub fn occupied(b: &Button, at: Vector3) -> bool { b.get().is_some_and(|b| taken(&b).iter().any(|t| same(*t, at))) }
/// Moves a visible button to the first place where no other one stands.
pub fn free_place(b: &CustomButton) {
    let l = taken(b);
    let places = [Grid::lowerRowRight, Grid::lowerRowCenter, Grid::lowerRowLeft, Grid::upperRowLeft, Grid::upperRowCenter, Grid::upperRowFarLeft].map(|f| f());
    let to = places.into_iter().find(|p| !l.iter().any(|t| same(*t, *p))).unwrap_or_else(|| Grid::highRowRight() + v3(0.0, 0.6, 0.0));
    if !same(b.PositionOffset(), to) { b.set_PositionOffset(to); }
}

// The label is a copy of the one on the kill button and brings its translator along, which writes "KILL" whenever the button is switched on.
patch! { LABELS = HudManager::M_Start, (this: HudManager); postfix @LAST {
    for b in CustomButton::buttons().to_vec() {
        let Some(label) = (if b.is_null() { None } else { b.actionButtonLabelText().live() }) else { continue };
        if let Some(t) = label.gameObject().get::<TextTranslatorTMP>().live() { t.set_enabled(false); }
    }
} }

il2::on_test! {
    // press <part of the key of its text>: clicks it when The Other Roles would let him; then its time and what it says
    "press" => |a| {
        let Some(b) = ALL.borrow().iter().copied().find(|b| b.spec.text.contains(a.first().copied().unwrap_or("?"))) else { return "no such button".into() };
        let Some(c) = b.get() else { return "not built".into() };
        let (shown, usable, before) = ((b.spec.shown)(), (b.spec.usable)(), b.timer());
        if shown && usable { (b.spec.click)(); }
        format!("shown {shown} visible {} usable {usable} timer {before:.1} -> {:.1} at {:?} says {:?} picture {}", b.visible(), b.timer(), c.PositionOffset(), c.buttonText().to_string(), c.Sprite().alive())
    };
    // press_all: every button that he has and may use right now, without the bet of the Gambler (its window covers the others)
    "press_all" => |_| {
        let mut done = vec![];
        for b in ALL.borrow().clone() { if b.get().is_some() && !b.spec.text.contains("gambler") && (b.spec.shown)() { b.set_timer(0.0); let can = (b.spec.usable)(); if can { (b.spec.click)(); } done.push(format!("{}{}", b.spec.text, if can { "" } else { " -" })); } }
        done.join(" ")
    };
    // cool <key>: no more waiting
    "cool" => |a| { for b in ALL.borrow().iter().filter(|b| b.spec.text.contains(a.first().copied().unwrap_or("?"))) { b.set_timer(0.0); } String::new() };
    // kill <killer> <victim>, by the host
    "kill" => |a| {
        let p: Vec<_> = a.iter().filter_map(|i| i.parse().ok()).filter_map(now::player).collect();
        let [k, v] = p[..] else { return "kill <killer> <victim>".into() };
        k.RpcMurderPlayer(v, true);
        format!("dead {}", now::dead(v))
    };
    // put <player> <to player> <dx> <dy>
    "put" => |a| {
        let (Some(p), Some(to)) = (a.first().and_then(|i| i.parse().ok()).and_then(now::player), a.get(1).and_then(|i| i.parse().ok()).and_then(now::player)) else { return "no player".into() };
        let n = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        // the players of the test do not listen to messages about their place
        p.transform().set_position(to.transform().position() + v3(n(2), n(3), 0.0));
        let at = p.GetTruePosition();
        format!("{:.2} {:.2} {:?}", at.x, at.y, places::room_at(at))
    };
    // who <player>: alive, impostor, kill timer
    "who" => |a| { let Some(p) = a.first().and_then(|i| i.parse().ok()).and_then(now::player) else { return "no player".into() }; format!("dead {} impostor {} kill timer {:.1} speed {:.2}", now::dead(p), role::is_impostor(p), p.killTimer(), p.MyPhysics().TrueSpeed()) };
}
