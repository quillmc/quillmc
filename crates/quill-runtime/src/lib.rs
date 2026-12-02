//! Quill Plugin Runtime and Event Bus.
#![forbid(unsafe_code)]

pub mod builtin_commands;
pub mod database;
pub mod http;
pub mod lua;
pub mod manager;
pub mod placeholder;
pub mod proxy;
pub mod storage;
pub mod virtual_queue;
pub mod voice;
pub mod wasm;

pub use database::{db_delete, db_execute_sql, db_get, db_upsert};
pub use http::{http_get_async, http_post_async, send_discord_webhook};
pub use lua::{LuaPluginInstance, load_scripts_from_dir, start_hot_reload_watcher};
pub use manager::{
    ChatDispatchResult, PluginInfo, PluginManager, add_group_parent, add_player_group, cached_plugin_count,
    cached_plugin_infos, cached_plugin_names, check_ops_json, check_ops_json_by_name,
    create_group, delete_group, filter_inbound_packet, filter_outbound_packet, find_player_by_name,
    find_player_name_by_uuid, get_all_groups, get_all_player_names, get_chat_format,
    get_group_permissions, get_group_prefix, get_group_suffix, get_group_weight,
    get_known_permissions, get_online_player_names, get_player_groups, get_player_permissions,
    get_player_prefix, get_player_suffix, global_manager,
    get_player_entity_id, register_player_entity_id, is_player_sneaking, set_player_sneaking,
    has_permission, is_player_op, load_permissions, load_plugin, mark_commands_changed,
    on_block_break, on_block_place, on_console_command, on_entity_attack, on_inventory_click, on_inventory_close,
    on_player_chat, on_player_command, on_player_interact, on_player_join, on_player_login, on_player_move,
    on_player_quit, on_plugin_message, on_server_init, on_tick, permission_manager,
    register_plugin_command, registered_command_names, registered_command_names_for, reload_all,
    reload_permissions, remove_group_parent, remove_player_group, save_permissions,
    set_chat_format, set_group_permission, set_group_prefix, set_group_suffix, set_group_weight,
    set_permission_hook, set_player_op, set_player_op_transient, set_player_prefix,
    set_player_suffix, set_user_permission, tab_complete, take_commands_changed, unload_plugin,
    unregister_plugin_commands, unset_group_permission, unset_user_permission,
};
pub use placeholder::{PlaceholderManager, global_placeholders, register_expansion, set_placeholders};
pub use proxy::{
    BUNGEE_CHANNEL_LEGACY, BUNGEE_CHANNEL_MODERN, VELOCITY_CHANNEL, connect_to_server,
    send_bungeecord_message, send_velocity_message,
};
pub use storage::{storage_delete, storage_get, storage_keys, storage_set};
pub use virtual_queue::*;
pub use voice::{VoicePosition, VoiceServer};
