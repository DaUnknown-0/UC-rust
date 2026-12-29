//! The small scene below the text: a few figures, buttons and signs that show in seconds what a role does. The scenes are lines of text (`demos.txt`):
//! ```text
//! # Bounty_Hunter 8 .05 .95           name, seconds of one round, faded in until .05 and out from .95 (left out: always there)
//! F sher #edb838 x:-1.5,.03-.16>-.45  a figure walks to -.45 between 3 % and 16 % of the round and looks where it walks
//! F imp red x:0 l dead:.2-.3          looks left; falls over
//! B kill @sher .16-.24                a button pops up over the figure `sher`; `kill` or a picture, `-` is an empty plate
//! R 0 red .7 .2-.34                   a ring runs away from x 0, this large
//! T HIT|.6=MISS green 1 @imp a:.3-.36/.5-.6    a word, another one from 60 % on
//! S dot red .1 x:.5 y:-.3 a:.4-.5     a soft dot; also ring, smoke, streak, box (.9x.06) or a picture with its height
//! ```
//! A track is a start and steps, `x:-1.5,.1-.2>.4`; `.1-.2` alone goes to 1, `.1-.2/.5-.6` to 1 and back to 0. `@key+.2`: where that one stands.
//! `*.5` times, `~.4@8` swings by 40 %, 8 radians a second. More words: `c:grey,.2-.3` other colour, `w:` `h:` `s:` size, `left` grows from its
//! left end, `walk:.2`, `l!` never turns around, `ghost` without a shadow, `o:509` in front.
use crate::book::{Entry, Team};
use crate::{film, menu};
use uc_base::prelude::*;

pub const PLATE: i32 = 504;
const FLOOR: f32 = -0.36;
const BUTTON_Y: f32 = 0.22;
const RED: Color = Color::rgb(0.93, 0.28, 0.28);
const DEMOS: &str = include_str!("demos.txt");

// ---- the language

#[derive(Clone, Copy, PartialEq, Debug)]
struct Step { from: f32, to: f32, value: f32 }
#[derive(Clone, PartialEq, Debug, Default)]
struct Track { at: Option<String>, start: f32, steps: Vec<Step>, times: f32, swing: (f32, f32) }
fn num(s: &str) -> Option<f32> { s.parse().ok() }
fn range(s: &str) -> Option<(f32, f32)> { let (a, b) = s.split_once('-')?; Some((num(a)?, num(b)?)) }
fn seg(p: f32, a: f32, b: f32) -> f32 { if p <= a { 0.0 } else if p >= b { 1.0 } else { (p - a) / (b - a) } }
fn ease(x: f32) -> f32 { x * x * (3.0 - 2.0 * x) }
impl Track {
    fn fixed(v: f32) -> Track { Track { start: v, times: 1.0, ..Track::default() } }
    fn parse(s: &str) -> Option<Track> {
        let mut t = Track::fixed(0.0);
        let s = match s.split_once('~') { Some((s, w)) => { let (a, f) = w.split_once('@')?; t.swing = (num(a)?, num(f)?); s } None => s };
        let s = match s.split_once('*') { Some((s, f)) => { t.times = num(f)?; s } None => s };
        for part in s.split(',') {
            if let Some(k) = part.strip_prefix('@') { let (k, off) = k.split_at(k.find(['+', '-']).unwrap_or(k.len())); t.at = Some(k.into()); t.start = if off.is_empty() { 0.0 } else { num(off)? }; }
            else if let Some(v) = num(part) { t.start = v; }
            else if let Some((r, v)) = part.split_once('>') { let (from, to) = range(r)?; t.steps.push(Step { from, to, value: num(v)? }); }
            else if let Some((a, b)) = part.split_once('/') { for (r, value) in [(a, 1.0), (b, 0.0)] { let (from, to) = range(r)?; t.steps.push(Step { from, to, value }); } }
            else { let (from, to) = range(part)?; t.steps.push(Step { from, to, value: 1.0 }); }
        }
        Some(t)
    }
    fn at(&self, p: f32, time: f32, places: &BTreeMap<String, f32>) -> f32 {
        let mut v = self.start;
        for s in &self.steps { if p >= s.from { v += (s.value - v) * if s.to > s.from { ease(seg(p, s.from, s.to)) } else { 1.0 }; } }
        let v = v * self.times * (1.0 - self.swing.0 + self.swing.0 * (time * self.swing.1).sin());
        v + self.at.as_ref().and_then(|k| places.get(k)).copied().unwrap_or(0.0)
    }
    fn moving(&self, p: f32) -> bool { self.steps.iter().any(|s| p > s.from && p < s.to) }
    /// To the left (true) or right, None before the first step.
    fn way(&self, p: f32) -> Option<bool> { let mut v = self.start; let mut way = None; for s in self.steps.iter().filter(|s| p >= s.from) { if s.value != v { way = Some(s.value < v); } v = s.value; } way }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Figure, Button, Ring, Word, Sprite }
#[derive(Clone, PartialEq, Debug)]
struct Line { what: What, name: String, color: Color, size: (f32, f32), x: Track, y: Option<Track>, tracks: Vec<(char, Track)>, tint: Option<(Color, Track)>, dead: Option<(f32, f32)>, left: Option<bool>, fixed: bool, ghost: bool, bar: bool, order: Option<i32>, windows: Vec<(f32, f32)> }
#[derive(PartialEq, Debug)]
struct Demo { seconds: f32, fade: Option<(f32, f32)>, lines: Vec<Line> }
fn color(s: &str, own: Color) -> Option<Color> {
    Some(match s {
        "red" => RED, "blue" => Color::rgb(0.38, 0.66, 1.0), "green" => Color::rgb(0.45, 0.88, 0.5), "gray" => Color::rgb(0.62, 0.62, 0.66), "cyan" => Color::rgb(0.55, 0.9, 1.0), "orange" => Color::rgb(1.0, 0.62, 0.2),
        "purple" => Color::rgb(0.72, 0.55, 1.0), "dark" => Color::rgb(0.22, 0.22, 0.26), "white" => Color::rgb(0.88, 0.88, 0.92), "accent" => menu::ACCENT, "pure" => Color::WHITE, "black" => Color::BLACK, "grey" => Color::rgb(0.5, 0.5, 0.55), "own" => own,
        hex => { let n = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?; ui_game::hex(n) }
    })
}
fn line(s: &str, own: Color) -> Option<Line> {
    let mut w = s.split_whitespace();
    let kind = w.next()?;
    let mut l = Line { what: What::Figure, name: w.next()?.into(), color: Color::WHITE, size: (0.19, 0.0), x: Track::fixed(0.0), y: None, tracks: Vec::new(), tint: None, dead: None, left: None, fixed: false, ghost: false, bar: false, order: None, windows: Vec::new() };
    match kind {
        "F" => l.color = color(w.next()?, own)?,
        "B" => { l.what = What::Button; l.x = Track::parse(w.next()?)?; }
        "R" => { l.what = What::Ring; l.x = Track::parse(&l.name)?; l.color = color(w.next()?, own)?; l.size.0 = num(w.next()?)?; }
        "T" => { l.what = What::Word; l.color = color(w.next()?, own)?; l.size.0 = num(w.next()?)?; l.x = Track::parse(w.next()?)?; }
        "S" => { l.what = What::Sprite; l.color = color(w.next()?, own)?; let s = w.next()?; l.size = match s.split_once('x') { Some((a, b)) => (num(a)?, num(b)?), None => (num(s)?, 0.0) }; }
        _ => return None,
    }
    for t in w {
        match t.split_once(':') {
            Some(("x", v)) => l.x = Track::parse(v)?, Some(("y", v)) => l.y = Some(Track::parse(v)?), Some(("dead", v)) => l.dead = Some(range(v)?), Some(("o", v)) => l.order = Some(v.parse().ok()?), Some(("size", v)) => l.size.0 = num(v)?,
            Some(("c", v)) => { let (c, t) = v.split_once(',')?; l.tint = Some((color(c, own)?, Track::parse(t)?)); }
            Some(("walk", v)) => l.tracks.push(('k', Track::parse(v)?)),
            Some((k @ ("a" | "w" | "h" | "s"), v)) => l.tracks.push((k.chars().next()?, Track::parse(v)?)),
            Some(_) => return None,
            None => match t { "l" => l.left = Some(true), "l!" | "r!" => { l.left = Some(t == "l!"); l.fixed = true; } "ghost" => l.ghost = true, "left" => l.bar = true, r => for r in r.split(',') { l.windows.push(range(r)?); } },
        }
    }
    Some(l)
}
/// The scene of a role, or the one of its team. The first line that cannot be read ends up in the error.
fn demo(name: &str, own: Color) -> Option<Result<Demo, String>> {
    let text = DEMOS.split("\n# ").find_map(|d| { let (head, lines) = d.trim_start_matches("# ").split_once('\n')?; let (title, rest) = head.trim_end().split_once(' ')?; (title.replace('_', " ") == name).then_some((rest, lines)) })?;
    let mut n = text.0.split_whitespace().filter_map(num);
    let seconds = n.next()?;
    let lines: Result<Vec<Line>, String> = text.1.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| line(l, own).ok_or_else(|| format!("{name}: {l}"))).collect();
    Some(lines.map(|lines| Demo { seconds, fade: n.next().zip(n.next()), lines }))
}

// ---- on the screen

enum Actor {
    Figure { root: Gc<Transform>, group: Gc<Transform>, body: Gc<SpriteRenderer>, visor: Gc<SpriteRenderer>, shadow: Gc<SpriteRenderer>, phase: f32 },
    Button { root: Gc<Transform>, plate: Gc<SpriteRenderer>, icon: Gc<SpriteRenderer> },
    Word(Gc<TextMeshPro>, Cell<usize>),
    Sprite(Gc<SpriteRenderer>, f32),
}
struct Play { demo: Demo, actors: Vec<Actor>, time: Cell<f32> }
struct State { panel: Held<GameObject>, at: Cell<(Vector3, Vector2)>, stage: Held<GameObject>, play: RefCell<Option<Play>> }
static S: MainCell<State> = MainCell::new(State { panel: Held::new(GameObject::NULL), at: Cell::new((Vector3::ZERO, Vector2::ZERO)), stage: Held::new(GameObject::NULL), play: RefCell::new(None) });
static BODY: Icon = Icon::new(asset!("overlay_crew_body.png"), 100.0);
static VISOR: Icon = Icon::new(asset!("overlay_crew_visor.png"), 100.0);
static HAT: Icon = uc_base::art::icon("hats.hunter_1.png", 115.0);
macro_rules! pictures { ($($n:literal)*) => {
    fn stored(name: &str) -> Option<Sprite> { match name { $($n => { static I: Icon = Icon::new(asset!(concat!($n, ".png")), 100.0); Some(I.get()) })* "hats.hunter_1" => Some(HAT.get()), _ => None } }
    #[cfg(test)]
    const PICTURES: &[&str] = &["hats.hunter_1", $($n),*];
} }

pub fn place(panel: GameObject, at: Vector3, size: Vector2) { S.panel.set(panel); S.at.set((at, size)); }
pub fn clear() { film::clear(); S.play.take(); S.stage.set(GameObject::NULL); }
pub fn show(e: &Entry) {
    if let Some(old) = S.stage.get().live() { UObject::Destroy(old); }
    clear();
    let Some(panel) = S.panel.get().live() else { return };
    let (at, size) = S.at.get();
    let stage = menu::child(panel, "UCHelpStage");
    stage.transform().set_localPosition(at);
    menu::rect(stage, "UCHelpRect", v3(0.0, 0.0, 0.01), size, Color::BLACK.alpha(0.4), 503);
    menu::rect(stage, "UCHelpRect", v3(0.0, FLOOR, 0.0), v2(size.x - 0.1, 0.014), Color::WHITE.alpha(0.08), 504);
    let tag = menu::text(stage.transform(), "DEMO", 0.7, Color::WHITE.alpha(0.28), TextAlignmentOptions::Left, 510);
    tag.transform().set_localPosition(v3(-size.x / 2.0 + 0.1, -size.y / 2.0 + 0.1, -0.1));
    S.stage.set(stage);
    let team = match e.team { Team::Impostor => "impostor", Team::Crew => "crew", Team::Modifier => "modifier", _ => "neutral" };
    match demo(&e.name, e.color).or_else(|| demo(team, e.color)) {
        Some(Ok(d)) => { let actors = d.lines.iter().map(|l| actor(stage, l)).collect(); *S.play.borrow_mut() = Some(Play { demo: d, actors, time: Cell::new(0.0) }); animate(0.0); }
        Some(Err(l)) => warning!("[Help] line not understood: {l}"),
        None => {}
    }
    film::want(&e.name);
}
fn high(s: Sprite) -> f32 { if s.alive() { (2.0 * s.bounds().extents.y).max(0.01) } else { 1.0 } }
fn actor(stage: GameObject, l: &Line) -> Actor {
    let none = l.color.alpha(0.0);
    match l.what {
        What::Figure => {
            let root = menu::child(stage, "UCStageFig");
            let k = l.size.0;
            let shadow = menu::sprite(root, "shadow", fx::dot(), Vector3::ZERO, none, 505);
            shadow.transform().set_localScale(v3(k * 2.6, k * 0.7, 1.0));
            let group = menu::child(root, "bodyGroup");
            let body = menu::sprite(group, "body", BODY.get(), v3(0.0, high(BODY.get()) * k / 2.0, 0.0), none, 506);
            body.transform().set_localScale(Vector3::ONE * k);
            let visor = menu::sprite(body.gameObject(), "visor", VISOR.get(), v3(0.40, 0.54, 0.0), none, 507);
            Actor::Figure { root: Gc::new(root.transform()), group: Gc::new(group.transform()), body: Gc::new(body), visor: Gc::new(visor), shadow: Gc::new(shadow), phase: l.name.bytes().map(|b| b as f32 * 0.37).sum::<f32>() % 6.28 }
        }
        What::Button => {
            let root = menu::child(stage, "UCStageBtn");
            let plate = menu::sprite(root, "plate", fx::dot(), Vector3::ZERO, none, 508);
            plate.transform().set_localScale(Vector3::ONE * 0.46);
            let s = match &*l.name { "-" => Sprite::NULL, "kill" => now::hud().and_then(|h| h.KillButton().graphic().live()).map_or(Sprite::NULL, |g| g.sprite()), n => stored(n).unwrap_or(Sprite::NULL) };
            let icon = menu::sprite(root, "icon", s, Vector3::ZERO, none, 509);
            icon.transform().set_localScale(Vector3::ONE * (0.3 / high(s)));
            Actor::Button { root: Gc::new(root.transform()), plate: Gc::new(plate), icon: Gc::new(icon) }
        }
        What::Ring => Actor::Sprite(Gc::new(menu::sprite(stage, "UCStageFx", fx::ring(), Vector3::ZERO, none, 508)), 1.0),
        What::Word => Actor::Word(Gc::new(menu::text(stage.transform(), "", l.size.0, none, TextAlignmentOptions::Center, 510)), Cell::new(usize::MAX)),
        What::Sprite => {
            let (s, order) = match &*l.name { "dot" => (fx::dot(), 506), "ring" => (fx::ring(), 507), "smoke" => (fx::smoke(), 507), "streak" => (fx::streak(), 508), "box" => (Sprite::NULL, 505), n => (stored(n).unwrap_or(Sprite::NULL), 507) };
            let order = l.order.unwrap_or(order);
            if l.name == "box" { return Actor::Sprite(Gc::new(menu::rect(stage, "UCStageBox", Vector3::ZERO, v2(l.size.0, l.size.1), none, order)), 0.0); }
            Actor::Sprite(Gc::new(menu::sprite(stage, "UCStagePic", s, Vector3::ZERO, none, order)), if ["dot", "ring", "smoke", "streak"].contains(&&*l.name) { 1.0 } else { 1.0 / high(s) })
        }
    }
}
/// The frame of the open window.
pub fn tick() {
    let Some(stage) = S.stage.get().live() else { return };
    if HOLD.get() >= 0.0 { if let Some(p) = S.play.borrow().as_ref() { p.time.set(HOLD.get() * p.demo.seconds); } return animate(0.0); }
    if !film::tick(stage, S.at.get().1) { animate(engine::delta_time()); }
}
/// For tests: only the drawn scenes, stopped at this part.
pub static HOLD: MainCell<Cell<f32>> = MainCell::new(Cell::new(-1.0));
fn animate(by: f32) {
    let play = S.play.borrow();
    let Some(play) = play.as_ref() else { return };
    let t = play.time.get() + by;
    play.time.set(t);
    let d = &play.demo;
    let p = t / d.seconds % 1.0;
    let env = d.fade.map_or(1.0, |(a, b)| ease(seg(p, 0.0, a)) * (1.0 - ease(seg(p, b, 1.0))));
    let mut places = BTreeMap::new();
    for (l, a) in d.lines.iter().zip(&play.actors) {
        let get = |k: char| l.tracks.iter().find(|x| x.0 == k).map(|x| x.1.at(p, t, &places));
        let x = l.x.at(p, t, &places);
        let y = |other: f32| l.y.as_ref().map_or(other, |y| y.at(p, t, &places));
        let c = l.tint.as_ref().map_or(l.color, |(c, k)| l.color.lerp(*c, k.at(p, t, &places).clamp(0.0, 1.0)));
        let alpha = get('a').unwrap_or(1.0).clamp(0.0, 1.0) * env;
        let running = |ends: &[(f32, f32)]| ends.iter().find(|(a, b)| p > *a && p < *b).map(|(a, b)| seg(p, *a, *b));
        match a {
            Actor::Figure { root, group, body, visor, shadow, phase } => {
                if !root.alive() { return; }
                let walk = if l.x.moving(p) { 1.0 } else { get('k').unwrap_or(0.0) };
                let left = if l.fixed { l.left } else { l.x.way(p).or(l.left) }.unwrap_or(false);
                let cycle = t * 11.0 + phase;
                root.set_localPosition(v3(x, FLOOR + y(0.0), -0.1));
                let fall = l.dead.map_or(0.0, |(a, b)| if a == b { 1.0 } else { ease(seg(p, a, b)) });
                if fall > 0.0 { group.set_localRotation(Quaternion::euler_z(-82.0 * fall)); group.set_localPosition(v3(0.06 * fall, -0.02 * fall, 0.0)); }
                else { group.set_localRotation(Quaternion::euler_z(cycle.sin() * 5.0 * walk)); group.set_localPosition(v3(0.0, cycle.sin().abs() * 0.03 * walk, 0.0)); }
                body.set_flipX(left);
                visor.set_flipX(left);
                visor.transform().set_localPosition(v3(if left { -0.40 } else { 0.40 }, 0.54, 0.0));
                body.set_color(c.alpha(alpha));
                visor.set_color(Color::WHITE.alpha(alpha));
                shadow.set_color(Color::BLACK.alpha(if l.ghost { 0.0 } else { 0.35 * alpha }));
                places.insert(l.name.clone(), x);
            }
            Actor::Button { root, plate, icon } => {
                if !root.alive() { return; }
                let k = running(&l.windows).unwrap_or(0.0);
                let (up, out) = (ease(seg(k, 0.0, 0.16)), 1.0 - ease(seg(k, 0.78, 1.0)));
                let a = if k > 0.0 { up * out } else { 0.0 };
                plate.set_color(Color::new(0.04, 0.05, 0.09, 0.85 * a));
                icon.set_color(Color::WHITE.alpha(a));
                if a > 0.0 { root.set_localPosition(v3(x, y(BUTTON_Y) + 0.015 * (t * 3.2).sin(), -0.15)); root.set_localScale(Vector3::ONE * ((0.55 + 0.45 * up + 0.16 * (up * std::f32::consts::PI).sin()) * out)); }
            }
            Actor::Word(w, shown) => {
                if !w.alive() { return; }
                let mut words = l.name.split('|').map(|w| w.split_once('=').and_then(|(at, w)| Some((num(at)?, w))).unwrap_or((0.0, w))).enumerate().filter(|(_, (at, _))| p >= *at);
                if let Some((i, (_, word))) = words.by_ref().last() { if shown.replace(i) != i { w.set_text(word.replace('_', " ")); } }
                w.transform().set_localPosition(v3(x, y(0.24), -0.15));
                w.set_color(c.alpha(alpha));
            }
            Actor::Sprite(r, unit) if l.what == What::Ring => {
                if !r.alive() { return; }
                let k = running(&l.windows);
                r.set_color(c.alpha(k.map_or(0.0, |k| 0.85 * (1.0 - k))));
                if let Some(k) = k { r.transform().set_localPosition(v3(x, y(FLOOR + 0.25), -0.12)); r.transform().set_localScale(Vector3::ONE * (0.12 + l.size.0 * k) * *unit); }
            }
            Actor::Sprite(r, unit) => {
                if !r.alive() { return; }
                let size = if *unit == 0.0 { v2(get('w').unwrap_or(l.size.0).max(0.001), get('h').unwrap_or(l.size.1).max(0.001)) }
                    else if l.size.1 > 0.0 { v2(get('w').unwrap_or(l.size.0), get('h').unwrap_or(l.size.1)) } else { v2(1.0, 1.0) * (get('s').unwrap_or(l.size.0) * unit) };
                let up = if l.name == "box" && l.tracks.iter().any(|t| t.0 == 'h') { size.y / 2.0 } else { 0.0 };
                r.transform().set_localScale(v3(size.x, size.y, 1.0));
                r.transform().set_localPosition(v3(if l.bar { x + size.x / 2.0 } else { x }, y(FLOOR + 0.25) + up, -0.1));
                r.set_color(c.alpha(alpha));
            }
        }
    }
}
// The pictures that the scenes name. How large they are is said there.
pictures! { "overlay_bolt_a" "overlay_bolt_b" "overlay_console" "saboteur_sabotage" "overlay_vial" "silencer_silence" "illusionist_record" "illusionist_playback" "maniac_bomb" "maniac_pass" "overlay_bomb" "overlay_burst" "manipulator_fake" "scout_transparent" "collector_relic" "collector_collect" "poltergeist_door" "poltergeist_hex" "werewolf_bloodring" "overlay_wolfhead" "werewolf_transform" "hunter_shoot" "overlay_silverbolt" "pelican_swallow" "overlay_pelican" }
#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> Track { Track::parse(s).unwrap() }
    #[test]
    fn tracks() {
        let none = BTreeMap::new();
        let at = |s: &str, p: f32| t(s).at(p, 0.0, &none);
        assert_eq!([at("-1.5,.1-.2>.5,.6-.8>-1", 0.0), (at("-1.5,.1-.2>.5,.6-.8>-1", 0.15) * 100.0).round() / 100.0, at("-1.5,.1-.2>.5,.6-.8>-1", 0.5), at("-1.5,.1-.2>.5,.6-.8>-1", 1.0)], [-1.5, -0.5, 0.5, -1.0]);
        assert_eq!([at(".1-.2/.5-.6*.5", 0.0), at(".1-.2/.5-.6*.5", 0.3), at(".1-.2/.5-.6*.5", 0.7), at("2,.3-.3>4", 0.3), at(".4-.5", 0.9)], [0.0, 0.5, 0.0, 4.0, 1.0]);
        assert_eq!(t("@a-.3").at(0.0, 0.0, &[("a".to_string(), 1.0)].into()), 0.7);
        assert_eq!([t("0,.1-.2>1,.5-.6>-1").way(0.0), t("0,.1-.2>1,.5-.6>-1").way(0.3), t("0,.1-.2>1,.5-.6>-1").way(0.9)], [None, Some(false), Some(true)]);
        for bad in ["x", ".1-", "1~2", ".1-.2>x"] { assert_eq!(Track::parse(bad), None, "{bad}"); }
    }
    /// Every line can be read, every picture and every figure that is followed exists.
    #[test]
    fn all_scenes() {
        for d in DEMOS.split("\n# ") {
            let head = d.trim_start_matches("# ").lines().next().unwrap();
            let name = head.split(' ').next().unwrap().replace('_', " ");
            let d = demo(&name, Color::WHITE).unwrap_or_else(|| panic!("{head}")).unwrap();
            assert!(d.lines.len() > 1 && d.seconds > 3.0, "{head}");
            let mut figures: Vec<&str> = Vec::new();
            for l in &d.lines {
                for k in l.tracks.iter().map(|t| &t.1).chain([&l.x]).chain(l.y.as_ref()).filter_map(|t| t.at.as_deref()) { assert!(figures.contains(&k), "{head}: {k}"); }
                match l.what { What::Figure => figures.push(&l.name), What::Button => assert!(["-", "kill"].contains(&&*l.name) || PICTURES.contains(&&*l.name), "{head}: {}", l.name), What::Sprite => assert!(["dot", "ring", "smoke", "streak", "box"].contains(&&*l.name) || PICTURES.contains(&&*l.name), "{head}: {}", l.name), _ => {} }
                if [What::Button, What::Ring].contains(&l.what) { assert!(!l.windows.is_empty(), "{head}"); }
            }
        }
    }
}
