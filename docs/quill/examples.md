# Examples

All examples assume the plugin name is `demo`; replace it in `storage_*` calls and the manifest.

## Join message and action bar

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_player_join(uuid_hi: i64, uuid_lo: i64) {
    let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
    let _ = emit_action(&VirtualAction::SendMessage {
        player_uuid: Some(uuid),
        message: "Welcome to the server".to_string(),
    });
    let _ = emit_action(&VirtualAction::SendActionBar {
        player_uuid: uuid,
        message: "Use /menu to open the shop".to_string(),
    });
}
```

## Hologram from a command

The host calls the exported function named by `schedule_later`'s `callback`; here it is used to
remove the hologram after a delay.

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::{call, emit_action};
use serde_json::json;

const HOLOGRAM_ID: i32 = 9001;

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_world_load() {
    let _ = emit_action(&VirtualAction::SpawnTextDisplay {
        target_player: None,
        entity_id: HOLOGRAM_ID,
        uuid: 0x0000_1337_0000_0000_u128 | HOLOGRAM_ID as u128,
        x: 0.5,
        y: 70.0,
        z: 0.5,
        translation_y: 0.0,
        billboard: 1,
        text: "<gradient:#00ff00:#00ffff>Shop</gradient>".to_string(),
        opacity: -1,
        see_through: false,
        shadow: true,
        background: 0,
    });
    let _ = call("schedule_later", json!({
        "plugin": "demo",
        "callback": "quill_on_enable_cleanup",
        "delay_ticks": 100,
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_enable_cleanup() {
    let _ = emit_action(&VirtualAction::DestroyVirtualEntity {
        target_player: None,
        entity_ids: vec![HOLOGRAM_ID],
    });
}

```

The server tick does not re-send a display's metadata, so update it with `UpdateTextDisplay` when its
text changes.

## Sidebar scoreboard

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn sidebar(player: u128, lines: &[&str]) {
    let _ = emit_action(&VirtualAction::SetScoreboardObjective {
        player_uuid: Some(player),
        name: "demo".to_string(),
        title: "Server".to_string(),
        slot: 1,
    });
    for (index, line) in lines.iter().enumerate() {
        let _ = emit_action(&VirtualAction::SetScoreboardScore {
            player_uuid: Some(player),
            objective: "demo".to_string(),
            owner: (*line).to_string(),
            score: (lines.len() - index) as i32,
        });
    }
}
```

`slot` is `0` for the tab list, `1` for the sidebar and `2` for below the name. A score line's owner
is its text; changing the text means removing the old owner with `ResetScoreboardScore` and adding a
new one.

## Chest menu

```rust
use quill_api::item::ItemStack;
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn open_shop(player: u128) {
    let container_id = 10;
    let _ = emit_action(&VirtualAction::OpenScreen {
        player_uuid: player,
        container_id,
        menu_type: 0,
        title: "Shop".to_string(),
    });
    let sword = ItemStack::new(1, 1);
    let _ = emit_action(&VirtualAction::SetContainerSlot {
        player_uuid: player,
        container_id,
        slot: 0,
        item: Some(sword),
    });
}
```

`container_id` is chosen by the plugin; pick a value that does not collide with another plugin's open
menu. `menu_type` is the vanilla menu type id (`0` generic 9x3 container). Use `OpenInputMenu` when
the player should be able to place items into the slots.

## World edit

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn platform(x: i32, y: i32, z: i32) {
    let _ = emit_action(&VirtualAction::FillCuboid {
        min: [x - 2, y, z - 2],
        max: [x + 2, y, z + 2],
        block_state_id: 1,
    });
}
```

For larger edits use `SetBlockBatch` and keep the batch bounded; the bridge applies blocks on the
tick thread.

## Saving and loading a schematic

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn save(min: [i32; 3], max: [i32; 3]) {
    let _ = emit_action(&VirtualAction::SaveSchematic {
        name: "arena".to_string(),
        min,
        max,
    });
}

fn load() {
    let _ = emit_action(&VirtualAction::LoadSpongeSchematic {
        name: "arena".to_string(),
        path: "plugins/demo/arena.schem".to_string(),
    });
}
```

`LoadSpongeSchematic` is an `admin` action; a plugin needs the capability in its manifest.

## Persistent counter

```rust
use quill_guest::call;
use serde_json::json;

fn bump(player: u128) -> u64 {
    let key = format!("deaths:{}", player);
    let previous = call("storage_get", json!({
        "plugin": "demo",
        "key": key,
    }))
    .ok()
    .and_then(|value| value.as_str().and_then(|text| text.parse::<u64>().ok()))
    .unwrap_or(0);
    let next = previous + 1;
    let _ = call("storage_set", json!({
        "plugin": "demo",
        "key": key,
        "value": next.to_string(),
    }));
    next
}
```

`storage_get` returns a string or `null`, so numbers are stored as text and parsed on read.

## Attributes and max health

```rust
use quill_guest::call;
use serde_json::json;

fn raise_max_health(player: u128) {
    let _ = call("set_player_attribute", json!({
        "uuid": player.to_string(),
        "attribute": "minecraft:max_health",
        "value": 40.0,
    }));
    let current = call("get_player_attribute", json!({
        "uuid": player.to_string(),
        "attribute": "max_health",
    }));
}
```

Setting `max_health` clamps current health only when it was above the new maximum. Use
`set_entity_attribute` for a mob by entity id. Base values only; modifiers are not exposed yet.

## Typed command arguments

```rust
quill.register_command("tp", {
    args = {"player", "pos"},
    execute = function(sender, args, typed)
        local target = typed[1]
        local pos = typed[2]
        quill.teleport(target.uuid, pos.x, pos.y, pos.z)
        return "teleported " .. target.name
    end,
})
```

`pos` accepts absolute coordinates or `~` / `~N` relative to a player sender. A bad argument
rejects the command before `execute` runs.

## Handling an inventory click

```lua
function on_inventory_click(uuid, container_id, slot, button, click_type, cursor, current_item)
    if container_id == 0 and slot == 5 and cursor == nil and current_item ~= nil then
        return { cursor = current_item, current_item = nil }
    end
    return false
end
```

Returning a table replaces the cursor/clicked item and skips the vanilla click; `cancelled = true`
cancels it. Cursor replacement works for any container; clicked-item replacement is supported for
the player inventory menu (`container_id == 0`). Open block-container slots are changed with
`SetBlockContainerSlot` / `set_custom_inventory_slot` actions.

## Cancelling an event

```rust
#[unsafe(no_mangle)]
pub extern "C" fn quill_on_block_break(
    uuid_hi: i64,
    uuid_lo: i64,
    x: i32,
    y: i32,
    z: i32,
) -> i32 {
    let _ = (uuid_hi, uuid_lo);
    if y < 64 {
        return 1;
    }
    0
}
```

A non-zero return cancels the event. Events whose table entry returns `()` cannot be cancelled.

## Tab list header and footer

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn tab_list(player: u128) {
    let _ = emit_action(&VirtualAction::SetTabList {
        player_uuid: Some(player),
        header: "<gradient:#ffd700:#ff8c00>Server</gradient>".to_string(),
        footer: "<gray>Play fairly</gray>".to_string(),
    });
    let _ = emit_action(&VirtualAction::SetTitleTimes {
        player_uuid: player,
        fade_in: 10,
        stay: 70,
        fade_out: 20,
    });
}
```

`player_uuid: None` sends the tab list to every online player. `SetTitleTimes` applies to the next
title packet. `OpenBook { player_uuid, hand }` opens the written book in the player's main (`0`) or
off hand (`1`).

## Async HTTP request

```rust
use quill_guest::call;
use serde_json::json;

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_enable() {
    let _ = call("http_get", json!({
        "plugin": "demo",
        "url": "https://example.com/status",
        "callback": "quill_demo_http_done",
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn quill_demo_http_done() {
    let result = call("http_result", json!({
        "plugin": "demo",
        "callback": "quill_demo_http_done",
    }))
    .unwrap_or(serde_json::Value::Null);
    if result.get("ok").and_then(|value| value.as_bool()) == Some(true) {
        let status = result.get("status").and_then(|value| value.as_u64()).unwrap_or(0);
        let body = result.get("body").and_then(|value| value.as_str()).unwrap_or("");
        let _ = quill_guest::emit_action(
            &quill_api::virtual_world::VirtualAction::BroadcastMessage {
                message: format!("http {status}: {body}"),
            },
        );
    }
}
```

`http_get` / `http_post` return immediately and perform the request on a worker thread; the callback
runs on the next server tick after completion. `http_result` removes and returns the stored result,
so call it once per callback. `http_post` takes an optional `body` string and sends it as JSON.
`http_request` is the general form: `method`, `url`, optional `headers` object, optional `body` and
`timeout_ms` (default 10000), same callback and result shape; use it for PUT/DELETE/PATCH or custom
headers.

Any blocking op can be moved off the tick thread the same way with `call_async`:

```rust
use quill_guest::call;
use serde_json::json;

fn query_database() {
    let _ = call("call_async", json!({
        "plugin": "demo",
        "callback": "quill_demo_db_done",
        "op": "sqlite_query",
        "args": { "db": "demo", "sql": "SELECT name FROM players" },
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn quill_demo_db_done() {
    let _ = call("async_result", json!({
        "plugin": "demo",
        "callback": "quill_demo_db_done",
    }));
}
```

`call_async` uses the same callback model and result store as the HTTP ops; `async_result` reads it.
If the host cannot spawn a worker thread, the op runs inline and the callback still fires on the
next tick. `plugin_file_read` / `plugin_file_write` read and write files under
`plugins/data/<plugin>/` (single file name, no slashes or `..`).

## World settings

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

fn arena_settings() {
    let _ = emit_action(&VirtualAction::SetGameRule {
        name: "keepInventory".to_string(),
        value: "true".to_string(),
    });
    let _ = emit_action(&VirtualAction::SetDifficulty { difficulty: 2 });
    let _ = emit_action(&VirtualAction::SetWorldBorder {
        center_x: 0.0,
        center_z: 0.0,
        size: 500.0,
    });
    let _ = emit_action(&VirtualAction::SetSpawnPoint {
        x: 0,
        y: 64,
        z: 0,
        yaw: 0.0,
        pitch: 0.0,
    });
}
```

`SetGameRule` takes the gamerule name and its value as text (`"true"` / `"false"` for boolean rules,
an integer for numeric ones, within the rule's own range). `SetDifficulty` takes 0..=3
(peaceful, easy, normal, hard). `SetWorldBorder` sets the centre and size; an invalid size
(below 1) is ignored. `SetSpawnPoint` writes the active dimension's world spawn and rotation.
All four are `admin` actions.
