//! Whose tasks count for the crew. A player is taken out of the sums once per recount, whatever the number of reasons. The Other Roles leaves some
//! out by itself (Lover with a living killer, Lawyer, dead Pursuer, Thief): nobody may take those out a second time.
//!
//! When the host builds the task list of a player anew, what was done before is done again at once. `expect` announces it, so that it does not
//! look like progress to others (Auditor, bets of the Gambler).
use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use tor::{Lawyer, Lovers, Pursuer, TasksHandler, Thief};

static OUT: MainCell<RefCell<BTreeSet<u8>>> = MainCell::new(RefCell::new(BTreeSet::new()));
static AGAIN: MainCell<RefCell<BTreeMap<u8, BTreeSet<u32>>>> = MainCell::new(RefCell::new(BTreeMap::new()));
type Extra = fn(GameData);
static EXTRA: MainCell<RefCell<Vec<Extra>>> = MainCell::new(RefCell::new(Vec::new()));
/// For a role with several holders or its own rule: gets called in every recount and uses `subtract`.
pub fn on_recount(f: Extra) { EXTRA.borrow_mut().push(f) }

/// Host: a new list for this player, by the numbers of the tasks of the map. Empty: none at all.
pub fn assign(d: NetworkedPlayerInfo, tasks: &[u8]) { d.RpcSetTasks(game::bytes(tasks)); }

il2::fields! { struct Tasks of "System.Tuple{int,int}" { done: i32 = "m_Item1", all: i32 = "m_Item2" } }
/// Done and all.
pub fn of(d: NetworkedPlayerInfo) -> (i32, i32) { let t = Tasks::of(&TasksHandler::taskInfo(d)); (t.done, t.all) }
pub fn recount() { if let Some(g) = GameData::Instance().live() { g.RecomputeTaskCounts(); } }
pub fn subtract(g: GameData, d: NetworkedPlayerInfo) {
    if !d.alive() || !OUT.borrow_mut().insert(d.PlayerId()) { return; }
    let (done, all) = of(d);
    g.set_TotalTasks(g.TotalTasks() - all);
    g.set_CompletedTasks(g.CompletedTasks() - done);
}
/// The bar of the crew moves when he does a task.
pub fn count(d: NetworkedPlayerInfo) -> bool { recount(); d.alive() && !OUT.borrow().contains(&d.PlayerId()) && of(d).1 > 0 }
/// Tasks done by living players that count.
pub fn done_by_living() -> i32 {
    recount();
    let Some(g) = GameData::Instance().live() else { return 0 };
    g.AllPlayers().iter().filter(|d| d.alive() && !d.Disconnected() && !d.IsDead() && !OUT.borrow().contains(&d.PlayerId())).map(|d| of(d).0).sum()
}
patch! { RECOUNT = GameData::M_RecomputeTaskCounts, (this: GameData); while { role::any_enabled() || facade::others() || common::collection::has_guests() }
    prefix @FIRST {
        let mut out = OUT.borrow_mut();
        out.clear();
        let id = |p: PlayerControl| if p.alive() { Some(p.PlayerId()) } else { None };
        out.extend([id(Lawyer::lawyer()), id(Thief::thief()), id(Pursuer::pursuer()).filter(|_| now::dead(Pursuer::pursuer()))].into_iter().flatten());
        // both or none: whose other half is a killer that lives
        for p in [Lovers::lover1(), Lovers::lover2()] { if p.alive() && Lovers::hasAliveKillingLover(p) { out.insert(p.PlayerId()); } }
        Run
    }
    postfix {
        role::each(|r| if r.active() && !(r.def.crew_tasks)() { if let Some(d) = r.holder().and_then(now::data) { subtract(this, d); } });
        let extra = EXTRA.borrow().clone();
        for f in extra { f(this); }
    }
}

/// Host: he does these again because his list was built anew.
pub fn expect(player: u8, ids: impl IntoIterator<Item = u32>) { AGAIN.borrow_mut().entry(player).or_default().extend(ids) }
/// This one stays open after all.
pub fn expect_not(player: u8, id: u32) { if let Some(l) = AGAIN.borrow_mut().get_mut(&player) { l.remove(&id); } }
/// The completion that is just being told is no progress.
pub fn expected(player: u8, id: u32) -> bool { AGAIN.borrow().get(&player).is_some_and(|l| l.contains(&id)) }
patch! { DONE = PlayerControl::M_CompleteTask, (this: PlayerControl, id: u32); while { !AGAIN.borrow().is_empty() } postfix @LAST { if this.alive() { expect_not(this.PlayerId(), id); } } }
on_load! { round::on_reset("Tasks", || AGAIN.borrow_mut().clear()); }
