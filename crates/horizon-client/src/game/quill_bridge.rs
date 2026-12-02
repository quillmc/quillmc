//! Quill virtual packet & world action dispatcher for the Horizon game loop.

use super::Game;
use horizon_protocol::packets::play::{self, Clientbound as C};

impl Game<'_> {
    pub(super) fn dispatch_quill_virtual_actions(&mut self) {
        let actions = quill_runtime::drain_actions();
        if actions.is_empty() {
            return;
        }

        for action in actions {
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
                    background,
                } => {
                    let type_id = if let Some(host) = self.lan.as_ref() {
                        host.hub.registry_id("minecraft:entity_type", "minecraft:text_display").unwrap_or(101)
                    } else {
                        101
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

                    let comp = quill_api::Component::smart_parse(&text);
                    let comp_json = comp.to_json_value();
                    let text_nbt = horizon_client::lan::data::component_nbt(&comp_json);

                    let mut values = Vec::new();
                    values.push((11, horizon_protocol::entity_data::serializer::VECTOR3, horizon_protocol::entity_data::Value::Floats(vec![0.0, translation_y, 0.0])));
                    values.push((15, horizon_protocol::entity_data::serializer::BYTE, horizon_protocol::entity_data::Value::Byte(billboard as i8)));
                    values.push((23, horizon_protocol::entity_data::serializer::COMPONENT, horizon_protocol::entity_data::Value::Text(text_nbt)));
                    values.push((25, horizon_protocol::entity_data::serializer::INT, horizon_protocol::entity_data::Value::Int(background)));
                    values.push((26, horizon_protocol::entity_data::serializer::BYTE, horizon_protocol::entity_data::Value::Byte(opacity)));
                    let flags: i8 = if see_through { 2 } else { 0 };
                    values.push((27, horizon_protocol::entity_data::serializer::BYTE, horizon_protocol::entity_data::Value::Byte(flags)));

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
                quill_api::virtual_world::VirtualAction::UpdateTextDisplay {
                    target_player,
                    entity_id,
                    translation_y,
                    text,
                    opacity,
                    see_through,
                    background,
                } => {
                    let mut values = Vec::new();
                    if let Some(ty) = translation_y {
                        values.push((11, horizon_protocol::entity_data::serializer::VECTOR3, horizon_protocol::entity_data::Value::Floats(vec![0.0, ty, 0.0])));
                    }
                    if let Some(t) = text {
                        let comp = quill_api::Component::smart_parse(&t);
                        let comp_json = comp.to_json_value();
                        let text_nbt = horizon_client::lan::data::component_nbt(&comp_json);
                        values.push((23, horizon_protocol::entity_data::serializer::COMPONENT, horizon_protocol::entity_data::Value::Text(text_nbt)));
                    }
                    if let Some(bg) = background {
                        values.push((25, horizon_protocol::entity_data::serializer::INT, horizon_protocol::entity_data::Value::Int(bg)));
                    }
                    if let Some(op) = opacity {
                        values.push((26, horizon_protocol::entity_data::serializer::BYTE, horizon_protocol::entity_data::Value::Byte(op)));
                    }
                    if let Some(st) = see_through {
                        let flags: i8 = if st { 2 } else { 0 };
                        values.push((27, horizon_protocol::entity_data::serializer::BYTE, horizon_protocol::entity_data::Value::Byte(flags)));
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
                    if let Some(host) = self.lan.as_mut() {
                        if let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid) {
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
                                    let sub_nbt = horizon_client::lan::data::component_nbt(&sub_json);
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
                    if let Some(host) = self.lan.as_mut() {
                        if let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid) {
                            g.game_mode = game_mode;
                            g.send(&C::GameEvent(play::GameEvent {
                                event: 3,
                                param: game_mode as f32,
                            }));
                        }
                    }
                }
                quill_api::virtual_world::VirtualAction::SetPlayerFlying {
                    player_uuid,
                    flying,
                } => {
                    if let Some(host) = self.lan.as_mut() {
                        if let Some(g) = host.hub.guests.iter_mut().find(|g| g.uuid == player_uuid) {
                            g.flying = flying;
                            g.send(&g.abilities());
                        }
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
                quill_api::virtual_world::VirtualAction::GiveItem {
                    player_uuid,
                    item,
                } => {
                    let proto_stack = convert_item(&item);
                    let packet = C::ContainerSetSlot(play::ContainerSetSlot {
                        container: 0,
                        state: 0,
                        slot: 36, // Hotbar slot 0
                        item: Some(proto_stack),
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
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
                    let packet = C::CustomPayload(
                        horizon_protocol::packets::configuration::CustomPayload {
                            channel,
                            data,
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
                    let pre_tag = prefix.map(|p| {
                        let c = quill_api::Component::smart_parse(&p);
                        horizon_client::lan::data::component_nbt(&c.to_json_value())
                    }).unwrap_or(horizon_world::nbt::Tag::End);
                    let suf_tag = suffix.map(|s| {
                        let c = quill_api::Component::smart_parse(&s);
                        horizon_client::lan::data::component_nbt(&c.to_json_value())
                    }).unwrap_or(horizon_world::nbt::Tag::End);

                    let packet = C::SetPlayerTeam(play::SetPlayerTeam {
                        name,
                        method: 0,
                        parameters: Some(play::TeamParameters {
                            display_name: horizon_world::nbt::Tag::End,
                            prefix: pre_tag,
                            suffix: suf_tag,
                            name_tag_visibility: 0,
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
                    let title_tag = horizon_client::lan::data::component_nbt(&comp_title.to_json_value());
                    let desc_tag = horizon_client::lan::data::component_nbt(&comp_desc.to_json_value());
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
                        progress: vec![(
                            id,
                            vec![("criterion".to_string(), Some(1))],
                        )],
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
                        particle: horizon_protocol::entity_data::Particle {
                            id: 0,
                            data: None,
                        },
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
                                g.send(&C::GameEvent(play::GameEvent { event: 8, param: 1.0 }));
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
                        let conns: Vec<u32> = host.hub.guests.iter()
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
                    let packet = C::SetHealth(play::SetHealth {
                        health,
                        food,
                        saturation,
                    });
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
                                g.send(&packet);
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
                    if let Some(host) = self.lan.as_ref() {
                        for g in &host.hub.guests {
                            if g.uuid == player_uuid {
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
                        quill_api::types::GossipType::MajorNegative => horizon_client::gossip::GossipType::MajorNegative,
                        quill_api::types::GossipType::MinorNegative => horizon_client::gossip::GossipType::MinorNegative,
                        quill_api::types::GossipType::MinorPositive => horizon_client::gossip::GossipType::MinorPositive,
                        quill_api::types::GossipType::MajorPositive => horizon_client::gossip::GossipType::MajorPositive,
                        quill_api::types::GossipType::Trading => horizon_client::gossip::GossipType::Trading,
                    };
                    if let Some(i) = self.mobs.iter().position(|m| m.id == villager_entity_id as u32) {
                        horizon_client::mobs::villager::ext_mut(&mut self.mobs[i]).gossips.add(uuid, kind, value);
                    }
                }
            }
        }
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
    stack
}
