//! Virtual (client-side only) packet, entity, and block system.
//!
//! Allows creating entities and blocks that exist strictly on the client(s)
//! via packets without being ticked, simulated, or stored in the authoritative
//! server world.

use serde::{Deserialize, Serialize};

/// Represents a fake block displayed only to client(s) without altering
/// the authoritative server chunk storage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualBlock {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub block_state_id: u32,
}

/// Represents an entity that exists only on client(s) (Holograms, NPCs,
/// Armor Stand markers, Display entities) with zero server-side physics/ticking cost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VirtualEntity {
    pub entity_id: i32,
    pub entity_type_id: i32,
    pub uuid: u128,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub custom_name: Option<String>,
    pub invisible: bool,
    pub glowing: bool,
}

impl VirtualEntity {
    pub fn new(entity_id: i32, entity_type_id: i32, x: f64, y: f64, z: f64) -> Self {
        Self {
            entity_id,
            entity_type_id,
            uuid: rand_or_fixed_uuid(entity_id),
            x,
            y,
            z,
            yaw: 0.0,
            pitch: 0.0,
            custom_name: None,
            invisible: false,
            glowing: false,
        }
    }
}

fn rand_or_fixed_uuid(id: i32) -> u128 {
    (0x0000_1337_0000_0000_u128) | (id as u32 as u128)
}

/// Actions dispatched by plugins or WASM to manipulate virtual elements,
/// player states, or world blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VirtualAction {
    /// Send a fake block to a specific player (None = all players).
    SendFakeBlock {
        target_player: Option<u128>,
        x: i32,
        y: i32,
        z: i32,
        block_state_id: u32,
    },
    /// Spawn a client-side only entity.
    SpawnVirtualEntity {
        target_player: Option<u128>,
        entity: VirtualEntity,
    },
    /// Remove client-side entity from client view.
    DestroyVirtualEntity {
        target_player: Option<u128>,
        entity_ids: Vec<i32>,
    },
    /// Attach virtual entity as passenger of another entity (e.g. TextDisplay nametag on player).
    AttachPassengers {
        target_player: Option<u128>,
        vehicle_entity_id: i32,
        passenger_entity_ids: Vec<i32>,
    },
    /// Spawn a virtual TextDisplay entity with full metadata (translation, billboard, text, opacity, see_through, background).
    SpawnTextDisplay {
        target_player: Option<u128>,
        entity_id: i32,
        uuid: u128,
        x: f64,
        y: f64,
        z: f64,
        translation_y: f32,
        billboard: u8,
        text: String,
        opacity: i8,
        see_through: bool,
        background: i32,
    },
    /// Update an existing virtual TextDisplay metadata.
    UpdateTextDisplay {
        target_player: Option<u128>,
        entity_id: i32,
        translation_y: Option<f32>,
        text: Option<String>,
        opacity: Option<i8>,
        see_through: Option<bool>,
        background: Option<i32>,
    },
    /// Move a client-side entity.
    TeleportVirtualEntity {
        target_player: Option<u128>,
        entity_id: i32,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    /// Teleport an actual player.
    TeleportPlayer {
        player_uuid: u128,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    /// Send Title & Subtitle.
    SendTitle {
        player_uuid: u128,
        title: String,
        subtitle: Option<String>,
    },
    /// Send Action Bar message.
    SendActionBar {
        player_uuid: u128,
        message: String,
    },
    /// Change player game mode (0: survival, 1: creative, 2: adventure, 3: spectator).
    SetPlayerGameMode {
        player_uuid: u128,
        game_mode: i32,
    },
    /// Toggle player flying.
    SetPlayerFlying {
        player_uuid: u128,
        flying: bool,
    },
    /// Modify real block in the server world.
    SetWorldBlock {
        x: i32,
        y: i32,
        z: i32,
        block_state_id: u32,
    },
    /// Push a server resource pack to client (for Nexo textures, 3D models, glyphs).
    SendResourcePack {
        player_uuid: u128,
        url: String,
        hash: String,
        required: bool,
        prompt: Option<String>,
    },
    /// Open a container GUI for a player (Chest GUI, Shop, Menu).
    OpenScreen {
        player_uuid: u128,
        container_id: i32,
        menu_type: i32,
        title: String,
    },
    /// Set a slot in an opened container.
    SetContainerSlot {
        player_uuid: u128,
        container_id: i32,
        slot: i16,
        item: Option<crate::item::ItemStack>,
    },
    /// Give an item directly to a player's inventory.
    GiveItem {
        player_uuid: u128,
        item: crate::item::ItemStack,
    },
    /// Send plugin message over custom channel (BungeeCord / Velocity proxy channel).
    SendPluginMessage {
        player_uuid: u128,
        channel: String,
        data: Vec<u8>,
    },
    /// Batch modification of real blocks in the server world (WorldEdit / FAWE / Schematic).
    SetBlockBatch {
        blocks: Vec<(crate::types::BlockPos, u32)>,
    },
    /// Show or create a BossBar at the top of the client screen.
    ShowBossBar {
        player_uuid: Option<u128>,
        bar_id: u128,
        title: String,
        progress: f32,
        color: i32,
        overlay: i32,
    },
    /// Update existing BossBar progress (0.0 to 1.0).
    UpdateBossBar {
        player_uuid: Option<u128>,
        bar_id: u128,
        progress: f32,
    },
    /// Remove BossBar.
    RemoveBossBar {
        player_uuid: Option<u128>,
        bar_id: u128,
    },
    /// Set or create a Scoreboard objective (slot 0: list/TAB, 1: sidebar, 2: below name).
    SetScoreboardObjective {
        player_uuid: Option<u128>,
        name: String,
        title: String,
        slot: i32,
    },
    /// Set a line / score on an objective.
    SetScoreboardScore {
        player_uuid: Option<u128>,
        objective: String,
        owner: String,
        score: i32,
    },
    /// Reset/remove a score line.
    ResetScoreboardScore {
        player_uuid: Option<u128>,
        objective: Option<String>,
        owner: String,
    },
    /// Configure a Scoreboard team (TAB colors, prefix, suffix, collision rules).
    SetScoreboardTeam {
        player_uuid: Option<u128>,
        name: String,
        prefix: Option<String>,
        suffix: Option<String>,
        color: Option<i32>,
        players: Vec<String>,
    },
    /// Draw pixel updates to a Minecraft Filled Map (ImageOnMap, custom mini-maps).
    DrawMap {
        player_uuid: Option<u128>,
        map_id: i32,
        start_x: u8,
        start_y: u8,
        width: u8,
        height: u8,
        colors: Vec<u8>,
    },
    /// Display an Advancement Toast popup in the top-right corner of the client screen.
    SendToast {
        player_uuid: Option<u128>,
        title: String,
        description: String,
        icon_item_id: u32,
        frame: i32, // 0 = task, 1 = challenge, 2 = goal
    },
    /// Send a chat or system message to a specific player (None = broadcast to all online players).
    SendMessage {
        player_uuid: Option<u128>,
        message: String,
    },
    /// Play a sound at location.
    PlaySound {
        target_player: Option<u128>,
        sound: String,
        category: i32,
        x: f64,
        y: f64,
        z: f64,
        volume: f32,
        pitch: f32,
    },
    /// Spawn particle effect.
    SpawnParticle {
        target_player: Option<u128>,
        particle_id: i32,
        x: f64,
        y: f64,
        z: f64,
        offset_x: f32,
        offset_y: f32,
        offset_z: f32,
        count: i32,
        speed: f32,
    },
    /// Trigger an explosion.
    CreateExplosion {
        x: f64,
        y: f64,
        z: f64,
        power: f32,
        fire: bool,
    },
    /// Set world weather.
    SetWeather {
        raining: bool,
        thundering: bool,
    },
    /// Set world time of day.
    SetTime {
        time: i64,
    },
    /// Disconnect a player with a custom reason.
    KickPlayer {
        player_uuid: u128,
        reason: String,
    },
    /// Set player health and food stats.
    SetPlayerHealth {
        player_uuid: u128,
        health: f32,
        food: i32,
        saturation: f32,
    },
    /// Set player velocity / motion vector.
    SetPlayerVelocity {
        player_uuid: u128,
        vx: f64,
        vy: f64,
        vz: f64,
    },
    /// Open a merchant / villager trading window for a player.
    OpenMerchant {
        player_uuid: u128,
        title: String,
        offers: Vec<crate::types::MerchantOffer>,
        level: i32,
        xp: i32,
    },
    /// Adjust a villager's gossip / reputation towards a specific player.
    SetVillagerGossip {
        villager_entity_id: i32,
        player_uuid: u128,
        gossip_type: crate::types::GossipType,
        value: i32,
    },
}
