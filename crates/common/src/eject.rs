//! A drawn scene in place of the exile of the game, played from a document: objects with key frames, wobble and flicker, particles, sounds,
//! shaking, flashes, bars above and below. The figure of the game takes part in it. The page that draws these scenes uses the same rules.
//! Nothing in here knows a mod: pictures and sounds come through `Source`. Unknown's Collection, Atlas and Halloween play their scenes with it.
use crate::assets::Cue;
use crate::now;
use game::*;
use il2::prelude::*;
use il2::task;
use kit::json::Json;
use std::collections::BTreeMap;

const PPU: f32 = 180.0;
const VIEW_W: f32 = 11.0;
const VIEW_H: f32 = 6.2;
/// Side of `task_eject_px.png` in units.
const PX: f32 = 0.16;

// ---- the document

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ease { Smooth, Linear, In, Out, Back, InBack, Hold }
impl Ease {
    fn of(name: &str) -> Ease { match name { "lin" => Ease::Linear, "in" => Ease::In, "out" => Ease::Out, "back" => Ease::Back, "inback" => Ease::InBack, "hold" => Ease::Hold, _ => Ease::Smooth } }
    fn at(self, u: f32) -> f32 {
        const C: f32 = 1.70158;
        match self {
            Ease::Linear => u,
            Ease::In => u * u,
            Ease::Out => 1.0 - (1.0 - u) * (1.0 - u),
            Ease::Back => { let v = u - 1.0; 1.0 + v * v * ((C + 1.0) * v + C) }
            Ease::InBack => u * u * ((C + 1.0) * u - C),
            Ease::Hold => if u < 1.0 { 0.0 } else { 1.0 },
            Ease::Smooth => u * u * (3.0 - 2.0 * u),
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Key { t: f32, v: f32, arc: f32, ease: Ease }
type Track = Vec<Key>;
fn sample(l: &[Key], t: f32, default: f32) -> f32 {
    let (Some(first), Some(last)) = (l.first(), l.last()) else { return default };
    if t <= first.t { return first.v; }
    let Some(i) = l.iter().position(|k| t < k.t) else { return last.v };
    if i == 0 { return first.v; }
    let (p, n) = (l[i - 1], l[i]);
    if n.ease == Ease::Hold { return p.v; }
    let u = (t - p.t) / (n.t - p.t).max(1e-6);
    p.v + (n.v - p.v) * n.ease.at(u) + n.arc * 4.0 * u * (1.0 - u)
}
/// Between two times with soft ends; always without times.
fn envelope(t: f32, span: Option<(f32, f32)>) -> f32 {
    let Some((from, to)) = span else { return 1.0 };
    if t < from || t > to { return 0.0; }
    ((t - from) / 0.12).min(1.0) * ((to - t) / 0.12).min(1.0)
}

const PROPERTIES: [(&str, f32); 9] = [("x", 0.0), ("y", 0.0), ("rot", 0.0), ("sx", 1.0), ("sy", 1.0), ("s", 1.0), ("a", 1.0), ("b", 1.0), ("flip", 1.0)];
const N: usize = PROPERTIES.len();
fn property(name: &str) -> Option<usize> { PROPERTIES.iter().position(|p| p.0 == name) }
struct Wobble { of: usize, strength: f32, frequency: f32, phase: f32, span: Option<(f32, f32)> }
struct Flicker { strength: f32, frequency: f32, span: Option<(f32, f32)> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Parent { None, Unknown, Player, Object(usize) }
struct Thing { id: String, sprite: String, z: i32, screen: bool, pivot: Vector2, parent: Parent, depth: f32, hide: Option<f32>, tint: Color, base: [f32; N], tracks: [Track; N], wobble: Vec<Wobble>, flicker: Option<Flicker> }
struct Emitter {
    sprite: String, z: i32, stretch: bool, from: f32, to: f32, rate: f32, burst: Option<f32>, count: usize,
    area: [f32; 4], speed: [f32; 4], pull: [f32; 2], drag: f32, life: [f32; 2], size: [f32; 2], grow: f32, spin: [f32; 2], turn: [f32; 2], tint: Color, alpha: f32, fade: [f32; 2],
}
#[derive(Default)]
struct Event { t: f32, sound: Option<(String, f32)>, shake: Option<(f32, f32)>, flash: Option<(Color, f32, f32)> }
pub struct Scene { pub id: String, pub skip: bool, pub length: f32, text: (f32, f32), bounds: Vector2, camera: [Track; 3], things: Vec<Thing>, player: Thing, emitters: Vec<Emitter>, events: Vec<Event> }
pub struct Doc { top: f32, bottom: f32, opens: f32, vignette: f32, pub scenes: Vec<Scene> }

fn f(j: &Json) -> f32 { j.num() as f32 }
fn or(j: &Json, key: &str, default: f32) -> f32 { if j.has(key) { f(&j[key]) } else { default } }
fn array<const K: usize>(j: &Json, key: &str, default: [f32; K]) -> [f32; K] { if j.has(key) { core::array::from_fn(|i| f(&j[key][i])) } else { default } }
fn color(j: &Json) -> Color {
    let Some(n) = j.str().strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()) else { return Color::WHITE };
    let c = |shift: u32| (n >> shift & 255) as f32 / 255.0;
    Color::rgb(c(16), c(8), c(0))
}
fn span(j: &Json) -> Option<(f32, f32)> { j.has("t0").then(|| (f(&j["t0"]), f(&j["t1"]))) }
fn keys<const K: usize>(j: &Json, index: impl Fn(&str) -> Option<usize>) -> [Track; K] {
    let mut tracks: [Track; K] = core::array::from_fn(|_| Vec::new());
    for k in j.list() {
        let (t, ease) = (f(&k[0]), Ease::of(k[2].str()));
        for (name, v) in k[1].map() {
            let Some(i) = index(name) else { continue };
            tracks[i].push(Key { t, v: f(v), ease, arc: if name == "y" { f(&k[1]["arc"]) } else { 0.0 } });
        }
    }
    for l in &mut tracks { l.sort_by(|a, b| a.t.total_cmp(&b.t)); }
    tracks
}
fn thing(j: &Json, before: &[Thing]) -> Thing {
    let parent = match j["parent"].str() {
        "" => Parent::None,
        "player" => Parent::Player,
        id => before.iter().position(|o| o.id == id).map_or(Parent::Unknown, Parent::Object),
    };
    let flicker = &j["flicker"];
    Thing {
        id: j["id"].str().into(), sprite: j["sprite"].str().into(), z: f(&j["z"]) as i32, screen: j["screen"].bool(), pivot: { let [x, y] = array(j, "pivot", [0.5, 0.5]); v2(x, y) }, parent,
        depth: or(j, "depth", 1.0), hide: j.has("hide").then(|| f(&j["hide"])), tint: color(&j["tint"]), base: core::array::from_fn(|i| or(j, PROPERTIES[i].0, PROPERTIES[i].1)), tracks: keys(&j["keys"], property),
        wobble: j["wobble"].list().iter().filter_map(|w| Some(Wobble { of: property(w["p"].str())?, strength: f(&w["amp"]), frequency: f(&w["f"]), phase: f(&w["ph"]), span: span(w) })).collect(),
        flicker: (!flicker.is_null()).then(|| Flicker { strength: f(&flicker["amp"]), frequency: f(&flicker["f"]), span: span(flicker) }),
    }
}
fn emitter(j: &Json) -> Emitter {
    Emitter {
        sprite: j["sprite"].str().into(), z: f(&j["z"]) as i32, stretch: j["stretch"].bool(), from: f(&j["t0"]), to: f(&j["t1"]), rate: f(&j["rate"]), burst: j.has("burst").then(|| f(&j["burst"])), count: f(&j["n"]) as usize,
        area: array(j, "area", [0.0; 4]), speed: array(j, "vel", [0.0; 4]), pull: array(j, "acc", [0.0; 2]), drag: f(&j["drag"]), life: array(j, "life", [1.0; 2]), size: array(j, "size", [0.2; 2]), grow: f(&j["grow"]),
        spin: array(j, "spin", [0.0; 2]), turn: array(j, "rot", [0.0; 2]), tint: color(&j["tint"]), alpha: or(j, "a", 1.0), fade: array(j, "fade", [0.15, 0.35]),
    }
}
fn scene(j: &Json) -> Scene {
    let mut things = Vec::new();
    for o in j["objects"].list() { let t = thing(o, &things); things.push(t); }
    let player = thing(&j["player"], &things);
    Scene {
        id: j["id"].str().into(), skip: j["skip"].bool(), length: f(&j["length"]), text: { let [at, takes] = array(j, "text", [1.2, 2.6]); (at, takes) }, bounds: { let [w, h] = array(j, "bounds", [12.0, 6.8]); v2(w, h) },
        camera: keys(&j["camera"], |n| ["x", "y", "z"].iter().position(|p| *p == n)), things, player, emitters: j["emitters"].list().iter().map(emitter).collect(),
        events: j["events"].list().iter().map(|e| Event {
            t: f(&e["t"]), sound: e["sound"].text().map(|s| (s.to_string(), or(e, "vol", 0.7))), shake: e.has("shake").then(|| (f(&e["shake"][0]), f(&e["shake"][1]))),
            flash: e.has("flash").then(|| (color(&e["flash"][0]), f(&e["flash"][1]), f(&e["flash"][2]))),
        }).collect(),
    }
}
pub fn parse(text: &str) -> Result<Doc, String> {
    let j = Json::parse(text)?;
    let c = &j["cinema"];
    Ok(Doc { top: or(c, "top", 0.8), bottom: or(c, "bottom", 0.55), opens: or(c, "in", 0.45), vignette: or(c, "vignette", 0.5), scenes: j["scenes"].list().iter().map(scene).collect() })
}

// ---- where everything is at a time

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place { x: f32, y: f32, turn: f32, sx: f32, sy: f32, alpha: f32, bright: f32 }
fn local(o: &Thing, t: f32) -> Place {
    use core::f32::consts::TAU;
    let mut v: [f32; N] = core::array::from_fn(|i| sample(&o.tracks[i], t, o.base[i]));
    for w in &o.wobble { let k = envelope(t, w.span); if k > 0.0 { v[w.of] += w.strength * (TAU * w.frequency * t + w.phase).sin() * k; } }
    let [x, y, turn, sx, sy, s, alpha, bright, flip] = v;
    let shine = o.flicker.as_ref().map_or(1.0, |f| {
        let w = TAU * f.frequency * t;
        1.0 - f.strength * (0.5 + 0.5 * (0.5 * w.sin() + 0.3 * (w * 1.73 + 1.3).sin() + 0.2 * (w * 2.71 + 2.1).sin())) * envelope(t, f.span).max(0.0)
    });
    Place { x, y, turn, sx: s * sx * if flip < 0.0 { -1.0 } else { 1.0 }, sy: s * sy, alpha: alpha * shine, bright }
}
fn within(w: Place, parent: Option<Place>) -> Place {
    let Some(p) = parent else { return w };
    let (sin, cos) = p.turn.to_radians().sin_cos();
    let (x, y) = (w.x * p.sx, w.y * p.sy);
    Place { x: p.x + x * cos - y * sin, y: p.y + x * sin + y * cos, turn: p.turn + w.turn * if p.sx * p.sy < 0.0 { -1.0 } else { 1.0 }, sx: w.sx * p.sx, sy: w.sy * p.sy, alpha: w.alpha * p.alpha, bright: w.bright }
}

/// Where the pictures and sounds of a scene come from.
#[derive(Clone, Copy)]
pub struct Source { pub picture: fn(&str) -> Option<Vec<u8>>, pub sound: fn(&str) -> Option<&'static Cue> }

// ---- on screen

struct Speck { r: Gc<SpriteRenderer>, t: Gc<Transform>, of: usize, size: f32, x: f32, y: f32, vx: f32, vy: f32, life: f32, age: f32, wide: f32, scale: f32, turn: f32, spin: f32 }
struct Shown { t: Gc<Transform>, r: Gc<SpriteRenderer> }
struct Figure { t: Gc<Transform>, scale: Vector3, off: Vector2, parts: Vec<Gc<SpriteRenderer>>, hidden: bool, alpha: f32 }
pub struct Run {
    doc: &'static Doc, scene: &'static Scene, source: Source, screen_of: Gc<ExileController>, t: f32,
    world: Gc<Transform>, screen: Gc<Transform>, figure: Option<Figure>, base: f32, layer: i32, sorting: i32, low: i32, high: i32,
    shown: Vec<Shown>, specks: Vec<Speck>, spare: Vec<Speck>, fired: Vec<bool>, bursts: Vec<bool>, due: Vec<f32>, shake: (f32, f32, f32), flash_at: (f32, f32, f32, Color),
    flash: Gc<SpriteRenderer>, top: Gc<SpriteRenderer>, bottom: Gc<SpriteRenderer>, sprites: BTreeMap<String, Gc<Sprite>>, textures: BTreeMap<String, Gc<Texture2D>>, seed: u32,
    /// Set it before `play`: nothing shakes, a flash is faint.
    pub calm: bool,
}
fn random(seed: &mut u32) -> f32 { *seed ^= *seed << 13; *seed ^= *seed >> 17; *seed ^= *seed << 5; (*seed >> 8) as f32 / 16_777_216.0 }
fn below(name: &str, layer: i32, parent: Transform) -> GameObject { let go = GameObject::named(name); go.set_layer(layer); go.transform().SetParent_Transform_Boolean(parent, false); go }

impl Run {
    /// Puts the scene in place of what the exile screen shows. `shown_as`: who flies when the game itself throws nobody out.
    pub fn new(doc: &'static Doc, scene: &'static Scene, source: Source, ec: ExileController, shown_as: Option<NetworkedPlayerInfo>) -> Run {
        let layer = ec.gameObject().layer();
        let player = ec.Player();
        let mut flies = false;
        if !scene.skip && player.alive() {
            let data = ec.initData();
            flies = !data.is_null() && data.networkedPlayer().alive();
            if let Some(d) = shown_as.filter(|_| !flies) {
                player.gameObject().SetActive(true);
                player.UpdateFromPlayerData(d, PlayerOutfitType::Default, PlayerMaterial_MaskType::Exile, false, Delegate::NULL, false);
                if let Some(n) = player.cosmetics().live().and_then(|c| c.nameText().live()) { n.gameObject().SetActive(false); }
                flies = true;
            }
            flies &= player.gameObject().activeSelf();
        }
        // everything is drawn between and around the renderers of the figure
        let (mut sorting, mut low, mut high) = (0, i32::MAX, i32::MIN);
        if flies { for r in player.all_in_children::<Renderer>(true).iter() { sorting = r.sortingLayerID(); low = low.min(r.sortingOrder()); high = high.max(r.sortingOrder()); } }
        if low == i32::MAX {
            let text = ec.Text().live().map(|t| t.gameObject().get::<Renderer>()).filter(|r| r.alive());
            sorting = text.map_or(0, |r| r.sortingLayerID());
            low = text.map_or(0, |r| r.sortingOrder() - 5);
            high = low;
        }
        let stay: Vec<Transform> = [player.live().map(|p| p.transform()), ec.Text().live().map(|t| t.transform()), ec.ImpostorText().live().map(|t| t.transform())].into_iter().flatten().collect();
        for r in ec.all_in_children::<Renderer>(true).iter().filter(|r| r.alive()) { let t = r.transform(); if !stay.iter().any(|s| t.IsChildOf(*s)) { r.set_enabled(false); } }
        for p in ec.all_in_children::<ParticleSystem>(true).iter().filter(|p| p.alive()) { p.Stop(); }
        if player.alive() && !flies { player.gameObject().SetActive(false); }

        let (half_h, half_w) = engine::camera_half();
        let aspect = half_w / half_h.max(0.001);
        let half_h = half_h / ec.transform().lossyScale().y.max(0.001);
        let base = (2.0 * half_h * aspect / VIEW_W).max(2.0 * half_h / VIEW_H);
        let visible = half_h / base;
        let world = below("Eject_World", layer, ec.transform()).transform();
        world.set_localPosition(v3(0.0, 0.0, 1.0));
        let screen = below("Eject_Screen", layer, ec.transform()).transform();
        screen.set_localPosition(v3(0.0, 0.0, 0.5));
        screen.set_localScale(v3(base, base, 1.0));
        let figure = flies.then(|| Figure::new(player.transform(), world, base));

        let none = || Gc::new(SpriteRenderer::NULL);
        let mut run = Run {
            doc, scene, source, screen_of: Gc::new(ec), t: 0.0, world: Gc::new(world), screen: Gc::new(screen), figure, base, layer, sorting, low, high, shown: Vec::new(), specks: Vec::new(), spare: Vec::new(),
            fired: vec![false; scene.events.len()], bursts: vec![false; scene.emitters.len()], due: vec![0.0; scene.emitters.len()], shake: (0.0, 0.0, 0.0), flash_at: (-9.0, 0.0, 0.0, Color::CLEAR), flash: none(), top: none(), bottom: none(),
            calm: false, sprites: BTreeMap::new(), textures: BTreeMap::new(), seed: 0x9E37_79B9 ^ scene.id.bytes().fold(7, |h: u32, b| h.wrapping_mul(31).wrapping_add(b as u32)) | 1,
        };
        for o in &scene.things {
            let s = if o.sprite.is_empty() { Shown { t: Gc::new(below(&o.id, layer, world).transform()), r: none() } } else {
                let r = run.renderer(if o.screen { screen } else { world }, &o.sprite, o.pivot, if o.screen { high + 60 + o.z } else { run.order(o.z) }, &o.id);
                Shown { t: Gc::new(r.transform()), r: Gc::new(r) }
            };
            run.shown.push(s);
        }
        const MIDDLE: Vector2 = v2(0.5, 0.5);
        let vignette = run.renderer(screen, "task_eject_vignette.png", MIDDLE, high + 70, "Eject_Vignette");
        if let Some(s) = vignette.sprite().live() {
            let size = s.bounds().extents;
            vignette.transform().set_localScale(v3(visible * aspect * 1.04 / size.x, visible * 1.04 / size.y, 1.0));
            vignette.set_color(Color::WHITE.alpha(doc.vignette));
        }
        let mut plain = |pivot, order, name| run.renderer(screen, "task_eject_px.png", pivot, order, name);
        let (flash, top, bottom) = (plain(MIDDLE, high + 72, "Eject_Flash"), plain(v2(0.5, 1.0), high + 75, "Eject_Top"), plain(v2(0.5, 0.0), high + 75, "Eject_Bottom"));
        flash.transform().set_localScale(v3(40.0 / PX, 20.0 / PX, 1.0));
        flash.set_color(Color::CLEAR);
        for (bar, y) in [(top, visible), (bottom, -visible)] { bar.set_color(Color::BLACK); bar.transform().set_localPosition(v3(0.0, y, -0.1)); }
        (run.flash, run.top, run.bottom) = (Gc::new(flash), Gc::new(top), Gc::new(bottom));
        for (text, y) in [(ec.Text(), visible - doc.top * 0.55), (ec.ImpostorText(), -visible + doc.bottom * 0.5)] {
            let Some(text) = text.live() else { continue };
            text.transform().set_localPosition(v3(0.0, y * base, text.transform().localPosition().z));
            if let Some(r) = text.gameObject().get::<Renderer>().live() { r.set_sortingLayerID(sorting); r.set_sortingOrder(high + 80); }
        }
        run.draw();
        run
    }
    fn order(&self, z: i32) -> i32 { if z < 0 { self.low + z } else { self.high + 1 + z } }
    fn sprite(&mut self, file: &str, pivot: Vector2) -> Sprite {
        let key = format!("{file}|{:.3},{:.3}", pivot.x, pivot.y);
        if let Some(s) = self.sprites.get(&key) { return s.get(); }
        let texture = match self.textures.get(file) {
            Some(t) => t.get(),
            None => {
                let Some(bytes) = (self.source.picture)(file) else { warning!("[Eject] the picture {file} is missing"); return Sprite::NULL };
                let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::RGBA32, false);
                if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, game::bytes(&bytes), false) { warning!("[Eject] {file} is no picture"); return Sprite::NULL; }
                t.set_wrapMode(TextureWrapMode::Clamp);
                t.Apply_Boolean_Boolean(false, true);
                keep(t);
                self.textures.insert(file.into(), Gc::new(t));
                t
            }
        };
        let s = Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(texture, Rect::new(0.0, 0.0, texture.width() as f32, texture.height() as f32), pivot, PPU, 0, SpriteMeshType::FullRect);
        keep(s);
        self.sprites.insert(key, Gc::new(s));
        s
    }
    fn renderer(&mut self, parent: Transform, file: &str, pivot: Vector2, order: i32, name: &str) -> SpriteRenderer {
        let r = below(name, self.layer, parent).add::<SpriteRenderer>();
        r.set_sprite(self.sprite(file, pivot));
        r.set_sortingLayerID(self.sorting);
        r.set_sortingOrder(order);
        r
    }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * random(&mut self.seed) }

    pub fn step(&mut self, dt: f32) {
        let (from, to) = (self.t, self.t + dt);
        for (i, e) in self.scene.emitters.iter().enumerate() {
            match e.burst {
                Some(at) => if at >= from && at < to && !core::mem::replace(&mut self.bursts[i], true) { for _ in 0..e.count { self.spawn(i); } },
                None => if to > e.from && from < e.to {
                    self.due[i] += e.rate * (to.min(e.to) - from.max(e.from));
                    while self.due[i] >= 1.0 { self.due[i] -= 1.0; self.spawn(i); }
                },
            }
        }
        for i in (0..self.specks.len()).rev() {
            let p = &mut self.specks[i];
            let e = &self.scene.emitters[p.of];
            let k = (1.0 - e.drag * dt).max(0.0);
            p.vx = (p.vx + e.pull[0] * dt) * k;
            p.vy = (p.vy + e.pull[1] * dt) * k;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.turn += p.spin * dt;
            p.scale *= (1.0 + e.grow * dt).max(0.0);
            p.age += dt;
            if p.age >= p.life { if p.r.alive() { p.r.set_enabled(false); } let gone = self.specks.remove(i); self.spare.push(gone); }
        }
        for (i, e) in self.scene.events.iter().enumerate() {
            if e.t < from || e.t >= to || core::mem::replace(&mut self.fired[i], true) { continue; }
            if let Some((name, volume)) = &e.sound { if let Some(c) = (self.source.sound)(name) { c.play(volume * 0.8); } }
            if let Some((seconds, strength)) = e.shake.filter(|_| !self.calm) { self.shake = (e.t + seconds, seconds, strength); }
            if let Some((color, alpha, seconds)) = e.flash { self.flash_at = (e.t, seconds, alpha, color); }
        }
        self.t = to;
        self.draw();
    }
    fn spawn(&mut self, i: usize) {
        let e = &self.scene.emitters[i];
        let old = self.spare.iter().position(|p| p.r.alive() && { let o = &self.scene.emitters[p.of]; o.sprite == e.sprite && o.z == e.z }).map(|at| self.spare.swap_remove(at));
        let (r, size) = match old {
            Some(p) => (p.r, p.wide),
            None => {
                let r = self.renderer(self.world.get(), &e.sprite, v2(0.5, 0.5), self.order(e.z), "Eject_Part");
                let wide = r.sprite().live().map_or(0.2, |s| { let b = s.bounds().extents; b.x.max(b.y) * 2.0 });
                (Gc::new(r), wide)
            }
        };
        r.set_enabled(true);
        let p = Speck {
            t: Gc::new(r.transform()), r, of: i, wide: size, x: self.between(e.area[0], e.area[2]), y: self.between(e.area[1], e.area[3]), vx: self.between(e.speed[0], e.speed[2]), vy: self.between(e.speed[1], e.speed[3]),
            life: self.between(e.life[0], e.life[1]), age: 0.0, size: self.between(e.size[0], e.size[1]), scale: 1.0, turn: self.between(e.turn[0], e.turn[1]), spin: self.between(e.spin[0], e.spin[1]),
        };
        self.specks.push(p);
    }
    fn draw(&mut self) {
        let (t, scene) = (self.t, self.scene);
        let [x, y, z] = &scene.camera;
        let z = sample(z, t, 1.0);
        let reach = |bounds: f32, view: f32| (bounds / 2.0 - view / 2.0 / z).max(0.0);
        let (rx, ry) = (reach(scene.bounds.x, VIEW_W), reach(scene.bounds.y, VIEW_H));
        let (cx, cy) = (sample(x, t, 0.0).clamp(-rx, rx), sample(y, t, 0.0).clamp(-ry, ry));
        let (until, seconds, strength) = self.shake;
        let (mut sx, mut sy) = (0.0, 0.0);
        if t < until && seconds > 0.0 { let k = (until - t) / seconds * strength; sx = self.between(-k, k); sy = self.between(-k, k); }
        let s = self.base * z;
        self.world.set_localScale(v3(s, s, 1.0));
        self.world.set_localPosition(v3((-cx + sx) * s, (-cy + sy) * s, 1.0));

        let mut at: Vec<Option<Place>> = vec![None; scene.things.len()];
        for (i, o) in scene.things.iter().enumerate().filter(|(_, o)| o.parent != Parent::Player) {
            let mut w = within(local(o, t), if let Parent::Object(p) = o.parent { at[p] } else { None });
            if !o.screen && o.parent == Parent::None && o.depth != 1.0 { w.x += cx * (1.0 - o.depth); w.y += cy * (1.0 - o.depth); }
            at[i] = Some(w);
            self.put(i, o, w);
        }
        let p = &scene.player;
        let mut me = within(local(p, t), if let Parent::Object(i) = p.parent { at[i] } else { None });
        let hidden = scene.skip || self.figure.is_none() || p.hide.is_some_and(|h| t >= h);
        if hidden { me.alpha = 0.0; }
        if let Some(f) = &mut self.figure { f.put(me, hidden); }
        for (i, o) in scene.things.iter().enumerate().filter(|(_, o)| o.parent == Parent::Player) { self.put(i, o, within(local(o, t), Some(me))); }

        for p in self.specks.iter().filter(|p| p.r.alive()) {
            let e = &scene.emitters[p.of];
            let u = p.age / p.life;
            let alpha = e.alpha * (u / e.fade[0].max(1e-3)).min((1.0 - u) / e.fade[1].max(1e-3)).min(1.0);
            let k = p.size / p.wide.max(0.001) * p.scale;
            let turn = if e.stretch && (p.vx != 0.0 || p.vy != 0.0) { p.vx.atan2(-p.vy).to_degrees() } else { p.turn };
            p.t.set_localPosition(v3(p.x, p.y, -0.3));
            p.t.set_localRotation(Quaternion::euler_z(turn));
            p.t.set_localScale(v3(k, k, 1.0));
            p.r.set_color(e.tint.alpha(alpha.clamp(0.0, 1.0)));
        }
        let (since, seconds, alpha, color) = self.flash_at;
        let k = 1.0 - (t - since) / seconds.max(0.001);
        self.flash.set_color(if k > 0.0 && k <= 1.0 { color.alpha(alpha * k * if self.calm { 0.2 } else { 1.0 }) } else { Color::CLEAR });
        let open = Ease::Out.at((t / self.doc.opens.max(0.01)).clamp(0.0, 1.0));
        for (bar, height) in [(&self.top, self.doc.top), (&self.bottom, self.doc.bottom)] { bar.transform().set_localScale(v3(40.0 / PX, height * open / PX, 1.0)); }
    }
    fn put(&self, i: usize, o: &Thing, w: Place) {
        let s = &self.shown[i];
        if !s.t.alive() { return; }
        s.t.set_localPosition(v3(w.x, w.y, i as f32 * -0.0005));
        s.t.set_localRotation(Quaternion::euler_z(w.turn));
        s.t.set_localScale(v3(w.sx, w.sy, 1.0));
        if !s.r.alive() { return; }
        let alpha = w.alpha.clamp(0.0, 1.0);
        s.r.set_enabled(alpha > 0.003);
        s.r.set_color(Color::new(o.tint.r * w.bright, o.tint.g * w.bright, o.tint.b * w.bright, alpha));
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        for t in [self.world.get(), self.screen.get()] { if t.alive() { UObject::Destroy(t.gameObject()); } }
        for s in self.sprites.values() { if s.alive() { UObject::Destroy(s.get()); } }
        for t in self.textures.values() { if t.alive() { UObject::Destroy(t.get()); } }
    }
}
impl Figure {
    /// The figure of the game, one unit high from now on and turning around the middle of its body.
    fn new(t: Transform, world: Transform, base: f32) -> Figure {
        t.SetParent_Transform_Boolean(world, true);
        t.set_localRotation(Quaternion::IDENTITY);
        let s = t.localScale();
        t.set_localScale(v3(s.x.abs(), s.y.abs(), s.z));
        world.set_localScale(v3(base, base, 1.0));
        let parts: Vec<SpriteRenderer> = t.all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive()).collect();
        let body = parts.iter().filter(|r| r.enabled() && r.gameObject().activeInHierarchy() && r.sprite().alive()).map(|r| r.bounds()).max_by(|a, b| (a.extents.x * a.extents.y).total_cmp(&(b.extents.x * b.extents.y)));
        let (mut scale, mut off) = (t.localScale(), Vector2::ZERO);
        if let Some(b) = body.filter(|b| b.extents.x * b.extents.y > 0.0) {
            let h = b.extents.y * 2.0 / world.lossyScale().y;
            let k = if h > 0.01 { 1.0 / h } else { 1.0 };
            let middle = world.InverseTransformPoint(b.center) - t.localPosition();
            scale = scale * k;
            off = middle.xy() * k;
        }
        Figure { t: Gc::new(t), scale, off, parts: parts.into_iter().map(Gc::new).collect(), hidden: false, alpha: 1.0 }
    }
    fn put(&mut self, w: Place, hidden: bool) {
        if !self.t.alive() { return; }
        if hidden { if !core::mem::replace(&mut self.hidden, true) { self.t.gameObject().SetActive(false); } return; }
        self.t.set_localScale(v3(self.scale.x * w.sx, self.scale.y * w.sy, self.scale.z));
        self.t.set_localRotation(Quaternion::euler_z(w.turn));
        let (sin, cos) = w.turn.to_radians().sin_cos();
        let (x, y) = (self.off.x * w.sx, self.off.y * w.sy);
        self.t.set_localPosition(v3(w.x - (x * cos - y * sin), w.y - (x * sin + y * cos), self.t.localPosition().z));
        let alpha = w.alpha.clamp(0.0, 1.0);
        for r in self.parts.iter().filter(|r| r.alive()) { let c = r.color(); if (c.a - alpha).abs() > 0.004 { r.set_color(c.alpha(alpha)); } }
        self.alpha = alpha;
    }
}

/// Plays it in place of the animation of the game and lets the exile go on afterwards, as the game does. Ends with the exile screen.
pub fn play(mut run: Run) {
    static LIVE: MainCell<RefCell<Option<task::Task>>> = MainCell::new(RefCell::new(None));
    for (name, _) in run.scene.events.iter().filter_map(|e| e.sound.as_ref()) { if let Some(c) = (run.source.sound)(name) { c.warm(); } }
    let ec = run.screen_of.get();
    let there = Gc::new(ec);
    ec.StopAllCoroutines();
    let fade = |from: Color, to: Color| if let Some(h) = now::hud() { h.StartCoroutine_IEnumerator(h.CoFadeFullScreen(from, to, 0.2, false)); };
    let job = task::spawn_while(move || there.alive(), async move {
        fade(Color::BLACK, Color::CLEAR);
        let ec = run.screen_of.get();
        ec.StartCoroutine_IEnumerator(ec.HandleText(run.scene.text.0, run.scene.text.1));
        while run.t < run.scene.length {
            if let Err(e) = guard(core::panic::AssertUnwindSafe(|| run.step(task::delta().min(0.05)))) { warning!("[Eject] a step failed: {e}"); break; }
            task::next_frame().await;
        }
        let data = run.screen_of.initData();
        let impostor = run.screen_of.ImpostorText().live().filter(|_| !data.is_null() && data.confirmImpostor() && data.networkedPlayer().alive()).map(Gc::new);
        if let Some(t) = &impostor { t.gameObject().SetActive(true); }
        let mut u: f32 = 0.0;
        while u < if impostor.is_some() { 1.6 } else { 0.6 } {
            if let Some(t) = &impostor {
                let k = u / 0.3;
                let s = if k < 1.0 { 0.2 + 0.9 * k } else { 1.1 - 0.1 * ((u - 0.3) / 0.2).clamp(0.0, 1.0) };
                t.transform().set_localScale(v3(s, s, s));
            }
            let _ = guard(core::panic::AssertUnwindSafe(|| run.step(task::delta().min(0.05))));
            task::next_frame().await;
            u += task::delta();
        }
        fade(Color::CLEAR, Color::BLACK);
        task::wait(0.25).await;
        let ec = run.screen_of.get();
        drop(run);
        let airship: AirshipExileController = ec.cast();
        if airship.is_null() { ec.WrapUp(); } else { airship.StartCoroutine_IEnumerator(airship.WrapUpAndSpawn()); }
    });
    if let Some(old) = LIVE.replace(Some(job)) { old.stop(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn void() -> Doc { parse(include_str!("../../../mods/uc_res/eject_void.json")).unwrap() }
    #[test]
    fn the_scene_of_the_void() {
        let d = void();
        let s = &d.scenes[0];
        assert_eq!((s.id.as_str(), s.length, s.text, s.things.len(), s.emitters.len(), s.events.len()), ("void", 6.4, (1.0, 2.6), 8, 4, 10));
        let glow = s.things.iter().find(|o| o.id == "riftGlow").unwrap();
        assert_eq!(glow.parent, Parent::Object(3));
        assert_eq!(s.things[3].id, "rift");
        // small at first, open at 2.75, gone after 3.78
        let size = |t| local(&s.things[3], t).sx;
        assert!(size(1.0) == 0.0 && (size(2.75) - 1.25).abs() < 1e-4 && size(4.0) == 0.0);
        // the figure turns around twice in between
        assert!(local(&s.player, 4.5).sx < 0.0 && local(&s.player, 5.05).sx > 0.0);
    }
    #[test]
    fn keys_are_sampled_like_on_the_page() {
        let k = |t, v, ease| Key { t, v, arc: 0.0, ease };
        let l = [k(0.0, 0.0, Ease::Linear), k(1.0, 10.0, Ease::Linear), k(2.0, 20.0, Ease::Hold), k(3.0, 30.0, Ease::Smooth)];
        assert_eq!([-1.0, 0.5, 1.5, 2.0, 2.5, 9.0].map(|t| sample(&l, t, 0.0)), [0.0, 5.0, 10.0, 20.0, 25.0, 30.0]);
        assert_eq!(sample(&[], 1.0, 7.0), 7.0);
        assert!((Ease::Back.at(1.0) - 1.0).abs() < 1e-6 && Ease::Back.at(0.8) > 1.0 && Ease::InBack.at(0.2) < 0.0);
    }
    #[test]
    fn children_follow_and_mirror() {
        let p = Place { x: 1.0, y: 2.0, turn: 90.0, sx: -2.0, sy: 2.0, alpha: 0.5, bright: 1.0 };
        let w = within(Place { x: 1.0, y: 0.0, turn: 10.0, sx: 1.0, sy: 1.0, alpha: 0.5, bright: 0.7 }, Some(p));
        assert!((w.x - 1.0).abs() < 1e-5 && (w.y - 0.0).abs() < 1e-5 && w.turn == 80.0 && w.sx == -2.0 && w.alpha == 0.25 && w.bright == 0.7);
        assert_eq!(envelope(0.5, Some((1.0, 2.0))), 0.0);
        assert_eq!(envelope(1.5, Some((1.0, 2.0))), 1.0);
    }
}
