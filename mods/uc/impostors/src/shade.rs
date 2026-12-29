//! The Shade (Impostor): his victims vanish. Whoever comes near the place finds the body again, and two seconds later the nearest one reports it.
use uc_base::prelude::*;
use tor::Bait;

pub static SHADE: Role = Role::new(Def { key: "shade", module: 205, draft: 210, on_set: |_, _| { show_all(); HIDDEN.borrow_mut().clear(); }, on_reset: clear, on_message: receive, ..Def::IMPOSTOR });
const DUST: Color = Color::rgb(0.80, 0.80, 0.78);
static DISTANCE: Opt = Opt::new();
static VANISH: Cue = Cue::new("shade_vanish", asset!("shade_vanish.ogg"));
static FOUND: Cue = Cue::new("shade_reveal", asset!("shade_reveal.ogg"));
const HIDE: u8 = 1;
const SHOW: u8 = 2;
const REPORT: u8 = 3;
/// Between the discovery and the report.
const WAIT: f32 = 2.0;
struct Hidden { at: Vector2, body: Gc<DeadBody>, mark: Option<(Gc<GameObject>, Vec<fx::Part>)> }
static HIDDEN: MainCell<RefCell<BTreeMap<u8, Hidden>>> = MainCell::new(RefCell::new(BTreeMap::new()));
/// Victim, place, since when it can be seen again. Only the host reports.
static OPEN: MainCell<RefCell<Vec<(u8, Vector2, f32)>>> = MainCell::new(RefCell::new(Vec::new()));

pub fn create_options() {
    SHADE.options(1510, 6.0);
    DISTANCE.number(1512, Kind::Impostor, "Shade Find Distance", 1.5, 0.5, 4.0, 0.25, SHADE.below());
}
impl Drop for Hidden { fn drop(&mut self) { if let Some(go) = self.mark.take().and_then(|(go, _)| go.live()) { UObject::Destroy(go); } } }
fn clear() { HIDDEN.borrow_mut().clear(); OPEN.borrow_mut().clear(); }
fn show_all() { for h in HIDDEN.borrow().values() { if let Some(b) = h.body.live() { b.gameObject().SetActive(true); } } }
pub(crate) fn forget_body(player: u8) { HIDDEN.borrow_mut().remove(&player); OPEN.borrow_mut().retain(|o| o.0 != player); }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = r.ReadByte();
    match what {
        HIDE => { let at = v2(r.ReadSingle(), r.ReadSingle()); if net::require_host(sender, "Shade.HideBody") { hide(id, at); } }
        SHOW => if net::require_host(sender, "Shade.RevealBody") { show(id); },
        REPORT => { let by = r.ReadByte(); if net::require_host(sender, "Shade.AutoReport") { report(id, by); } }
        _ => {}
    }
}
fn hide(victim: u8, at: Vector2) {
    let body = places::bodies().into_iter().find(|b| b.ParentId() == victim);
    if let Some(b) = body { b.gameObject().SetActive(false); }
    HIDDEN.borrow_mut().insert(victim, Hidden { at, body: Gc::new(body.unwrap_or(DeadBody::NULL)), mark: None });
    if SHADE.mine() { VANISH.play_private(0.7); }
}
fn show(victim: u8) {
    let Some(h) = HIDDEN.borrow_mut().remove(&victim) else { return };
    if let Some(b) = h.body.live() { b.gameObject().SetActive(true); }
    OPEN.borrow_mut().push((victim, h.at, engine::time()));
    FOUND.play_at(h.at, 0.8);
    fx::poof(h.at, DUST);
}
fn report(victim: u8, by: u8) {
    let Some(me) = now::me().filter(|m| m.PlayerId() == by) else { return };
    if let Some(d) = now::player(victim).and_then(now::data).filter(|d| d.IsDead()) { me.CmdReportDeadBody(d); }
}
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { SHADE.active() } postfix {
    if !now::am_host() || !SHADE.is(this) || !net::alive(this) || !now::dead(target) { return; }
    if Bait::bait().to_vec().into_iter().any(|b| b.same(target)) { return rlog!("[Shade] the victim is a Bait, the body stays."); }
    let (id, at) = (target.PlayerId(), target.GetTruePosition());
    SHADE.send(HIDE, |w| { w.Write_Byte(id); w.Write_Single(at.x); w.Write_Single(at.y); });
    hide(id, at);
} }
fn finders() -> Vec<(u8, Vector2)> { now::players().into_iter().filter(|p| net::alive(*p) && !SHADE.is(*p)).map(|p| (p.PlayerId(), p.GetTruePosition())).collect() }
il2::every_frame! { SEARCH @4; while { now::am_host() && !(HIDDEN.borrow().is_empty() && OPEN.borrow().is_empty()) } {
    if now::meeting() { return; }
    let players = finders();
    let found: Vec<u8> = HIDDEN.borrow().iter().filter(|(_, h)| players.iter().any(|(_, at)| (*at - h.at).magnitude() <= DISTANCE.num())).map(|(id, _)| *id).collect();
    for id in found { SHADE.send(SHOW, |w| w.Write_Byte(id)); show(id); }
    let t = engine::time();
    let due: Vec<_> = OPEN.borrow_mut().extract_if(.., |o| t - o.2 >= WAIT).collect();
    for (victim, at, _) in due {
        let Some(by) = players.iter().min_by(|a, b| (a.1 - at).magnitude().total_cmp(&(b.1 - at).magnitude())).map(|p| p.0) else { continue };
        SHADE.send(REPORT, |w| { w.Write_Byte(victim); w.Write_Byte(by); });
        report(victim, by);
    }
} }
// He sees where his victims lie.
il2::every_frame! { MARKS @4; while { !HIDDEN.borrow().is_empty() && SHADE.mine() } {
    stay();
    let (t, meeting) = (engine::time(), now::meeting());
    for h in HIDDEN.borrow_mut().values_mut() {
        if meeting { if let Some(go) = h.mark.take().and_then(|(go, _)| go.live()) { UObject::Destroy(go); } continue; }
        let at = h.at;
        let (_, parts) = h.mark.get_or_insert_with(|| { let go = fx::root("ShadeBodyMarker", at, -1.2); stream::hide(go); (Gc::new(go), fx::parts(go, 5, |_| fx::dot())) });
        for (i, p) in parts.iter().enumerate() {
            let i = i as f32;
            let (a, r) = (t * (0.6 + i * 0.10) + i * 1.4, 0.20 + 0.05 * (t * 1.4 + i).sin());
            p.at(v3(a.cos() * r, a.sin() * r * 0.6 + 0.05, 0.0));
            p.scale(0.10);
            p.tint(role::IMPOSTOR_RED.alpha(0.14 + 0.08 * (t * 3.0 + i * 2.0).sin().abs()));
        }
    }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SHADE.active() } postfix {
    for h in HIDDEN.borrow().values() { if let Some(b) = h.body.live() { UObject::Destroy(b.gameObject()); } }
    clear();
} }
il2::on_test! { "shade" => |_| format!("hidden {:?} found {:?}", HIDDEN.borrow().iter().map(|(id, h)| (*id, h.body.alive(), h.mark.is_some())).collect::<Vec<_>>(), OPEN.borrow().iter().map(|o| o.0).collect::<Vec<_>>()); }
