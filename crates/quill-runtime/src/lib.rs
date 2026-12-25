//! Quill Plugin Runtime and Event Bus.
#![forbid(unsafe_code)]

pub mod builtin_commands;
pub mod database;
pub mod http;
pub mod lua;
pub mod manager;
pub mod net;
pub mod pack_server;
pub mod placeholder;
pub mod proxy;
pub mod storage;
pub mod virtual_queue;
pub mod voice;
pub mod wasm;

pub use database::{db_delete, db_execute_sql, db_get, db_upsert};
pub use http::{http_get_async, http_post_async, send_discord_webhook};
pub use lua::{LuaPluginInstance, load_scripts_from_dir, start_hot_reload_watcher};
pub use pack_server::{pack_add_file, pack_build_and_serve, pack_clear};
pub use manager::{
    ChatDispatchResult, PluginInfo, PluginManager, active_event_context, add_group_parent, add_player_group, cached_plugin_count,
    chunk_gen_set_block,
    cached_plugin_infos, cached_plugin_names, check_ops_json, check_ops_json_by_name,
    create_group, delete_group, filter_inbound_packet, filter_outbound_packet, find_player_by_name,
    find_player_name_by_uuid, get_all_groups, get_all_player_names, get_block,
    get_block_container_size, get_block_container_slot, get_chat_format,
    get_group_permissions, get_group_prefix, get_group_suffix, get_group_weight,
    get_known_permissions, get_online_player_names, get_player_entity_id, get_player_groups,
    get_player_held_item, get_player_permissions, get_player_prefix, get_player_suffix,
    get_plugin_event_priority, global_manager, has_permission, is_player_op,
    is_player_sneaking, list_worlds, load_permissions, load_plugin, load_plugin_file,
    load_schematic, mark_commands_changed, match_custom_recipe,
    on_block_break, on_block_burn, on_block_damage, on_block_explode, on_block_from_to,
    on_brew, on_explosion_prime, on_furnace_burn, on_vehicle_damage, on_vehicle_destroy,
    on_entity_combust, on_entity_combust_by_entity, on_entity_regain_health,
    on_entity_teleport, on_entity_change_block, on_player_harvest_block, on_structure_grow, on_player_resource_pack_status,
    on_block_fade, on_block_form, on_block_grow, on_block_ignite, on_block_piston_move, on_block_place, on_block_redstone, on_block_spread,
    on_broadcast_message, on_chunk_generate, on_chunk_load, on_chunk_unload, on_console_command,
    on_craft_item, on_creature_spawn, on_enchant_item, on_entity_attack, on_entity_damage,
    on_entity_damage_by_block, on_entity_damage_by_entity, on_entity_death, on_entity_explode,
    on_entity_potion_effect, on_entity_shoot_bow, on_entity_spawn, on_entity_target,
    on_food_level_change, on_furnace_smelt, on_inventory_click, on_inventory_close,
    on_inventory_drag, on_inventory_open, on_item_despawn, on_item_spawn, on_lightning_strike, on_mob_ai_tick,
    on_player_advancement_done, on_player_animation, on_player_bed_enter, on_player_bed_leave,
    on_player_chat, on_player_command, on_player_death, on_player_drop_item,
    on_player_bucket_empty, on_player_bucket_fill, on_player_exp_change,
    on_player_game_mode_change, on_player_interact,
    on_player_shear_entity,
    on_player_interact_entity, on_player_item_consume, on_player_item_held, on_player_join,
    on_player_kick, on_player_level_change, on_player_login, on_player_move, on_player_pickup_item, on_player_portal,
    on_player_quit, on_player_respawn, on_player_swap_hand_items, on_player_teleport,
    on_player_toggle_flight, on_player_toggle_sneak, on_player_toggle_sprint, on_plugin_message,
    on_portal_create, on_prepare_item_craft, on_projectile_hit, on_projectile_launch,
    on_server_init, on_server_list_ping, on_server_shutdown, on_sign_change, on_thunder_change,
    on_tick, on_time_skip, on_vehicle_enter, on_vehicle_exit, on_vehicle_move, on_weather_change,
    on_world_load, on_world_save, on_world_unload, paste_schematic, permission_manager, cancel_task,
    recipe_registry, register_player_entity_id, register_plugin_command,
    register_custom_block, register_custom_entity, register_custom_item,
    resolve_custom_block, resolve_custom_entity, resolve_custom_item,
    register_custom_block_def, resolve_custom_block_def, resolve_custom_entity_def,
    set_custom_block_hardness, set_custom_block_drops, set_custom_block_pos,
    clear_custom_block_pos, custom_block_at, custom_block_hardness_at,
    custom_block_drops_at, set_custom_entity_health,
    set_world_root, load_offline_player_data,
    set_player_inventory_snapshot, get_player_inventory,
    set_player_menu_contents, clear_player_menu_contents, get_player_menu_contents,
    set_player_extra_inventory, get_player_extra_inventory, PlayerExtraInventory,
    set_player_cursor_snapshot, get_player_cursor, set_player_attributes_snapshot,
    set_entity_attributes_snapshot, get_player_attribute, get_entity_attribute,
    InventoryClickResult, InventoryDragResult,
    begin_block_entity_snapshot, set_block_entity_snapshot, get_block_entity_nbt,
    list_block_entities,
    write_offline_player_data, begin_entity_snapshot, push_entity_snapshot,
    set_death_keep,
    record_player_history, find_known_uuid_by_name, get_known_names, get_known_ips,
    get_known_uuids_by_ip, get_known_uuids_by_name,
    read_server_file, write_server_file,
    sqlite_query,
    api_call, api_op_names,
    on_raw_event,
    get_entity_snapshot, list_entity_snapshots, register_custom_entity_instance,
    on_custom_block_tick,
    on_custom_entity_tick,
    pdc_set, pdc_get, pdc_delete, pdc_keys,
    create_custom_inventory, remove_custom_inventory, set_custom_inventory_slot,
    get_custom_inventory_slot, open_custom_inventory, set_custom_inventory_interactive,
    economy_balance, economy_set_balance, economy_deposit, economy_withdraw,
    schedule_async_later,
    register_shaped_recipe, register_shapeless_recipe, register_world, registered_command_names,
    registered_command_names_for, reload_all, reload_permissions, remove_group_parent,
    remove_player_group, save_permissions, save_plugin_file, save_schematic_file, schedule_later,
    schedule_timer, set_block_cache, set_block_container_cache, world_manager,
    set_chat_format, set_group_permission, set_group_prefix, set_group_suffix, set_group_weight,
    set_permission_hook, set_player_held_item, set_player_op, set_player_op_transient,
    set_player_prefix, set_player_sneaking, set_player_suffix, set_plugin_event_priority,
    set_user_permission, shared_delete, shared_get_bool, shared_get_f64, shared_get_i64,
    shared_get_str, shared_set_bool, shared_set_f64, shared_set_i64, shared_set_str,
    shared_store, store_schematic, tab_complete,
    set_packet_data_override,
    get_player_position, get_player_health, set_player_state,
    take_commands_changed, unload_plugin,
    unregister_plugin_commands, unset_group_permission, unset_user_permission,
};
pub use placeholder::{PlaceholderManager, global_placeholders, register_expansion, set_placeholders};
pub use net::{
    tcp_accept, tcp_close, tcp_connect, tcp_listen, tcp_listener_close, tcp_recv, tcp_send,
};
pub use proxy::{
    BUNGEE_CHANNEL_LEGACY, BUNGEE_CHANNEL_MODERN, VELOCITY_CHANNEL, connect_to_server,
    send_bungeecord_message, send_velocity_message,
};
pub use storage::{storage_delete, storage_get, storage_keys, storage_set};
pub use virtual_queue::*;
pub use voice::{VoicePosition, VoiceServer};
