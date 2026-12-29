//! The grid of the Guesser. The Other Roles builds it from `RoleInfo.allRoleInfos` and calls a guess right when the entry IS the first role
//! of the target, so for the time of a meeting our own entries lie in that list. A role stands there whenever it could exist (its chance is
//! not 0), never only when somebody has it.
//!
//! A guess travels as the number of the role, and ours share the numbers of Impostor and Crewmate. So every click in the grid also says which
//! of our roles was chosen; while the guess is carried out that entry lies in front, and everybody who looks up the number finds its name.
use crate::prelude::*;
use std::sync::LazyLock;
use tor::{MeetingHudPatch, RPCProcedure, RoleInfo};

/// What stands behind the entries of Impostor and Crewmate, from the last to the first. Roles that are not listed come after all others.
const ORDER: [&str; 33] = [
    "tesla", "saboteur", "poisoner", "silencer", "illusionist", "maniac", "shade", "manipulator", "auditor", "werewolf", "hypnotist", "skinwalker", "mistweaver", "cursed_pirate", "faker",
    "siphoner", "witness", "bug", "follower", "copycat", "scout", "beacon", "collector", "hunter", "pelican", "necromancer", "stalker", "king", "paramedic", "surveyor", "bellringer", "mixer", "judge",
];
const PICK: u8 = 233;
/// The entries of The Other Roles the local player must not see: (entry, asked at the start of a meeting).
static HIDDEN: MainCell<RefCell<Vec<(fn() -> RoleInfo, fn() -> bool)>>> = MainCell::new(RefCell::new(Vec::new()));
static TAKEN_OUT: MainCell<RefCell<Vec<(RoleInfo, usize)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Guesser, key of our role he has selected; "*1" for the second entry another mod added to ours, "" for one of The Other Roles.
static PICKS: MainCell<RefCell<Vec<(u8, String)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Takes an entry of The Other Roles out of the local grid (the Auditor would see too easily who the Snitch is).
pub fn hide(entry: fn() -> RoleInfo, when: fn() -> bool) { HIDDEN.borrow_mut().push((entry, when)) }

fn wanted(r: &'static Role) -> bool {
    r.def.side != Side::Modifier && everyone_has_mod() && match r.def.guess {
        Guess::Never => false,
        Guess::WhenEnabled => r.rate.sel() > 0,
        Guess::When(f) => f(),
    }
}
fn place(all: &tor::List_RoleInfo, e: &RoleInfo) -> Option<usize> { all.to_vec().iter().position(|r| r.same(e)) }
fn open() {
    close();
    let all = RoleInfo::allRoleInfos();
    let mut l = role::all();
    l.sort_by_key(|r| ORDER.iter().position(|k| *k == r.def.key).unwrap_or(ORDER.len()));
    for r in l {
        if !guard(|| wanted(r)).unwrap_or(false) { continue; }
        let base = if r.def.side == Side::Impostor { RoleInfo::impostor() } else { RoleInfo::crewmate() };
        all.insert(place(&all, &base).map_or(all.len(), |i| i + 1), r.info());
    }
    let hidden = HIDDEN.borrow().clone();
    for (entry, when) in hidden {
        if !when() { continue; }
        let e = entry();
        if let Some(i) = place(&all, &e) { all.remove_at(i); TAKEN_OUT.borrow_mut().push((e, i)); }
    }
    facade::grid_sync(true);
}
fn close() {
    PICKS.borrow_mut().clear();
    let all = RoleInfo::allRoleInfos();
    // what was taken out last goes back first: every entry returns to its old place
    let out = std::mem::take(&mut *TAKEN_OUT.borrow_mut());
    for (e, i) in out.into_iter().rev() { if !all.contains(&e) { all.insert(i.min(all.len()), &e); } }
    for r in role::all() { while all.remove(r.info()) {} }
    facade::grid_sync(false);
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { facade::needed() } postfix @FIRST { open(); } }
patch! { OVER = MeetingHud::M_Close, (this: MeetingHud); while { facade::needed() } postfix { close(); } }
on_load! { round::on_reset("Guesser", close); rpc::register(PICK, receive); }

// ---- the chosen entry

fn plain(s: &str) -> String { static TAG: LazyLock<kit::Regex> = LazyLock::new(|| kit::Regex::new("<[^>]*>").unwrap()); TAG.replace_all(s, "").trim().to_string() }
fn note(player: u8, key: &str) -> bool {
    let mut l = PICKS.borrow_mut();
    if l.iter().any(|(p, k)| *p == player && k == key) { return false; }
    l.retain(|(p, _)| *p != player);
    l.push((player, key.into()));
    true
}
fn entry(key: &str) -> Option<RoleInfo> { match key.strip_prefix('*') { Some(n) => facade::grid_entries().into_iter().nth(n.parse().ok()?), None => role::by_key(key).map(|r| r.info().clone()) } }
/// The entry this guesser clicked last, when it is none of The Other Roles.
pub(crate) fn picked(guesser: u8) -> Option<RoleInfo> { let key = PICKS.borrow().iter().find(|(p, _)| *p == guesser).map(|(_, k)| k.clone())?; entry(&key) }
fn receive(r: MessageReader, sender: PlayerControl) { let key = r.ReadString().to_string(); if sender.alive() { note(sender.PlayerId(), &key); } }
// the first click selects, the second one shoots
patch_tor! { GRID = MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud); while { facade::needed() } postfix {
    let Some(ui) = MeetingHudPatch::guesserUI().live() else { return };
    let mut names: Vec<(String, String)> = role::all().into_iter().map(|r| (plain(&r.info().name().to_string()), r.def.key.into())).collect();
    names.extend(facade::grid_entries().iter().enumerate().map(|(i, e)| (plain(&e.name().to_string()), format!("*{i}"))));
    for b in ui.all_in_children::<PassiveButton>(true).iter().filter(|b| b.alive()) {
        let label = b.get_in_children::<TextMeshPro>(true);
        let name = if label.alive() { plain(&label.text().to_string()) } else { String::new() };
        if name.is_empty() { continue; }
        let key = names.iter().find(|n| n.0 == name).map(|n| n.1.clone()).unwrap_or_default();
        b.OnClick().AddListener(unity_action(move || {
            let Some(me) = now::me() else { return };
            if note(me.PlayerId(), &key) { rpc::send(PICK, |w| w.Write_String(key.as_str())); }
        }));
    }
} }
patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, number: u8); state (moved: Option<(RoleInfo, Option<usize>)>);
    prefix @MAX {
        // without a word from him a hit can only have named the role of the target
        let hit = || if dying == guessed { now::player(guessed).and_then(role::main_of).filter(|m| role::any(|r| r.info().same(m)) || facade::grid_entries().iter().any(|e| e.same(m))) } else { None };
        let Some(e) = picked(killer).or_else(hit).filter(|e| e.roleId().0 as u8 == number) else { return Run };
        rlog!("[Guesser] the guess of player {killer} on {guessed} was {}.", e.name());
        let all = RoleInfo::allRoleInfos();
        let at = place(&all, &e);
        if at != Some(0) {
            if let Some(i) = at { all.remove_at(i); }
            all.insert(0, &e);
            moved = Some((e, at));
        }
        Run
    }
    finalizer |_error| {
        if let Some((info, at)) = moved {
            let all = RoleInfo::allRoleInfos();
            all.remove(&info);
            if let Some(i) = at { all.insert(i.min(all.len()), &info); }
        }
        PICKS.borrow_mut().retain(|(p, _)| *p != killer);
        false
    }
}

il2::on_test! {
    // guess <player> <key of our role>: opens the grid on his card and clicks the entry twice; without a key: what stands in the grid
    "guess" => |a| {
        let (Some(m), Some(id)) = (MeetingHud::Instance().live(), a.first().and_then(|i| i.parse::<u8>().ok())) else { return "no meeting".into() };
        let Some(card) = m.playerStates().iter().position(|c| c.alive() && c.TargetPlayerId() == id) else { return "no card".into() };
        MeetingHudPatch::guesserOnClick(card as i32, m);
        let Some(ui) = MeetingHudPatch::guesserUI().live() else { return format!("no grid, state {:?}", m.state()) };
        let entries: Vec<(String, PassiveButton)> = ui.all_in_children::<PassiveButton>(true).iter().filter(|b| b.alive()).filter_map(|b| {
            let label = b.get_in_children::<TextMeshPro>(true);
            Some((label.live().map(|l| plain(&l.text().to_string())).filter(|n| !n.is_empty())?, b))
        }).collect();
        let Some(e) = a.get(1).and_then(|k| entry(k)) else { return entries.iter().map(|e| e.0.clone()).collect::<Vec<_>>().join(", ") };
        let name = plain(&e.name().to_string());
        let Some((_, b)) = entries.iter().find(|e| e.0 == name) else { return format!("{name} is not among {} entries", entries.len()) };
        for _ in 0..2 { UnityEvent(b.OnClick().0).Invoke(); }
        format!("{name} guessed, dead {}", now::player(id).is_some_and(now::dead))
    };
}
