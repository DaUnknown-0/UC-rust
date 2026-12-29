//! The four hats of this mod in the wardrobe of The Other Roles: Virus, Werbetafel, Werewolf, Monster Hunter. Each is a loop of 16 pictures;
//! the ones drawn as a whole body get walk pictures in step with the run animation of the game. The two role costumes cannot be worn while
//! their role may be in the round.
use crate::online;
use uc_base::prelude::*;
use uc_base::{art::ART, looks::{HUNTER_HAT, WEREWOLF_HAT}, opt, role::by_key};
use common::now;
use il2::task;
use std::path::PathBuf;
use tor::{CustomHat, CustomHatManager, List_CustomHat, List_Str};

const NO_HAT: &str = "hat_NoHat";
const LOOP: usize = 16;
const WALK: usize = 12;
const FPS: f32 = 10.0;
/// Names of the pictures: `hats.<key>_1.png`, `<key>_walk_1.png`, `<key>_back_walk_1.png`. On the disk of The Other Roles: `UC_<file>.png`.
struct Hat {
    name: &'static str, key: &'static str, file: &'static str, id: &'static str,
    back: bool, climb: bool, walk: bool, back_walk: bool,
    /// The loop is the layer behind the player, and the writing on it is never mirrored.
    board: bool,
    made: MainCell<Made>, pictures: MainCell<Pictures>,
}
#[derive(Clone, Copy, PartialEq)]
enum Is { Out, Coming, There, Broken }
struct Made { registered: Cell<bool>, has_back: Cell<bool>, data: Held<HatData>, view: Held<HatViewData> }
struct Pictures { state: Cell<Is>, seen: Cell<bool>, list: RefCell<Vec<Gc<Sprite>>>, still_back: Held<Sprite> }
const fn hat(name: &'static str, key: &'static str, file: &'static str, id: &'static str, [back, climb, walk, back_walk, board]: [bool; 5]) -> Hat {
    Hat {
        name, key, file, id, back, climb, walk, back_walk, board,
        made: MainCell::new(Made { registered: Cell::new(false), has_back: Cell::new(false), data: Held::new(HatData::NULL), view: Held::new(HatViewData::NULL) }),
        pictures: MainCell::new(Pictures { state: Cell::new(Is::Out), seen: Cell::new(false), list: RefCell::new(Vec::new()), still_back: Held::new(Sprite::NULL) }),
    }
}
static HATS: [Hat; 4] = [
    // back, climb, walk, back_walk, board
    hat("Virus", "virus", "Virus", "hat_Virus", [false, false, true, false, false]),
    hat("Werbetafel", "werbetafel", "Werbetafel", "hat_Werbetafel", [false, true, false, false, true]),
    hat("Werewolf", "werewolf", "Werewolf", WEREWOLF_HAT, [true, true, true, false, false]),
    hat("Monster Hunter", "hunter", "Hunter", HUNTER_HAT, [true, true, true, true, false]),
];
il2::cfg! { PREVIOUS: String = ("Cosmetics", "Last Hat Before Werewolf", "", "Internal: the hat worn before a role-costume hat, restored while that role is enabled."); }

// ---------------------------------------------------------------------------------------------- registration

pub fn folder() -> PathBuf { CustomHatManager::HatsDirectory().to_string().into() }
impl Hat {
    /// Picture of the asset repository and its file in the folder of The Other Roles.
    fn main(&self) -> (String, String) { (format!("hats.{}_1.png", self.key), format!("UC_{}.png", self.file)) }
    fn extra(&self, what: &str) -> (String, String) { (format!("hats.{}_{what}.png", self.key), format!("UC_{}_{what}.png", self.file)) }
    fn files(&self) -> Vec<(String, String)> { [Some(self.main()), self.back.then(|| self.extra("back")), self.climb.then(|| self.extra("climb"))].into_iter().flatten().collect() }
}
/// Writes the picture where The Other Roles reads it, unless it is there already. True when there is one, also an older one.
fn put((from, to): &(String, String)) -> bool {
    let at = folder().join(to);
    let Some(data) = ART.read(from) else {
        let have = at.exists();
        info!("[Hats] {to}: not downloaded yet, {}.", if have { "using the copy in the hats folder" } else { "the hat is available after the next start" });
        return have;
    };
    if std::fs::read(&at).is_ok_and(|old| old == data) { return true; }
    let written = std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&at, data));
    if let Err(e) = &written { warning!("[Hats] could not write {to}: {e}"); }
    written.is_ok()
}
pub fn register() {
    ART.on_arrival(|name| if name.starts_with("hats.") { for f in HATS.iter().flat_map(|h| h.files()) { if f.0 == name { put(&f); } } });
    let list = CustomHatManager::UnregisteredHats();
    for h in &HATS {
        let (main, back, climb) = (h.main(), h.extra("back"), h.extra("climb"));
        if !put(&main) { continue; }
        let (has_back, has_climb) = (h.back && put(&back), h.climb && put(&climb));
        if h.back && !has_back { warning!("[Hats] {}: back sprite missing, only the front is shown.", h.name); }
        if list.to_vec().iter().any(|o| o.Name().is(h.name)) { warning!("[Hats] a hat named '{}' is already registered, ours is skipped.", h.name); continue; }
        let c = CustomHat::new();
        c.set_Name(h.name);
        c.set_Author(common::REPO_OWNER);
        c.set_Package(uc_base::NAME);
        c.set_Resource(&main.1[..]);
        c.set_Adaptive(false);
        c.set_Bounce(!h.board);
        c.set_Behind(has_back || h.board);
        if has_back { c.set_BackResource(&back.1[..]); }
        if has_climb || !h.climb { c.set_ClimbResource(if h.climb { &climb.1[..] } else { &main.1[..] }); }
        list.add(&c);
        h.made.registered.set(true);
        h.made.has_back.set(has_back);
    }
    info!("[Hats] registered {} custom hat(s).", HATS.iter().filter(|h| h.made.registered.get()).count());
}
// Our files are not in the repository of The Other Roles, and a hat without a checksum means "download me" there.
patch_tor! { STRIP = CustomHatManager::M_GenerateDownloadList, (hats: List_CustomHat) -> (files: List_Str); postfix {
    let own: Vec<String> = HATS.iter().flat_map(|h| h.files()).map(|f| f.1).chain(online::files_on_disk()).collect();
    for (i, f) in files.to_vec().iter().enumerate().rev() { if own.iter().any(|o| f.is(o)) { files.remove_at(i); } }
} }
patch_tor! { MADE = CustomHatManager::M_CreateHatBehaviour, (ch: CustomHat, test: bool) -> (made: HatData); postfix {
    if made.alive() { if let Some(h) = HATS.iter().find(|h| h.made.registered.get() && ch.Name().is(h.name)) { h.made.data.set(made); } }
} }

// ---------------------------------------------------------------------------------------------- moving pictures

patch! { MOVE = HatParent::M_LateUpdate, (this: HatParent); postfix {
    let worn = this.Hat();
    if worn.is_null() { return; }
    if let Some(h) = HATS.iter().find(|h| h.made.data.get().same(worn)) { h.show(this); }
} }
impl Hat {
    fn show(&'static self, on: HatParent) {
        let (m, p) = (&*self.made, &*self.pictures);
        p.seen.set(true);
        let (front, back) = (on.FrontLayer(), on.BackLayer());
        if !self.board { follow_head(on, front, back); }
        let drawn = |r: SpriteRenderer| r.alive() && r.enabled();
        let r = if self.board { back } else { front };
        // neither ladder nor body
        if !drawn(r) || m.has_back.get() && !drawn(back) { return; }
        let shown = r.sprite();
        if !shown.alive() { return; }
        if !m.view.get().alive() { m.view.set(CustomHatManager::ViewDataCache().get(&Str::new(self.name)).unwrap_or(HatViewData::NULL)); }
        if let Some(v) = m.view.get().live() { if v.ClimbImage().same(shown) || v.LeftClimbImage().same(shown) { return; } }
        if self.board && r.flipX() { r.set_flipX(false); }
        if p.state.get() != Is::There { if p.state.get() == Is::Out { self.load(); } return; }
        let step = if self.walk { step(on) } else { None };
        let i = step.map_or_else(|| (engine::time() * FPS) as usize % LOOP, |s| LOOP + s);
        let picture = |i: usize| p.list.borrow().get(i).and_then(|s| s.get().live());
        if let Some(s) = picture(i).filter(|s| !s.same(shown)) { r.set_sprite(s); }
        if self.back_walk && back.alive() {
            let now = back.sprite();
            if !p.still_back.get().alive() { p.still_back.set(now); }
            let want = step.map_or_else(|| p.still_back.get().live(), |s| picture(LOOP + WALK + s));
            if let Some(w) = want.filter(|w| !w.same(now)) { back.set_sprite(w); }
        }
    }
    fn names(&self) -> Vec<String> {
        let row = |part: &str, n: usize| (1..=n).map(|i| format!("hats.{}{part}_{i}.png", self.key)).collect::<Vec<_>>();
        [row("", LOOP), if self.walk { row("_walk", WALK) } else { vec![] }, if self.back_walk { row("_back_walk", WALK) } else { vec![] }].concat()
    }
    /// All pictures, one per frame.
    fn load(&'static self) {
        let names = self.names();
        if names.iter().any(|n| ART.waiting(n)) { return; }
        let p = &*self.pictures;
        let Some(paths) = names.iter().map(|n| ART.path(n)).collect::<Option<Vec<_>>>() else { p.state.set(Is::Broken); return warning!("[Hats] {}: a picture is missing, the hat stays still.", self.name) };
        p.state.set(Is::Coming);
        task::spawn(async move {
            let mut l = Vec::with_capacity(paths.len());
            for at in paths {
                let png = kit::work(move || std::fs::read(at)).await;
                let s = match png { Ok(Ok(b)) => picture(&b, true), _ => Sprite::NULL };
                if !s.alive() { p.state.set(Is::Broken); return warning!("[Hats] {}: a picture cannot be read, the hat stays still.", self.name); }
                l.push(Gc::new(s));
                task::next_frame().await;
            }
            *p.list.borrow_mut() = l;
            p.state.set(Is::There);
        });
    }
}
/// A picture with the place a hat has on the head. `small`: compressed, for the ones that move.
pub fn picture(png: &[u8], small: bool) -> Sprite {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, true);
    if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(png), false) { return Sprite::NULL; }
    let (w, h) = (t.width() as f32, t.height() as f32);
    let t = if small { game::blocks::pack(t, true) } else { t.Apply_Boolean_Boolean(false, true); t };
    keep(t);
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, w, h), v2(0.53, 0.575), w * 0.375);
    keep(s);
    s
}
/// The pictures are drawn for a hat on the head (node 0), the game moves the front layer alone.
fn follow_head(on: HatParent, front: SpriteRenderer, back: SpriteRenderer) {
    let sync = on.SpriteSyncNode().live().unwrap_or_else(|| on.get::<SpriteAnimNodeSync>());
    if sync.alive() && sync.NodeId() != 0 { sync.set_NodeId(0); }
    if !front.alive() || !back.alive() || !back.enabled() { return; }
    let t = back.transform();
    let (a, b) = (engine::local_position(front.transform().obj()), engine::local_position(t.obj()));
    if (b.x - a.x).abs() > 0.0005 || (b.y - a.y).abs() > 0.0005 { t.set_localPosition(a.with_z(b.z)); }
}
// for the hats of other mods
il2::on_load! { il2::thunk!("sset|UnknownsCollection.Native|Head" => (), &il2::net_fn!("System.Action{HatParent}", |h: HatParent| { if h.alive() { follow_head(h, h.FrontLayer(), h.BackLayer()) } }) => &il2::prelude::Managed) }
/// Whose head it is on. Looked up again every 2 seconds while there is nobody.
struct Owner { hat: Gc<HatParent>, player: Gc<PlayerControl>, again: f32 }
static OWNERS: MainCell<RefCell<Vec<Owner>>> = MainCell::new(RefCell::new(Vec::new()));
fn owner(hat: HatParent) -> Option<PlayerControl> {
    let mut l = OWNERS.borrow_mut();
    if let Some(o) = l.iter().find(|o| o.hat.same(hat)) { if o.player.alive() || engine::time() < o.again { return o.player.live(); } }
    l.retain(|o| o.hat.alive() && !o.hat.same(hat));
    let player = PlayerControl::from_ptr(hat.GetComponentInParent(il2::obj::type_of::<PlayerControl>(), false).ptr());
    l.push(Owner { hat: Gc::new(hat), player: Gc::new(player), again: engine::time() + 2.0 });
    player.live()
}
/// The picture of the walk that belongs to the run animation of the game right now.
fn step(hat: HatParent) -> Option<usize> {
    let a = owner(hat)?.MyPhysics().live()?.Animations().live()?;
    if !a.IsPlayingRunAnimation() { return None; }
    let t = a.Animator().live()?.m_animator().live()?.GetCurrentAnimatorStateInfo(0).m_NormalizedTime;
    Some((((t - t.floor()) * WALK as f32) as usize).min(WALK - 1))
}
// What nobody wore since the last lobby is given back.
patch! { LOBBY_OPENS = LobbyBehaviour::M_Start, (this: LobbyBehaviour); postfix {
    OWNERS.borrow_mut().clear();
    for p in HATS.iter().map(|h| &*h.pictures) {
        if p.seen.replace(false) || p.state.get() != Is::There { continue; }
        p.state.set(Is::Out);
        for s in p.list.take() { if let Some(s) = s.live() { let t = s.texture(); UObject::Destroy(s); if t.alive() { UObject::Destroy(t); } } }
    }
} }

// ---------------------------------------------------------------------------------------------- costumes of roles

/// The Werewolf may be in the next round, or he is in this one.
fn wolf_about() -> bool {
    let Some(w) = by_key("werewolf") else { return false };
    if w.holder().is_some() { return true; }
    if w.rate.sel() <= 0 { return false; }
    if now::client().is_none_or(|c| c.GameState() == InnerNetClient_GameStates::NotJoined) { return true; }
    now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count() as f32 >= w.min.num()
}
const HUNTER: i32 = 1502;
const HUNTER_CLOTHES: i32 = 1508;
fn hunter_about() -> bool { wolf_about() && [HUNTER, HUNTER_CLOTHES].iter().all(|i| opt::by_id(*i).is_some_and(|o| o.bool())) && tor::CustomOptionHolder::sheriffSpawnRate().getSelection() > 0 }
fn is_costume(id: Str) -> bool { !id.is_null() && HATS.iter().any(|h| h.back && h.made.registered.get() && id.is(h.id)) }
fn locked(id: Str) -> bool { is_costume(id) && if id.is(WEREWOLF_HAT) { wolf_about() } else { hunter_about() } }
static TOLD: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
il2::every_frame! { LOCK @16; {
    let Some(mine) = DataManager::Player().some().and_then(|p| p.Customization().some()) else { return };
    let on = mine.Hat();
    if on.is_null() || on.is_empty() { return; }
    if !is_costume(on) { if !on.is(&PREVIOUS.get()) { PREVIOUS.set(on.to_string()); } return; }
    if engine::time() < NEXT.get() || !locked(on) { return; }
    NEXT.set(engine::time() + 1.0);
    let old = PREVIOUS.get();
    let back = if old.is_empty() { NO_HAT } else { &old };
    let id = on.to_string();
    mine.set_Hat(back);
    let me = now::me();
    if let Some(me) = me { me.RpcSetHat(back); }
    info!("[Hats] '{id}' is a role costume in this lobby, back to '{back}'.");
    if let (Some(me), Some(chat)) = (me, now::hud().and_then(|h| h.Chat().live())) { if !TOLD.replace(true) { chat.AddChat(me, tr("uc.ui.hats.role_costume"), true); } }
} }
patch! { WARDROBE = HatsTab::M_OnEnable, (this: HatsTab); postfix {
    let chips = this.ColorChips();
    if chips.is_null() { return; }
    for c in chips.iter().filter(|c| c.alive()) {
        let tag = c.Tag().cast::<HatData>();
        let Some(h) = tag.live().or_else(|| c.Inner().live().and_then(|i| i.Hat().live())) else { continue };
        if !locked(h.ProductId()) { continue; }
        c.SetUnavailable();
        if let Some(b) = c.Button().live() { b.set_enabled(false); }
    }
} }
patch! { EQUIP = HatsTab::M_ClickEquip, (this: HatsTab); prefix {
    let h = this.currentHat();
    if h.alive() && locked(h.ProductId()) { Skip } else { Run }
} }
il2::on_test! { "hats" => |a| {
    // near: the camera goes close; run: 3 seconds to the right; wear <hat>: as if chosen in the wardrobe (only for the lock)
    match a[..] {
        ["near", size] => Camera::main().set_orthographicSize(size.parse().unwrap_or(3.0)),
        ["run"] => { task::spawn(async {
            let end = engine::time() + 3.0;
            while engine::time() < end { if let Some(p) = now::me().and_then(|m| m.MyPhysics().live()) { p.SetNormalizedVelocity(v2(1.0, 0.0)); } task::next_frame().await; }
        }); }
        ["wear", hat] => if let Some(c) = DataManager::Player().some().and_then(|p| p.Customization().some()) { c.set_Hat(hat); },
        _ => {}
    }
    if let [p, hat] = a[..] { if let Some(p) = p.parse().ok().and_then(now::player) { p.RpcSetHat(hat); } }
    HATS.iter().map(|h| format!("{} reg {} data {} pics {} | ", h.name, h.made.registered.get(), h.made.data.get().alive(), h.pictures.list.borrow().len())).collect::<String>() + &format!("wolf {} hunter {} mine {}", wolf_about(), hunter_about(), DataManager::Player().Customization().Hat())
}; }
