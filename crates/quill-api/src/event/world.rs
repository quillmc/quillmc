//! World and chunk events mirroring Paper/Bukkit's `org.bukkit.event.world.*`.

use crate::event::{Cancellable, Event};
use crate::types::BlockPos;

#[derive(Debug, Clone)]
pub struct WorldLoadEvent {
    pub world_name: String,
}

impl Event for WorldLoadEvent {
    fn name(&self) -> &'static str {
        "WorldLoadEvent"
    }
}

#[derive(Debug, Clone)]
pub struct WorldUnloadEvent {
    pub world_name: String,
    pub cancelled: bool,
}

impl Event for WorldUnloadEvent {
    fn name(&self) -> &'static str {
        "WorldUnloadEvent"
    }
}

impl Cancellable for WorldUnloadEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct WorldSaveEvent {
    pub world_name: String,
}

impl Event for WorldSaveEvent {
    fn name(&self) -> &'static str {
        "WorldSaveEvent"
    }
}

#[derive(Debug, Clone)]
pub struct WorldInitEvent {
    pub world_name: String,
}

impl Event for WorldInitEvent {
    fn name(&self) -> &'static str {
        "WorldInitEvent"
    }
}

#[derive(Debug, Clone)]
pub struct ChunkLoadEvent {
    pub world_name: String,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub is_new_chunk: bool,
}

impl Event for ChunkLoadEvent {
    fn name(&self) -> &'static str {
        "ChunkLoadEvent"
    }
}

#[derive(Debug, Clone)]
pub struct ChunkUnloadEvent {
    pub world_name: String,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub cancelled: bool,
}

impl Event for ChunkUnloadEvent {
    fn name(&self) -> &'static str {
        "ChunkUnloadEvent"
    }
}

impl Cancellable for ChunkUnloadEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PortalCreateEvent {
    pub world_name: String,
    pub blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for PortalCreateEvent {
    fn name(&self) -> &'static str {
        "PortalCreateEvent"
    }
}

impl Cancellable for PortalCreateEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct StructureGrowEvent {
    pub pos: BlockPos,
    pub species: String,
    pub blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for StructureGrowEvent {
    fn name(&self) -> &'static str {
        "StructureGrowEvent"
    }
}

impl Cancellable for StructureGrowEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct TimeSkipEvent {
    pub world_name: String,
    pub skip_amount: i64,
    pub cancelled: bool,
}

impl Event for TimeSkipEvent {
    fn name(&self) -> &'static str {
        "TimeSkipEvent"
    }
}

impl Cancellable for TimeSkipEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
