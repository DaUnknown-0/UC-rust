//! What one of our mods has for another one in Rust: straight there (`wire.rs`), without the .NET classes that C# mods look at. These are the
//! answers while the other mod is not installed, or runs in C#; the mod puts its functions in when it starts.
use crate::wire::Ask;
use game::{Renderer, Texture};
use il2::prelude::*;
crate::bridge! {
    // ---- TOR - Forgotten Fixes
    fn ff() -> bool = false;
    /// The player has answered its version check.
    fn ff_has_mod(client: i32) -> bool = true;
    fn ff_mismatch() -> String = String::new();
    /// Closes its windows that would lie over somebody else's.
    fn ff_close_windows() = ();
    /// Sends these options through its queue. How many messages it takes.
    fn ff_send_paced(ids: &[i32]) -> i32 = -1;
    fn ff_sending() -> bool = false;
    fn ff_queue_full_sync() = ();
    /// The title comes from its tables and follows the language.
    fn ff_bind_title(o: &tor::CustomOption, key: &str) = ();
    /// A line per player: name, level, median, worst, lost, asked, drops, with tabs between.
    fn ff_connections() -> String = String::new();
    /// HatVariants.SetGroup: hats of one group share a place in the wardrobe. No group takes the hat out.
    fn ff_hat_group(hat: &str, group: &str, label: &str) = ();
    /// The kill button of the Revenger (a `CustomButton`), null while there is none.
    fn ff_revenger_button() -> Managed = Managed::NULL;
    // ---- TOR - Host Tools
    /// How many players the host allows.
    fn lobby_max() -> Option<i32> = None;
    // ---- Unknown's Collection
    /// The button a Crewmate searches a console with for the Saboteur's work, null while there is none.
    fn uc_search_button() -> Managed = Managed::NULL;
    // ---- Nightfall
    fn nightfall() -> bool = false;
    /// Its picture of this frame as a Crewmate without a role would have it: his light radius, the colour of the glove if another one than the
    /// player's own, and what must not be seen. The ordinary picture when nothing has to be left out, nothing while the view is down.
    fn nightfall_picture(crew_radius: f32, glove: Option<Color>, hidden: Ask<Renderer>) -> Texture = Texture::NULL;
    /// What the camera of the game would show without the view, while it is up.
    fn nightfall_mask() -> Option<i32> = None;
}
