//! Server and network events mirroring Paper/Bukkit's `org.bukkit.event.server.*`.

use crate::event::{Cancellable, Event};
use crate::types::PlayerRef;

#[derive(Debug, Clone)]
pub struct ServerInitEvent;

impl Event for ServerInitEvent {
    fn name(&self) -> &'static str {
        "ServerInitEvent"
    }
}

#[derive(Debug, Clone)]
pub struct ServerShutdownEvent;

impl Event for ServerShutdownEvent {
    fn name(&self) -> &'static str {
        "ServerShutdownEvent"
    }
}

#[derive(Debug, Clone)]
pub struct ServerTickEvent {
    pub tick: u64,
}

impl Event for ServerTickEvent {
    fn name(&self) -> &'static str {
        "ServerTickEvent"
    }
}

#[derive(Debug, Clone)]
pub struct ServerCommandEvent {
    pub sender: String,
    pub command: String,
    pub cancelled: bool,
}

impl Event for ServerCommandEvent {
    fn name(&self) -> &'static str {
        "ServerCommandEvent"
    }
}

impl Cancellable for ServerCommandEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct RemoteServerCommandEvent {
    pub sender: String,
    pub command: String,
    pub cancelled: bool,
}

impl Event for RemoteServerCommandEvent {
    fn name(&self) -> &'static str {
        "RemoteServerCommandEvent"
    }
}

impl Cancellable for RemoteServerCommandEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ServerListPingEvent {
    pub motd: String,
    pub online_players: i32,
    pub max_players: i32,
    pub version: String,
    pub cancelled: bool,
}

impl Event for ServerListPingEvent {
    fn name(&self) -> &'static str {
        "ServerListPingEvent"
    }
}

impl Cancellable for ServerListPingEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BroadcastMessageEvent {
    pub message: String,
    pub recipients: Vec<u128>,
    pub cancelled: bool,
}

impl Event for BroadcastMessageEvent {
    fn name(&self) -> &'static str {
        "BroadcastMessageEvent"
    }
}

impl Cancellable for BroadcastMessageEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PluginEnableEvent {
    pub plugin_name: String,
}

impl Event for PluginEnableEvent {
    fn name(&self) -> &'static str {
        "PluginEnableEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PluginDisableEvent {
    pub plugin_name: String,
}

impl Event for PluginDisableEvent {
    fn name(&self) -> &'static str {
        "PluginDisableEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PacketSendEvent {
    pub player_uuid: u128,
    pub packet_id: i32,
    pub data: Vec<u8>,
    pub cancelled: bool,
}

impl Event for PacketSendEvent {
    fn name(&self) -> &'static str {
        "PacketSendEvent"
    }
}

impl Cancellable for PacketSendEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PacketReceiveEvent {
    pub player_uuid: u128,
    pub packet_id: i32,
    pub data: Vec<u8>,
    pub cancelled: bool,
}

impl Event for PacketReceiveEvent {
    fn name(&self) -> &'static str {
        "PacketReceiveEvent"
    }
}

impl Cancellable for PacketReceiveEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PluginMessageEvent {
    pub player: PlayerRef,
    pub channel: String,
    pub data: Vec<u8>,
    pub cancelled: bool,
}

impl Event for PluginMessageEvent {
    fn name(&self) -> &'static str {
        "PluginMessageEvent"
    }
}

impl Cancellable for PluginMessageEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
