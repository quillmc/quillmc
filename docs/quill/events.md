# Events

## How events reach a plugin

The runtime calls a WASM export named `quill_on_<event>` if it exists, with the parameters below.
Context values the parameter list does not carry (chat text, packet payload, command arguments) are
read through the context imports described in [abi.md](abi.md#event-and-command-context).

- **UUID** is two `i64`s: high 64 bits then low 64 bits. Rebuild the `u128` as
  `(hi as u128) << 64 | (lo as u64 as u128)`.
- **Position** is `x, y, z` as `i32` for block positions and `f64` for entity positions.
- **Ids** are `i32`; counts, levels and block coordinates `i32`; health, speed and angles `f32`;
  tick counts `i64`.
- **Strings and structured data** are not passed as pointers; use `quill_get_event_name`,
  `quill_get_event_payload` (JSON), `quill_event_get_*` / `quill_event_set_*`, and the dedicated
  getters (`quill_get_chat_message`, `quill_get_arg`, ...).

## Return value

- Events whose table entry returns `i32`: a non-zero return cancels the event.
- Events whose table entry returns `()` have no return and cannot be cancelled.
- `quill_on_event` has no return; inspect `quill_get_event_name` and the payload instead.

## Raw events

`on_raw_event` calls `quill_on_event()` after setting the event name and a JSON payload. Lua gets the
same through the global `on_event(name, payload_table)`. See [lua.md](lua.md#lua-event-parameters) for
the Lua side.

## Chunk generation

During `quill_on_chunk_generate(chunk_x, chunk_z)` the plugin can write blocks into the chunk being
generated with `quill_chunk_set_block(x, y, z, state_id)` (`quill_guest::chunk_set_block` in Rust,
`quill.chunk_set_block` in Lua). Coordinates are local to the chunk (`x` and `z` in `0..16`, `y` in
`0..384`). Writes outside the generation callback are discarded when the next chunk starts.

## Table

| Export | Parameters (wasm) | Return |
| --- | --- | --- |
| `quill_on_block_break` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_block_burn` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_damage` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_block_explode` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_fade` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_form` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_from_to` | `(i32,i32,i32,i32,i32,i32)` | `i32` |
| `quill_on_block_grow` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_ignite` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_piston_extend` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_piston_retract` | `(i32,i32,i32)` | `i32` |
| `quill_on_block_place` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_block_redstone` | `(i32,i32,i32,i32,i32)` | `()` |
| `quill_on_block_spread` | `(i32,i32,i32,i32,i32,i32)` | `i32` |
| `quill_on_broadcast_message` | `()` | `i32` |
| `quill_on_check_permission` | `(i64,i64)` | `i32` |
| `quill_on_chunk_generate` | `(i32,i32)` | `()` |
| `quill_on_chunk_load` | `(i32,i32,i32)` | `()` |
| `quill_on_chunk_unload` | `(i32,i32)` | `i32` |
| `quill_on_command` | `(i64,i64)` | `i32` |
| `quill_on_craft_item` | `(i64,i64,i32,i32)` | `i32` |
| `quill_on_creature_spawn` | `(i32,f64,f64,f64)` | `i32` |
| `quill_on_custom_block_tick` | `(i32,i32,i32)` | `()` |
| `quill_on_custom_entity_tick` | `(i32,f64,f64,f64,f32)` | `()` |
| `quill_on_disable` | `()` | `()` |
| `quill_on_enable` | `()` | `()` |
| `quill_on_enchant_item` | `(i64,i64,i32,i32)` | `i32` |
| `quill_on_entity_change_block` | `(i32,i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_entity_damage` | `(i32,i64,i64,i32)` | `i32` |
| `quill_on_entity_damage_by_block` | `(i32,f32)` | `i32` |
| `quill_on_entity_damage_by_entity` | `(i32,i32,f32)` | `i32` |
| `quill_on_entity_death` | `(i32,i32)` | `()` |
| `quill_on_entity_explode` | `(i32,f64,f64,f64,f32)` | `i32` |
| `quill_on_entity_potion_effect` | `(i32,i32,i32,i32)` | `i32` |
| `quill_on_entity_regain_health` | `(i32,f32)` | `i32` |
| `quill_on_entity_shoot_bow` | `(i32,i32,f32)` | `i32` |
| `quill_on_entity_spawn` | `(i32,f64,f64,f64)` | `i32` |
| `quill_on_entity_target` | `(i32,i32)` | `i32` |
| `quill_on_event` | `()` | `()` |
| `quill_on_food_level_change` | `(i64,i64,i32)` | `i32` |
| `quill_on_furnace_smelt` | `(i32,i32,i32,i32,i32)` | `i32` |
| `quill_on_inventory_click` | `(i64,i64,i32,i32,i32,i32)` | `i32` |
| `quill_on_inventory_close` | `(i64,i64,i32)` | `()` |
| `quill_on_inventory_drag` | `(i64,i64,i32)` | `i32` |
| `quill_on_inventory_open` | `(i64,i64,i32)` | `i32` |
| `quill_on_item_despawn` | `(i32,f64,f64,f64)` | `i32` |
| `quill_on_item_spawn` | `(i32,i32,i32,f64,f64,f64)` | `i32` |
| `quill_on_lightning_strike` | `(i32,i32,i32)` | `i32` |
| `quill_on_mob_ai_tick` | `(i32,f64,f64,f64)` | `i32` |
| `quill_on_packet_receive` | `(i64,i64,i32)` | `i32` |
| `quill_on_packet_send` | `(i64,i64,i32)` | `i32` |
| `quill_on_placeholder_request` | `(i64,i64)` | `i32` |
| `quill_on_player_advancement_done` | `(i64,i64)` | `()` |
| `quill_on_player_animation` | `(i64,i64)` | `i32` |
| `quill_on_player_bed_enter` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_player_bed_leave` | `(i64,i64,i32,i32,i32)` | `()` |
| `quill_on_player_bucket_empty` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_player_bucket_fill` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_player_chat` | `(i64,i64)` | `i32` |
| `quill_on_player_command` | `(i64,i64)` | `i32` |
| `quill_on_player_death` | `(i64,i64)` | `()` |
| `quill_on_player_drop_item` | `(i64,i64)` | `i32` |
| `quill_on_player_exp_change` | `(i64,i64,i32)` | `i32` |
| `quill_on_player_game_mode_change` | `(i64,i64,i32)` | `i32` |
| `quill_on_player_harvest_block` | `(i64,i64,i32,i32,i32,i32)` | `i32` |
| `quill_on_player_interact` | `(i64,i64,i32,i32,i32,i32,i32)` | `i32` |
| `quill_on_player_interact_entity` | `(i64,i64,i32,i32)` | `i32` |
| `quill_on_player_item_consume` | `(i64,i64)` | `i32` |
| `quill_on_player_item_held` | `(i64,i64,i32,i32)` | `i32` |
| `quill_on_player_join` | `(i64,i64)` | `i32` |
| `quill_on_player_kick` | `(i64,i64)` | `i32` |
| `quill_on_player_level_change` | `(i64,i64,i32,i32)` | `()` |
| `quill_on_player_login` | `(i64,i64)` | `i32` |
| `quill_on_player_move` | `(i64,i64,i64,i64,i64,i64,i64,i64)` | `i32` |
| `quill_on_player_pickup_item` | `(i64,i64,i32)` | `i32` |
| `quill_on_player_portal` | `(i64,i64)` | `i32` |
| `quill_on_player_quit` | `(i64,i64)` | `()` |
| `quill_on_player_respawn` | `(i64,i64)` | `()` |
| `quill_on_player_shear_entity` | `(i64,i64,i32,i32)` | `i32` |
| `quill_on_player_swap_hand_items` | `(i64,i64)` | `i32` |
| `quill_on_player_teleport` | `(i64,i64,f64,f64,f64,f64,f64,f64)` | `i32` |
| `quill_on_player_toggle_flight` | `(i64,i64,i32)` | `i32` |
| `quill_on_player_toggle_sneak` | `(i64,i64,i32)` | `i32` |
| `quill_on_player_toggle_sprint` | `(i64,i64,i32)` | `i32` |
| `quill_on_plugin_message` | `(i64,i64,i32)` | `i32` |
| `quill_on_portal_create` | `()` | `i32` |
| `quill_on_prepare_item_craft` | `(i64,i64)` | `()` |
| `quill_on_projectile_hit` | `(i32,i32)` | `i32` |
| `quill_on_projectile_launch` | `(i32,i32)` | `i32` |
| `quill_on_server_command` | `()` | `i32` |
| `quill_on_server_init` | `()` | `()` |
| `quill_on_server_list_ping` | `(i32,i32)` | `i32` |
| `quill_on_server_shutdown` | `()` | `()` |
| `quill_on_service_call` | `()` | `()` |
| `quill_on_sign_change` | `(i64,i64,i32,i32,i32)` | `i32` |
| `quill_on_tab_complete` | `(i64,i64)` | `()` |
| `quill_on_thunder_change` | `(i32)` | `i32` |
| `quill_on_tick` | `(i64,)` | `()` |
| `quill_on_time_skip` | `(i64,)` | `i32` |
| `quill_on_vehicle_enter` | `(i32,i32)` | `i32` |
| `quill_on_vehicle_exit` | `(i32,i32)` | `i32` |
| `quill_on_vehicle_move` | `(i32,f64,f64,f64)` | `()` |
| `quill_on_weather_change` | `(i32)` | `i32` |
| `quill_on_world_load` | `()` | `()` |
| `quill_on_world_save` | `()` | `()` |
| `quill_on_world_unload` | `()` | `i32` |
