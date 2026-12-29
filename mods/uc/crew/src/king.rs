//! The King (Crewmate): no tasks and no power, but he knows what his advisor is. With the option his crown makes him the VIP of the round:
//! everybody sees when he falls.
use uc_base::prelude::*;
use tor::{CustomOption, CustomOptionHolder, Helpers, RoleInfo, Vip};

pub static KING: Role = Role::new(Def {
    key: "king", module: 220, color: Color::rgb(0.30, 0.40, 0.95), draft: 221, transfer: Transfer::OnlyTaken, in_pool: false, crew_tasks: || false,
    extra: |id| Some(vec![choose_advisor(id)]), on_set: crowned, on_reset: reset,
    on_info: Some(|p, modifiers, list| if KING.is(p) {
        role::cover(list, &[RoleId::Crewmate], KING.info());
        if modifiers && S.crown.get() && !list.contains(&RoleInfo::vip()) && vip_shows() { list.insert(0, &RoleInfo::vip()); }
    }),
    ..Def::CREW
});
static CROWN: Opt = Opt::new();
struct State { advisor: Cell<u8>, crown: Cell<bool>, known: RefCell<Option<String>>, ask_at: Cell<f32>, died: Cell<bool>, left: Cell<bool>, met: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { advisor: Cell::new(NOBODY), crown: Cell::new(false), known: RefCell::new(None), ask_at: Cell::new(0.0), died: Cell::new(false), left: Cell::new(false), met: Cell::new(false) });

pub fn create_options() {
    KING.options(1660, 6.0);
    CROWN.on_off(1662, Kind::Crewmate, "King Is Always The VIP", true, KING.below());
}
fn reset() {
    S.advisor.set(NOBODY);
    S.crown.set(false);
    *S.known.borrow_mut() = None;
    for f in [&S.died, &S.left, &S.met] { f.set(false); }
}
fn vip_shows() -> bool { !CustomOptionHolder::modifiersAreHidden().getBool() || now::i_am_dead() || now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Ended) }

/// Comes a second time with another advisor.
fn crowned(p: Option<PlayerControl>, extra: &[u8]) {
    reset();
    let Some(p) = p else { return };
    S.advisor.set(extra.first().copied().unwrap_or(NOBODY));
    // the other roles are still being handed out in this very frame
    S.ask_at.set(engine::time() + 1.0);
    if CROWN.bool() {
        S.crown.set(true);
        let vips = Vip::vip();
        if !vips.is_null() { for (i, v) in vips.to_vec().iter().enumerate().rev() { if v.alive() && v.same(p) { vips.remove_at(i); } } }
    }
    if now::am_host() { if let Some(d) = now::data(p) { tasks::assign(d, &[]); } }
}
/// Somebody of the crew, if there is one.
fn choose_advisor(king: u8) -> u8 {
    let all: Vec<_> = now::players().into_iter().filter(|p| net::alive(*p) && p.PlayerId() != king).collect();
    let crew: Vec<_> = all.iter().copied().filter(|p| !role::is_impostor(*p) && role::main_of(*p).is_none_or(|i| !i.isNeutral())).collect();
    round::choose(if crew.is_empty() { &all } else { &crew }).map_or(NOBODY, |p| p.PlayerId())
}
/// Host. From the Role Draft he comes without an advisor. One who leaves alive is replaced after the next meeting, a dead one is not.
fn appoint() {
    let id = S.advisor.get();
    if id != NOBODY {
        if KING.living().is_none() { return; }
        if !S.left.get() {
            let d = GameData::Instance().live().map(|g| g.GetPlayerById(id)).and_then(|d| d.live());
            if let Some(d) = d.filter(|d| !d.Disconnected()) { if d.IsDead() { S.died.set(true); } return; }
            if S.died.get() { return; }
            S.left.set(true);
        }
        if now::meeting() { return S.met.set(true); }
        if !S.met.get() { return; }
    }
    let next = choose_advisor(KING.id());
    if next != NOBODY { KING.give_with(KING.id(), &[next]); }
}
/// On the screen of the King: once in the chat, and all the time under the name of the advisor.
fn know() {
    let Some(a) = now::player(S.advisor.get()) else { return };
    if S.known.borrow().is_none() {
        if engine::time() < S.ask_at.get() { return; }
        let text = RoleInfo::GetRolesString(a, true, false, true).to_string();
        *S.known.borrow_mut() = Some(text.clone());
        if let Some((chat, me)) = now::hud().and_then(|h| h.Chat().live()).zip(now::me()) { chat.AddChat(me, &trf("uc.ui.king.advisor_chat", &[&people::name(a), &text]), true); }
    }
    let text = S.known.borrow().clone().unwrap_or_default();
    if text.is_empty() || now::i_am_dead() { return; }
    looks::info_over(a, &text);
    looks::info_on_card(a.PlayerId(), &text);
}
il2::every_frame! { KNOW; while { KING.active() } { if KING.mine() { know(); } } }
il2::every_frame! { HOST @16; while { now::am_host() } {
    static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    let now = engine::real_time();
    if now < NEXT.get() { return; }
    NEXT.set(now + 0.5);
    if KING.active() { appoint(); }
    need_vip();
} }
/// The crown needs the settings of the VIP. The Other Roles shows them only while his chance is not 0.
/// Only in the lobby: outside of it the option creates an empty GameStartManager. And without an open menu it ends with an exception, after the work is done.
fn need_vip() {
    if KING.rate.sel() <= 0 || !CROWN.bool() || now::me().is_none() || now::lobby_screen().is_none() || (picks::lobby_size() as f32) < KING.min.num() { return; }
    let vip = CustomOptionHolder::modifierVip();
    if vip.is_null() || vip.getSelection() > 0 { return; }
    // with an open settings menu the option tells the others by itself
    let row = vip.optionBehaviour().live().is_some_and(|b| !b.obj().cast::<StringOption>().is_null());
    let _ = guard(|| vip.updateSelection(1, true));
    if !row { CustomOption::ShareOptionChange(vip.id() as u32); }
    rlog!("[King] VIP chance raised to 10 % (King Is Always The VIP is on).");
}
patch! { FALLS = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { S.crown.get() } postfix @LOW {
    if KING.is(target) && now::dead(target) { Helpers::showFlash(Color::rgb(1.0, 0.82, 0.25), 2.0, &tr("uc.ui.king.fallen")); }
} }
