# API ops

`quill_call(op, args)` in WASM and `quill.call(op, args)` in Lua run the ops below.
`args` is a JSON object; pass `()` / `nil` for an op without arguments. The result is the op's
JSON value. Invalid or missing required arguments, unknown ops and runtime failures return an
error; the host wraps it as `{"ok": false, "error": "..."}` and `quill_guest::call` turns that
into `Err`. The op set is fixed by the host: `quill_list_ops()` returns `{"ops": [...],
"actions": [...]}` from the running server.

Args marked `int` are JSON integers, `number` is a JSON float or integer, `string` is a JSON
string, `uuid` is a decimal UUID string, `bool` is a JSON boolean.

Generated from `crates/quill-runtime/src/manager.rs` by `python3 tools/quill_docs.py`; the
argument lists come from the source, the descriptions from the metadata in that script.
`python3 tools/quill_docs.py --check` fails when the files differ.

## World and blocks

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `get_block` | `x`: int, `y`: int, `z`: int | integer block state id |  |
| `get_block_container_size` | `x`: int, `y`: int, `z`: int | integer slot count | Vanilla containers only. |
| `get_block_container_slot` | `x`: int, `y`: int, `z`: int, `slot`: int | `{"item": int, "count": int}` | Numeric item id, not an `ItemStack`. |
| `get_block_entity_nbt` | `x`: int, `y`: int, `z`: int | SNBT string or `null` |  |
| `list_block_entities` | — | [{"x", "y", "z", "nbt"}, ...] | Snapshot of block entities with data. |
| `list_worlds` | — | [world name, ...] |  |

## Players and inventories

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `get_online_players` | — | [player name, ...] |  |
| `get_player_position` | `uuid`: uuid | `{"x", "y", "z", "yaw", "pitch"}` or `null` | From the tick snapshot. |
| `get_player_health` | `uuid`: uuid | `{"health", "food"}` or `null` |  |
| `get_player_inventory` | `uuid`: uuid | array of `ItemStack | null`, or `null` | 36 main slots. |
| `get_player_extra_inventory` | `uuid`: uuid | `{"armor": [...], "offhand": stack | null, "ender_chest": [...]}` or `null` |  |
| `get_menu_contents` | `uuid`: uuid | array of `ItemStack | null`, or `null` | Open container contents. |
| `set_player_inventory_slot` | `uuid`: uuid, `slot`: int, `item`: optional | `true` | `item` is an `ItemStack` or `null`; queues `SetPlayerInventorySlot`. |
| `close_menu` | `uuid`: uuid | `true` | Queues `CloseMenu`. |
| `get_player_cursor` | `uuid`: uuid | `ItemStack` or `null` | The item on the player's menu cursor. |
| `set_player_cursor` | `uuid`: uuid, `item`: optional | `true` | `item` is an `ItemStack` or `null`; queues `SetPlayerCursor`. |
| `get_player_attribute` | `uuid`: uuid, `attribute`: string | number or `null` | Computed value from the tick snapshot; short names are accepted. |
| `set_player_attribute` | `uuid`: uuid, `attribute`: string, `value`: number | `true` | Sets the base value; queues `SetPlayerAttribute`. |
| `load_offline_player_data` | `uuid`: uuid | JSON object or `null` | NBT of the player's `.dat` converted to JSON. |
| `write_offline_player_data` | `uuid`: uuid, `snbt`: string | boolean | `snbt` is the full player NBT; writes the compressed `.dat`. |

## Entities

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `get_entity` | `id`: int | `{"id", "kind", "x", "y", "z", "health"}` or `null` | From the tick snapshot. |
| `list_entities` | — | array of the same objects | Includes players and loaded entities. |
| `get_entity_attribute` | `id`: int, `attribute`: string | number or `null` | Computed value from the tick snapshot; short names are accepted. |
| `set_entity_attribute` | `id`: int, `attribute`: string, `value`: number | `true` | Sets the base value; queues `SetEntityAttribute`. |

## Identity and permissions

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `get_known_names` | `uuid`: uuid | [name, ...] | Names seen for the account. |
| `get_known_ips` | `uuid`: uuid | [ip, ...] | IPs seen for the account. |
| `get_known_uuids_by_ip` | `ip`: string | [uuid string, ...] |  |
| `get_known_uuids_by_name` | `name`: string | [uuid string, ...] |  |
| `find_known_uuid_by_name` | `name`: string | uuid string or `null` |  |
| `has_permission` | `uuid`: uuid, `node`: string | boolean | From `permissions.json`. |
| `is_player_op` | `uuid`: uuid | boolean |  |
| `get_player_prefix` | `uuid`: uuid | string or `null` |  |
| `get_player_suffix` | `uuid`: uuid | string or `null` |  |
| `get_player_groups` | `uuid`: uuid | [group, ...] |  |

## Persistent data

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `pdc_set` | `scope`: string, `key`: string, `value`: optional (default `null`) | `true` | `value` is any JSON value; omitted is `null`. |
| `pdc_get` | `scope`: string, `key`: string | value or `null` |  |
| `pdc_delete` | `scope`: string, `key`: string | boolean |  |
| `pdc_keys` | `scope`: string | [key, ...] |  |

## Storage

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `storage_get` | `plugin`: string, `key`: string | string or `null` | Per plugin; values are strings. |
| `storage_set` | `plugin`: string, `key`: string, `value`: string | `true` | `value` is a string. |
| `storage_delete` | `plugin`: string, `key`: string | boolean |  |
| `storage_keys` | `plugin`: string | [key, ...] |  |
| `shared_get` | `key`: string | string or `null` | Cross-plugin; only strings through this op. |
| `shared_set` | `key`: string, `value`: string | `true` | `value` is a string. |
| `shared_delete` | `key`: string | boolean |  |

## Economy

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `economy_balance` | `uuid`: uuid | number |  |
| `economy_set_balance` | `uuid`: uuid, `amount`: number | `true` |  |
| `economy_deposit` | `uuid`: uuid, `amount`: number | number (new balance) |  |
| `economy_withdraw` | `uuid`: uuid, `amount`: number | number (new balance) or `null` | `null` when the balance is too low. |

## Custom content

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `create_custom_inventory` | `id`: int, `size`: int, `title`: string | `true` | `id` is chosen by the plugin; `size` is the slot count. |
| `remove_custom_inventory` | `id`: int | boolean |  |
| `set_custom_inventory_slot` | `id`: int, `slot`: int, `item`: optional | `true` | `item` is an `ItemStack` or `null`. |
| `get_custom_inventory_slot` | `id`: int, `slot`: int | `ItemStack` or `null` |  |
| `open_custom_inventory` | `uuid`: uuid, `id`: int, `menu_type`: optional (default `0`) | `true` | `menu_type` optional, default `0`. |
| `set_custom_inventory_interactive` | `id`: int, `interactive`: optional (default `false`) | `true` | `interactive` optional, default `false`. |
| `register_custom_item` | `name`: string, `base_item`: string, `custom_name`: optional, `custom_model_data`: optional | `true` | `custom_name` and `custom_model_data` optional. |
| `register_custom_block` | `name`: string, `state_id`: int | `true` | `state_id` is the block state shown in the world. |
| `register_custom_entity` | `name`: string, `base_entity`: string | `true` | `base_entity` is a vanilla entity kind. |
| `set_custom_block_hardness` | `name`: string, `hardness`: number | `true` |  |
| `set_custom_block_drops` | `name`: string, `item`: string, `count`: optional (default `1`) | `true` | `count` optional, default `1`. |
| `set_custom_entity_health` | `name`: string, `health`: number | `true` |  |
| `set_death_keep` | `uuid`: uuid, `keep_inventory`: optional (default `false`), `keep_level`: optional (default `false`) | `true` | `keep_inventory` and `keep_level` optional, default `false`. |

## Files and databases

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `read_server_file` | `path`: string | file text or `null` | Relative path from the server working directory; absolute paths, empty paths and `..` are refused; 3 s timeout. |
| `write_server_file` | `path`: string, `data`: string | boolean | Same path rules; creates parent directories; 3 s timeout. |
| `sqlite_query` | `db`: string, `sql`: string | array of row objects | Runs `sqlite3 -json` against `plugins/<db>.db` (extension appended when missing); 5 s timeout; returns `[]` for an empty result; errors carry the `sqlite3` stderr. |

## Scheduling

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `schedule_later` | `plugin`: string, `callback`: string, `delay_ticks`: optional (default `1`) | integer task id | `delay_ticks` optional, default `1`; the callback runs once at least that many ticks later. |
| `schedule_timer` | `plugin`: string, `callback`: string, `delay_ticks`: optional (default `1`), `period_ticks`: optional (default `1`) | integer task id | `delay_ticks` and `period_ticks` optional, default `1`; the callback repeats every period. |
| `schedule_async_later` | `plugin`: string, `callback`: string, `delay_ms`: optional (default `0`) | `true` | `delay_ms` optional, default `0`; the callback runs on the next server tick after the delay, never on another thread. |
| `cancel_task` | `id`: optional (default `0`) | boolean | `id` optional; `false` when no task had that id. |

## Networking

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `tcp_connect` | `host`: string, `port`: int, `timeout_ms`: optional (default `5000`) | connection id string | `timeout_ms` optional, default `5000`; errors on resolve/connect failure. |
| `tcp_send` | `id`: int, `data`: string | [byte, ...] | integer bytes written | `data` is a string or an array of byte numbers; both are required. |
| `tcp_recv` | `id`: int, `max_len`: optional (default `4096`), `timeout_ms`: optional (default `5000`) | array of byte numbers | `max_len` optional (default `4096`, clamped to 1..=1 MiB), `timeout_ms` optional (default `5000`); empty array on EOF; errors on timeout. |
| `tcp_close` | `id`: int | boolean | Closes a connection or a listener with that id. |
| `tcp_listen` | `host`: string, `port`: int | listener id string | Non-blocking listener; errors on bind failure. |
| `tcp_accept` | `id`: int, `timeout_ms`: optional (default `5000`) | connection id string | `timeout_ms` optional, default `5000`; polls until a connection arrives or the timeout expires. |
| `http_get` | `plugin`: string, `url`: string, `callback`: string | `true` | Runs the GET on a worker thread; `callback` is an exported WASM function or Lua global called on the next server tick after completion. |
| `http_post` | `plugin`: string, `url`: string, `callback`: string, `body`: optional (default `""`) | `true` | Same as `http_get` with a JSON body; `body` optional, default empty. |
| `http_request` | `plugin`: string, `method`: string, `url`: string, `callback`: string, `body`: optional | `true` | Generic request on a worker thread: `method` is an HTTP method, `headers` an optional object, `body` optional, `timeout_ms` optional (default `10000`). Result has the same shape as `http_get`. |
| `http_result` | `plugin`: string, `callback`: string | object or `null` | `{ "ok": true, "status": <int>, "body": <string> }` or `{ "ok": false, "error": <string> }`; removes the stored result. |

## Async work and plugin files

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `call_async` | `plugin`: string, `callback`: string, `op`: string, `args`: optional (default `serde_json::Value::Null`) | `true` | Runs `op` with `args` on a worker thread (falls back to running inline when a thread cannot be spawned), stores `{"ok": true, "result": ...}` or `{"ok": false, "error": ...}`, and calls `callback` on the next server tick. Read the result with `async_result`. |
| `async_result` | `plugin`: string, `callback`: string | object or `null` | Removes and returns the stored result of `call_async`, `http_get` or `http_post`. |
| `plugin_file_read` | `plugin`: string, `path`: string | string or `null` | Reads `plugins/data/<plugin>/<path>`; `path` is a single file name with no `/`, `\` or `..`. |
| `plugin_file_write` | `plugin`: string, `path`: string, `data`: string | boolean | Writes `data` to `plugins/data/<plugin>/<path>` under the same path rules. |

## Inter-plugin API

| Op | Arguments | Returns | Notes |
| --- | --- | --- | --- |
| `register_service` | — | `true` | Registers a service name under the calling plugin; `version` optional, default `0.1.0`. Errors when another plugin already owns the name. |
| `unregister_service` | — | boolean | Removes the service when the calling plugin owns it. |
| `list_services` | — | array | `[{ "name", "plugin", "version" }, ...]`, sorted by name. |
| `fire_event` | — | `true` | Queues a custom event delivered to every plugin on the next runtime tick. Handlers see it through `on_event(name, payload)` / `quill_on_event` and may write the event context; `callback` (optional) receives `{ "ok": true, "result": <context> }` through `async_result`. |
| `call_service` | — | `true` | Queues a call to a registered service; `callback` is required. The provider's `on_service_call(service, args)` runs on the next tick and writes the event context; the caller gets `{ "ok": true, "result": <context> }` through `async_result`. |

## Examples

Read a block and a player position:

```json
{ "op": "get_block", "args": { "x": 0, "y": 64, "z": 0 } }
{ "op": "get_player_position", "args": { "uuid": "12345678901234567890123456789012" } }
{ "op": "get_block_container_slot", "args": { "x": 0, "y": 64, "z": 0, "slot": 0 } }
```

A container slot result is `{ "item": <numeric item id>, "count": <count> }`; an empty slot
has `item` 0 and `count` 0.

Writing state:

```json
{ "op": "set_player_inventory_slot", "args": { "uuid": "12345678901234567890123456789012", "slot": 0, "item": { "item_id": 1, "count": 1, "unbreakable": false } } }
{ "op": "storage_set", "args": { "plugin": "demo", "key": "counter", "value": "3" } }
{ "op": "pdc_set", "args": { "scope": "demo", "key": "flag", "value": { "on": true } } }
```

Scheduling and cancellation:

```text
schedule_later(plugin="demo", callback="quill_demo_tick", delay_ticks=20) -> 1
schedule_timer(plugin="demo", callback="quill_demo_timer", delay_ticks=20, period_ticks=20) -> 2
cancel_task(id=2) -> true
```

The callback is the name of an exported WASM function (or a Lua global) that takes no
arguments. Task ids start at 1; an id can be reused after the task is cancelled or ends.

A `sqlite_query` result is the `sqlite3 -json` row array, for example:

```json
[{"name": "Steve", "coins": 120}, {"name": "Alex", "coins": 30}]
```

A `tcp_recv` result is a JSON array of byte values; convert it to text or bytes in the plugin:

```json
[72, 101, 108, 108, 111]
```
