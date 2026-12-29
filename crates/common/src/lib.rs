//! What all our mods use: windows in the look of the game, texts, options, messages, files that are loaded later.
//! A mod switches its parts on by name, the patches of the others stay asleep:
//! `il2::hook::only(&["my_mod::", "common::modal::", "common::ui_game::", "common::now::"])`.
#![allow(clippy::type_complexity)]
pub mod assets;
pub mod atlas;
pub mod collection;
pub mod collective;
#[cfg(test)]
mod contract;
pub mod download;
pub mod eject;
pub mod guest_options;
pub mod handshake;
pub mod input_lock;
pub mod kill_check;
pub mod link;
pub mod loc;
pub mod maps;
pub mod modal;
pub mod net;
pub mod now;
pub mod opt;
pub mod panels;
pub mod payload;
pub mod people;
pub mod ports;
pub mod round_log;
pub mod rpc;
pub mod season;
pub mod shields;
pub mod store;
pub mod stream;
pub mod toast;
pub mod ui;
pub mod ui_game;
pub mod ui_slider;
pub mod version;
pub mod wire;
pub mod written;

pub const REPO_OWNER: &str = "DaUnknown-0";
