//! Block-related events mirroring Paper/Bukkit's `org.bukkit.event.block.*`.

use crate::event::{Cancellable, Event};
use crate::item::ItemStack;
use crate::types::{BlockPos, IgniteCause, PlayerRef};

#[derive(Debug, Clone)]
pub struct BlockBreakEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub block_state_id: i32,
    pub cancelled: bool,
}

impl Event for BlockBreakEvent {
    fn name(&self) -> &'static str {
        "BlockBreakEvent"
    }
}

impl Cancellable for BlockBreakEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockPlaceEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub cancelled: bool,
}

impl Event for BlockPlaceEvent {
    fn name(&self) -> &'static str {
        "BlockPlaceEvent"
    }
}

impl Cancellable for BlockPlaceEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockDamageEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub item: Option<ItemStack>,
    pub insta_break: bool,
    pub cancelled: bool,
}

impl Event for BlockDamageEvent {
    fn name(&self) -> &'static str {
        "BlockDamageEvent"
    }
}

impl Cancellable for BlockDamageEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

/// A block spreads (a fluid flows or fire spreads) from `from` into `to`.
#[derive(Debug, Clone)]
pub struct BlockSpreadEvent {
    pub from: BlockPos,
    pub to: BlockPos,
    pub kind: String,
    pub cancelled: bool,
}

impl Event for BlockSpreadEvent {
    fn name(&self) -> &'static str {
        "BlockSpreadEvent"
    }
}

impl Cancellable for BlockSpreadEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

/// A player harvests a block (its break roll), with the block state and held item.
#[derive(Debug, Clone)]
pub struct PlayerHarvestBlockEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub block_state_id: i32,
    pub item: Option<ItemStack>,
    pub cancelled: bool,
}

impl Event for PlayerHarvestBlockEvent {
    fn name(&self) -> &'static str {
        "PlayerHarvestBlockEvent"
    }
}

impl Cancellable for PlayerHarvestBlockEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockBurnEvent {
    pub pos: BlockPos,
    pub igniting_block: Option<BlockPos>,
    pub cancelled: bool,
}

impl Event for BlockBurnEvent {
    fn name(&self) -> &'static str {
        "BlockBurnEvent"
    }
}

impl Cancellable for BlockBurnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockIgniteEvent {
    pub pos: BlockPos,
    pub cause: IgniteCause,
    pub igniting_player: Option<PlayerRef>,
    pub cancelled: bool,
}

impl Event for BlockIgniteEvent {
    fn name(&self) -> &'static str {
        "BlockIgniteEvent"
    }
}

impl Cancellable for BlockIgniteEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockExplodeEvent {
    pub pos: BlockPos,
    pub yield_rate: f32,
    pub affected_blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for BlockExplodeEvent {
    fn name(&self) -> &'static str {
        "BlockExplodeEvent"
    }
}

impl Cancellable for BlockExplodeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockFromToEvent {
    pub from: BlockPos,
    pub to: BlockPos,
    pub cancelled: bool,
}

impl Event for BlockFromToEvent {
    fn name(&self) -> &'static str {
        "BlockFromToEvent"
    }
}

impl Cancellable for BlockFromToEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockGrowEvent {
    pub pos: BlockPos,
    pub new_block_id: i32,
    pub cancelled: bool,
}

impl Event for BlockGrowEvent {
    fn name(&self) -> &'static str {
        "BlockGrowEvent"
    }
}

impl Cancellable for BlockGrowEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockFormEvent {
    pub pos: BlockPos,
    pub new_block_id: i32,
    pub cancelled: bool,
}

impl Event for BlockFormEvent {
    fn name(&self) -> &'static str {
        "BlockFormEvent"
    }
}

impl Cancellable for BlockFormEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockFadeEvent {
    pub pos: BlockPos,
    pub new_block_id: i32,
    pub cancelled: bool,
}

impl Event for BlockFadeEvent {
    fn name(&self) -> &'static str {
        "BlockFadeEvent"
    }
}

impl Cancellable for BlockFadeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockPistonExtendEvent {
    pub pos: BlockPos,
    pub blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for BlockPistonExtendEvent {
    fn name(&self) -> &'static str {
        "BlockPistonExtendEvent"
    }
}

impl Cancellable for BlockPistonExtendEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockPistonRetractEvent {
    pub pos: BlockPos,
    pub blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for BlockPistonRetractEvent {
    fn name(&self) -> &'static str {
        "BlockPistonRetractEvent"
    }
}

impl Cancellable for BlockPistonRetractEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BlockRedstoneEvent {
    pub pos: BlockPos,
    pub old_current: i32,
    pub new_current: i32,
}

impl Event for BlockRedstoneEvent {
    fn name(&self) -> &'static str {
        "BlockRedstoneEvent"
    }
}

#[derive(Debug, Clone)]
pub struct SignChangeEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub lines: [String; 4],
    pub is_front: bool,
    pub cancelled: bool,
}

impl Event for SignChangeEvent {
    fn name(&self) -> &'static str {
        "SignChangeEvent"
    }
}

impl Cancellable for SignChangeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
