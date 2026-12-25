//! Global queue for virtual packets, client-side entities/blocks, and player control actions.

use quill_api::virtual_world::{Capability, VirtualAction, VirtualEntity};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct QueuedAction {
    pub plugin: Option<String>,
    pub action: VirtualAction,
}

static ACTION_QUEUE: OnceLock<Mutex<VecDeque<QueuedAction>>> = OnceLock::new();
static PLUGIN_CAPABILITIES: OnceLock<Mutex<HashMap<String, Vec<Capability>>>> = OnceLock::new();

thread_local! {
    static PLUGIN_STACK: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn push_current_plugin(name: &str) {
    PLUGIN_STACK.with(|stack| stack.borrow_mut().push(name.to_string()));
}

pub fn pop_current_plugin() {
    PLUGIN_STACK.with(|stack| {
        stack.borrow_mut().pop();
    });
}

pub fn current_plugin_name() -> Option<String> {
    PLUGIN_STACK.with(|stack| {
        stack
            .borrow()
            .last()
            .filter(|name| !name.is_empty())
            .cloned()
    })
}

fn queue() -> &'static Mutex<VecDeque<QueuedAction>> {
    ACTION_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn plugin_capabilities() -> &'static Mutex<HashMap<String, Vec<Capability>>> {
    PLUGIN_CAPABILITIES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set_plugin_capabilities(plugin: impl Into<String>, capabilities: Vec<Capability>) {
    if let Ok(mut map) = plugin_capabilities().lock() {
        map.insert(plugin.into(), capabilities);
    }
}

pub fn plugin_allows_capability(plugin: &str, capability: Capability) -> bool {
    let Ok(map) = plugin_capabilities().lock() else {
        return false;
    };
    match map.get(plugin) {
        Some(caps) => caps.contains(&capability),
        None => true,
    }
}

fn expand_placeholders(target: Option<u128>, text: &str) -> String {
    let Some(uuid) = target else {
        return text.to_string();
    };
    let Some(name) = crate::manager::find_player_name_by_uuid(uuid) else {
        return text.to_string();
    };
    let player = quill_api::types::PlayerRef::new(uuid, name);
    crate::placeholder::set_placeholders(Some(&player), text)
}

/// Push any virtual action to the queue to be dispatched to clients on next server tick.
pub fn push_action(action: VirtualAction) {
    push_queued(QueuedAction {
        plugin: None,
        action,
    });
}

pub fn push_action_from(plugin: impl Into<String>, action: VirtualAction) {
    push_queued(QueuedAction {
        plugin: Some(plugin.into()),
        action,
    });
}

fn push_queued(entry: QueuedAction) {
    let mut entry = entry;
    if entry.plugin.is_none() {
        entry.plugin = current_plugin_name();
    }
    if let Ok(mut q) = queue().lock() {
        q.push_back(entry);
    }
}

/// Drain all queued actions for processing by the server engine.
pub fn drain_actions() -> Vec<VirtualAction> {
    drain_queued_actions()
        .into_iter()
        .map(|entry| entry.action)
        .collect()
}

pub fn drain_queued_actions() -> Vec<QueuedAction> {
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
    shadow: bool,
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
        shadow,
        background,
    });
}

pub fn update_text_display(
    target: Option<u128>,
    entity_id: i32,
    translation_y: Option<f32>,
    text: Option<&str>,
    opacity: Option<i8>,
    see_through: Option<bool>,
    shadow: Option<bool>,
    background: Option<i32>,
) {
    push_action(VirtualAction::UpdateTextDisplay {
        target_player: target,
        entity_id,
        translation_y,
        text: text.map(|s| s.to_string()),
        opacity,
        see_through,
        shadow,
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
        message: expand_placeholders(Some(player_uuid), message),
    });
}

/// Send Title & Subtitle to a player.
pub fn send_title(player_uuid: u128, title: &str, subtitle: Option<&str>) {
    push_action(VirtualAction::SendTitle {
        player_uuid,
        title: expand_placeholders(Some(player_uuid), title),
        subtitle: subtitle.map(|s| expand_placeholders(Some(player_uuid), s)),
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

pub fn set_custom_block(x: i32, y: i32, z: i32, name: &str) {
    push_action(VirtualAction::SetCustomBlock {
        x,
        y,
        z,
        name: name.to_string(),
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
        title: expand_placeholders(Some(player_uuid), title),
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

pub fn give_item_named(player_uuid: u128, item_name: &str, count: i32) {
    if let Some(name) = crate::manager::find_player_name_by_uuid(player_uuid) {
        push_action(VirtualAction::RunConsoleCommand {
            command: format!("give {name} {item_name} {}", count.max(1)),
        });
    }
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
        title: expand_placeholders(target, title),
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
        title: expand_placeholders(target, title),
        slot,
    });
}

/// Set Scoreboard line / score.
pub fn set_scoreboard_score(target: Option<u128>, objective: &str, owner: &str, score: i32) {
    push_action(VirtualAction::SetScoreboardScore {
        player_uuid: target,
        objective: objective.to_string(),
        owner: expand_placeholders(target, owner),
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
        title: expand_placeholders(target, title),
        description: expand_placeholders(target, description),
        icon_item_id,
        frame,
    });
}

/// Send a chat or system message to a specific player (or broadcast if None).
pub fn send_message(player_uuid: Option<u128>, message: &str) {
    push_action(VirtualAction::SendMessage {
        player_uuid,
        message: expand_placeholders(player_uuid, message),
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

pub fn spawn_entity(kind: &str, x: f64, y: f64, z: f64) {
    push_action(VirtualAction::SpawnEntity {
        kind: kind.to_string(),
        x,
        y,
        z,
    });
}

pub fn drop_item(x: f64, y: f64, z: f64, item: quill_api::item::ItemStack) {
    push_action(VirtualAction::DropItem { x, y, z, item });
}

pub fn summon_entity(kind: &str, x: f64, y: f64, z: f64, nbt: Option<&str>) {
    push_action(VirtualAction::SummonEntity {
        kind: kind.to_string(),
        x,
        y,
        z,
        nbt: nbt.map(str::to_string),
    });
}

pub fn mob_navigate(entity_id: i32, x: f64, y: f64, z: f64, reach: i32, speed: f64) {
    push_action(VirtualAction::MobNavigate {
        entity_id,
        x,
        y,
        z,
        reach,
        speed,
    });
}

pub fn mob_follow(entity_id: i32, target_entity_id: i32, speed: f64) {
    push_action(VirtualAction::MobFollow {
        entity_id,
        target_entity_id,
        speed,
    });
}

pub fn mob_stop(entity_id: i32) {
    push_action(VirtualAction::MobStop { entity_id });
}

pub fn mob_look_at(entity_id: i32, x: f64, y: f64, z: f64) {
    push_action(VirtualAction::MobLookAt {
        entity_id,
        x,
        y,
        z,
    });
}

pub fn mob_attack(entity_id: i32, target_entity_id: i32) {
    push_action(VirtualAction::MobAttack {
        entity_id,
        target_entity_id,
    });
}

pub fn set_entity_rotation(entity_id: i32, yaw: f32, pitch: f32) {
    push_action(VirtualAction::SetEntityRotation {
        entity_id,
        yaw,
        pitch,
    });
}

pub fn merge_entity_nbt(entity_id: i32, nbt: &str) {
    push_action(VirtualAction::MergeEntityNbt {
        entity_id,
        nbt: nbt.to_string(),
    });
}

pub fn set_player_inventory_slot(
    player_uuid: u128,
    slot: i32,
    item: Option<quill_api::item::ItemStack>,
) {
    push_action(VirtualAction::SetPlayerInventorySlot {
        player_uuid,
        slot,
        item,
    });
}

pub fn open_input_menu(
    player_uuid: u128,
    rows: u8,
    title: &str,
    items: Vec<Option<quill_api::item::ItemStack>>,
    input_start: usize,
    input_end: usize,
) {
    push_action(VirtualAction::OpenInputMenu {
        player_uuid,
        rows,
        title: title.to_string(),
        items,
        input_start,
        input_end,
    });
}

pub fn close_menu(player_uuid: u128) {
    push_action(VirtualAction::CloseMenu { player_uuid });
}

pub fn remove_entity(entity_id: i32) {
    push_action(VirtualAction::RemoveEntity { entity_id });
}

pub fn set_block_entity_nbt(pos: [i32; 3], nbt: &str) {
    push_action(VirtualAction::SetBlockEntityNbt {
        pos,
        nbt: nbt.to_string(),
    });
}

pub fn damage_entity(entity_id: i32, amount: f32) {
    push_action(VirtualAction::DamageEntity { entity_id, amount });
}

pub fn add_potion_effect(
    target_player: u128,
    effect: &str,
    duration_ticks: i32,
    amplifier: i32,
) {
    push_action(VirtualAction::AddPotionEffect {
        target_player,
        effect: effect.to_string(),
        duration_ticks,
        amplifier,
    });
}

pub fn clear_potion_effects(target_player: u128) {
    push_action(VirtualAction::ClearPotionEffects { target_player });
}

pub fn give_experience(target_player: u128, amount: i32) {
    push_action(VirtualAction::GiveExperience {
        target_player,
        amount,
    });
}

pub fn set_food_level(target_player: u128, food_level: i32) {
    push_action(VirtualAction::SetFoodLevel {
        target_player,
        food_level,
    });
}

pub fn broadcast_message(message: &str) {
    push_action(VirtualAction::BroadcastMessage {
        message: message.to_string(),
    });
}

pub fn run_console_command(command: &str) {
    push_action(VirtualAction::RunConsoleCommand {
        command: command.to_string(),
    });
}

pub fn spawn_item_display(
    target_player: Option<u128>,
    entity_id: i32,
    uuid: u128,
    x: f64,
    y: f64,
    z: f64,
    item: quill_api::item::ItemStack,
    translation: [f32; 3],
    scale: [f32; 3],
    left_rotation: [f32; 4],
    interpolation_duration: i32,
) {
    push_action(VirtualAction::SpawnItemDisplay {
        target_player,
        entity_id,
        uuid,
        x,
        y,
        z,
        item,
        translation,
        scale,
        left_rotation,
        interpolation_duration,
    });
}

pub fn update_display_transform(
    target_player: Option<u128>,
    entity_id: i32,
    translation: [f32; 3],
    scale: [f32; 3],
    left_rotation: [f32; 4],
    interpolation_duration: i32,
) {
    push_action(VirtualAction::UpdateDisplayTransform {
        target_player,
        entity_id,
        translation,
        scale,
        left_rotation,
        interpolation_duration,
    });
}

pub fn set_entity_equipment(
    target_player: Option<u128>,
    entity_id: i32,
    slot: u8,
    item: Option<quill_api::item::ItemStack>,
) {
    push_action(VirtualAction::SetEntityEquipment {
        target_player,
        entity_id,
        slot,
        item,
    });
}

pub fn set_entity_invisible(target_player: Option<u128>, entity_id: i32, invisible: bool) {
    push_action(VirtualAction::SetEntityInvisible {
        target_player,
        entity_id,
        invisible,
    });
}

pub fn fill_cuboid(min: [i32; 3], max: [i32; 3], block_state_id: u32) {
    push_action(VirtualAction::FillCuboid {
        min,
        max,
        block_state_id,
    });
}

pub fn set_sign_lines(pos: [i32; 3], lines: [String; 4]) {
    push_action(VirtualAction::SetSignLines { pos, lines });
}

pub fn set_block_container_slot(
    pos: [i32; 3],
    slot: usize,
    item: Option<quill_api::item::ItemStack>,
) {
    push_action(VirtualAction::SetBlockContainerSlot { pos, slot, item });
}

pub fn teleport_player_world(
    player_uuid: u128,
    world: &str,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
) {
    push_action(VirtualAction::TeleportPlayerWorld {
        player_uuid,
        world: world.to_string(),
        x,
        y,
        z,
        yaw,
        pitch,
    });
}

pub fn spawn_virtual_player(
    target_player: Option<u128>,
    entity_id: i32,
    uuid: u128,
    name: &str,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
) {
    push_action(VirtualAction::SpawnVirtualPlayer {
        target_player,
        entity_id,
        uuid,
        name: name.to_string(),
        x,
        y,
        z,
        yaw,
        pitch,
    });
}

pub fn save_schematic(name: &str, min: [i32; 3], max: [i32; 3]) {
    push_action(VirtualAction::SaveSchematic {
        name: name.to_string(),
        min,
        max,
    });
}

pub fn load_sponge_schematic(name: &str, path: &str) {
    push_action(VirtualAction::LoadSpongeSchematic {
        name: name.to_string(),
        path: path.to_string(),
    });
}
