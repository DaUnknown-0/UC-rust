//! The Follower (Neutral): the first player who dies leaves him his role, one of The Other Roles or one of ours. Until then he is nothing. The
//! host decides when: not while the Paramedic could still bring the dead one back, and never in the middle of a meeting.
use uc_base::moves;
use uc_base::prelude::*;
use tor::{CustomButton, TheOtherRoles_Jester as Jester, List_RoleInfo, RPCProcedure, RoleInfo};

pub static FOLLOWER: Role = Role::new(Def {
    key: "follower", module: 207, color: GREY, draft: 209, transfer: Transfer::OnlyTaken, in_pool: false, passive: || true, crew_tasks: || S.took.get(), holds: Some(|id| !S.took.get() && FOLLOWER.id() == id && id != NOBODY),
    on_set: |_, _| S.took.set(false), on_reset: reset, on_message: receive, on_info: Some(info), ..Def::NEUTRAL
});
const GREY: Color = Color::rgb(0.7, 0.7, 0.7);
static SOUND: Cue = Cue::new("follower_shift", asset!("follower_shift.ogg"));
const TAKE: u8 = 1;
#[derive(Clone, Copy)]
enum When { AfterMeeting, At(f32) }
/// `waits`: whose role and when, for the host. `robbed`: who had which role of The Other Roles, the end screen still shows it.
struct State { took: Cell<bool>, waits: Cell<Option<(u8, When)>>, robbed: RefCell<BTreeMap<u8, RoleId>>, end: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { took: Cell::new(false), waits: Cell::new(None), robbed: RefCell::new(BTreeMap::new()), end: Cell::new(false) });
fn reset() { S.took.set(false); S.waits.set(None); S.robbed.borrow_mut().clear(); S.end.set(false); }

pub fn create_options() {
    FOLLOWER.options(1500, 6.0);
    round::after_exile("Follower", |p| if let Some(p) = p { died(p, true) });
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    if what == TAKE { let (follower, dead) = (r.ReadByte(), r.ReadByte()); if net::require_host(sender, "Follower.Take") { take(follower, dead); } }
}

// ---- host: the first one who dies

fn waiting() -> bool { FOLLOWER.active() && !S.took.get() }
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { waiting() } postfix { if now::dead(target) { died(target, false); } } }
// dead without a kill or a vote, by a guess for one
patch! { GONE = PlayerControl::M_Exiled, (this: PlayerControl); while { waiting() } postfix { if !now::exile() { died(this, false); } } }
fn died(p: PlayerControl, thrown_out: bool) {
    if !now::am_host() || !waiting() || S.waits.get().is_some() || !p.alive() || FOLLOWER.is(p) || FOLLOWER.living().is_none() { return; }
    if Jester::triggerJesterWin() || thrown_out && Jester::jester().same(p) { return; } // he has won
    let window = if thrown_out { 0.0 } else { ports::revive_window() };
    if now::meeting() { S.waits.set(Some((p.PlayerId(), When::AfterMeeting))); }
    else if window > 0.0 { S.waits.set(Some((p.PlayerId(), When::At(engine::time() + window + 0.5)))); }
    else { follow(p); }
}
il2::every_frame! { WAITS @8; while { S.waits.get().is_some() } {
    stay();
    let Some((id, when)) = S.waits.get() else { return };
    let dead = now::player(id).filter(|p| waiting() && FOLLOWER.living().is_some() && now::dead(*p));
    if dead.is_some() && match when { When::AfterMeeting => now::meeting(), When::At(t) => engine::time() < t } { return; }
    S.waits.set(None);
    if let Some(p) = dead { follow(p); }
} }
fn follow(dead: PlayerControl) {
    let (me, id) = (FOLLOWER.id(), dead.PlayerId());
    FOLLOWER.send(TAKE, |w| { w.Write_Byte(me); w.Write_Byte(id); });
    let ours = moves::role_of(id).filter(|r| moves::movable(r));
    take(me, id);
    if let Some(r) = ours { moves::hand_over(r, id, me); }
}

// ---- every client

fn take(follower: u8, dead: u8) {
    let (Some(f), Some(d)) = (now::player(follower), now::player(dead)) else { return };
    let (main, impostor, mine) = (role::main_of(d), role::is_impostor(d), now::mine(f));
    let id = main.as_ref().map_or(RoleId::Crewmate, |i| i.roleId());
    let special = !matches!(id, RoleId::Crewmate | RoleId::Impostor);
    let done = guard(|| {
        RPCProcedure::erasePlayerRoles(follower, true);
        if impostor {
            RoleManager::Instance().SetRole(f, RoleTypes::Impostor);
            if mine { if let Some(b) = now::hud().and_then(|h| h.KillButton().live()) { b.SetCoolDown(f.killTimer(), GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown()); } }
        }
        if special { RPCProcedure::setRole(id.0 as u8, follower); }
        if mine { CustomButton::ResetAllCooldowns(); }
    });
    if let Err(e) = done { error!("[Follower] taking the role over: {e}"); }
    S.took.set(true);
    if special { S.robbed.borrow_mut().insert(dead, id); }
    if (impostor || main.is_some_and(|i| i.isNeutral())) && role::by_key("gambler").is_some_and(|g| g.held_by(follower)) { ports::withdraw_bets(); }
    if mine { SOUND.play_private(0.8); shift(f.GetTruePosition()); }
    rlog!("[Follower] {} takes over the role of {} ({id:?}).", people::name(f), people::name(d));
}

// ---- what the list of roles says

patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @FIRST { S.end.set(true); Run } }
fn info(p: PlayerControl, _: bool, list: &List_RoleInfo) {
    if S.end.get() {
        if let Some(id) = S.robbed.borrow().get(&p.PlayerId()).copied().filter(|id| !list.to_vec().iter().any(|i| !i.is_null() && i.roleId() == *id)) {
            if let Some(i) = RoleInfo::allRoleInfos().to_vec().iter().find(|i| !i.is_null() && i.roleId() == id) { role::cover(list, &[RoleId::Crewmate], i); }
        }
    }
    if waiting() && FOLLOWER.is(p) { role::cover(list, &[RoleId::Crewmate], FOLLOWER.info()); }
}

// ---- it comes together and flies apart, on his screen only

const TURNS: f32 = 0.35;
fn shift(at: Vector2) {
    let sprite = |i| if i % 3 == 0 { fx::streak() } else if i % 2 == 0 { fx::ring() } else { fx::dot() };
    fx::burst(fx::Burst { name: "FollowerShiftFx", at, life: 0.9, count: 16, sprite, private: true, ..fx::Burst::NONE }, |parts, t, seed| {
        let time = engine::time();
        for (i, p) in parts.iter().enumerate() {
            let n = i as i32;
            let (u, v) = (fx::hash(seed + n), fx::hash(seed + n * 7 + 3));
            let (streak, ring) = (i % 3 == 0, i % 2 == 0);
            let (r, alpha) = if t < TURNS { let k = t / TURNS; (fx::lerp(1.1 * (0.6 + v), 0.05, k * k), k) } else { let k = (t - TURNS) / (1.0 - TURNS); (fx::lerp(0.05, 0.95 * (0.6 + v), 1.0 - (1.0 - k) * (1.0 - k)), 1.0 - k) };
            let a = u * std::f32::consts::TAU + v * 1.5 + t * if streak { 1.5 } else { 3.5 } * if u > 0.5 { 1.0 } else { -1.0 };
            p.at(v3(a.cos() * r, a.sin() * r, 0.0));
            p.turn(a.to_degrees());
            if streak { p.stretch(0.5, 0.09); p.tint(Color::WHITE.alpha((1.0 - (t - TURNS).abs() * 5.0).clamp(0.0, 1.0) * 0.9)); }
            else { p.scale(if ring { 0.20 + 0.10 * v } else { 0.14 + 0.08 * v }); p.tint(GREY.alpha((alpha * (0.55 + 0.45 * (time * 9.0 + i as f32 * 2.3).sin().abs())).clamp(0.0, 1.0))); }
        }
    });
}
