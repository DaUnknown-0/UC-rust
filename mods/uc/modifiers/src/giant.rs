//! Giant (modifier): larger, slower, and sees further. The collider keeps its size, so he fits through every door.
use uc_base::prelude::*;
use uc_base::vision::Stage;

pub static GIANT: Role = Role::new(Def {
    key: "giant", module: 229, color: Color::rgb(0.62, 0.50, 0.36), base: RoleId(236), candidate: |p| crate::may_be(WHO.sel(), p), on_set: |p, _| {
        let old = LAST.get();
        if old.alive() && !p.is_some_and(|p| p.same(old)) { normal(old); }
        LAST.set(p.unwrap_or(PlayerControl::NULL));
    }, on_reset: || { normal(LAST.get()); LAST.set(PlayerControl::NULL); }, ..Def::MODIFIER
});
/// To give him his size back when the role goes.
static LAST: MainCell<Held<PlayerControl>> = MainCell::new(Held::new(PlayerControl::NULL));
static WHO: Opt = Opt::new();
static SIZE: Opt = Opt::new();
static SPEED: Opt = Opt::new();
static SIGHT: Opt = Opt::new();
/// How large The Other Roles draws everybody.
const PLAIN: f32 = 0.7;

pub fn create_options() {
    GIANT.options(1763, 4.0);
    WHO.choice_from(1765, Kind::Modifier, "Giant Can Be", crate::WHO, 2, GIANT.below());
    SIZE.number_from(1766, Kind::Modifier, "Giant Size", &[1.1, 1.2, 1.3, 1.4, 1.5, 1.6], 2, GIANT.below());
    SPEED.number(1767, Kind::Modifier, "Giant Speed (%)", 85.0, 60.0, 100.0, 5.0, GIANT.below());
    SIGHT.number(1768, Kind::Modifier, "Giant Vision (%)", 125.0, 100.0, 175.0, 5.0, GIANT.below());
}
on_load! {
    speed::add(|| GIANT.active(), |p| if GIANT.is(p) { (SPEED.num() / 100.0).clamp(0.3, 1.0) } else { 1.0 });
    vision::add(|| GIANT.active(), Stage::Wider(|p, info| if GIANT.is(p) && !info.IsDead() { (SIGHT.num() / 100.0).clamp(1.0, 2.0) } else { 1.0 }));
}
fn size(p: PlayerControl, scale: f32) {
    p.transform().set_localScale(v3(scale, scale, 1.0));
    let c: CircleCollider2D = p.Collider().cast();
    if c.alive() { c.set_radius(tor::Mini::defaultColliderRadius * PLAIN / scale); }
}
fn normal(p: PlayerControl) { if p.alive() { size(p, PLAIN); } }
/// He himself, unless he looks like somebody else, and whoever looks like him.
fn drawn(p: PlayerControl) -> bool {
    let Some(giant) = GIANT.holder() else { return false };
    let morphed = tor::Morphling::morphTimer() > 0.0 && p.same(tor::Morphling::morphling());
    if GIANT.is(p) { return !morphed && !ports::disguised(p); }
    morphed && giant.same(tor::Morphling::morphTarget()) || ports::wears_skin_of(p, GIANT.id())
}
patch! { SCALE = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { GIANT.active() } postfix @LOW {
    if drawn(this) && tor::Camouflager::camouflageTimer() <= 0.0 && !now::mushroom_mixup() { size(this, PLAIN * SIZE.num().clamp(1.0, 2.0)); }
} }

il2::on_test! {
    "giant" => |_| match GIANT.holder() {
        Some(p) => { let c: CircleCollider2D = p.Collider().cast(); format!("scale {:.3} radius {:.4} drawn {}", p.transform().localScale().x, c.radius(), drawn(p)) }
        None => "nobody".into(),
    };
}
