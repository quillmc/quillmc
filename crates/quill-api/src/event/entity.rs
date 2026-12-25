//! Entity-related events mirroring Paper/Bukkit's `org.bukkit.event.entity.*`.

use crate::event::{Cancellable, Event};
use crate::item::ItemStack;
use crate::types::{BlockPos, DamageCause, Location, PlayerRef, RegainReason, SpawnReason};

/// A mob or player is about to change the block at `pos` from `from_block` to `to_block`.
#[derive(Debug, Clone)]
pub struct EntityChangeBlockEvent {
    pub entity_id: i32,
    pub player: Option<PlayerRef>,
    pub pos: BlockPos,
    pub from_block: String,
    pub to_block: String,
    pub cancelled: bool,
}

impl Event for EntityChangeBlockEvent {
    fn name(&self) -> &'static str {
        "EntityChangeBlockEvent"
    }
}

impl Cancellable for EntityChangeBlockEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityDamageEvent {
    pub target_entity_id: i32,
    pub attacker_player: Option<PlayerRef>,
    pub damage: f32,
    pub cancelled: bool,
}

impl Event for EntityDamageEvent {
    fn name(&self) -> &'static str {
        "EntityDamageEvent"
    }
}

impl Cancellable for EntityDamageEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityDamageByEntityEvent {
    pub target_entity_id: i32,
    pub damager_entity_id: i32,
    pub damager_player: Option<PlayerRef>,
    pub damage: f32,
    pub cause: DamageCause,
    pub cancelled: bool,
}

impl Event for EntityDamageByEntityEvent {
    fn name(&self) -> &'static str {
        "EntityDamageByEntityEvent"
    }
}

impl Cancellable for EntityDamageByEntityEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityDamageByBlockEvent {
    pub target_entity_id: i32,
    pub damager_block: Option<BlockPos>,
    pub damage: f32,
    pub cause: DamageCause,
    pub cancelled: bool,
}

impl Event for EntityDamageByBlockEvent {
    fn name(&self) -> &'static str {
        "EntityDamageByBlockEvent"
    }
}

impl Cancellable for EntityDamageByBlockEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityDeathEvent {
    pub entity_id: i32,
    pub killer_player: Option<PlayerRef>,
    pub drops: Vec<ItemStack>,
    pub dropped_exp: i32,
}

impl Event for EntityDeathEvent {
    fn name(&self) -> &'static str {
        "EntityDeathEvent"
    }
}

#[derive(Debug, Clone)]
pub struct EntitySpawnEvent {
    pub entity_id: i32,
    pub entity_type: String,
    pub location: Location,
    pub cancelled: bool,
}

impl Event for EntitySpawnEvent {
    fn name(&self) -> &'static str {
        "EntitySpawnEvent"
    }
}

impl Cancellable for EntitySpawnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct CreatureSpawnEvent {
    pub entity_id: i32,
    pub entity_type: String,
    pub location: Location,
    pub spawn_reason: SpawnReason,
    pub cancelled: bool,
}

impl Event for CreatureSpawnEvent {
    fn name(&self) -> &'static str {
        "CreatureSpawnEvent"
    }
}

impl Cancellable for CreatureSpawnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ItemSpawnEvent {
    pub entity_id: i32,
    pub item: ItemStack,
    pub location: Location,
    pub cancelled: bool,
}

impl Event for ItemSpawnEvent {
    fn name(&self) -> &'static str {
        "ItemSpawnEvent"
    }
}

impl Cancellable for ItemSpawnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ItemDespawnEvent {
    pub entity_id: i32,
    pub location: Location,
    pub cancelled: bool,
}

impl Event for ItemDespawnEvent {
    fn name(&self) -> &'static str {
        "ItemDespawnEvent"
    }
}

impl Cancellable for ItemDespawnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityTargetEvent {
    pub entity_id: i32,
    pub target_entity_id: Option<i32>,
    pub cancelled: bool,
}

impl Event for EntityTargetEvent {
    fn name(&self) -> &'static str {
        "EntityTargetEvent"
    }
}

impl Cancellable for EntityTargetEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityExplodeEvent {
    pub entity_id: i32,
    pub location: Location,
    pub radius: f32,
    pub affected_blocks: Vec<BlockPos>,
    pub cancelled: bool,
}

impl Event for EntityExplodeEvent {
    fn name(&self) -> &'static str {
        "EntityExplodeEvent"
    }
}

impl Cancellable for EntityExplodeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ExplosionPrimeEvent {
    pub entity_id: i32,
    pub radius: f32,
    pub fire: bool,
    pub cancelled: bool,
}

impl Event for ExplosionPrimeEvent {
    fn name(&self) -> &'static str {
        "ExplosionPrimeEvent"
    }
}

impl Cancellable for ExplosionPrimeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityRegainHealthEvent {
    pub entity_id: i32,
    pub amount: f32,
    pub reason: RegainReason,
    pub cancelled: bool,
}

impl Event for EntityRegainHealthEvent {
    fn name(&self) -> &'static str {
        "EntityRegainHealthEvent"
    }
}

impl Cancellable for EntityRegainHealthEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct FoodLevelChangeEvent {
    pub player: PlayerRef,
    pub food_level: i32,
    pub cancelled: bool,
}

impl Event for FoodLevelChangeEvent {
    fn name(&self) -> &'static str {
        "FoodLevelChangeEvent"
    }
}

impl Cancellable for FoodLevelChangeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ProjectileLaunchEvent {
    pub entity_id: i32,
    pub shooter_entity_id: Option<i32>,
    pub cancelled: bool,
}

impl Event for ProjectileLaunchEvent {
    fn name(&self) -> &'static str {
        "ProjectileLaunchEvent"
    }
}

impl Cancellable for ProjectileLaunchEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ProjectileHitEvent {
    pub entity_id: i32,
    pub hit_entity_id: Option<i32>,
    pub hit_block: Option<BlockPos>,
    pub cancelled: bool,
}

impl Event for ProjectileHitEvent {
    fn name(&self) -> &'static str {
        "ProjectileHitEvent"
    }
}

impl Cancellable for ProjectileHitEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityShootBowEvent {
    pub entity_id: i32,
    pub bow: ItemStack,
    pub projectile_entity_id: i32,
    pub force: f32,
    pub cancelled: bool,
}

impl Event for EntityShootBowEvent {
    fn name(&self) -> &'static str {
        "EntityShootBowEvent"
    }
}

impl Cancellable for EntityShootBowEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityCombustEvent {
    pub entity_id: i32,
    pub duration_secs: f32,
    pub cancelled: bool,
}

impl Event for EntityCombustEvent {
    fn name(&self) -> &'static str {
        "EntityCombustEvent"
    }
}

impl Cancellable for EntityCombustEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityCombustByEntityEvent {
    pub entity_id: i32,
    pub combuster_entity_id: i32,
    pub duration_secs: f32,
    pub cancelled: bool,
}

impl Event for EntityCombustByEntityEvent {
    fn name(&self) -> &'static str {
        "EntityCombustByEntityEvent"
    }
}

impl Cancellable for EntityCombustByEntityEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityPotionEffectEvent {
    pub entity_id: i32,
    pub effect_id: i32,
    pub duration_ticks: i32,
    pub amplifier: i32,
    pub cancelled: bool,
}

impl Event for EntityPotionEffectEvent {
    fn name(&self) -> &'static str {
        "EntityPotionEffectEvent"
    }
}

impl Cancellable for EntityPotionEffectEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EntityTeleportEvent {
    pub entity_id: i32,
    pub from: Location,
    pub to: Location,
    pub cancelled: bool,
}

impl Event for EntityTeleportEvent {
    fn name(&self) -> &'static str {
        "EntityTeleportEvent"
    }
}

impl Cancellable for EntityTeleportEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
