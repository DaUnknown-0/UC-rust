//! Button icons and sounds of a mod.
//! ```ignore
//! static ICON: Icon = Icon::new(include_bytes!("../res/x.png"), 115.0);
//! static HIT: Cue = Cue::new("x", include_bytes!("../res/x.ogg"));
//! static LOOP: Cue = Cue::stored(&ASSETS, "x_music");       // x_music.ogg out of the asset repository
//! ICON.get()                 // Sprite, made at the first use; null while its file is not there yet
//! HIT.play(0.8);             // everybody may hear it
//! HIT.play_private(0.8);     // only this player hears it: silent for a stream
//! HIT.play_at(point, 0.8);   // from a place in the world: quieter with the distance, left or right
//! ```
use super::store::Store;
use super::{now, stream};
use game::*;
use il2::prelude::*;
use il2::task;
pub use kit::sound::Pcm;
use std::borrow::Cow;

#[derive(Clone, Copy)]
enum From { Dll(&'static [u8]), Store(&'static Store) }
impl From {
    fn read(self, file: &str) -> Option<Cow<'static, [u8]>> { match self { From::Dll(b) => Some(Cow::Borrowed(b)), From::Store(s) => s.read(file).map(Cow::Owned) } }
    /// Not there, and it will not come any more.
    fn hopeless(self, file: &str) -> bool { match self { From::Dll(_) => false, From::Store(s) => s.hopeless(file) } }
}

pub struct Icon { from: From, file: &'static str, ppu: f32, sprite: MainCell<Held<Sprite>>, bad: MainCell<Cell<bool>> }
impl Icon {
    pub const fn new(png: &'static [u8], pixels_per_unit: f32) -> Self { Self::of(From::Dll(png), "icon", pixels_per_unit) }
    /// A picture of the asset repository, by its file name.
    pub const fn stored(store: &'static Store, file: &'static str, pixels_per_unit: f32) -> Self { Self::of(From::Store(store), file, pixels_per_unit) }
    const fn of(from: From, file: &'static str, ppu: f32) -> Self { Self { from, file, ppu, sprite: MainCell::new(Held::new(Sprite::NULL)), bad: MainCell::new(Cell::new(false)) } }
    pub fn get(&self) -> Sprite {
        let s = self.sprite.get();
        if s.alive() || self.bad.get() { return s; }
        let Some(png) = self.from.read(self.file) else { self.bad.set(self.from.hopeless(self.file)); return Sprite::NULL };
        let s = sprite(&png, self.ppu);
        if s.is_null() { self.bad.set(true); warning!("[Assets] {} is no picture", self.file); }
        self.sprite.set(s);
        s
    }
}
/// A loop of pictures out of the asset repository: `<name><00..>.png`. Loaded when it is first shown, let go in a lobby after a round without it.
pub struct Frames { store: &'static Store, name: &'static str, count: usize, ppu: f32, list: MainCell<RefCell<Vec<Gc<Sprite>>>>, bad: MainCell<Cell<bool>>, used: MainCell<Cell<bool>> }
static FRAMES: MainCell<RefCell<Vec<&'static Frames>>> = MainCell::new(RefCell::new(Vec::new()));
impl Frames {
    pub const fn stored(store: &'static Store, name: &'static str, count: usize, pixels_per_unit: f32) -> Self { Self { store, name, count, ppu: pixels_per_unit, list: MainCell::new(RefCell::new(Vec::new())), bad: MainCell::new(Cell::new(false)), used: MainCell::new(Cell::new(false)) } }
    pub fn count(&self) -> usize { self.count }
    /// Null while the files are not there.
    pub fn get(&'static self, i: usize) -> Sprite {
        self.used.set(true);
        if self.list.borrow().is_empty() && !self.load() { return Sprite::NULL; }
        self.list.borrow().get(i % self.count).map_or(Sprite::NULL, |s| s.get())
    }
    fn load(&'static self) -> bool {
        if self.bad.get() { return false; }
        let files: Vec<String> = (0..self.count).map(|i| format!("{}{i:02}.png", self.name)).collect();
        let read: Option<Vec<_>> = files.iter().map(|f| self.store.read(f)).collect();
        let Some(read) = read else { self.bad.set(files.iter().any(|f| self.store.hopeless(f))); return false };
        let l: Vec<_> = read.iter().map(|b| Gc::new(sprite(b, self.ppu))).collect();
        if l.iter().any(|s| s.is_null()) { self.bad.set(true); warning!("[Assets] {}: not every file is a picture", self.name); return false; }
        *self.list.borrow_mut() = l;
        FRAMES.borrow_mut().push(self);
        true
    }
    fn free(&self) { for s in std::mem::take(&mut *self.list.borrow_mut()) { if let Some(s) = s.get().live() { let t = s.texture(); UObject::Destroy(s); if t.alive() { UObject::Destroy(t); } } } }
}

/// The `used` marks say what the last round needed.
pub struct Cue { name: &'static str, from: From, clip: MainCell<Held<AudioClip>>, busy: MainCell<Cell<bool>>, bad: MainCell<Cell<bool>>, used: MainCell<Cell<bool>> }
/// Long ones in memory. They are let go in a lobby when the last round did not need them: a loop of 16 seconds takes 6 MB.
static LONG: MainCell<RefCell<Vec<&'static Cue>>> = MainCell::new(RefCell::new(Vec::new()));
impl Cue {
    pub const fn new(name: &'static str, ogg: &'static [u8]) -> Self { Self::of(name, From::Dll(ogg)) }
    /// `<name>.ogg` of the asset repository.
    pub const fn stored(store: &'static Store, name: &'static str) -> Self { Self::of(name, From::Store(store)) }
    const fn of(name: &'static str, from: From) -> Self { Self { name, from, clip: MainCell::new(Held::new(AudioClip::NULL)), busy: MainCell::new(Cell::new(false)), bad: MainCell::new(Cell::new(false)), used: MainCell::new(Cell::new(false)) } }
    fn file(&self) -> String { format!("{}.ogg", self.name) }
    pub fn name(&self) -> &'static str { self.name }
    /// The clip when it is decoded.
    pub fn ready(&self) -> Option<AudioClip> { self.used.set(true); self.clip.get().live() }
    /// It cannot be played in this session.
    pub fn broken(&self) -> bool { self.bad.get() }
    fn failed(&self, e: &str) { self.bad.set(true); warning!("[Assets] {}: {e}", self.name); }
    fn bytes(&self) -> Option<Cow<'static, [u8]>> {
        let b = if self.bad.get() { return None } else { self.from.read(&self.file()) };
        if b.is_none() && self.from.hopeless(&self.file()) { self.failed("the file is missing"); }
        b
    }
    /// Decodes in the background, so that the first use costs nothing. Call it when a round begins.
    pub fn warm(&'static self) {
        if self.busy.get() || self.ready().is_some() { return; }
        let Some(ogg) = self.bytes() else { return };
        self.busy.set(true);
        task::spawn(async move {
            let pcm = kit::work(move || kit::sound::ogg(&ogg)).await.and_then(|r| r);
            match pcm {
                Ok(p) => if self.ready().is_none() {
                    // a piece per frame: a whole track at once would be seen
                    let c = empty_clip(self.name, &p);
                    let kept = Gc::new(c);
                    let mut fill = Fill::new(&p);
                    while fill.step(c, 8) { task::next_frame().await; }
                    if self.ready().is_none() { self.keep(kept.get(), &p); }
                },
                Err(e) => self.failed(&e.to_string()),
            }
            self.busy.set(false);
        });
    }
    fn keep(&'static self, c: AudioClip, p: &Pcm) {
        self.clip.set(c);
        if p.samples.len() > 48000 * 2 * 5 { let mut l = LONG.borrow_mut(); if !l.iter().any(|x| core::ptr::eq(*x, self)) { l.push(self); } }
    }
    /// The clip, decoded right here when it is not ready yet. Null when the file is damaged or missing.
    pub fn get(&'static self) -> AudioClip {
        if let Some(c) = self.ready() { return c; }
        let Some(ogg) = self.bytes() else { return AudioClip::NULL };
        match kit::sound::ogg(&ogg) { Ok(p) => self.keep(clip(self.name, &p), &p), Err(e) => { self.failed(&e.to_string()); return AudioClip::NULL; } }
        self.clip.get()
    }
    pub fn play(&'static self, volume: f32) { play(self.get(), volume) }
    pub fn play_private(&'static self, volume: f32) { if !stream::mute_sound() { self.play(volume) } }
    /// Plays it and hands out the source, to loop it or to change volume and pitch on the way. End it with `stop`.
    pub fn start(&'static self, volume: f32, looped: bool) -> Option<AudioSource> {
        let (c, m) = (self.get().live()?, SoundManager::instance().live()?);
        m.PlaySound(c, looped, volume, AudioMixerGroup::NULL).live()
    }
    pub fn stop(&self) { if let (Some(c), Some(m)) = (self.clip.get().live(), SoundManager::instance().live()) { m.StopSound(c); } }
    pub fn play_at(&'static self, at: Vector2, volume: f32) { self.play_from(at, volume, 4.0, 22.0) }
    /// Full volume up to `near` from the local player, silent from `far` on, in between a soft curve. The camera never turns, so left is left.
    pub fn play_from(&'static self, at: Vector2, volume: f32, near: f32, far: f32) {
        let Some(me) = now::me() else { return self.play(volume) };
        let p = me.GetTruePosition();
        let volume = volume * loudness((p - at).magnitude(), near, far);
        if volume <= 0.02 { return; }
        if let Some(s) = self.start(volume, false) { s.set_panStereo(((at.x - p.x) / PAN_RANGE).clamp(-1.0, 1.0)); }
    }
}
const PAN_RANGE: f32 = 6.0;
fn loudness(distance: f32, near: f32, far: f32) -> f32 { let k = (1.0 - (distance - near) / (far - near).max(0.01)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
patch! { LET_GO = LobbyBehaviour::M_Start, (this: LobbyBehaviour); while { !LONG.borrow().is_empty() || !FRAMES.borrow().is_empty() } postfix {
    let Some(m) = SoundManager::instance().live() else { return };
    LONG.borrow_mut().retain(|c| {
        let clip = c.clip.get();
        if !clip.alive() { return false; }
        if c.used.replace(false) || m.SoundIsPlaying(clip) { return true; }
        m.StopSound(clip);
        c.clip.set(AudioClip::NULL);
        UObject::Destroy(clip);
        false
    });
    FRAMES.borrow_mut().retain(|f| { let used = f.used.replace(false); if !used { f.free(); } used });
} }
/// A sound effect through the game's sound manager.
pub fn play(clip: AudioClip, volume: f32) {
    let m = SoundManager::instance();
    if clip.alive() && m.alive() { m.PlaySound(clip, false, volume, AudioMixerGroup::NULL); }
}
fn channels(p: &Pcm) -> usize { p.channels.max(1) as usize }
fn empty_clip(name: &str, p: &Pcm) -> AudioClip {
    let c = AudioClip::Create(name, (p.samples.len() / channels(p)) as i32, channels(p) as i32, p.rate as i32, false);
    keep(c);
    c
}
/// Fills a clip piece by piece through one small array: a whole track in one array would be a single block of 20 to 35 MB
/// on the game's heap, and those were never given back.
struct Fill<'a> { p: &'a Pcm, at: usize, chunk: Gc<Arr<f32>> }
impl<'a> Fill<'a> {
    fn new(p: &'a Pcm) -> Self { Fill { p, at: 0, chunk: Gc::default() } }
    /// `pieces` times 16384 samples. False when the clip is full.
    fn step(&mut self, c: AudioClip, pieces: usize) -> bool {
        let ch = channels(self.p);
        let per = 16384 / ch * ch;
        for _ in 0..pieces {
            let part = &self.p.samples[self.at..self.p.samples.len().min(self.at + per)];
            if part.is_empty() { return false; }
            let a = self.chunk.get();
            let a = if !a.is_null() && a.len() == part.len() { a.fill(part); a } else { floats(part) };
            self.chunk.set(a);
            c.SetData(a, (self.at / ch) as i32);
            self.at += part.len();
        }
        self.at < self.p.samples.len()
    }
}
pub fn clip(name: &str, p: &Pcm) -> AudioClip {
    let c = empty_clip(name, p);
    Fill::new(p).step(c, usize::MAX);
    c
}

#[cfg(test)]
mod tests {
    #[test]
    fn loudness() {
        let l = |d| super::loudness(d, 4.0, 22.0);
        assert_eq!((l(0.0), l(4.0), l(13.0), l(22.0), l(50.0)), (1.0, 1.0, 0.5, 0.0, 0.0));
    }
}
