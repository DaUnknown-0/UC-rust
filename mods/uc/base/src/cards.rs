//! Buttons on the cards of a meeting: copies of the red cross, beside the names.
//! ```ignore
//! static GAVELS: Cards = Cards::new("JudgeGavel");
//! GAVELS.put(card, cards::place(false), sprite, 0.95, |player| clicked(player));     // when the meeting starts
//! GAVELS.paint(|player| Color::WHITE);
//! ```
//! A button goes when its player dies, all of them when the votes are shown or the local player dies; a new meeting begins with none.
use crate::prelude::*;
use tor::HandleGuesser;

pub struct Cards { name: &'static str, all: MainCell<RefCell<BTreeMap<u8, Gc<SpriteRenderer>>>> }
static USED: MainCell<RefCell<Vec<&'static Cards>>> = MainCell::new(RefCell::new(Vec::new()));
/// Left of the name, one place further in when the Guesser has his button there or `taken`.
pub fn place(taken: bool) -> f32 { if taken || now::me().is_some_and(|m| HandleGuesser::isGuesser(m.PlayerId())) { -0.5 } else { -0.95 } }
/// The cards of the living, without his own.
pub fn others() -> Vec<PlayerVoteArea> {
    let (Some(m), Some(me)) = (MeetingHud::Instance().live(), now::me()) else { return Vec::new() };
    m.playerStates().iter().filter(|c| c.alive() && !c.AmDead() && c.TargetPlayerId() != me.PlayerId() && now::player(c.TargetPlayerId()).is_some_and(net::alive)).collect()
}
impl Cards {
    pub const fn new(name: &'static str) -> Cards { Cards { name, all: MainCell::new(RefCell::new(BTreeMap::new())) } }
    /// `size`: width of the picture compared with the cross. Null keeps the cross.
    pub fn put(&'static self, card: PlayerVoteArea, x: f32, picture: Sprite, size: f32, click: impl Fn(u8) + 'static) { self.put_as(card.TargetPlayerId(), card, x, picture, size, click) }
    /// Under another number than that of the card, for the button that skips (253).
    pub fn put_as(&'static self, player: u8, card: PlayerVoteArea, x: f32, picture: Sprite, size: f32, click: impl Fn(u8) + 'static) {
        let Some(cross) = card.Buttons().live().and_then(|b| b.transform().Find("CancelButton").live()) else { return };
        let go = game::instantiate(cross.gameObject(), card.transform());
        go.set_name(self.name);
        go.transform().set_localPosition(v3(x, 0.03, -1.3));
        let r = go.get::<SpriteRenderer>();
        for o in go.all_in_children::<SpriteRenderer>(true).iter() { if o.alive() && !o.same(r) { o.set_enabled(false); } }
        if picture.alive() {
            let (was, is) = (r.sprite().live().map_or(0.0, |s| s.bounds().extents.x), picture.bounds().extents.x);
            r.set_sprite(picture);
            if was > 0.005 && is > 0.005 { let (s, k) = (go.transform().localScale(), was * size / is); go.transform().set_localScale(v3(s.x * k, s.y * k, 1.0)); }
        }
        r.set_color(Color::WHITE);
        let b = go.get::<PassiveButton>();
        let e = UnityEvent(b.OnClick().0);
        e.RemoveAllListeners();
        e.AddListener(unity_action(move || click(player)));
        self.all.borrow_mut().insert(player, Gc::new(r));
        let mut used = USED.borrow_mut();
        if !used.iter().any(|c| core::ptr::eq(*c, self)) { used.push(self); }
    }
    pub fn any(&self) -> bool { !self.all.borrow().is_empty() }
    pub fn paint(&self, color: impl Fn(u8) -> Color) { for (p, r) in self.all.borrow().iter() { if r.alive() { r.set_color(color(*p)); } } }
    pub fn hide(&self) { for r in self.all.borrow().values() { if r.alive() { r.gameObject().SetActive(false); } } }
    /// Takes them away for good.
    pub fn remove(&self) { for r in self.all.take().values() { if r.alive() { UObject::Destroy(r.gameObject()); } } }
}
il2::every_frame! { TIDY @16; while { !USED.borrow().is_empty() } {
    let meeting = MeetingHud::Instance();
    if !meeting.alive() { for c in USED.take() { c.all.borrow_mut().clear(); } return; }
    let over = now::i_am_dead() || matches!(meeting.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding);
    for c in USED.borrow().iter() {
        if over { c.hide(); continue; }
        for (p, r) in c.all.borrow().iter() { if r.alive() && *p < 252 && r.gameObject().activeSelf() && !now::player(*p).is_some_and(net::alive) { r.gameObject().SetActive(false); } }
    }
} }
#[cfg(debug_assertions)]
/// Who has voted for whom.
fn said(m: MeetingHud) -> String { m.playerStates().iter().map(|a| format!("{}>{}", a.TargetPlayerId(), a.VotedFor())).collect::<Vec<_>>().join(" ") }
il2::on_test! {
    // meet: calls a meeting. vote <player or 253>: everybody votes for him. proceed: the meeting closes, in a local game the host has to press it.
    "meet" => |_| { if let Some(m) = now::me() { m.CmdReportDeadBody(NetworkedPlayerInfo::NULL); } String::new() };
    "vote" => |a| {
        let (Some(m), Some(to)) = (MeetingHud::Instance().live(), a.first().and_then(|i| i.parse().ok())) else { return "no meeting".into() };
        let before = (m.state(), said(m));
        for a in m.playerStates().iter() { a.UnsetVote(); }   // the bots of the probe vote on their own
        for p in now::players() { if net::alive(p) { m.CastVote(p.PlayerId(), to); } }
        format!("{:?}, before {:?} {}, now {}", m.state(), before.0, before.1, said(m))
    };
    "proceed" => |_| { let Some(m) = MeetingHud::Instance().live() else { return "no meeting".into() }; m.HandleProceed(); format!("{:?}", m.state()) };
    // card <player>: clicks our button on his card; without a player: what is there
    "card" => |a| {
        let cards: Vec<_> = USED.borrow().iter().flat_map(|c| c.all.borrow().iter().map(|(p, r)| (c.name, *p, Gc::new(r.get()))).collect::<Vec<_>>()).filter(|(_, _, r)| r.alive()).collect();
        let list = cards.iter().map(|(n, p, r)| format!("{n}:{p}{}", if r.gameObject().activeInHierarchy() { "" } else { "(hidden)" })).collect::<Vec<_>>().join(" ");
        if let Some(id) = a.first().and_then(|i| i.parse::<u8>().ok()) { if let Some((_, _, r)) = cards.iter().find(|(_, p, _)| *p == id) { UnityEvent(r.gameObject().get::<PassiveButton>().OnClick().0).Invoke(); } }
        format!("{list} state {:?}", MeetingHud::Instance().live().map(|m| m.state()))
    };
}
