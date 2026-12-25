//! Virtual (client-side only) packet, entity, and block system.
//!
//! Allows creating entities and blocks that exist strictly on the client(s)
//! via packets without being ticked, simulated, or stored in the authoritative
//! server world.

use serde::{Deserialize, Serialize};
use std::fmt;

fn ser_u128<S: serde::Serializer>(value: &u128, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&value.to_string())
}

fn ser_opt_u128<S: serde::Serializer>(
    value: &Option<u128>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.serialize_some(&value.to_string()),
        None => serializer.serialize_none(),
    }
}

fn de_u128<'de, D>(deserializer: D) -> Result<u128, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct U128Visitor;
    impl serde::de::Visitor<'_> for U128Visitor {
        type Value = u128;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a decimal UUID string or integer")
        }
        fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<u128, E> {
            Ok(u128::from(value))
        }
        fn visit_u128<E: serde::de::Error>(self, value: u128) -> Result<u128, E> {
            Ok(value)
        }
        fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<u128, E> {
            u128::try_from(value).map_err(|_| E::custom("negative UUID"))
        }
        fn visit_f64<E: serde::de::Error>(self, _value: f64) -> Result<u128, E> {
            Err(E::custom(
                "UUID numbers above u64 are not supported; use a decimal string",
            ))
        }
        fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<u128, E> {
            value.parse().map_err(|_| E::custom("invalid UUID"))
        }
        fn visit_string<E: serde::de::Error>(self, value: String) -> Result<u128, E> {
            self.visit_str(&value)
        }
    }
    deserializer.deserialize_any(U128Visitor)
}

fn de_opt_u128<'de, D>(deserializer: D) -> Result<Option<u128>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct OptVisitor;
    impl<'de> serde::de::Visitor<'de> for OptVisitor {
        type Value = Option<u128>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("null or a decimal UUID string or integer")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<Option<u128>, E> {
            Ok(None)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Option<u128>, E> {
            Ok(None)
        }
        fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<Option<u128>, D::Error> {
            de_u128(d).map(Some)
        }
    }
    deserializer.deserialize_option(OptVisitor)
}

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
    #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Fx,
    Hud,
    PlayerState,
    WorldMutate,
    Admin,
}

impl Capability {
    pub const ALL: [Capability; 5] = [
        Capability::Fx,
        Capability::Hud,
        Capability::PlayerState,
        Capability::WorldMutate,
        Capability::Admin,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Capability::Fx => "fx",
            Capability::Hud => "hud",
            Capability::PlayerState => "player_state",
            Capability::WorldMutate => "world_mutate",
            Capability::Admin => "admin",
        }
    }
}

pub const ACTION_SCHEMA_VERSION: u32 = 3;

/// Actions dispatched by plugins or WASM to manipulate virtual elements,
/// player states, or world blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VirtualAction {
    /// Send a fake block to a specific player (None = all players).
    SendFakeBlock {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        x: i32,
        y: i32,
        z: i32,
        block_state_id: u32,
    },
    /// Spawn a client-side only entity.
    SpawnVirtualEntity {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity: VirtualEntity,
    },
    /// Remove client-side entity from client view.
    DestroyVirtualEntity {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_ids: Vec<i32>,
    },
    /// Attach virtual entity as passenger of another entity (e.g. TextDisplay nametag on player).
    AttachPassengers {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        vehicle_entity_id: i32,
        passenger_entity_ids: Vec<i32>,
    },
    /// Spawn a virtual TextDisplay entity with full metadata (translation, billboard, text, opacity, see_through, background).
    SpawnTextDisplay {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        uuid: u128,
        x: f64,
        y: f64,
        z: f64,
        translation_y: f32,
        billboard: u8,
        text: String,
        opacity: i8,
        see_through: bool,
        shadow: bool,
        background: i32,
    },
    UpdateTextDisplay {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        translation_y: Option<f32>,
        text: Option<String>,
        opacity: Option<i8>,
        see_through: Option<bool>,
        shadow: Option<bool>,
        background: Option<i32>,
    },
    /// Move a client-side entity.
    TeleportVirtualEntity {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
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
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    /// Send Title & Subtitle.
    SendTitle {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        title: String,
        subtitle: Option<String>,
    },
    /// Send Action Bar message.
    SendActionBar {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        message: String,
    },
    /// Change player game mode (0: survival, 1: creative, 2: adventure, 3: spectator).
    SetPlayerGameMode {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        game_mode: i32,
    },
    /// Toggle player flying.
    SetPlayerFlying {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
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
    SetCustomBlock {
        x: i32,
        y: i32,
        z: i32,
        name: String,
    },
    /// Push a server resource pack to client (for Nexo textures, 3D models, glyphs).
    SendResourcePack {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        url: String,
        hash: String,
        required: bool,
        prompt: Option<String>,
    },
    /// Open a container GUI for a player (Chest GUI, Shop, Menu).
    OpenScreen {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        container_id: i32,
        menu_type: i32,
        title: String,
    },
    /// Set a slot in an opened container.
    SetContainerSlot {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        container_id: i32,
        slot: i16,
        item: Option<crate::item::ItemStack>,
    },
    /// Give an item directly to a player's inventory.
    GiveItem {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        item: crate::item::ItemStack,
    },
    /// Send plugin message over custom channel (BungeeCord / Velocity proxy channel).
    SendPluginMessage {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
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
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        bar_id: u128,
        title: String,
        progress: f32,
        color: i32,
        overlay: i32,
    },
    /// Update existing BossBar progress (0.0 to 1.0).
    UpdateBossBar {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        bar_id: u128,
        progress: f32,
    },
    /// Remove BossBar.
    RemoveBossBar {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        bar_id: u128,
    },
    /// Set or create a Scoreboard objective (slot 0: list/TAB, 1: sidebar, 2: below name).
    SetScoreboardObjective {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        name: String,
        title: String,
        slot: i32,
    },
    /// Set a line / score on an objective.
    SetScoreboardScore {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        objective: String,
        owner: String,
        score: i32,
    },
    /// Reset/remove a score line.
    ResetScoreboardScore {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        objective: Option<String>,
        owner: String,
    },
    /// Configure a Scoreboard team (TAB colors, prefix, suffix, collision rules).
    SetScoreboardTeam {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        name: String,
        prefix: Option<String>,
        suffix: Option<String>,
        color: Option<i32>,
        players: Vec<String>,
    },
    /// Draw pixel updates to a Minecraft Filled Map (ImageOnMap, custom mini-maps).
    DrawMap {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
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
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        title: String,
        description: String,
        icon_item_id: u32,
        frame: i32, // 0 = task, 1 = challenge, 2 = goal
    },
    /// Send a chat or system message to a specific player (None = broadcast to all online players).
    SendMessage {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        message: String,
    },
    /// Play a sound at location.
    PlaySound {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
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
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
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
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        reason: String,
    },
    /// Set player health and food stats.
    SetPlayerHealth {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        health: f32,
        food: i32,
        saturation: f32,
    },
    /// Set a player's attribute base value (e.g. minecraft:max_health) and sync it to clients.
    SetPlayerAttribute {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        attribute: String,
        value: f64,
    },
    /// Set the item a player carries on the menu cursor.
    SetPlayerCursor {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        item: Option<crate::item::ItemStack>,
    },
    /// Set player velocity / motion vector.
    SetPlayerVelocity {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        vx: f64,
        vy: f64,
        vz: f64,
    },
    /// Open a merchant / villager trading window for a player.
    OpenMerchant {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        title: String,
        offers: Vec<crate::types::MerchantOffer>,
        level: i32,
        xp: i32,
    },
    /// Adjust a villager's gossip / reputation towards a specific player.
    SetVillagerGossip {
        villager_entity_id: i32,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        gossip_type: crate::types::GossipType,
        value: i32,
    },
    SpawnEntity {
        kind: String,
        x: f64,
        y: f64,
        z: f64,
    },
    DropItem {
        x: f64,
        y: f64,
        z: f64,
        item: crate::item::ItemStack,
    },
    SummonEntity {
        kind: String,
        x: f64,
        y: f64,
        z: f64,
        nbt: Option<String>,
    },
    MobNavigate {
        entity_id: i32,
        x: f64,
        y: f64,
        z: f64,
        reach: i32,
        speed: f64,
    },
    MobFollow {
        entity_id: i32,
        target_entity_id: i32,
        speed: f64,
    },
    MobStop {
        entity_id: i32,
    },
    MobLookAt {
        entity_id: i32,
        x: f64,
        y: f64,
        z: f64,
    },
    MobAttack {
        entity_id: i32,
        target_entity_id: i32,
    },
    SetEntityRotation {
        entity_id: i32,
        yaw: f32,
        pitch: f32,
    },
    /// Set an entity's attribute base value (e.g. minecraft:max_health) and sync it to clients.
    SetEntityAttribute {
        entity_id: i32,
        attribute: String,
        value: f64,
    },
    MergeEntityNbt {
        entity_id: i32,
        nbt: String,
    },
    SetPlayerInventorySlot {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        slot: i32,
        item: Option<crate::item::ItemStack>,
    },
    OpenInputMenu {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        rows: u8,
        title: String,
        items: Vec<Option<crate::item::ItemStack>>,
        input_start: usize,
        input_end: usize,
    },
    CloseMenu {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
    },
    RemoveEntity {
        entity_id: i32,
    },
    SetBlockEntityNbt {
        pos: [i32; 3],
        nbt: String,
    },
    DamageEntity {
        entity_id: i32,
        amount: f32,
    },
    AddPotionEffect {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        target_player: u128,
        effect: String,
        duration_ticks: i32,
        amplifier: i32,
    },
    ClearPotionEffects {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        target_player: u128,
    },
    GiveExperience {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        target_player: u128,
        amount: i32,
    },
    SetFoodLevel {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        target_player: u128,
        food_level: i32,
    },
    BroadcastMessage {
        message: String,
    },
    RunConsoleCommand {
        command: String,
    },
    SpawnItemDisplay {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        uuid: u128,
        x: f64,
        y: f64,
        z: f64,
        item: crate::item::ItemStack,
        translation: [f32; 3],
        scale: [f32; 3],
        left_rotation: [f32; 4],
        interpolation_duration: i32,
    },
    UpdateDisplayTransform {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        translation: [f32; 3],
        scale: [f32; 3],
        left_rotation: [f32; 4],
        interpolation_duration: i32,
    },
    SetEntityEquipment {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        slot: u8,
        item: Option<crate::item::ItemStack>,
    },
    SetEntityInvisible {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        invisible: bool,
    },
    FillCuboid {
        min: [i32; 3],
        max: [i32; 3],
        block_state_id: u32,
    },
    SetSignLines {
        pos: [i32; 3],
        lines: [String; 4],
    },
    SetBlockContainerSlot {
        pos: [i32; 3],
        slot: usize,
        item: Option<crate::item::ItemStack>,
    },
    TeleportPlayerWorld {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        world: String,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    SpawnVirtualPlayer {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        target_player: Option<u128>,
        entity_id: i32,
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        uuid: u128,
        name: String,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    SaveSchematic {
        name: String,
        min: [i32; 3],
        max: [i32; 3],
    },
    LoadSpongeSchematic {
        name: String,
        path: String,
    },
    SetTitleTimes {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        fade_in: i32,
        stay: i32,
        fade_out: i32,
    },
    SetTabList {
        #[serde(
            default,
            serialize_with = "ser_opt_u128",
            deserialize_with = "de_opt_u128"
        )]
        player_uuid: Option<u128>,
        header: String,
        footer: String,
    },
    OpenBook {
        #[serde(serialize_with = "ser_u128", deserialize_with = "de_u128")]
        player_uuid: u128,
        hand: i32,
    },
    SetGameRule {
        name: String,
        value: String,
    },
    SetDifficulty {
        difficulty: i32,
    },
    SetWorldBorder {
        center_x: f64,
        center_z: f64,
        size: f64,
    },
    SetSpawnPoint {
        x: i32,
        y: i32,
        z: i32,
        yaw: f32,
        pitch: f32,
    },
}

impl VirtualAction {
    pub fn required_cap(&self) -> Capability {
        match self {
            Self::SendFakeBlock { .. }
            | Self::SpawnVirtualEntity { .. }
            | Self::DestroyVirtualEntity { .. }
            | Self::AttachPassengers { .. }
            | Self::SpawnTextDisplay { .. }
            | Self::UpdateTextDisplay { .. }
            | Self::TeleportVirtualEntity { .. }
            | Self::SendResourcePack { .. }
            | Self::DrawMap { .. }
            | Self::PlaySound { .. }
            | Self::SpawnParticle { .. }
            | Self::SpawnItemDisplay { .. }
            | Self::UpdateDisplayTransform { .. }
            | Self::SpawnVirtualPlayer { .. } => Capability::Fx,
            Self::SendTitle { .. }
            | Self::SendActionBar { .. }
            | Self::OpenScreen { .. }
            | Self::ShowBossBar { .. }
            | Self::UpdateBossBar { .. }
            | Self::RemoveBossBar { .. }
            | Self::SetScoreboardObjective { .. }
            | Self::SetScoreboardScore { .. }
            | Self::ResetScoreboardScore { .. }
            | Self::SetScoreboardTeam { .. }
            | Self::SendToast { .. }
            | Self::SendMessage { .. }
            | Self::OpenMerchant { .. }
            | Self::OpenInputMenu { .. }
            | Self::CloseMenu { .. }
            | Self::BroadcastMessage { .. }
            | Self::SetTitleTimes { .. }
            | Self::SetTabList { .. }
            | Self::OpenBook { .. } => Capability::Hud,
            Self::TeleportPlayer { .. }
            | Self::SetPlayerGameMode { .. }
            | Self::SetPlayerFlying { .. }
            | Self::SetContainerSlot { .. }
            | Self::GiveItem { .. }
            | Self::SendPluginMessage { .. }
            | Self::SetPlayerHealth { .. }
            | Self::SetPlayerAttribute { .. }
            | Self::SetPlayerCursor { .. }
            | Self::SetPlayerVelocity { .. }
            | Self::SetPlayerInventorySlot { .. }
            | Self::AddPotionEffect { .. }
            | Self::ClearPotionEffects { .. }
            | Self::GiveExperience { .. }
            | Self::SetFoodLevel { .. }
            | Self::TeleportPlayerWorld { .. } => Capability::PlayerState,
            Self::SetWorldBlock { .. }
            | Self::SetCustomBlock { .. }
            | Self::SetBlockBatch { .. }
            | Self::CreateExplosion { .. }
            | Self::SetWeather { .. }
            | Self::SetTime { .. }
            | Self::SetVillagerGossip { .. }
            | Self::SpawnEntity { .. }
            | Self::DropItem { .. }
            | Self::SummonEntity { .. }
            | Self::MobNavigate { .. }
            | Self::MobFollow { .. }
            | Self::MobStop { .. }
            | Self::MobLookAt { .. }
            | Self::MobAttack { .. }
            | Self::SetEntityRotation { .. }
            | Self::SetEntityAttribute { .. }
            | Self::MergeEntityNbt { .. }
            | Self::RemoveEntity { .. }
            | Self::SetBlockEntityNbt { .. }
            | Self::DamageEntity { .. }
            | Self::SetEntityEquipment { .. }
            | Self::SetEntityInvisible { .. }
            | Self::FillCuboid { .. }
            | Self::SetSignLines { .. }
            | Self::SetBlockContainerSlot { .. }
            | Self::SaveSchematic { .. } => Capability::WorldMutate,
            Self::KickPlayer { .. }
            | Self::RunConsoleCommand { .. }
            | Self::LoadSpongeSchematic { .. }
            | Self::SetGameRule { .. }
            | Self::SetDifficulty { .. }
            | Self::SetWorldBorder { .. }
            | Self::SetSpawnPoint { .. } => Capability::Admin,
        }
    }
}

pub const ACTION_NAMES: &[&str] = &[
    "SendFakeBlock",
    "SpawnVirtualEntity",
    "DestroyVirtualEntity",
    "AttachPassengers",
    "SpawnTextDisplay",
    "UpdateTextDisplay",
    "TeleportVirtualEntity",
    "TeleportPlayer",
    "SendTitle",
    "SendActionBar",
    "SetPlayerGameMode",
    "SetPlayerFlying",
    "SetWorldBlock",
    "SetCustomBlock",
    "SendResourcePack",
    "OpenScreen",
    "SetContainerSlot",
    "GiveItem",
    "SendPluginMessage",
    "SetBlockBatch",
    "ShowBossBar",
    "UpdateBossBar",
    "RemoveBossBar",
    "SetScoreboardObjective",
    "SetScoreboardScore",
    "ResetScoreboardScore",
    "SetScoreboardTeam",
    "DrawMap",
    "SendToast",
    "SendMessage",
    "PlaySound",
    "SpawnParticle",
    "CreateExplosion",
    "SetWeather",
    "SetTime",
    "KickPlayer",
    "SetPlayerHealth",
    "SetPlayerVelocity",
    "OpenMerchant",
    "SetVillagerGossip",
    "SpawnEntity",
    "DropItem",
    "SummonEntity",
    "MobNavigate",
    "MobFollow",
    "MobStop",
    "MobLookAt",
    "MobAttack",
    "SetEntityRotation",
    "MergeEntityNbt",
    "SetPlayerInventorySlot",
    "OpenInputMenu",
    "CloseMenu",
    "RemoveEntity",
    "SetBlockEntityNbt",
    "DamageEntity",
    "AddPotionEffect",
    "ClearPotionEffects",
    "GiveExperience",
    "SetFoodLevel",
    "BroadcastMessage",
    "RunConsoleCommand",
    "SpawnItemDisplay",
    "UpdateDisplayTransform",
    "SetEntityEquipment",
    "SetEntityInvisible",
    "FillCuboid",
    "SetSignLines",
    "SetBlockContainerSlot",
    "TeleportPlayerWorld",
    "SpawnVirtualPlayer",
    "SaveSchematic",
    "LoadSpongeSchematic",
    "SetTitleTimes",
    "SetTabList",
    "OpenBook",
    "SetGameRule",
    "SetDifficulty",
    "SetWorldBorder",
    "SetSpawnPoint",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_groups_match_the_action_kind() {
        let admin = VirtualAction::RunConsoleCommand {
            command: "op someone".to_string(),
        };
        let hud = VirtualAction::SendActionBar {
            player_uuid: 0,
            message: "hi".to_string(),
        };
        let world = VirtualAction::FillCuboid {
            min: [0, 0, 0],
            max: [1, 1, 1],
            block_state_id: 1,
        };
        assert_eq!(admin.required_cap(), Capability::Admin);
        assert_eq!(hud.required_cap(), Capability::Hud);
        assert_eq!(world.required_cap(), Capability::WorldMutate);
        assert_eq!(
            serde_json::to_string(&Capability::WorldMutate).unwrap(),
            "\"world_mutate\""
        );
        assert_eq!(Capability::ALL.len(), 5);
    }

    #[test]
    fn action_uuid_accepts_string_and_number() {
        let from_string: VirtualAction = serde_json::from_str(
            r#"{"SendActionBar":{"player_uuid":"12345678901234567890123456789012","message":"x"}}"#,
        )
        .unwrap();
        let from_number: VirtualAction =
            serde_json::from_str(r#"{"SendActionBar":{"player_uuid":42,"message":"x"}}"#).unwrap();
        let small: VirtualAction =
            serde_json::from_str(r#"{"SendActionBar":{"player_uuid":"42","message":"x"}}"#)
                .unwrap();
        assert_eq!(small, from_number);
        let encoded = serde_json::to_string(&VirtualAction::SendActionBar {
            player_uuid: 12345678901234567890123456789012,
            message: "x".to_string(),
        })
        .unwrap();
        assert_eq!(
            serde_json::from_str::<VirtualAction>(&encoded).unwrap(),
            from_string
        );
        let broadcast: VirtualAction = serde_json::from_str(
            r#"{"ShowBossBar":{"player_uuid":null,"bar_id":"42","title":"t","progress":1.0,"color":0,"overlay":0}}"#,
        )
        .unwrap();
        match broadcast {
            VirtualAction::ShowBossBar {
                player_uuid,
                bar_id,
                ..
            } => {
                assert_eq!(player_uuid, None);
                assert_eq!(bar_id, 42);
            }
            _ => panic!("wrong variant"),
        }
    }
}
