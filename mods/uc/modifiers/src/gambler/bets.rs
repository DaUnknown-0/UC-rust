//! What can be bet on and how a bet ends. No game in here.
use std::collections::BTreeMap;

/// The numbers travel in the messages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On { SomeoneEjected, KillInWindow, NoKill, NoVote, Votes, Tie, DeadlySabotage, Tasks, Survives, ReporterEjected, Ejected, Unanimous, ManyKills, DiesNext }
pub struct Rule { pub on: On, pub tier: u8, pub needs_target: bool, pub at_vote: bool, pub key: &'static str }
const fn rule(on: On, tier: u8, needs_target: bool, at_vote: bool, key: &'static str) -> Rule { Rule { on, tier, needs_target, at_vote, key } }
/// Settled when the votes are counted (`at_vote`) or when the next meeting begins.
pub const RULES: [Rule; 14] = [
    rule(On::SomeoneEjected, 1, false, true, "someone_ejected"),
    rule(On::KillInWindow, 2, false, false, "kill_in_window"),
    rule(On::NoKill, 2, false, false, "no_kill"),
    rule(On::NoVote, 1, true, true, "no_vote"),
    rule(On::Votes, 3, true, true, "n_votes"),
    rule(On::Tie, 3, false, true, "tie"),
    rule(On::DeadlySabotage, 3, false, false, "deadly_sabotage"),
    rule(On::Tasks, 4, true, false, "n_tasks"),
    rule(On::Survives, 1, true, false, "survives"),
    rule(On::ReporterEjected, 4, false, true, "reporter_ejected"),
    rule(On::Ejected, 5, true, true, "target_ejected"),
    rule(On::Unanimous, 5, false, true, "unanimous"),
    rule(On::ManyKills, 5, false, false, "many_kills"),
    rule(On::DiesNext, 6, true, false, "who_dies_next"),
];
pub const NOBODY: u8 = 255;
#[derive(Clone, Copy, Debug)]
pub struct Bet { pub id: u8, pub on: u8, pub target: u8, pub placed: f32, pub settled: bool }
impl Bet { pub fn rule(&self) -> &'static Rule { &RULES[self.on as usize] } }
/// `Void`: it could not be decided, nothing happens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End { Won, Lost, Void }
fn end(won: bool) -> End { if won { End::Won } else { End::Lost } }

/// What the host saw since the last meeting. Times in seconds.
#[derive(Default)]
pub struct Seen { pub kills: Vec<f32>, pub deaths: Vec<(u8, f32)>, pub sabotages: Vec<f32>, pub tasks: BTreeMap<u8, Vec<f32>> }
impl Seen {
    pub fn died(&mut self, player: u8, t: f32) { if !self.deaths.iter().any(|d| d.0 == player) { self.deaths.push((player, t)); } }
}
/// At the start of a meeting. `window`: seconds of the bet on a kill, `tasks`: how many, `lives`: is this player there and alive.
pub fn after_round(b: &Bet, s: &Seen, now: f32, window: f32, tasks: usize, lives: impl Fn(u8) -> bool) -> End {
    let since = |l: &[f32]| l.iter().filter(|t| **t >= b.placed).count();
    match b.rule().on {
        On::KillInWindow => if s.kills.iter().any(|t| *t >= b.placed && *t <= b.placed + window) { End::Won } else if now - b.placed < window { End::Void } else { End::Lost },
        On::NoKill => end(since(&s.kills) == 0),
        On::DeadlySabotage => end(since(&s.sabotages) > 0),
        On::ManyKills => end(since(&s.kills) > 2),
        On::Tasks => end(s.tasks.get(&b.target).is_some_and(|l| since(l) >= tasks)),
        On::Survives => end(lives(b.target)),
        On::DiesNext => s.deaths.iter().find(|d| d.1 >= b.placed).map_or(End::Void, |d| end(d.0 == b.target)),
        _ => End::Void,
    }
}

const SKIP: u8 = 253;
fn real(vote: u8) -> bool { ![252, 254, 255].contains(&vote) }
/// The votes of a meeting without that of the Gambler: he must not decide his own bet.
pub struct Poll { cards: Vec<(u8, u8)>, all: Vec<(u8, u8)>, counts: BTreeMap<u8, i32>, swap: Option<(u8, u8)> }
impl Poll {
    /// `cards`: (player, whom he voted for). `mayor`: whose vote counts twice. `swap`: the two the Swapper exchanged.
    pub fn new(cards: Vec<(u8, u8)>, gambler: u8, mayor: Option<u8>, swap: Option<(u8, u8)>) -> Poll {
        let all = cards.clone();
        let cards: Vec<(u8, u8)> = cards.into_iter().filter(|c| c.0 != gambler).collect();
        let mut counts = BTreeMap::new();
        for (who, vote) in &cards { if real(*vote) && *vote != SKIP { *counts.entry(*vote).or_insert(0) += if mayor == Some(*who) { 2 } else { 1 }; } }
        if let Some((a, b)) = swap {
            let (x, y) = (counts.remove(&a), counts.remove(&b));
            if let Some(y) = y { counts.insert(a, y); }
            if let Some(x) = x { counts.insert(b, x); }
        }
        Poll { cards, all, counts, swap }
    }
    fn unanimous(&self, gambler: u8) -> End {
        let voters = self.cards.iter().filter(|c| real(c.1)).count();
        if voters == 0 { return End::Void; }
        let Some((who, _)) = self.counts.iter().fold(None, |best: Option<(u8, i32)>, (p, n)| if best.is_none_or(|b| *n > b.1) { Some((*p, *n)) } else { best }) else { return End::Lost };
        // his own vote for somebody else does not break it
        let own = self.all.iter().find(|c| c.0 == who).filter(|_| who != gambler).is_some_and(|c| c.1 != who && real(c.1));
        let meant = match self.swap { Some((a, b)) if who == a => b, Some((a, b)) if who == b => a, _ => who };
        let agree = self.cards.iter().filter(|c| c.1 == meant).count();
        end(agree > 0 && agree + own as usize >= voters)
    }
}
/// When the votes are counted. `votes`: how many, `reporter`: who found the body, NOBODY for the button.
pub fn after_vote(b: &Bet, p: &Poll, exiled: Option<u8>, tie: bool, votes: i32, reporter: u8, gambler: u8) -> End {
    match b.rule().on {
        On::SomeoneEjected => end(exiled.is_some()),
        On::Tie => end(tie),
        On::Ejected => end(exiled == Some(b.target)),
        On::NoVote => end(!p.counts.contains_key(&b.target)),
        On::Votes => end(p.counts.get(&b.target).is_some_and(|n| *n >= votes)),
        On::ReporterEjected => if reporter == NOBODY { End::Void } else { end(exiled == Some(reporter)) },
        On::Unanimous => p.unanimous(gambler),
        _ => End::Void,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bet(on: On, target: u8) -> Bet { Bet { id: 0, on: RULES.iter().position(|r| r.on == on).unwrap() as u8, target, placed: 100.0, settled: false } }
    #[test]
    fn rules_stand_where_their_number_says() { for (i, r) in RULES.iter().enumerate() { assert_eq!(r.on as usize, i); } }
    #[test]
    fn bets_on_the_round() {
        let s = Seen { kills: vec![90.0, 120.0, 140.0, 141.0], deaths: vec![(3, 90.0), (4, 120.0)], sabotages: vec![99.0], tasks: BTreeMap::from([(5, vec![50.0, 101.0, 102.0])]) };
        let at = |on, target, now| after_round(&bet(on, target), &s, now, 30.0, 2, |p| p == 5);
        assert_eq!(at(On::KillInWindow, 255, 110.0), End::Won);
        assert_eq!(at(On::NoKill, 255, 150.0), End::Lost);
        assert_eq!(at(On::DeadlySabotage, 255, 150.0), End::Lost);
        assert_eq!(at(On::ManyKills, 255, 150.0), End::Won);
        assert_eq!((at(On::Tasks, 5, 150.0), at(On::Tasks, 6, 150.0)), (End::Won, End::Lost));
        assert_eq!((at(On::Survives, 5, 150.0), at(On::Survives, 6, 150.0)), (End::Won, End::Lost));
        assert_eq!((at(On::DiesNext, 4, 150.0), at(On::DiesNext, 3, 150.0)), (End::Won, End::Lost));
        let quiet = Seen::default();
        let at = |on, now| after_round(&bet(on, 1), &quiet, now, 30.0, 2, |_| true);
        assert_eq!((at(On::KillInWindow, 120.0), at(On::KillInWindow, 130.0), at(On::DiesNext, 500.0), at(On::NoKill, 500.0)), (End::Void, End::Lost, End::Void, End::Won));
    }
    #[test]
    fn bets_on_the_vote() {
        // 9 is the Gambler, 2 the Mayor
        let p = Poll::new(vec![(1, 4), (2, 4), (3, 253), (4, 255), (9, 5)], 9, Some(2), None);
        let at = |on, target, exiled| after_vote(&bet(on, target), &p, exiled, false, 3, 255, 9);
        assert_eq!((at(On::Votes, 4, None), at(On::Votes, 5, None), at(On::NoVote, 5, None), at(On::NoVote, 4, None)), (End::Won, End::Lost, End::Won, End::Lost));
        assert_eq!((at(On::Unanimous, 255, Some(4)), at(On::Ejected, 4, Some(4)), at(On::Ejected, 4, None), at(On::ReporterEjected, 255, Some(4))), (End::Lost, End::Won, End::Lost, End::Void));
        // everybody against 4, who votes for somebody else
        let p = Poll::new(vec![(1, 4), (2, 4), (4, 1), (9, 253)], 9, None, None);
        assert_eq!(p.unanimous(9), End::Won);
        // the Swapper turns 4 into 1
        let p = Poll::new(vec![(1, 255), (2, 4), (3, 4)], 9, None, Some((4, 1)));
        assert_eq!((p.counts.get(&1), p.counts.get(&4), p.unanimous(9)), (Some(&2), None, End::Won));
        assert_eq!(Poll::new(vec![(1, 255)], 9, None, None).unanimous(9), End::Void);
        assert_eq!(Poll::new(vec![(1, 253)], 9, None, None).unanimous(9), End::Lost);
    }
}
