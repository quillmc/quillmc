//! Quill virtual packet & world action dispatcher for the Horizon game loop.

use super::Game;
use horizon_protocol::packets::play::{self, Clientbound as C};

impl Game<'_> {
    pub(super) fn dispatch_quill_virtual_actions(&mut self) {
        quill_runtime::set_world_root(&self.world_root.to_string_lossy());
        if let Some(host) = self.lan.as_ref() {
            for g in &host.hub.guests {
                quill_runtime::set_player_state(
                    g.uuid,
                    g.position[0],
                    g.position[1],
                    g.position[2],
                    g.yaw,
                    g.pitch,
                    g.health,
                    g.food,
                );
                let slots = g
                    .inventory
                    .iter()
                    .take(36)
                    .map(|slot| slot.as_ref().map(|stack| self.quill_stack(stack)))
                    .collect();
                quill_runtime::set_player_inventory_snapshot(g.uuid, slots);
                let armor = g
                    .armor
                    .iter()
                    .map(|slot| slot.as_ref().map(|s| self.quill_stack(s)))
                    .collect();
                let offhand = g.offhand.as_ref().map(|s| self.quill_stack(s));
                let ender = g
                    .ender_items
                    .iter()
                    .map(|slot| slot.as_ref().map(|s| self.quill_stack(s)))
                    .collect();
                quill_runtime::set_player_extra_inventory(
                    g.uuid,
                    quill_runtime::PlayerExtraInventory {
                        armor,
                        offhand,
                        ender_chest: ender,
                    },
                );
                if let Some(contents) = self.native_menu_contents(g.uuid) {
                    let quill_contents = contents
                        .into_iter()
                        .map(|slot| {
                            slot.map(|stack| {
                                quill_api::item::ItemStack::new(
                                    self.pack.item_renderer.item_id(&stack.item),
                                    stack.count as i32,
                                )
                            })
                        })
                        .collect();
                    quill_runtime::set_player_menu_contents(g.uuid, quill_contents);
                } else {
                    quill_runtime::clear_player_menu_contents(g.uuid);
                }
                quill_runtime::set_player_cursor_snapshot(
                    g.uuid,
                    g.carried.as_ref().map(|stack| self.quill_stack(stack)),
                );
                if let Some(m) = g.motion.as_ref() {
                    let catalog = m.attributes.catalog().clone();
                    let mut attrs = std::collections::HashMap::new();
                    for (_, key, instance) in m.attributes.instances() {
                        attrs.insert(key.name().to_string(), instance.compute_value());
                    }
                    for (_, def) in catalog.attributes() {
                        if attrs.contains_key(&def.name) {
                            continue;
                        }
                        if let Ok(value) = m.attributes.cached_value_of(&def.name) {
                            attrs.insert(def.name.clone(), value);
                        }
                    }
                    quill_runtime::set_entity_attributes_snapshot(g.entity_id, attrs.clone());
                    quill_runtime::set_player_attributes_snapshot(g.uuid, attrs);
                }
            }
        }
        if quill_runtime::cached_plugin_count() > 0 {
            quill_runtime::begin_entity_snapshot();
            for m in &self.mobs {
                quill_runtime::push_entity_snapshot(
                    m.id as i32,
                    &m.kind.id,
                    m.position.x,
                    m.position.y,
                    m.position.z,
                    m.health,
                );
                let mut attrs = std::collections::HashMap::new();
                for attr in horizon_client::mobs::finalize::Attr::ALL {
                    if horizon_client::mobs::finalize::default_value(m, attr).is_some() {
                        attrs.insert(
                            attr.id().to_string(),
                            horizon_client::mobs::finalize::value(m, attr),
                        );
                    }
                }
                if let Some(map) = self
                    .cmds
                    .attributes
                    .get_mut(&super::commands::Target::Mob(m.id))
                {
                    let catalog = self.motion.attributes.clone();
                    for (id, def) in catalog.attributes() {
                        if let Ok(value) = map.value(id) {
                            attrs.entry(def.name.clone()).or_insert(value);
                        }
                    }
                }
                quill_runtime::set_entity_attributes_snapshot(m.id as i32, attrs);
            }
            if let Some(host) = self.lan.as_ref() {
                for g in &host.hub.guests {
                    quill_runtime::push_entity_snapshot(
                        g.entity_id,
                        "minecraft:player",
                        g.position[0],
                        g.position[1],
                        g.position[2],
                        g.health,
                    );
                }
            }
            for e in self.dropped.iter() {
                quill_runtime::push_entity_snapshot(
                    e.id as i32,
                    "minecraft:item",
                    e.position.x,
                    e.position.y,
                    e.position.z,
                    0.0,
                );
            }
            for e in self.orbs.iter() {
                quill_runtime::push_entity_snapshot(
                    e.id as i32,
                    "minecraft:experience_orb",
                    e.position.x,
                    e.position.y,
                    e.position.z,
                    0.0,
                );
            }
            for e in self.armor_stands.iter() {
                quill_runtime::push_entity_snapshot(
                    e.id as i32,
                    "minecraft:armor_stand",
                    e.position.x,
                    e.position.y,
                    e.position.z,
                    0.0,
                );
            }
            for p in self.creatures.projectiles.iter() {
                quill_runtime::push_entity_snapshot(
                    p.id as i32,
                    "minecraft:projectile",
                    p.position.x,
                    p.position.y,
                    p.position.z,
                    0.0,
                );
            }
            for f in &self.item_frames {
                quill_runtime::push_entity_snapshot(
                    f.id as i32,
                    "minecraft:item_frame",
                    f64::from(f.pos[0]) + 0.5,
                    f64::from(f.pos[1]) + 0.5,
                    f64::from(f.pos[2]) + 0.5,
                    0.0,
                );
            }
            for p in &self.paintings {
                quill_runtime::push_entity_snapshot(
                    p.id as i32,
                    "minecraft:painting",
                    f64::from(p.pos[0]) + 0.5,
                    f64::from(p.pos[1]) + 0.5,
                    f64::from(p.pos[2]) + 0.5,
                    0.0,
                );
            }
            let positions: Vec<(i32, i32, i32)> = self
                .world
                .block_entities
                .iter()
                .map(|(pos, _)| *pos)
                .collect();
            quill_runtime::begin_block_entity_snapshot();
            for pos in positions {
                let at = [pos.0, pos.1, pos.2];
                if let Some(tag) = self.block_entity_nbt(at) {
                    quill_runtime::set_block_entity_snapshot(
                        at,
                        horizon_client::scoreboard::tag_to_json(&tag),
                    );
                }
            }
        }
        quill_runtime::on_custom_block_tick(self.dim.id());
        quill_runtime::on_custom_entity_tick(self.dim.id());
        let actions = quill_runtime::drain_queued_actions();
        if actions.is_empty() {
            return;
        }

        for queued in actions {
            if let Some(plugin) = queued.plugin.as_deref() {
                let cap = queued.action.required_cap();
                if !quill_runtime::plugin_allows_capability(plugin, cap) {
                    log::warn!(
                        "[Quill] plugin '{plugin}' is not allowed the '{}' capability; dropping action",
                        cap.as_str()
                    );
                    continue;
                }
            }
            let action = queued.action;
            match action {
                quill_api::virtual_world::VirtualAction::SendFakeBlock {
                    target_player,
                    x,
                    y,
                    z,
                    block_state_id,
                } => {
                    let packet = C::BlockUpdate(play::BlockUpdate {
                        pos: [x, y, z],
                        state: block_state_id as i32,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SpawnVirtualEntity {
                    target_player,
                    entity,
                } => {
                    let packet = C::AddEntity(play::AddEntity {
                        id: entity.entity_id,
                        uuid: entity.uuid,
                        kind: entity.entity_type_id,
                        position: [entity.x, entity.y, entity.z],
                        velocity: [0.0, 0.0, 0.0],
                        pitch: (entity.pitch * 256.0 / 360.0) as i8,
                        yaw: (entity.yaw * 256.0 / 360.0) as i8,
                        head_yaw: (entity.yaw * 256.0 / 360.0) as i8,
                        data: 0,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::DestroyVirtualEntity {
                    target_player,
                    entity_ids,
                } => {
                    let packet = C::RemoveEntities(play::RemoveEntities { ids: entity_ids });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::AttachPassengers {
                    target_player,
                    vehicle_entity_id,
                    passenger_entity_ids,
                } => {
                    let packet = C::SetPassengers(play::SetPassengers {
                        vehicle: vehicle_entity_id,
                        passengers: passenger_entity_ids,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SpawnTextDisplay {
                    target_player,
                    entity_id,
                    uuid,
                    x,
                    y,
                    z,
                    translation_y,
                    billboard,
                    text,
                    opacity,
                    see_through,
                    shadow,
                    background,
                } => {
                    let type_id = if let Some(host) = self.lan.as_ref() {
                        host.hub
                            .registry_id("minecraft:entity_type", "minecraft:text_display")
                            .unwrap_or(101)
                    } else {
                        101
                    };
                    let comp = quill_api::Component::smart_parse(&text);
                    let comp_json = comp.to_json_value();
                    let text_nbt = horizon_client::lan::data::component_nbt(&comp_json);

                    let flags: i8 =
                        (if shadow { 1 } else { 0 }) | (if see_through { 2 } else { 0 });
                    let values = vec![
                        (
                            11,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(vec![
                                0.0,
                                translation_y,
                                0.0,
                            ]),
                        ),
                        (
                            15,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(billboard as i8),
                        ),
                        (
                            23,
                            horizon_protocol::entity_data::serializer::COMPONENT,
                            horizon_protocol::entity_data::Value::Text(text_nbt),
                        ),
                        (
                            25,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(background),
                        ),
                        (
                            26,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(opacity),
                        ),
                        (
                            27,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(flags),
                        ),
                    ];

                    let data_packet = C::SetEntityData(play::SetEntityData {
                        id: entity_id,
                        values,
                    });

                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                let spawn_pos = if x == 0.0 && y == 0.0 && z == 0.0 {
                                    g.position
                                } else {
                                    [x, y, z]
                                };
                                let add_packet = C::AddEntity(play::AddEntity {
                                    id: entity_id,
                                    uuid,
                                    kind: type_id,
                                    position: spawn_pos,
                                    velocity: [0.0, 0.0, 0.0],
                                    pitch: 0,
                                    yaw: 0,
                                    head_yaw: 0,
                                    data: 0,
                                });
                                g.send(&add_packet);
                                g.send(&data_packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::UpdateTextDisplay {
                    target_player,
                    entity_id,
                    translation_y,
                    text,
                    opacity,
                    see_through,
                    shadow,
                    background,
                } => {
                    let mut values = Vec::new();
                    if let Some(ty) = translation_y {
                        values.push((
                            11,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(vec![0.0, ty, 0.0]),
                        ));
                    }
                    if let Some(t) = text {
                        let comp = quill_api::Component::smart_parse(&t);
                        let comp_json = comp.to_json_value();
                        let text_nbt = horizon_client::lan::data::component_nbt(&comp_json);
                        values.push((
                            23,
                            horizon_protocol::entity_data::serializer::COMPONENT,
                            horizon_protocol::entity_data::Value::Text(text_nbt),
                        ));
                    }
                    if let Some(bg) = background {
                        values.push((
                            25,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(bg),
                        ));
                    }
                    if let Some(op) = opacity {
                        values.push((
                            26,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(op),
                        ));
                    }
                    if see_through.is_some() || shadow.is_some() {
                        let flags: i8 = (if shadow.unwrap_or(false) { 1 } else { 0 })
                            | (if see_through.unwrap_or(false) { 2 } else { 0 });
                        values.push((
                            27,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(flags),
                        ));
                    }

                    if !values.is_empty() {
                        let data_packet = C::SetEntityData(play::SetEntityData {
                            id: entity_id,
                            values,
                        });
                        if let Some(host) = self.lan.as_ref() {
                            for g in &host.hub.guests {
                                if target_player.is_none() || target_player == Some(g.uuid) {
                                    g.send(&data_packet);
                                }
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::TeleportVirtualEntity {
                    target_player,
                    entity_id,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                } => {
                    let packet = C::TeleportEntity(play::TeleportEntity {
                        id: entity_id,
                        position: [x, y, z],
                        delta: [0.0, 0.0, 0.0],
                        yaw,
                        pitch,
                        relatives: 0,
                        on_ground: false,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::TeleportPlayer {
                    player_uuid,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                } => {
                    if let Some(host) = self.lan.as_mut()
                        && let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid)
                    {
                        g.position = [x, y, z];
                        g.yaw = yaw;
                        g.pitch = pitch;
                        g.send(&C::PlayerPosition(play::PlayerPosition {
                            teleport: 0,
                            position: [x, y, z],
                            delta: [0.0, 0.0, 0.0],
                            yaw,
                            pitch,
                            relatives: 0,
                        }));
                    }
                }
                quill_api::virtual_world::VirtualAction::SendActionBar {
                    player_uuid,
                    message,
                } => {
                    let comp = quill_api::Component::smart_parse(&message);
                    let json = comp.to_json_value();
                    let nbt = horizon_client::lan::data::component_nbt(&json);
                    let packet = C::SetActionBarText(play::Text { text: nbt });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SendTitle {
                    player_uuid,
                    title,
                    subtitle,
                } => {
                    let title_comp = quill_api::Component::smart_parse(&title);
                    let title_json = title_comp.to_json_value();
                    let title_nbt = horizon_client::lan::data::component_nbt(&title_json);
                    let title_packet = C::SetTitleText(play::Text { text: title_nbt });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&title_packet);
                                if let Some(sub) = &subtitle {
                                    let sub_comp = quill_api::Component::smart_parse(sub);
                                    let sub_json = sub_comp.to_json_value();
                                    let sub_nbt =
                                        horizon_client::lan::data::component_nbt(&sub_json);
                                    g.send(&C::SetSubtitleText(play::Text { text: sub_nbt }));
                                }
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerGameMode {
                    player_uuid,
                    game_mode,
                } => {
                    if let Some(host) = self.lan.as_mut()
                        && let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid)
                    {
                        g.game_mode = game_mode;
                        g.send(&C::GameEvent(play::GameEvent {
                            event: 3,
                            param: game_mode as f32,
                        }));
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerFlying {
                    player_uuid,
                    flying,
                } => {
                    if let Some(host) = self.lan.as_mut()
                        && let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid)
                    {
                        g.flying = flying;
                        g.send(&g.abilities());
                    }
                }
                quill_api::virtual_world::VirtualAction::SetWorldBlock {
                    x,
                    y,
                    z,
                    block_state_id,
                } => {
                    let dim = self.dim.id().to_string();
                    self.native_set_block(
                        &dim,
                        [x, y, z],
                        horizon_world::registry::BlockStateId(block_state_id),
                        3,
                    );
                }
                quill_api::virtual_world::VirtualAction::SetCustomBlock { x, y, z, name } => {
                    if let Some(state) = quill_runtime::resolve_custom_block(&name) {
                        let dim = self.dim.id().to_string();
                        self.native_set_block(
                            &dim,
                            [x, y, z],
                            horizon_world::registry::BlockStateId(state),
                            3,
                        );
                        quill_runtime::set_custom_block_pos([x, y, z], &name);
                    }
                }
                quill_api::virtual_world::VirtualAction::SendResourcePack {
                    player_uuid,
                    url,
                    hash,
                    required,
                    prompt,
                } => {
                    let prompt_tag = prompt.map(|p| {
                        let comp = quill_api::Component::smart_parse(&p);
                        horizon_client::lan::data::component_nbt(&comp.to_json_value())
                    });
                    let packet = C::ResourcePackPush(
                        horizon_protocol::packets::configuration::ResourcePackPush {
                            id: 0x5041_434b_0000_0000_u128 | (player_uuid & 0xFFFF),
                            url,
                            hash,
                            required,
                            prompt: prompt_tag,
                        },
                    );
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::OpenScreen {
                    player_uuid,
                    container_id,
                    menu_type,
                    title,
                } => {
                    let comp = quill_api::Component::smart_parse(&title);
                    let title_tag = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    let packet = C::OpenScreen(play::OpenScreen {
                        container: container_id,
                        menu: menu_type,
                        title: title_tag,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetContainerSlot {
                    player_uuid,
                    container_id,
                    slot,
                    item,
                } => {
                    let proto_stack = item.as_ref().map(convert_item);
                    let packet = C::ContainerSetSlot(play::ContainerSetSlot {
                        container: container_id,
                        state: 0,
                        slot,
                        item: proto_stack,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::GiveItem { player_uuid, item } => {
                    let proto_stack = convert_item(&item);
                    let server_stack = self.horizon_stack(&item);
                    let packet = C::ContainerSetSlot(play::ContainerSetSlot {
                        container: 0,
                        state: 0,
                        slot: 36, // Hotbar slot 0
                        item: Some(proto_stack),
                    });
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid == player_uuid {
                                if let Some(stack) = server_stack.clone() {
                                    g.inventory[0] = Some(stack);
                                }
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SendPluginMessage {
                    player_uuid,
                    channel,
                    data,
                } => {
                    let packet =
                        C::CustomPayload(horizon_protocol::packets::configuration::CustomPayload {
                            channel,
                            data,
                        });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetBlockBatch { blocks } => {
                    let dim = self.dim.id().to_string();
                    for (pos, block_state_id) in blocks {
                        self.native_set_block(
                            &dim,
                            [pos.x, pos.y, pos.z],
                            horizon_world::registry::BlockStateId(block_state_id),
                            3,
                        );
                    }
                }
                quill_api::virtual_world::VirtualAction::ShowBossBar {
                    player_uuid,
                    bar_id,
                    title,
                    progress,
                    color,
                    overlay,
                } => {
                    let comp = quill_api::Component::smart_parse(&title);
                    let name_tag = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    let packet = C::BossEvent(play::BossEvent {
                        id: bar_id,
                        action: play::BossAction::Add {
                            name: name_tag,
                            progress,
                            color,
                            overlay,
                            darken: false,
                            music: false,
                            fog: false,
                        },
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::UpdateBossBar {
                    player_uuid,
                    bar_id,
                    progress,
                } => {
                    let packet = C::BossEvent(play::BossEvent {
                        id: bar_id,
                        action: play::BossAction::UpdateProgress { progress },
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::RemoveBossBar {
                    player_uuid,
                    bar_id,
                } => {
                    let packet = C::BossEvent(play::BossEvent {
                        id: bar_id,
                        action: play::BossAction::Remove,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetScoreboardObjective {
                    player_uuid,
                    name,
                    title,
                    slot,
                } => {
                    let comp = quill_api::Component::smart_parse(&title);
                    let title_tag = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    let pkt_obj = C::SetObjective(play::SetObjective {
                        name: name.clone(),
                        method: 0,
                        display: Some((title_tag, 0, None)),
                    });
                    let pkt_disp = C::SetDisplayObjective(play::SetDisplayObjective {
                        slot,
                        objective: name,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&pkt_obj);
                                g.send(&pkt_disp);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetScoreboardScore {
                    player_uuid,
                    objective,
                    owner,
                    score,
                } => {
                    let packet = C::SetScore(play::SetScore {
                        owner,
                        objective,
                        score,
                        display: None,
                        number_format: None,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::ResetScoreboardScore {
                    player_uuid,
                    objective,
                    owner,
                } => {
                    let packet = C::ResetScore(play::ResetScore { owner, objective });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetScoreboardTeam {
                    player_uuid,
                    name,
                    prefix,
                    suffix,
                    color,
                    players,
                } => {
                    let empty_comp =
                        || horizon_client::lan::data::component_nbt(&serde_json::json!(""));
                    let pre_tag = prefix
                        .map(|p| {
                            let c = quill_api::Component::smart_parse(&p);
                            horizon_client::lan::data::component_nbt(&c.to_json_value())
                        })
                        .unwrap_or_else(empty_comp);
                    let suf_tag = suffix
                        .map(|s| {
                            let c = quill_api::Component::smart_parse(&s);
                            horizon_client::lan::data::component_nbt(&c.to_json_value())
                        })
                        .unwrap_or_else(empty_comp);
                    let disp_tag =
                        horizon_client::lan::data::component_nbt(&serde_json::json!(&name));
                    let vis = if name == "displaytags_hide" { 1 } else { 0 };

                    let packet = C::SetPlayerTeam(play::SetPlayerTeam {
                        name,
                        method: 0,
                        parameters: Some(play::TeamParameters {
                            display_name: disp_tag,
                            prefix: pre_tag,
                            suffix: suf_tag,
                            name_tag_visibility: vis,
                            collision_rule: 0,
                            color,
                            options: 0,
                        }),
                        players,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::DrawMap {
                    player_uuid,
                    map_id,
                    start_x,
                    start_y,
                    width,
                    height,
                    colors,
                } => {
                    let packet = C::MapItemData(play::MapItemData {
                        map_id,
                        scale: 0,
                        locked: true,
                        decorations: None,
                        patch: Some(play::MapPatch {
                            start_x: start_x as i32,
                            start_y: start_y as i32,
                            width: width as i32,
                            height: height as i32,
                            colors,
                        }),
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SendToast {
                    player_uuid,
                    title,
                    description,
                    icon_item_id,
                    frame,
                } => {
                    let id = format!("quill:toast_{}_{}", icon_item_id, frame);
                    let comp_title = quill_api::Component::smart_parse(&title);
                    let comp_desc = quill_api::Component::smart_parse(&description);
                    let title_tag =
                        horizon_client::lan::data::component_nbt(&comp_title.to_json_value());
                    let desc_tag =
                        horizon_client::lan::data::component_nbt(&comp_desc.to_json_value());
                    let icon_stack = horizon_protocol::item::Stack::new(icon_item_id as i32, 1);

                    let packet = C::UpdateAdvancements(play::UpdateAdvancements {
                        reset: false,
                        added: vec![play::Advancement {
                            id: id.clone(),
                            parent: None,
                            display: Some(play::AdvancementDisplay {
                                title: title_tag,
                                description: desc_tag,
                                icon: icon_stack,
                                frame,
                                show_toast: true,
                                hidden: true,
                                background: None,
                            }),
                            requirements: vec![vec!["criterion".to_string()]],
                            telemetry: false,
                            x: 0.0,
                            y: 0.0,
                        }],
                        removed: Vec::new(),
                        progress: vec![(id, vec![("criterion".to_string(), Some(1))])],
                        show: true,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SendMessage {
                    player_uuid,
                    message,
                } => {
                    let comp = quill_api::Component::smart_parse(&message);
                    let json = comp.to_json_value();
                    let nbt = horizon_client::lan::data::component_nbt(&json);
                    let packet = C::SystemChat(play::SystemChat {
                        content: nbt,
                        overlay: false,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if player_uuid.is_none() || player_uuid == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::PlaySound {
                    target_player,
                    sound,
                    category,
                    x,
                    y,
                    z,
                    volume,
                    pitch,
                } => {
                    let packet = C::Sound(play::Sound {
                        sound: (0, Some((sound, None))),
                        source: category,
                        x: (x * 8.0) as i32,
                        y: (y * 8.0) as i32,
                        z: (z * 8.0) as i32,
                        volume,
                        pitch,
                        seed: 0,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SpawnParticle {
                    target_player,
                    particle_id,
                    x,
                    y,
                    z,
                    offset_x,
                    offset_y,
                    offset_z,
                    count,
                    speed,
                } => {
                    let packet = C::LevelParticles(play::LevelParticles {
                        particle: horizon_protocol::entity_data::Particle {
                            id: particle_id,
                            data: None,
                        },
                        override_limiter: false,
                        always_show: false,
                        pos: [x, y, z],
                        dist: [offset_x, offset_y, offset_z],
                        max_speed: [speed, speed, speed],
                        count,
                        randomization: 0,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::CreateExplosion {
                    x,
                    y,
                    z,
                    power,
                    fire: _,
                } => {
                    let packet = C::Explode(play::Explode {
                        center: [x, y, z],
                        radius: power,
                        block_count: 0,
                        knockback: None,
                        particle: horizon_protocol::entity_data::Particle { id: 0, data: None },
                        sound: (0, Some(("minecraft:entity.generic.explode".into(), None))),
                        block_particles: Vec::new(),
                        play_sound: true,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            g.send(&packet);
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetWeather {
                    raining,
                    thundering,
                } => {
                    let packet = C::GameEvent(play::GameEvent {
                        event: if raining { 2 } else { 1 },
                        param: 0.0,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            g.send(&packet);
                            if thundering {
                                g.send(&C::GameEvent(play::GameEvent {
                                    event: 8,
                                    param: 1.0,
                                }));
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetTime { time } => {
                    let packet = C::SetTime(play::SetTime {
                        game_time: time,
                        clocks: Vec::new(),
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            g.send(&packet);
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::KickPlayer {
                    player_uuid,
                    reason,
                } => {
                    let comp = quill_api::Component::smart_parse(&reason);
                    let nbt = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    if let Some(host) = self.lan.as_mut() {
                        let conns: Vec<u32> = host
                            .hub
                            .guests
                            .iter()
                            .filter(|g| g.uuid == player_uuid)
                            .map(|g| g.conn)
                            .collect();
                        for conn in conns {
                            host.hub.kick(conn, nbt.clone());
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerHealth {
                    player_uuid,
                    health,
                    food,
                    saturation,
                } => {
                    let clamped_food = food.clamp(0, 20);
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid == player_uuid {
                                g.health = health;
                                g.food = clamped_food;
                                g.saturation = saturation;
                                if let Some(m) = g.motion.as_mut() {
                                    let _ = m.set_health(health, false);
                                    m.health.food.food = clamped_food;
                                    m.health.food.saturation = saturation;
                                }
                                let packet = C::SetHealth(play::SetHealth {
                                    health,
                                    food: clamped_food,
                                    saturation,
                                });
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerAttribute {
                    player_uuid,
                    attribute,
                    value,
                } => {
                    let full = if attribute.starts_with("minecraft:") {
                        attribute.clone()
                    } else {
                        format!("minecraft:{attribute}")
                    };
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid != player_uuid {
                                continue;
                            }
                            let Some(m) = g.motion.as_mut() else { continue };
                            let Some(key) = m.attributes.key(&full) else {
                                continue;
                            };
                            let Ok(Some(handle)) = m.attributes.get_instance(Some(key)) else {
                                continue;
                            };
                            let _ = m.attributes.edit(&handle, |instance, observer| {
                                let _ = instance.set_base_value(value, observer);
                                Ok(())
                            });
                            if full == "minecraft:max_health" {
                                let _ = m.clamp_health_to_max();
                                g.health = m.health.health();
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerCursor { player_uuid, item } => {
                    let server_stack = item.as_ref().and_then(|it| self.horizon_stack(it));
                    if let Some(host) = self.lan.as_mut() {
                        let net = host.hub.stack(&server_stack);
                        for g in &mut host.hub.guests {
                            if g.uuid == player_uuid {
                                g.carried = server_stack.clone();
                                g.send(&C::SetCursorItem(play::SetCursorItem {
                                    item: net.clone(),
                                }));
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerVelocity {
                    player_uuid,
                    vx,
                    vy,
                    vz,
                } => {
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid == player_uuid {
                                if let Some(m) = g.motion.as_mut() {
                                    m.velocity = horizon_core::geometry::Vec3::new(vx, vy, vz);
                                }
                                let packet = C::SetEntityMotion(play::SetEntityMotion {
                                    id: g.entity_id,
                                    velocity: [vx, vy, vz],
                                });
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::OpenMerchant {
                    player_uuid,
                    title,
                    offers,
                    level,
                    xp,
                } => {
                    let comp = quill_api::Component::smart_parse(&title);
                    let nbt = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    let container_id = 1;
                    let open_packet = C::OpenScreen(play::OpenScreen {
                        container: container_id,
                        menu: 19,
                        title: nbt,
                    });
                    let mut net_offers = Vec::with_capacity(offers.len());
                    for o in offers {
                        let cost_a = convert_item(&o.cost_a).into();
                        let result = convert_item(&o.result);
                        let cost_b = o.cost_b.as_ref().map(|b| convert_item(b).into());
                        net_offers.push(play::NetOffer {
                            cost_a,
                            result,
                            cost_b,
                            out_of_stock: false,
                            uses: o.uses,
                            max_uses: o.max_uses,
                            xp: o.xp,
                            special_price: o.special_price,
                            price_multiplier: o.price_multiplier,
                            demand: o.demand,
                        });
                    }
                    let offers_packet = C::MerchantOffers(play::MerchantOffers {
                        container: container_id,
                        offers: net_offers,
                        level,
                        xp,
                        show_progress: true,
                        can_restock: true,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&open_packet);
                                g.send(&offers_packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetVillagerGossip {
                    villager_entity_id,
                    player_uuid,
                    gossip_type,
                    value,
                } => {
                    let uuid = [
                        (player_uuid >> 96) as i32,
                        (player_uuid >> 64) as i32,
                        (player_uuid >> 32) as i32,
                        player_uuid as i32,
                    ];
                    let kind = match gossip_type {
                        quill_api::types::GossipType::MajorNegative => {
                            horizon_client::gossip::GossipType::MajorNegative
                        }
                        quill_api::types::GossipType::MinorNegative => {
                            horizon_client::gossip::GossipType::MinorNegative
                        }
                        quill_api::types::GossipType::MinorPositive => {
                            horizon_client::gossip::GossipType::MinorPositive
                        }
                        quill_api::types::GossipType::MajorPositive => {
                            horizon_client::gossip::GossipType::MajorPositive
                        }
                        quill_api::types::GossipType::Trading => {
                            horizon_client::gossip::GossipType::Trading
                        }
                    };
                    if let Some(i) = self
                        .mobs
                        .iter()
                        .position(|m| m.id == villager_entity_id as u32)
                    {
                        horizon_client::mobs::villager::ext_mut(&mut self.mobs[i])
                            .gossips
                            .add(uuid, kind, value);
                    }
                }
                quill_api::virtual_world::VirtualAction::SpawnEntity { kind, x, y, z } => {
                    let def = quill_runtime::resolve_custom_entity_def(&kind);
                    let alias_name = kind.clone();
                    let child_kind = def.as_ref().map(|d| d.base_entity.clone()).unwrap_or(kind);
                    if let Some(id) = self.spawn_mob(&child_kind, [x, y, z], false) {
                        if def.is_some() {
                            quill_runtime::register_custom_entity_instance(id as i32, &alias_name);
                        }
                        if let Some(max_health) = def.and_then(|d| d.max_health)
                            && let Some(mob) = self.mobs.iter_mut().find(|m| m.id == id)
                        {
                            mob.health = max_health;
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::DropItem { x, y, z, item } => {
                    if let Some(server_stack) = self.horizon_stack(&item) {
                        self.spawn_item_own(server_stack, [x, y, z], 10);
                    }
                }
                quill_api::virtual_world::VirtualAction::SummonEntity { kind, x, y, z, nbt } => {
                    let mut command = format!("summon {kind} {x} {y} {z}");
                    if let Some(nbt) = nbt {
                        command.push(' ');
                        command.push_str(&nbt);
                    }
                    let _ = self.run_command_quietly(&command);
                }
                quill_api::virtual_world::VirtualAction::MobNavigate {
                    entity_id,
                    x,
                    y,
                    z,
                    reach,
                    speed,
                } => {
                    let dim = self.dim.id().to_string();
                    self.native_mob_navigate(&dim, entity_id as u32, [x, y, z], reach, speed);
                }
                quill_api::virtual_world::VirtualAction::MobFollow {
                    entity_id,
                    target_entity_id,
                    speed,
                } => {
                    let dim = self.dim.id().to_string();
                    self.native_mob_follow(&dim, entity_id as u32, target_entity_id as u32, speed);
                }
                quill_api::virtual_world::VirtualAction::MobStop { entity_id } => {
                    let dim = self.dim.id().to_string();
                    self.native_mob_stop(&dim, entity_id as u32);
                }
                quill_api::virtual_world::VirtualAction::MobLookAt { entity_id, x, y, z } => {
                    let dim = self.dim.id().to_string();
                    self.native_mob_look_at(&dim, entity_id as u32, [x, y, z]);
                }
                quill_api::virtual_world::VirtualAction::MobAttack {
                    entity_id,
                    target_entity_id,
                } => {
                    let dim = self.dim.id().to_string();
                    self.native_mob_attack(&dim, entity_id as u32, target_entity_id as u32);
                }
                quill_api::virtual_world::VirtualAction::SetEntityRotation {
                    entity_id,
                    yaw,
                    pitch,
                } => {
                    let dim = self.dim.id().to_string();
                    self.native_set_entity_rotation(&dim, entity_id as u32, yaw, pitch, None);
                }
                quill_api::virtual_world::VirtualAction::SetEntityAttribute {
                    entity_id,
                    attribute,
                    value,
                } => {
                    let short = attribute.strip_prefix("minecraft:").unwrap_or(&attribute);
                    let mut handled = false;
                    if let Some(attr) = horizon_client::mobs::finalize::command_attr(short)
                        && let Some(m) = self.mobs.iter_mut().find(|m| m.id == entity_id as u32)
                        && horizon_client::mobs::finalize::default_value(m, attr).is_some()
                    {
                        horizon_client::mobs::finalize::set_base(m, attr, value);
                        if matches!(attr, horizon_client::mobs::finalize::Attr::MaxHealth) {
                            let max = horizon_client::mobs::finalize::max_health(m);
                            if m.health > max {
                                m.health = max;
                            }
                        }
                        handled = true;
                    }
                    if !handled {
                        let full = if attribute.starts_with("minecraft:") {
                            attribute.clone()
                        } else {
                            format!("minecraft:{attribute}")
                        };
                        let catalog = self.motion.attributes.clone();
                        if let Some(map) = self.generic_attributes(
                            super::commands::Target::Mob(entity_id as u32),
                            &full,
                        ) && let Some(key) = catalog.id(&full)
                            && map.has(key)
                        {
                            map.edit(key, |instance, observer| {
                                let _ = instance.set_base_value(value, observer);
                            });
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::MergeEntityNbt { entity_id, nbt } => {
                    if let Ok((horizon_world::nbt::Tag::Compound(compound), _)) =
                        horizon_world::nbt::parse_snbt(&nbt)
                    {
                        let dim = self.dim.id().to_string();
                        self.native_merge_entity_nbt(&dim, entity_id as u32, compound);
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerInventorySlot {
                    player_uuid,
                    slot,
                    item,
                } => {
                    let proto_stack = item.as_ref().map(convert_item);
                    let server_stack = item.as_ref().and_then(|it| self.horizon_stack(it));
                    let proto_slot = match slot {
                        0..=8 => Some((36 + slot) as i16),
                        9..=35 => Some(slot as i16),
                        100..=103 => Some((108 - slot) as i16),
                        150 => Some(45),
                        _ => None,
                    };
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid == player_uuid {
                                match slot {
                                    0..=35 => g.inventory[slot as usize] = server_stack.clone(),
                                    100..=103 => {
                                        g.armor[(103 - slot) as usize] = server_stack.clone()
                                    }
                                    150 => g.offhand = server_stack.clone(),
                                    200..=226 if (item.is_some() || server_stack.is_none()) => {
                                        g.ender_items[(slot - 200) as usize] = server_stack.clone();
                                    }
                                    _ => {}
                                }
                                if let Some(proto_slot) = proto_slot {
                                    g.send(&C::ContainerSetSlot(play::ContainerSetSlot {
                                        container: 0,
                                        state: 0,
                                        slot: proto_slot,
                                        item: proto_stack.clone(),
                                    }));
                                }
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::OpenInputMenu {
                    player_uuid,
                    rows,
                    title,
                    items,
                    input_start,
                    input_end,
                } => {
                    let converted: Vec<Option<horizon_client::items::ItemStack>> = items
                        .into_iter()
                        .map(|item| item.and_then(|item| self.horizon_stack(&item)))
                        .collect();
                    self.native_open_menu_with_input(
                        player_uuid,
                        rows,
                        horizon_client::text::Text::literal(title),
                        converted,
                        input_start..input_end,
                    );
                }
                quill_api::virtual_world::VirtualAction::CloseMenu { player_uuid } => {
                    self.native_close_menu(player_uuid);
                }
                quill_api::virtual_world::VirtualAction::RemoveEntity { entity_id } => {
                    if let Some(mob) = self.mobs.iter_mut().find(|m| m.id == entity_id as u32) {
                        mob.removed = true;
                    }
                }
                quill_api::virtual_world::VirtualAction::SetBlockEntityNbt { pos, nbt } => {
                    let command =
                        format!("data merge block {} {} {} {}", pos[0], pos[1], pos[2], nbt);
                    let _ = self.run_command_quietly(&command);
                }
                quill_api::virtual_world::VirtualAction::DamageEntity { entity_id, amount } => {
                    self.hurt_mob_armor(
                        entity_id as u32,
                        amount,
                        horizon_client::mobs::DamageKind::Generic,
                    );
                }
                quill_api::virtual_world::VirtualAction::AddPotionEffect {
                    target_player,
                    effect,
                    duration_ticks,
                    amplifier,
                } => {
                    let name = self.lan.as_ref().and_then(|host| {
                        host.hub
                            .guests
                            .iter()
                            .find(|g| g.uuid == target_player)
                            .map(|g| g.name.clone())
                    });
                    if let Some(name) = name {
                        let secs = (duration_ticks / 20).max(1);
                        let _ = self.run_command_quietly(&format!(
                            "effect give {name} {effect} {secs} {amplifier}"
                        ));
                    }
                }
                quill_api::virtual_world::VirtualAction::ClearPotionEffects { target_player } => {
                    let name = self.lan.as_ref().and_then(|host| {
                        host.hub
                            .guests
                            .iter()
                            .find(|g| g.uuid == target_player)
                            .map(|g| g.name.clone())
                    });
                    if let Some(name) = name {
                        let _ = self.run_command_quietly(&format!("effect clear {name}"));
                    }
                }
                quill_api::virtual_world::VirtualAction::GiveExperience {
                    target_player,
                    amount,
                } => {
                    let name = self.lan.as_ref().and_then(|host| {
                        host.hub
                            .guests
                            .iter()
                            .find(|g| g.uuid == target_player)
                            .map(|g| g.name.clone())
                    });
                    if let Some(name) = name {
                        let _ = self.run_command_quietly(&format!("xp add {name} {amount} points"));
                    }
                }
                quill_api::virtual_world::VirtualAction::SetFoodLevel {
                    target_player,
                    food_level,
                } => {
                    let clamped = food_level.clamp(0, 20);
                    if let Some(host) = self.lan.as_mut() {
                        for g in &mut host.hub.guests {
                            if g.uuid == target_player {
                                g.food = clamped;
                                let packet = C::SetHealth(play::SetHealth {
                                    health: g.health,
                                    food: clamped,
                                    saturation: g.saturation,
                                });
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::BroadcastMessage { message } => {
                    let comp = quill_api::Component::smart_parse(&message);
                    let nbt = horizon_client::lan::data::component_nbt(&comp.to_json_value());
                    let packet = C::SystemChat(play::SystemChat {
                        content: nbt,
                        overlay: false,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            g.send(&packet);
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::RunConsoleCommand { command } => {
                    let _ = self.run_command(&command);
                }
                quill_api::virtual_world::VirtualAction::SpawnItemDisplay {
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
                } => {
                    let type_id = if let Some(host) = self.lan.as_ref() {
                        host.hub
                            .registry_id("minecraft:entity_type", "minecraft:item_display")
                            .unwrap_or(62)
                    } else {
                        62
                    };
                    let add_packet = C::AddEntity(play::AddEntity {
                        id: entity_id,
                        uuid,
                        kind: type_id,
                        position: [x, y, z],
                        velocity: [0.0, 0.0, 0.0],
                        pitch: 0,
                        yaw: 0,
                        head_yaw: 0,
                        data: 0,
                    });
                    let stack = convert_item(&item);
                    let values = vec![
                        (
                            8,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(0),
                        ),
                        (
                            9,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(interpolation_duration),
                        ),
                        (
                            11,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(translation.to_vec()),
                        ),
                        (
                            12,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(scale.to_vec()),
                        ),
                        (
                            13,
                            horizon_protocol::entity_data::serializer::QUATERNION,
                            horizon_protocol::entity_data::Value::Floats(left_rotation.to_vec()),
                        ),
                        (
                            23,
                            horizon_protocol::entity_data::serializer::ITEM_STACK,
                            horizon_protocol::entity_data::Value::Item(Some(stack)),
                        ),
                    ];
                    let data_packet = C::SetEntityData(play::SetEntityData {
                        id: entity_id,
                        values,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&add_packet);
                                g.send(&data_packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::UpdateDisplayTransform {
                    target_player,
                    entity_id,
                    translation,
                    scale,
                    left_rotation,
                    interpolation_duration,
                } => {
                    let values = vec![
                        (
                            8,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(0),
                        ),
                        (
                            9,
                            horizon_protocol::entity_data::serializer::INT,
                            horizon_protocol::entity_data::Value::Int(interpolation_duration),
                        ),
                        (
                            11,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(translation.to_vec()),
                        ),
                        (
                            12,
                            horizon_protocol::entity_data::serializer::VECTOR3,
                            horizon_protocol::entity_data::Value::Floats(scale.to_vec()),
                        ),
                        (
                            13,
                            horizon_protocol::entity_data::serializer::QUATERNION,
                            horizon_protocol::entity_data::Value::Floats(left_rotation.to_vec()),
                        ),
                    ];
                    let data_packet = C::SetEntityData(play::SetEntityData {
                        id: entity_id,
                        values,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&data_packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetEntityEquipment {
                    target_player,
                    entity_id,
                    slot,
                    item,
                } => {
                    let stack = item.as_ref().map(convert_item);
                    let packet = C::SetEquipment(play::SetEquipment {
                        id: entity_id,
                        slots: vec![(slot, stack)],
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetEntityInvisible {
                    target_player,
                    entity_id,
                    invisible,
                } => {
                    let flags = if invisible { 0x20_i8 } else { 0_i8 };
                    let packet = C::SetEntityData(play::SetEntityData {
                        id: entity_id,
                        values: vec![(
                            0,
                            horizon_protocol::entity_data::serializer::BYTE,
                            horizon_protocol::entity_data::Value::Byte(flags),
                        )],
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::FillCuboid {
                    min,
                    max,
                    block_state_id,
                } => {
                    let dim = self.dim.id().to_string();
                    let (x0, x1) = (min[0].min(max[0]), min[0].max(max[0]));
                    let (y0, y1) = (min[1].min(max[1]), min[1].max(max[1]));
                    let (z0, z1) = (min[2].min(max[2]), min[2].max(max[2]));
                    let state = horizon_world::registry::BlockStateId(block_state_id);
                    for y in y0..=y1 {
                        for z in z0..=z1 {
                            for x in x0..=x1 {
                                self.native_set_block(&dim, [x, y, z], state, 2);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetSignLines { pos, lines } => {
                    let cmd = format!(
                        "data merge block {} {} {} {{front_text:{{messages:[{:?},{:?},{:?},{:?}]}}}}",
                        pos[0], pos[1], pos[2], lines[0], lines[1], lines[2], lines[3]
                    );
                    let _ = self.run_command_quietly(&cmd);
                }
                quill_api::virtual_world::VirtualAction::SetBlockContainerSlot {
                    pos,
                    slot,
                    item,
                } => {
                    let new_stack = item.as_ref().and_then(|it| self.horizon_stack(it));
                    if let Some(horizon_client::containers::BlockEntity::Chest(items)) =
                        self.world.block_entities.get_mut(&(pos[0], pos[1], pos[2]))
                        && slot < items.len()
                    {
                        items[slot] = new_stack;
                    }
                }
                quill_api::virtual_world::VirtualAction::TeleportPlayerWorld {
                    player_uuid,
                    world,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                } => {
                    let is_vanilla = matches!(
                        world.as_str(),
                        "minecraft:overworld"
                            | "overworld"
                            | "world"
                            | "minecraft:the_nether"
                            | "nether"
                            | "world_nether"
                            | "minecraft:the_end"
                            | "end"
                            | "world_the_end"
                    );
                    if is_vanilla {
                        let dim = match world.as_str() {
                            "minecraft:the_nether" | "nether" | "world_nether" => {
                                "minecraft:the_nether"
                            }
                            "minecraft:the_end" | "end" | "world_the_end" => "minecraft:the_end",
                            _ => "minecraft:overworld",
                        };
                        let guest_name = self.lan.as_ref().and_then(|host| {
                            host.hub
                                .guests
                                .iter()
                                .find(|g| g.uuid == player_uuid)
                                .map(|g| g.name.clone())
                        });
                        if let Some(name) = guest_name {
                            let _ = self.run_command_quietly(&format!(
                                "execute in {dim} run tp {name} {x} {y} {z} {yaw} {pitch}"
                            ));
                        }
                    } else {
                        let desc = quill_runtime::world_manager().get_world(&world);
                        let base_dim = match desc
                            .as_ref()
                            .map(|d| d.dimension_type.as_str())
                            .unwrap_or("minecraft:overworld")
                        {
                            "minecraft:the_nether" | "nether" => super::Dim::Nether,
                            "minecraft:the_end" | "end" => super::Dim::End,
                            _ => super::Dim::Overworld,
                        };
                        let seed = desc.map(|d| d.seed).unwrap_or(self.level.seed as u64);
                        if self
                            .enter_custom_level(None, &world, base_dim, seed)
                            .is_ok()
                            && let Some(mut host) = self.lan.take()
                        {
                            let ctx = self.server_ctx();
                            if let Some(i) =
                                host.hub.guests.iter().position(|g| g.uuid == player_uuid)
                            {
                                host.hub.guests[i].new_body(true);
                                host.hub.change_level(
                                    i,
                                    [x, y, z],
                                    yaw,
                                    Some(pitch),
                                    false,
                                    0,
                                    &ctx,
                                );
                            }
                            self.lan = Some(host);
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SpawnVirtualPlayer {
                    target_player,
                    entity_id,
                    uuid,
                    name,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                } => {
                    if let Some(host) = self.lan.as_ref() {
                        let info_packet = C::PlayerInfoUpdate(play::PlayerInfoUpdate {
                            actions: 1,
                            entries: vec![host.hub.player_info(uuid, &name, 0, 0)],
                        });
                        let type_id = host
                            .hub
                            .registry_id("minecraft:entity_type", "minecraft:player")
                            .unwrap_or(148);
                        let add_packet = C::AddEntity(play::AddEntity {
                            id: entity_id,
                            uuid,
                            kind: type_id,
                            position: [x, y, z],
                            velocity: [0.0, 0.0, 0.0],
                            pitch: (pitch * 256.0 / 360.0) as i8,
                            yaw: (yaw * 256.0 / 360.0) as i8,
                            head_yaw: (yaw * 256.0 / 360.0) as i8,
                            data: 0,
                        });
                        for g in &host.hub.guests {
                            if target_player.is_none() || target_player == Some(g.uuid) {
                                g.send(&info_packet);
                                g.send(&add_packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SaveSchematic { name, min, max } => {
                    let (x0, x1) = (min[0].min(max[0]), min[0].max(max[0]));
                    let (y0, y1) = (min[1].min(max[1]), min[1].max(max[1]));
                    let (z0, z1) = (min[2].min(max[2]), min[2].max(max[2]));
                    let w = (x1 - x0 + 1).max(0) as u32;
                    let h = (y1 - y0 + 1).max(0) as u32;
                    let l = (z1 - z0 + 1).max(0) as u32;
                    let mut schem = quill_api::schematic::Schematic::new(w, h, l);
                    for dy in 0..h {
                        for dz in 0..l {
                            for dx in 0..w {
                                let state = self
                                    .world
                                    .block(x0 + dx as i32, y0 + dy as i32, z0 + dz as i32)
                                    .0;
                                schem.set_block(dx, dy, dz, state);
                            }
                        }
                    }
                    quill_runtime::store_schematic(&name, schem);
                    let _ = quill_runtime::save_schematic_file(&name);
                }
                quill_api::virtual_world::VirtualAction::LoadSpongeSchematic { name, path } => {
                    if let Ok(file) = std::fs::File::open(&path) {
                        use std::io::Read;
                        let mut dec = flate2::read::GzDecoder::new(file);
                        let mut raw = Vec::new();
                        if dec.read_to_end(&mut raw).is_ok()
                            && let Ok((named, _)) = horizon_world::nbt::read_named(
                                &raw,
                                horizon_world::nbt::Limits::templates(),
                            )
                        {
                            let root = named.tag.get("Schematic").unwrap_or(&named.tag);
                            let w = match root.get("Width") {
                                Some(horizon_world::nbt::Tag::Short(v)) => (*v).max(0) as u32,
                                _ => 0,
                            };
                            let h = match root.get("Height") {
                                Some(horizon_world::nbt::Tag::Short(v)) => (*v).max(0) as u32,
                                _ => 0,
                            };
                            let l = match root.get("Length") {
                                Some(horizon_world::nbt::Tag::Short(v)) => (*v).max(0) as u32,
                                _ => 0,
                            };
                            let blocks_tag = root.get("Blocks").unwrap_or(root);
                            let palette_tag =
                                blocks_tag.get("Palette").or_else(|| root.get("Palette"));
                            let data_tag = blocks_tag.get("Data").or_else(|| root.get("BlockData"));
                            if w > 0
                                && h > 0
                                && l > 0
                                && let (
                                    Some(horizon_world::nbt::Tag::Compound(pal)),
                                    Some(horizon_world::nbt::Tag::ByteArray(data)),
                                ) = (palette_tag, data_tag)
                            {
                                let mut id_map = std::collections::HashMap::new();
                                for (k, v) in pal {
                                    if let horizon_world::nbt::Tag::Int(idx) = v {
                                        let name_str = k.to_string_lossy();
                                        let state = super::render_control::parse_state(
                                            self.pack.assets.registry,
                                            &name_str,
                                        )
                                        .map(|s| s.0)
                                        .unwrap_or(0);
                                        id_map.insert(*idx as u32, state);
                                    }
                                }
                                let mut schem = quill_api::schematic::Schematic::new(w, h, l);
                                let mut cursor = 0usize;
                                let total = (w * h * l) as usize;
                                for i in 0..total {
                                    let mut val = 0u32;
                                    let mut shift = 0u32;
                                    while cursor < data.len() {
                                        let b = data[cursor];
                                        cursor += 1;
                                        val |= u32::from(b & 0x7F) << shift;
                                        if b & 0x80 == 0 {
                                            break;
                                        }
                                        shift += 7;
                                    }
                                    let state = id_map.get(&val).copied().unwrap_or(0);
                                    let x = (i as u32) % w;
                                    let z = ((i as u32) / w) % l;
                                    let y = (i as u32) / (w * l);
                                    schem.set_block(x, y, z, state);
                                }
                                quill_runtime::store_schematic(&name, schem);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetTitleTimes {
                    player_uuid,
                    fade_in,
                    stay,
                    fade_out,
                } => {
                    let packet = C::SetTitlesAnimation(play::TitlesAnimation {
                        fade_in,
                        stay,
                        fade_out,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetTabList {
                    player_uuid,
                    header,
                    footer,
                } => {
                    let header_comp = quill_api::Component::smart_parse(&header);
                    let footer_comp = quill_api::Component::smart_parse(&footer);
                    let packet = C::TabList(play::TabList {
                        header: horizon_client::lan::data::component_nbt(
                            &header_comp.to_json_value(),
                        ),
                        footer: horizon_client::lan::data::component_nbt(
                            &footer_comp.to_json_value(),
                        ),
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            let target = player_uuid.is_none_or(|uuid| uuid == g.uuid);
                            if target {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::OpenBook { player_uuid, hand } => {
                    let packet = C::OpenBook(play::OpenBook { hand });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
                            }
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetGameRule { name, value } => {
                    let Some(rule) = horizon_client::gamerules::rule(&name) else {
                        continue;
                    };
                    let parsed = match rule.default {
                        horizon_client::gamerules::Value::Bool(_) => {
                            match value.trim().to_ascii_lowercase().as_str() {
                                "true" => horizon_client::gamerules::Value::Bool(true),
                                "false" => horizon_client::gamerules::Value::Bool(false),
                                _ => continue,
                            }
                        }
                        horizon_client::gamerules::Value::Int(_) => {
                            match value.trim().parse::<i32>() {
                                Ok(parsed) if parsed >= rule.min && parsed <= rule.max => {
                                    horizon_client::gamerules::Value::Int(parsed)
                                }
                                _ => continue,
                            }
                        }
                    };
                    self.set_game_rule(rule, parsed);
                }
                quill_api::virtual_world::VirtualAction::SetDifficulty { difficulty } => {
                    if (0..=3).contains(&difficulty) {
                        self.set_difficulty_forced(difficulty as u8);
                    }
                }
                quill_api::virtual_world::VirtualAction::SetWorldBorder {
                    center_x,
                    center_z,
                    size,
                } => {
                    if size.is_finite() && size >= 1.0 {
                        self.border.set_size(size);
                    }
                    if center_x.is_finite() && center_z.is_finite() {
                        self.border.set_center([center_x, center_z]);
                    }
                    self.native_world_border_bounds_changed();
                    self.native_world_border_center_changed();
                }
                quill_api::virtual_world::VirtualAction::SetSpawnPoint {
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                } => {
                    let previous_point = self.world_spawn_position().map(|v| v.floor() as i32);
                    let old = self.level.world_spawn.replace([x, y, z]);
                    let old_angle = self.level.world_spawn_angle;
                    self.level.world_spawn_angle = [yaw, pitch];
                    if previous_point != [x, y, z]
                        || old_angle.map(f32::to_bits) != [yaw, pitch].map(f32::to_bits)
                    {
                        self.lan_broadcast_world_spawn();
                    }
                    self.native_spawn_change([x, y, z], [yaw, pitch]);
                    let floor = |position: horizon_core::geometry::Vec3| {
                        [
                            position.x.floor() as i32,
                            position.y.floor() as i32,
                            position.z.floor() as i32,
                        ]
                    };
                    if self.spawn.map(floor) == old {
                        self.spawn = Some(horizon_core::geometry::Vec3::new(
                            f64::from(x) + 0.5,
                            f64::from(y),
                            f64::from(z) + 0.5,
                        ));
                    }
                }
            }
        }
    }
}

impl Game<'_> {
    fn quill_stack(&self, stack: &horizon_client::items::ItemStack) -> quill_api::item::ItemStack {
        let mut item = quill_api::item::ItemStack::new(
            self.pack.item_renderer.item_id(&stack.item),
            stack.count as i32,
        );
        if let Some(tag) =
            horizon_client::item_data::encode_components_with_items(stack, self.res.items())
        {
            let named = horizon_world::nbt::NamedTag {
                name: "".into(),
                tag,
            };
            if let Ok(bytes) =
                horizon_world::nbt::write_named(&named, horizon_world::nbt::Limits::saved())
            {
                item.component_blob = Some(bytes);
            }
        }
        item
    }

    fn horizon_stack(
        &self,
        item: &quill_api::item::ItemStack,
    ) -> Option<horizon_client::items::ItemStack> {
        let name = self.pack.item_renderer.item_name(item.item_id)?;
        if let Some(blob) = &item.component_blob
            && let Ok((named, _)) =
                horizon_world::nbt::read_named(blob, horizon_world::nbt::Limits::saved())
        {
            let (damage, extra) = horizon_client::item_data::decode_components(Some(&named.tag));
            return Some(horizon_client::items::ItemStack {
                item: name.into(),
                count: item.count.max(1) as u32,
                damage,
                extra,
            });
        }
        Some(horizon_client::items::ItemStack::new(
            name,
            item.count.max(1) as u32,
        ))
    }
}

fn convert_item(item: &quill_api::ItemStack) -> horizon_protocol::item::Stack {
    let mut stack = horizon_protocol::item::Stack::new(item.item_id, item.count);
    if let Some(name) = &item.custom_name {
        let comp = quill_api::Component::smart_parse(name);
        let tag = horizon_client::lan::data::component_nbt(&comp.to_json_value());
        stack.added.push((
            horizon_protocol::item::component::CUSTOM_NAME,
            horizon_protocol::item::Component::Text(tag),
        ));
    }
    if !item.lore.is_empty() {
        let mut tags = Vec::new();
        for line in &item.lore {
            let comp = quill_api::Component::smart_parse(line);
            let tag = horizon_client::lan::data::component_nbt(&comp.to_json_value());
            tags.push(tag);
        }
        stack.added.push((
            horizon_protocol::item::component::LORE,
            horizon_protocol::item::Component::Lore(tags),
        ));
    }
    if let Some(cmd) = item.custom_model_data {
        stack.added.push((
            horizon_protocol::item::component::CUSTOM_MODEL_DATA,
            horizon_protocol::item::Component::CustomModelData {
                floats: vec![cmd as f32],
                flags: Vec::new(),
                strings: Vec::new(),
                colors: Vec::new(),
            },
        ));
    }
    if let Some(model) = &item.item_model {
        stack.added.push((
            horizon_protocol::item::component::ITEM_MODEL,
            horizon_protocol::item::Component::Ident(model.clone()),
        ));
    }
    if item.unbreakable {
        stack.added.push((
            horizon_protocol::item::component::UNBREAKABLE,
            horizon_protocol::item::Component::Bool(true),
        ));
    }
    if let Some(data) = &item.custom_data {
        stack.added.push((
            horizon_protocol::item::component::CUSTOM_DATA,
            horizon_protocol::item::Component::Nbt(horizon_client::lan::data::component_nbt(data)),
        ));
    }
    stack
}
