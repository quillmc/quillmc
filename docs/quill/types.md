# JSON types

The action and op payloads share a small set of `quill-api` types. Their JSON shape is serde's
default representation.

## ItemStack

Used by `GiveItem`, `SetContainerSlot`, `SetBlockContainerSlot`, `SetPlayerInventorySlot`,
`SetEntityEquipment`, `DropItem`, `SpawnItemDisplay`, `OpenInputMenu`, `MerchantOffer` and the
inventory ops.

| Field | Type | Default | Notes |
| --- | --- | --- | --- |
| `item_id` | integer | required | Numeric item id, not a namespaced string |
| `count` | integer | required | |
| `custom_name` | string or `null` | `null` | MiniMessage / hex formatting |
| `lore` | array of strings | `[]` | One line per entry |
| `custom_model_data` | integer or `null` | `null` | Legacy CMD |
| `item_model` | string or `null` | `null` | Modern item model id |
| `unbreakable` | boolean | required | |
| `enchantments` | array of `[name, level]` | `[]` | Array pairs, not objects |
| `custom_data` | any JSON | `null` | Arbitrary component data |
| `component_blob` | array of byte numbers | `null` | Raw component payload; not base64 |

```json
{
  "item_id": 1,
  "count": 1,
  "custom_name": "<gold>Ruby Sword</gold>",
  "lore": ["<gray>A fine blade</gray>"],
  "custom_model_data": 10001,
  "item_model": "nexo:ruby_sword",
  "unbreakable": true,
  "enchantments": [["minecraft:sharpness", 5]],
  "custom_data": { "tier": 3 },
  "component_blob": null
}
```

Fields with a default may be omitted; `item_id`, `count` and `unbreakable` in practice should be
present, because a missing required field fails deserialization.

In Rust, `ItemStack::new(item_id, count)` fills the rest with defaults.

## BlockPos

```json
{ "x": 0, "y": 64, "z": 0 }
```

Used by `SetBlockBatch`, whose field is an array of `[BlockPos, state_id]` pairs:

```json
{
  "SetBlockBatch": {
    "blocks": [
      [{ "x": 0, "y": 64, "z": 0 }, 1],
      [{ "x": 1, "y": 64, "z": 0 }, 1]
    ]
  }
}
```

## MerchantOffer

Used by `OpenMerchant.offers`.

| Field | Type | Notes |
| --- | --- | --- |
| `cost_a` | `ItemStack` | First cost |
| `cost_b` | `ItemStack` or `null` | Optional second cost |
| `result` | `ItemStack` | What the player receives |
| `uses` | integer | Trades already used |
| `max_uses` | integer | Limit before the offer is disabled |
| `xp` | integer | Experience granted |
| `special_price` | integer | Price adjustment |
| `price_multiplier` | number | Multiplier applied to demand |
| `demand` | integer | Current demand |

```json
{
  "cost_a": { "item_id": 264, "count": 1, "custom_name": null, "lore": [], "custom_model_data": null, "item_model": null, "unbreakable": false },
  "cost_b": null,
  "result": { "item_id": 1, "count": 1, "custom_name": null, "lore": [], "custom_model_data": null, "item_model": null, "unbreakable": false },
  "uses": 0,
  "max_uses": 64,
  "xp": 1,
  "special_price": 0,
  "price_multiplier": 0.05,
  "demand": 0
}
```

`MerchantOffer::new(cost, result)` fills the trailing fields.

## GossipType

One of the strings:

- `"MajorNegative"`
- `"MinorNegative"`
- `"MinorPositive"`
- `"MajorPositive"`
- `"Trading"`

## VirtualEntity

Used by `SpawnVirtualEntity.entity` and `SpawnVirtualPlayer` (the latter has its own fields).

| Field | Type | Notes |
| --- | --- | --- |
| `entity_id` | integer | Client-side entity id; must not collide with another plugin's |
| `entity_type_id` | integer | Vanilla entity type id |
| `uuid` | UUID string | `VirtualEntity::new` derives `0x1337... | id` |
| `x`, `y`, `z` | number | |
| `yaw`, `pitch` | number | |
| `custom_name` | string or `null` | |
| `invisible` | boolean | |
| `glowing` | boolean | |

```json
{
  "entity_id": 9001,
  "entity_type_id": 1,
  "uuid": "12345678901234567890123456789012",
  "x": 0.5,
  "y": 70.0,
  "z": 0.5,
  "yaw": 0.0,
  "pitch": 0.0,
  "custom_name": null,
  "invisible": false,
  "glowing": true
}
```

`VirtualEntity::new(entity_id, entity_type_id, x, y, z)` sets the UUID and the last three fields.

## Command arguments

A typed command argument is one of `string`, `integer`, `float`, `bool`, `player`, `entity` or
`block_pos` (aliases `pos`, `coordinate`, `coords`). A `block_pos` consumes three command tokens and
accepts absolute numbers and `~` / `~N` relative to a player sender. Parsed values passed to a
handler:

| Type | JSON / Lua value |
| --- | --- |
| string | string |
| integer | integer |
| float | number |
| bool | boolean |
| player | `{"uuid": "decimal UUID", "name": "..."}` |
| entity | `{"id": int, "kind": "minecraft:..."}` |
| block_pos | `{"x": int, "y": int, "z": int}` |

A player argument accepts an online player's name, a UUID or `@s`/`@p`; an entity argument accepts
an entity id, an online player's name or UUID, or `@s`/`@p`. Missing, invalid or extra arguments
reject the command before its handler runs.

## UUID fields

A UUID is a `u128`. Actions serialize it as a decimal string; JSON input accepts that string, or an
integer up to `u64::MAX`. A larger bare integer is rejected: deserializing through `serde_json`'s
untyped path would round it through `f64` and lose the low bits. Always send the decimal string.

Ops accept a decimal UUID string or an integer up to `u64::MAX`; `api_uuid` parses the string form.
