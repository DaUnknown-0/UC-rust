//! Fun of the mod's author in the lobby, typed into the chat: "bug.trigger.bluescreen(all)", "maniac.trigger.bomb(name)", "werewolf.trigger.howl()".
//! Every client shows it by itself when the line arrives, once the host allows it (Forgotten Fixes asks him, `UTS.HostConsent.Ask`). Only in the
//! lobby, only from the author's account, and nothing outlives the lobby: looks, sizes and colours go back when it ends.
//! "(all)" or "()" is everybody, "(name)" one player, the start of a name is enough; "(name, name)" for the swap.
use tor::{Helpers, JackInTheBox, Medic, Portal, SoundEffectsManager, Swapper, TimeMaster, Tracker, Warlock};
use uc_base::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arg { Players, None, Two }
/// Whom it is for and who typed it.
struct Call { who: Vec<PlayerControl>, author: PlayerControl }
struct Command { name: &'static str, arg: Arg, pause: f32, run: fn(&Call) }
impl Call {
    /// Is it for this player?
    fn me(&self) -> Option<PlayerControl> { self.who.iter().copied().find(|p| is_me(*p)) }
    fn each(&self, f: impl Fn(PlayerControl)) { for p in &self.who { f(*p); } }
}
static LAST: MainCell<RefCell<BTreeMap<&'static str, f32>>> = MainCell::new(RefCell::new(BTreeMap::new()));

fn in_lobby() -> bool { now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Joined) && now::lobby() }
/// His second account has only a friend code.
fn is_author(p: PlayerControl) -> bool {
    const CODE: &str = "cf2eab42fba217e7af4237f7a3bcd35402f2790602e07d92c6344096701480c6";
    people::is_author(p) || Some(people::friend_code(p)).is_some_and(|c| !c.is_empty() && kit::hex(&kit::sha256(c.as_bytes())) == CODE)
}
/// `<role>.trigger.<effect>(<argument>)` to "role.effect" and the argument.
fn parse(line: &str) -> Option<(String, &str)> {
    let (head, arg) = line.trim().strip_suffix(')')?.split_once('(')?;
    let head = head.trim_end().to_ascii_lowercase();
    let (role, effect) = head.split_once(".trigger.")?;
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase());
    (word(role) && word(effect) && !arg.contains('\n')).then(|| (format!("{role}.{effect}"), arg.trim()))
}
/// The names in it, None when they do not fit the command. No name: everybody.
fn names(arg: Arg, raw: &str) -> Option<Vec<&str>> {
    let everybody = raw.is_empty() || raw.eq_ignore_ascii_case("all");
    let l: Vec<&str> = raw.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    match arg { Arg::None => Some(Vec::new()), Arg::Players if everybody => Some(Vec::new()), Arg::Players if l.len() == 1 => Some(l), Arg::Two if !everybody && l.len() == 2 => Some(l), _ => None }
}
/// The one with this name, else the only one whose name starts like this.
fn find(all: &[String], name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    let one = |f: &dyn Fn(&str) -> bool| { let mut l = all.iter().enumerate().filter(|(_, n)| f(n.trim().to_lowercase().as_str())); l.next().filter(|_| l.next().is_none()).map(|(i, _)| i) };
    one(&|n| n == name).or_else(|| one(&|n| n.starts_with(&name)))
}
fn connected() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect() }
/// None: nobody has this name, or more than one.
fn targets(arg: Arg, raw: &str) -> Option<Vec<PlayerControl>> {
    let names = names(arg, raw)?;
    if arg == Arg::None { return Some(Vec::new()); }
    let all = connected();
    if names.is_empty() { return Some(all); }
    let known: Vec<String> = all.iter().map(|p| people::name(*p)).collect();
    names.into_iter().map(|n| find(&known, n).map(|i| all[i])).collect()
}
fn resting(c: &Command) -> bool { LAST.borrow().get(c.name).is_some_and(|at| engine::time() - at < c.pause) }

patch! { CHAT = ChatController::M_AddChat, (this: ChatController, writer: PlayerControl, text: Str, censor: bool); postfix {
    if text.is_null() || text.units().len() < 13 { return; }
    let line = text.to_string();
    let Some((name, raw)) = parse(&line) else { return };
    if in_lobby() && is_author(writer) { command(&line, &name, raw, writer); }
} }
fn command(line: &str, name: &str, raw: &str, author: PlayerControl) {
    let Some(c) = COMMANDS.iter().find(|c| c.name == name).filter(|c| !resting(c)) else { return };
    if targets(c.arg, raw).is_none() { return info!("[LobbyCmd] {name}: no matching player."); }
    let (raw, by) = (raw.to_string(), Gc::new(author));
    ask_host(line, author, move || run(c, &raw, by.get()));
}
fn ask_host(line: &str, author: PlayerControl, run: impl Fn() + 'static) {
    let ask = host::data("UTS.HostConsent.Ask");
    if ask.is("System.Action{string,PlayerControl,System.Action}") {
        let run = net_fn!("System.Action", | | { run() });
        thunk!("call|System.Action{string,PlayerControl,System.Action}|Invoke" => (), &ask => &Managed, Str::new(line) => Str, author => PlayerControl, &run => &Managed);
    } else if net::is_host(author) { run() } else { info!("[LobbyCmd] not run, the host can only be asked with Forgotten Fixes 1.8.1.4 or newer: {line}"); }
}
/// Allowed. The lobby may have changed since the line was typed.
fn run(c: &'static Command, raw: &str, author: PlayerControl) {
    let Some(who) = targets(c.arg, raw).filter(|_| author.alive() && in_lobby() && !resting(c)) else { return };
    LAST.borrow_mut().insert(c.name, engine::time());
    info!("[LobbyCmd] {} on {}.", c.name, if who.is_empty() { "everybody".into() } else { who.iter().map(|p| people::name(*p)).collect::<Vec<_>>().join(", ") });
    (c.run)(&Call { who, author });
}

// ---- what lasts for a while

struct Job { from: f32, until: f32, tick: Box<dyn Fn(f32)>, end: Box<dyn FnOnce()>, /** Has to happen even when the lobby is over */ tidy: bool }
static JOBS: MainCell<RefCell<Vec<Job>>> = MainCell::new(RefCell::new(Vec::new()));
/// `tick(0..1)` in every frame for this long, then `end`, also when the lobby goes.
fn during(seconds: f32, tick: impl Fn(f32) + 'static, end: impl FnOnce() + 'static) { job(seconds, Box::new(tick), Box::new(end), true) }
/// `f` after this time. It does not happen when the lobby goes before.
fn after(seconds: f32, f: impl FnOnce() + 'static) { job(seconds, Box::new(|_| ()), Box::new(f), false) }
fn job(seconds: f32, tick: Box<dyn Fn(f32)>, end: Box<dyn FnOnce()>, tidy: bool) { let t = engine::time(); JOBS.borrow_mut().push(Job { from: t, until: t + seconds, tick, end, tidy }); TICK.wake(); }
fn finish(j: Job) { if let Err(e) = guard(std::panic::AssertUnwindSafe(j.end)) { warning!("[LobbyCmd] step failed: {e}"); } }
fn end_all() { for j in JOBS.take() { if j.tidy { finish(j); } } }
every_frame! { TICK @8; while { !JOBS.borrow().is_empty() } {
    stay();
    if !in_lobby() { return end_all(); }
    let t = engine::time();
    // a step may start new ones
    let mut now = JOBS.take();
    for j in &now { if j.tidy { let _ = guard(std::panic::AssertUnwindSafe(|| (j.tick)(((t - j.from) / (j.until - j.from).max(0.01)).clamp(0.0, 1.0)))); } }
    let over: Vec<Job> = now.extract_if(.., |j| t >= j.until).collect();
    now.append(&mut JOBS.borrow_mut());
    *JOBS.borrow_mut() = now;
    over.into_iter().for_each(finish);
} }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { end_all(); TRAILS.borrow_mut().clear(); } }
patch! { STARTED = IntroCutscene::M_CoBegin, (this: IntroCutscene) -> (result: Obj); prefix { end_all(); Run } }

/// Where everybody walked in the last four seconds, for the clone.
static TRAILS: MainCell<RefCell<BTreeMap<u8, Vec<Vector2>>>> = MainCell::new(RefCell::new(BTreeMap::new()));
static NEXT_SAMPLE: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
every_frame! { RECORD @4; while { now::lobby() } {
    let t = engine::time();
    if t < NEXT_SAMPLE.get() || !in_lobby() { return; }
    NEXT_SAMPLE.set(t + 0.1);
    let mut trails = TRAILS.borrow_mut();
    for p in now::players() { let l = trails.entry(p.PlayerId()).or_default(); if l.len() >= 40 { l.remove(0); } l.push(p.transform().position().xy()); }
} }

// ---- helpers

const SIZE: f32 = 0.7;
const GREY_SUIT: i32 = 6;
fn is_me(p: PlayerControl) -> bool { now::me().is_some_and(|m| m.same(p)) }
fn at(p: PlayerControl) -> Vector2 { p.GetTruePosition() }
fn flash(c: Color, seconds: f32, text: &str) { Helpers::showFlash(c, seconds, text) }
fn body(p: PlayerControl) -> Option<SpriteRenderer> { let b = p.live()?.cosmetics().live()?.currentBodySprite(); if b.is_null() { None } else { b.BodySprite().live() } }
fn tint(p: PlayerControl, c: Color) { if let Some(b) = body(p) { b.set_color(c); } }
fn size(p: PlayerControl, s: f32) { if p.alive() { p.transform().set_localScale(v3(s, s, 1.0)); } }
fn outline(p: PlayerControl, c: Option<Color>) {
    let Some(m) = body(p).map(|b| b.material()) else { return };
    m.SetFloat("_Outline", if c.is_some() { 1.0 } else { 0.0 });
    m.SetColor("_OutlineColor", c.unwrap_or(Color::CLEAR));
}
fn grey(p: PlayerControl) { Helpers::setLook(p, "", GREY_SUIT, "", "", "", "", true) }
fn wear_as(p: PlayerControl, other: PlayerControl) { let Some(d) = now::data(other) else { return }; let o = d.DefaultOutfit(); Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true) }
fn restore(p: PlayerControl) {
    if !p.alive() { return; }
    let _ = guard(|| Helpers::setDefaultLook(p, true));
    looks::set_alpha(p, 1.0);
    tint(p, Color::WHITE);
    size(p, SIZE);
    outline(p, None);
}
fn undone_after(p: PlayerControl, seconds: f32) { let p = Gc::new(p); during(seconds, |_| (), move || restore(p.get())) }
/// In and out within a twelfth of the time.
fn plateau(t: f32, steep: f32) -> f32 { (t.min(1.0 - t) * steep).clamp(0.0, 1.0) }
fn grow_to(c: &Call, big: f32) { c.each(|p| { let p = Gc::new(p); let q = p.clone(); during(8.0, move |t| size(p.get(), fx::lerp(SIZE, big, plateau(t, 12.0))), move || size(q.get(), SIZE)) }) }
fn alpha_while(p: PlayerControl, seconds: f32, alpha: impl Fn(f32) -> f32 + 'static, end: impl FnOnce(PlayerControl) + 'static) {
    let p = Gc::new(p);
    let q = p.clone();
    during(seconds, move |t| looks::set_alpha(p.get(), alpha(t)), move || { looks::set_alpha(q.get(), 1.0); if q.alive() { end(q.get()); } });
}
fn picture(name: &str, parent: Option<HudManager>, sprite: Sprite) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(parent.map_or(fx::LAYER, |h| h.gameObject().layer()));
    if let Some(h) = parent { go.transform().SetParent_Transform_Boolean(h.transform(), false); }
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
/// A picture in the world that `tick` moves, gone after this time.
fn world(name: &str, sprite: Sprite, at: Vector2, scale: f32, seconds: f32, tick: impl Fn(SpriteRenderer, f32) + 'static) -> SpriteRenderer {
    let r = picture(name, None, sprite);
    r.transform().set_position(v3(at.x, at.y, at.y / 1000.0 - 0.5));
    r.transform().set_localScale(Vector3::ONE * scale);
    animate(r, seconds, tick);
    r
}
fn animate(r: SpriteRenderer, seconds: f32, tick: impl Fn(SpriteRenderer, f32) + 'static) {
    let r = Gc::new(r);
    let q = r.clone();
    during(seconds, move |t| if r.alive() { tick(r.get(), t) }, move || if q.alive() { UObject::Destroy(q.gameObject()) });
}
fn arrows(c: &Call, color: Color) {
    c.each(|p| {
        if is_me(p) { return; }
        let (arrow, p) = (std::rc::Rc::new(fx::Pointer::new()), Gc::new(p));
        let same = arrow.clone();
        during(5.0, move |_| if p.alive() { arrow.point(p.transform().position().xy(), color) }, move || same.remove());
    });
}
/// The local player stands still, `tick` moves him.
fn hold_me(seconds: f32, tick: impl Fn(PlayerControl, f32) + 'static) {
    let Some(me) = now::me() else { return };
    let could = me.moveable();
    me.set_moveable(false);
    let me = Gc::new(me);
    let q = me.clone();
    during(seconds, move |t| if me.alive() { tick(me.get(), t) }, move || if q.alive() { q.MyPhysics().body().set_velocity(Vector2::ZERO); if could { q.set_moveable(true); } });
}
/// True once every `seconds`.
fn beat(seconds: f32) -> impl Fn() -> bool { let next = Cell::new(0.0); move || { let t = engine::time(); let due = t >= next.get(); if due { next.set(t + seconds); } due } }
fn random_dir() -> Vector2 { let v = Random::insideUnitCircle(); let m = v.magnitude(); if m > 0.0001 { v * (1.0 / m) } else { v2(1.0, 0.0) } }

static DRAWN: ui::Kept = ui::Kept::new();
fn sprite_of(w: i32, h: i32, pivot: Vector2, ppu: f32, color: impl Fn(f32, f32) -> Color) -> Sprite { Sprite::Create_Texture2D_Rect_Vector2_Single(ui::paint_colors(w, h, color), Rect::new(0.0, 0.0, w as f32, h as f32), pivot, ppu) }
fn spiral() -> Sprite {
    DRAWN.or(0, || sprite_of(256, 256, v2(0.5, 0.5), 100.0, |x, y| {
        let (x, y) = ((x - 128.0) / 128.0, (128.0 - y) / 128.0);
        let r = x.hypot(y);
        let c = if (r * 6.0 - y.atan2(x) / std::f32::consts::TAU).rem_euclid(1.0) < 0.5 { Color::rgb(120.0 / 255.0, 40.0 / 255.0, 200.0 / 255.0) } else { Color::rgb(240.0 / 255.0, 235.0 / 255.0, 1.0) };
        c.alpha(if r > 1.0 { 0.0 } else { (1.1 - r).clamp(0.0, 1.0) * 230.0 / 255.0 })
    }))
}
/// A beam of light, from its tip to the right.
fn cone() -> Sprite {
    DRAWN.or(1, || sprite_of(256, 128, v2(0.0, 0.5), 50.0, |x, y| {
        let (x, y) = (x / 256.0, (y - 64.0).abs() / 64.0);
        Color::rgb(1.0, 230.0 / 255.0, 120.0 / 255.0).alpha(if y <= x * 0.9 { ((1.0 - x) * 150.0 + 30.0) / 255.0 } else { 0.0 })
    }))
}

static FUSE: Cue = art::sound("maniac_fuse");
static EXPLOSION: Cue = art::sound("maniac_explosion");
static TRANSFORM: Cue = art::sound("werewolf_transform");
static HOWL: Cue = art::sound("werewolf_howl");
static REVERT: Cue = Cue::new("werewolf_revert", asset!("werewolf_revert.ogg"));
static DISCHARGE: Cue = art::sound("tesla_discharge");
static POOF: Cue = art::sound("poltergeist_poof");
static MANIFEST: Cue = art::sound("poltergeist_manifest");
static HEX: Cue = Cue::new("poltergeist_hex", asset!("poltergeist_hex.ogg"));
static SNAP: Cue = Cue::new("saboteur_trap", asset!("saboteur_trap.ogg"));
static ALARM: Cue = Cue::new("saboteur_alarm", asset!("saboteur_alarm.ogg"));
static SHIMMER: Cue = Cue::new("illusionist_clone", asset!("illusionist_clone.ogg"));
static VANISH: Cue = Cue::new("shade_vanish", asset!("shade_vanish.ogg"));
static REAPPEAR: Cue = Cue::new("shade_reveal", asset!("shade_reveal.ogg"));
static SWALLOW: Cue = Cue::new("pelican_swallow", asset!("pelican_swallow.ogg"));
static RELEASE: Cue = Cue::new("pelican_release", asset!("pelican_release.ogg"));
static PICKUP: Cue = Cue::new("collector_pickup", asset!("collector_pickup.ogg"));
static REVEAL: Cue = Cue::new("uc_reveal", asset!("uc_reveal.ogg"));
/// The Poltergeist is heard only close by.
fn ghostly(c: &'static Cue, at: Vector2, volume: f32) { c.play_from(at, volume, 2.0, 9.0) }
fn poof(p: PlayerControl) { ports::show_poof(at(p)); ghostly(&POOF, at(p), 0.9); }

// ---- the commands

const fn on(name: &'static str, run: fn(&Call)) -> Command { Command { name, arg: Arg::Players, pause: 3.0, run } }
const fn rare(name: &'static str, pause: f32, run: fn(&Call)) -> Command { Command { name, arg: Arg::Players, pause, run } }
static COMMANDS: &[Command] = &[
    rare("bug.bluescreen", 20.0, |c| if c.me().is_some() { ports::crash_gag(12.0) }),
    on("maniac.bomb", |c| c.each(|p| {
        let there = at(p);
        let p = Gc::new(p);
        let place = move || if p.alive() { at(p.get()) } else { there };
        for t in [0.0, 0.7, 1.25, 1.65, 1.95, 2.15, 2.3] { let place = place.clone(); after(t, move || FUSE.play_at(place(), 0.8)); }
        after(2.55, move || {
            ports::show_explosion(place());
            EXPLOSION.play_at(place(), 1.0);
            if now::me().is_some_and(|m| (at(m) - place()).magnitude() <= 3.5) { flash(Color::rgb(1.0, 0.85, 0.6), 0.6, ""); }
        });
    })),
    rare("maniac.defuse", 10.0, |c| if c.me().is_some() { ports::defuse_gag(30.0) }),
    on("werewolf.transform", |c| c.each(|p| {
        ports::show_flare(at(p), 0.8);
        TRANSFORM.play_at(at(p), 0.8);
        grey(p);
        let (wolf, man) = (Gc::new(p), Gc::new(p));
        after(0.6, move || if wolf.alive() { Helpers::setLook(wolf.get(), people::name(wolf.get()), GREY_SUIT, looks::WEREWOLF_HAT, "", "", "", true); HOWL.play_from(at(wolf.get()), 1.0, 6.0, 40.0); });
        during(8.0, |_| (), move || if man.alive() { restore(man.get()); ports::show_flare(at(man.get()), 0.4); REVERT.play_at(at(man.get()), 0.8); });
    })),
    Command { name: "werewolf.howl", arg: Arg::None, pause: 3.0, run: |_| HOWL.play(1.0) },
    on("tesla.discharge", |c| c.each(|p| { ports::show_discharge(at(p)); DISCHARGE.play_from(at(p), 1.0, 3.0, 12.0); })),
    on("poltergeist.poof", |c| c.each(poof)),
    on("poltergeist.hex", |c| {
        c.each(|p| { ports::show_hex(p); ghostly(&HEX, at(p), 0.7); });
        if c.me().is_some() { flash(if Random::value() < 0.5 { Color::rgb(0.05, 0.0, 0.1) } else { Color::rgb(0.2, 1.0, 0.3) }, 4.0, ""); }
    }),
    on("saboteur.trap", |c| {
        c.each(|p| SNAP.play_at(at(p), 0.8));
        if c.me().is_some() { flash(Color::rgb(1.0, 0.6, 0.1), 0.5, ""); hold_me(2.0, |me, _| me.MyPhysics().body().set_velocity(Vector2::ZERO)); }
    }),
    on("illusionist.clone", |c| c.each(|p| {
        let path = TRAILS.borrow().get(&p.PlayerId()).cloned().unwrap_or_default();
        let (Some(b), Some(first)) = (body(p), path.first().copied().filter(|_| path.len() > 1)) else { return };
        SHIMMER.play_at(first, 0.7);
        let r = picture("LobbyClone", None, b.sprite());
        r.gameObject().set_layer(8);
        r.set_material(b.material());
        r.set_color(Color::WHITE.alpha(0.55));
        let p = Gc::new(p);
        animate(r, path.len() as f32 * 0.1, move |r, t| {
            let Some(b) = body(p.get()) else { return };
            let i = ((t * (path.len() - 1) as f32) as usize).min(path.len() - 1);
            r.transform().set_position(v3(path[i].x, path[i].y, path[i].y / 1000.0));
            r.transform().set_localScale(p.transform().localScale());
            r.set_sprite(b.sprite());
            r.set_flipX(path.get(i + 1).is_some_and(|n| n.x < path[i].x));
        });
    })),
    on("faker.body", |c| {
        let Some(prefab) = GameManager::Instance().live().and_then(|m| m.DeadBodyPrefab().live()) else { return };
        c.each(|p| {
            let b = instantiate_free(prefab);
            b.set_enabled(false);
            b.set_ParentId(254); // no player has this number: nobody can report it
            for r in b.bodyRenderers().iter() { if r.alive() { p.SetPlayerMaterialColors(r); } }
            if let Some(r) = b.bloodSplatter().live() { p.SetPlayerMaterialColors(r); }
            let to = at(p) + v2(0.7, 0.0);
            b.transform().set_position(v3(to.x, to.y, to.y / 1000.0));
            b.set_enabled(true);
            let b = Gc::new(b);
            during(6.0, |_| (), move || if b.alive() { UObject::Destroy(b.gameObject()) });
        });
    }),
    on("skinwalker.skin", |c| c.each(|p| if !p.same(c.author) { wear_as(p, c.author); undone_after(p, 8.0); })),
    on("giant.grow", |c| grow_to(c, 1.05)),
    on("hunter.silver", |c| c.each(|p| { ports::show_silver_death(at(p)); alpha_while(p, 1.6, |_| 0.0, |_| ()); })),
    on("poltergeist.manifest", |c| c.each(|p| {
        let (Some(b), to) = (body(p), at(p) + v2(-0.8, 0.0)) else { return };
        ports::show_manifest(to);
        ghostly(&MANIFEST, to, 0.8);
        world("LobbyManifest", b.sprite(), to, p.transform().localScale().x, 1.6, |r, t| r.set_color(Color::new(0.8, 0.7, 1.0, 0.6 * (1.0 - t)))).set_material(b.material());
    })),
    on("shade.vanish", |c| {
        VANISH.play(0.7);
        c.each(|p| alpha_while(p, 2.8, |t| if t < 0.15 { 1.0 - t / 0.15 } else if t > 0.85 { (t - 0.85) / 0.15 } else { 0.0 }, |p| REAPPEAR.play_at(at(p), 0.8)));
    }),
    on("pelican.swallow", |c| c.each(|p| { SWALLOW.play_at(at(p), 0.8); alpha_while(p, 3.0, |_| 0.0, |p| { RELEASE.play_at(at(p), 1.0); ports::show_poof(at(p)); }); })),
    on("collector.relic", |c| c.each(|p| { ports::show_relic(at(p)); PICKUP.play_at(at(p), 0.7); })),
    on("necromancer.raise", |c| c.each(|p| {
        let p = Gc::new(p);
        let q = p.clone();
        during(5.0, move |_| tint(p.get(), Color::WHITE.lerp(Color::rgb(0.45, 1.0, 0.55), 0.55 + 0.25 * (engine::time() * 6.0).sin())), move || tint(q.get(), Color::WHITE));
    })),
    on("hypnotist.spiral", |c| {
        let Some(hud) = now::hud().filter(|_| c.me().is_some()) else { return };
        let r = picture("LobbySpiral", Some(hud), spiral());
        r.transform().set_localPosition(v3(0.0, 0.0, -60.0));
        r.transform().set_localScale(Vector3::ONE * 9.0);
        animate(r, 3.5, |r, t| { r.transform().set_localRotation(Quaternion::euler_z(-t * 900.0)); r.set_color(Color::WHITE.alpha(plateau(t, 5.0) * 0.75)); });
    }),
    on("pirate.spyglass", |c| arrows(c, Color::rgb(1.0, 0.78, 0.25))),
    on("stalker.cone", |c| c.each(|p| {
        if p.same(c.author) { return; }
        let (by, to) = (Gc::new(c.author), Gc::new(p));
        world("LobbyCone", cone(), at(c.author), 1.0, 5.0, move |r, _| {
            if !by.alive() || !to.alive() { return; }
            let (from, way) = (at(by.get()), at(to.get()) - at(by.get()));
            r.transform().set_position(v3(from.x, from.y, from.y / 1000.0 - 0.4));
            r.transform().set_rotation(Quaternion::euler_z(way.y.atan2(way.x).to_degrees()));
            let long = way.magnitude().max(1.0);
            r.transform().set_localScale(v3(long / 5.12, (long / 6.0).max(0.6), 1.0));
        });
        if is_me(p) { flash(Color::rgb(1.0, 0.9, 0.4), 1.2, "..."); }
    })),
    on("king.flash", |c| if let [p] = c.who[..] { REVEAL.play(0.8); flash(Color::rgb(1.0, 0.82, 0.2), 2.2, &format!("Long live {}!", people::name(p))); }),
    on("void.exile", |c| if let Some(me) = c.me() { flash(Color::rgb(0.08, 0.0, 0.14), 3.2, &format!("{} was swallowed by the Void.", people::name(me))); }),
    on("sleepwalker.sleep", |c| if c.me().is_some() {
        let way = Cell::new(random_dir());
        hold_me(3.0, move |me, t| {
            if (t * 3.0) % 1.0 < 0.02 { let v = way.get() + Random::insideUnitCircle() * 0.8; way.set(v * (1.0 / v.magnitude().max(0.0001))); }
            me.MyPhysics().body().set_velocity(way.get() * 1.6);
        });
    }),
    // The Other Roles
    on("camouflager.camo", |c| c.each(|p| { grey(p); undone_after(p, 8.0); })),
    on("morphling.morph", |c| { let all = connected(); c.each(|p| { let others: Vec<_> = all.iter().copied().filter(|o| !o.same(p)).collect(); if let Some(o) = round::choose(&others) { wear_as(p, o); undone_after(p, 8.0); } }) }),
    on("ninja.vanish", |c| c.each(|p| { let a = if is_me(p) { 0.25 } else { 0.0 }; alpha_while(p, 5.0, move |_| a, |_| ()); })),
    on("mini.shrink", |c| grow_to(c, 0.35)),
    on("medic.shield", |c| c.each(|p| {
        let g = Gc::new(p);
        let q = g.clone();
        during(4.0, move |_| outline(g.get(), Some(Medic::shieldedColor())), move || outline(q.get(), None));
        if is_me(p) { flash(Medic::shieldedColor(), 0.5, ""); }
    })),
    on("timemaster.rewind", |c| if c.me().is_some() { flash(TimeMaster::color(), 1.4, "") }),
    on("vampire.bite", |c| if c.me().is_some() { let _ = guard(|| SoundEffectsManager::play("vampireBite", 0.8, false, false)); flash(Color::rgb(0.75, 0.0, 0.05), 0.7, ""); }),
    on("trickster.box", |c| c.each(|p| { world("LobbyBox", JackInTheBox::getBoxAnimationSprite(0), at(p) + v2(0.7, 0.1), 1.0, 3.0, |r, t| r.set_sprite(JackInTheBox::getBoxAnimationSprite(((t * 45.0) as i32).min(17)))); })),
    on("portalmaker.portal", |c| c.each(|p| {
        let r = world("LobbyPortal", Portal::getFgAnimationSprite(0), at(p) + v2(0.8, 0.2), 1.0, 3.4, |r, t| r.set_sprite(Portal::getFgAnimationSprite(((t * 205.0) as i32).min(204))));
        if let (Some(h), Some(d)) = (HatManager::InstanceRaw().live(), now::data(p)) { r.set_material(h.PlayerMaterial()); PlayerMaterial::SetColors(d.DefaultOutfit().ColorId(), r); }
    })),
    on("detective.footprints", |c| {
        let (due, who) = (beat(0.15), c.who.iter().map(|p| Gc::new(*p)).collect::<Vec<_>>());
        during(10.0, move |_| if due() { for p in &who { if p.alive() { tor::FootprintHolder::Instance().MakeFootprint(p.get()); } } }, || ());
    }),
    on("tracker.arrow", |c| arrows(c, Tracker::color())),
    on("warlock.curse", |c| c.each(|p| {
        let g = Gc::new(p);
        world("LobbyCurse", Warlock::getCurseButtonSprite(), at(p), 0.35, 5.0, move |r, _| if g.alive() {
            let to = at(g.get()) + v2(0.0, 1.1 + 0.08 * (engine::time() * 4.0).sin());
            r.transform().set_position(v3(to.x, to.y, -5.0));
            r.set_color(Color::new(0.75, 0.4, 1.0, 0.9));
        });
    })),
    on("eraser.erase", |c| c.each(|p| {
        let (due, hidden, g, q) = (beat(0.12), Cell::new(false), Gc::new(p), Gc::new(p));
        during(2.0, move |_| if due() && g.alive() { hidden.set(!hidden.get()); if hidden.get() { grey(g.get()) } else { Helpers::setDefaultLook(g.get(), true) } }, move || restore(q.get()));
    })),
    Command { name: "swapper.swap", arg: Arg::Two, pause: 3.0, run: |c| {
        let [a, b] = c.who[..] else { return };
        if a.same(b) { return; }
        let (from, to) = (a.transform().position().xy(), b.transform().position().xy());
        c.each(|p| ports::show_poof(at(p)));
        let Some(me) = c.me() else { return };
        me.NetTransform().RpcSnapTo(if me.same(a) { to } else { from });
        flash(Swapper::color(), 0.5, "");
    } },
    // the game's own screens
    rare("vanilla.eject", 6.0, |c| if let Some(me) = c.me() { flash(Color::BLACK, 3.5, &format!("{} was not The Impostor.", people::name(me))) }),
    rare("vanilla.kill", 6.0, |c| if let (Some(me), Some(hud)) = (c.me().and_then(now::data), now::hud()) { if let Some(by) = now::data(c.author) { let _ = guard(|| hud.KillOverlay().ShowKillAnimation(by, me)); } }),
    Command { name: "vanilla.reactor", arg: Arg::None, pause: 8.0, run: |_| { ALARM.play(0.8); let due = beat(0.9); during(5.0, move |_| if due() { flash(Color::rgb(1.0, 0.1, 0.05), 0.8, "") }, || ()); } },
    on("vanilla.shapeshift", |c| c.each(poof)),
    rare("vanilla.victory", 6.0, |c| if c.me().is_some() {
        if Random::value() < 0.5 { flash(Color::from(Palette::ImpostorRed()), 3.0, "Victory: Impostors win") } else { flash(Palette::CrewmateBlue(), 3.0, "Victory: Crewmates win") }
    }),
];

il2::on_test! {
    // joke <role.effect> [argument]: as if the author had typed it and the host had allowed it
    "joke" => |a| {
        let Some(c) = a.first().and_then(|n| COMMANDS.iter().find(|c| c.name == *n)) else { return COMMANDS.iter().map(|c| c.name).collect::<Vec<_>>().join(" ") };
        let (Some(me), before) = (now::me(), JOBS.borrow().len()) else { return "nobody here".into() };
        LAST.borrow_mut().remove(c.name);
        run(c, &a[1..].join(" "), me);
        format!("ran {} jobs {before} -> {}", LAST.borrow().contains_key(c.name), JOBS.borrow().len())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        let p = |s| parse(s).map(|(n, a)| (n, a.to_string()));
        let is = |n: &str, a: &str| Some((n.to_string(), a.to_string()));
        assert_eq!((p(" Bug.Trigger.BlueScreen( all ) "), p("werewolf.trigger.howl()"), p("swapper.trigger.swap(a, b (c))")), (is("bug.bluescreen", "all"), is("werewolf.howl", ""), is("swapper.swap", "a, b (c)")));
        for bad in ["bug.trigger.bluescreen", "bug.trigger.(x)", "say bug.trigger.x(y)", "bug.trigger.x(y) z", "bug.x(y)", "b1.trigger.x()", ""] { assert_eq!(p(bad), None, "{bad}"); }
        assert_eq!((names(Arg::Players, "ALL"), names(Arg::Players, "a"), names(Arg::Players, "a,b"), names(Arg::Two, "a , b"), names(Arg::Two, "all"), names(Arg::None, "x")), (Some(vec![]), Some(vec!["a"]), None, Some(vec!["a", "b"]), None, Some(vec![])));
        let all = ["Anna", "Ann", "Bert", "Bernd"].map(String::from);
        assert_eq!((find(&all, "ann"), find(&all, "bert"), find(&all, "ber"), find(&all, "anna"), find(&all, "an")), (Some(1), Some(2), None, Some(0), None));
    }
}
