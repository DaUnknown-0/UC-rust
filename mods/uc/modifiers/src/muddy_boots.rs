//! Muddy Boots (modifier): the carrier leaves prints that everybody can see for some seconds. Every client lays them by itself.
use uc_base::prelude::*;

pub static MUDDY_BOOTS: Role = Role::new(Def {
    key: "muddyboots", module: 200, color: Color::rgb(0.55, 0.38, 0.20), base: RoleId(239), candidate: |p| crate::may_be(WHO.sel(), p), on_set: |_, _| S.last.set(None), on_reset: || { S.last.set(None); wipe(); }, ..Def::MODIFIER
});
const MUD: Color = Color::new(0.33, 0.22, 0.11, 0.9);
const STEP: f32 = 0.32;
const SIDE: f32 = 0.07;
static WHO: Opt = Opt::new();
static STAY: Opt = Opt::new();
struct Print { r: Gc<SpriteRenderer>, born: f32 }
/// `free`: prints that faded and wait for the next step.
struct State { last: Cell<Option<Vector2>>, left: Cell<bool>, live: RefCell<Vec<Print>>, free: RefCell<Vec<Gc<SpriteRenderer>>> }
static S: MainCell<State> = MainCell::new(State { last: Cell::new(None), left: Cell::new(false), live: RefCell::new(Vec::new()), free: RefCell::new(Vec::new()) });
static PICTURE: MainCell<Held<Sprite>> = MainCell::new(Held::new(Sprite::NULL));

pub fn create_options() {
    MUDDY_BOOTS.options(1880, 4.0);
    WHO.choice_from(1882, Kind::Modifier, "Muddy Boots Can Be", crate::WHO, 2, MUDDY_BOOTS.below());
    STAY.number(1883, Kind::Modifier, "Boot Prints Stay For (s)", 6.0, 2.0, 15.0, 1.0, MUDDY_BOOTS.below());
}
fn picture() -> Sprite {
    if !PICTURE.get().alive() { PICTURE.set(tor::Helpers::loadSpriteFromResources("TheOtherRoles.Resources.Footprint.png", 600.0, true)); }
    PICTURE.get()
}
fn lay(at: Vector2, way: Vector2) {
    if !picture().alive() { return; }
    let used = S.free.borrow_mut().pop().map(|r| r.get()).filter(|r| r.alive());
    let r = used.unwrap_or_else(|| {
        let go = GameObject::named("UC_MudPrint");
        go.set_layer(8);
        UObject::DontDestroyOnLoad(go);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(picture());
        r
    });
    let left = S.left.replace(!S.left.get());
    let at = at + v2(-way.y, way.x) * if left { SIDE } else { -SIDE } + v2(0.0, -0.28);
    let t = r.transform();
    t.SetPositionAndRotation(v3(at.x, at.y, at.y / 1000.0 + 0.0012), Quaternion::euler_z(way.y.atan2(way.x).to_degrees() - 90.0));
    t.set_localScale(v3(1.0, 1.3, 1.0));
    r.set_color(MUD);
    r.gameObject().SetActive(true);
    S.live.borrow_mut().push(Print { r: Gc::new(r), born: engine::time() });
}
/// How much of the colour is left: whole for the first half of the time.
fn strength(age: f32) -> f32 { if age < 0.5 { 1.0 } else { (1.0 - (age - 0.5) * 2.0).max(0.0) } }
fn fade() {
    let (t, stay) = (engine::time(), STAY.num().clamp(1.0, 30.0));
    S.live.borrow_mut().retain(|p| {
        let r = p.r.get();
        if !r.alive() { return false; }
        let age = (t - p.born) / stay;
        if age < 1.0 { r.set_color(MUD.alpha(MUD.a * strength(age))); return true; }
        r.gameObject().SetActive(false);
        S.free.borrow_mut().push(Gc::new(r));
        false
    });
}
fn wipe() { for p in S.live.take() { let r = p.r.get(); if r.alive() { r.gameObject().SetActive(false); S.free.borrow_mut().push(Gc::new(r)); } } }
fn leaves_prints(p: PlayerControl) -> bool {
    let ninja = tor::Ninja::isInvisble() && p.same(tor::Ninja::ninja());
    net::alive(p) && !p.inVent() && p.Visible() && !ninja && !now::meeting_or_exile()
}
every_frame! { TICK; while { MUDDY_BOOTS.active() || !S.live.borrow().is_empty() } {
    if now::meeting() { wipe(); }
    fade();
    let Some(p) = MUDDY_BOOTS.holder() else { return };
    if !leaves_prints(p) { return S.last.set(None); }
    let at = p.transform().position().xy();
    let Some(last) = S.last.get() else { return S.last.set(Some(at)) };
    let far = at.distance(last);
    // farther than any step: a vent or a teleport
    if far > 3.0 { return S.last.set(Some(at)); }
    if far < STEP { return; }
    lay(at, (at - last) * (1.0 / far));
    S.last.set(Some(at));
} }

il2::on_test! {
    "mud" => |_| format!("live {} free {}", S.live.borrow().len(), S.free.borrow().len());
}

#[cfg(test)]
mod tests {
    #[test]
    fn prints_fade_in_the_second_half() { assert_eq!([0.0, 0.49, 0.75, 1.0].map(super::strength), [1.0, 1.0, 0.5, 0.0]); }
}
