//! The Bellringer (Crewmate): he hangs small bells that only he sees. A kill near one rings and breaks it, and everybody hears, reads and is
//! shown where. Never who. Only the host compares kills with bells, so nobody disagrees about which one is broken; the bells of a dead ringer
//! still ring. In the fog of the Mistweaver a bell is muffled: he alone hears it, and there is no arrow.
use uc_base::prelude::*;

pub static BELLRINGER: Role = Role::new(Def { key: "bellringer", module: 248, color: BRONZE, draft: 242, on_set: |_, _| clear(), on_reset: || { clear(); ARROW.remove(); }, on_message: receive, ..Def::CREW });
const BRONZE: Color = Color::rgb(0.85, 0.66, 0.25);
const APART: f32 = 1.5;
static COUNT: Opt = Opt::new();
static RANGE: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static HEARS: Opt = Opt::new();
static CHIME: Cue = art::sound("bellringer_bell");
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(at) = place_here() { BELLRINGER.send(PLACE, |w| { w.Write_Single(at.x); w.Write_Single(at.y); }); hang(at); BUTTON.restart(); }, shown: || BELLRINGER.mine_alive(),
    usable: || { BUTTON.uses(left()); buttons::i_can_move() && place_here().is_some() }, fallback: || bell(128, 115.0, true), at: Grid::lowerRowRight, key: KeyCode::F, text: "uc.ui.bellringer.button",
    cooldown: || 10.0, first: || 5.0, ..Spec::NONE
});
const PLACE: u8 = 1;
const RING: u8 = 2;
struct Bell { at: Vector2, rung: bool, picture: Gc<GameObject> }
/// The number of a bell is its place in here: broken ones stay.
static BELLS: MainCell<RefCell<Vec<Bell>>> = MainCell::new(RefCell::new(Vec::new()));
static NOTICE: fx::Note = fx::Note::new("UCBellNotice", -1.15, 2.6);
static ARROW: fx::Pointer = fx::Pointer::new();
/// Where the arrow points, until when.
static SHOWN: MainCell<Cell<Option<(Vector2, f32)>>> = MainCell::new(Cell::new(None));

pub fn create_options() {
    BELLRINGER.options(2260, 6.0);
    COUNT.number(2262, Kind::Crewmate, "Number Of Bells", 3.0, 1.0, 5.0, 1.0, BELLRINGER.below());
    RANGE.number(2263, Kind::Crewmate, "Bell Range", 3.0, 1.5, 5.0, 0.5, BELLRINGER.below());
    SECONDS.number(2264, Kind::Crewmate, "Bell Arrow Duration", 5.0, 2.0, 10.0, 1.0, BELLRINGER.below());
    HEARS.choice(2265, Kind::Crewmate, "Who Hears The Bell", &["Everyone", "Bellringer Only"], BELLRINGER.below());
    BUTTON.open();
}
/// The frames that fade the line and the arrow run only while there are bells.
fn clear() { for b in BELLS.take() { if b.picture.alive() { UObject::Destroy(*b.picture); } } SHOWN.set(None); ARROW.hide(); NOTICE.hide(); }
fn left() -> i32 { (COUNT.num().round() as i32 - BELLS.borrow().len() as i32).max(0) }
fn place_here() -> Option<Vector2> {
    let me = now::me().filter(|_| BELLRINGER.mine_alive() && !now::meeting_or_exile() && left() > 0)?;
    let at = me.GetTruePosition();
    if BELLS.borrow().iter().any(|b| !b.rung && b.at.distance(at) < APART) { None } else { Some(at) }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    match what {
        PLACE => { let at = v2(r.ReadSingle(), r.ReadSingle()); if net::require_owner_or_host(sender, BELLRINGER.holder().unwrap_or(PlayerControl::NULL), "Bellringer.Place") { hang(at); } }
        RING => { let (i, muffled) = (r.ReadByte(), r.ReadBoolean()); if net::require_host(sender, "Bellringer.Ring") { ring(i as usize, muffled); } }
        _ => {}
    }
}
fn hang(at: Vector2) {
    if !BELLRINGER.active() || left() <= 0 { return; }
    let mine = BELLRINGER.mine();
    let picture = if mine { picture(at) } else { GameObject::NULL };
    if mine { chime(0.45, 1.25); }
    BELLS.borrow_mut().push(Bell { at, rung: false, picture: Gc::new(picture) });
    rlog!("[Bellringer] bell hung at ({:.1}, {:.1}) in {}.", at.x, at.y, room(at));
}
fn room(at: Vector2) -> String { places::room_at(at).map_or_else(|| tr("uc.ui.bellringer.hallway"), places::room_name) }

patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { !BELLS.borrow().is_empty() } postfix {
    if !now::am_host() || !now::dead(target) || !this.alive() || this.same(target) { return; }
    let (at, range) = (target.GetTruePosition(), RANGE.num());
    let near: Vec<_> = BELLS.borrow().iter().enumerate().filter(|(_, b)| !b.rung && b.at.distance(at) <= range).map(|(i, b)| (i, b.at)).collect();
    for (i, bell) in near {
        let muffled = ports::fog_muffles(bell);
        BELLRINGER.send(RING, |w| { w.Write_Byte(i as u8); w.Write_Byte(muffled as u8); });
        ring(i, muffled);
    }
} }
fn ring(i: usize, muffled: bool) {
    let at = {
        let mut bells = BELLS.borrow_mut();
        let Some(b) = bells.get_mut(i).filter(|b| !b.rung) else { return };
        b.rung = true;
        // dull and crooked it stays as a reminder
        if b.picture.alive() { b.picture.get().get::<SpriteRenderer>().set_color(Color::new(0.45, 0.42, 0.38, 0.75)); tilt(*b.picture, 24.0); }
        b.at
    };
    let name = room(at);
    rlog!("[Bellringer] bell {i} in {name} rang{}.", if muffled { " (muffled by fog)" } else { "" });
    if !BELLRINGER.mine() && (muffled || HEARS.sel() != 0) { return; }
    if muffled {
        chime(0.35, 0.7);
        return NOTICE.say(&trf("uc.ui.bellringer.muffled", &[&name]), BRONZE, 4.0);
    }
    chime(0.9, 1.0);
    NOTICE.say(&trf("uc.ui.bellringer.rang", &[&name]), BRONZE, SECONDS.num().max(3.0));
    SHOWN.set(Some((at, engine::time() + SECONDS.num())));
}
fn tilt(bell: GameObject, degrees: f32) { bell.transform().set_localRotation(Quaternion::euler_z(degrees)); }
il2::every_frame! { TURN; while { !BELLS.borrow().is_empty() } {
    let t = engine::time();
    if let Some((at, until)) = SHOWN.get() { if t > until || now::meeting_or_exile() { SHOWN.set(None); ARROW.hide(); } else { ARROW.point(at, BRONZE); } }
    NOTICE.tick();
    let show = BELLRINGER.mine() && !now::meeting_or_exile();
    for (i, b) in BELLS.borrow().iter().enumerate().filter(|(_, b)| b.picture.alive()) {
        if b.picture.activeSelf() != show { b.picture.SetActive(show); }
        // a slow swing: it hangs, it is no sticker on the floor
        if show && !b.rung { tilt(*b.picture, (t * 1.7 + i as f32).sin() * 8.0); }
    }
} }

fn picture(at: Vector2) -> GameObject {
    static SPRITE: MainCell<Held<Sprite>> = MainCell::new(Held::new(Sprite::NULL));
    if !SPRITE.get().alive() { SPRITE.set(bell(64, 150.0, false)); }
    let go = GameObject::named("UCBell");
    go.set_layer(11);
    stream::hide(go);
    // a little above the feet, behind players who stand in front of it
    let y = at.y + 0.35;
    go.transform().set_position(v3(at.x, y, y / 1000.0 + 0.002));
    go.add::<SpriteRenderer>().set_sprite(SPRITE.get());
    go
}
/// A bronze bell with a loop and a clapper. As the picture of the button it stands in front of a dark disc like the others.
fn bell(size: i32, pixels_per_unit: f32, button: bool) -> Sprite {
    const TOP: f32 = 0.78;
    const LIP: f32 = 0.18;
    const LINE: Color = Color::rgb(0.38, 0.24, 0.08);
    const BAND: Color = Color::rgb(0.62, 0.42, 0.13);
    fx::painted(size, pixels_per_unit, move |u, v| {
        let from = |y: f32| u.hypot(v - y);
        let mut c = Color::new(0.12, 0.10, 0.08, if button { 0.85 * ((0.48 - from(0.5)) * 40.0).clamp(0.0, 1.0) } else { 0.0 });
        let k = (TOP - v) / (TOP - LIP);
        let half = 0.12 + 0.08 * k + 0.17 * k * k * k;
        if (LIP..=TOP).contains(&v) && u.abs() <= half {
            let edge = u.abs() > half - 0.022;
            let shade = 0.55 + 0.45 * ((u / half) * 1.3 + 0.35).cos();
            c = if (TOP - 0.12..TOP - 0.09).contains(&v) { BAND } else if v < LIP + 0.018 || edge { LINE } else if v < LIP + 0.05 { BAND } else { Color::rgb(0.93 * shade + 0.05, 0.70 * shade + 0.03, 0.26 * shade) };
        }
        let cap = (u * u + (v - TOP) * (v - TOP) * 1.6).sqrt();
        if v > TOP && cap < 0.13 { c = if cap > 0.11 { LINE } else { Color::rgb(0.95, 0.76, 0.32) }; }
        if v > 0.86 && (from(0.9) - 0.045).abs() < 0.016 { c = LINE; }
        if from(0.13) < 0.055 { c = if from(0.13) > 0.04 { Color::rgb(0.25, 0.16, 0.06) } else { Color::rgb(0.55, 0.40, 0.16) }; }
        if (0.32..0.68).contains(&v) && u > -0.13 && u < -0.09 && c.a > 0.99 && c.r > 0.5 { c = c.lerp(Color::WHITE, 0.45); }
        c
    })
}

fn chime(volume: f32, pitch: f32) {
    let clip = CHIME.get().live().unwrap_or_else(strike);
    if let Some(s) = SoundManager::instance().live().and_then(|m| m.PlaySound(clip, false, volume, AudioMixerGroup::NULL).live()) { s.set_pitch(pitch); }
}
/// The strike of a bell, for as long as the recording has not been downloaded.
fn strike() -> AudioClip {
    static CLIP: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    if CLIP.get().alive() { return CLIP.get(); }
    const RATE: u32 = 22050;
    /// Pitch, strength and decay of what sounds together.
    const TONES: [(f32, f32, f32); 6] = [(0.5, 0.30, 1.1), (1.0, 0.45, 1.6), (1.19, 0.22, 2.2), (1.5, 0.18, 2.6), (2.0, 0.16, 3.4), (2.74, 0.08, 4.5)];
    let samples = (0..(RATE as f32 * 2.2) as usize).map(|i| {
        let t = i as f32 / RATE as f32;
        TONES.iter().map(|(p, s, d)| s * (-d * t).exp() * (std::f32::consts::TAU * 784.0 * p * t).sin()).sum::<f32>() * (t / 0.004).min(1.0) * 0.8
    }).collect();
    CLIP.set(assets::clip("uc_bell_chime", &assets::Pcm { samples, channels: 1, rate: RATE }));
    CLIP.get()
}
