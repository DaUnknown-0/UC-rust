//! The Impostors win a round with a Werewolf who was the beast or still lives: the beast howls at the moon over the end screen.
use uc_base::prelude::*;

const FPS: f32 = 12.0;
static BEAST: Frames = Frames::stored(&art::ART, "anim.werewolf_victory_f", 24, 200.0);
static MOON: Icon = Icon::new(asset!("werewolf_moon.png"), 100.0);
struct Scene { root: Gc<GameObject>, panel: fx::Part, glow: fx::Part, moon: fx::Part, beast: fx::Part, from: f32, howled: bool }
static SCENE: MainCell<RefCell<Option<Scene>>> = MainCell::new(RefCell::new(None));

patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { super::was_there() } postfix @LAST {
    use GameOverReason as R;
    if ![R::ImpostorByVote, R::ImpostorByKill, R::ImpostorBySabotage, R::ImpostorDisconnect].contains(&tor::OnGameEndPatch::gameOverReason()) { return; }
    let Some(first) = BEAST.get(0).live() else { return };
    let root = GameObject::named("WerewolfVictory");
    root.transform().SetParent_Transform_Boolean(this.transform(), false);
    root.transform().set_localPosition(v3(0.0, 0.0, -30.0));
    let layer = this.gameObject().layer();
    let part = |sprite: Sprite, x: f32, y: f32, size: f32, order: i32| {
        let p = fx::Part::new(root, "p", sprite);
        p.r.gameObject().set_layer(layer);
        p.at(v3(x, y, 0.0)); p.scale(size); p.tint(Color::WHITE.alpha(0.0));
        p.r.get().set_sortingOrder(order);
        p
    };
    let (panel, glow) = (part(ui::solid(), 0.0, 0.0, 4000.0, 1000), part(fx::dot(), 0.45, 0.95, 4.4, 1001).additive());
    let (moon, beast) = (part(MOON.get(), 0.45, 0.95, 0.82, 1002), part(first, 0.0, -0.5, 1.05, 1003));
    *SCENE.borrow_mut() = Some(Scene { root: Gc::new(root), panel, glow, moon, beast, from: engine::time(), howled: false });
    PLAY.wake();
} }
il2::every_frame! { PLAY @4; while { SCENE.borrow().is_some() } {
    stay();
    let mut scene = SCENE.borrow_mut();
    let Some(s) = scene.as_mut() else { return };
    let Some(root) = s.root.live() else { *scene = None; return };
    let t = engine::time() - s.from;
    let (from, runs) = (0.35, BEAST.count() as f32 / FPS);
    let out = ((t - from - runs - 2.4) / 1.1).clamp(0.0, 1.0);
    let a = (t / 0.4).clamp(0.0, 1.0) * (1.0 - out);
    s.panel.tint(Color::rgb(0.02, 0.02, 0.04).alpha(0.86 * a));
    s.glow.tint(Color::rgb(1.0, 0.96, 0.78).alpha(0.30 * a * (0.85 + 0.15 * (t * 1.7).sin())));
    s.moon.tint(Color::WHITE.alpha(a));
    let w = t - from;
    if w >= 0.0 {
        if s.beast.there() { s.beast.r.get().set_sprite(BEAST.get(((w * FPS) as usize).min(BEAST.count() - 1))); }
        s.beast.tint(Color::WHITE.alpha((w / 0.2).clamp(0.0, 1.0) * a));
        if w >= 13.0 / FPS && !std::mem::replace(&mut s.howled, true) { super::HOWL.play(1.0); }
    }
    if out >= 1.0 { UObject::Destroy(root); *scene = None; }
} }
