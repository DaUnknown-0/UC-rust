//! The Hunter: when the Werewolf is the last Impostor and has shown himself, the Sheriff rises to hunt him. His silver always kills, his torch reaches
//! farther, and in a meeting he may guess the Werewolf once. Everybody but the Werewolf sees his costume. The host decides when it happens.
use crate::werewolf::{self, WEREWOLF};
use tor::{CustomOptionHolder, Guesser, HandleGuesser, Helpers, Jackal, Lovers, Mini, MurderAttemptResult, RPCProcedure, RoleInfo, Sidekick, Spy, TheOtherRoles_Deputy as Deputy, TheOtherRoles_Sheriff as Sheriff};
use uc_base::looks::{all_alike, HUNTER_HAT};
use uc_base::prelude::*;

pub static HUNTER: Role = Role::new(Def {
    key: "hunter", module: 253, color: SILVER, base: RoleId::Sheriff, transfer: Transfer::Own(moved), in_pool: false, own_reveal: true, guess: Guess::When(guessable), extra: |id| Some(vec![Guesser::isGuesser(id) as u8]),
    on_set: risen, on_reset: reset, on_info: Some(|p, _, list| if HUNTER.is(p) { role::cover(list, &[RoleId::Sheriff, RoleId::Crewmate], HUNTER.info()); }), ..Def::CREW
});
const SILVER: Color = Color::rgb(0.82, 0.86, 0.94);
static ENABLED: Opt = Opt::new();
static ORIGINAL_ONLY: Opt = Opt::new();
static TORCH: Opt = Opt::new();
static NEUTRALS: Opt = Opt::new();
static DEPUTY: Opt = Opt::new();
static GUESSING: Opt = Opt::new();
static HAT: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("hunter_shoot.png"), 115.0);
static LOOP: Frames = art::frames("anim.hunter_shoot_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: shoot, shown: || HUNTER.mine_alive(), usable: || AIM.get().is_some() && buttons::i_can_move(), icon: Some(&ICON), fallback: buttons::kill_picture, frames: Some(&LOOP), at: Grid::upperRowRight,
    key: KeyCode::Q, text: "uc.ui.hunter.button_kill", cooldown: || Sheriff::cooldown().max(0.1), first: || 10.0, ..Spec::NONE
});
static AIM: Aim = Aim::new(|| HUNTER.mine_alive(), SILVER);
const ONLY_WOLF: usize = 1;
const NO_GUESSING: usize = 2;
/// `guesser`: he was one before. `shots`: what he may guess now that he was not. `fired`: it happens once per round (host). `dressed`: wears the
/// costume. `grid`: the entries of The Other Roles while only the Werewolf stands there.
struct State { guesser: Cell<bool>, shots: Cell<i32>, fired: Cell<bool>, dressed: Held<PlayerControl>, retry: Cell<f32>, grid: RefCell<Option<tor::List_RoleInfo>> }
static S: MainCell<State> = MainCell::new(State { guesser: Cell::new(false), shots: Cell::new(0), fired: Cell::new(false), dressed: Held::new(PlayerControl::NULL), retry: Cell::new(0.0), grid: RefCell::new(None) });

pub fn create_options() {
    let (k, below) = (Kind::Impostor, || WEREWOLF.below());
    HUNTER.register();
    ENABLED.on_off(1502, k, "Hunter Enabled", true, below());
    ORIGINAL_ONLY.on_off(1503, k, "Hunter Only From The Original Sheriff", true, below());
    TORCH.number(1504, k, "Hunter Flashlight Multiplier (%)", 160.0, 100.0, 250.0, 10.0, below());
    NEUTRALS.on_off(1505, k, "Hunter Can Kill Neutral Killers", true, below());
    DEPUTY.on_off(1506, k, "Deputy Promotes To Sheriff When The Hunter Rises", true, below());
    GUESSING.choice(1507, k, "Hunter Guessing", &["Full Menu If Already Guesser", "Only The Werewolf", "No Hunter Guessing"], below());
    HAT.on_off(1508, k, "Hunter Wears The Monster Hunter Hat", true, below());
    BUTTON.open();
    AIM.open();
}
pub fn torch() -> f32 { TORCH.num() / 100.0 }

// ---- he rises

fn reset() {
    undress();
    grid_back();
    AIM.clear();
    S.guesser.set(false); S.shots.set(0); S.fired.set(false); S.retry.set(0.0);
}
fn moved(_: u8, to: u8) { HUNTER.give(NOBODY); if to != NOBODY { HUNTER.give(to); } S.fired.set(true); }
fn risen(p: Option<PlayerControl>, extra: &[u8]) {
    undress();
    S.fired.set(true);
    let Some(p) = p else { return grid_back() };
    let was = extra.first() == Some(&1);
    S.guesser.set(was);
    S.shots.set(if was || GUESSING.sel() == NO_GUESSING as i32 { 0 } else { 1 });
    dress();
    if DEPUTY.bool() && Deputy::deputy().live().is_some_and(net::alive) && Sheriff::sheriff().same(p) { RPCProcedure::deputyPromotes(); }
    if HUNTER.mine() {
        BUTTON.set_cooldown(Sheriff::cooldown().max(0.1));
        BUTTON.restart();
        Helpers::showFlash(SILVER, 2.5, tr("uc.ui.hunter.promote_flash").as_str());
    }
}
fn ready() -> bool {
    if S.fired.get() || HUNTER.active() || !ENABLED.bool() || !everyone_has_mod() || !werewolf::ever_changed() || !werewolf::last_impostor() { return false; }
    let Some(s) = Sheriff::sheriff().live().filter(|s| net::alive(*s) && !WEREWOLF.is(*s)) else { return false };
    let _ = s;
    !ORIGINAL_ONLY.bool() || !Sheriff::formerSheriff().alive() && !Sheriff::formerDeputy().alive()
}
fn look() { if now::am_host() && WEREWOLF.active() && ready() { rlog!("[Hunter] the Sheriff rises."); HUNTER.give(Sheriff::sheriff().PlayerId()); } }
il2::every_frame! { POLL @16; while { WEREWOLF.active() && !S.fired.get() && now::am_host() } { look(); } }
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { WEREWOLF.active() } postfix @LOW { if HUNTER.is(target) && now::dead(target) { undress(); } look(); } }
patch! { EXILED = PlayerControl::M_Exiled, (this: PlayerControl); while { WEREWOLF.active() } postfix @LOW { if HUNTER.is(this) { undress(); } look(); } }

// ---- his silver

fn prey(t: PlayerControl) -> bool {
    if WEREWOLF.is(t) { return true; }
    if role::is_impostor(t) && (!t.same(Mini::mini()) || Mini::isGrownUp()) { return true; }
    if Sheriff::spyCanDieToSheriff() && t.same(Spy::spy()) { return true; }
    NEUTRALS.bool() && (t.same(Jackal::jackal()) || t.same(Sidekick::sidekick()) || Helpers::isNeutral(t) && Helpers::isKiller(t) && !uc_base::passive::is_passive(t))
}
/// For the message of a kill. A shot that failed kills him or breaks his armor: then somebody who was no prey stands near.
pub(crate) fn may_kill(source: PlayerControl, target: PlayerControl) -> bool {
    if !source.same(target) { return prey(target); }
    now::players().into_iter().any(|p| net::alive(p) && !p.same(source) && source.GetTruePosition().distance(p.GetTruePosition()) <= 3.0 && !prey(p))
}
fn shoot() {
    let (Some(me), Some(t)) = (HUNTER.holder(), AIM.get()) else { return };
    let r = Helpers::checkMuderAttempt(me, t, false, false, false, false);
    if r == MurderAttemptResult::SuppressKill { return; }
    if r == MurderAttemptResult::PerformKill {
        let victim = if prey(t) { t } else { me };
        if !victim.same(me) || !Helpers::checkArmored(me, true, true, true) { Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(me, victim, true); }
    }
    BUTTON.set_cooldown(Sheriff::cooldown().max(0.1));
    BUTTON.restart();
    AIM.clear();
}
// He may keep the place of the Sheriff: only one kill button.
patch! { ONE_BUTTON = HudManager::M_Update, (this: HudManager); while { HUNTER.mine() } postfix @LAST {
    let b = tor::HudManagerStartPatch::sheriffKillButton();
    if !b.is_null() { let go = b.actionButtonGameObject(); if go.alive() && engine::active_self(go) { b.setActive(false); } }
} }

// ---- the costume: everybody sees it but the Werewolf, the dead always

fn shown_to(p: PlayerControl) -> bool { HAT.bool() && now::data(p).is_some() && (now::dead(p) || !WEREWOLF.is(p)) }
fn dress() {
    let (Some(h), Some(me)) = (HUNTER.living(), now::me()) else { return };
    if !shown_to(me) { return; }
    S.dressed.set(h);
    uc_base::mirror!("HunterFx|SkinAttached", true => bool);
    if all_alike() { return; }
    let Some(d) = now::data(h) else { return };
    let o = d.DefaultOutfit();
    Helpers::setLook(h, d.PlayerName(), o.ColorId(), HUNTER_HAT, "", "", o.PetId(), true);
}
fn undress() { let p = S.dressed.get(); S.dressed.set(PlayerControl::NULL); if !p.is_null() { uc_base::mirror!("HunterFx|SkinAttached", false => bool); } looks::undress(p); }
uc_base::answers! { "hunter_skin" => |a| uc_base::facade::yes(S.dressed.get().live().is_some_and(|p| p.PlayerId() == uc_base::facade::arg(a, 0))); }
il2::every_frame! { COSTUME @16; while { HUNTER.active() } {
    let me = now::me();
    let show = HUNTER.living().is_some() && !now::meeting() && me.is_some_and(shown_to);
    if !show { if S.dressed.get().alive() { undress(); } return; }
    if engine::time() < S.retry.get() { return; }
    S.retry.set(engine::time() + 0.5);
    if !S.dressed.get().alive() || !all_alike() && !looks::wears(S.dressed.get(), HUNTER_HAT) { dress(); }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { HUNTER.active() } postfix { undress(); flavor(); } }
/// A line in the chat for everybody, while both live.
fn flavor() {
    if HUNTER.living().is_none() || WEREWOLF.living().is_none() { return; }
    let (who, many) = if HUNTER.mine() { ("hunter", 3) } else if WEREWOLF.mine() { ("wolf", 4) } else { ("crew", 4) };
    if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, &tr(&format!("uc.hunter.flavor.{who}{}", round::random(many) + 1)), true); }
}

// ---- guessing

/// Whoever can see the costume knows him, a Lover or a partner of the Jackal tells the other one: no entry in the grid for them.
fn known_to(me: PlayerControl) -> bool {
    if !HUNTER.active() || !HAT.bool() { return false; }
    if shown_to(me) { return true; }
    let (a, b) = (Lovers::lover1(), Lovers::lover2());
    if a.alive() && b.alive() && (me.same(a) && shown_to(b) || me.same(b) && shown_to(a)) { return true; }
    let former = Jackal::formerJackals();
    let team: Vec<PlayerControl> = [Jackal::jackal(), Sidekick::sidekick()].into_iter().chain(if former.is_null() { Vec::new() } else { former.to_vec() }).filter(|p| p.alive()).collect();
    team.iter().any(|p| p.same(me)) && team.iter().any(|p| !p.same(me) && shown_to(*p))
}
fn guessable() -> bool { WEREWOLF.rate.sel() > 0 && ENABLED.bool() && CustomOptionHolder::sheriffSpawnRate().getSelection() > 0 && !now::me().is_some_and(known_to) }
fn may_guess() -> bool { GUESSING.sel() != NO_GUESSING as i32 }
/// He guesses only because he is the Hunter.
fn by_grace(id: u8) -> bool { HUNTER.held_by(id) && !S.guesser.get() && may_guess() && !HandleGuesser::isGuesserGm() }
patch_tor! { IS_GUESSER = HandleGuesser::M_isGuesser, (id: u8) -> (result: bool); while { HUNTER.active() } postfix { if !result && !HandleGuesser::isGuesserGm() && HUNTER.held_by(id) && may_guess() { result = true; } } }
patch_tor! { SHOTS_LEFT = HandleGuesser::M_remainingShots, (id: u8, shoot: bool) -> (result: i32); while { HUNTER.active() } prefix {
    if !by_grace(id) { return Run; }
    result = S.shots.get();
    if shoot { S.shots.set((S.shots.get() - 1).max(0)); }
    Skip
} }
// A shot of his must not cost the real guessers one: The Other Roles counts it for them when the message arrives.
patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, number: u8); while { HUNTER.active() } state (left: Option<(i32, i32)>);
    prefix @FIRST { if by_grace(killer) { left = Some((Guesser::remainingShotsEvilGuesser(), Guesser::remainingShotsNiceGuesser())); } Run }
    postfix @LAST { if let Some((evil, nice)) = left { Guesser::set_remainingShotsEvilGuesser(evil); Guesser::set_remainingShotsNiceGuesser(nice); } }
}
patch_tor! { GRID = tor::MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud); while { HUNTER.mine() && WEREWOLF.active() }
    prefix {
        if S.grid.borrow().is_none() && may_guess() && (GUESSING.sel() == ONLY_WOLF as i32 || !S.guesser.get()) {
            let only = tor::List_RoleInfo::new();
            only.add(WEREWOLF.info());
            *S.grid.borrow_mut() = Some(RoleInfo::allRoleInfos());
            RoleInfo::set_allRoleInfos(&only);
        }
        Run
    }
    finalizer |_error| { grid_back(); false }
}
fn grid_back() { if let Some(all) = S.grid.take() { RoleInfo::set_allRoleInfos(&all); } }

il2::on_test! { "hunt" => |a| {
    if let Some(id) = a.first().and_then(|x| x.parse().ok()) { HUNTER.give(id); }
    format!("ready {} fired {} guesser {} shots {} dressed {} hat {} aim {:?}", ready(), S.fired.get(), S.guesser.get(), S.shots.get(), S.dressed.get().alive(), HUNTER.holder().is_some_and(|h| looks::wears(h, HUNTER_HAT)), AIM.id())
}; }
