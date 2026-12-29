//! Colorblind (modifier): the carrier sees black and white until a scan in the MedBay heals him. All cameras of the screen draw into one
//! picture, and a camera of ours shows that picture through the grey shader of the game's buttons.
use uc_base::prelude::*;

pub static COLORBLIND: Role = Role::new(Def {
    key: "colorblind", module: 224, color: GREY, base: RoleId(235), candidate: |p| WHO.sel() == 1 || crate::last_words::crew(p),
    gate: |_| !CURE.bool() || scan_task().is_some(), on_set: |p, _| {
        S.cured.set(false);
        match p { None => detach(), Some(_) => if now::am_host() && ShipStatus::Instance().alive() && !IntroCutscene::Instance().alive() { ensure_scan(); } }
    }, on_reset: || { detach(); S.failed.set(false); S.cured.set(false); },
    on_message: |what, r, sender| if what == CURED {
        let id = r.ReadByte();
        if net::require_owner_or_host(sender, COLORBLIND.holder().unwrap_or(PlayerControl::NULL), "Colorblind.Cured") { healed(id); }
    }, ..Def::MODIFIER
});
const GREY: Color = Color::rgb(0.55, 0.58, 0.64);
/// The beam of the scan that heals.
const BEAM: Color = Color::rgb(0.85, 0.35, 1.0);
const CURED: u8 = 1;
static WHO: Opt = Opt::new();
static TASKS_IN_COLOUR: Opt = Opt::new();
static CURE: Opt = Opt::new();
static CURE_ALL: Opt = Opt::new();
static LENGTH: Opt = Opt::new();
struct State { cured: Cell<bool>, failed: Cell<bool>, next: Cell<f32>, tinted: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { cured: Cell::new(false), failed: Cell::new(false), next: Cell::new(0.0), tinted: Cell::new(false) });

pub fn create_options() {
    COLORBLIND.options(1685, 5.0);
    WHO.choice(1687, Kind::Modifier, "Colorblind Can Be", &["Crew Only", "Anyone"], COLORBLIND.below());
    TASKS_IN_COLOUR.on_off(1688, Kind::Modifier, "Colorblind Sees Tasks In Colour", true, COLORBLIND.below());
    CURE.on_off(1689, Kind::Modifier, "MedBay Scan Cures The Colorblind", true, COLORBLIND.below());
    let cure = || With { parent: Some(CURE.opt()), ..With::NONE };
    CURE_ALL.on_off(1690, Kind::Modifier, "Neutral And Impostor Cure", true, cure());
    LENGTH.choice_from(1691, Kind::Modifier, "Cure Scan Length", &["Normal", "Long", "Very Long"], 1, cure());
}
fn sick() -> bool { COLORBLIND.mine() && !S.cured.get() }
uc_base::provide! { i_am_colorblind = sick; }
fn cure_for(p: PlayerControl) -> bool { CURE.bool() && (CURE_ALL.bool() || crate::last_words::crew(p)) }
fn healed(id: u8) {
    if !COLORBLIND.active() || id != COLORBLIND.id() || S.cured.replace(true) { return; }
    rlog!("[Colorblind] healed by the scan.");
}

// ---- the scan

fn scan_task() -> Option<u8> {
    let ship = ShipStatus::Instance().live()?;
    [ship.CommonTasks(), ship.ShortTasks(), ship.LongTasks()].iter().filter(|l| !l.is_null()).flat_map(|l| l.iter()).find(|t| t.alive() && t.TaskType() == TaskTypes::SubmitScan).map(|t| t.Index() as u8)
}
/// Host: whoever can be healed gets the scan on top of his tasks.
fn ensure_scan() {
    let Some(p) = COLORBLIND.holder().filter(|_| CURE.bool()) else { return };
    if !cure_for(p) { return rlog!("[Colorblind] non-crew carrier and the non-crew cure is off - no scan task."); }
    let (Some(d), Some(scan)) = (now::data(p), scan_task()) else { return };
    if d.Tasks().is_null() { return; }
    let mut ids: Vec<u8> = d.Tasks().iter().filter(|t| !t.is_null()).map(|t| t.TypeId()).collect();
    if ids.contains(&scan) { return; }
    ids.push(scan);
    if crate::player_tuning::send_tasks(p.PlayerId(), &ids) { rlog!("[Colorblind] {} got the scan, {} tasks now.", people::name(p), ids.len()); }
}
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LAST { if now::am_host() && COLORBLIND.active() { ensure_scan(); } } }
patch! { SCAN_TEXT = MedScanMinigame::M_Begin, (this: MedScanMinigame, task: PlayerTask); while { sick() } postfix {
    let Some(me) = now::me().filter(|p| cure_for(*p)) else { return };
    let name = people::name(me);
    let mut lines: Vec<String> = (1..=4).map(|i| trf(&format!("uc.ui.colorblind.scan{i}"), &[&name])).collect();
    lines.extend(progress(LENGTH.sel()).into_iter().map(|p| trf("uc.ui.colorblind.scan_progress", &[&p])));
    lines.push(trf("uc.ui.colorblind.scan5", &[&name]));
    this.set_completeString(&lines.join("\n"));
} }
/// The lines between, in percent.
fn progress(length: i32) -> Vec<i32> { let n = match length { 1 => 2, 2 => 3, _ => 0 }; (1..=n).map(|k| (100.0 * k as f32 / (n + 1) as f32).round_ties_even() as i32).collect() }
patch! { SCANNED = NormalPlayerTask::M_NextStep, (this: NormalPlayerTask); while { sick() } postfix {
    if this.TaskType() != TaskTypes::SubmitScan || !now::me().is_some_and(cure_for) { return; }
    let id = COLORBLIND.id();
    COLORBLIND.send(CURED, |w| w.Write_Byte(id));
    healed(id);
} }
patch! { LIGHT = PlayerControl::M_SetScanner, (this: PlayerControl, on: bool, cnt: u8); while { COLORBLIND.active() || S.tinted.get() } postfix {
    let Some(a) = this.MyPhysics().live().and_then(|m| m.Animations().live()) else { return };
    let cure = on && !S.cured.get() && COLORBLIND.is(this) && cure_for(this);
    if cure { S.tinted.set(true); }
    for i in a.scannersImages().iter().filter(|i| i.alive()) { i.set_color(if cure { BEAM } else { Color::WHITE }); }
} }
// An impostor cannot use the consoles of tasks: this one he can, as long as the scan is on his list.
patch! { MAY_SCAN = Console::M_CanUse, (this: Console, pc: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { sick() } postfix {
    if unsafe { *can } || !pc.alive() { return; }
    let Some(me) = now::me().filter(|m| m.same(pc.Object()) && role::is_impostor(*m) && cure_for(*m)) else { return };
    if me.myTasks().is_null() || pc.IsDead() || !me.CanMove() { return; }
    let on_the_list = me.myTasks().iter().filter(|t| t.alive() && t.TaskType() == TaskTypes::SubmitScan).filter_map(|t| t.cast::<NormalPlayerTask>().some()).any(|t| !t.IsComplete() && t.ValidConsole(this));
    if !on_the_list { return; }
    distance = me.GetTruePosition().distance(this.transform().position().xy());
    unsafe { *could = true; *can = distance <= this.UsableDistance(); }
} }

// ---- black and white

struct Grey { root: Gc<GameObject>, own: Gc<Camera>, main: Gc<Camera>, picture: Gc<RenderTexture>, cameras: Vec<Gc<Camera>> }
static GREYED: MainCell<RefCell<Option<Grey>>> = MainCell::new(RefCell::new(None));
static MATERIAL: MainCell<Held<Material>> = MainCell::new(Held::new(Material::NULL));

fn wanted() -> bool {
    if !sick() || !ShipStatus::Instance().alive() || !now::in_round() { return false; }
    let open = Minigame::Instance();
    if TASKS_IN_COLOUR.bool() && open.alive() && (open.MyNormTask().alive() || open.MyTask().alive()) {
        return !open.cast::<MedScanMinigame>().is_null() && now::me().is_some_and(cure_for);
    }
    true
}
fn material() -> Option<Material> {
    if let Some(m) = MATERIAL.get().live() { return Some(m); }
    let found = Shader::Find("Unlit/DesatShader").live().or_else(|| now::hud()?.UseButton().live()?.graphic().live()?.material().live()?.shader().live().filter(|s| s.name().to_string().contains("Desat")));
    let Some(shader) = found else { S.failed.set(true); warning!("[Colorblind] the grey shader is missing, the carrier sees colours."); return None };
    let m = Material::new(shader);
    game::keep(m);
    m.SetFloat("_Desat", 1.0);
    m.SetColor("_Color", Color::WHITE);
    MATERIAL.set(m);
    Some(m)
}
/// Every camera that draws on the screen, or already into `into`.
fn screen_cameras(own: Camera, into: RenderTexture) -> Vec<Camera> {
    Camera::allCameras().iter().filter(|c| c.alive() && c.enabled() && !c.same(own) && { let t = c.targetTexture(); !t.alive() || t.same(into) }).collect()
}
static C_VECTOR3: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector3\0");
static C_VECTOR2: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector2\0");
static C_COLOR: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Color\0");
static C_INT: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System\0", "Int32\0");
fn quad(w: f32, h: f32) -> Mesh {
    let m = Mesh::new();
    game::keep(m);
    m.set_vertices(Arr::values(C_VECTOR3.get(), &[v3(-w, -h, 0.0), v3(w, -h, 0.0), v3(-w, h, 0.0), v3(w, h, 0.0)]));
    m.set_uv(Arr::values(C_VECTOR2.get(), &[v2(0.0, 0.0), v2(1.0, 0.0), v2(0.0, 1.0), v2(1.0, 1.0)]));
    m.set_colors(Arr::values(C_COLOR.get(), &[Color::WHITE; 4]));
    m.set_triangles(Arr::values(C_INT.get(), &[0, 2, 1, 2, 3, 1]));
    m.RecalculateBounds();
    m
}
fn attach(main: Camera) {
    let Some(material) = material() else { return };
    let (w, h) = (Screen::width().max(8), Screen::height().max(8));
    let picture = RenderTexture::new_Int32_Int32_Int32_RenderTextureFormat(w, h, 24, RenderTextureFormat::ARGB32);
    picture.set_name("UCColorblindFrame");
    picture.Create();
    material.set_mainTexture(picture);
    // a layer that the game does not draw
    let layer = (24..=31).rev().find(|l| main.cullingMask() & 1 << l == 0).unwrap_or(31);
    let root = GameObject::named("UCColorblindFx");
    root.transform().set_position(v3(5000.0, 5000.0, 0.0));
    let part = |name: &str, z: f32| { let go = GameObject::named(name); go.set_layer(layer); go.transform().SetParent_Transform_Boolean(root.transform(), false); go.transform().set_localPosition(v3(0.0, 0.0, z)); go };
    let own = part("QuadCam", -5.0).add::<Camera>();
    own.set_orthographic(true);
    own.set_orthographicSize(1.0);
    own.set_nearClipPlane(0.1);
    own.set_farClipPlane(20.0);
    own.set_cullingMask(1 << layer);
    own.set_clearFlags(CameraClearFlags::SolidColor);
    own.set_backgroundColor(Color::BLACK);
    own.set_allowHDR(false);
    own.set_allowMSAA(false);
    let quad_go = part("Quad", 0.0);
    quad_go.add::<MeshFilter>().set_mesh(quad(w as f32 / h as f32, 1.0));
    let r = quad_go.add::<MeshRenderer>();
    r.set_sharedMaterial(material);
    r.set_shadowCastingMode(ShadowCastingMode::Off);
    r.set_receiveShadows(false);
    let cameras = screen_cameras(own, picture);
    let mut depth = main.depth();
    for c in &cameras { c.set_targetTexture(picture); depth = depth.max(c.depth()); }
    own.set_depth(depth + 1.0);
    rlog!("[Colorblind] black-and-white view attached ({w}x{h}, layer {layer}, {} cameras).", cameras.len());
    *GREYED.borrow_mut() = Some(Grey { root: Gc::new(root), own: Gc::new(own), main: Gc::new(main), picture: Gc::new(picture), cameras: cameras.into_iter().map(Gc::new).collect() });
}
fn detach() {
    let Some(g) = GREYED.take() else { return };
    for c in g.cameras.iter().filter(|c| c.alive() && c.targetTexture().same(g.picture.get())) { c.set_targetTexture(RenderTexture::NULL); }
    if g.root.alive() { UObject::Destroy(g.root.get()); }
    if let Some(m) = MATERIAL.get().live() { m.set_mainTexture(Texture::NULL); }
    if g.picture.alive() { g.picture.Release(); UObject::Destroy(g.picture.get()); }
}
/// The view still fits the screen and every camera.
fn fits(main: Camera) -> bool {
    let g = GREYED.borrow();
    let Some(g) = g.as_ref() else { return false };
    let p = g.picture.get();
    if !g.root.alive() || !p.alive() || !g.main.alive() || !g.main.same(main) || !main.targetTexture().same(p) || p.width() != Screen::width() || p.height() != Screen::height() { return false; }
    let l = screen_cameras(g.own.get(), p);
    l.len() == g.cameras.len() && l.iter().all(|c| c.targetTexture().same(p))
}
on_load! { round::on_clear("Colorblind", detach); }
every_frame! { TICK; while { COLORBLIND.active() || GREYED.borrow().is_some() } {
    if engine::time() < S.next.get() { return; }
    S.next.set(engine::time() + 0.25);
    let Some(main) = Camera::main().live().filter(|_| wanted() && !S.failed.get()) else { return detach() };
    if fits(main) { return; }
    detach();
    if let Err(e) = guard(|| attach(main)) { S.failed.set(true); detach(); warning!("[Colorblind] the view failed: {e}"); }
} }

il2::on_test! {
    // grey: how it is; grey heal: as after the scan
    "grey" => |a| {
        if a.first() == Some(&"heal") { healed(COLORBLIND.id()); }
        let cameras = GREYED.borrow().as_ref().map(|g| g.cameras.iter().filter(|c| c.alive()).map(|c| c.name().to_string()).collect::<Vec<_>>());
        let tasks: Vec<u8> = COLORBLIND.holder().and_then(now::data).map(|d| d.Tasks().iter().map(|t| t.TypeId()).collect()).unwrap_or_default();
        format!("mine {} cured {} wanted {} failed {} cameras {cameras:?} scan {:?} tasks {tasks:?}", COLORBLIND.mine(), S.cured.get(), wanted(), S.failed.get(), scan_task())
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_of_the_scan() { assert_eq!((super::progress(0), super::progress(1), super::progress(2)), (vec![], vec![33, 67], vec![25, 50, 75])); }
}
