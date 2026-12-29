//! The Skinwalker (Impostor): right after a kill he can put on the skin of his victim. The body goes, he walks on as the dead one until the next
//! meeting or for a set time.
use uc_base::prelude::*;
use tor::{Camouflager, Helpers};

pub static SKINWALKER: Role = Role::new(Def { key: "skinwalker", module: 228, draft: 225, on_set: |_, _| { undress(); FRESH.set(None); }, on_reset: || { WORN.set(None); FRESH.set(None); }, on_message: receive, ..Def::IMPOSTOR });
static WINDOW: Opt = Opt::new();
static LASTS: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("skinwalker_skin.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || if let Some((victim, _)) = FRESH.get() { SKINWALKER.send(SKIN, |w| w.Write_Byte(victim)); dress(victim); },
    shown: || SKINWALKER.mine_alive(), usable: || buttons::i_can_move() && within_reach(), meeting_ends: Some(|| ()), icon: Some(&ICON), at: Grid::upperRowLeft, key: KeyCode::F, text: "uc.ui.skinwalker.button", first: || 0.0, ..Spec::NONE
});
const SKIN: u8 = 1;
/// His last victim and when he died.
static FRESH: MainCell<Cell<Option<(u8, f32)>>> = MainCell::new(Cell::new(None));
/// Whose skin he wears and until when.
static WORN: MainCell<Cell<Option<(u8, f32)>>> = MainCell::new(Cell::new(None));
uc_base::provide! { disguised = |p| WORN.get().is_some() && SKINWALKER.is(p); wears_skin_of = |p, owner| WORN.get().is_some_and(|w| w.0 == owner) && SKINWALKER.is(p); }

pub fn create_options() {
    SKINWALKER.options(1757, 6.0);
    WINDOW.number(1759, Kind::Impostor, "Time To Take The Skin After A Kill (s)", 10.0, 3.0, 30.0, 1.0, SKINWALKER.below());
    LASTS.choice(1760, Kind::Impostor, "The Skin Lasts", &["Until The Next Meeting", "45 Seconds", "90 Seconds"], SKINWALKER.below());
    BUTTON.open();
}
fn receive(_: u8, r: MessageReader, sender: PlayerControl) {
    let victim = r.ReadByte();
    if net::require_owner_or_host(sender, SKINWALKER.holder().unwrap_or(PlayerControl::NULL), "Skinwalker.Skin") { dress(victim); }
}
fn in_time(at: f32, more: f32) -> bool { engine::time() - at <= WINDOW.num() + more }
/// Asked in every frame, looked up five times a second: finding a body is not cheap.
fn within_reach() -> bool {
    static ASKED: MainCell<Cell<(f32, bool)>> = MainCell::new(Cell::new((0.0, false)));
    let t = engine::time();
    let (Some((victim, _)), None, Some(me)) = (FRESH.get().filter(|f| in_time(f.1, 0.0)), WORN.get(), now::me().filter(|_| !now::meeting_or_exile())) else { return false };
    let (at, was) = ASKED.get();
    if (at..at + 0.2).contains(&t) { return was; }
    let is = places::body_of(victim).is_some_and(|b| (b.TruePosition() - me.GetTruePosition()).magnitude() <= me.MaxReportDistance());
    ASKED.set((t, is));
    is
}
fn dress(victim: u8) {
    if !SKINWALKER.active() || now::meeting_or_exile() || !now::player(victim).is_some_and(now::dead) { return; }
    // the message of a kill and this one come from the same client, but not always in one step
    if !FRESH.get().is_some_and(|(id, at)| id == victim && in_time(at, 2.0)) { return warning!("[Skinwalker] skin of player {victim} refused."); }
    places::remove_body(victim);
    let t = engine::time();
    WORN.set(Some((victim, match LASTS.sel() { 1 => t + 45.0, 2 => t + 90.0, _ => f32::MAX })));
    FRESH.set(None);
    look();
    if let Some(p) = SKINWALKER.holder() { SKINWALKER.did(What::Changed, p, victim, p.GetTruePosition()); }
}
fn undress() {
    if WORN.take().is_none() || all_grey() { return; }
    if let Some(p) = SKINWALKER.holder().filter(|p| now::data(*p).is_some()) { Helpers::setDefaultLook(p, true); }
}
fn all_grey() -> bool { Camouflager::camouflageTimer() > 0.0 || Helpers::MushroomSabotageActive() }
/// The dead one, when the disguise has to be shown right now.
fn worn() -> Option<NetworkedPlayerInfo> { WORN.get().filter(|_| !all_grey()).and_then(|w| now::player(w.0)).and_then(now::data) }
fn look() {
    let (Some(p), Some(d)) = (SKINWALKER.holder(), worn()) else { return };
    let o = d.DefaultOutfit();
    Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true);
}
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { SKINWALKER.active() } postfix {
    if !now::dead(target) { return; }
    if SKINWALKER.is(target) { undress(); } else if SKINWALKER.is(this) { FRESH.set(Some((target.PlayerId(), engine::time()))); }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SKINWALKER.active() } postfix { undress(); FRESH.set(None); } }
// A camouflage or the mushrooms give everybody his own look back when they end.
il2::every_frame! { CHECK @16; while { WORN.get().is_some() } {
    if SKINWALKER.living().is_none() || WORN.get().is_some_and(|w| engine::time() >= w.1) { return undress(); }
    let (Some(d), Some(c)) = (worn(), SKINWALKER.holder().and_then(|p| p.cosmetics().live())) else { return };
    if c.ColorId() != d.DefaultOutfit().ColorId() { look(); }
} }
// The Other Roles writes the names again in every frame
il2::late_frame! { NAME @8; while { WORN.get().is_some() } {
    stay();
    let (Some(p), Some(d), Some(me)) = (SKINWALKER.holder().filter(|_| !now::meeting()), worn(), now::me()) else { return };
    let Some(tag) = p.cosmetics().live().and_then(|c| c.nameText().live()) else { return };
    let want = if Helpers::hidePlayerName(me, p) { Str::new("") } else { d.PlayerName() };
    if !tag.text().same(want) { tag.set_text(want); }
} }
il2::on_test! { "skin" => |_| format!("victim {:?} worn {:?} in reach {}", FRESH.get(), WORN.get(), within_reach()); }
