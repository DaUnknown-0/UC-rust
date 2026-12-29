//! The scenes in 3D (UCHelp3D): rendered loops from the asset repository, `help3d/`. A picture of the empty place, and a sheet of tiles from which every
//! frame takes what is different. Loaded when a role is picked, until then (and without the net) the drawn scene is shown. At most four stay.
use crate::stage;
use game::keep;
use kit::json::Json;
use uc_base::prelude::*;

const FILES: [&str; 4] = ["anim", "plate", "atlas", "alpha"];
const MOST: usize = 4 << 20;
struct File { name: String, size: usize, sha: String }
type List = Vec<(String, Vec<File>)>;
/// Tiles of one frame: which place, which tile of the sheet.
struct Header { w: i32, h: i32, fps: i32, tile: i32, slot: i32, cols: i32, aw: i32, ah: i32, fade: Vec<f32>, frames: Vec<Vec<(i32, i32)>> }
struct Film { role: String, head: Header, plate: Gc<Texture2D>, sheet: Gc<Texture2D>, picture: Gc<Sprite>, material: Gc<Material>, meshes: RefCell<Vec<Option<Gc<Mesh>>>>, seen: Cell<f32> }
struct View { root: Gc<GameObject>, film: std::rc::Rc<Film>, plate: Gc<SpriteRenderer>, mesh: Gc<MeshFilter>, from: f32, frame: Cell<usize>, faded: Cell<bool> }
struct State { list: RefCell<Option<std::rc::Rc<List>>>, loaded: RefCell<Vec<std::rc::Rc<Film>>>, loading: RefCell<Vec<String>>, failed: RefCell<BTreeMap<String, f32>>, view: RefCell<Option<View>>, wanted: RefCell<String>, busy: Cell<bool> }
static S: MainCell<State> = MainCell::new(State {
    list: RefCell::new(None), loaded: RefCell::new(Vec::new()), loading: RefCell::new(Vec::new()), failed: RefCell::new(BTreeMap::new()), view: RefCell::new(None), wanted: RefCell::new(String::new()), busy: Cell::new(false),
});
/// `UC_HELP3D_SOURCE`: another copy, only on this computer or of our own repository.
fn source() -> String {
    const OURS: &str = "https://raw.githubusercontent.com/DaUnknown-0/UnknownsCollection-Assets/";
    if let Ok(s) = std::env::var("UC_HELP3D_SOURCE") { let s = format!("{}/", s.trim().trim_end_matches('/')); if s.starts_with("http://127.0.0.1:") || s.starts_with(OURS) { return s; } }
    format!("{OURS}main/help3d/")
}
fn get(name: &str, limit: usize) -> Result<Vec<u8>, String> {
    let r = kit::http::Request { url: &(source() + name), agent: "UnknownsCollection", silence: 20, limit, ..Default::default() }.send()?;
    if r.ok() { Ok(r.body) } else { Err(format!("HTTP {}", r.status)) }
}
fn parse_list(text: &str) -> Result<List, String> {
    let j = Json::parse(text)?;
    if j["format"].int() != 1 { return Err("unknown format".into()); }
    let file = |f: &Json| {
        let (name, size, sha) = (f["file"].str(), f["size"].int(), f["sha256"].str());
        let (stem, kind) = name.rsplit_once('.')?;
        let plain = !stem.is_empty() && stem.len() <= 80 && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && ["jpg", "png", "json"].contains(&kind);
        (plain && sha.len() == 64 && (1..=MOST as i64).contains(&size)).then(|| File { name: name.into(), size: size as usize, sha: sha.into() })
    };
    Ok(j["roles"].map().iter().filter_map(|(role, r)| Some((role.clone(), FILES.iter().map(|k| file(&r[*k])).collect::<Option<Vec<_>>>()?))).collect())
}
fn parse_header(text: &str) -> Result<Header, String> {
    let j = Json::parse(text)?;
    let n = |k: &str| j[k].int() as i32;
    let (atlas, bytes) = (j["atlas"].list(), unbase64(j["tiles"].str()));
    let side = |i: usize| atlas.get(i).map_or(0, |a| a.int() as i32);
    let mut h = Header { w: n("w"), h: n("h"), fps: n("fps"), tile: n("tile"), slot: n("slot"), cols: n("cols"), aw: side(0), ah: side(1), fade: j["fade"].list().iter().map(|f| f.num() as f32).collect(), frames: Vec::new() };
    let count = n("frames");
    if j["format"].int() != 2 || !(16..=2048).contains(&h.w) || !(16..=1024).contains(&h.h) || !(1..=60).contains(&h.fps) || !(1..=600).contains(&count) || h.tile < 4 || h.slot < h.tile + 2 || h.cols < 1
        || !(h.slot..=4096).contains(&h.aw) || !(h.slot..=4096).contains(&h.ah) || h.fade.len() != count as usize { return Err("header".into()); }
    let mut at = bytes.iter().map(|b| *b as i32);
    let mut byte = || at.next().ok_or("too short");
    for _ in 0..count {
        let n = byte()? | byte()? << 8;
        let mut tiles = Vec::new();
        for _ in 0..n {
            let (place, tile) = (byte()?, byte()? | byte()? << 8);
            if place % h.cols * h.tile >= h.w || place / h.cols * h.tile >= h.h || tile / (h.aw / h.slot) >= h.ah / h.slot { return Err("tiles".into()); }
            tiles.push((place, tile));
        }
        h.frames.push(tiles);
    }
    Ok(h)
}
fn unbase64(s: &str) -> Vec<u8> {
    let (mut o, mut acc, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for b in s.bytes() {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 { n -= 8; o.push((acc >> n) as u8); }
    }
    o
}

// ---- loading

fn load(role: String) {
    if S.loading.borrow().contains(&role) || S.failed.borrow().get(&role).is_some_and(|at| engine::real_time() - at < 60.0) { return; }
    S.loading.borrow_mut().push(role.clone());
    task::spawn(async move {
        let from = engine::real_time();
        let r = fetch(&role).await;
        S.loading.borrow_mut().retain(|r| *r != role);
        match r {
            Ok(f) => {
                info!("[Help3D] {role}: ready, {} frames, sheet {}x{}, {:.0} ms", f.head.frames.len(), f.head.aw, f.head.ah, (engine::real_time() - from) * 1000.0);
                S.loaded.borrow_mut().push(std::rc::Rc::new(f));
                tidy();
            }
            Err(e) => { info!("[Help3D] {role}: {e}, the drawn scene stays"); S.failed.borrow_mut().insert(role, engine::real_time()); }
        }
    });
}
async fn fetch(role: &str) -> Result<Film, String> {
    task::until(|| !S.busy.get()).await;
    let list = S.list.borrow().clone();
    let list = match list {
        Some(l) => l,
        None => {
            S.busy.set(true);
            let minute = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
            let l = kit::work(move || get(&format!("manifest.json?t={minute}"), MOST).and_then(|b| parse_list(&String::from_utf8_lossy(&b)))).await.and_then(|r| r);
            S.busy.set(false);
            let l = std::rc::Rc::new(l.map_err(|e| format!("no list ({e})"))?);
            *S.list.borrow_mut() = Some(l.clone());
            l
        }
    };
    let files: Vec<(String, usize, String)> = list.iter().find(|(r, _)| r == role).ok_or("not in the list")?.1.iter().map(|f| (f.name.clone(), f.size, f.sha.clone())).collect();
    let (head, pictures) = kit::work(move || {
        let mut d = Vec::new();
        for (name, size, sha) in files { let b = get(&name, size + 1)?; if b.len() != size || kit::hex(&kit::sha256(&b)) != sha { return Err(format!("{name} has the wrong size or checksum")); } d.push(b); }
        Ok::<_, String>((parse_header(&String::from_utf8_lossy(&d[0]))?, d.split_off(1)))
    }).await.and_then(|r| r)?;
    build(role, head, pictures).await
}
/// Dies with the function unless it is kept.
struct Shortlived(Gc<Texture2D>);
impl Drop for Shortlived { fn drop(&mut self) { if self.0.alive() { UObject::Destroy(self.0.get()); } } }
fn picture(d: &[u8], w: i32, h: i32, closed: bool) -> Result<Shortlived, String> {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::RGB24, false);
    let s = Shortlived(Gc::new(t));
    if ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(d), closed) && (t.width(), t.height()) == (w, h) { Ok(s) } else { Err("picture".into()) }
}
/// Bytes of a pixel, and where red, green and blue lie.
fn layout(f: TextureFormat) -> Result<(usize, [usize; 3]), String> {
    Ok(match f { TextureFormat::RGB24 => (3, [0, 1, 2]), TextureFormat::RGBA32 => (4, [0, 1, 2]), TextureFormat::ARGB32 => (4, [1, 2, 3]), TextureFormat::BGRA32 => (4, [2, 1, 0]), TextureFormat::R8 | TextureFormat::Alpha8 => (1, [0; 3]), _ => return Err("texture format".into()) })
}
fn smooth(t: Texture2D) { t.set_wrapMode(TextureWrapMode::Clamp); t.set_filterMode(FilterMode::Bilinear); keep(t); }
async fn build(role: &str, head: Header, d: Vec<Vec<u8>>) -> Result<Film, String> {
    let plate = picture(&d[0], head.w, head.h, true)?;
    task::next_frame().await;
    let (rgb, mask) = (picture(&d[1], head.aw, head.ah, false)?, picture(&d[2], head.aw, head.ah, false)?);
    let ((cb, [r, g, b]), (mb, [m, ..])) = (layout(rgb.0.format())?, layout(mask.0.format())?);
    let (c, a) = (rgb.0.GetRawTextureData().slice().to_vec(), mask.0.GetRawTextureData().slice().to_vec());
    drop((rgb, mask));
    let both = kit::work(move || c.chunks_exact(cb).zip(a.chunks_exact(mb)).flat_map(|(c, a)| [c[r], c[g], c[b], a[m]]).collect::<Vec<u8>>()).await?;
    let need = (head.aw * head.ah * 4) as usize;
    if both.len() < need { return Err("sheet".into()); }
    let sheet = Texture2D::new_Int32_Int32_TextureFormat_Boolean(head.aw, head.ah, TextureFormat::RGBA32, false);
    sheet.LoadRawTextureData(bytes(&both[..need]));
    smooth(sheet);
    sheet.Apply_Boolean_Boolean(false, true);
    let material = Material::new(Shader::Find("Sprites/Default"));
    material.set_mainTexture(sheet);
    keep(material);
    let t = plate.0.get();
    smooth(t);
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, head.w as f32, head.h as f32), v2(0.5, 0.5), 1.0);
    keep(s);
    std::mem::forget(plate);
    Ok(Film { role: role.into(), plate: Gc::new(t), sheet: Gc::new(sheet), picture: Gc::new(s), material: Gc::new(material), meshes: RefCell::new(head.frames.iter().map(|_| None).collect()), seen: Cell::new(engine::real_time()), head })
}
impl Film {
    /// Made when it is shown for the first time.
    fn mesh(&self, i: usize) -> Mesh {
        if let Some(m) = &self.meshes.borrow()[i] { return m.get(); }
        let h = &self.head;
        let (n, white) = (h.frames[i].len(), Color32::from(Color::WHITE.alpha(h.fade[i].clamp(0.0, 1.0))));
        let (mut at, mut uv, mut order) = (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 6));
        for (place, tile) in &h.frames[i] {
            let (x, y, per) = (place % h.cols * h.tile, place / h.cols * h.tile, h.aw / h.slot);
            let (w, tall) = (h.tile.min(h.w - x) as f32, h.tile.min(h.h - y) as f32);
            let (l, t) = (x as f32 - h.w as f32 / 2.0, h.h as f32 / 2.0 - y as f32);
            let (ax, ay, aw, ah) = ((tile % per * h.slot + 1) as f32, (tile / per * h.slot + 1) as f32, h.aw as f32, h.ah as f32);
            let q = at.len() as i32;
            for (right, up) in [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)] { at.push(v3(l + w * right, t - tall * (1.0 - up), 0.0)); uv.push(v2((ax + w * right) / aw, 1.0 - (ay + tall * (1.0 - up)) / ah)); }
            order.extend([q, q + 1, q + 2, q, q + 2, q + 3]);
        }
        let m = Mesh::new();
        keep(m);
        m.set_vertices(game::vectors3(&at));
        m.set_uv(game::vectors2(&uv));
        m.set_colors32(game::colors32(&vec![white; at.len()]));
        m.set_triangles(game::ints(&order));
        m.RecalculateBounds();
        self.meshes.borrow_mut()[i] = Some(Gc::new(m));
        m
    }
}
impl Drop for Film {
    fn drop(&mut self) {
        for m in self.meshes.take().into_iter().flatten() { if m.alive() { UObject::Destroy(m.get()); } }
        for o in [self.material.get().up(), self.picture.get().up(), self.plate.get().up(), self.sheet.get().up()] { let o: UObject = o; if o.alive() { UObject::Destroy(o); } }
    }
}
/// Out with what nobody looked at for ten minutes, and with the oldest beyond four.
fn tidy() {
    let (now, shown) = (engine::real_time(), S.view.borrow().as_ref().map(|v| v.film.role.clone()));
    let mut l = S.loaded.take();
    l.sort_by(|a, b| b.seen.get().total_cmp(&a.seen.get()));
    let mut n = 0;
    l.retain(|f| { n += 1; shown.as_ref() == Some(&f.role) || n <= 4 && now - f.seen.get() < 600.0 });
    *S.loaded.borrow_mut() = l;
}
every_frame! { TIDY @16; when { true } { static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0)); let t = engine::real_time(); if t >= NEXT.get() { NEXT.set(t + 10.0); if !S.loaded.borrow().is_empty() { tidy(); } } } }

// ---- on the stage

pub fn clear() { S.view.take(); S.wanted.borrow_mut().clear(); }
pub fn want(role: &str) { S.view.take(); *S.wanted.borrow_mut() = role.into(); if !S.loaded.borrow().iter().any(|f| f.role == role) { load(role.into()); } }
/// False: not there (yet), the drawn scene has to go on.
pub fn tick(place: GameObject, size: Vector2) -> bool {
    if S.view.borrow().is_none() {
        let film = S.loaded.borrow().iter().find(|f| f.role == *S.wanted.borrow()).cloned();
        let Some(f) = film else { return false };
        *S.view.borrow_mut() = Some(show(f, place, size));
    }
    let v = S.view.borrow();
    let Some(v) = v.as_ref().filter(|v| v.root.alive()) else { return false };
    let (t, h) = (engine::unscaled_time() - v.from, &v.film.head);
    v.film.seen.set(engine::real_time());
    let i = (t * h.fps as f32) as usize % h.frames.len();
    if v.frame.replace(i) != i { v.mesh.set_sharedMesh(v.film.mesh(i)); }
    if !v.faded.get() { let c = Color::WHITE.alpha((t / 0.25).min(1.0)); v.plate.set_color(c); v.film.material.set_color(c); v.faded.set(t >= 0.25); }
    true
}
fn show(film: std::rc::Rc<Film>, place: GameObject, size: Vector2) -> View {
    let t = place.transform();
    for i in 0..t.childCount() { t.GetChild(i).gameObject().SetActive(false); }
    let (w, h) = (film.head.w as f32, film.head.h as f32);
    let root = crate::menu::child(place, "UCHelp3D");
    root.transform().set_localPosition(v3(0.0, 0.0, -0.02));
    root.transform().set_localScale(Vector3::ONE * (size.x / w).min(size.y / h));
    let plate = crate::menu::sprite(root, "plate", film.picture.get(), Vector3::ZERO, Color::WHITE.alpha(0.0), stage::PLATE);
    let frame = crate::menu::child(root, "frame");
    frame.transform().set_localPosition(v3(0.0, 0.0, -0.01));
    let mesh = frame.add::<MeshFilter>();
    let r = frame.add::<MeshRenderer>();
    r.set_sharedMaterial(film.material.get());
    r.set_sortingOrder(stage::PLATE + 1);
    View { root: Gc::new(root), film, plate: Gc::new(plate), mesh: Gc::new(mesh), from: engine::unscaled_time(), frame: Cell::new(usize::MAX), faded: Cell::new(false) }
}
pub fn state() -> String {
    format!("{} listed, loaded {:?}, loading {:?}, shown {:?}", S.list.borrow().as_ref().map_or(0, |l| l.len()), S.loaded.borrow().iter().map(|f| f.role.clone()).collect::<Vec<_>>(), S.loading.borrow(), S.view.borrow().as_ref().map(|v| (v.film.role.clone(), v.frame.get())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64() { for (s, b) in [("TWFu", &b"Man"[..]), ("TWE=", b"Ma"), ("TQ==", b"M"), ("", b""), ("/+8=", &[255, 239])] { assert_eq!(unbase64(s), b); } }
    #[test]
    fn lists() {
        let f = |name: &str| format!(r#"{{"file":"{name}","size":9,"sha256":"{}"}}"#, "a".repeat(64));
        let role = |name: &str| format!(r#"{{"anim":{},"plate":{},"atlas":{},"alpha":{}}}"#, f("a_1.json"), f("p.jpg"), f(name), f("m.png"));
        let l = parse_list(&format!(r#"{{"format":1,"roles":{{"Tesla":{},"Bad":{},"Short":{{"anim":{}}}}}}}"#, role("s.jpg"), role("../s.jpg"), f("a.json"))).unwrap();
        assert_eq!(l.iter().map(|r| (r.0.as_str(), r.1.len())).collect::<Vec<_>>(), [("Tesla", 4)]);
        assert!(parse_list(r#"{"format":2,"roles":{}}"#).is_err());
    }
    #[test]
    fn headers() {
        // one frame with one tile: place 1, tile 2
        let h = |tiles: &str| parse_header(&format!(r#"{{"format":2,"w":32,"h":16,"fps":24,"frames":1,"tile":16,"slot":18,"cols":2,"atlas":[54,18],"fade":[1],"tiles":"{tiles}"}}"#));
        assert_eq!(h("AQABAgA=").unwrap().frames, [[(1, 2)]]);
        for bad in ["AQACAgA=", "AQABAwA=", "AQAB", ""] { assert!(h(bad).is_err(), "{bad}"); }
    }
}
