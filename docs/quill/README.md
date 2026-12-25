# Quill plugin API

Quill lets Lua scripts and Rust WASM plugins drive a Horizon server: HUD, client-side entities,
player state, world blocks, entities, schematics, commands, events, storage and more.

This folder is the plugin developer's documentation. It lives outside `docs/api/` because Quill has
its own lifecycle, its own ABI and its own versioning; the [Horizon APIs index](../api/README.md)
points here.

## Where the code is

| Part | Crate | Owns |
| --- | --- | --- |
| API types | [`quill-api`](../../crates/quill-api) | `VirtualAction`, `ItemStack`, events, commands, placeholders, permissions, `Capability`, `ACTION_SCHEMA_VERSION` |
| Guest helpers | [`quill-guest`](../../crates/quill-guest) | `emit_action`, `call`, `list_ops`, `schema_version` for Rust WASM plugins |
| Runtime | [`quill-runtime`](../../crates/quill-runtime) | Lua and WASM hosts, the action queue, the op registry, the capability registry, loading, commands |
| Bridge | [`quill_bridge.rs`](../../crates/horizon-client/src/game/quill_bridge.rs) | drains queued actions each server tick and applies them to the game |

## The model

A plugin can do three things:

- **React** to events. WASM exports `quill_on_*` functions; Lua defines global `on_*` functions and
  registers commands with `quill.register_command`.
- **Read** state through ops. `quill_call(op, args)` in WASM and `quill.call(op, args)` in Lua run an
  op and return JSON. `quill_list_ops()` / `quill.list_ops()` list the ops and actions the running
  host knows.
- **Change** the game by queueing `VirtualAction`s. `quill_action(json)` (WASM), `quill.action(table)`
  (Lua) or `quill_guest::emit_action(&action)` (Rust) enqueue an action; the server applies the queue
  on its next tick, in order.
- **Talk to other plugins** by registering/ calling services (`register_service`, `call_service`) or
  firing custom events (`fire_event`). See [plugin-api.md](plugin-api.md).

There is no per-action host binding to add for a plugin. The three generic entry points above cover
every `VirtualAction` and every op the host implements. A capability the host does not implement
still needs a host change; see **Not there yet**.

## Permissions and capabilities

Each `VirtualAction` belongs to one capability: `fx`, `hud`, `player_state`, `world_mutate` or
`admin`. A WASM plugin's manifest may list the capabilities it needs. Actions queued during a plugin
callback carry the plugin's name, and the bridge drops actions whose capability the manifest did not
grant. A manifest without `capabilities` grants everything. See
[capabilities.md](capabilities.md).

## Documents

| File | What is in it |
| --- | --- |
| [getting-started.md](getting-started.md) | Build and install a Rust WASM or Lua plugin, manifest fields, directory layout, first plugin |
| [actions.md](actions.md) | Every `VirtualAction`, its capability and its fields (generated) |
| [api-ops.md](api-ops.md) | Every `quill_call` op with its arguments, defaults and result (generated) |
| [events.md](events.md) | Every `quill_on_*` export with its signature and return convention (generated) |
| [types.md](types.md) | JSON shapes of `ItemStack`, `BlockPos`, `MerchantOffer`, `GossipType`, `VirtualEntity` and UUID fields |
| [capabilities.md](capabilities.md) | Capability model, manifest grants, fail-closed behaviour, limits |
| [abi.md](abi.md) | The raw WASM ABI, string and UUID conventions, generic and typed bindings, `quill-guest` |
| [lua.md](lua.md) | The Lua `quill` library with parameters and returns, Lua event parameters (generated) |
| [examples.md](examples.md) | Working recipes: hologram, scoreboard, menu, schematic, timer, storage |
| [plugin-api.md](plugin-api.md) | Dependencies, services, custom events and the async request/result contract between plugins |

## Stability

Quill is a preview API. The action set, capability set and op names can change. `ACTION_SCHEMA_VERSION`
makes a guest/host mismatch visible, it does not promise compatibility. Pin `quill-api` to the server
version and rebuild a plugin's `.wasm` when it changes.

## Not there yet

- A new action, op or event field still needs a host change (`quill-api` + `quill_bridge.rs` or
  `quill-runtime`).
- Attribute actions set base values only; adding/removing modifiers is not exposed yet.
- **No guest-created threads.** The WASM/Lua sandbox runs plugin callbacks on the server tick thread;
  there is no WASM threads/shared memory and no API to move guest code to another thread. Host-managed
  async exists for delays (`schedule_async_later`), arbitrary ops on a worker thread (`call_async`
  with a callback) and HTTP (`http_get` / `http_post` with a callback). `call_async` falls back to
  running inline when the host cannot spawn a thread. TCP and SQLite ops are blocking with a timeout;
  wrap them in `call_async` to keep the tick free.
- **No custom block entity type or custom menu type.** Custom blocks and entities register over a
  vanilla block state or base entity and are driven by hooks; custom containers use vanilla menu
  types and plugin-owned slot contents.
- **Partial Paper parity:** a full Adventure-style component API, some events, JDBC drivers,
  config-file APIs and a Java plugin ecosystem are not part of Quill.
- **Inventory results:** click/drag events expose the cursor and the clicked item and can replace
  them (or cancel), but they do not run the vanilla click on top of a replaced result. Changing a
  slot of an open block-container menu is still done with actions (`SetBlockContainerSlot`,
  `set_custom_inventory_slot`).
- Entity, inventory and block-entity snapshots are rebuilt every tick whenever any plugin is loaded.
- Read-heavy plugins should poll the ops they need and keep their own cache rather than assume a
  subscription model.

## Keeping the reference in sync

`actions.md`, `events.md`, `api-ops.md` and `lua.md` are generated by `tools/quill_docs.py` from the
`quill-api`, `quill-runtime` and Lua host sources: the action enum and `required_cap()`, the
`quill_on_*` signatures, the `api_call` arms with their argument keys, the `quill_table.set` entries
and the Lua event handlers. Run `python3 tools/quill_docs.py` after changing those sources;
`python3 tools/quill_docs.py --check` fails when a file is out of date. The script refuses to write
when an op exists in `api_call` without a description (or the reverse).

`types.md`, `capabilities.md`, `getting-started.md`, `abi.md` and `examples.md` are hand-written.
