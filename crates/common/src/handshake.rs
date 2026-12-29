//! Who in the lobby has a mod, in the same build. For every mod whose rules each client has to carry out by itself.
//! ```ignore
//! pub static LOBBY: Handshake = Handshake::new(Plan { guid: GUID, version: VERSION, column: "Unknown's", name: "Unknown's Collection", tag: "UC", module: 191,
//!     send: |write| rpc::send(191, write), texts: "uc.lobby.", needed: any_role_is_on });
//! rpc::register(191, |r, sender| LOBBY.receive(r, sender));
//! LOBBY.open();
//! if LOBBY.everyone() { .. }              // cheap, asked in every frame
//! ```
//! Everybody says his version when he comes in and when somebody joins, and again as long as somebody has not answered. While `needed()` and
//! not all have the mod, the host reads a warning in the lobby and cannot start. Texts below `texts`: missing_mod, older_mod, newer_mod,
//! modified_mod ({0} name, {1} version), role_enabled_warning, start_blocked.
//! On the wire: major, minor, build, own client id, 16 bytes that tell builds apart. The C# mods say the id of their DLL there.
use super::loc::{tr, trf};
use super::now;
use game::*;
use il2::host::{self, set_data};
use il2::prelude::*;

type Guid = [u8; 16];
type Write<'a> = &'a dyn Fn(MessageWriter);
/// `column`: short name in the combined check of all mods.
pub struct Plan { pub guid: &'static str, pub version: super::version::Version, pub column: &'static str, pub name: &'static str, pub tag: &'static str, pub module: u8, pub send: fn(Write), pub texts: &'static str, pub needed: fn() -> bool }
pub struct Handshake { plan: Plan, s: MainCell<State> }
#[derive(Clone, Copy)]
struct Peer { client: i32, version: [i32; 3], build: Guid }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict { Missing, Older, Newer, Modified, Same }
struct State {
    peers: RefCell<Vec<Peer>>, sent: Cell<bool>, again: Again, news: Cell<bool>,
    /// The answer of `everyone`, and until when it stands
    asked: Cell<(f32, bool)>, build: Cell<Option<Guid>>, warn_at: Cell<f32>, warn: Cell<bool>,
}
static ALL: MainCell<RefCell<Vec<&'static Handshake>>> = MainCell::new(RefCell::new(Vec::new()));
fn each(f: impl Fn(&'static Handshake)) { let mut i = 0; loop { let Some(h) = ALL.borrow().get(i).copied() else { return }; f(h); i += 1; } }
const REFRESH: f32 = 0.25;

/// Says a thing again to those who have not answered: every 2 seconds, five times per arrival. A player without the mod costs a handful
/// of small messages and then nothing.
pub struct Again { left: Cell<u8>, at: Cell<f32> }
impl Again {
    pub const fn new() -> Self { Again { left: Cell::new(0), at: Cell::new(0.0) } }
    pub fn arm(&self) { self.left.set(5); self.at.set(0.0); }
    pub fn due(&self) -> bool { self.left.get() > 0 && engine::real_time() >= self.at.get() && now::me().is_some() }
    pub fn used(&self) { self.left.set(self.left.get().saturating_sub(1)); self.at.set(engine::real_time() + 2.0); }
    pub fn stop(&self) { self.left.set(0); }
}

impl Handshake {
    pub const fn new(plan: Plan) -> Self {
        Handshake { plan, s: MainCell::new(State { peers: RefCell::new(Vec::new()), sent: Cell::new(false), again: Again::new(), news: Cell::new(true), asked: Cell::new((f32::MIN, false)), build: Cell::new(None), warn_at: Cell::new(0.0), warn: Cell::new(false) }) }
    }
    pub fn open(&'static self) { ALL.borrow_mut().push(self) }
    fn mine(&self) -> [i32; 3] { let v = self.plan.version.0; [v[0], v[1], v[2]] }
    /// The same for every Rust build of a version, all four numbers of it.
    fn build(&self) -> Guid {
        self.s.build.get().unwrap_or_else(|| { let mut g = [0; 16]; g.copy_from_slice(&kit::sha256(format!("{} native {:?}", self.plan.name, self.plan.version.0).as_bytes())[..16]); self.s.build.set(Some(g)); g })
    }
    fn share(&self) {
        let Some(c) = now::client().filter(|_| super::rpc::can_send()) else { return };
        let build = self.build();
        (self.plan.send)(&|w| { for v in self.mine() { w.Write_Byte(v as u8); } w.WritePacked(c.ClientId()); for b in build { w.Write_Byte(b); } });
        self.keep(Peer { client: c.ClientId(), version: self.mine(), build });
    }
    /// The version belongs to whoever sent the message, whatever client id he writes into it.
    pub fn receive(&self, r: MessageReader, sender: PlayerControl) {
        let read = |p: &mut super::payload::Payload| -> super::payload::Res<([i32; 3], Guid)> {
            let version = [p.byte()?, p.byte()?, p.byte()?].map(i32::from);
            p.packed()?;
            let mut build = [0; 16];
            for b in &mut build { *b = p.byte()?; }
            Ok((version, build))
        };
        let Ok((version, build)) = super::payload::Payload::peek(r).and_then(|mut p| read(&mut p)) else { return };
        if sender.alive() { self.keep(Peer { client: sender.OwnerId(), version, build }); }
    }
    fn keep(&self, p: Peer) {
        let mut l = self.s.peers.borrow_mut();
        l.retain(|x| x.client != p.client);
        l.push(p);
        self.s.news.set(true);
        self.s.asked.set((f32::MIN, false));
        self.s.warn_at.set(0.0);
    }
    fn judge(&self, p: Option<Peer>) -> Verdict {
        let Some(p) = p else { return Verdict::Missing };
        match self.mine().cmp(&p.version) { std::cmp::Ordering::Greater => Verdict::Older, std::cmp::Ordering::Less => Verdict::Newer, _ if p.build != self.build() => Verdict::Modified, _ => Verdict::Same }
    }
    /// Everybody else who has a character.
    fn others(&self, mut f: impl FnMut(ClientData, Verdict, Option<Peer>)) {
        let Some(c) = now::client() else { return };
        for x in c.allClients().iter().filter(|x| !x.is_null() && x.Id() != c.ClientId() && x.Character().alive()) {
            let p = self.s.peers.borrow().iter().find(|p| p.client == x.Id()).copied();
            f(x, self.judge(p), p);
        }
    }
    /// All clients run this mod in this build. True when alone.
    pub fn everyone(&self) -> bool {
        let t = engine::unscaled_time();
        if t >= self.s.asked.get().0 {
            let mut all = true;
            let r = guard(std::panic::AssertUnwindSafe(|| self.others(|_, v, _| all &= v == Verdict::Same)));
            self.s.asked.set((t + REFRESH, all && r.is_ok()));
        }
        self.s.asked.get().1
    }
    fn text(&self, key: &str) -> String { tr(&format!("{}{key}", self.plan.texts)) }
    /// One line for everybody without this build.
    pub fn mismatch(&self) -> String {
        let mut out = String::new();
        self.others(|x, v, p| {
            let key = match v { Verdict::Same => return, Verdict::Missing => "missing_mod", Verdict::Older => "older_mod", Verdict::Newer => "newer_mod", Verdict::Modified => "modified_mod" };
            let version = p.map(|p| p.version.map(|n| n.to_string()).join(".")).unwrap_or_default();
            out += &format!("<color=#FF0000FF>{}</color>", trf(&format!("{}{key}", self.plan.texts), &[&super::people::name(x.Character()), &version]));
        });
        out
    }
    fn publish(&self) {
        let rows: Vec<(i32, String)> = self.s.peers.borrow().iter().map(|p| {
            let code = match self.judge(Some(*p)) { Verdict::Older => "old", Verdict::Newer => "new", Verdict::Modified => "mod", _ => "ok" };
            (p.client, format!("{code}\u{1f}{}", p.version.map(|n| n.to_string()).join(".")))
        }).collect();
        board(self.plan.guid, self.plan.column, &rows);
    }
    fn lobby(&self, screen: GameStartManager) {
        let s = &*self.s;
        if !s.sent.get() && now::me().is_some() { s.sent.set(true); self.share(); }
        // whoever was still on the end screen when we spoke, or cleared his list after it, hears it again
        if s.again.due() { let mut missing = false; self.others(|_, v, _| missing |= v == Verdict::Missing); if missing { s.again.used(); self.share(); } else { s.again.stop(); } }
        if s.news.replace(false) { self.publish(); }
        if !now::am_host() || screen.startState() == GameStartManager_StartingStates::Countdown { return; }
        let t = engine::unscaled_time();
        if t >= s.warn_at.get() { s.warn_at.set(t + REFRESH); s.warn.set((self.plan.needed)() && !self.everyone()); }
        if s.warn.get() { self.warn(screen); }
    }
    fn warn(&self, screen: GameStartManager) { show(screen, self.plan.name, || format!("<color=#FFA500FF>{}</color>", self.text("role_enabled_warning"))); }
}
const REGISTRY: &str = "TORMods.Handshake.Registry";
/// The column of a mod in the check of Forgotten Fixes, "TORMods.Handshake.<guid>.status": client id to verdict (ok, old, new, mod), 0x1F, version.
pub fn board(guid: &str, column: &str, rows: &[(i32, String)]) {
    let d = thunk!("new|System.Collections.Generic.Dictionary{int,string}|" => Managed);
    for (client, text) in rows { thunk!("call|System.Collections.Generic.Dictionary{int,string}|set_Item" => (), &d => &Managed, *client => i32, Str::new(text) => Str); }
    set_data(&format!("TORMods.Handshake.{guid}.name"), &Managed::text(column));
    set_data(&format!("TORMods.Handshake.{guid}.status"), &d);
    let all = host::data(REGISTRY).as_text().unwrap_or_default();
    if !all.split(',').any(|g| g == guid) { set_data(REGISTRY, &Managed::text(&if all.is_empty() { guid.into() } else { format!("{all},{guid}") })); }
}
/// Takes the column away.
pub fn unlist(guid: &str) {
    let all = host::data(REGISTRY).as_text().unwrap_or_default();
    set_data(REGISTRY, &Managed::text(&all.split(',').filter(|g| !g.is_empty() && *g != guid).collect::<Vec<_>>().join(",")));
    set_data(&format!("TORMods.Handshake.{guid}.status"), &Managed::NULL);
}
/// A warning on the lobby screen, below what The Other Roles writes there. Nothing happens while the text already names `mark`.
pub fn show(screen: GameStartManager, mark: &str, line: impl FnOnce() -> String) {
    let Some(label) = screen.GameStartText().live() else { return };
    let before = label.text().to_string();
    if before.contains(mark) { return; }
    let line = line();
    label.set_text(if before.is_empty() { line } else { format!("{before}\n{line}") });
    if let Some(cam) = Camera::main().live() {
        let p = cam.ViewportToWorldPoint(v3(0.0, 1.0, 10.0));
        label.transform().set_position(v3(p.x + 0.7, p.y - 0.5, label.transform().position().z));
    }
    label.set_alignment(TextAlignmentOptions::TopLeft);
    label.rectTransform().set_pivot(v2(0.0, 1.0));
    screen.GameStartTextParent().SetActive(true);
}

fn some() -> bool { !ALL.borrow().is_empty() }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { some() } postfix @HIGH {
    each(|h| { h.s.peers.borrow_mut().clear(); h.s.news.set(true); h.s.asked.set((f32::MIN, false)); h.s.sent.set(false); h.s.again.arm(); });
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); when { some() } postfix { each(|h| { h.s.again.arm(); h.share(); }); } }
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); when { some() } postfix { each(|h| { h.s.sent.set(false); h.s.again.arm(); }); } }
// after The Other Roles, which writes its own text into the label in every frame
patch! { TICK = GameStartManager::M_Update, (this: GameStartManager); when { some() } postfix @LOW { each(|h| h.lobby(this)); } }
patch! { START = GameStartManager::M_BeginGame, (this: GameStartManager); when { some() } prefix {
    // one reason at a time
    if !now::am_host() || il2::hook::skipped() { return Run; }
    let l = ALL.borrow().clone();
    let Some(h) = l.into_iter().find(|h| (h.plan.needed)() && !h.everyone()) else { return Run };
    if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(&*h.text("start_blocked")); }
    info!("[{}] start blocked, not everybody has the same version: {}", h.plan.tag, h.mismatch().replace('\n', " "));
    Skip
} }
