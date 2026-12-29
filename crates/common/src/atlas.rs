//! Unknown's Atlas and the mods that bring maps of their own. Atlas leads: it shows the list of maps, tells the lobby which one was chosen, checks
//! that everybody has the same, loads corrections and holds the pictures all maps share. A guest builds its maps itself, with its own copy of the
//! foundation (`atlas_base`), so the two need not be of the same day.
use il2::prelude::*;
use il2::share::Place;

crate::wire! {
    /// A map of a guest in the list of Atlas. `button` and `icon`: files it hands out with `picture`. `corrections`: the repository they come from.
    #[derive(Clone, PartialEq, Debug)]
    pub struct Card { pub key: String, pub label: String, pub button: Option<String>, pub icon: Option<String>, pub corrections: String }
}
crate::wire! {
    /// What was loaded for a map without a release: commit, checksum, the file itself and its pictures.
    #[derive(Clone, PartialEq, Debug)]
    pub struct Correction { pub sha: String, pub hash: String, pub json: Vec<u8>, pub files: Vec<(String, Vec<u8>)> }
}
crate::shared_trait! {
    /// A mod with maps of its own.
    pub trait Guest in guests {
        fn cards(&self) -> Vec<Card>;
        /// What everybody in the lobby has to agree on.
        fn content(&self, key: &str) -> String;
        /// The name in the map file, which may have several versions of one map.
        fn title(&self, key: &str) -> Option<String>;
        fn picture(&self, key: &str, file: &str) -> Option<Vec<u8>>;
        /// The host chose this map; "" or the map of somebody else: none of ours.
        fn chosen(&self, key: &str);
        fn corrected(&self, key: &str);
        fn shape(&self, chosen: bool) -> Option<crate::maps::Shape>;
    }
}
crate::bridge! {
    /// Is there an Atlas that takes guests?
    fn leads() -> bool = false;
    /// To Atlas: ask the guests for their maps again.
    fn cards_changed() = ();
    /// Key of the chosen map, "" for one of the game.
    fn chosen() -> String = String::new();
    fn correction(key: &str) -> Option<Correction> = None;
    /// Where a picture or sound of Atlas lies, when it is there and right; is it still on its way; are all there whose name begins like this.
    fn file(name: &str) -> Option<String> = None;
    fn file_waiting(name: &str) -> bool = false;
    fn files_ready(prefix: &str) -> bool = false;
    /// A setting of Atlas by its name, as text.
    fn setting(name: &str) -> Option<String> = None;
}

/// 0 no map of Atlas or a guest, 1 one is being built, 2 it stands.
static STATE: Place = Place::new("atlas.state/1");
/// Its key: a text with a 0 at the end that is never freed.
static KEY: Place = Place::new("atlas.key/1");
static BUTTON: Place = Place::new("atlas.button/1");

pub fn building() -> bool { STATE.get() == 1 }
/// A map of Atlas or of a guest stands, or is being built.
#[inline]
pub fn stands() -> bool { STATE.get() != 0 }
/// Its key in small letters.
pub fn key() -> Option<&'static str> {
    let at = KEY.get() as *const core::ffi::c_char;
    if STATE.get() != 2 || at.is_null() { return None; }
    unsafe { core::ffi::CStr::from_ptr(at) }.to_str().ok()
}
/// For the foundation: this map begins, stands, is gone.
pub fn begins() { STATE.set(1) }
pub fn stand(key: &str) {
    static KNOWN: MainCell<RefCell<Vec<&'static core::ffi::CStr>>> = MainCell::new(RefCell::new(Vec::new()));
    let key = std::ffi::CString::new(key.to_lowercase()).unwrap_or_default();
    let mut l = KNOWN.borrow_mut();
    let at = l.iter().copied().find(|k| **k == *key).unwrap_or_else(|| { let k: &'static core::ffi::CStr = Box::leak(key.into_boxed_c_str()); l.push(k); k });
    KEY.set(at.as_ptr() as usize);
    STATE.set(2);
}
pub fn gone() { STATE.set(0) }
/// The use button belongs to a place of the map right now.
pub fn owns_button() -> bool { BUTTON.get() != 0 }
pub fn own_button(on: bool) { BUTTON.set(on as usize) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn which_map() {
        assert!(!stands() && key().is_none());
        begins();
        assert!(building() && stands() && key().is_none());
        stand("Villa"); assert_eq!(key(), Some("villa"));
        stand("glacier"); stand("villa"); assert_eq!(key(), Some("villa"));
        gone();
        assert!(!stands() && key().is_none());
    }
}
