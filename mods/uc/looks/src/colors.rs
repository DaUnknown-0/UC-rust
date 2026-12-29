//! Colours beside the ones in the wardrobe: 16 free places at the end of the palette. A place is filled when a player takes the colour the host
//! offered him (`grant`). Who does not have this mod cannot draw them, so the host takes them back as long as such a player is in the lobby.
use crate::grant;
use uc_base::prelude::*;
use il2::meta::ClassRef;
use tor::CustomColors;

const PLACES: usize = 16;
/// Names of the places in the texts of the game.
const NAMES: i32 = 50900;
const EMPTY: Color32 = Color32 { r: 0x4A, g: 0x4A, b: 0x52, a: 255 };
pub const PURPLE: Color32 = Color32 { r: 0x9D, g: 0x00, b: 0xFF, a: 255 };
/// Who has which place. `moved`: the ordinary colour he got while somebody without the mod is here.
#[derive(Clone)]
struct Grant { place: i32, who: String, moved: Option<i32> }
struct State { base: Cell<i32>, colors: RefCell<[Option<Color32>; PLACES]>, grants: RefCell<BTreeMap<u8, Grant>>, fallback: Cell<i32>, lobby: Cell<Option<i32>>, clients: Cell<usize>, next: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { base: Cell::new(-1), colors: RefCell::new([None; PLACES]), grants: RefCell::new(BTreeMap::new()), fallback: Cell::new(0), lobby: Cell::new(None), clients: Cell::new(usize::MAX), next: Cell::new(0.0) });

pub fn installed() -> bool { S.base.get() >= 0 }
pub fn is_custom(color: i32) -> bool { installed() && (S.base.get()..S.base.get() + PLACES as i32).contains(&color) }
pub fn darker(c: Color32) -> Color32 { let f = |v: u8| (v as f32 * 0.6) as u8; Color32 { r: f(c.r), g: f(c.g), b: f(c.b), a: 255 } }
pub fn worn(p: PlayerControl) -> Option<i32> { now::data(p).filter(|d| !d.Disconnected()).map(|d| d.DefaultOutfit().ColorId()) }
pub fn hex(c: Color32) -> String { format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b) }

static COLOR32: ClassRef = ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Color32\0");
static STRING_NAMES: ClassRef = ClassRef::new("Assembly-CSharp.dll\0", "\0", "StringNames\0");
/// Not in the wardrobe: `CustomColors.pickableColors` stays as it is.
pub fn install() {
    if installed() { return; }
    let (names, front, back) = (Palette::ColorNames(), Palette::PlayerColors(), Palette::ShadowColors());
    let more = |a: Arr<Color32>, c: Color32| Arr::values(COLOR32.get(), &[a.slice(), &[c; PLACES]].concat());
    S.fallback.set(nearest(front.slice(), PURPLE) as i32);
    let strings = CustomColors::ColorStrings();
    for i in 0..PLACES as i32 { strings.set(&(NAMES + i), &Str::new("Custom")); }
    let ids: Vec<_> = (0..PLACES as i32).map(|i| StringNames(NAMES + i)).collect();
    Palette::set_ColorNames(Arr::values(STRING_NAMES.get(), &[names.slice(), &ids].concat()));
    Palette::set_PlayerColors(more(front, EMPTY));
    Palette::set_ShadowColors(more(back, darker(EMPTY)));
    S.base.set(front.len() as i32);
    info!("[UCColors] {PLACES} free colour slots installed at {}, fallback is colour {}.", S.base.get(), S.fallback.get());
}
fn nearest(l: &[Color32], to: Color32) -> usize {
    let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
    (0..l.len()).min_by_key(|i| d(l[*i].r, to.r) + d(l[*i].g, to.g) + d(l[*i].b, to.b)).unwrap_or(0)
}
fn paint(place: i32, c: Color32) { Palette::PlayerColors().put(place as usize, c); Palette::ShadowColors().put(place as usize, darker(c)); }
pub fn fill(place: i32, c: Color32) {
    if !is_custom(place) { return; }
    S.colors.borrow_mut()[(place - S.base.get()) as usize] = Some(c);
    paint(place, c);
    for p in now::players() { if let Some(id) = worn(p).filter(|id| is_custom(*id)) { p.SetColor(id); } }
}
fn color_of(place: i32) -> Option<Color32> { if is_custom(place) { S.colors.borrow()[(place - S.base.get()) as usize] } else { None } }
pub fn free_place() -> Option<i32> { let used: Vec<i32> = now::players().into_iter().filter_map(worn).collect(); (S.base.get()..S.base.get() + PLACES as i32).find(|i| is_custom(*i) && !used.contains(i)) }
pub fn remember(p: PlayerControl, place: i32) { if is_custom(place) { S.grants.borrow_mut().insert(p.PlayerId(), Grant { place, who: people::key(p), moved: None }); } }
pub fn forget(player: u8) { S.grants.borrow_mut().remove(&player); }

// Host, in the lobby, twice a second.
il2::every_frame! { GUARD @16; while { now::am_host() && now::lobby_screen().is_some() } {
    if !installed() || engine::time() < S.next.get() { return; }
    S.next.set(engine::time() + 0.5);
    if everyone_has_mod() { return restore(); }
    S.clients.set(usize::MAX);
    for p in now::players() {
        if !worn(p).is_some_and(is_custom) { continue; }
        let to = ordinary(p);
        p.RpcSetColor(to as u8);
        if let Some(g) = S.grants.borrow_mut().get_mut(&p.PlayerId()) { g.moved = Some(to); }
        warning!("[UCColors] {} was moved off a custom colour to {to}: somebody in the lobby does not have this mod.", people::name(p));
    }
} }
fn restore() {
    if !grant::in_lobby() { return S.clients.set(usize::MAX); }
    let clients = now::client().map_or(0, |c| c.allClients().len());
    // somebody new does not know the colours yet
    if S.clients.replace(clients) != clients { for i in 0..PLACES as i32 { if let Some(c) = color_of(S.base.get() + i) { grant::share(S.base.get() + i, c); } } }
    for p in now::players() {
        let Some(on) = worn(p) else { continue };
        if color_of(on).is_some() { remember(p, on); continue; }
        let id = p.PlayerId();
        let Some(g) = S.grants.borrow().get(&id).cloned() else { continue };
        // somebody else has the number now, or he has chosen another colour himself
        if g.who != people::key(p) || g.moved.is_some_and(|m| m != on) { forget(id); continue; }
        if g.place == on { continue; }
        if g.moved.is_some() { remember(p, g.place); }
        let Some(c) = color_of(g.place) else { continue };
        grant::share(g.place, c);
        p.RpcSetColor(g.place as u8);
        info!("[UCColors] restored {} to slot {} (#{}).", people::name(p), g.place, hex(c));
    }
}
/// The ordinary colour that comes closest to nothing anybody wears, from the fallback on.
fn ordinary(p: PlayerControl) -> i32 {
    let taken: Vec<i32> = now::players().into_iter().filter(|o| o.PlayerId() != p.PlayerId()).filter_map(worn).collect();
    let n = S.base.get().max(1);
    (0..n).map(|i| (S.fallback.get() + i) % n).find(|c| !taken.contains(c)).unwrap_or(S.fallback.get())
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    let id = this.GameId();
    if !installed() || S.lobby.replace(Some(id)) == Some(id) { return; }
    S.grants.borrow_mut().clear();
    *S.colors.borrow_mut() = [None; PLACES];
    for i in 0..PLACES as i32 { paint(S.base.get() + i, EMPTY); }
} }
// Another colour from the wardrobe gives the place back. The body of this method is shared with others, so the type is looked at.
patch! { WARDROBE = PlayerTab::M_ClickEquip, (this: PlayerTab); prefix {
    if !this.obj().cast::<PlayerTab>().is_null() && now::me().and_then(worn).is_some_and(is_custom) { grant::release(); }
    Run
} }
il2::on_test! { "color" => |a| {
    // color <player> <rrggbb>: as if he had accepted it
    if let [p, c] = a[..] { if let (Some(p), Some(c), Some(at)) = (p.parse().ok().and_then(now::player), grant::parse(c), free_place()) { grant::share(at, c); p.RpcSetColor(at as u8); remember(p, at); } }
    format!("base {} palette {} name {} worn {:?} grants {:?}", S.base.get(), Palette::PlayerColors().len(), Palette::GetColorName(S.base.get()), now::players().into_iter().filter_map(worn).collect::<Vec<_>>(), S.grants.borrow().iter().map(|(p, g)| (*p, g.place, g.moved)).collect::<Vec<_>>())
}; }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        let c = |r, g, b| Color32 { r, g, b, a: 255 };
        assert_eq!(darker(c(255, 100, 1)), c(153, 60, 0));
        assert_eq!(nearest(&[c(255, 0, 0), c(107, 47, 188), c(0, 255, 0)], PURPLE), 1);
        assert_eq!(hex(PURPLE), "9D00FF");
    }
}
