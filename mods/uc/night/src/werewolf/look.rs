//! How the beast looks: a dark shape for half a second, then the costume; back the same way. Red smoke at every change, a ring of blood where he kills.
use super::WEREWOLF;
use uc_base::looks::{all_alike, WEREWOLF_HAT};
use uc_base::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Look { Own, ToWolf, Wolf, ToMan }
struct State { look: Cell<Look>, until: Cell<f32>, retry: Cell<f32>, who: Held<PlayerControl> }
static S: MainCell<State> = MainCell::new(State { look: Cell::new(Look::Own), until: Cell::new(0.0), retry: Cell::new(0.0), who: Held::new(PlayerControl::NULL) });
pub fn as_wolf() -> bool { S.look.get() == Look::Wolf }

fn wear(name: &str, hat: &str) { if let Some(p) = S.who.get().live().filter(|_| !all_alike()) { tor::Helpers::setLook(p, name, 6, hat, "", "", "", true); } }
fn wolf() { if let Some(p) = S.who.get().live() { wear(&people::name(p), WEREWOLF_HAT); } }
pub fn to_wolf(p: PlayerControl) {
    S.who.set(p);
    S.look.set(Look::ToWolf);
    S.until.set(engine::time() + 0.55);
    wear("", "");
}
pub fn to_man() {
    let Some(p) = S.who.get().live() else { return S.look.set(Look::Own) };
    S.look.set(Look::ToMan);
    S.until.set(engine::time() + 0.35);
    wear("", "");
    super::plain_size(p);
}
pub fn clear() {
    let p = S.who.get();
    S.who.set(PlayerControl::NULL);
    if S.look.replace(Look::Own) != Look::Own && p.alive() { looks::undress(p); super::plain_size(p); }
}
il2::every_frame! { LOOK @4; while { S.look.get() != Look::Own } {
    stay();
    let (p, t) = (S.who.get(), engine::time());
    if !p.alive() || now::data(p).is_none_or(|d| d.IsDead() || d.Disconnected()) { return clear(); }
    match S.look.get() {
        Look::ToWolf => if t >= S.until.get() { S.look.set(Look::Wolf); wolf(); },
        Look::Wolf => if t >= S.retry.get() { S.retry.set(t + 0.5); if !all_alike() && !looks::wears(p, WEREWOLF_HAT) { wolf(); } },
        Look::ToMan => if t >= S.until.get() { clear(); },
        Look::Own => {}
    }
} }
// Nobody reads his name while he is the beast, only the dead. The Other Roles writes it anew in every frame.
patch! { NO_NAME = HudManager::M_Update, (this: HudManager); while { S.look.get() != Look::Own } postfix @LOW {
    if now::i_am_dead() || WEREWOLF.mine() { return; }
    if let Some(n) = S.who.get().live().and_then(|p| p.cosmetics().live()).and_then(|c| c.nameText().live()) { if !n.text().to_string().is_empty() { n.set_text(""); } }
} }

static SMOKE: Icon = Icon::new(asset!("werewolf_form.png"), 256.0);
pub(crate) static RING: Icon = Icon::new(asset!("werewolf_bloodring.png"), 200.0);
pub fn flare(at: Vector2, life: f32) {
    fx::burst(fx::Burst { name: "WerewolfFlare", at, life, count: 1, sprite: |_| SMOKE.get(), private: WEREWOLF.mine(), ..fx::Burst::NONE }, |parts, t, _| {
        let Some(p) = parts.first() else { return };
        p.scale(0.6 + 0.9 * t);
        p.tint(Color::WHITE.alpha(if t < 0.25 { t / 0.25 } else { 1.0 - (t - 0.25) / 0.75 } * 0.9));
    });
}
struct Ring { go: Gc<GameObject>, part: fx::Part, from: f32 }
static RINGS: MainCell<RefCell<Vec<Ring>>> = MainCell::new(RefCell::new(Vec::new()));
/// Lies there until the next meeting.
pub fn ring(at: Vector2) {
    let go = fx::root("WerewolfBloodRing", at, at.y / 1000.0 + 0.002);
    let Some(part) = fx::parts(go, 1, |_| RING.get()).pop() else { return };
    part.tint(Color::WHITE.alpha(0.0));
    RINGS.borrow_mut().push(Ring { go: Gc::new(go), part, from: engine::time() });
}
pub fn clear_rings() { for r in RINGS.take() { if let Some(go) = r.go.live() { UObject::Destroy(go); } } }
il2::every_frame! { BLOOM @8; while { RINGS.borrow().iter().any(|r| engine::time() - r.from < 0.6) } {
    stay();
    let t = engine::time();
    for r in RINGS.borrow().iter() {
        let k = ((t - r.from) / 0.45).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - k) * (1.0 - k);
        r.part.tint(Color::WHITE.alpha(0.85 * ease));
        r.part.scale(0.55 + 0.45 * ease);
    }
} }
on_load! { round::on_clear("WerewolfLook", || { clear(); clear_rings(); }); }
