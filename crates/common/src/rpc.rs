//! The message channel of a mod: one call id for everything, then one byte for the module, then the module's own payload.
//! ```ignore
//! // rpc.rs of the mod
//! common::channel! { 230, "UCRpc" }
//! // a feature
//! on_load! { rpc::register(190, receive); }
//! fn receive(r: MessageReader, sender: PlayerControl) { .. }
//! rpc::send(190, |w| w.Write_Byte(1));
//! ```
use super::now;
use game::*;
use il2::prelude::*;

pub type Handler = fn(MessageReader, PlayerControl);
/// `channel!` makes one, with functions around it.
pub struct Channel { call_id: u8, tag: &'static str, modules: MainCell<RefCell<[Option<Handler>; 256]>> }
static CHANNELS: MainCell<RefCell<Vec<&'static Channel>>> = MainCell::new(RefCell::new(Vec::new()));
static LEGACY: MainCell<RefCell<[Option<Handler>; 256]>> = MainCell::new(RefCell::new([None; 256]));
/// The name of the channel whose message is being read, for the log.
static READING: MainCell<Cell<&'static str>> = MainCell::new(Cell::new("Rpc"));
pub(crate) fn tag() -> &'static str { READING.get() }
/// A module of one of our mods on the channel of another one, `guest`.
struct Guest { call_id: u8, module: u8, tag: &'static str, handler: Handler }
static GUESTS: MainCell<RefCell<Vec<Guest>>> = MainCell::new(RefCell::new(Vec::new()));
/// Halloween and Cold Case speak on the channel of the Collection (230), with module bytes of their own. The channel itself is the Collection's, in
/// its own DLL; these modules are served with it and without it. Never together with the Collection in C#, it reads the message itself.
pub fn guest(call_id: u8, module: u8, tag: &'static str, handler: Handler) {
    let mut l = GUESTS.borrow_mut();
    if l.iter().any(|g| (g.call_id, g.module) == (call_id, module)) { return error!("[{tag}] module byte {module} is taken on channel {call_id}."); }
    l.push(Guest { call_id, module, tag, handler });
    known::say(call_id, module);
}
/// Several DLLs read messages with the same call id, each one its own modules. All of them say here what they know, so that a byte is only
/// reported as unknown when nobody knows it.
mod known {
    use il2::share::Chain;
    static ALL: Chain<[u8; 2]> = Chain::new("rpc.modules/1");
    pub fn say(call_id: u8, module: u8) { ALL.add(il2::host::plugin(), [call_id, module]); }
    pub fn has(call_id: u8, module: u8) -> bool { ALL.iter().any(|k| k.body == [call_id, module]) }
}
/// Reads a message and puts the reader back where it was: the next DLL reads it from the start as well.
fn reading(reader: MessageReader, f: impl FnOnce()) { let at = reader.Position(); f(); reader.set_Position(at); }
fn guest_for(call_id: u8, module: u8) -> Option<(&'static str, Handler)> { GUESTS.borrow().iter().find(|g| (g.call_id, g.module) == (call_id, module)).map(|g| (g.tag, g.handler)) }
/// Calls a handler with the names the log and `module()` need. For whoever has read the module byte himself.
pub fn run(tag: &'static str, module: u8, h: Handler, reader: MessageReader, sender: PlayerControl) {
    let before = (READING.replace(tag), MODULE.replace(module));
    if let Err(e) = guard(|| h(reader, sender)) { error!("[{tag}] dispatch failed: {e}"); }
    READING.set(before.0);
    MODULE.set(before.1);
}
static MODULE: MainCell<Cell<u8>> = MainCell::new(Cell::new(0));
/// The module byte of the message that is being read, for a handler that serves several modules.
pub fn module() -> u8 { MODULE.get() }

#[macro_export]
macro_rules! channel {
    ($call_id:literal, $tag:literal) => {
        pub use $crate::rpc::{can_send, register_legacy, send_raw, Handler};
        use game::MessageWriter;
        static CHANNEL: $crate::rpc::Channel = $crate::rpc::Channel::new($call_id, $tag);
        pub const CALL_ID: u8 = $call_id;
        /// The receiver of a module on the channel.
        pub fn register(module: u8, handler: Handler) { CHANNEL.register(module, handler) }
        pub fn modules() -> Vec<u8> { CHANNEL.modules() }
        /// A message of a module, to everybody.
        pub fn send(module: u8, write: impl FnOnce(MessageWriter)) { CHANNEL.send(-1, module, write) }
        pub fn send_to(client: i32, module: u8, write: impl FnOnce(MessageWriter)) { CHANNEL.send(client, module, write) }
        /// Old call id first, then the channel. Only for messages that may be applied twice.
        pub fn send_dual(module: u8, legacy: u8, write: impl Fn(MessageWriter)) { CHANNEL.send_dual(module, legacy, write) }
    };
}
impl Channel {
    pub const fn new(call_id: u8, tag: &'static str) -> Self { Channel { call_id, tag, modules: MainCell::new(RefCell::new([None; 256])) } }
    pub fn register(&'static self, module: u8, handler: Handler) {
        let mut l = CHANNELS.borrow_mut();
        if !l.iter().any(|c| core::ptr::eq(*c, self)) { l.push(self); }
        known::say(self.call_id, module);
        if self.modules.borrow_mut()[module as usize].replace(handler).is_some() { error!("[{}] module byte {module} registered twice - the later handler wins.", self.tag); }
    }
    pub fn modules(&self) -> Vec<u8> { self.modules.borrow().iter().enumerate().filter(|(_, h)| h.is_some()).map(|(i, _)| i as u8).collect() }
    pub fn send(&self, to: i32, module: u8, write: impl FnOnce(MessageWriter)) { send_raw(self.call_id, to, |w| { w.Write_Byte(module); write(w) }) }
    pub fn send_dual(&self, module: u8, legacy: u8, write: impl Fn(MessageWriter)) {
        if let Err(e) = guard(|| send_raw(legacy, -1, &write)) { error!("[{}] legacy send (callId {legacy}) failed: {e}", self.tag); }
        if let Err(e) = guard(|| self.send(-1, module, &write)) { error!("[{}] channel send (module {module}) failed: {e}", self.tag); }
    }
    fn read(&self, reader: MessageReader, sender: PlayerControl) {
        let module = reader.ReadByte();
        let own = self.modules.borrow()[module as usize].map(|h| (self.tag, h));
        let Some((tag, h)) = own.or_else(|| guest_for(self.call_id, module)) else {
            if !known::has(self.call_id, module) && il2::share::claim(&format!("rpc.unknown.{}/1", self.call_id)) { warning!("[{}] unknown module byte {module} on channel {} - ignored.", self.tag, self.call_id); }
            return;
        };
        run(tag, module, h, reader, sender);
    }
}
/// The receiver on an old call id of its own. The Other Roles does not get to see the message.
pub fn register_legacy(call_id: u8, handler: Handler) {
    if LEGACY.borrow_mut()[call_id as usize].replace(handler).is_some() { error!("[Rpc] call id {call_id} registered twice - the later handler wins."); }
}

/// A message can go out: right after joining a lobby the local player does not exist yet.
pub fn can_send() -> bool { now::client().is_some() && now::me().is_some() }
/// One message on any call id, to everybody (`to` = -1) or one client.
pub fn send_raw(call_id: u8, to: i32, write: impl FnOnce(MessageWriter)) {
    let (Some(c), Some(me)) = (now::client(), now::me()) else { return };
    let w = c.StartRpcImmediately(me.NetId(), call_id, SendOption::Reliable, to);
    write(w);
    c.FinishRpcImmediately(w);
}

patch! { RECEIVE = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader);
    prefix @HIGH {
        let channel = CHANNELS.borrow().iter().copied().find(|c| c.call_id == call_id);
        let Some(c) = channel else {
            if !GUESTS.borrow().iter().any(|g| g.call_id == call_id) { return Run; }
            reading(reader, || { let module = reader.ReadByte(); if let Some((tag, h)) = guest_for(call_id, module) { run(tag, module, h, reader, this); } });
            return Skip;
        };
        reading(reader, || c.read(reader, this));
        Skip
    }
}
patch! { RECEIVE_OLD = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader);
    prefix {
        let handler = LEGACY.borrow()[call_id as usize];
        let Some(h) = handler else { return Run };
        if let Err(e) = guard(|| h(reader, this)) { error!("[Rpc] call id {call_id} failed: {e}"); }
        Skip
    }
}
