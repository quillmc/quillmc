//! Global queue for virtual packets, client-side entities/blocks, and player control actions.

use quill_api::virtual_world::{VirtualAction, VirtualEntity};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

static ACTION_QUEUE: OnceLock<Mutex<VecDeque<VirtualAction>>> = OnceLock::new();

fn queue() -> &'static Mutex<VecDeque<VirtualAction>> {
    ACTION_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Push any virtual action to the queue to be dispatched to clients on next server tick.
pub fn push_action(action: VirtualAction) {
    if let Ok(mut q) = queue().lock() {
        q.push_back(action);
    }
}

/// Drain all queued actions for processing by the server engine.
pub fn drain_actions() -> Vec<VirtualAction> {
    if let Ok(mut q) = queue().lock() {
        q.drain(..).collect()
    } else {
        Vec::new()
    }
}

/// Send a fake block to a specific client (or all clients if `target` is None).
pub fn send_fake_block(target: Option<u128>, x: i32, y: i32, z: i32, block_state_id: u32) {
    push_action(VirtualAction::SendFakeBlock {
        target_player: target,
        x,
        y,
        z,
        block_state_id,
    });
}

/// Spawn a virtual, client-side only entity.
pub fn spawn_virtual_entity(target: Option<u128>, entity: VirtualEntity) {
    push_action(VirtualAction::SpawnVirtualEntity {
        target_player: target,
        entity,
    });
}

/// Destroy a virtual entity on client(s).
pub fn destroy_virtual_entity(target: Option<u128>, entity_ids: Vec<i32>) {
    push_action(VirtualAction::DestroyVirtualEntity {
        target_player: target,
        entity_ids,
    });
}

/// Attach virtual entities as passengers (e.g. TextDisplay nametag mounted on a player).
pub fn attach_passengers(target: Option<u128>, vehicle_id: i32, passengers: Vec<i32>) {
    push_action(VirtualAction::AttachPassengers {
        target_player: target,
        vehicle_entity_id: vehicle_id,
        passenger_entity_ids: passengers,
    });
}

/// Spawn a virtual TextDisplay entity with full metadata.
pub fn spawn_text_display(
    target: Option<u128>,
    entity_id: i32,
    uuid: u128,
    x: f64,
    y: f64,
    z: f64,
    translation_y: f32,
    billboard: u8,
    text: &str,
    opacity: i8,
    see_through: bool,
    background: i32,
) {
    push_action(VirtualAction::SpawnTextDisplay {
        target_player: target,
        entity_id,
        uuid,
        x,
        y,
        z,
        translation_y,
        billboard,
        text: text.to_string(),
        opacity,
        see_through,
        background,
    });
}

/// Update an existing virtual TextDisplay metadata.
pub fn update_text_display(
    target: Option<u128>,
    entity_id: i32,
    translation_y: Option<f32>,
    text: Option<&str>,
    opacity: Option<i8>,
    see_through: Option<bool>,
    background: Option<i32>,
) {
    push_action(VirtualAction::UpdateTextDisplay {
        target_player: target,
        entity_id,
        translation_y,
        text: text.map(|s| s.to_string()),
        opacity,
        see_through,
        background,
    });
}

/// Teleport an existing virtual entity.
pub fn teleport_virtual_entity(
    target: Option<u128>,
    entity_id: i32,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
) {
    push_action(VirtualAction::TeleportVirtualEntity {
        target_player: target,
        entity_id,
        x,
        y,
        z,
        yaw,
        pitch,
    });
}

/// Teleport an actual player.
pub fn teleport_player(player_uuid: u128, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
    push_action(VirtualAction::TeleportPlayer {
        player_uuid,
        x,
        y,
        z,
        yaw,
        pitch,
    });
}

/// Send an Action Bar message to a player.
pub fn send_action_bar(player_uuid: u128, message: &str) {
    push_action(VirtualAction::SendActionBar {
        player_uuid,
        message: message.to_string(),
    });
}

/// Send Title & Subtitle to a player.
pub fn send_title(player_uuid: u128, title: &str, subtitle: Option<&str>) {
    push_action(VirtualAction::SendTitle {
        player_uuid,
        title: title.to_string(),
        subtitle: subtitle.map(|s| s.to_string()),
    });
}

/// Set a real block in the server world.
pub fn set_world_block(x: i32, y: i32, z: i32, block_state_id: u32) {
    push_action(VirtualAction::SetWorldBlock {
        x,
        y,
        z,
        block_state_id,
    });
}

/// Change player game mode.
pub fn set_player_gamemode(player_uuid: u128, game_mode: i32) {
    push_action(VirtualAction::SetPlayerGameMode {
        player_uuid,
        game_mode,
    });
}

/// Toggle player flight.
pub fn set_player_flying(player_uuid: u128, flying: bool) {
    push_action(VirtualAction::SetPlayerFlying {
        player_uuid,
        flying,
    });
}

/// Push a server resource pack to a player (for custom 3D models/Nexo textures).
pub fn send_resource_pack(
    player_uuid: u128,
    url: &str,
    hash: &str,
    required: bool,
    prompt: Option<&str>,
) {
    push_action(VirtualAction::SendResourcePack {
        player_uuid,
        url: url.to_string(),
        hash: hash.to_string(),
        required,
        prompt: prompt.map(|s| s.to_string()),
    });
}

/// Open a container/chest GUI for a player.
pub fn open_inventory(player_uuid: u128, container_id: i32, menu_type: i32, title: &str) {
    push_action(VirtualAction::OpenScreen {
        player_uuid,
        container_id,
        menu_type,
        title: title.to_string(),
    });
}

/// Set a slot in an open inventory/container.
pub fn set_container_slot(
    player_uuid: u128,
    container_id: i32,
    slot: i16,
    item: Option<quill_api::ItemStack>,
) {
    push_action(VirtualAction::SetContainerSlot {
        player_uuid,
        container_id,
        slot,
        item,
    });
}

/// Give an item directly to a player.
pub fn give_item(player_uuid: u128, item: quill_api::ItemStack) {
    push_action(VirtualAction::GiveItem { player_uuid, item });
}

/// Batch modification of real blocks in the server world (WorldEdit / FAWE / Schematic).
pub fn set_block_batch(blocks: Vec<(quill_api::BlockPos, u32)>) {
    push_action(VirtualAction::SetBlockBatch { blocks });
}

/// Show BossBar to a player (None = broadcast to all).
pub fn show_boss_bar(
    target: Option<u128>,
    bar_id: u128,
    title: &str,
    progress: f32,
    color: i32,
    overlay: i32,
) {
    push_action(VirtualAction::ShowBossBar {
        player_uuid: target,
        bar_id,
        title: title.to_string(),
        progress,
        color,
        overlay,
    });
}

/// Update BossBar progress.
pub fn update_boss_bar(target: Option<u128>, bar_id: u128, progress: f32) {
    push_action(VirtualAction::UpdateBossBar {
        player_uuid: target,
        bar_id,
        progress,
    });
}

/// Remove BossBar.
pub fn remove_boss_bar(target: Option<u128>, bar_id: u128) {
    push_action(VirtualAction::RemoveBossBar {
        player_uuid: target,
        bar_id,
    });
}

/// Set Scoreboard Objective (slot 0: list/TAB, 1: sidebar).
pub fn set_scoreboard_objective(target: Option<u128>, name: &str, title: &str, slot: i32) {
    push_action(VirtualAction::SetScoreboardObjective {
        player_uuid: target,
        name: name.to_string(),
        title: title.to_string(),
        slot,
    });
}

/// Set Scoreboard line / score.
pub fn set_scoreboard_score(target: Option<u128>, objective: &str, owner: &str, score: i32) {
    push_action(VirtualAction::SetScoreboardScore {
        player_uuid: target,
        objective: objective.to_string(),
        owner: owner.to_string(),
        score,
    });
}

/// Reset Scoreboard line.
pub fn reset_scoreboard_score(target: Option<u128>, objective: Option<&str>, owner: &str) {
    push_action(VirtualAction::ResetScoreboardScore {
        player_uuid: target,
        objective: objective.map(|s| s.to_string()),
        owner: owner.to_string(),
    });
}

/// Set Scoreboard team.
pub fn set_scoreboard_team(
    target: Option<u128>,
    name: &str,
    prefix: Option<&str>,
    suffix: Option<&str>,
    color: Option<i32>,
    players: Vec<String>,
) {
    push_action(VirtualAction::SetScoreboardTeam {
        player_uuid: target,
        name: name.to_string(),
        prefix: prefix.map(|s| s.to_string()),
        suffix: suffix.map(|s| s.to_string()),
        color,
        players,
    });
}

/// Draw a sub-region or pixels to a Minecraft Filled Map.
pub fn draw_map(
    target: Option<u128>,
    map_id: i32,
    start_x: u8,
    start_y: u8,
    width: u8,
    height: u8,
    colors: Vec<u8>,
) {
    push_action(VirtualAction::DrawMap {
        player_uuid: target,
        map_id,
        start_x,
        start_y,
        width,
        height,
        colors,
    });
}

/// Draw an entire 128x128 MapCanvas to a Minecraft Filled Map.
pub fn draw_map_canvas(target: Option<u128>, map_id: i32, canvas: &quill_api::MapCanvas) {
    draw_map(target, map_id, 0, 0, 128, 128, canvas.to_vec());
}

/// Display an Advancement Toast popup in the top-right corner of the client screen.
pub fn send_toast(
    target: Option<u128>,
    title: &str,
    description: &str,
    icon_item_id: u32,
    frame: i32,
) {
    push_action(VirtualAction::SendToast {
        player_uuid: target,
        title: title.to_string(),
        description: description.to_string(),
        icon_item_id,
        frame,
    });
}

/// Send a chat or system message to a specific player (or broadcast if None).
pub fn send_message(player_uuid: Option<u128>, message: &str) {
    push_action(VirtualAction::SendMessage {
        player_uuid,
        message: message.to_string(),
    });
}

/// Broadcast a chat message to all players.
pub fn broadcast_chat(message: &str) {
    send_message(None, message);
}

/// Play a sound at location.
pub fn play_sound(
    target: Option<u128>,
    sound: &str,
    category: i32,
    x: f64,
    y: f64,
    z: f64,
    volume: f32,
    pitch: f32,
) {
    push_action(VirtualAction::PlaySound {
        target_player: target,
        sound: sound.to_string(),
        category,
        x,
        y,
        z,
        volume,
        pitch,
    });
}

/// Spawn a particle effect.
pub fn spawn_particle(
    target: Option<u128>,
    particle_id: i32,
    x: f64,
    y: f64,
    z: f64,
    offset_x: f32,
    offset_y: f32,
    offset_z: f32,
    count: i32,
    speed: f32,
) {
    push_action(VirtualAction::SpawnParticle {
        target_player: target,
        particle_id,
        x,
        y,
        z,
        offset_x,
        offset_y,
        offset_z,
        count,
        speed,
    });
}

/// Trigger an explosion.
pub fn create_explosion(x: f64, y: f64, z: f64, power: f32, fire: bool) {
    push_action(VirtualAction::CreateExplosion {
        x,
        y,
        z,
        power,
        fire,
    });
}

/// Set world weather.
pub fn set_weather(raining: bool, thundering: bool) {
    push_action(VirtualAction::SetWeather {
        raining,
        thundering,
    });
}

/// Set world time of day.
pub fn set_time(time: i64) {
    push_action(VirtualAction::SetTime { time });
}

/// Kick a player from the server.
pub fn kick_player(player_uuid: u128, reason: &str) {
    push_action(VirtualAction::KickPlayer {
        player_uuid,
        reason: reason.to_string(),
    });
}

/// Set player health and food stats.
pub fn set_player_health(player_uuid: u128, health: f32, food: i32, saturation: f32) {
    push_action(VirtualAction::SetPlayerHealth {
        player_uuid,
        health,
        food,
        saturation,
    });
}

/// Set player velocity / motion vector.
pub fn set_player_velocity(player_uuid: u128, vx: f64, vy: f64, vz: f64) {
    push_action(VirtualAction::SetPlayerVelocity {
        player_uuid,
        vx,
        vy,
        vz,
    });
}

/// Open a merchant / villager trading screen with custom trade offers.
pub fn open_merchant(
    player_uuid: u128,
    title: &str,
    offers: Vec<quill_api::types::MerchantOffer>,
    level: i32,
    xp: i32,
) {
    push_action(VirtualAction::OpenMerchant {
        player_uuid,
        title: title.to_string(),
        offers,
        level,
        xp,
    });
}

/// Modify a villager's gossip / reputation towards a player.
pub fn set_villager_gossip(
    villager_entity_id: i32,
    player_uuid: u128,
    gossip_type: quill_api::types::GossipType,
    value: i32,
) {
    push_action(VirtualAction::SetVillagerGossip {
        villager_entity_id,
        player_uuid,
        gossip_type,
        value,
    });
}
