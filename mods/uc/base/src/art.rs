//! Pictures and sounds. What is small and always needed lies in the DLL (`asset!`), button loops, hats and music in the asset repository:
//! ```ignore
//! static ICON: Icon = Icon::new(asset!("scout_transparent.png"), 115.0);
//! static LOOP: Frames = art::frames("anim.scout_transparent_f", 115.0);
//! static HOWL: Cue = art::sound("werewolf_howl");
//! ```
//! What is where: the repository has the files of `mods/uc_res/catalog.txt`, all others lie in `mods/uc_res`.
use common::assets::{Cue, Frames, Icon};
use common::store::{Setup, Store};

pub static ART: Store = Store::new(Setup {
    name: crate::NAME, tag: "UC/Assets", folder: "uc-assets", repo: "UnknownsCollection-Assets", agent: "UnknownsCollection-Assets", catalog: include_str!("../../../uc_res/catalog.txt"),
    rank: |n| if n.starts_with("anim.") { 0 } else if n.starts_with("hats.") { 1 } else { 2 }, packed: false, quiet: |_| false,
});
/// The 16 pictures of a button.
pub const fn frames(name: &'static str, pixels_per_unit: f32) -> Frames { Frames::stored(&ART, name, 16, pixels_per_unit) }
pub const fn icon(file: &'static str, pixels_per_unit: f32) -> Icon { Icon::stored(&ART, file, pixels_per_unit) }
/// `name` without ".ogg".
pub const fn sound(name: &'static str) -> Cue { Cue::stored(&ART, name) }
