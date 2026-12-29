//! The world as the victim sees it, in a circle in the corner: a second camera above him, and over its picture the shadow, which is worked out
//! here from the walls around him (the game draws the shadow only for the local player).
use super::*;

const SIZE: f32 = 340.0;
const RAYS: usize = 180;
const N: usize = 128;
const DARK: f32 = 0.77;
const EDGE: f32 = 0.15;
/// The light of a player starts a little below his middle.
const EYE_AT: Vector2 = v2(0.0, -0.1);
struct View { camera: Gc<Camera>, target: Gc<RenderTexture>, window: Gc<GameObject>, name: Gc<TextMeshProUGUI>, shadow: Gc<Texture2D>, px: Vec<Color32>, texels: Vec<Texel>, frame: f32, painted: (Vector2, f32, f32, f32), next: f32, bodies: Vec<Gc<DeadBody>>, bodies_at: f32 }
/// Which ray a pixel lies beside, how far towards the next one, distance to the eye.
#[derive(Clone, Copy)]
struct Texel { ray: u8, part: f32, far: f32 }
static VIEW: MainCell<RefCell<Option<View>>> = MainCell::new(RefCell::new(None));
impl Drop for View {
    fn drop(&mut self) {
        if let Some(c) = self.camera.live() { c.set_targetTexture(RenderTexture::NULL); UObject::Destroy(c.gameObject()); }
        for o in [self.target.get().up(), self.window.get().up(), self.shadow.get().up()] { let o: UObject = o; if o.alive() { UObject::Destroy(o); } }
    }
}
pub fn close() { VIEW.borrow_mut().take(); }
pub fn shown() -> bool { VIEW.borrow().as_ref().is_some_and(|v| v.window.alive() && v.window.activeSelf()) }

il2::every_frame! { LOOK @8; while { VICTIM.get().is_some() || shown() } {
    let Some(p) = seen().filter(|_| view_on()) else { if let Some(v) = VIEW.borrow().as_ref() { if v.window.alive() { v.window.SetActive(false); } } return };
    stay();
    let (Some(ship), Some(main), Some(data)) = (ShipStatus::Instance().live(), Camera::main().live(), now::data(p)) else { return };
    let mut view = VIEW.borrow_mut();
    if view.as_ref().is_none_or(|v| !v.camera.alive() || !v.window.alive()) { *view = None; *view = build(main); }
    let Some(v) = view.as_mut() else { return };
    let radius = ship.CalculateLightRadius(data).clamp(0.05, 8.0);
    let frame = (vision::full(ship).max(radius) * 1.1).clamp(0.5, 8.8);
    let (at, t) = (p.transform().position().xy(), engine::unscaled_time());
    v.camera.transform().set_position(at.xy0().with_z(main.transform().position().z));
    v.camera.set_orthographicSize(frame);
    if t >= v.next {
        v.next = t + 0.05;
        let (was, r, f, due) = v.painted;
        if (at - was).sqr_magnitude() > 0.0025 || (radius - r).abs() > 0.02 || (frame - f).abs() > 0.02 || t >= due { v.painted = (at, radius, frame, t + 0.5); shade(v, at + EYE_AT, radius, frame); }
        picture(v, p, at + EYE_AT, radius, t);
    }
    if !v.window.activeSelf() { v.window.SetActive(true); }
    let name = data.PlayerName();
    if !v.name.text().same(name) { v.name.set_text(name); }
} }
/// Whoever stands behind a wall or in the dark is switched off for the picture.
fn picture(v: &mut View, me: PlayerControl, eye: Vector2, radius: f32, t: f32) {
    if t >= v.bodies_at { v.bodies_at = t + 1.0; v.bodies = places::bodies().into_iter().map(Gc::new).collect(); }
    let mut off: Vec<Renderer> = Vec::new();
    let mut hide = |go: GameObject| for r in go.all_in_children::<Renderer>(false).iter() { if r.alive() && r.enabled() { r.set_enabled(false); off.push(r); } };
    for p in now::players() { if !p.same(me) && net::alive(p) && !now::can_see(eye, radius, p.transform().position().xy()) { hide(p.gameObject()); } }
    for b in &v.bodies { if b.alive() && !now::can_see(eye, radius, b.TruePosition()) { hide(b.gameObject()); } }
    let drawn = guard(std::panic::AssertUnwindSafe(|| v.camera.Render()));
    for r in off { if r.alive() { r.set_enabled(true); } }
    if let Err(e) = drawn { warning!("[Hypnotist] view: {e}"); }
}
fn shade(v: &mut View, eye: Vector2, radius: f32, frame: f32) {
    if v.frame != frame { v.frame = frame; v.texels = texels(frame); }
    let mask = Constants::ShadowMask();
    let rays: [f32; RAYS] = std::array::from_fn(|k| {
        let (y, x) = (k as f32 * std::f32::consts::TAU / RAYS as f32).sin_cos();
        let hit = Physics2D::Raycast_Vector2_Vector2_Single_Int32(eye, v2(x, y), radius, mask);
        if hit.m_Collider != 0 { radius.min(hit.m_Distance + 0.2) } else { radius }
    });
    for (px, t) in v.px.iter_mut().zip(&v.texels) { px.a = (shadow(*t, &rays, radius) * 255.0) as u8; }
    let Some(tex) = v.shadow.live() else { return };
    tex.LoadRawTextureData_IntPtr_Int32(v.px.as_ptr() as usize, (v.px.len() * 4) as i32);
    tex.Apply_Boolean_Boolean(false, false);
}
/// How dark a pixel is: full behind the end of its ray, inside the light it grows towards the edge.
fn shadow(t: Texel, rays: &[f32; RAYS], radius: f32) -> f32 {
    let (near, far) = (rays[t.ray as usize], rays[(t.ray as usize + 1) % RAYS]);
    let lit = ((near + (far - near) * t.part - t.far) / EDGE).clamp(0.0, 1.0);
    DARK * fx::lerp(1.0, (t.far / radius).clamp(0.0, 1.0), lit)
}
fn texels(frame: f32) -> Vec<Texel> {
    let half = N as f32 / 2.0;
    (0..N * N).map(|i| {
        let at = v2((i % N) as f32 + 0.5 - half, (i / N) as f32 + 0.5 - half) * (frame / half) - EYE_AT;
        let f = (at.y.atan2(at.x) / std::f32::consts::TAU).rem_euclid(1.0) * RAYS as f32;
        Texel { ray: (f as usize % RAYS) as u8, part: f.fract(), far: at.magnitude() }
    }).collect()
}
fn build(main: Camera) -> Option<View> {
    let target = RenderTexture::new_Int32_Int32_Int32(256, 256, 16);
    target.set_name("UC_HypnotistView");
    game::keep(target);
    // the camera of the security room draws the map as it has to look; a map without one: a copy of the camera of the game
    let room = UObject::find_all::<SystemConsole>(false).iter().filter(|c| c.alive()).filter_map(|c| c.MinigamePrefab().live()).map(|m| m.obj().cast::<SurveillanceMinigame>()).filter(|m| !m.is_null()).find_map(|m| m.CameraPrefab().live());
    let camera = match room {
        Some(c) => UObject::Instantiate(c).obj().cast::<Camera>(),
        None => {
            let c = GameObject::named("UC_HypnotistCamera").add::<Camera>();
            c.CopyFrom(main);
            il2::icall! { fn layer(name: Str) -> i32 = "UnityEngine.LayerMask::NameToLayer" }
            let dark = layer(Str::new("Shadow"));
            c.set_cullingMask(main.cullingMask() & !(1 << 5) & if dark >= 0 { !(1 << dark) } else { !0 });
            c
        }
    };
    camera.set_orthographic(true);
    camera.set_clearFlags(CameraClearFlags::SolidColor);
    camera.set_backgroundColor(Color::BLACK);
    camera.set_targetTexture(target);
    camera.set_depth(main.depth() - 5.0);
    camera.set_enabled(false);
    let window = ui::canvas("UC_HypnotistViewUI", 40, false);
    stream::hide(window);
    let ring = ui::image(window, "Ring", ui::circle(), SPIRAL.alpha(0.95)).gameObject();
    ui::place(ring, [Vector2::ZERO; 3], v2(40.0, 40.0), v2(SIZE + 14.0, SIZE + 14.0));
    let hole = ui::image(ring, "Hole", ui::circle(), Color::WHITE).gameObject();
    ui::place(hole, ui::CENTER, Vector2::ZERO, v2(SIZE, SIZE));
    hole.add::<Mask>().set_showMaskGraphic(false);
    let shadow = Texture2D::new_Int32_Int32_TextureFormat_Boolean(N as i32, N as i32, TextureFormat::RGBA32, false);
    shadow.set_wrapMode(TextureWrapMode::Clamp);
    game::keep(shadow);
    for (name, t) in [("Picture", target.up()), ("Shadow", shadow.up())] {
        let i = ui::child(hole, name).add::<RawImage>();
        ui::stretch(i.gameObject());
        let t: Texture = t;
        i.set_texture(t);
        i.set_raycastTarget(false);
    }
    let name = ui::label(ring, "", 22.0, Color::rgb(0.85, 0.7, 1.0), [v2(0.5, 1.0), v2(0.5, 1.0), v2(0.5, 0.0)], v2(0.0, 6.0), v2(SIZE + 80.0, 34.0), TextAlignmentOptions::Center);
    window.SetActive(false);
    Some(View { camera: Gc::new(camera), target: Gc::new(target), window: Gc::new(window), name: Gc::new(name), shadow: Gc::new(shadow), px: vec![Color32::default(); N * N], texels: Vec::new(), frame: 0.0, painted: (Vector2::ZERO, -1.0, 0.0, 0.0), next: 0.0, bodies: Vec::new(), bodies_at: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_and_shadow() {
        let t = texels(3.0);
        let at = |x: f32, y: f32| t[(((y / 3.0 + 1.0) * 64.0) as usize) * N + ((x / 3.0 + 1.0) * 64.0) as usize];
        let mut rays = [3.0; RAYS];
        assert!(shadow(at(0.0, -0.1), &rays, 3.0) < 0.02 && shadow(at(2.9, 2.9), &rays, 3.0) == DARK);
        let open = shadow(at(2.0, -0.1), &rays, 3.0);
        assert!((0.4..0.6).contains(&open), "{open}");
        // a wall to the right at 1
        for r in rays.iter_mut().take(5) { *r = 1.0; }
        for r in rays.iter_mut().rev().take(5) { *r = 1.0; }
        assert!(shadow(at(2.0, -0.1), &rays, 3.0) == DARK && shadow(at(-2.0, -0.1), &rays, 3.0) < 0.6);
    }
}
