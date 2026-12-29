//! Music of roles: one piece at a time for the whole mod. The game would play everything on top of each other.
//! ```ignore
//! music::play("werewolf_form", &HOWL, Song { prio: 50, volume: 0.6, left: Some(seconds), looped: true });   // every frame while it should be heard
//! music::stop("werewolf_form");                                                                              // or just stop asking
//! ```
//! The higher `prio` wins, among equals the one that ends sooner; one with an open end never pushes aside one that ends. What was pushed aside
//! goes on where it was. Another piece under the same id starts at once and at its beginning. No music lives through a meeting or a game's end.
use crate::prelude::*;

const FADE: f32 = 0.35;
/// Somebody who does not ask any more (death, error) must not keep the channel.
const FORGOTTEN: f32 = 0.5;
#[derive(Clone, Copy)]
pub struct Song { pub prio: i32, pub volume: f32, pub left: Option<f32>, pub looped: bool }
/// What is played: a sound of ours or a clip of another mod.
pub trait Tune { fn clip(&self) -> Option<AudioClip>; fn name(&self) -> String; }
impl Tune for &'static Cue {
    fn clip(&self) -> Option<AudioClip> { let c = self.ready(); if c.is_none() { self.warm(); } c }
    fn name(&self) -> String { Cue::name(self).into() }
}
impl Tune for AudioClip { fn clip(&self) -> Option<AudioClip> { self.live() } fn name(&self) -> String { self.live().map(|c| UObject(c.0).name().to_string()).unwrap_or_default() } }

struct Asked { id: &'static str, name: String, clip: Gc<AudioClip>, song: Song, end: f32, at: f32, seen: f32 }
struct Playing { id: &'static str, name: String, clip: Gc<AudioClip>, source: Gc<AudioSource>, from: f32, start: f32 }
struct Channel { asked: RefCell<Vec<Asked>>, now: RefCell<Option<Playing>>, fading: RefCell<Option<(Playing, f32)>> }
static C: MainCell<Channel> = MainCell::new(Channel { asked: RefCell::new(Vec::new()), now: RefCell::new(None), fading: RefCell::new(None) });
type Allowed = fn() -> bool;
static SWITCHES: MainCell<RefCell<Vec<(&'static str, Allowed)>>> = MainCell::new(RefCell::new(Vec::new()));
/// The setting of the player that allows this piece.
pub fn switch(id: &'static str, allowed: Allowed) { SWITCHES.borrow_mut().push((id, allowed)) }
fn allowed(id: &str) -> bool { let f = SWITCHES.borrow().iter().find(|s| s.0 == id).map(|s| s.1); f.is_none_or(|f| f()) }

/// Unpacks a piece in the background before it is needed.
pub fn warm(id: &str, tune: &'static Cue) { if allowed(id) { tune.warm(); } }
pub fn play(id: &'static str, tune: impl Tune, song: Song) {
    if !allowed(id) { return stop(id); }
    let (t, name) = (engine::time(), tune.name());
    let clip = tune.clip().unwrap_or(AudioClip::NULL);
    let end = song.left.map_or(f32::MAX, |l| t + l);
    let mut l = C.asked.borrow_mut();
    match l.iter_mut().find(|a| a.id == id) {
        Some(a) => { if a.name != name { a.at = 0.0; a.name = name; } a.clip.set(clip); (a.song, a.end, a.seen) = (song, end, t); }
        None => l.push(Asked { id, name, clip: Gc::new(clip), song, end, at: 0.0, seen: t }),
    }
    drop(l);
    TICK.wake();
}
pub fn stop(id: &str) { C.asked.borrow_mut().retain(|a| a.id != id); }
pub fn stop_all() {
    C.asked.borrow_mut().clear();
    for p in C.now.take().into_iter().chain(C.fading.take().map(|f| f.0)) { silence(&p); }
}
fn silence(p: &Playing) { if let (Some(m), Some(c)) = (SoundManager::instance().live(), p.clip.get().live()) { m.StopSound(c); } }
fn position(p: &Playing) -> f32 { p.source.get().live().map_or(0.0, |s| s.time()) }

every_frame! { TICK @4; {
    if C.asked.borrow().is_empty() && C.now.borrow().is_none() && C.fading.borrow().is_none() { return; }
    stay();
    let t = engine::time();
    C.asked.borrow_mut().retain(|a| t - a.seen <= FORGOTTEN);
    // the old one gets quieter
    let left = C.fading.borrow().as_ref().map(|(p, volume)| (1.0 - (t - p.from) / FADE, *volume, p.source.get()));
    if let Some((k, volume, source)) = left {
        if k > 0.0 && source.alive() { source.set_volume(volume * k * k); } else if let Some((p, _)) = C.fading.take() { silence(&p); }
    }
    let winner = {
        let l = C.asked.borrow();
        l.iter().min_by(|a, b| b.song.prio.cmp(&a.song.prio).then(a.end.total_cmp(&b.end))).map(|a| (a.id, a.name.clone(), a.clip.get(), a.song, a.at))
    };
    let same = match (&*C.now.borrow(), &winner) { (Some(p), Some(w)) => p.id == w.0 && p.name == w.1, (None, None) => true, _ => false };
    if !same {
        if let Some(p) = C.now.take() {
            let another = winner.as_ref().is_some_and(|w| w.0 == p.id);
            if another { silence(&p); } else { push_aside(p, t); }
        }
        if let Some((id, name, clip, song, at)) = &winner { begin(id, name, *clip, song, *at, t); }
        return;
    }
    let (Some(w), Some((from, start, source, clip))) = (winner, C.now.borrow().as_ref().map(|p| (p.from, p.start, p.source.get(), p.clip.get()))) else { return };
    if source.alive() {
        let k = ((t - from) / FADE).clamp(0.0, 1.0);
        source.set_volume(w.3.volume * k * k * (3.0 - 2.0 * k));
    } else if w.3.looped || !clip.alive() || start + (t - from) < clip.length() - 0.1 { begin(w.0, &w.1, w.2, &w.3, w.4, t); } // the game dropped it. One that played to its end stays silent.
} }
fn push_aside(mut p: Playing, t: f32) {
    let (at, volume) = (position(&p), p.source.get().live().map_or(0.0, |s| s.volume()));
    if let Some(a) = C.asked.borrow_mut().iter_mut().find(|a| a.id == p.id && a.name == p.name) { a.at = at; }
    p.from = t;
    if let Some((old, _)) = C.fading.replace(Some((p, volume))) { silence(&old); }
}
/// Without a source as long as its clip is not unpacked; asked again in every turn.
fn begin(id: &'static str, name: &str, clip: AudioClip, song: &Song, at: f32, t: f32) {
    let mut source = AudioSource::NULL;
    if let (Some(c), Some(m)) = (clip.live(), SoundManager::instance().live()) {
        // stopping goes by the clip: the same one must not still be fading
        if C.fading.borrow().as_ref().is_some_and(|f| f.0.clip.get().same(c)) { if let Some((old, _)) = C.fading.take() { silence(&old); } }
        source = m.PlaySound(c, song.looped, 0.0, m.MusicChannel());
        let long = c.length();
        if source.alive() && at > 0.01 && long > 0.05 { source.set_time(if song.looped { at % long } else { at.min(long - 0.01) }); }
    }
    C.now.replace(Some(Playing { id, name: name.into(), clip: Gc::new(clip), source: Gc::new(source), from: t, start: at }));
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { stop_all(); } }
patch! { ENDED = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix { stop_all(); Run } }
on_load! { round::on_reset("Music", stop_all); }

il2::on_test! {
    // music: what plays, where it is and how loud
    "music" => |_| C.now.borrow().as_ref().map_or("silence".into(), |p| { let s = p.source.get(); if s.alive() { format!("{} {} at {:.1} volume {:.2} playing {}", p.id, p.name, s.time(), s.volume(), s.isPlaying()) } else { format!("{} {} without a source", p.id, p.name) } });
}
