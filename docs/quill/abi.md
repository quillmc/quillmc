# WASM ABI

The host is `wasmi`; every plugin import lives in module `env`. A plugin compiled for
`wasm32-unknown-unknown` imports only the functions it actually calls.

## Calling convention

- **Strings** are `(ptr, len)` pairs pointing into the guest's linear memory. The guest owns the
  buffer; the host reads `len` bytes as UTF-8.
- **Host return strings** are written into a guest buffer `(ptr, max_len)`; the host writes at most
  `max_len` bytes and returns the number of bytes written, or `-1` when the write failed. The bytes
  are not NUL-terminated. Allocate a buffer and keep the returned length.
- **A UUID** is passed as two `i64`s: `(hi, lo)`. In the other direction the host's `quill_find_player_uuid`
  writes the two halves into guest memory (`hi_ptr`, `lo_ptr`), or returns `0` when the player is
  unknown.
- **Booleans** are `i32`; sizes and counts are `i32`; positions are `i32` for block coordinates and
  `f64` for entity coordinates.

## The generic entry points

| Import | Signature | Result |
| --- | --- | --- |
| `quill_action` | `(json_ptr, json_len, err_ptr, err_max) -> i32` | `1` queued; `0` rejected with a message written to `err_ptr` |
| `quill_call` | `(op_ptr, op_len, args_ptr, args_len, out_ptr, out_max) -> i32` | bytes written of the op's JSON; errors are `{"ok": false, "error": "..."}` |
| `quill_list_ops` | `(out_ptr, out_max) -> i32` | bytes written of `{"ops": [...], "actions": [...]}` |

A dynamic command registered with `quill_register_command_args(name, "player,pos")` carries its
typed argument specification; manifest commands use `command_args` (`cmd = ["player", "pos"]`).
Commands without a specification receive raw string arguments only.

`quill_action` takes a JSON object matching `VirtualAction`'s serde form. `emit_action` in
`quill-guest` serializes the enum and wraps this call, including the error-buffer handling.

`quill_call` takes an op name and a JSON args object. An empty args pointer with length `0` is treated
as `null`.

## Event and command context

All of these are `env` imports. The event reads and writes have `quill-guest` wrappers
(`event_name`, `event_payload`, `event_get_str/i64/f64/bool`, `event_set_str/i64/f64/bool`,
`command_typed_arg`); the command, chat, packet and placeholder helpers are declared directly by a
plugin. A typed command argument is the JSON value described in
[types.md](types.md#command-arguments).

### Read context strings

`buf_ptr, max_len` is a guest buffer; the return is the number of bytes written, or `-1` when the
value is missing or the write failed. There is no NUL terminator and no separate length: a return of
`max_len` may mean the value was truncated, so size the buffer generously.

| Import | Signature | Returns |
| --- | --- | --- |
| `quill_get_event_name` | `(buf_ptr: i32, max_len: i32) -> i32` | Raw event name |
| `quill_get_event_payload` | `(buf_ptr: i32, max_len: i32) -> i32` | Raw event payload (JSON) |
| `quill_get_chat_message` | `(buf_ptr: i32, max_len: i32) -> i32` | Formatted chat message |
| `quill_get_command_name` | `(buf_ptr: i32, max_len: i32) -> i32` | Command being dispatched |
| `quill_get_packet_data` | `(buf_ptr: i32, max_len: i32) -> i32` | Packet payload, raw bytes (not UTF-8 text) |
| `quill_get_placeholder_param` | `(buf_ptr: i32, max_len: i32) -> i32` | Placeholder parameters |
| `quill_get_sender_name` | `(buf_ptr: i32, max_len: i32) -> i32` | Command sender name |
| `quill_get_arg` | `(index: i32, buf_ptr: i32, max_len: i32) -> i32` | Command argument; `-1` when out of range |
| `quill_get_arg_count` | `() -> i32` | Number of command arguments |
| `quill_get_typed_arg` | `(index: i32, buf_ptr: i32, max_len: i32) -> i32` | Typed command argument as JSON; `-1` when out of range |

### Write context values

| Import | Signature | Effect |
| --- | --- | --- |
| `quill_set_chat_result` | `(res_ptr: i32, res_len: i32)` | Replaces the chat message |
| `quill_set_packet_data` | `(ptr: i32, len: i32)` | Replaces the packet payload |
| `quill_set_placeholder_result` | `(res_ptr: i32, res_len: i32)` | Placeholder result |
| `quill_reply` | `(text_ptr: i32, text_len: i32)` | Sends a command reply |
| `quill_suggest` | `(text_ptr: i32, text_len: i32)` | Adds a tab-completion suggestion |
| `quill_set_placeholders` | `(uuid_hi: i64, uuid_lo: i64, text_ptr: i32, text_len: i32, out_ptr: i32, max_out_len: i32) -> i32` | Expands placeholders in `text` for the player (`0, 0` means none); writes the result to `out_ptr` and returns bytes written |
| `quill_set_event_priority` | `(ev_ptr: i32, ev_len: i32, prio: i32) -> i32` | Sets the event priority |

### Event context values

Typed accessors keyed by a string name (`k_ptr, k_len`). Reads return a default when the key is
missing: `0` for integers and booleans, `0.0` for floats, `-1` for strings.

| Import | Signature |
| --- | --- |
| `quill_event_get_str` | `(k_ptr: i32, k_len: i32, out_ptr: i32, max_len: i32) -> i32` |
| `quill_event_set_str` | `(k_ptr: i32, k_len: i32, v_ptr: i32, v_len: i32)` |
| `quill_event_get_i64` | `(k_ptr: i32, k_len: i32) -> i64` |
| `quill_event_set_i64` | `(k_ptr: i32, k_len: i32, val: i64)` |
| `quill_event_get_f64` | `(k_ptr: i32, k_len: i32) -> f64` |
| `quill_event_set_f64` | `(k_ptr: i32, k_len: i32, val: f64)` |
| `quill_event_get_bool` | `(k_ptr: i32, k_len: i32) -> i32` |
| `quill_event_set_bool` | `(k_ptr: i32, k_len: i32, val: i32)` |

## Guest helper (`quill-guest`)

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::{call, emit_action, list_ops, schema_version};

emit_action(&VirtualAction::BroadcastMessage { message: "hi".into() })?;
let position = call("get_player_position", serde_json::json!({ "uuid": uuid.to_string() }))?;
let names = list_ops()?;
let version = schema_version();
```

- `emit_action` returns `Err` with the host's message when the action was rejected (invalid JSON,
  unknown variant).
- `call` sends `{"ok": false, "error": ...}` back as `Err`.
- The call buffer is 1 MiB; a result larger than that is reported as an error instead of being
  silently truncated.
- On a non-WASM target the functions return an error, so host-side tests of a plugin's logic compile
  without linking.

The crate exports `schema_version()` so a plugin can compare its `quill-api` version with the host's
at enable time. `chunk_set_block(x, y, z, state_id)` writes a block into the chunk currently being
generated from `quill_on_chunk_generate` (`x` and `z` in `0..16`, `y` in `0..384`).
`event_name()`, `event_payload()`, `event_get_*` and `event_set_*` read and write the active event
context; they return `None` (or `0` / `false`) when the key is missing.

## Raw import without the helper

```rust
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn quill_action(json_ptr: *const u8, json_len: i32, err_ptr: *mut u8, err_max: i32) -> i32;
}
```

## Legacy typed bindings

The host also defines the typed `quill_*` functions below. They predate the generic queue and are
kept for existing plugins. Their actions are attributed to the plugin whose callback is running, the
same as `quill_action`, so the capability gate applies to them too. New code should still prefer
`quill_action` / `quill_call` / `quill_list_ops` (or `quill-guest`) because they need no new
host binding per capability.

The list is every `env` import the host currently defines:

```
quill_action quill_add_potion_effect quill_attach_passengers quill_broadcast quill_broadcast_message quill_call
quill_cancel_task quill_chunk_set_block quill_clear_potion_effects quill_connect_server quill_create_custom_inventory quill_create_explosion
quill_damage_entity quill_db_delete quill_db_execute_sql quill_db_get quill_db_select_all quill_db_upsert
quill_destroy_virtual_entity quill_draw_map quill_drop_item quill_economy_balance quill_economy_deposit quill_economy_set_balance
quill_economy_withdraw quill_event_get_bool quill_event_get_f64 quill_event_get_i64 quill_event_get_str quill_event_set_bool
quill_event_set_f64 quill_event_set_i64 quill_event_set_str quill_file_exists quill_fill_cuboid quill_find_known_uuid_by_name
quill_find_player_name quill_find_player_uuid quill_get_arg quill_get_arg_count quill_get_typed_arg quill_get_block quill_get_block_container_size
quill_get_block_container_slot_count quill_get_block_container_slot_id quill_get_chat_message quill_get_command_name quill_get_custom_inventory_slot quill_get_entities
quill_get_entity quill_get_event_name quill_get_event_payload quill_get_held_item_cmd quill_get_held_item_count quill_get_held_item_id
quill_get_known_ips quill_get_known_names quill_get_known_uuids_by_ip quill_get_known_uuids_by_name quill_get_offline_player_data quill_get_online_player_at
quill_get_online_players_count quill_get_packet_data quill_get_permission_node quill_get_placeholder_param quill_get_player_address quill_get_player_entity_id
quill_get_player_health quill_get_player_inventory quill_get_player_position quill_get_sender_name quill_give_experience quill_give_item
quill_give_item_named quill_has_permission quill_is_player_op quill_is_player_sneaking quill_kick_player quill_list_ops
quill_load_schematic quill_log quill_merge_entity_nbt quill_mob_attack quill_mob_follow quill_mob_look_at
quill_mob_navigate quill_mob_stop quill_open_custom_inventory quill_open_inventory quill_pack_add_file quill_pack_build_and_serve
quill_paste_schematic quill_pdc_delete quill_pdc_get quill_pdc_keys quill_pdc_set quill_play_sound
quill_read_file quill_read_server_file quill_register_command quill_register_command_args quill_register_custom_block quill_register_custom_entity quill_register_custom_item
quill_register_permission_hook quill_register_placeholder quill_remove_boss_bar quill_remove_custom_inventory quill_reply quill_reset_scoreboard_score
quill_run_console_command quill_save_file quill_save_schematic quill_schedule_async_later quill_schedule_later quill_schedule_timer
quill_send_action_bar quill_send_discord_webhook quill_send_fake_block quill_send_message quill_send_resource_pack quill_send_title
quill_send_toast quill_set_block_batch quill_set_block_container_slot quill_set_chat_format quill_set_chat_result quill_set_container_slot
quill_set_custom_block quill_set_custom_block_drops quill_set_custom_block_hardness quill_set_custom_entity_health quill_set_custom_inventory_interactive quill_set_custom_inventory_slot
quill_set_death_keep quill_set_entity_equipment quill_set_entity_invisible quill_set_entity_rotation quill_set_event_priority quill_set_flying
quill_set_food_level quill_set_gamemode quill_set_packet_data quill_set_permission quill_set_placeholder_result quill_set_placeholders
quill_set_player_health quill_set_player_inventory_slot quill_set_player_op quill_set_player_velocity quill_set_scoreboard_objective quill_set_scoreboard_score
quill_set_scoreboard_team quill_set_time quill_set_weather quill_set_world_block quill_shared_delete quill_shared_get_bool
quill_shared_get_f64 quill_shared_get_i64 quill_shared_get_str quill_shared_has quill_shared_set_bool quill_shared_set_f64
quill_shared_set_i64 quill_shared_set_str quill_show_boss_bar quill_spawn_entity quill_spawn_item_display quill_spawn_particle
quill_spawn_text_display quill_spawn_virtual_entity quill_spawn_virtual_player quill_storage_get quill_storage_set quill_suggest
quill_summon_entity quill_tcp_accept quill_tcp_close quill_tcp_connect quill_tcp_listen quill_tcp_recv
quill_tcp_send quill_teleport_player quill_teleport_player_world quill_teleport_virtual_entity quill_unset_permission quill_update_boss_bar
quill_update_display_transform quill_update_text_display quill_write_file quill_write_offline_player_data quill_write_server_file
quill_register_command_alias
```
