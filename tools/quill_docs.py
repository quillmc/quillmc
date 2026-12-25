#!/usr/bin/env python3
"""Generate docs/quill/{actions,events,api-ops,lua}.md from the Quill sources."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs/quill"
API_SOURCE = ROOT / "crates/quill-api/src/virtual_world.rs"
WASM_SOURCE = ROOT / "crates/quill-runtime/src/wasm/instance.rs"
MANAGER_SOURCE = ROOT / "crates/quill-runtime/src/manager.rs"
LUA_SOURCE = ROOT / "crates/quill-runtime/src/lua/instance.rs"

CAP_TITLES = {
    "Fx": "Client effects (`fx`)",
    "Hud": "HUD and screens (`hud`)",
    "PlayerState": "Player state (`player_state`)",
    "WorldMutate": "World and entity mutation (`world_mutate`)",
    "Admin": "Administration (`admin`)",
}
CAP_ORDER = ["Fx", "Hud", "PlayerState", "WorldMutate", "Admin"]
CAP_SLUGS = {"Fx": "fx", "Hud": "hud", "PlayerState": "player_state", "WorldMutate": "world_mutate", "Admin": "admin"}


def parse_actions():
    source = API_SOURCE.read_text()
    body = source[source.index("pub enum VirtualAction {") :]
    body = body[: body.index("\n}\n")]

    variants = []
    doc = []
    current = None
    for line in body.split("\n")[1:]:
        stripped = line.strip()
        if stripped.startswith("///"):
            doc.append(stripped[3:].strip())
            continue
        match = re.match(r"^    ([A-Z][A-Za-z0-9]*)\s*[\{\(]", line)
        if match:
            current = {"name": match.group(1), "doc": " ".join(doc), "fields": []}
            variants.append(current)
            doc = []
            continue
        if current is not None:
            field = re.match(r"^\s+([a-z_][a-z0-9_]*)\s*:\s*(.+?),?\s*$", line)
            if field:
                current["fields"].append((field.group(1), field.group(2).rstrip(",")))
        if stripped and not stripped.startswith("///"):
            doc = []

    match_part = source[source.index("impl VirtualAction {"):]
    caps = {}
    chunks = re.split(r"=> Capability::(\w+)", match_part)
    for i in range(1, len(chunks), 2):
        for name in re.findall(r"Self::([A-Z][A-Za-z0-9]*)", chunks[i - 1]):
            caps[name] = chunks[i]
    return variants, caps


def render_actions():
    variants, caps = parse_actions()
    lines = [
        "# Quill actions",
        "",
        "Every action is a `VirtualAction` variant in `quill-api`. A Rust plugin serializes the variant",
        "with `serde_json` (usually through `quill_guest::emit_action`); Lua passes the same shape as a",
        "table to `quill.action`. The host queues an action and the bridge applies it on the next server",
        "tick, in queue order.",
        "",
        "Generated from `crates/quill-api/src/virtual_world.rs` by `python3 tools/quill_docs.py`.",
        "Change the enum or `required_cap()` and regenerate; `python3 tools/quill_docs.py --check` fails",
        "when the files differ.",
        "",
        "## JSON conventions",
        "",
        "The JSON shape is serde's default enum representation: an object with one key, the variant name,",
        "whose value is an object of the fields below. `Option<T>` fields may be omitted or `null`.",
        "",
        "```json",
        '{"SendActionBar": {"player_uuid": "12345678901234567890123456789012", "message": "hello"}}',
        "```",
        "",
        "| Rust type | JSON |",
        "| --- | --- |",
        "| `u128` UUID | decimal string (the serialized form); a JSON integer up to `u64::MAX` is also accepted |",
        "| `Option<u128>` | the same, or `null` / omitted |",
        "| `i32`, `u32`, `i64`, `u8`, `i8`, `usize` | JSON number |",
        "| `f32`, `f64` | JSON number |",
        "| `bool` | JSON boolean |",
        "| `String` | JSON string |",
        "| `Vec<T>` | JSON array |",
        "| `[T; N]` | JSON array of `N` values |",
        "| `quill_api::item::ItemStack` | see [types.md](types.md#itemstack) |",
        "| `quill_api::types::BlockPos` | `{ \"x\": int, \"y\": int, \"z\": int }` |",
        "| `Vec<(BlockPos, u32)>` | `[[{\"x\":..,\"y\":..,\"z\":..}, state_id], ...]` |",
        "| `quill_api::types::MerchantOffer` | see [types.md](types.md#merchantoffer) |",
        "| `quill_api::types::GossipType` | `\"MajorNegative\"`, `\"MinorNegative\"`, `\"MinorPositive\"`, `\"MajorPositive\"` or `\"Trading\"` |",
        "| `quill_api::virtual_world::VirtualEntity` | see [types.md](types.md#virtualentity) |",
        "",
        "`Vec<(String, i32)>` (`enchantments`) is a JSON array of two-element arrays, not objects.",
        "",
    ]
    by_cap = {cap: [] for cap in CAP_ORDER}
    for variant in variants:
        by_cap[caps.get(variant["name"], "Fx")].append(variant)

    for cap in CAP_ORDER:
        lines.append(f"## {CAP_TITLES[cap]}")
        lines.append("")
        for variant in by_cap[cap]:
            lines.append(f"### `{variant['name']}`")
            lines.append("")
            lines.append(f"Capability: `{CAP_SLUGS[cap]}`")
            lines.append("")
            if variant["doc"]:
                lines.append(variant["doc"])
                lines.append("")
            if variant["fields"]:
                lines.append("| Field | Type |")
                lines.append("| --- | --- |")
                for name, ty in variant["fields"]:
                    ty = ty.replace("crate::", "quill_api::")
                    lines.append(f"| `{name}` | `{ty}` |")
                lines.append("")
    lines += [
        "## Examples",
        "",
        "Give an item:",
        "",
        "```json",
        '{"GiveItem":{"player_uuid":"12345678901234567890123456789012","item":{"item_id":1,"count":1,"custom_name":"<gold>Sword</gold>","lore":[],"custom_model_data":null,"item_model":null,"unbreakable":false,"enchantments":[["minecraft:sharpness",5]]}}}',
        "```",
        "",
        "Spawn a hologram:",
        "",
        "```json",
        '{"SpawnTextDisplay":{"target_player":null,"entity_id":9001,"uuid":"12345678901234567890123456789012","x":0.5,"y":70.0,"z":0.5,"translation_y":0.0,"billboard":1,"text":"<gold>Shop</gold>","opacity":-1,"see_through":false,"shadow":true,"background":0}}',
        "```",
        "",
        "Open a menu and fill one slot:",
        "",
        "```json",
        '{"OpenScreen":{"player_uuid":"12345678901234567890123456789012","container_id":10,"menu_type":0,"title":"Shop"}}',
        '{"SetContainerSlot":{"player_uuid":"12345678901234567890123456789012","container_id":10,"slot":0,"item":{"item_id":1,"count":1,"custom_name":null,"lore":[],"custom_model_data":null,"item_model":null,"unbreakable":false}}}',
        "```",
        "",
        "Fill a region and batch-set blocks:",
        "",
        "```json",
        '{"FillCuboid":{"min":[-2,64,-2],"max":[2,64,2],"block_state_id":1}}',
        '{"SetBlockBatch":{"blocks":[[{"x":0,"y":64,"z":0},1],[{"x":1,"y":64,"z":0},1]]}}',
        "```",
        "",
    ]
    return "\n".join(lines).rstrip() + "\n"


EVENTS_INTRO = """# Events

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
"""


def parse_events():
    source = WASM_SOURCE.read_text()
    res = {}
    for match in re.finditer(
        r'get_typed_func::<([^;]*?)>\(\s*&\*store,\s*"(quill_on_[a-z_]+)"', source, re.S
    ):
        sig = re.sub(r"\s+", "", match.group(1)).rstrip(",")
        res.setdefault(match.group(2), set()).add(sig)
    rows = []
    for name in sorted(res):
        sig = sorted(res[name])[0]
        if sig.startswith("("):
            depth = 0
            idx = None
            for i, ch in enumerate(sig):
                if ch == "(":
                    depth += 1
                elif ch == ")":
                    depth -= 1
                elif ch == "," and depth == 0:
                    idx = i
                    break
            params, ret = sig[:idx], sig[idx + 1 :]
        else:
            params, ret = "(" + sig.rsplit(",", 1)[0] + ")", sig.rsplit(",", 1)[1]
        rows.append((name, params, ret))
    return rows


def render_events():
    lines = EVENTS_INTRO.split("\n")
    lines.append("| Export | Parameters (wasm) | Return |")
    lines.append("| --- | --- | --- |")
    for name, params, ret in parse_events():
        lines.append(f"| `{name}` | `{params}` | `{ret}` |")
    return "\n".join(lines).rstrip() + "\n"


OPS_GROUPS = [
    (
        "World and blocks",
        [
            ("get_block", "integer block state id", ""),
            ("get_block_container_size", "integer slot count", "Vanilla containers only."),
            ("get_block_container_slot", '`{"item": int, "count": int}`', "Numeric item id, not an `ItemStack`."),
            ("get_block_entity_nbt", "SNBT string or `null`", ""),
            ("list_block_entities", '[{"x", "y", "z", "nbt"}, ...]', "Snapshot of block entities with data."),
            ("list_worlds", "[world name, ...]", ""),
        ],
    ),
    (
        "Players and inventories",
        [
            ("get_online_players", "[player name, ...]", ""),
            ("get_player_position", '`{"x", "y", "z", "yaw", "pitch"}` or `null`', "From the tick snapshot."),
            ("get_player_health", '`{"health", "food"}` or `null`', ""),
            ("get_player_inventory", "array of `ItemStack | null`, or `null`", "36 main slots."),
            (
                "get_player_extra_inventory",
                '`{"armor": [...], "offhand": stack | null, "ender_chest": [...]}` or `null`',
                "",
            ),
            ("get_menu_contents", "array of `ItemStack | null`, or `null`", "Open container contents."),
            (
                "set_player_inventory_slot",
                "`true`",
                "`item` is an `ItemStack` or `null`; queues `SetPlayerInventorySlot`.",
            ),
            ("close_menu", "`true`", "Queues `CloseMenu`."),
            ("get_player_cursor", "`ItemStack` or `null`", "The item on the player's menu cursor."),
            (
                "set_player_cursor",
                "`true`",
                "`item` is an `ItemStack` or `null`; queues `SetPlayerCursor`.",
            ),
            (
                "get_player_attribute",
                "number or `null`",
                "Computed value from the tick snapshot; short names are accepted.",
            ),
            (
                "set_player_attribute",
                "`true`",
                "Sets the base value; queues `SetPlayerAttribute`.",
            ),
            ("load_offline_player_data", "JSON object or `null`", "NBT of the player's `.dat` converted to JSON."),
            (
                "write_offline_player_data",
                "boolean",
                "`snbt` is the full player NBT; writes the compressed `.dat`.",
            ),
        ],
    ),
    (
        "Entities",
        [
            ("get_entity", '`{"id", "kind", "x", "y", "z", "health"}` or `null`', "From the tick snapshot."),
            ("list_entities", "array of the same objects", "Includes players and loaded entities."),
            (
                "get_entity_attribute",
                "number or `null`",
                "Computed value from the tick snapshot; short names are accepted.",
            ),
            (
                "set_entity_attribute",
                "`true`",
                "Sets the base value; queues `SetEntityAttribute`.",
            ),
        ],
    ),
    (
        "Identity and permissions",
        [
            ("get_known_names", "[name, ...]", "Names seen for the account."),
            ("get_known_ips", "[ip, ...]", "IPs seen for the account."),
            ("get_known_uuids_by_ip", "[uuid string, ...]", ""),
            ("get_known_uuids_by_name", "[uuid string, ...]", ""),
            ("find_known_uuid_by_name", "uuid string or `null`", ""),
            ("has_permission", "boolean", "From `permissions.json`."),
            ("is_player_op", "boolean", ""),
            ("get_player_prefix", "string or `null`", ""),
            ("get_player_suffix", "string or `null`", ""),
            ("get_player_groups", "[group, ...]", ""),
        ],
    ),
    (
        "Persistent data",
        [
            ("pdc_set", "`true`", "`value` is any JSON value; omitted is `null`."),
            ("pdc_get", "value or `null`", ""),
            ("pdc_delete", "boolean", ""),
            ("pdc_keys", "[key, ...]", ""),
        ],
    ),
    (
        "Storage",
        [
            ("storage_get", "string or `null`", "Per plugin; values are strings."),
            ("storage_set", "`true`", "`value` is a string."),
            ("storage_delete", "boolean", ""),
            ("storage_keys", "[key, ...]", ""),
            ("shared_get", "string or `null`", "Cross-plugin; only strings through this op."),
            ("shared_set", "`true`", "`value` is a string."),
            ("shared_delete", "boolean", ""),
        ],
    ),
    (
        "Economy",
        [
            ("economy_balance", "number", ""),
            ("economy_set_balance", "`true`", ""),
            ("economy_deposit", "number (new balance)", ""),
            ("economy_withdraw", "number (new balance) or `null`", "`null` when the balance is too low."),
        ],
    ),
    (
        "Custom content",
        [
            ("create_custom_inventory", "`true`", "`id` is chosen by the plugin; `size` is the slot count."),
            ("remove_custom_inventory", "boolean", ""),
            ("set_custom_inventory_slot", "`true`", "`item` is an `ItemStack` or `null`."),
            ("get_custom_inventory_slot", "`ItemStack` or `null`", ""),
            ("open_custom_inventory", "`true`", "`menu_type` optional, default `0`."),
            ("set_custom_inventory_interactive", "`true`", "`interactive` optional, default `false`."),
            (
                "register_custom_item",
                "`true`",
                "`custom_name` and `custom_model_data` optional.",
            ),
            ("register_custom_block", "`true`", "`state_id` is the block state shown in the world."),
            ("register_custom_entity", "`true`", "`base_entity` is a vanilla entity kind."),
            ("set_custom_block_hardness", "`true`", ""),
            ("set_custom_block_drops", "`true`", "`count` optional, default `1`."),
            ("set_custom_entity_health", "`true`", ""),
            (
                "set_death_keep",
                "`true`",
                "`keep_inventory` and `keep_level` optional, default `false`.",
            ),
        ],
    ),
    (
        "Files and databases",
        [
            (
                "read_server_file",
                "file text or `null`",
                "Relative path from the server working directory; absolute paths, empty paths and `..` are refused; 3 s timeout.",
            ),
            (
                "write_server_file",
                "boolean",
                "Same path rules; creates parent directories; 3 s timeout.",
            ),
            (
                "sqlite_query",
                "array of row objects",
                "Runs `sqlite3 -json` against `plugins/<db>.db` (extension appended when missing); 5 s timeout; returns `[]` for an empty result; errors carry the `sqlite3` stderr.",
            ),
        ],
    ),
    (
        "Scheduling",
        [
            (
                "schedule_later",
                "integer task id",
                "`delay_ticks` optional, default `1`; the callback runs once at least that many ticks later.",
            ),
            (
                "schedule_timer",
                "integer task id",
                "`delay_ticks` and `period_ticks` optional, default `1`; the callback repeats every period.",
            ),
            (
                "schedule_async_later",
                "`true`",
                "`delay_ms` optional, default `0`; the callback runs on the next server tick after the delay, never on another thread.",
            ),
            ("cancel_task", "boolean", "`id` optional; `false` when no task had that id."),
        ],
    ),
    (
        "Networking",
        [
            (
                "tcp_connect",
                "connection id string",
                "`timeout_ms` optional, default `5000`; errors on resolve/connect failure.",
            ),
            (
                "tcp_send",
                "integer bytes written",
                "`data` is a string or an array of byte numbers; both are required.",
            ),
            (
                "tcp_recv",
                "array of byte numbers",
                "`max_len` optional (default `4096`, clamped to 1..=1 MiB), `timeout_ms` optional (default `5000`); empty array on EOF; errors on timeout.",
            ),
            ("tcp_close", "boolean", "Closes a connection or a listener with that id."),
            ("tcp_listen", "listener id string", "Non-blocking listener; errors on bind failure."),
            (
                "tcp_accept",
                "connection id string",
                "`timeout_ms` optional, default `5000`; polls until a connection arrives or the timeout expires.",
            ),
            (
                "http_get",
                "`true`",
                "Runs the GET on a worker thread; `callback` is an exported WASM function or Lua global called on the next server tick after completion.",
            ),
            (
                "http_post",
                "`true`",
                "Same as `http_get` with a JSON body; `body` optional, default empty.",
            ),
            (
                "http_request",
                "`true`",
                "Generic request on a worker thread: `method` is an HTTP method, `headers` an optional object, `body` optional, `timeout_ms` optional (default `10000`). Result has the same shape as `http_get`.",
            ),
            (
                "http_result",
                "object or `null`",
                "`{ \"ok\": true, \"status\": <int>, \"body\": <string> }` or `{ \"ok\": false, \"error\": <string> }`; removes the stored result.",
            ),
        ],
    ),
    (
        "Async work and plugin files",
        [
            (
                "call_async",
                "`true`",
                "Runs `op` with `args` on a worker thread (falls back to running inline when a thread cannot be spawned), stores `{\"ok\": true, \"result\": ...}` or `{\"ok\": false, \"error\": ...}`, and calls `callback` on the next server tick. Read the result with `async_result`.",
            ),
            (
                "async_result",
                "object or `null`",
                "Removes and returns the stored result of `call_async`, `http_get` or `http_post`.",
            ),
            (
                "plugin_file_read",
                "string or `null`",
                "Reads `plugins/data/<plugin>/<path>`; `path` is a single file name with no `/`, `\\` or `..`.",
            ),
            (
                "plugin_file_write",
                "boolean",
                "Writes `data` to `plugins/data/<plugin>/<path>` under the same path rules.",
            ),
        ],
    ),
    (
        "Inter-plugin API",
        [
            (
                "register_service",
                "`true`",
                "Registers a service name under the calling plugin; `version` optional, default `0.1.0`. Errors when another plugin already owns the name.",
            ),
            (
                "unregister_service",
                "boolean",
                "Removes the service when the calling plugin owns it.",
            ),
            ("list_services", "array", "`[{ \"name\", \"plugin\", \"version\" }, ...]`, sorted by name."),
            (
                "fire_event",
                "`true`",
                "Queues a custom event delivered to every plugin on the next runtime tick. Handlers see it through `on_event(name, payload)` / `quill_on_event` and may write the event context; `callback` (optional) receives `{ \"ok\": true, \"result\": <context> }` through `async_result`.",
            ),
            (
                "call_service",
                "`true`",
                "Queues a call to a registered service; `callback` is required. The provider's `on_service_call(service, args)` runs on the next tick and writes the event context; the caller gets `{ \"ok\": true, \"result\": <context> }` through `async_result`.",
            ),
        ],
    ),
]


def parse_ops():
    source = MANAGER_SOURCE.read_text()
    body = source[source.index("pub fn api_call") :]
    body = body[: body.index("\n        other =>")]
    arms = re.split(r'\n        "([a-z0-9_]+)" => ', body)
    ops = {}
    for i in range(1, len(arms), 2):
        name, text = arms[i], arms[i + 1]
        required = []
        for typ, key in re.findall(r'api_(i64|str|uuid|f64|bool)\(args,\s*"([a-z_]+)"\)', text):
            kind = {"i64": "int", "str": "string", "uuid": "uuid", "f64": "number", "bool": "bool"}[typ]
            if (key, kind) not in required:
                required.append((key, kind))
        optional = []
        for key in re.findall(r'args\.get\("([a-z_]+)"\)', text):
            if key not in [k for k, _ in required] and key not in optional:
                default = ""
                tail = text[text.find(f'args.get("{key}")') :]
                next_key = tail.find('args.get("', 1)
                if next_key != -1:
                    tail = tail[:next_key]
                match = re.search(r"unwrap_or\(([^()]*)\)", tail)
                if match:
                    default = match.group(1).strip()
                optional.append((key, default))
        ops[name] = (required, optional)
    return ops


def render_ops():
    ops = parse_ops()
    documented = {name for _, rows in OPS_GROUPS for name, _, _ in rows}
    missing = sorted(set(ops) - documented)
    stale = sorted(documented - set(ops))
    if missing or stale:
        raise SystemExit(f"api-ops.md metadata mismatch: missing={missing} stale={stale}")

    lines = [
        "# API ops",
        "",
        "`quill_call(op, args)` in WASM and `quill.call(op, args)` in Lua run the ops below.",
        "`args` is a JSON object; pass `()` / `nil` for an op without arguments. The result is the op's",
        "JSON value. Invalid or missing required arguments, unknown ops and runtime failures return an",
        "error; the host wraps it as `{\"ok\": false, \"error\": \"...\"}` and `quill_guest::call` turns that",
        "into `Err`. The op set is fixed by the host: `quill_list_ops()` returns `{\"ops\": [...],",
        "\"actions\": [...]}` from the running server.",
        "",
        "Args marked `int` are JSON integers, `number` is a JSON float or integer, `string` is a JSON",
        "string, `uuid` is a decimal UUID string, `bool` is a JSON boolean.",
        "",
        "Generated from `crates/quill-runtime/src/manager.rs` by `python3 tools/quill_docs.py`; the",
        "argument lists come from the source, the descriptions from the metadata in that script.",
        "`python3 tools/quill_docs.py --check` fails when the files differ.",
        "",
    ]
    args_display = {
        "tcp_send": "`id`: int, `data`: string | [byte, ...]",
        "cancel_task": "`id`: optional (default `0`)",
        "pdc_set": "`scope`: string, `key`: string, `value`: optional (default `null`)",
    }
    for title, rows in OPS_GROUPS:
        lines.append(f"## {title}")
        lines.append("")
        lines.append("| Op | Arguments | Returns | Notes |")
        lines.append("| --- | --- | --- | --- |")
        for name, returns, notes in rows:
            required, optional = ops[name]
            if name in args_display:
                args = args_display[name]
            else:
                parts = [f"`{key}`: {kind}" for key, kind in required]
                for key, default in optional:
                    suffix = f" (default `{default}`)" if default else ""
                    parts.append(f"`{key}`: optional{suffix}")
                args = ", ".join(parts) if parts else "—"
            lines.append(f"| `{name}` | {args} | {returns} | {notes} |")
        lines.append("")

    lines += [
        "## Examples",
        "",
        "Read a block and a player position:",
        "",
        "```json",
        '{ "op": "get_block", "args": { "x": 0, "y": 64, "z": 0 } }',
        '{ "op": "get_player_position", "args": { "uuid": "12345678901234567890123456789012" } }',
        '{ "op": "get_block_container_slot", "args": { "x": 0, "y": 64, "z": 0, "slot": 0 } }',
        "```",
        "",
        "A container slot result is `{ \"item\": <numeric item id>, \"count\": <count> }`; an empty slot",
        "has `item` 0 and `count` 0.",
        "",
        "Writing state:",
        "",
        "```json",
        '{ "op": "set_player_inventory_slot", "args": { "uuid": "12345678901234567890123456789012", "slot": 0, "item": { "item_id": 1, "count": 1, "unbreakable": false } } }',
        '{ "op": "storage_set", "args": { "plugin": "demo", "key": "counter", "value": "3" } }',
        '{ "op": "pdc_set", "args": { "scope": "demo", "key": "flag", "value": { "on": true } } }',
        "```",
        "",
        "Scheduling and cancellation:",
        "",
        "```text",
        "schedule_later(plugin=\"demo\", callback=\"quill_demo_tick\", delay_ticks=20) -> 1",
        "schedule_timer(plugin=\"demo\", callback=\"quill_demo_timer\", delay_ticks=20, period_ticks=20) -> 2",
        "cancel_task(id=2) -> true",
        "```",
        "",
        "The callback is the name of an exported WASM function (or a Lua global) that takes no",
        "arguments. Task ids start at 1; an id can be reused after the task is cancelled or ends.",
        "",
        "A `sqlite_query` result is the `sqlite3 -json` row array, for example:",
        "",
        "```json",
        '[{"name": "Steve", "coins": 120}, {"name": "Alex", "coins": 30}]',
        "```",
        "",
        "A `tcp_recv` result is a JSON array of byte values; convert it to text or bytes in the plugin:",
        "",
        "```json",
        "[72, 101, 108, 108, 111]",
        "```",
        "",
    ]
    return "\n".join(lines).rstrip() + "\n"


LUA_RETURNS = {
    "storage_get": "string or `nil`",
    "shared_get": "string, integer, number, boolean or `nil`",
    "event_get": "value or `nil`",
    "get_player_prefix": "string or `nil`",
    "get_player_suffix": "string or `nil`",
    "get_player_groups": "array of group names",
    "get_players": "array of names",
    "get_online_players": "array of names",
    "get_known_permissions": "array of permission nodes",
    "get_player_permissions": "array of permission nodes",
    "get_group_permissions": "array of permission nodes",
    "has_permission": "boolean",
    "is_op": "boolean",
    "get_group_prefix": "string or `nil`",
    "get_group_suffix": "string or `nil`",
    "get_group_weight": "integer",
    "get_chat_format": "string",
    "get_groups": "array of group names",
    "get_player_position": "table `{x, y, z, yaw, pitch}` or `nil`",
    "get_player_health": "table `{health, food}` or `nil`",
    "get_player_inventory": "array of stacks or `nil`",
    "get_offline_player_data": "value or `nil`",
    "find_known_uuid_by_name": "UUID string or `nil`",
    "get_known_names": "array of strings",
    "get_known_ips": "array of strings",
    "get_known_uuids_by_ip": "array of strings",
    "get_known_uuids_by_name": "array of strings",
    "read_server_file": "string or `nil`",
    "get_block": "integer block state id",
    "get_block_container_size": "integer",
    "get_block_container_slot": "two values: `item_id`, `count`",
    "get_held_item": "held item stack or `nil`",
    "get_entities": "array of entity tables",
    "get_entity": "table `{id, kind, x, y, z, health}` or `nil`",
    "list_ops": "table `{ops, actions}`",
    "pdc_get": "value or `nil`",
    "pdc_keys": "array of keys",
    "get_custom_inventory_slot": "stack or `nil`",
    "economy_balance": "number",
    "economy_deposit": "number (new balance)",
    "economy_withdraw": "number (new balance) or `nil`",
    "load_file": "string or `nil`",
    "list_worlds": "array of world names",
    "call": "two values: `ok` (boolean), result or error string",
    "action": "two values: `ok` (boolean), `nil` or error string",
    "sqlite_query": "two values: `ok` (boolean), rows or error string",
    "db_get": "string or `nil`",
    "db_select_all": "table keyed by key",
    "db_execute_sql": "value",
    "tcp_connect": "connection id string; raises on failure",
    "tcp_send": "integer bytes written; raises on failure",
    "tcp_recv": "two values: `ok` (boolean), data or error string",
    "tcp_close": "boolean",
    "tcp_listen": "listener id string; raises on failure",
    "tcp_accept": "connection id string; raises on failure",
}


def lua_type(ty):
    ty = ty.strip()
    optional = ty.startswith("Option<")
    if optional:
        ty = ty[len("Option<") : -1]
    mapping = {
        "String": "string",
        "mlua::String": "string",
        "mlua::Value": "any",
        "mlua::Function": "function",
        "i32": "integer",
        "i64": "integer",
        "u32": "integer",
        "u64": "integer",
        "u8": "integer",
        "i8": "integer",
        "i16": "integer",
        "usize": "integer",
        "f32": "number",
        "f64": "number",
        "bool": "boolean",
        "Vec<String>": "array of strings",
        "Vec<i32>": "array of integers",
        "Vec<u32>": "array of integers",
        "Vec<String>": "array of strings",
    }
    shown = mapping.get(ty, "table" if "Vec<" in ty or "HashMap<" in ty else ty)
    return shown + (" or `nil`" if optional else "")


def split_params(pattern):
    pattern = pattern.strip()
    if not pattern:
        return []
    depth = 0
    idx = None
    for i, ch in enumerate(pattern):
        if ch in "(<[":
            depth += 1
        elif ch in ")>]":
            depth -= 1
        elif ch == "," and depth == 0:
            idx = i
            break
    if idx is None:
        return [pattern]
    return [pattern[:idx].strip(), pattern[idx + 1 :].strip()]


def split_top_level(text):
    parts = []
    depth = 0
    start = 0
    for i, ch in enumerate(text):
        if ch in "(<[":
            depth += 1
        elif ch in ")>]":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append(text[start:i].strip())
            start = i + 1
    parts.append(text[start:].strip())
    return [part for part in parts if part]


def format_lua_params(pattern):
    parts = split_params(pattern)
    parts = parts[1:] if parts else []
    if not parts:
        return "—"
    joined = parts[0].strip()
    names_text = joined
    types_text = ""
    # split names and types at the ':' at top level
    depth = 0
    colon = None
    for i, ch in enumerate(joined):
        ch = joined[i]
        if ch in "(<[":
            depth += 1
        elif ch in ")>]":
            depth -= 1
        elif ch == ":" and depth == 0:
            colon = i
            break
    if colon is None:
        return "—"
    names_text = joined[:colon].strip()
    types_text = joined[colon + 1 :].strip()
    if names_text.startswith("(") and names_text.endswith(")"):
        names_text = names_text[1:-1]
    if types_text.startswith("(") and types_text.endswith(")"):
        types_text = types_text[1:-1]
    names = split_top_level(names_text)
    types = split_top_level(types_text)
    if len(types) == 1 and len(names) > 1:
        return "—"
    labelled = []
    for index, name in enumerate(names):
        ty = types[index] if index < len(types) else ""
        name = name.strip()
        if name in ("_", "lua"):
            continue
        labelled.append(f"`{name}`: {lua_type(ty)}" if ty else f"`{name}`")
    return ", ".join(labelled) if labelled else "—"


def parse_lua_functions():
    source = LUA_SOURCE.read_text()
    funcs = []
    for match in re.finditer(r'quill_table\s*\.set\(\s*"([a-z_]+)"', source):
        name = match.group(1)
        seg = source[match.end() : match.end() + 900]
        closure = re.search(r"create_function\(\s*(?:move\s*)?\|([^|]*)\|", seg)
        if not closure:
            continue
        funcs.append((name, closure.group(1)))
    return funcs


def parse_lua_events():
    source = LUA_SOURCE.read_text()
    parts = re.split(r"\n    fn (on_[a-z_0-9]+)\(", source)
    rows = []
    for i in range(1, len(parts), 2):
        name = parts[i]
        body = parts[i + 1]
        nxt = re.search(r"\n    (?:pub )?fn ", body)
        if nxt:
            body = body[: nxt.start()]
        call = re.search(r"func\.call::<([^>]*)>\(", body)
        if not call:
            continue
        ret = call.group(1).strip()
        start = call.end()
        depth = 1
        idx = start
        while idx < len(body) and depth > 0:
            ch = body[idx]
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            idx += 1
        args = body[start : idx - 1].strip()
        if args.startswith("(") and args.endswith(")"):
            args = args[1:-1]
        args = re.sub(r"\s+", " ", args).strip().rstrip(", ")
        for old, new in [
            ("event.player.uuid.to_string()", "player_uuid"),
            ("event.player_uuid.to_string()", "player_uuid"),
            ("event.player.name.clone()", "player_name"),
            ("uuid_str", "player_uuid"),
            ("event.world_name.as_str()", "world"),
            ("event.world_name", "world"),
            ("event.location.world.as_deref().unwrap_or(\"\")", "world"),
            ("event.industry", "industry"),
            (".as_str()", ""),
            (".clone()", ""),
            ("event.", ""),
        ]:
            args = args.replace(old, new)
        for prefix in ("pos", "location", "from", "to", "bed"):
            for axis in ("x", "y", "z"):
                args = args.replace(f"{prefix}.{axis}", f"{prefix}_{axis}")
        for prefix in ("pos", "from", "to"):
            for axis, index in (("x", 0), ("y", 1), ("z", 2)):
                args = args.replace(f"{prefix}[{index}]", f"{prefix}_{axis}")
        args = args.replace("event.", "").rstrip(", ")
        if args == "ev_tbl":
            args = "event table"
        ret_text = {
            "bool": "boolean: `true` cancels",
            "String": "string: replaces the value",
            "()": "nil",
        }.get(ret, f"`{ret}`" if ret else "nil")
        rows.append((name, args or "—", ret_text))
    return rows


def render_lua():
    funcs = parse_lua_functions()
    events = parse_lua_events()
    lines = [
        "# Lua plugins",
        "",
        "Lua scripts live in `scripts/` as a single `.lua` file or a directory with `init.lua` or",
        "`main.lua`, load at startup and reload with `/plugin reload`. Scripts have no manifest and are",
        "trusted with every capability.",
        "",
        "## Lifecycle",
        "",
        "The host calls global functions by name: `on_enable`, `on_disable`, `on_tick(tick)`, the typed",
        "`on_<event>` handlers, `on_event(name, payload)` for raw events, and any global named by a",
        "`schedule_*` callback.",
        "",
        "## Commands and placeholders",
        "",
        "```lua",
        "quill.register_command(\"warp\", {",
        "    description = \"Warp to a location\",",
        "    usage = \"/warp <name>\",",
        "    permission = \"myplugin.warp\",",
        "    permission_message = \"You cannot warp\",",
        "    aliases = {\"w\", \"go\"},",
        "    args = {\"string\"},",
        "    execute = function(sender, args, typed)",
        "        return \"Warped to \" .. (args[1] or \"spawn\")",
        "    end,",
        "    tab_complete = function(sender, args)",
        "        return {\"spawn\", \"shop\"}",
        "    end,",
        "})",
        "```",
        "",
        "`sender` is a table: `uuid` (string), `name`, `is_player`, `is_console`. `args` is a 1-based",
        "array of raw strings and the third argument is a 1-based array of parsed typed values. `execute` may",
        "return a string (reply), a boolean, or nothing. `aliases` is an optional array of alternative",
        "command names. `args` lists typed arguments (`\"string\"`, `\"int\"`, `\"float\"`, `\"bool\"`,",
        "`\"player\"`, `\"entity\"`, `\"pos\"`); a command without it gets raw strings only. See",
        "[types.md](types.md#command-arguments). WASM commands register aliases with",
        "`quill_register_command_alias(command, alias)` and typed arguments with",
        "`quill_register_command_args(command, \"player,pos\")` or manifest `command_args`.",
        "",
        "```lua",
        "quill.register_placeholder(\"myplugin\", function(player, params)",
        "    return \"value for \" .. params",
        "end)",
        "```",
        "",
        "The placeholder handler gets `player` (`nil` or `{uuid, name}`) and `params`, and returns a",
        "string.",
        "",
        "## Actions and ops",
        "",
        "```lua",
        "quill.action({ SendActionBar = { player_uuid = player_uuid, message = \"hello\" } })",
        "local ok, position = quill.call(\"get_player_position\", { uuid = player_uuid })",
        "local names = quill.list_ops()",
        "```",
        "",
        "`quill.action` takes the serde JSON shape described in [actions.md](actions.md): one variant",
        "key and its field table. A target may be a decimal UUID string, a hex UUID, a player name or",
        "`{ uuid = \"...\", name = \"...\" }`.",
        "",
        "Every action queued while a Lua callback runs is attributed to the script, whether it came",
        "from `quill.action` or a typed helper, so the capability gate applies to both.",
        "",
        "Inventory handlers receive the cursor and clicked item as item tables. `on_inventory_click(uuid,",
        "container_id, slot, button, click_type, cursor, current_item)` may return a boolean (cancel) or a",
        "table `{ cancelled = true, cursor = item_or_nil, current_item = item_or_nil }`; replacing either",
        "item skips the vanilla click. `on_inventory_drag(uuid, container_id, slots, cursor)` works the same",
        "way with `cursor` only. WASM reads and writes `cursor` / `current_item` through the event context",
        "keys of those names (JSON item strings).",
        "",
        "## The `quill` library",
        "",
        "Generated from `crates/quill-runtime/src/lua/instance.rs`. Signatures show the Lua arguments",
        "and the mapped types; `nil` in a type means the argument is optional. A return of `nil` means",
        "the call queues work or has no result.",
        "",
        "| Function | Arguments | Returns |",
        "| --- | --- | --- |",
    ]
    for name, pattern in funcs:
        lines.append(
            f"| `quill.{name}` | {format_lua_params(pattern)} | {LUA_RETURNS.get(name, '`nil`')} |"
        )
    lines += [
        "",
        "## Lua event parameters",
        "",
        "Typed handlers are global functions `on_<event>`. Arguments mirror the WASM event table in",
        "[events.md](events.md): UUIDs arrive as decimal strings, positions as plain numbers. A",
        "handler that can cancel returns `true`; the host also treats a truthy return as a cancel.",
        "",
        "| Global | Arguments | Return |",
        "| --- | --- | --- |",
    ]
    for name, args, ret in events:
        lines.append(f"| `{name}` | {args if args == '—' else args} | {ret} |")
    lines += [
        "",
        "`on_event(name, payload)` gets the raw event name and a decoded JSON table; it cannot cancel.",
        "",
        "## Reloading",
        "",
        "`/plugin reload` reloads every script and plugin. Scheduled callbacks are keyed by plugin name;",
        "cancel them from `on_disable` when a reload would otherwise leave one running.",
        "",
    ]
    return "\n".join(lines).rstrip() + "\n"


RENDERERS = {
    "actions.md": render_actions,
    "events.md": render_events,
    "api-ops.md": render_ops,
    "lua.md": render_lua,
}


def main():
    check = "--check" in sys.argv
    changed = []
    for filename, render in RENDERERS.items():
        content = render()
        path = DOCS / filename
        if check:
            current = path.read_text() if path.exists() else ""
            if current != content:
                changed.append(filename)
        else:
            path.write_text(content)
            print(f"wrote docs/quill/{filename}")
    if check and changed:
        print("out of date: " + ", ".join(changed))
        raise SystemExit(1)
    if check:
        print("docs/quill is up to date")


if __name__ == "__main__":
    main()
