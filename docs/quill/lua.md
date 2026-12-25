# Lua plugins

Lua scripts live in `scripts/` as a single `.lua` file or a directory with `init.lua` or
`main.lua`, load at startup and reload with `/plugin reload`. Scripts have no manifest and are
trusted with every capability.

## Lifecycle

The host calls global functions by name: `on_enable`, `on_disable`, `on_tick(tick)`, the typed
`on_<event>` handlers, `on_event(name, payload)` for raw events, and any global named by a
`schedule_*` callback.

## Commands and placeholders

```lua
quill.register_command("warp", {
    description = "Warp to a location",
    usage = "/warp <name>",
    permission = "myplugin.warp",
    permission_message = "You cannot warp",
    aliases = {"w", "go"},
    args = {"string"},
    execute = function(sender, args, typed)
        return "Warped to " .. (args[1] or "spawn")
    end,
    tab_complete = function(sender, args)
        return {"spawn", "shop"}
    end,
})
```

`sender` is a table: `uuid` (string), `name`, `is_player`, `is_console`. `args` is a 1-based
array of raw strings and the third argument is a 1-based array of parsed typed values. `execute` may
return a string (reply), a boolean, or nothing. `aliases` is an optional array of alternative
command names. `args` lists typed arguments (`"string"`, `"int"`, `"float"`, `"bool"`,
`"player"`, `"entity"`, `"pos"`); a command without it gets raw strings only. See
[types.md](types.md#command-arguments). WASM commands register aliases with
`quill_register_command_alias(command, alias)` and typed arguments with
`quill_register_command_args(command, "player,pos")` or manifest `command_args`.

```lua
quill.register_placeholder("myplugin", function(player, params)
    return "value for " .. params
end)
```

The placeholder handler gets `player` (`nil` or `{uuid, name}`) and `params`, and returns a
string.

## Actions and ops

```lua
quill.action({ SendActionBar = { player_uuid = player_uuid, message = "hello" } })
local ok, position = quill.call("get_player_position", { uuid = player_uuid })
local names = quill.list_ops()
```

`quill.action` takes the serde JSON shape described in [actions.md](actions.md): one variant
key and its field table. A target may be a decimal UUID string, a hex UUID, a player name or
`{ uuid = "...", name = "..." }`.

Every action queued while a Lua callback runs is attributed to the script, whether it came
from `quill.action` or a typed helper, so the capability gate applies to both.

Inventory handlers receive the cursor and clicked item as item tables. `on_inventory_click(uuid,
container_id, slot, button, click_type, cursor, current_item)` may return a boolean (cancel) or a
table `{ cancelled = true, cursor = item_or_nil, current_item = item_or_nil }`; replacing either
item skips the vanilla click. `on_inventory_drag(uuid, container_id, slots, cursor)` works the same
way with `cursor` only. WASM reads and writes `cursor` / `current_item` through the event context
keys of those names (JSON item strings).

## The `quill` library

Generated from `crates/quill-runtime/src/lua/instance.rs`. Signatures show the Lua arguments
and the mapped types; `nil` in a type means the argument is optional. A return of `nil` means
the call queues work or has no result.

| Function | Arguments | Returns |
| --- | --- | --- |
| `quill.register_command` | `cmd_name`: string, `handler`: any | `nil` |
| `quill.broadcast_chat` | `msg`: string | `nil` |
| `quill.send_message` | `target`: any, `msg`: string | `nil` |
| `quill.send_title` | `target`: any, `title`: string, `subtitle`: string or `nil` | `nil` |
| `quill.send_action_bar` | `target`: any, `msg`: string | `nil` |
| `quill.teleport` | `target`: any, `x`: number, `y`: number, `z`: number | `nil` |
| `quill.set_block` | `x`: integer, `y`: integer, `z`: integer, `state_id`: integer | `nil` |
| `quill.fake_block` | `target_val`: any or `nil`, `x`: integer, `y`: integer, `z`: integer, `state_id`: integer | `nil` |
| `quill.connect_server` | `target`: any, `server`: string | `nil` |
| `quill.storage_set` | `k`: string, `v`: string | `nil` |
| `quill.storage_get` | `k`: string | string or `nil` |
| `quill.has_permission` | `target`: any, `node`: string | boolean |
| `quill.set_permission` | `target`: any, `node`: string, `val_opt`: boolean or `nil` | `nil` |
| `quill.unset_permission` | `target`: any, `node`: string | `nil` |
| `quill.is_op` | `target`: any | boolean |
| `quill.set_op` | `target`: any, `op`: boolean | `nil` |
| `quill.get_player_prefix` | `target`: any | string or `nil` |
| `quill.set_player_prefix` | `target`: any, `prefix`: string or `nil` | `nil` |
| `quill.get_player_suffix` | `target`: any | string or `nil` |
| `quill.set_player_suffix` | `target`: any, `suffix`: string or `nil` | `nil` |
| `quill.get_player_groups` | `target`: any | array of group names |
| `quill.get_players` | — | array of names |
| `quill.get_online_players` | — | array of names |
| `quill.get_known_permissions` | — | array of permission nodes |
| `quill.get_player_permissions` | `target`: any | array of permission nodes |
| `quill.get_group_permissions` | `group`: string | array of permission nodes |
| `quill.add_player_group` | `target`: any, `group`: string | `nil` |
| `quill.remove_player_group` | `target`: any, `group`: string | `nil` |
| `quill.create_group` | `name`: string, `weight`: integer or `nil` | `nil` |
| `quill.delete_group` | `name`: string | `nil` |
| `quill.get_groups` | — | array of group names |
| `quill.set_group_permission` | `group`: string, `node`: string, `val_opt`: boolean or `nil` | `nil` |
| `quill.unset_group_permission` | `group`: string, `node`: string | `nil` |
| `quill.get_group_prefix` | `group`: string | string or `nil` |
| `quill.set_group_prefix` | `group`: string, `prefix`: string or `nil` | `nil` |
| `quill.get_group_suffix` | `group`: string | string or `nil` |
| `quill.set_group_suffix` | `group`: string, `suffix`: string or `nil` | `nil` |
| `quill.get_group_weight` | `group`: string | integer |
| `quill.set_group_weight` | `group`: string, `weight`: integer | `nil` |
| `quill.add_group_parent` | `group`: string, `parent`: string | `nil` |
| `quill.remove_group_parent` | `group`: string, `parent`: string | `nil` |
| `quill.save_permissions` | — | `nil` |
| `quill.load_permissions` | — | `nil` |
| `quill.set_chat_format` | `fmt`: string | `nil` |
| `quill.get_chat_format` | — | string |
| `quill.set_permission_handler` | `handler`: function or `nil` | `nil` |
| `quill.set_placeholders` | `arg1`: any, `arg2`: any or `nil` | `nil` |
| `quill.register_placeholder` | `identifier`: string, `handler`: function | `nil` |
| `quill.shared_set` | `key`: string, `val`: any | `nil` |
| `quill.shared_get` | `key`: string | string, integer, number, boolean or `nil` |
| `quill.shared_delete` | `key`: string | `nil` |
| `quill.event_set` | `key`: string, `val`: any | `nil` |
| `quill.event_get` | `key`: string | value or `nil` |
| `quill.spawn_entity` | `kind`: string, `x`: number, `y`: number, `z`: number | `nil` |
| `quill.drop_item` | `x`: number, `y`: number, `z`: number, `item_id`: integer, `count`: integer | `nil` |
| `quill.summon_entity` | `kind`: string, `x`: number, `y`: number, `z`: number, `nbt`: string or `nil` | `nil` |
| `quill.mob_navigate` | `entity_id`: integer, `x`: number, `y`: number, `z`: number, `reach`: integer or `nil`, `speed`: number or `nil` | `nil` |
| `quill.mob_follow` | `entity_id`: integer, `target`: integer, `speed`: number or `nil` | `nil` |
| `quill.mob_stop` | `entity_id`: integer | `nil` |
| `quill.mob_look_at` | `entity_id`: integer, `x`: number, `y`: number, `z`: number | `nil` |
| `quill.mob_attack` | `entity_id`: integer, `target`: integer | `nil` |
| `quill.set_entity_rotation` | `entity_id`: integer, `yaw`: number, `pitch`: number | `nil` |
| `quill.merge_entity_nbt` | `entity_id`: integer, `nbt`: string | `nil` |
| `quill.set_death_keep` | `uuid_str`: string, `keep_inventory`: boolean, `keep_level`: boolean or `nil` | `nil` |
| `quill.set_player_inventory_slot` | `uuid_str`: string, `slot`: integer, `item_id`: integer, `count`: integer or `nil` | `nil` |
| `quill.get_player_inventory` | `uuid_str`: string | array of stacks or `nil` |
| `quill.damage_entity` | `entity_id`: integer, `amount`: number | `nil` |
| `quill.add_potion_effect` | `uuid_str`: string, `effect`: string, `duration`: integer, `amplifier`: integer | `nil` |
| `quill.clear_potion_effects` | `uuid_str`: string | `nil` |
| `quill.give_experience` | `uuid_str`: string, `amount`: integer | `nil` |
| `quill.set_food_level` | `uuid_str`: string, `food_level`: integer | `nil` |
| `quill.broadcast` | `message`: string | `nil` |
| `quill.run_command` | `command`: string | `nil` |
| `quill.schedule_later` | `callback`: string, `delay_ticks`: integer | `nil` |
| `quill.schedule_timer` | `callback`: string, `delay_ticks`: integer, `period_ticks`: integer | `nil` |
| `quill.cancel_task` | `task_id`: integer | `nil` |
| `quill.spawn_item_display` | `entity_id`: integer, `item_id`: integer, `custom_model_data`: integer, `x`: number, `y`: number, `z`: number | `nil` |
| `quill.update_display_transform` | `entity_id`: integer, `tx`: number, `ty`: number, `tz`: number, `sx`: number, `sy`: number, `sz`: number, `qx`: number, `qy`: number, `qz`: number, `qw`: number, `interp_ticks`: integer | `nil` |
| `quill.set_entity_equipment` | `entity_id`: integer, `slot`: integer, `item_id`: integer, `custom_model_data`: integer | `nil` |
| `quill.set_entity_invisible` | `entity_id`: integer, `invisible`: boolean | `nil` |
| `quill.get_block` | `x`: integer, `y`: integer, `z`: integer | integer block state id |
| `quill.get_held_item` | `uuid_str`: string | held item stack or `nil` |
| `quill.register_shapeless_recipe` | `id`: string, `result_id`: integer, `count`: integer, `cmd`: integer, `name`: string or `nil`, `ingredients`: array of integers | `nil` |
| `quill.register_shaped_recipe` | `id`: string, `result_id`: integer, `count`: integer, `cmd`: integer, `name`: string or `nil`, `pattern`: array of strings, `key`: table | `nil` |
| `quill.fill_cuboid` | `min_x`: integer, `min_y`: integer, `min_z`: integer, `max_x`: integer, `max_y`: integer, `max_z`: integer, `state_id`: integer | `nil` |
| `quill.set_sign_lines` | `x`: integer, `y`: integer, `z`: integer, `l0`: string, `l1`: string, `l2`: string, `l3`: string | `nil` |
| `quill.chunk_set_block` | `x`: integer, `y`: integer, `z`: integer, `state_id`: integer | `nil` |
| `quill.pack_add_file` | `path`: string, `data`: string | `nil` |
| `quill.pack_serve` | — | `nil` |
| `quill.get_block_container_size` | `x`: integer, `y`: integer, `z`: integer | integer |
| `quill.get_block_container_slot` | `x`: integer, `y`: integer, `z`: integer, `slot`: integer | two values: `item_id`, `count` |
| `quill.set_block_container_slot` | `x`: integer, `y`: integer, `z`: integer, `slot`: integer, `item_id`: integer, `count`: integer | `nil` |
| `quill.register_world` | `name`: string, `dim_type`: string, `seed`: integer, `generator`: string or `nil` | `nil` |
| `quill.register_custom_item` | `name`: string, `base_item`: string, `custom_model_data`: integer or `nil`, `custom_name`: string or `nil` | `nil` |
| `quill.set_packet_data` | `data`: string | `nil` |
| `quill.get_player_position` | `uuid_str`: string | table `{x, y, z, yaw, pitch}` or `nil` |
| `quill.get_player_health` | `uuid_str`: string | table `{health, food}` or `nil` |
| `quill.get_offline_player_data` | `uuid_str`: string | value or `nil` |
| `quill.write_offline_player_data` | `uuid_str`: string, `snbt`: string | `nil` |
| `quill.find_known_uuid_by_name` | `name`: string | UUID string or `nil` |
| `quill.get_known_names` | `uuid_str`: string | array of strings |
| `quill.get_known_ips` | `uuid_str`: string | array of strings |
| `quill.get_known_uuids_by_ip` | `ip`: string | array of strings |
| `quill.get_known_uuids_by_name` | `name`: string | array of strings |
| `quill.read_server_file` | `path`: string | string or `nil` |
| `quill.write_server_file` | `path`: string, `data`: string | `nil` |
| `quill.sqlite_query` | `db`: string, `sql`: string | two values: `ok` (boolean), rows or error string |
| `quill.tcp_connect` | `host`: string, `port`: integer, `timeout_ms`: integer or `nil` | connection id string; raises on failure |
| `quill.tcp_send` | `id`: integer, `data`: string | integer bytes written; raises on failure |
| `quill.tcp_recv` | `id`: integer, `max_len`: integer or `nil`, `timeout_ms`: integer or `nil` | two values: `ok` (boolean), data or error string |
| `quill.tcp_close` | `id`: integer | boolean |
| `quill.tcp_listen` | `host`: string, `port`: integer | listener id string; raises on failure |
| `quill.tcp_accept` | `id`: integer, `timeout_ms`: integer or `nil` | connection id string; raises on failure |
| `quill.remove_entity` | `entity_id`: integer | `nil` |
| `quill.set_block_entity_nbt` | `x`: integer, `y`: integer, `z`: integer, `nbt`: string | `nil` |
| `quill.call` | `op`: string, `args`: any or `nil` | two values: `ok` (boolean), result or error string |
| `quill.action` | `value`: any | two values: `ok` (boolean), `nil` or error string |
| `quill.list_ops` | — | table `{ops, actions}` |
| `quill.get_entities` | — | array of entity tables |
| `quill.get_entity` | `id`: integer | table `{id, kind, x, y, z, health}` or `nil` |
| `quill.register_custom_block` | `name`: string, `state_id`: integer | `nil` |
| `quill.register_custom_entity` | `name`: string, `base_entity`: string | `nil` |
| `quill.pdc_set` | `scope`: string, `key`: string, `value`: any | `nil` |
| `quill.pdc_get` | `scope`: string, `key`: string | value or `nil` |
| `quill.pdc_delete` | `scope`: string, `key`: string | `nil` |
| `quill.pdc_keys` | `scope`: string | array of keys |
| `quill.create_custom_inventory` | `id`: integer, `size`: integer, `title`: string | `nil` |
| `quill.remove_custom_inventory` | `id`: integer | `nil` |
| `quill.set_custom_inventory_interactive` | `id`: integer, `interactive`: boolean | `nil` |
| `quill.set_custom_inventory_slot` | `id`: integer, `slot`: integer, `item_id`: integer, `count`: integer, `custom_name`: string or `nil`, `custom_model_data`: integer or `nil` | `nil` |
| `quill.get_custom_inventory_slot` | `id`: integer, `slot`: integer | stack or `nil` |
| `quill.open_custom_inventory` | `uuid_str`: string, `id`: integer, `menu_type`: integer or `nil` | `nil` |
| `quill.economy_balance` | `uuid_str`: string | number |
| `quill.economy_set_balance` | `uuid_str`: string, `amount`: number | `nil` |
| `quill.economy_deposit` | `uuid_str`: string, `amount`: number | number (new balance) |
| `quill.economy_withdraw` | `uuid_str`: string, `amount`: number | number (new balance) or `nil` |
| `quill.schedule_async_later` | `callback`: string, `delay_ms`: integer | `nil` |
| `quill.set_custom_block` | `x`: integer, `y`: integer, `z`: integer, `name`: string | `nil` |
| `quill.set_custom_block_hardness` | `name`: string, `hardness`: number | `nil` |
| `quill.set_custom_block_drops` | `name`: string, `item_name`: string, `count`: integer or `nil` | `nil` |
| `quill.set_custom_entity_health` | `name`: string, `health`: number | `nil` |
| `quill.list_worlds` | — | array of world names |
| `quill.teleport_player_world` | `uuid_str`: string, `world`: string, `x`: number, `y`: number, `z`: number, `yaw`: number or `nil`, `pitch`: number or `nil` | `nil` |
| `quill.spawn_virtual_player` | `target_uuid`: string or `nil`, `entity_id`: integer, `npc_uuid`: string, `name`: string, `x`: number, `y`: number, `z`: number, `yaw`: number or `nil`, `pitch`: number or `nil` | `nil` |
| `quill.save_file` | `filename`: string, `data`: string | `nil` |
| `quill.load_file` | `filename`: string | string or `nil` |
| `quill.save_schematic` | `name`: string, `min_x`: integer, `min_y`: integer, `min_z`: integer, `max_x`: integer, `max_y`: integer, `max_z`: integer | `nil` |
| `quill.load_schematic` | `name`: string, `path`: string | `nil` |
| `quill.paste_schematic` | `name`: string, `x`: integer, `y`: integer, `z`: integer, `ignore_air`: boolean or `nil` | `nil` |
| `quill.set_event_priority` | `event_name`: string, `prio`: string | `nil` |
| `quill.set_gamemode` | `uuid_str`: string, `mode`: integer | `nil` |
| `quill.set_flying` | `uuid_str`: string, `flying`: boolean | `nil` |
| `quill.send_resource_pack` | `uuid_str`: string, `url`: string, `hash`: string, `required`: boolean or `nil`, `prompt`: string or `nil` | `nil` |
| `quill.open_inventory` | `uuid_str`: string, `container_id`: integer, `menu_type`: integer, `title`: string | `nil` |
| `quill.set_container_slot` | `uuid_str`: string, `container_id`: integer, `slot`: integer, `item_id`: integer, `count`: integer | `nil` |
| `quill.give_item` | `uuid_str`: string, `item_id`: integer, `count`: integer, `custom_name`: string or `nil`, `custom_model_data`: integer or `nil` | `nil` |
| `quill.give_item_named` | `uuid_str`: string, `item_name`: string, `count`: integer | `nil` |
| `quill.give_item_with_data` | `uuid_str`: string, `item_id`: integer, `count`: integer, `custom_name`: string or `nil`, `custom_model_data`: integer or `nil`, `data`: any or `nil` | `nil` |
| `quill.show_boss_bar` | `target`: string or `nil`, `bar_id`: string, `title`: string, `progress`: number, `color`: integer, `overlay`: integer | `nil` |
| `quill.update_boss_bar` | `target`: string or `nil`, `bar_id`: string, `progress`: number | `nil` |
| `quill.remove_boss_bar` | `target`: string or `nil`, `bar_id`: string | `nil` |
| `quill.set_scoreboard_objective` | `target`: string or `nil`, `name`: string, `title`: string, `slot`: integer | `nil` |
| `quill.set_scoreboard_score` | `target`: string or `nil`, `objective`: string, `owner`: string, `score`: integer | `nil` |
| `quill.reset_scoreboard_score` | `target`: string or `nil`, `objective`: string or `nil`, `owner`: string | `nil` |
| `quill.set_scoreboard_team` | `target`: string or `nil`, `name`: string, `prefix`: string or `nil`, `suffix`: string or `nil`, `color`: integer or `nil`, `players`: array of strings | `nil` |
| `quill.draw_map` | `target`: string or `nil`, `map_id`: integer, `start_x`: integer, `start_y`: integer, `width`: integer, `height`: integer, `colors`: string | `nil` |
| `quill.send_toast` | `target`: string or `nil`, `title`: string, `description`: string, `icon_item_id`: integer, `frame`: integer | `nil` |
| `quill.play_sound` | `target`: string or `nil`, `sound`: string, `category`: integer, `x`: number, `y`: number, `z`: number, `volume`: number, `pitch`: number | `nil` |
| `quill.spawn_particle` | `target`: string or `nil`, `particle_id`: integer, `x`: number, `y`: number, `z`: number, `ox`: number, `oy`: number, `oz`: number, `count`: integer, `speed`: number | `nil` |
| `quill.create_explosion` | `x`: number, `y`: number, `z`: number, `power`: number, `fire`: boolean | `nil` |
| `quill.set_weather` | `raining`: boolean, `thundering`: boolean or `nil` | `nil` |
| `quill.set_time` | `time`: integer | `nil` |
| `quill.kick_player` | `uuid_str`: string, `reason`: string | `nil` |
| `quill.set_player_health` | `uuid_str`: string, `health`: number, `food`: integer, `saturation`: number | `nil` |
| `quill.set_player_velocity` | `uuid_str`: string, `vx`: number, `vy`: number, `vz`: number | `nil` |
| `quill.send_plugin_message` | `uuid_str`: string, `channel`: string, `data`: string | `nil` |
| `quill.spawn_text_display` | `target`: string or `nil`, `entity_id`: integer, `uuid`: string, `x`: number, `y`: number, `z`: number, `translation_y`: number, `billboard`: integer, `text`: string, `opacity`: integer, `see_through`: boolean, `shadow`: boolean, `background`: integer | `nil` |
| `quill.update_text_display` | `target`: string or `nil`, `entity_id`: integer, `translation_y`: number or `nil`, `text`: string or `nil`, `opacity`: integer or `nil`, `see_through`: boolean or `nil`, `shadow`: boolean or `nil`, `background`: integer or `nil` | `nil` |
| `quill.destroy_virtual_entity` | `target`: string or `nil`, `entity_ids`: array of integers | `nil` |
| `quill.teleport_virtual_entity` | `target`: string or `nil`, `entity_id`: integer, `x`: number, `y`: number, `z`: number, `yaw`: number, `pitch`: number | `nil` |
| `quill.db_upsert` | `table`: string, `key`: string, `value`: string | `nil` |
| `quill.db_get` | `table`: string, `key`: string | string or `nil` |
| `quill.db_delete` | `table`: string, `key`: string | `nil` |
| `quill.db_select_all` | `table`: string | table keyed by key |
| `quill.db_execute_sql` | `sql`: string | value |

## Lua event parameters

Typed handlers are global functions `on_<event>`. Arguments mirror the WASM event table in
[events.md](events.md): UUIDs arrive as decimal strings, positions as plain numbers. A
handler that can cancel returns `true`; the host also treats a truthy return as a cancel.

| Global | Arguments | Return |
| --- | --- | --- |
| `on_enable` | — | nil |
| `on_disable` | — | nil |
| `on_server_tick` | tick as i64 | nil |
| `on_block_break` | player_uuid, pos_x, pos_y, pos_z, block_state_id | boolean: `true` cancels |
| `on_block_place` | player_uuid, pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_player_chat` | player_uuid, player_name, msg | boolean: `true` cancels |
| `on_player_command` | player_uuid, command | boolean: `true` cancels |
| `on_player_join` | player_uuid, player_name | nil |
| `on_player_quit` | player_uuid, player_name | nil |
| `on_player_interact` | event table | boolean: `true` cancels |
| `on_player_bucket_empty` | player_uuid, pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_player_bucket_fill` | player_uuid, pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_player_shear_entity` | player_uuid, entity_id, off_hand | boolean: `true` cancels |
| `on_player_death` | player_uuid, player_name | nil |
| `on_player_respawn` | player_uuid, player_name | nil |
| `on_player_teleport` | player_uuid, player_name, to_x, to_y, to_z | boolean: `true` cancels |
| `on_entity_damage` | target_entity_id, damage | boolean: `true` cancels |
| `on_server_shutdown` | — | nil |
| `on_world_save` | world | nil |
| `on_chunk_load` | world, chunk_x, chunk_z, is_new_chunk | nil |
| `on_chunk_unload` | world, chunk_x, chunk_z | boolean: `true` cancels |
| `on_entity_spawn` | entity_id, entity_type, world, location_x, location_y, location_z | boolean: `true` cancels |
| `on_entity_death` | entity_id, dropped_exp | nil |
| `on_entity_explode` | entity_id, world, location_x, location_y, location_z, radius | boolean: `true` cancels |
| `on_projectile_launch` | entity_id, shooter_entity_id.unwrap_or(-1) | boolean: `true` cancels |
| `on_projectile_hit` | entity_id, hit_entity_id.unwrap_or(-1) | boolean: `true` cancels |
| `on_sign_change` | player_uuid, pos_x, pos_y, pos_z, is_front | boolean: `true` cancels |
| `on_craft_item` | player_uuid, recipe_id.as_deref().unwrap_or(""), result.item_id, result.count | boolean: `true` cancels |
| `on_furnace_smelt` | pos_x, pos_y, pos_z, source.item_id, result.item_id | boolean: `true` cancels |
| `on_block_redstone` | pos_x, pos_y, pos_z, old_current, new_current | nil |
| `on_block_piston_extend` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_piston_retract` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_food_level_change` | player_uuid, food_level | boolean: `true` cancels |
| `on_player_exp_change` | player_uuid, amount | `i32` |
| `on_entity_potion_effect` | entity_id, effect_id, duration_ticks, amplifier | boolean: `true` cancels |
| `on_player_advancement_done` | player_uuid, advancement_id | nil |
| `on_player_portal` | player_uuid, from_dimension, to_dimension, cause | boolean: `true` cancels |
| `on_weather_change` | world, to_weather_state | boolean: `true` cancels |
| `on_thunder_change` | world, to_thunder_state | boolean: `true` cancels |
| `on_lightning_strike` | world, pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_burn` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_ignite` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_grow` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_damage` | player_uuid, pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_player_animation` | player_uuid | boolean: `true` cancels |
| `on_player_bed_enter` | player_uuid, bed_x, bed_y, bed_z | boolean: `true` cancels |
| `on_player_bed_leave` | player_uuid, bed_x, bed_y, bed_z | nil |
| `on_player_interact_entity` | player_uuid, target_entity_id, hand | boolean: `true` cancels |
| `on_player_kick` | player_uuid, reason | boolean: `true` cancels |
| `on_creature_spawn` | entity_id, entity_type, location_x, location_y, location_z | boolean: `true` cancels |
| `on_item_spawn` | entity_id, item.item_id, item.count, location_x, location_y, location_z | boolean: `true` cancels |
| `on_entity_target` | entity_id, target_entity_id.unwrap_or(-1) | boolean: `true` cancels |
| `on_entity_shoot_bow` | entity_id, projectile_entity_id, force | boolean: `true` cancels |
| `on_vehicle_enter` | vehicle_entity_id, entered_entity_id | boolean: `true` cancels |
| `on_vehicle_exit` | vehicle_entity_id, exited_entity_id | boolean: `true` cancels |
| `on_vehicle_move` | vehicle_entity_id, to_x, to_y, to_z | nil |
| `on_enchant_item` | player_uuid, item.item_id, exp_level_cost | boolean: `true` cancels |
| `on_inventory_open` | player_uuid, container_id | boolean: `true` cancels |
| `on_portal_create` | world | boolean: `true` cancels |
| `on_broadcast_message` | message | boolean: `true` cancels |
| `on_server_list_ping` | motd, online_players, max_players | string: replaces the value |
| `on_world_unload` | world | boolean: `true` cancels |
| `on_server_init` | — | nil |
| `on_world_load` | world | nil |
| `on_player_login` | player_uuid, player_name, address | boolean: `true` cancels |
| `on_player_move` | player_uuid, from_x, from_y, from_z, to_x, to_y, to_z | boolean: `true` cancels |
| `on_player_drop_item` | player_uuid, item.item_id, item.count | boolean: `true` cancels |
| `on_player_pickup_item` | player_uuid, item.item_id, item.count, remaining | boolean: `true` cancels |
| `on_player_item_consume` | player_uuid, item.item_id, item.count | boolean: `true` cancels |
| `on_player_game_mode_change` | player_uuid, new_game_mode as i32 | boolean: `true` cancels |
| `on_player_item_held` | player_uuid, previous_slot, new_slot | boolean: `true` cancels |
| `on_player_swap_hand_items` | player_uuid | boolean: `true` cancels |
| `on_player_toggle_flight` | player_uuid, is_flying | boolean: `true` cancels |
| `on_player_toggle_sneak` | player_uuid, is_sneaking | boolean: `true` cancels |
| `on_player_toggle_sprint` | player_uuid, is_sprinting | boolean: `true` cancels |
| `on_inventory_click` | player_uuid, container_id, slot, button, click_type, cursor, current_item | `mlua::Value` |
| `on_inventory_close` | player_uuid, container_id | nil |
| `on_inventory_drag` | player_uuid, container_id, slots, cursor | `mlua::Value` |
| `on_block_spread` | from_x, from_y, from_z, to_x, to_y, to_z, kind | boolean: `true` cancels |
| `on_player_harvest_block` | player_uuid, pos_x, pos_y, pos_z, block_state_id, item | boolean: `true` cancels |
| `on_entity_change_block` | entity_id, player, pos_x, pos_y, pos_z, from_block, to_block | boolean: `true` cancels |
| `on_entity_regain_health` | entity_id, amount | boolean: `true` cancels |
| `on_plugin_message` | player_uuid, channel, data | boolean: `true` cancels |
| `on_packet_send` | player_uuid, packet_id, data | boolean: `true` cancels |
| `on_packet_receive` | player_uuid, packet_id, data | boolean: `true` cancels |
| `on_block_explode` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_from_to` | from_x, from_y, from_z, to_x, to_y, to_z | boolean: `true` cancels |
| `on_entity_damage_by_entity` | target_entity_id, damager_entity_id, damage | boolean: `true` cancels |
| `on_entity_damage_by_block` | target_entity_id, damage | boolean: `true` cancels |
| `on_prepare_item_craft` | player_uuid, item_id, count | nil |
| `on_server_command` | sender, command | boolean: `true` cancels |
| `on_block_fade` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_block_form` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_time_skip` | world, skip_amount | boolean: `true` cancels |
| `on_player_level_change` | player_uuid, old_level, new_level | nil |
| `on_item_despawn` | entity_id, location_x, location_y, location_z | boolean: `true` cancels |
| `on_brew` | pos_x, pos_y, pos_z | boolean: `true` cancels |
| `on_furnace_burn` | pos_x, pos_y, pos_z, fuel.item_id | boolean: `true` cancels |
| `on_explosion_prime` | radius | boolean: `true` cancels |
| `on_vehicle_damage` | damage | boolean: `true` cancels |
| `on_vehicle_destroy` | — | boolean: `true` cancels |
| `on_scheduled_task` | — | nil |
| `on_chunk_generate` | world_name, chunk_x, chunk_z | nil |
| `on_mob_ai_tick` | entity_id, kind, x, y, z | `(f64, f64, f64)` |
| `on_custom_block_tick` | name, world, pos_x, pos_y, pos_z | nil |
| `on_custom_entity_tick` | entity_id, name, pos_x, pos_y, pos_z, health | nil |
| `on_raw_event` | name, table | nil |
| `on_service_call` | service, table | nil |

`on_event(name, payload)` gets the raw event name and a decoded JSON table; it cannot cancel.

## Reloading

`/plugin reload` reloads every script and plugin. Scheduled callbacks are keyed by plugin name;
cancel them from `on_disable` when a reload would otherwise leave one running.
