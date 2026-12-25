# Inter-plugin API

Plugins can depend on each other, expose named services and fire custom events. The rule is the same
everywhere: work is queued during a callback and handled on a following server tick, so a call never
re-enters the plugin manager from inside a running callback.

## Dependencies

A WASM plugin manifest lists what it needs:

```toml
name = "shop"
version = "1.0.0"
depends = ["economy"]
soft_depends = ["placeholderapi"]
```

- `depends` is hard: if the named plugin is missing at startup the dependent plugin is not loaded and
  a `Missing required dependency` error is logged. The check repeats, so a plugin whose dependency was
  dropped is dropped too.
- `soft_depends` is soft: if the plugin is present it loads before the dependent; if it is absent the
  dependent still loads.
- Dependencies only order loading; they do not grant access. Any plugin can call any registered
  service.
- `/plugin load <name>` refuses a plugin whose hard dependencies are not currently loaded.
- Lua scripts have no manifest and load in directory order; they cannot declare dependencies yet.

## Services

A plugin publishes a named service:

```json
{ "op": "register_service", "args": { "name": "economy", "version": "1.0.0" } }
{ "op": "list_services", "args": {} }
{ "op": "call_service", "args": { "name": "economy", "args": { "player": "..." }, "callback": "quill_shop_balance" } }
```

`register_service` uses the calling plugin's name, which the runtime records around every plugin
callback; an explicit `plugin` argument is only a fallback and is ignored while inside a callback.
A name owned by another plugin is an error. `list_services` returns
`[{ "name", "plugin", "version" }, ...]` sorted by name. `unregister_service` removes a service only
when the calling plugin owns it.

On the provider side, implement `on_service_call(service, args)`:

- Lua: a global function `function on_service_call(service, args)` where `args` is the decoded JSON
  table.
- Rust WASM: export `quill_on_service_call()` with no arguments; read the service name and the JSON
  arguments with `quill_get_event_name` / `quill_get_event_payload`.

The arguments are also seeded into the event context, so `quill_event_get_*` and `quill.event_get`
read them directly. Write the answer with the same context setters:

```rust
#[unsafe(no_mangle)]
pub extern "C" fn quill_on_service_call() {
    let service = quill_guest::event_name().unwrap_or_default();
    if service == "economy" {
        let _ = quill_guest::event_set_i64("balance", 120);
    }
}
```

The caller receives the context as JSON through the usual async result:

```rust
# quill_guest::call("call_service", json!({
#     "name": "economy",
#     "args": { "player": player_uuid.to_string() },
#     "callback": "quill_shop_balance",
# }))?;
let result = quill_guest::call("async_result", json!({
    "plugin": "shop",
    "callback": "quill_shop_balance",
}))?;
let balance = result["result"]["balance"].as_i64();
```

A missing provider is reported as `{ "ok": false, "error": "..." }`; an unknown service name is an
error from `call_service` itself. A provider that registers a service but exports no
`quill_on_service_call` / Lua handler returns the seeded arguments unchanged.

## Custom events

```json
{ "op": "fire_event", "args": { "name": "shop:before_purchase", "payload": { "player": "...", "price": 10 } } }
```

Every plugin receives the event through the existing raw event path:

- WASM: `quill_on_event()` with `quill_get_event_name` / `quill_get_event_payload`.
- Lua: `on_event(name, payload_table)`.

The payload object is seeded into the event context; handlers can read it with `quill_event_get_*`
and write back with `quill_event_set_*` / `quill.event_set`. The final context is the event's
result:

```rust
// listener: reject or change the price
let _ = quill_guest::event_set_bool("cancelled", true);
let _ = quill_guest::event_set_i64("price", 8);
```

The firing plugin may pass a `callback`; it then reads
`{ "ok": true, "result": { ...seed + handler writes... } }` with `async_result`. Without a callback
the event is fire-and-forget and its result is discarded. A handler can set any field, so a
"before" event can veto or adjust an action before the caller performs it.

Events are dispatched to every loaded plugin, in event-priority order, with the same isolation as
other raw events. They run on the server tick thread; a slow handler delays the tick.

## Timing and limits

- `call_service` and `fire_event` return immediately. Requests are processed during the runtime's
  next tick; the callback runs on a following tick after the result is stored.
- One in-flight request per `(plugin, callback)` pair: a second request with the same callback
  overwrites the first result. Use different callback names per request.
- Inside a callback the plugin manager is already locked, which is why calls cannot be synchronous.
  Do the caller's follow-up work in the callback, or pass the result through an event.
- There is no access control: any plugin can call any service and fire any event. Capabilities still
  gate what the guest is allowed to queue (`fx`, `hud`, `player_state`, `world_mutate`, `admin`), but
  they do not gate inter-plugin calls.
- Results are JSON objects of scalar context values (strings, integers, floats, booleans); nested
  values travel as the original JSON payload and are preserved as the result only if the handler
  does not overwrite them.
