//! The Witness (Crewmate): when he is the only one of the crew who sees a kill, he knows the killer, whose name is red for him. When he dies
//! and is reported, the reporter tells everybody. When he lives to see the next meeting, some players get an anonymous note.
use uc_base::prelude::*;
use tor::{Camouflager, Morphling};

pub static WITNESS: Role = Role::new(Def { key: "witness", module: 197, color: Color::rgb(0.85, 0.75, 0.45), draft: 206, on_set: |_, _| clear(), on_reset: clear, on_message: receive, ..Def::CREW });
const RED: Color = Color::rgb(1.0, 0.18, 0.18);
const FADE: f32 = 0.4;
static SIGHT: Opt = Opt::new();
static STAYS_RED: Opt = Opt::new();
static NOTES: Opt = Opt::new();
static STING: Cue = Cue::new("witness_sting", asset!("witness_sting.ogg"));
static NOTE_SOUND: Cue = Cue::new("witness_note", asset!("witness_note.ogg"));
const SAW: u8 = 1;
const REVEAL: u8 = 2;
const NOTE: u8 = 3;
/// `saw`: killer and victim. `told`: everybody knows, or the notes are out. `reporter`: found the Witness, the meeting has not begun yet.
struct State { saw: Cell<Option<(u8, u8)>>, told: Cell<bool>, reporter: Cell<Option<u8>>, red_since: Cell<f32>, white_since: Cell<Option<f32>>, met: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { saw: Cell::new(None), told: Cell::new(false), reporter: Cell::new(None), red_since: Cell::new(-10.0), white_since: Cell::new(None), met: Cell::new(false) });

pub fn create_options() {
    WITNESS.options(1470, 6.0);
    SIGHT.number(1472, Kind::Crewmate, "Witness Sight Range Factor", 1.0, 0.5, 2.0, 0.25, WITNESS.below());
    STAYS_RED.on_off(1473, Kind::Crewmate, "Killer Name Stays Red Permanently", true, WITNESS.below());
    NOTES.number(1474, Kind::Crewmate, "Witness Note Recipients If Killer Survives", 3.0, 1.0, 8.0, 1.0, WITNESS.below());
}
fn clear() { S.saw.set(None); S.told.set(false); S.reporter.set(None); S.red_since.set(-10.0); S.white_since.set(None); S.met.set(false); }

fn name_of(id: u8) -> String { now::player(id).map(people::name).unwrap_or_default() }
fn say(from: PlayerControl, key: &str, (killer, victim): (u8, u8)) {
    if let Some(chat) = now::hud().and_then(|h| h.Chat().live()) { if from.alive() { chat.AddChat(from, &trf(key, &[&name_of(killer), &name_of(victim)]), true); } }
}
fn tell(what: u8, ids: &[u8]) { WITNESS.send(what, |w| for i in ids { w.Write_Byte(*i) }); }

/// Only the first one counts.
fn saw(pair: (u8, u8)) {
    if S.saw.get().is_some() { return; }
    S.saw.set(Some(pair));
    if !WITNESS.mine() { return; }
    say(PlayerControl::LocalPlayer(), "uc.chat.witness.witnessed", pair);
    STING.play_private(0.8);
    S.red_since.set(engine::time());
}
fn reveal(reporter: u8, pair: (u8, u8)) {
    S.told.set(true);
    say(now::player(reporter).unwrap_or(PlayerControl::LocalPlayer()), "uc.chat.witness.revealed", pair);
    NOTE_SOUND.play(0.8);
}
fn note(to: u8, pair: (u8, u8)) {
    let Some(me) = now::me().filter(|m| m.PlayerId() == to) else { return };
    say(me, "uc.chat.witness.anon_note", pair);
    NOTE_SOUND.play_private(0.8);
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    if !net::require_host(sender, "Witness") { return; }
    let id = || r.ReadByte();
    match what { SAW => saw((id(), id())), REVEAL => reveal(id(), (id(), id())), NOTE => note(id(), (id(), id())), _ => {} }
}

fn sees(p: PlayerControl, at: Vector2) -> bool {
    let (from, ship) = (p.GetTruePosition(), ShipStatus::Instance());
    let (way, far) = (at - from, (at - from).magnitude());
    let mut range = 5.0 * SIGHT.num();
    if let Some(d) = now::data(p).filter(|_| ship.alive()) { range = range.min(ship.CalculateLightRadius(d)); }
    far <= range && (far < 0.05 || !PhysicsHelpers::AnyNonTriggersBetween(from, way.normalized(), far, Constants::ShipAndObjectsMask()))
}
fn disguised(p: PlayerControl) -> bool {
    Camouflager::camouflageTimer() > 0.0 || Morphling::morphling().same(p) && Morphling::morphTarget().alive() && Morphling::morphTimer() > 0.0 || ports::disguised(p)
}
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { WITNESS.active() } postfix {
    if !now::am_host() || S.saw.get().is_some() || !now::dead(target) || !this.alive() || this.same(target) || disguised(this) { return; }
    let Some(w) = WITNESS.living() else { return };
    let at = target.GetTruePosition();
    // cheap questions first, most kills nobody sees
    if !sees(w, at) { return; }
    let alone = !now::players().into_iter().any(|p| !p.same(w) && net::alive(p) && !role::is_impostor(p) && sees(p, at) && role::main_of(p).is_none_or(|i| !i.isNeutral()));
    if alone { let pair = (this.PlayerId(), target.PlayerId()); tell(SAW, &[pair.0, pair.1]); saw(pair); }
} }
patch! { FOUND = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { WITNESS.active() } postfix {
    if !now::am_host() || S.saw.get().is_none() || S.told.get() || !target.alive() || now::meeting_or_exile() { return; }
    if target.PlayerId() == WITNESS.id() { S.reporter.set(Some(this.PlayerId())); }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { WITNESS.active() } postfix {
    let reporter = S.reporter.take();
    let Some(pair) = S.saw.get().filter(|_| now::am_host() && !S.told.get()) else { return };
    if let Some(r) = reporter { tell(REVEAL, &[r, pair.0, pair.1]); return reveal(r, pair); }
    if WITNESS.living().is_none() { return; }
    S.told.set(true);
    let mut pool: Vec<u8> = now::players().into_iter().filter(|p| net::alive(*p)).map(|p| p.PlayerId()).filter(|i| *i != pair.0 && *i != WITNESS.id()).collect();
    for _ in 0..NOTES.num().round() as usize {
        if pool.is_empty() { break; }
        let to = pool.swap_remove(round::random(pool.len()));
        tell(NOTE, &[to, pair.0, pair.1]);
        note(to, pair);
    }
} }

// After The Other Roles has coloured the names. After the first meeting the red goes again, unless it shall stay.
patch! { NAME = HudManager::M_Update, (this: HudManager); while { S.saw.get().is_some() } postfix @LOW {
    let meeting = now::meeting();
    if S.met.replace(meeting) && !meeting && !STAYS_RED.bool() && S.white_since.get().is_none() { S.white_since.set(Some(engine::time())); }
    if !WITNESS.mine() { return; }
    let Some(name) = S.saw.get().and_then(|s| now::player(s.0)).and_then(|k| k.cosmetics().live()).and_then(|c| c.nameText().live()) else { return };
    match S.white_since.get() {
        Some(t) => name.set_color(RED.lerp(Color::WHITE, (engine::time() - t) / FADE)),
        None if meeting => {}
        None => name.set_color(red()),
    }
} }
fn red() -> Color { Color::WHITE.lerp(RED, ((engine::time() - S.red_since.get()) / FADE).clamp(0.0, 1.0)) }
patch! { CARD = MeetingHud::M_Update, (this: MeetingHud); while { S.saw.get().is_some() } postfix {
    if !WITNESS.mine() || S.white_since.get().is_some() { return; }
    let killer = S.saw.get().map(|s| s.0);
    for c in this.playerStates().iter() { if c.alive() && Some(c.TargetPlayerId()) == killer { if let Some(n) = c.NameText().live() { n.set_color(red()); } } }
} }
