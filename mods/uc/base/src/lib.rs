//! Unknown's Collection: what every role of it uses. `use uc_base::prelude::*;`, then read `role.rs`.
#![allow(clippy::type_complexity)]
pub mod aim;
pub mod art;
pub mod board;
pub mod buttons;
pub mod cards;
pub mod draft;
pub mod facade;
pub mod fx;
pub mod guess;
pub mod late_intro;
pub mod looks;
pub mod moves;
pub mod music;
pub mod outside;
pub mod picks;
pub mod places;
pub mod ports;
pub mod reveal;
pub mod role;
pub mod round;
pub mod sabotage;
pub mod speed;
pub mod tasks;
pub mod tor_roles;
pub mod vision;
pub mod winners;
pub mod passive;
pub mod rpc { common::channel! { 230, "UCRpc" } }
pub use common::{assets, download, input_lock, maps, modal, net, now, opt, panels, payload, people, rlog, round_log, shields, stream, toast, ui, ui_game, ui_slider, version, loc};

common::texts! { "/../../uc_res/loc/" }
pub const GUID: &str = "com.tormod.unknownscollection";
pub const NAME: &str = "Unknown's Collection";
pub const VERSION: version::Version = version::Version(il2::version(include_str!("../../version.txt")));
pub const REPO_NAME: &str = "UnknownsCollection";

/// Who in the lobby has the mod, in the same build. No role is handed out before everybody has.
pub static LOBBY: common::handshake::Handshake = common::handshake::Handshake::new(common::handshake::Plan {
    guid: GUID, version: VERSION, column: "Unknown's", name: NAME, tag: "UC", module: 191, send: |write| rpc::send(191, write), texts: "uc.lobby.", needed: facade::needed,
});
pub fn everyone_has_mod() -> bool { LOBBY.everyone() }

/// First of all when the mod loads.
pub fn begin() {
    // not only "uc.": the explanations of the roles of The Other Roles are here as well ("tor.help.")
    loc::source(loc::Source { packed, keys: "", tag: "UCLoc" });
    loc::on_language(role::translate);
    rpc::register(191, |r, sender| LOBBY.receive(r, sender));
    LOBBY.open();
    art::ART.open();
}
/// After all options were created: texts, colours of the titles.
pub fn options_done() {
    role::publish_colors();
    loc::bind_by_text("uc.option.", "uc.");
    loc::follow();
    facade::options_done();
}

/// A file from `mods/uc_res`: `asset!("name.png")`.
#[macro_export]
macro_rules! asset { ($name:expr) => { include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../uc_res/", $name)) as &'static [u8] }; }

pub mod prelude {
    pub use crate::aim::Aim;
    pub use crate::art;
    pub use crate::assets::{Cue, Frames, Icon};
    pub use crate::board::{self, Board, Line};
    pub use crate::buttons::{self, Button, Grid, Spec};
    pub use crate::loc::{tr, tr_or, trf};
    pub use crate::opt::{Kind, Opt, With};
    pub use common::collection::What;
    pub use crate::role::{self, Def, Guess, Role, Side, Transfer, NOBODY};
    pub use crate::cards::{self, Cards};
    pub use crate::{asset, assets, draft, everyone_has_mod, facade, fx, guess, input_lock, loc, looks, maps, modal, moves, music, net, now, panels, payload, people, picks, places, ports, reveal, rlog, round, round_log, rpc, sabotage, shields, speed, stream, tasks, toast, ui, ui_game, ui_slider, vision, winners, GUID};
    pub use game::engine;
    pub use game::*;
    pub use il2::prelude::*;
    pub use il2::{cfg, host, net_fn, on_load, task};
    pub use tor::RoleId;
    pub use std::collections::{BTreeMap, BTreeSet};
}
