//! After the bolt of the Hunter his body is the dead beast in its blood, not a crewmate cut in half.
use super::{look, silver, WEREWOLF};
use uc_base::prelude::*;

static ENABLED: Opt = Opt::new();
pub fn create_options() { ENABLED.on_off(1526, Kind::Impostor, "Werewolf Leaves Its Own Corpse", true, WEREWOLF.below()); }
const SIZE: f32 = 4.8;
const LIFT: f32 = 0.448;
/// Where, how big and how far turned.
const POOLS: [(f32, f32, f32, f32); 4] = [(0.0, -0.36, 0.58, 0.0), (-0.44, -0.42, 0.34, 118.0), (0.46, -0.40, 0.30, -74.0), (0.10, -0.18, 0.24, 203.0)];
/// What was laid on his body.
static OURS: MainCell<Held<GameObject>> = MainCell::new(Held::new(GameObject::NULL));
pub fn reset() { OURS.set(GameObject::NULL); }

fn hide(b: DeadBody, but: Option<Transform>) { for r in b.gameObject().all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive()) { if but.is_none_or(|o| !r.transform().IsChildOf(o)) { r.set_enabled(false); } } }
il2::every_frame! { BODY @8; while { silver::dying() || silver::carcass().is_some() } {
    if !ENABLED.bool() || !now::player(WEREWOLF.id()).is_some_and(now::dead) { return; }
    let Some(b) = places::bodies().into_iter().find(|b| b.ParentId() == WEREWOLF.id()) else { return };
    if silver::dying() { return hide(b, None); }
    if let Some(o) = OURS.get().live() { return hide(b, Some(o.transform())); }
    let (Some(carcass), Some(main)) = (silver::carcass(), b.bodyRenderers().iter().next().and_then(|r| r.live())) else { return };
    hide(b, None);
    let root = GameObject::named("UCWerewolfCarcass");
    root.transform().SetParent_Transform_Boolean(main.transform(), false);
    root.set_layer(main.gameObject().layer());
    root.transform().set_localPosition(v3(0.0, LIFT * SIZE, 0.0));
    root.transform().set_localScale(v3(SIZE, SIZE, SIZE));
    let lay = |sprite: Sprite, order: i32| {
        let p = fx::Part::new(root, "layer", sprite);
        p.r.get().set_sortingLayerID(main.sortingLayerID());
        p.r.get().set_sortingOrder(main.sortingOrder() + order);
        p
    };
    for (x, y, size, turned) in POOLS { let p = lay(look::RING.get(), 1); p.at(v3(x, y, 0.0)); p.scale(size); p.turn(turned); p.tint(Color::WHITE.alpha(0.9)); }
    // the pictures of the death hold him twice as big as the body needs
    lay(carcass, 2).scale(0.5);
    OURS.set(root);
} }
