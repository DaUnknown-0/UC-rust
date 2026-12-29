//! The end screen of a stolen win. Phase one is the ordinary screen with the winners the round would have had. Three seconds later the letters
//! turn into what is true for this player, the podium belongs to the Bug alone and the picture flickers.
use super::{stolen, BUG, EFFECTS, GLITCH, TEAM_JACKAL};
use crate::pixels::{Dice, Pixels};
use std::fmt::Write;
use tor::{AdditionalTempData, Helpers, Jackal, RoleInfo, Sidekick, WinCondition};
use uc_base::prelude::*;

const TAKES_OVER: f32 = 3.0;
const MORPH: f32 = 1.2;
const BEAN: Vector3 = v3(0.9, 0.9, 1.0);
/// Other mods ask here who has really won while the list still holds the robbed team.
const SOLE_WINNER: &str = "UC.EndGame.SoleWinner";

struct Theft { bug: Gc<CachedPlayerData>, reason: i32, robbed: Vec<Gc<CachedPlayerData>> }
static THEFT: MainCell<RefCell<Option<Theft>>> = MainCell::new(RefCell::new(None));

patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    // The Other Roles has noted the reason and forgets who was who right after
    prefix @LAST { host::set_data(SOLE_WINNER, &Managed::NULL); *THEFT.borrow_mut() = None; let t = theft(); *THEFT.borrow_mut() = t; Run }
    postfix @LAST {
        let t = THEFT.borrow();
        let Some(t) = t.as_ref() else { return };
        let l = EndGameResult::CachedWinners();
        l.clear();
        if t.robbed.is_empty() { l.add(*t.bug); } else { for w in &t.robbed { l.add(**w); } }
        // keeps The Other Roles from writing a line of its own
        AdditionalTempData::set_winCondition(WinCondition(12));
        host::set_data(SOLE_WINNER, &Managed::text(&t.bug.PlayerName().to_string()));
    }
}
fn theft() -> Option<Theft> {
    let reason = stolen(tor::OnGameEndPatch::gameOverReason().0)?;
    let bug = now::data(now::player(BUG.id())?)?;
    Some(Theft { bug: Gc::new(CachedPlayerData::new(bug)), reason, robbed: winners_of(reason) })
}
/// Who would have won.
fn winners_of(reason: i32) -> Vec<Gc<CachedPlayerData>> {
    let mut l: Vec<NetworkedPlayerInfo> = Vec::new();
    let entry = |d: NetworkedPlayerInfo| { let c = CachedPlayerData::new(d); if reason == TEAM_JACKAL { c.set_IsImpostor(false); } Gc::new(c) };
    if reason == TEAM_JACKAL {
        let former = Jackal::formerJackals();
        let former = if former.is_null() { Vec::new() } else { former.to_vec() };
        l.extend([Jackal::jackal(), Sidekick::sidekick()].into_iter().chain(former).filter_map(|p| p.live()).filter_map(now::data));
    } else {
        let crew = GameManager::Instance().live().is_some_and(|m| m.DidHumansWin(GameOverReason(reason)));
        for p in now::players() {
            let Some(d) = now::data(p).filter(|d| d.Role().alive()) else { continue };
            let neutral = || RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().any(|i| !i.is_null() && i.isNeutral());
            if d.Role().IsImpostor() != crew && (!crew || !neutral()) { l.push(d); }
        }
    }
    let mut l: Vec<_> = l.into_iter().map(entry).collect();
    if let Some(d) = now::player(ports::winning_copycat()).and_then(now::data) { if !l.iter().any(|w| winners::is(**w, d)) { l.push(entry(d)); } }
    l
}

patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); postfix @LAST {
    let Some(t) = THEFT.take() else { return };
    let on = EFFECTS.get();
    if t.robbed.is_empty() {
        banner(this, on);
        if on { paint_bar(this, BUG.def.color); start(this, None, PoolablePlayer::NULL); }
        return;
    }
    let line = Gc::new(robbed_line(this, t.reason));
    let screen = Gc::new(this);
    let there = Gc::new(this);
    task::spawn_while(move || there.get().alive(), async move {
        task::wait(TAKES_OVER).await;
        if line.get().alive() { UObject::Destroy(line.gameObject()); }
        take_over(*screen, *t.bug, on);
    });
} }
fn paint_bar(s: EndGameManager, c: Color) { if let Some(b) = s.BackgroundBar().live() { b.material().SetColor("_Color", c); } }
/// Below the big word, however many lines it has in this language.
fn below(s: EndGameManager) -> Vector3 {
    let (at, r) = (s.WinText().transform().position(), s.WinText().gameObject().get::<Renderer>());
    let half = if r.alive() { r.bounds().extents.y } else { 0.0 };
    v3(at.x, at.y - if half > 0.01 { half + 0.3 } else { 0.62 }, at.z)
}
static BANNER: MainCell<Held<TextMeshPro>> = MainCell::new(Held::new(TextMeshPro::NULL));
fn banner(s: EndGameManager, grows: bool) {
    let c = BUG.def.color;
    BANNER.set(winners::line(s, below(s), if grows { 0.05 } else { 0.7 }, &tr("uc.ui.bug.win_banner"), if grows { c.alpha(0.0) } else { c }));
}
/// What The Other Roles would have written about the robbed team.
fn robbed_line(s: EndGameManager, reason: i32) -> TextMeshPro {
    let (key, c) = match GameOverReason(reason) {
        GameOverReason::ImpostorByKill => ("kill", Color::RED),
        GameOverReason::ImpostorBySabotage => ("sabotage", Color::RED),
        GameOverReason::ImpostorByVote => ("vote", Color::RED),
        GameOverReason::ImpostorDisconnect => ("disconnect", Color::RED),
        GameOverReason::HumansByTask => ("tasks", Color::WHITE),
        GameOverReason::HumansByVote | GameOverReason::HumansDisconnect => ("no_killers", Color::WHITE),
        GameOverReason(TEAM_JACKAL) => ("jackal", Jackal::color()),
        _ => return TextMeshPro::NULL,
    };
    winners::banner(s, &tr(&format!("uc.ui.bug.fake_{key}")), c)
}
fn take_over(s: EndGameManager, bug: CachedPlayerData, on: bool) {
    let bean = podium(s, bug);
    banner(s, on);
    paint_bar(s, BUG.def.color);
    let mine = bug.IsYou();
    let id = if mine { StringNames::Victory } else { StringNames::Defeat };
    let word = TranslationController::InstanceRaw().live().map_or_else(|| if mine { "Victory" } else { "Defeat" }.into(), |t| t.GetString_StringNames_Array(id, Arr::NULL).to_string());
    if on { return start(s, Some(word), bean); }
    if bean.alive() { bean.transform().set_localScale(BEAN); }
    s.WinText().set_text(word);
    s.WinText().set_color(if mine { BUG.def.color } else { Color::from(Palette::ImpostorRed()) });
}
fn podium(s: EndGameManager, bug: CachedPlayerData) -> PoolablePlayer {
    for p in s.all_in_children::<PoolablePlayer>(false).iter() { UObject::Destroy(p.gameObject()); }
    let Some(prefab) = s.PlayerPrefab().live() else { return PoolablePlayer::NULL };
    let p = game::instantiate(prefab, s.transform());
    p.transform().set_localPosition(v3(0.0, FloatRange::SpreadToEdges_Single_Single_Int32_Int32(-1.125, 0.0, 0, 8), -8.0) * 0.9);
    p.transform().set_localScale(Vector3::ZERO);
    p.SetFlipX(true);
    p.UpdateFromPlayerOutfit(bug.Outfit(), PlayerMaterial_MaskType::None, bug.IsDead(), true, Delegate::NULL, false);
    if let Some(name) = p.cosmetics().live().and_then(|c| c.nameText().live()) {
        name.set_color(Color::WHITE);
        name.transform().set_localScale(v3(1.0 / BEAN.x, 1.0 / BEAN.y, 1.0));
        name.transform().set_localPosition(name.transform().localPosition().with_z(-15.0));
        name.set_text(format!("{}\n{}", bug.PlayerName(), Helpers::cs(BUG.def.color, &BUG.name())));
    }
    p
}

// ---- the broken picture

struct Broken {
    screen: Gc<EndGameManager>, pixels: Pixels, bean: Gc<PoolablePlayer>,
    /// What the big word says or turns into, and in which order its letters come.
    word: Vec<char>, turn: Vec<usize>, turning: bool,
    at: Vector3, from: f32, next: f32, wipe: f32,
}
static BROKEN: MainCell<RefCell<Option<Broken>>> = MainCell::new(RefCell::new(None));
static DICE: MainCell<Dice> = MainCell::new(Dice::new());

fn start(s: EndGameManager, word: Option<String>, bean: PoolablePlayer) {
    DICE.stir();
    let layer = GameObject::named("BugGlitchCanvas");
    layer.transform().SetParent_Transform_Boolean(s.transform(), false);
    let c = layer.add::<Canvas>();
    c.set_renderMode(RenderMode::ScreenSpaceOverlay);
    c.set_sortingOrder(999);
    let turning = word.is_some();
    let word: Vec<char> = word.unwrap_or_else(|| s.WinText().text().to_string()).chars().collect();
    let mut turn: Vec<usize> = (0..word.len()).collect();
    for i in (1..turn.len()).rev() { turn.swap(i, DICE.below(i + 1)); }
    let t = engine::time();
    s.WinText().set_richText(true);
    *BROKEN.borrow_mut() = Some(Broken { screen: Gc::new(s), pixels: Pixels::new(layer, 128, 72), bean: Gc::new(bean), word, turn, turning, at: s.WinText().transform().localPosition(), from: t, next: t + DICE.between(0.1, 0.5), wipe: 0.0 });
    BREAK.wake();
    GLITCH.play(0.8);
}
il2::every_frame! { BREAK @4; {
    let mut b = BROKEN.borrow_mut();
    let Some(x) = b.as_mut() else { return };
    if !x.screen.get().alive() { *b = None; return; }
    stay();
    x.frame(engine::time());
} }
fn any_color() -> Color { Color::rgb(DICE.unit(), DICE.unit(), DICE.unit()) }
fn colored(into: &mut String, c: char) { let k = Color32::from(any_color()); let _ = write!(into, "<color=#{:02X}{:02X}{:02X}>{c}</color>", k.r, k.g, k.b); }
/// No angle brackets, they would open a tag.
fn any_char() -> char { loop { let c = DICE.from(33, 127) as u8 as char; if c != '<' && c != '>' { return c; } } }
fn hue(h: f32) -> Color { let f = |n: f32| { let k = (n + h * 6.0) % 6.0; 1.0 - 0.7 * k.min(4.0 - k).clamp(0.0, 1.0) }; Color::rgb(f(5.0), f(3.0), f(1.0)) }

impl Broken {
    fn frame(&mut self, t: f32) {
        let (s, age) = (*self.screen, t - self.from);
        // wild for three seconds, then it calms down to a rest that stays
        let wild = if age < 3.0 { 1.0 } else { fx::lerp(1.0, 0.22, (age - 3.0) / 2.0) };
        paint_bar(s, hue(1.0 - ((t * 0.4) % 2.0 - 1.0).abs()));
        if self.bean.alive() {
            let p = (age / 0.25).min(1.0);
            self.bean.transform().set_localScale(BEAN * (1.0 - (1.0 - p) * (1.0 - p)));
            if p >= 1.0 { self.bean.set(PoolablePlayer::NULL); }
        }
        let Some(win) = s.WinText().live() else { return };
        if self.turning {
            let there = (age / MORPH * self.word.len() as f32) as usize;
            self.turning = age < MORPH;
            let mut text = String::new();
            for (c, turn) in self.word.iter().zip(&self.turn) { if !self.turning || *turn < there { text.push(*c); } else { colored(&mut text, any_char()); } }
            win.set_text(text);
            win.transform().set_localPosition(self.at);
        }
        if t > self.next {
            self.next = t + DICE.between(0.2, 0.5) / wild;
            let mut what = DICE.from(0, 6);
            // the calmer it is, the rarer are the hard ones
            if !DICE.chance(wild) { what = what.max(4); }
            if what < 2 { self.stripe(t); }
            if !self.turning {
                let wrong = match what { 0..=2 => 1.0, 3 => 0.5, _ => 0.0 };
                let mut text = String::new();
                for c in &self.word { colored(&mut text, if DICE.chance(wrong) { any_char() } else { *c }); }
                win.set_text(text);
                win.transform().set_localPosition(self.at);
            }
        }
        if self.wipe > 0.0 && t > self.wipe { self.wipe = 0.0; self.pixels.px.fill(Color32::default()); self.pixels.show(); }
        win.set_color(if DICE.chance(0.015 * wild) { any_color() } else { Color::WHITE });
        if let Some(b) = BANNER.get().live() {
            let p = (age / 0.35).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - p) * (1.0 - p);
            let c = BUG.def.color;
            let off = |v: f32| (v + DICE.between(-0.3, 0.3)).clamp(0.0, 1.0);
            b.set_color(if DICE.chance(0.02 * wild) { Color::rgb(off(c.r), off(c.g), off(c.b)) } else { c }.alpha(ease));
            let k = fx::lerp(0.05, 0.7, ease);
            b.transform().set_localScale(v3(k, k, 1.0));
            b.transform().set_position(below(s));
        }
    }
    /// A dark band across the picture.
    fn stripe(&mut self, t: f32) {
        let p = &mut self.pixels;
        p.px.fill(Color32::default());
        let (from, high) = (DICE.below(p.h - 8), DICE.from(4, 12) as usize);
        self.wipe = t + DICE.between(0.08, 0.2);
        let g = DICE.from(20, 60) as u8;
        for row in p.px.chunks_mut(p.w).skip(from).take(high) { row.fill(Color32 { r: g, g, b: g, a: 180 }); }
        p.show();
        GLITCH.play(0.18);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn colors() {
        let near = |h: f32, to: [f32; 3]| { let c = super::hue(h); [c.r, c.g, c.b].iter().zip(to).all(|(a, b)| (a - b).abs() < 0.001) };
        assert!(near(0.0, [1.0, 0.3, 0.3]) && near(1.0 / 3.0, [0.3, 1.0, 0.3]) && near(0.5, [0.3, 1.0, 1.0]));
        assert_eq!((super::stolen(23), super::stolen(31), super::stolen(3), super::stolen(32)), (Some(3), Some(11), None, None));
    }
}
