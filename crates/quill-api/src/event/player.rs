//! Player-related events mirroring Paper/Bukkit's `org.bukkit.event.player.*`.

use crate::event::{Cancellable, Event};
use crate::item::ItemStack;
use crate::types::{
    BlockPos, GameMode, Location, PlayerAnimationType, PlayerRef, ResourcePackStatus, TeleportCause,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractAction {
    RightClickBlock,
    RightClickAir,
    RightClickEntity,
    LeftClickBlock,
    LeftClickAir,
    LeftClickEntity,
    Physical,
}

impl InteractAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            InteractAction::RightClickBlock => "RIGHT_CLICK_BLOCK",
            InteractAction::RightClickAir => "RIGHT_CLICK_AIR",
            InteractAction::RightClickEntity => "RIGHT_CLICK_ENTITY",
            InteractAction::LeftClickBlock => "LEFT_CLICK_BLOCK",
            InteractAction::LeftClickAir => "LEFT_CLICK_AIR",
            InteractAction::LeftClickEntity => "LEFT_CLICK_ENTITY",
            InteractAction::Physical => "PHYSICAL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerLoginEvent {
    pub player: PlayerRef,
    pub address: String,
    pub cancelled: bool,
    pub kick_message: Option<String>,
}

impl PlayerLoginEvent {
    pub fn new(player: PlayerRef) -> Self {
        Self {
            player,
            address: String::new(),
            cancelled: false,
            kick_message: None,
        }
    }

    pub fn disallow(&mut self, message: impl Into<String>) {
        self.cancelled = true;
        self.kick_message = Some(message.into());
    }

    pub fn allow(&mut self) {
        self.cancelled = false;
        self.kick_message = None;
    }
}

impl Event for PlayerLoginEvent {
    fn name(&self) -> &'static str {
        "PlayerLoginEvent"
    }
}

impl Cancellable for PlayerLoginEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerJoinEvent {
    pub player: PlayerRef,
    pub join_message: Option<String>,
}

impl Event for PlayerJoinEvent {
    fn name(&self) -> &'static str {
        "PlayerJoinEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerQuitEvent {
    pub player: PlayerRef,
    pub quit_message: Option<String>,
}

impl Event for PlayerQuitEvent {
    fn name(&self) -> &'static str {
        "PlayerQuitEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerChatEvent {
    pub player: PlayerRef,
    pub message: String,
    pub cancelled: bool,
    pub formatted: Option<String>,
}

impl PlayerChatEvent {
    pub fn new(player: PlayerRef, message: impl Into<String>) -> Self {
        Self {
            player,
            message: message.into(),
            cancelled: false,
            formatted: None,
        }
    }
}

impl Event for PlayerChatEvent {
    fn name(&self) -> &'static str {
        "PlayerChatEvent"
    }
}

impl Cancellable for PlayerChatEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerCommandPreprocessEvent {
    pub player: PlayerRef,
    pub command: String,
    pub cancelled: bool,
}

impl Event for PlayerCommandPreprocessEvent {
    fn name(&self) -> &'static str {
        "PlayerCommandPreprocessEvent"
    }
}

impl Cancellable for PlayerCommandPreprocessEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerMoveEvent {
    pub player: PlayerRef,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub cancelled: bool,
}

impl Event for PlayerMoveEvent {
    fn name(&self) -> &'static str {
        "PlayerMoveEvent"
    }
}

impl Cancellable for PlayerMoveEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerTeleportEvent {
    pub player: PlayerRef,
    pub from: Location,
    pub to: Location,
    pub cause: TeleportCause,
    pub cancelled: bool,
}

impl Event for PlayerTeleportEvent {
    fn name(&self) -> &'static str {
        "PlayerTeleportEvent"
    }
}

impl Cancellable for PlayerTeleportEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerInteractEvent {
    pub player: PlayerRef,
    pub action: InteractAction,
    pub hand: i32,
    pub item: Option<String>,
    pub target_entity_id: Option<i32>,
    pub target_block: Option<BlockPos>,
    pub cancelled: bool,
}

impl Event for PlayerInteractEvent {
    fn name(&self) -> &'static str {
        "PlayerInteractEvent"
    }
}

impl Cancellable for PlayerInteractEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerInteractEntityEvent {
    pub player: PlayerRef,
    pub target_entity_id: i32,
    pub hand: i32,
    pub cancelled: bool,
}

impl Event for PlayerInteractEntityEvent {
    fn name(&self) -> &'static str {
        "PlayerInteractEntityEvent"
    }
}

impl Cancellable for PlayerInteractEntityEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerDeathEvent {
    pub player: PlayerRef,
    pub death_message: Option<String>,
    pub keep_inventory: bool,
    pub keep_level: bool,
    pub drops: Vec<ItemStack>,
    pub dropped_exp: i32,
}

impl Event for PlayerDeathEvent {
    fn name(&self) -> &'static str {
        "PlayerDeathEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerRespawnEvent {
    pub player: PlayerRef,
    pub respawn_location: Location,
    pub is_bed_spawn: bool,
    pub is_anchor_spawn: bool,
}

impl Event for PlayerRespawnEvent {
    fn name(&self) -> &'static str {
        "PlayerRespawnEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerDropItemEvent {
    pub player: PlayerRef,
    pub item: ItemStack,
    pub cancelled: bool,
}

impl Event for PlayerDropItemEvent {
    fn name(&self) -> &'static str {
        "PlayerDropItemEvent"
    }
}

impl Cancellable for PlayerDropItemEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerPickupItemEvent {
    pub player: PlayerRef,
    pub item: ItemStack,
    pub remaining: i32,
    pub cancelled: bool,
}

impl Event for PlayerPickupItemEvent {
    fn name(&self) -> &'static str {
        "PlayerPickupItemEvent"
    }
}

impl Cancellable for PlayerPickupItemEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerItemConsumeEvent {
    pub player: PlayerRef,
    pub item: ItemStack,
    pub cancelled: bool,
}

impl Event for PlayerItemConsumeEvent {
    fn name(&self) -> &'static str {
        "PlayerItemConsumeEvent"
    }
}

impl Cancellable for PlayerItemConsumeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerGameModeChangeEvent {
    pub player: PlayerRef,
    pub new_game_mode: GameMode,
    pub cancelled: bool,
}

impl Event for PlayerGameModeChangeEvent {
    fn name(&self) -> &'static str {
        "PlayerGameModeChangeEvent"
    }
}

impl Cancellable for PlayerGameModeChangeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerToggleSneakEvent {
    pub player: PlayerRef,
    pub is_sneaking: bool,
    pub cancelled: bool,
}

impl Event for PlayerToggleSneakEvent {
    fn name(&self) -> &'static str {
        "PlayerToggleSneakEvent"
    }
}

impl Cancellable for PlayerToggleSneakEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerToggleSprintEvent {
    pub player: PlayerRef,
    pub is_sprinting: bool,
    pub cancelled: bool,
}

impl Event for PlayerToggleSprintEvent {
    fn name(&self) -> &'static str {
        "PlayerToggleSprintEvent"
    }
}

impl Cancellable for PlayerToggleSprintEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerToggleFlightEvent {
    pub player: PlayerRef,
    pub is_flying: bool,
    pub cancelled: bool,
}

impl Event for PlayerToggleFlightEvent {
    fn name(&self) -> &'static str {
        "PlayerToggleFlightEvent"
    }
}

impl Cancellable for PlayerToggleFlightEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerItemHeldEvent {
    pub player: PlayerRef,
    pub previous_slot: i32,
    pub new_slot: i32,
    pub cancelled: bool,
}

impl Event for PlayerItemHeldEvent {
    fn name(&self) -> &'static str {
        "PlayerItemHeldEvent"
    }
}

impl Cancellable for PlayerItemHeldEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerSwapHandItemsEvent {
    pub player: PlayerRef,
    pub main_hand_item: Option<ItemStack>,
    pub off_hand_item: Option<ItemStack>,
    pub cancelled: bool,
}

impl Event for PlayerSwapHandItemsEvent {
    fn name(&self) -> &'static str {
        "PlayerSwapHandItemsEvent"
    }
}

impl Cancellable for PlayerSwapHandItemsEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerAdvancementDoneEvent {
    pub player: PlayerRef,
    pub advancement_id: String,
}

impl Event for PlayerAdvancementDoneEvent {
    fn name(&self) -> &'static str {
        "PlayerAdvancementDoneEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerKickEvent {
    pub player: PlayerRef,
    pub reason: String,
    pub leave_message: Option<String>,
    pub cancelled: bool,
}

impl Event for PlayerKickEvent {
    fn name(&self) -> &'static str {
        "PlayerKickEvent"
    }
}

impl Cancellable for PlayerKickEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerLevelChangeEvent {
    pub player: PlayerRef,
    pub old_level: i32,
    pub new_level: i32,
}

impl Event for PlayerLevelChangeEvent {
    fn name(&self) -> &'static str {
        "PlayerLevelChangeEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerExpChangeEvent {
    pub player: PlayerRef,
    pub amount: i32,
}

impl Event for PlayerExpChangeEvent {
    fn name(&self) -> &'static str {
        "PlayerExpChangeEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerBedEnterEvent {
    pub player: PlayerRef,
    pub bed: BlockPos,
    pub cancelled: bool,
}

impl Event for PlayerBedEnterEvent {
    fn name(&self) -> &'static str {
        "PlayerBedEnterEvent"
    }
}

impl Cancellable for PlayerBedEnterEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerBedLeaveEvent {
    pub player: PlayerRef,
    pub bed: BlockPos,
}

impl Event for PlayerBedLeaveEvent {
    fn name(&self) -> &'static str {
        "PlayerBedLeaveEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerResourcePackStatusEvent {
    pub player: PlayerRef,
    pub status: ResourcePackStatus,
}

impl Event for PlayerResourcePackStatusEvent {
    fn name(&self) -> &'static str {
        "PlayerResourcePackStatusEvent"
    }
}

#[derive(Debug, Clone)]
pub struct PlayerAnimationEvent {
    pub player: PlayerRef,
    pub animation_type: PlayerAnimationType,
    pub cancelled: bool,
}

impl Event for PlayerAnimationEvent {
    fn name(&self) -> &'static str {
        "PlayerAnimationEvent"
    }
}

impl Cancellable for PlayerAnimationEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerPortalEvent {
    pub player: PlayerRef,
    pub from_dimension: String,
    pub to_dimension: String,
    pub cause: String,
    pub cancelled: bool,
}

impl Event for PlayerPortalEvent {
    fn name(&self) -> &'static str {
        "PlayerPortalEvent"
    }
}

impl Cancellable for PlayerPortalEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerBucketEmptyEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub fluid: String,
    pub cancelled: bool,
}

impl Event for PlayerBucketEmptyEvent {
    fn name(&self) -> &'static str {
        "PlayerBucketEmptyEvent"
    }
}

impl Cancellable for PlayerBucketEmptyEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerBucketFillEvent {
    pub player: PlayerRef,
    pub pos: BlockPos,
    pub item: String,
    pub cancelled: bool,
}

impl Event for PlayerBucketFillEvent {
    fn name(&self) -> &'static str {
        "PlayerBucketFillEvent"
    }
}

impl Cancellable for PlayerBucketFillEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PlayerShearEntityEvent {
    pub player: PlayerRef,
    pub entity_id: i32,
    pub off_hand: bool,
    pub cancelled: bool,
}

impl Event for PlayerShearEntityEvent {
    fn name(&self) -> &'static str {
        "PlayerShearEntityEvent"
    }
}

impl Cancellable for PlayerShearEntityEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
