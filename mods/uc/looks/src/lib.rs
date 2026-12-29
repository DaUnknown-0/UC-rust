//! Unknown's Collection: looks. Colours and hats of this mod, the kill scenes, hats from the internet.
mod colors;
mod grant;
mod hats;
pub mod kills;
mod online;
mod window;

/// After the options are there, before the patches.
pub fn start() {
    colors::install();
    kills::start();
    hats::register();
    online::start();
}
