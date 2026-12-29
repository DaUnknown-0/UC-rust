//! The host offers a player a colour of its own, the player says yes or no. Only while everybody in the lobby has the mod.
use crate::colors;
use uc_base::prelude::*;

const MODULE: u8 = 217;
const REQUEST: u8 = 0;
const ANSWER: u8 = 1;
const PLACE: u8 = 2;
const RELEASE: u8 = 3;
const CANCEL: u8 = 4;
/// After this long without an answer the host may ask again.
const PATIENCE: f32 = 60.0;
/// Two colours closer than this look the same on the map.
const APART: f32 = 90.0;
/// Host: whom he asked for what, and when. Everybody: the colour offered to this player.
struct State { asked: RefCell<BTreeMap<u8, (Color32, f32)>>, offer: Cell<Option<Color32>> }
static S: MainCell<State> = MainCell::new(State { asked: RefCell::new(BTreeMap::new()), offer: Cell::new(None) });

pub fn in_lobby() -> bool { now::gallery() || now::client().is_some() && !now::started() && !now::ship() }
pub fn available() -> bool { colors::installed() && everyone_has_mod() && in_lobby() }
pub fn offer() -> Option<Color32> { S.offer.get() }
pub fn drop_offer() { S.offer.set(None) }
/// He has answered the handshake of this mod, in whatever version.
pub fn has_mod(p: PlayerControl) -> bool {
    if now::mine(p) { return true; }
    let d = host::data(&format!("TORMods.Handshake.{GUID}.status"));
    const KIND: &str = "System.Collections.Generic.Dictionary{int,string}";
    d.is(KIND) && thunk!("call|System.Collections.Generic.Dictionary{int,string}|ContainsKey" => bool, &d => &Managed, p.OwnerId() => i32)
}
fn send(what: u8, write: impl FnOnce(MessageWriter)) { rpc::send(MODULE, |w| { w.Write_Byte(what); write(w) }) }
fn put(w: MessageWriter, c: Color32) { for v in [c.r, c.g, c.b] { w.Write_Byte(v); } }
fn take(r: MessageReader) -> Color32 { let (r, g, b) = (r.ReadByte(), r.ReadByte(), r.ReadByte()); Color32 { r, g, b, a: 255 } }

pub fn ask(p: PlayerControl, c: Color32) {
    if !now::am_host() || !available() || !has_mod(p) { return; }
    let id = p.PlayerId();
    S.asked.borrow_mut().insert(id, (c, engine::real_time()));
    send(REQUEST, |w| { w.Write_Byte(id); put(w, c); });
    asked(id, c);
}
fn asked(id: u8, c: Color32) { if is_me(id) && in_lobby() { S.offer.set(Some(c)); } }
fn is_me(id: u8) -> bool { now::me().is_some_and(|m| m.PlayerId() == id) }
pub fn waiting(id: u8) -> bool {
    let Some(at) = S.asked.borrow().get(&id).map(|a| a.1) else { return false };
    if engine::real_time() - at <= PATIENCE { return true; }
    cancel(id);
    false
}
pub fn cancel(id: u8) {
    S.asked.borrow_mut().remove(&id);
    if !now::am_host() { return; }
    send(CANCEL, |w| w.Write_Byte(id));
    if is_me(id) { drop_offer(); }
}
pub fn release() {
    let Some(me) = now::me() else { return };
    send(RELEASE, |w| w.Write_Byte(me.PlayerId()));
    if now::am_host() { colors::forget(me.PlayerId()); }
}
pub fn answer(yes: bool) {
    let (Some(c), Some(me)) = (S.offer.take(), now::me()) else { return };
    let id = me.PlayerId();
    send(ANSWER, |w| { w.Write_Byte(id); put(w, c); w.Write_Byte(yes as u8); });
    answered(id, c, yes);
}
fn receive(r: MessageReader, sender: PlayerControl) {
    let what = r.ReadByte();
    let id = r.ReadByte();
    let own = || sender.alive() && sender.PlayerId() == id;
    match what {
        REQUEST => { let c = take(r); if net::require_host(sender, "UCColorGrant.Request") { asked(id, c); } }
        ANSWER => { let (c, yes) = (take(r), r.ReadByte() != 0); if own() { answered(id, c, yes); } }
        PLACE => { let c = take(r); if net::require_host(sender, "UCColorGrant.SetSlot") { colors::fill(id as i32, c); } }
        RELEASE => if own() && now::am_host() { colors::forget(id); },
        CANCEL => if net::require_host(sender, "UCColorGrant.Cancel") && is_me(id) { drop_offer(); },
        _ => {}
    }
}
/// On the host: he hands out the place, and only the colour he offered.
fn answered(id: u8, c: Color32, yes: bool) {
    let offered = S.asked.borrow_mut().remove(&id).map(|a| a.0);
    if !now::am_host() { return; }
    if yes && offered != Some(c) { return warning!("[UCColorGrant] player {id} accepted a colour he was not offered, ignored."); }
    let Some(p) = now::player(id) else { return };
    let say = |key: &str| if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(trf(key, &[&people::name(p)])); };
    if !yes { return say("uc.colorgrant.declined"); }
    if !available() { return say("uc.colorgrant.unavailable"); }
    let Some(place) = colors::worn(p).filter(|on| colors::is_custom(*on)).or_else(colors::free_place) else { return say("uc.colorgrant.no_slot") };
    share(place, c);
    p.RpcSetColor(place as u8);
    colors::remember(p, place);
    info!("[UCColorGrant] {} accepted #{} in slot {place}.", people::name(p), colors::hex(c));
}
/// What colour a place has, for everybody (host).
pub fn share(place: i32, c: Color32) { send(PLACE, |w| { w.Write_Byte(place as u8); put(w, c); }); colors::fill(place, c); }

/// Whose colour looks nearly like this one.
pub fn too_close(id: u8, c: Color32) -> Option<String> {
    let all = Palette::PlayerColors();
    now::players().into_iter().filter(|p| p.PlayerId() != id).find(|p| colors::worn(*p).and_then(|o| all.slice().get(o as usize).copied()).is_some_and(|o| distance(c, o) < APART)).map(people::name)
}
/// Weighted the way the eye does ("redmean").
fn distance(a: Color32, b: Color32) -> f32 {
    let d = |a: u8, b: u8| (a as f32 - b as f32).powi(2);
    let red = (a.r as f32 + b.r as f32) / 2.0;
    ((2.0 + red / 256.0) * d(a.r, b.r) + 4.0 * d(a.g, b.g) + (2.0 + (255.0 - red) / 256.0) * d(a.b, b.b)).sqrt()
}
/// "#3DDC97", "3DDC97" or "3D9".
pub fn parse(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let v: Vec<u8> = match s.len() { 3 => s.bytes().map(|b| [b, b]).collect(), 6 => s.as_bytes().chunks(2).map(|c| [c[0], c[1]]).collect::<Vec<_>>(), _ => return None }
        .into_iter().filter_map(|p| u8::from_str_radix(std::str::from_utf8(&p).ok()?, 16).ok()).collect();
    Some(Color32 { r: v[0], g: v[1], b: v[2], a: 255 })
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { drop_offer(); S.asked.borrow_mut().clear(); } }
on_load! { rpc::register(MODULE, receive); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex() {
        let c = |r, g, b| Some(Color32 { r, g, b, a: 255 });
        assert_eq!((parse(" #3DDC97"), parse("3d9"), parse("3DDC9"), parse("GG0000"), parse("")), (c(0x3D, 0xDC, 0x97), c(0x33, 0xDD, 0x99), None, None, None));
        assert!(distance(colors::PURPLE, colors::PURPLE) == 0.0 && distance(colors::PURPLE, parse("FFC107").unwrap()) > APART);
    }
}
