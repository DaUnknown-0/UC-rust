//! He walks as the image of a living player, seen by everybody and solid like one. A kill on the image only scatters it, and the killer gets a part of
//! his cooldown back.
use super::*;
use tor::Helpers;

const STARTS: u8 = 5;
const ENDS: u8 = 6;
/// Why it ends.
const TIME: u8 = 0;
const KILLED: u8 = 1;
const SILENT: u8 = 2;
static ICON: Icon = Icon::new(asset!("poltergeist_manifest.png"), 115.0);
static LOOP: Frames = art::frames("anim.poltergeist_manifest_f", 115.0);
pub(super) static APPEARS: Cue = art::sound("poltergeist_manifest");
static POOF: Cue = art::sound("poltergeist_poof");
static REVEAL: Cue = art::sound("poltergeist_reveal");
pub(super) static BUTTON: Button = Button::new(Spec {
    click: || {
        let Some(t) = template().filter(|_| !on() && stands_free()) else { return };
        if !pay(MANIFEST_COST.num()) { return; }
        let (id, time) = (t.PlayerId(), MANIFEST_TIME.num());
        POLTERGEIST.send(STARTS, |w| { w.Write_Byte(id); w.Write_Single(time); });
        starts(id, time);
    },
    shown: haunting, usable: possible, icon: Some(&ICON), frames: Some(&LOOP), at: Grid::upperRowLeft, key: KeyCode::T, text: "uc.ui.poltergeist.button_manifest", ..GHOST
});
/// `of`: whose image, until when. `worn`: he wears it, not what a sabotage makes of everybody. `picked`: chosen with K.
struct Image { of: Cell<Option<(u8, f32)>>, worn: Cell<bool>, picked: Cell<u8> }
static M: MainCell<Image> = MainCell::new(Image { of: Cell::new(None), worn: Cell::new(false), picked: Cell::new(NOBODY) });
pub(super) fn on() -> bool { M.of.get().is_some() }
pub(super) fn possible() -> bool { S.energy.get() >= MANIFEST_COST.num() && template().is_some() && stands_free() }
pub(super) fn state() -> String { format!("image {:?} template {:?} free {}", M.of.get(), template().map(|t| t.PlayerId()), stands_free()) }

fn others() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| net::alive(*p) && !now::mine(*p)).collect() }
/// Whom he would look like: chosen with K, otherwise the nearest.
fn template() -> Option<PlayerControl> {
    let (all, at) = (others(), now::me()?.GetTruePosition());
    all.iter().copied().find(|p| p.PlayerId() == M.picked.get()).or_else(|| all.into_iter().min_by(|a, b| at.distance(a.GetTruePosition()).total_cmp(&at.distance(b.GetTruePosition()))))
}
pub(super) fn next_template() {
    let mut ids: Vec<u8> = others().iter().map(|p| p.PlayerId()).collect();
    ids.sort_unstable();
    if ids.is_empty() { return; }
    let i = ids.iter().position(|i| *i == M.picked.get()).map_or(0, |i| i + 1);
    M.picked.set(ids[i % ids.len()]);
}
/// Not inside a wall: he would be stuck there.
fn stands_free() -> bool {
    let Some(me) = now::me() else { return false };
    let hits = Physics2D::OverlapCircleAll(me.GetTruePosition(), 0.1, Constants::ShipAndObjectsMask());
    hits.is_null() || !hits.iter().any(|h| h.alive() && !h.isTrigger())
}

pub(super) fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let ghost = POLTERGEIST.holder().unwrap_or(PlayerControl::NULL);
    match what {
        STARTS => { let (id, time) = (r.ReadByte(), r.ReadSingle()); if net::require_owner_or_host(sender, ghost, "Poltergeist.ManifestStart") { starts(id, time); } }
        ENDS => {
            let why = r.ReadByte();
            // whoever lives can have struck the image
            let may = if why == KILLED { net::is_host(sender) || net::alive(sender) && !sender.same(ghost) } else { net::require_owner_or_host(sender, ghost, "Poltergeist.ManifestEnd") };
            if may { ends(why); }
        }
        _ => {}
    }
}
fn send_end(why: u8) { POLTERGEIST.send(ENDS, |w| w.Write_Byte(why)); ends(why); }

fn grey(p: PlayerControl) { Helpers::setLook(p, "", 6, "", "", "", "", true); }
fn wear(p: PlayerControl, of: PlayerControl) {
    let Some(d) = now::data(of) else { return };
    let o = d.DefaultOutfit();
    Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true);
}
fn starts(id: u8, time: f32) {
    let (Some(ghost), Some(t)) = (POLTERGEIST.holder(), now::player(id)) else { return };
    M.of.set(Some((id, engine::time() + time)));
    M.worn.set(!looks::all_alike());
    if M.worn.get() { wear(ghost, t); } else { grey(ghost); }
    let at = ghost.GetTruePosition();
    effects::poof(at);
    sound(&APPEARS, at, 0.8);
    if now::mine(ghost) { solid(true); }
}
pub(super) fn end_now() { if on() { ends(SILENT); } M.picked.set(NOBODY); }
fn ends(why: u8) {
    if M.of.take().is_none() { return; }
    let Some(ghost) = POLTERGEIST.holder() else { return };
    if looks::all_alike() { grey(ghost); } else { wear(ghost, ghost); }
    let at = ghost.GetTruePosition();
    match why { KILLED => { effects::reveal(at); sound(&REVEAL, at, 1.0); } SILENT => {} _ => { effects::poof(at); sound(&POOF, at, 0.9); } }
    if now::mine(ghost) { solid(!now::dead(ghost)); }
}
/// Like a living player: walls stop him, others see him.
fn solid(on: bool) {
    il2::icall! { fn layer(name: Str) -> i32 = "UnityEngine.LayerMask::NameToLayer" }
    let Some(me) = now::me() else { return };
    let l = layer(Str::new(if on { "Players" } else { "Ghost" }));
    if l >= 0 { me.gameObject().set_layer(l); }
    if let Some(c) = me.Collider().live() { c.set_enabled(on); }
    if !on && me.inVent() { if let Some(v) = Vent::currentVent().live() { me.MyPhysics().RpcExitVent(v.Id()); } }
}
pub(super) fn tick() {
    let (mine, vent) = (POLTERGEIST.mine(), now::hud().and_then(|h| h.ImpostorVentButton().live()));
    let Some((id, until)) = M.of.get() else {
        if !mine { return; }
        if let Some(v) = vent.filter(|v| v.isActiveAndEnabled()) { v.Hide(); }
        let t = template();
        return BUTTON.label(&t.map_or_else(|| tr("uc.ui.poltergeist.button_manifest").to_string(), |t| trf("uc.ui.poltergeist.button_manifest_as", &[&people::name(t)]).to_string()));
    };
    let Some(ghost) = POLTERGEIST.holder() else { if now::am_host() { ends(SILENT); } return };
    // a sabotage that makes all alike comes and goes in between
    let alike = looks::all_alike();
    if alike && M.worn.replace(false) { grey(ghost); } else if !alike && !M.worn.replace(true) { if let Some(t) = now::player(id) { wear(ghost, t); } }
    if engine::time() >= until || ports::hunt() && mine {
        if mine { send_end(TIME); } else if now::am_host() && now::data(ghost).is_none_or(|d| d.Disconnected()) { ends(SILENT); }
        return;
    }
    if mine && MANIFEST_VENTS.bool() { if let Some(v) = vent.filter(|v| !v.isActiveAndEnabled()) { v.Show(); } }
}

patch! { WALKS = PlayerPhysics::M_HandleAnimation, (this: PlayerPhysics, dead: bool); while { on() } prefix { if POLTERGEIST.is(this.myPlayer()) { dead = false; } Run } }
patch! { SEEN = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { on() } postfix {
    if !POLTERGEIST.is(this) { return; }
    if !this.Visible() { this.set_Visible(true); }
    looks::set_alpha(this, 1.0);
} }
patch! { VENTS = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { on() } postfix {
    if !who.alive() || who.PlayerId() != POLTERGEIST.id() || ports::hunt() { return; }
    let (can, could) = unsafe { (&mut *can, &mut *could) };
    if !MANIFEST_VENTS.bool() { (*can, *could, distance) = (false, false, f32::MAX); return; }
    let name = this.name().to_string();
    if name.starts_with("SealedVent_") || name.starts_with("JackInTheBoxVent_") { return; }
    let Some(ghost) = POLTERGEIST.holder() else { return };
    distance = ghost.GetTruePosition().distance(this.transform().position().xy());
    (*could, *can) = (true, distance <= this.UsableDistance());
} }
// He is dead for the game, so the kill button never aims at him: the click itself has to look.
patch! { STRUCK = KillButton::M_DoClick, (this: KillButton); while { on() } prefix @HIGH {
    let (Some(ghost), Some(me)) = (POLTERGEIST.holder(), now::me()) else { return Run };
    if now::i_am_dead() || this.isCoolingDown() || !me.CanMove() || ghost.inVent() { return Run; }
    let here = me.GetTruePosition();
    let far = here.distance(ghost.GetTruePosition());
    let other = this.currentTarget().live().map_or(f32::MAX, |t| here.distance(t.GetTruePosition()));
    if far > uc_base::aim::kill_range() || far > other { return Run; }
    send_end(KILLED);
    let full = GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown();
    me.SetKillTimer(match REFUND.sel() { 0 => full, 1 => full * 0.5, _ => 0.1 });
    this.SetTarget(PlayerControl::NULL);
    Skip
} }
