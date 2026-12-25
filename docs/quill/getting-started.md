# Getting started

## Layout on the server

| Path | Contents |
| --- | --- |
| `plugins/<name>.wasm` | Compiled WASM plugin |
| `plugins/<name>.toml` | Its manifest; the stem must match the `.wasm` file |
| `scripts/<name>.lua` | Standalone Lua plugin |
| `scripts/<name>/init.lua` or `scripts/<name>/main.lua` | Multi-file Lua plugin |
| `plugins/<name>/...` | Data files a plugin reads and writes through the file ops |

Plugins load at startup. The server commands load and reload them while it runs:

```
/plugin load <name>
/plugin reload
```

## A Rust WASM plugin

### Cargo project

```toml
[package]
name = "hint"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
quill-api = { path = "../quillmc/crates/quill-api" }
quill-guest = { path = "../quillmc/crates/quill-guest" }
serde_json = "1"

[profile.release]
opt-level = "s"
lto = true
```

Build for the WASM target the host runs (wasmi):

```sh
cargo build --release --target wasm32-unknown-unknown
```

Copy `target/wasm32-unknown-unknown/release/hint.wasm` and a `hint.toml` next to it into the server's
`plugins/` directory.

### First plugin

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::{call, emit_action};
use serde_json::json;

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_enable() {
    let _ = emit_action(&VirtualAction::BroadcastMessage {
        message: "hint plugin ready".to_string(),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn quill_on_player_join(uuid_hi: i64, uuid_lo: i64) {
    let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
    let position = call("get_player_position", json!({ "uuid": uuid.to_string() }))
        .ok()
        .and_then(|value| value.get("y").and_then(|y| y.as_f64()))
        .unwrap_or(64.0);
    let _ = emit_action(&VirtualAction::SendMessage {
        player_uuid: Some(uuid),
        message: format!("Welcome, you are at y={position}"),
    });
    let _ = call("storage_set", json!({
        "plugin": "hint",
        "key": "last_join",
        "value": uuid.to_string(),
    }));
}
```

Events receive plain WASM types: two `i64`s for a UUID (`hi`, `lo`), `i32`/`f64` for positions and
counts, `f32` for health and velocity. Return `1` from an event that can be cancelled to cancel it
(`0` to continue). See [events.md](events.md) for every signature.

### Manifest

```toml
name = "hint"
version = "0.1.0"
author = "you"
description = "Welcome messages"
depends = []
soft_depends = []
commands = []
command_args = { hint = ["string"] }
capabilities = ["hud", "player_state"]
```

| Field | Meaning |
| --- | --- |
| `name` | Plugin name; the string action attribution and the capability registry use |
| `version` | Free text, shown in logs |
| `author`, `description` | Free text |
| `depends`, `soft_depends` | Other plugin names; hard dependencies order loading and fail the load when missing |
| `commands` | Command names the plugin registers |
| `command_args` | Optional map from command name to its typed argument list (`"string"`, `"int"`, `"float"`, `"bool"`, `"player"`, `"entity"`, `"pos"`); see [types.md](types.md#command-arguments) |
| `capabilities` | Capabilities the plugin may use; absent means all (see [capabilities.md](capabilities.md)) |
| `[event_priorities]` | Map of event name to a priority number, used to order event handlers |

Dependencies are enforced for WASM plugins at startup and on `/plugin load`: a missing hard
dependency logs `Missing required dependency` and skips the plugin (including plugins that depend on
it), while a soft dependency only orders the load when present. Services and custom events for
plugins that talk to each other are covered in [plugin-api.md](plugin-api.md).

## A Lua plugin

```lua
function on_enable()
    quill.broadcast_chat("hint plugin ready")
end

function on_player_join(player_uuid, name)
    quill.send_message(player_uuid, "Welcome, " .. name)
end

quill.register_command("hint", {
    description = "Show a hint",
    usage = "/hint <text>",
    args = {"string"},
    execute = function(sender, args, typed)
        if #args == 0 then
            return "usage: /hint <text>"
        end
        quill.send_action_bar(sender.uuid, table.concat(args, " "))
        return "sent"
    end,
})
```

Lua event handlers are global functions named `on_<event>`; the raw event bus calls `on_event(name,
payload_table)`. See [lua.md](lua.md) for the library and the event table shapes.

## Sending actions

```rust
use quill_api::virtual_world::VirtualAction;
use quill_guest::emit_action;

let _ = emit_action(&VirtualAction::SendActionBar {
    player_uuid: player_uuid,
    message: "hello".to_string(),
});
```

Actions apply on the next server tick, in the order they were queued. To change several things in one
tick, queue several actions; the host drains the queue once.

UUID fields serialize as decimal strings; the same string is what Lua passes for `player_uuid` and
what `quill.action` expects. See [types.md](types.md) for the nested JSON shapes.

The runtime attributes every action queued during a plugin callback to that plugin, whether it was
sent through `emit_action`, `quill.action` or a typed helper. The host checks the plugin's manifest
capabilities before applying it. Actions that the host itself queues outside a plugin call are not
attributed and are not checked.

## Reading state and calling ops

```rust
use quill_guest::call;
use serde_json::json;

let position = call("get_player_position", json!({ "uuid": player_uuid.to_string() }))?;
let block = call("get_block", json!({ "x": 1, "y": 64, "z": 2 }))?;
let entities = call("list_entities", ())?;
```

A failed op returns an error string (the host sends `{"ok": false, "error": "..."}` and the guest
helper turns it into `Err`). Check the available ops at startup with `quill_guest::list_ops()` or
`quill.list_ops()`.

## Version matching

`quill-api::virtual_world::ACTION_SCHEMA_VERSION` is the `VirtualAction` wire version; the guest helper
exposes it as `quill_guest::schema_version()`. When the server's `quill-api` changes, rebuild the
plugin. A plugin built against a different enum version may serialize fields the host ignores or
reject.

## Next

- [actions.md](actions.md): the full action reference.
- [api-ops.md](api-ops.md): op arguments and results.
- [events.md](events.md): event exports and signatures.
- [examples.md](examples.md): complete recipes.
