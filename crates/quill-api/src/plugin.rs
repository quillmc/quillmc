//! Plugin definition and lifecycle traits.

use crate::event::*;

#[derive(Debug, Clone, Default)]
pub struct PluginMetadata {
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub is_script: bool,
}

pub trait Plugin: Send + Sync {
    fn metadata(&self) -> PluginMetadata;
    fn event_priority(&self, _event_name: &str) -> EventPriority {
        EventPriority::Normal
    }
    fn on_enable(&mut self) {}
    fn on_disable(&mut self) {}
    fn on_scheduled_task(&mut self, _callback: &str) {}
    fn on_chunk_generate(
        &mut self,
        _world_name: &str,
        _chunk_x: i32,
        _chunk_z: i32,
        _buffer: &mut crate::world::ChunkBuffer,
    ) {
    }
    fn on_mob_ai_tick(
        &mut self,
        _entity_id: i32,
        _kind: &str,
        _x: f64,
        _y: f64,
        _z: f64,
    ) -> Option<[f64; 3]> {
        None
    }
    fn on_custom_block_tick(&mut self, _name: &str, _world: &str, _pos: [i32; 3]) {}
    fn on_custom_entity_tick(
        &mut self,
        _entity_id: i32,
        _name: &str,
        _pos: [f64; 3],
        _health: f32,
    ) {
    }
    fn on_raw_event(&mut self, _name: &str, _payload: &str) {}
    fn on_service_call(&mut self, _service: &str, _payload: &str) {}

    // Server lifecycle events
    fn on_server_init(&mut self, _event: &ServerInitEvent) {}
    fn on_server_shutdown(&mut self, _event: &ServerShutdownEvent) {}
    fn on_server_tick(&mut self, _event: &ServerTickEvent) {}
    fn on_server_command(&mut self, _event: &mut ServerCommandEvent) {}
    fn on_server_list_ping(&mut self, _event: &mut ServerListPingEvent) {}
    fn on_broadcast_message(&mut self, _event: &mut BroadcastMessageEvent) {}

    // Player events
    fn on_player_login(&mut self, _event: &mut PlayerLoginEvent) {}
    fn on_player_join(&mut self, _event: &PlayerJoinEvent) {}
    fn on_player_quit(&mut self, _event: &PlayerQuitEvent) {}
    fn on_player_chat(&mut self, _event: &mut PlayerChatEvent) {}
    fn on_player_command(&mut self, _event: &mut PlayerCommandPreprocessEvent) {}
    fn on_player_move(&mut self, _event: &mut PlayerMoveEvent) {}
    fn on_player_teleport(&mut self, _event: &mut PlayerTeleportEvent) {}
    fn on_player_interact(&mut self, _event: &mut PlayerInteractEvent) {}
    fn on_player_bucket_empty(&mut self, _event: &mut PlayerBucketEmptyEvent) {}
    fn on_player_bucket_fill(&mut self, _event: &mut PlayerBucketFillEvent) {}
    fn on_player_shear_entity(&mut self, _event: &mut PlayerShearEntityEvent) {}
    fn on_player_harvest_block(&mut self, _event: &mut PlayerHarvestBlockEvent) {}
    fn on_player_interact_entity(&mut self, _event: &mut PlayerInteractEntityEvent) {}
    fn on_player_death(&mut self, _event: &PlayerDeathEvent) {}
    fn on_player_respawn(&mut self, _event: &mut PlayerRespawnEvent) {}
    fn on_player_drop_item(&mut self, _event: &mut PlayerDropItemEvent) {}
    fn on_player_pickup_item(&mut self, _event: &mut PlayerPickupItemEvent) {}
    fn on_player_item_consume(&mut self, _event: &mut PlayerItemConsumeEvent) {}
    fn on_player_game_mode_change(&mut self, _event: &mut PlayerGameModeChangeEvent) {}
    fn on_player_toggle_sneak(&mut self, _event: &mut PlayerToggleSneakEvent) {}
    fn on_player_toggle_sprint(&mut self, _event: &mut PlayerToggleSprintEvent) {}
    fn on_player_toggle_flight(&mut self, _event: &mut PlayerToggleFlightEvent) {}
    fn on_player_item_held(&mut self, _event: &mut PlayerItemHeldEvent) {}
    fn on_player_swap_hand_items(&mut self, _event: &mut PlayerSwapHandItemsEvent) {}
    fn on_player_advancement_done(&mut self, _event: &PlayerAdvancementDoneEvent) {}
    fn on_player_exp_change(&mut self, _event: &mut PlayerExpChangeEvent) {}
    fn on_player_level_change(&mut self, _event: &PlayerLevelChangeEvent) {}
    fn on_player_portal(&mut self, _event: &mut PlayerPortalEvent) {}
    fn on_player_kick(&mut self, _event: &mut PlayerKickEvent) {}
    fn on_player_bed_enter(&mut self, _event: &mut PlayerBedEnterEvent) {}
    fn on_player_bed_leave(&mut self, _event: &PlayerBedLeaveEvent) {}
    fn on_player_animation(&mut self, _event: &mut PlayerAnimationEvent) {}

    // Block events
    fn on_block_break(&mut self, _event: &mut BlockBreakEvent) {}
    fn on_block_place(&mut self, _event: &mut BlockPlaceEvent) {}
    fn on_block_damage(&mut self, _event: &mut BlockDamageEvent) {}
    fn on_block_burn(&mut self, _event: &mut BlockBurnEvent) {}
    fn on_block_ignite(&mut self, _event: &mut BlockIgniteEvent) {}
    fn on_block_explode(&mut self, _event: &mut BlockExplodeEvent) {}
    fn on_block_from_to(&mut self, _event: &mut BlockFromToEvent) {}
    fn on_block_grow(&mut self, _event: &mut BlockGrowEvent) {}
    fn on_block_spread(&mut self, _event: &mut BlockSpreadEvent) {}
    fn on_block_piston_extend(&mut self, _event: &mut BlockPistonExtendEvent) {}
    fn on_block_piston_retract(&mut self, _event: &mut BlockPistonRetractEvent) {}
    fn on_block_fade(&mut self, _event: &mut BlockFadeEvent) {}
    fn on_block_form(&mut self, _event: &mut BlockFormEvent) {}
    fn on_block_redstone(&mut self, _event: &BlockRedstoneEvent) {}
    fn on_sign_change(&mut self, _event: &mut SignChangeEvent) {}

    // Entity events
    fn on_entity_damage(&mut self, _event: &mut EntityDamageEvent) {}
    fn on_entity_damage_by_entity(&mut self, _event: &mut EntityDamageByEntityEvent) {}
    fn on_entity_damage_by_block(&mut self, _event: &mut EntityDamageByBlockEvent) {}
    fn on_entity_death(&mut self, _event: &EntityDeathEvent) {}
    fn on_entity_spawn(&mut self, _event: &mut EntitySpawnEvent) {}
    fn on_creature_spawn(&mut self, _event: &mut CreatureSpawnEvent) {}
    fn on_item_spawn(&mut self, _event: &mut ItemSpawnEvent) {}
    fn on_item_despawn(&mut self, _event: &mut ItemDespawnEvent) {}
    fn on_entity_target(&mut self, _event: &mut EntityTargetEvent) {}
    fn on_entity_explode(&mut self, _event: &mut EntityExplodeEvent) {}
    fn on_projectile_launch(&mut self, _event: &mut ProjectileLaunchEvent) {}
    fn on_projectile_hit(&mut self, _event: &mut ProjectileHitEvent) {}
    fn on_entity_shoot_bow(&mut self, _event: &mut EntityShootBowEvent) {}
    fn on_food_level_change(&mut self, _event: &mut FoodLevelChangeEvent) {}
    fn on_entity_potion_effect(&mut self, _event: &mut EntityPotionEffectEvent) {}
    fn on_explosion_prime(&mut self, _event: &mut ExplosionPrimeEvent) {}
    fn on_entity_combust(&mut self, _event: &mut EntityCombustEvent) {}
    fn on_entity_combust_by_entity(&mut self, _event: &mut EntityCombustByEntityEvent) {}
    fn on_entity_regain_health(&mut self, _event: &mut EntityRegainHealthEvent) {}
    fn on_entity_change_block(&mut self, _event: &mut EntityChangeBlockEvent) {}
    fn on_entity_teleport(&mut self, _event: &mut EntityTeleportEvent) {}

    // GUI & Inventory events
    fn on_inventory_click(&mut self, _event: &mut InventoryClickEvent) {}
    fn on_inventory_close(&mut self, _event: &InventoryCloseEvent) {}
    fn on_inventory_open(&mut self, _event: &mut InventoryOpenEvent) {}
    fn on_inventory_drag(&mut self, _event: &mut InventoryDragEvent) {}
    fn on_craft_item(&mut self, _event: &mut CraftItemEvent) {}
    fn on_prepare_item_craft(&mut self, _event: &PrepareItemCraftEvent) {}
    fn on_enchant_item(&mut self, _event: &mut EnchantItemEvent) {}
    fn on_furnace_smelt(&mut self, _event: &mut FurnaceSmeltEvent) {}
    fn on_furnace_burn(&mut self, _event: &mut FurnaceBurnEvent) {}
    fn on_brew(&mut self, _event: &mut BrewEvent) {}

    // World & Environment events
    fn on_world_load(&mut self, _event: &WorldLoadEvent) {}
    fn on_world_unload(&mut self, _event: &mut WorldUnloadEvent) {}
    fn on_world_save(&mut self, _event: &WorldSaveEvent) {}
    fn on_chunk_load(&mut self, _event: &ChunkLoadEvent) {}
    fn on_chunk_unload(&mut self, _event: &mut ChunkUnloadEvent) {}
    fn on_portal_create(&mut self, _event: &mut PortalCreateEvent) {}
    fn on_time_skip(&mut self, _event: &mut TimeSkipEvent) {}

    // Weather events
    fn on_weather_change(&mut self, _event: &mut WeatherChangeEvent) {}
    fn on_thunder_change(&mut self, _event: &mut ThunderChangeEvent) {}
    fn on_lightning_strike(&mut self, _event: &mut LightningStrikeEvent) {}

    // Vehicle events
    fn on_vehicle_enter(&mut self, _event: &mut VehicleEnterEvent) {}
    fn on_vehicle_exit(&mut self, _event: &mut VehicleExitEvent) {}
    fn on_vehicle_damage(&mut self, _event: &mut VehicleDamageEvent) {}
    fn on_vehicle_destroy(&mut self, _event: &mut VehicleDestroyEvent) {}
    fn on_structure_grow(&mut self, _event: &mut StructureGrowEvent) {}
    fn on_player_resource_pack_status(&mut self, _event: &mut PlayerResourcePackStatusEvent) {}
    fn on_vehicle_move(&mut self, _event: &VehicleMoveEvent) {}

    // Network & Proxy channels
    fn on_packet_send(&mut self, _event: &mut PacketSendEvent) {}
    fn on_packet_receive(&mut self, _event: &mut PacketReceiveEvent) {}
    fn on_plugin_message(&mut self, _event: &mut PluginMessageEvent) {}
}
