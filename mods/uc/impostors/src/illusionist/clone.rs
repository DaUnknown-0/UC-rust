//! The second self: a copy of every picture of his figure that walks the recorded way. Body and skin run their own animation, all others follow
//! what he looks like right now (camouflage, morph, a new hat).
use super::*;
use tor::{Camouflager, Medic};

struct Piece { from: Gc<SpriteRenderer>, to: Gc<SpriteRenderer>, own: Gc<Material>, at: Vector3, animated: bool, sprite: Gc<Sprite>, look: Option<(Color, i32, i32)> }
struct Steps { anim: Gc<SpriteAnim>, idle: Gc<AnimationClip>, run: Gc<AnimationClip>, enter: Gc<AnimationClip>, exit: Gc<AnimationClip> }
#[derive(Clone, Copy, PartialEq)]
enum Pose { Idle, Run, Enter, Exit }
struct Text { from: Gc<TextMeshPro>, to: Gc<TextMeshPro>, size: Vector3 }
#[derive(Clone, Copy, PartialEq)]
enum Vent { Out, Entering, In, Exiting }
struct Clone { go: Gc<GameObject>, pieces: Vec<Piece>, body: Option<Steps>, skin: Option<Steps>, name: Option<Text>, color_name: Option<Text>, way: Way, born: f32, at: Vector2, anchor: Vector3, facing: f32, vent: Vent, vent_since: f32, pose: Option<Pose>, size: f32, look: Option<(bool, bool, i32)>, shield: Option<Option<Color>>, flash: f32 }
impl Drop for Clone { fn drop(&mut self) { for p in &self.pieces { if let Some(m) = p.own.live() { UObject::Destroy(m); } } if let Some(go) = self.go.live() { UObject::Destroy(go); } } }
static NOW: MainCell<RefCell<Option<Clone>>> = MainCell::new(RefCell::new(None));
/// Dissolving, since when.
static FADING: MainCell<RefCell<Vec<(Clone, f32)>>> = MainCell::new(RefCell::new(Vec::new()));
static SHIMMER: Cue = Cue::new("illusionist_clone", asset!("illusionist_clone.ogg"));
static UNRAVEL: Cue = Cue::new("illusionist_unravel", asset!("illusionist_unravel.ogg"));
/// Smaller steps do not turn him around.
const TURN: f32 = 0.012;
const FLASH: f32 = 0.4;

pub fn place() -> Option<Vector2> { NOW.borrow().as_ref().map(|c| c.at) }
/// Where he can be hit: not in a vent.
pub fn solid() -> Option<Vector2> { NOW.borrow().as_ref().filter(|c| c.vent == Vent::Out).map(|c| c.at) }
pub fn flash() { if let Some(c) = NOW.borrow_mut().as_mut() { c.flash = engine::time(); } }
pub fn remove() { NOW.take(); FADING.take(); }
/// Dissolves.
pub fn vanish() {
    let Some(c) = NOW.take() else { return };
    poof(c.at);
    if ILLUSIONIST.mine() { UNRAVEL.play_at(c.at, 0.8); }
    FADING.borrow_mut().push((c, engine::time()));
}

fn world_scale(t: Transform) -> Vector3 {
    let (mut s, mut t) = (t.localScale(), t.parent());
    while let Some(p) = t.live() { let k = p.localScale(); s = v3(s.x * k.x, s.y * k.y, s.z * k.z); t = p.parent(); }
    s
}
pub fn spawn(mut way: Way) {
    NOW.take();
    let Some(cos) = ILLUSIONIST.holder().and_then(|p| p.cosmetics().live()) else { return };
    let Some(p) = ILLUSIONIST.holder().filter(|_| !way.is_empty()) else { return };
    if way.len() == 1 { way.push(way[0]); }
    let body = Some(cos.currentBodySprite()).filter(|b| !b.is_null()).and_then(|b| b.BodySprite().live());
    let origin = body.map_or(cos.transform().position(), |b| b.transform().position());
    let anchor = origin - p.GetTruePosition().xy0();
    let skin = cos.skin().live().and_then(|s| s.layer().live());
    let mut from: Vec<SpriteRenderer> = body.into_iter().collect();
    from.extend(cos.gameObject().all_in_children::<SpriteRenderer>(false).iter().filter(|r| r.alive() && !body.is_some_and(|b| b.same(*r))));
    from.retain(|r| r.sprite().alive() && r.gameObject().activeInHierarchy() && r.enabled());
    if from.is_empty() { return; }
    let go = GameObject::named("IllusionistClone");
    let (mut bodies, mut skins) = (None, None);
    let pieces = from.into_iter().map(|r| {
        let child = GameObject::named(&r.name().to_string());
        let t = child.transform();
        t.SetParent_Transform_Boolean(go.transform(), false);
        let at = r.transform().position() - origin;
        t.set_localPosition(at);
        t.set_localRotation(r.transform().rotation());
        t.set_localScale(world_scale(r.transform()));
        let c = child.add::<SpriteRenderer>();
        c.set_sprite(r.sprite());
        let own = Material::new_Material(r.sharedMaterial());
        c.set_sharedMaterial(own);
        c.set_color(r.color());
        c.set_flipY(r.flipY());
        c.set_sortingLayerID(r.sortingLayerID());
        c.set_sortingOrder(r.sortingOrder());
        c.set_maskInteraction(SpriteMaskInteraction::None);
        let mut animated = false;
        if body.is_some_and(|b| b.same(r)) { bodies = steps_of_body(p, c); animated = bodies.is_some(); }
        if skin.is_some_and(|s| s.same(r)) { skins = steps_of_skin(cos, c); animated = skins.is_some(); }
        Piece { from: Gc::new(r), to: Gc::new(c), own: Gc::new(own), at, animated, sprite: Gc::new(r.sprite()), look: None }
    }).collect();
    let text = |t: TextMeshPro| t.live().map(|t| {
        let copy = game::instantiate(t.gameObject(), go.transform());
        copy.transform().set_localPosition(t.transform().position() - origin);
        copy.transform().set_localRotation(t.transform().rotation());
        let size = world_scale(t.transform());
        copy.transform().set_localScale(size);
        Text { from: Gc::new(t), to: Gc::new(copy.get::<TextMeshPro>()), size }
    });
    let (at, inside) = way[0];
    let c = Clone {
        go: Gc::new(go), pieces, body: bodies, skin: skins, name: text(cos.nameText()), color_name: text(cos.colorBlindText()), facing: facing(&way), way, born: engine::time(), at, anchor,
        vent: if inside { Vent::In } else { Vent::Out }, vent_since: 0.0, pose: None, size: if inside { 0.0 } else { 1.0 }, look: None, shield: None, flash: -9.0,
    };
    if inside { c.show(false); }
    c.stand();
    *NOW.borrow_mut() = Some(c);
    MOVE.wake();
    if ILLUSIONIST.mine() { SHIMMER.play_at(at, 0.7); }
    poof(at);
}
fn facing(way: &Way) -> f32 { way.windows(2).map(|w| w[1].0.x - w[0].0.x).find(|dx| dx.abs() > TURN).map_or(1.0, f32::signum) }
fn steps(on: SpriteRenderer, clips: [AnimationClip; 4]) -> Option<Steps> {
    if !clips[0].alive() || !clips[1].alive() { return None; }
    on.gameObject().add::<Animator>();
    let anim = on.gameObject().add::<SpriteAnim>();
    anim.Play(clips[0], 1.0);
    let or = |c: AnimationClip| Gc::new(if c.alive() { c } else { clips[0] });
    anim.Playing().then(|| Steps { anim: Gc::new(anim), idle: or(clips[0]), run: or(clips[1]), enter: or(clips[2]), exit: or(clips[3]) })
}
fn steps_of_body(p: PlayerControl, on: SpriteRenderer) -> Option<Steps> {
    let g = p.MyPhysics().live()?.Animations().live()?.group();
    if g.is_null() { return None; }
    steps(on, [g.IdleAnim(), g.RunAnim(), g.EnterVentAnim(), g.ExitVentAnim()])
}
fn steps_of_skin(cos: CosmeticsLayer, on: SpriteRenderer) -> Option<Steps> { let v = cos.GetSkinView().live()?; steps(on, [v.IdleAnim(), v.RunAnim(), v.EnterVentAnim(), v.ExitVentAnim()]) }
impl Steps {
    fn clip(&self, p: Pose) -> AnimationClip { **match p { Pose::Idle => &self.idle, Pose::Run => &self.run, Pose::Enter => &self.enter, Pose::Exit => &self.exit } }
    fn play(&self, p: Pose) { let c = self.clip(p); if self.anim.alive() && c.alive() { self.anim.Play(c, 1.0); } }
}

impl Clone {
    fn show(&self, on: bool) {
        for p in &self.pieces { if p.to.alive() { p.to.gameObject().SetActive(on); } }
        if !on { for t in [&self.name, &self.color_name].into_iter().flatten() { if t.to.alive() { t.to.gameObject().SetActive(false); } } }
    }
    fn stand(&self) {
        let t = self.go.transform();
        t.set_position(v3(self.at.x + self.anchor.x, self.at.y + self.anchor.y, self.at.y / 1000.0 + 0.001));
        t.set_localScale(v3(self.facing * self.size, self.size, 1.0));
        // letters are not mirrored
        for t in [&self.name, &self.color_name].into_iter().flatten() { if t.to.alive() { t.to.transform().set_localScale(v3(t.size.x * self.facing, t.size.y, t.size.z)); } }
    }
    fn pose(&mut self, p: Pose) { if self.pose.replace(p) != Some(p) { for s in [&self.body, &self.skin].into_iter().flatten() { s.play(p); } } }
    /// False: the way is over.
    fn step(&mut self) -> bool {
        let i = (engine::time() - self.born) / STEP;
        let n = i as usize;
        if n + 1 >= self.way.len() { return false; }
        let ((a, inside), (b, _)) = (self.way[n], self.way[n + 1]);
        self.at = a + (b - a) * (i - n as f32);
        if (b.x - a.x).abs() > TURN { self.facing = (b.x - a.x).signum(); }
        self.vents(inside, (b - a).magnitude() / STEP > 0.5);
        self.stand();
        if self.vent == Vent::Out { self.mirror(); }
        self.shield();
        true
    }
    fn vents(&mut self, inside: bool, moving: bool) {
        let Some(body) = &self.body else {
            self.vent = if inside { Vent::In } else { Vent::Out };
            self.size = fx::towards(self.size, if inside { 0.0 } else { 1.0 }, engine::delta_time() / 0.22);
            return;
        };
        self.size = 1.0;
        let over = !(body.anim.alive() && body.anim.Playing());
        match (self.vent, inside) {
            (Vent::Out | Vent::Exiting, true) => self.enter(true),
            (Vent::In | Vent::Entering, false) => self.enter(false),
            (Vent::Out, false) => self.pose(if moving { Pose::Run } else { Pose::Idle }),
            (Vent::Entering, true) => { self.sink(true); if over { self.vent = Vent::In; self.show(false); } }
            (Vent::Exiting, false) => { self.sink(false); if over { self.vent = Vent::Out; self.pose = None; for p in &self.pieces { if !p.animated && p.to.alive() { p.to.transform().set_localPosition(p.at); } } } }
            (Vent::In, true) => {}
        }
    }
    fn enter(&mut self, into: bool) {
        self.vent = if into { Vent::Entering } else { Vent::Exiting };
        self.vent_since = engine::time();
        self.show(true);
        self.pose = None;
        self.pose(if into { Pose::Enter } else { Pose::Exit });
        if ILLUSIONIST.mine() { UNRAVEL.play_at(self.at, 0.35); }
    }
    /// Hat, visor and pet go down with the body.
    fn sink(&self, into: bool) {
        let clip = self.body.as_ref().map(|b| b.clip(if into { Pose::Enter } else { Pose::Exit })).filter(|c| c.alive()).map_or(0.22, |c| c.length());
        let t = ((engine::time() - self.vent_since) / clip.max(0.01)).clamp(0.0, 1.0);
        let depth = 0.5 * if into { t } else { 1.0 - t };
        for p in &self.pieces { if !p.animated && p.to.alive() { p.to.transform().set_localPosition(p.at - v3(0.0, depth, 0.0)); } }
    }
    /// Looks like him right now.
    fn mirror(&mut self) {
        let Some(p) = ILLUSIONIST.living().filter(|p| !p.inVent()) else { return };
        let look = (Camouflager::camouflageTimer() > 0.0, now::mushroom_mixup(), Some(p.CurrentOutfit()).filter(|o| !o.is_null()).map_or(-1, |o| o.ColorId()));
        let all = self.look.replace(look) != Some(look);
        for x in &mut self.pieces {
            if !x.from.alive() || !x.to.alive() { continue; }
            let (s, c) = (x.from.sprite(), (x.from.color(), x.from.sortingLayerID(), x.from.sortingOrder()));
            let (picture, other) = (!s.same(*x.sprite), x.look.replace(c) != Some(c));
            if picture { x.sprite = Gc::new(s); if !x.animated { x.to.set_sprite(s); } }
            if other { x.to.set_color(c.0.alpha(1.0)); x.to.set_sortingLayerID(c.1); x.to.set_sortingOrder(c.2); }
            if (picture || other || all) && x.own.alive() { x.own.CopyPropertiesFromMaterial(x.from.sharedMaterial()); self.shield = None; }
        }
        let blind = p.cosmetics().live().is_some_and(|c| c.showColorBlindText());
        for (t, on) in [(&self.name, true), (&self.color_name, blind)] {
            let Some(t) = t.as_ref().filter(|t| t.from.alive() && t.to.alive()) else { continue };
            let on = on && t.from.gameObject().activeInHierarchy() && t.from.enabled();
            if t.to.gameObject().activeSelf() != on { t.to.gameObject().SetActive(on); }
            if !on { continue; }
            let text = t.from.text();
            if !t.to.text().is(&text.to_string()) { t.to.set_text(text); }
            t.to.set_color(t.from.color());
        }
    }
    fn shield(&mut self) {
        let k = (engine::time() - self.flash) / FLASH;
        let color = shield_seen().then(|| if k < 1.0 { Color::WHITE.lerp(Medic::shieldedColor(), k) } else { Medic::shieldedColor() });
        if self.shield.replace(color) == Some(color) { return; }
        for m in self.pieces.iter().filter_map(|p| p.own.live()) { m.SetFloat("_Outline", color.is_some() as i32 as f32); if let Some(c) = color { m.SetColor("_OutlineColor", c); } }
    }
}
fn shield_seen() -> bool {
    if Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup() { return false; }
    SHIELD.bool() || now::me().is_none_or(|m| ILLUSIONIST.is(m) || now::i_am_dead() || role::is_impostor(m))
}
il2::every_frame! { MOVE @4; while { NOW.borrow().is_some() || !FADING.borrow().is_empty() } {
    stay();
    let t = engine::time();
    let on = NOW.borrow_mut().as_mut().map(|c| c.go.alive() && ILLUSIONIST.living().is_some() && c.step());
    if on == Some(false) { vanish(); }
    FADING.borrow_mut().retain(|(c, since)| {
        let a = 1.0 - (t - since) / 0.25;
        if a > 0.0 { for r in c.pieces.iter().filter_map(|p| p.to.live()) { r.set_color(r.color().alpha(a)); } }
        a > 0.0
    });
} }
fn poof(at: Vector2) {
    const RED: Color = Color::rgb(0.85, 0.18, 0.20);
    const PALE: Color = Color::rgb(0.96, 0.94, 0.94);
    fx::burst(fx::Burst { name: "IllusionistFx", at, life: 0.5, count: 16, sprite: |i| if i % 3 == 0 { fx::streak() } else { fx::dot() }, ..fx::Burst::NONE }, |parts, t, seed| {
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let (a, v) = (fx::hash(seed + i as i32) * std::f32::consts::TAU, fx::hash(seed + i as i32 * 7 + 3));
            let r = 0.12 + ease * (0.55 + 0.40 * v);
            p.at(v3(a.cos() * r, a.sin() * r + ease * 0.40, 0.0));
            p.scale((0.26 + 0.18 * v) * (0.6 + t * 0.7));
            p.tint(if i % 3 == 0 { PALE.alpha((1.0 - t * 4.0).max(0.0)) } else { PALE.lerp(RED, v * 0.6).alpha((1.0 - ease) * 0.9) });
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_where_he_goes_first() {
        let way = |x: &[f32]| x.iter().map(|x| (v2(*x, 0.0), false)).collect::<Way>();
        assert_eq!([facing(&way(&[0.0, 0.001, -0.5, 1.0])), facing(&way(&[0.0, 0.0])), facing(&way(&[2.0, 2.3]))], [-1.0, 1.0, 1.0]);
    }
}
