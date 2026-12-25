# Quill actions

Every action is a `VirtualAction` variant in `quill-api`. A Rust plugin serializes the variant
with `serde_json` (usually through `quill_guest::emit_action`); Lua passes the same shape as a
table to `quill.action`. The host queues an action and the bridge applies it on the next server
tick, in queue order.

Generated from `crates/quill-api/src/virtual_world.rs` by `python3 tools/quill_docs.py`.
Change the enum or `required_cap()` and regenerate; `python3 tools/quill_docs.py --check` fails
when the files differ.

## JSON conventions

The JSON shape is serde's default enum representation: an object with one key, the variant name,
whose value is an object of the fields below. `Option<T>` fields may be omitted or `null`.

```json
{"SendActionBar": {"player_uuid": "12345678901234567890123456789012", "message": "hello"}}
```

| Rust type | JSON |
| --- | --- |
| `u128` UUID | decimal string (the serialized form); a JSON integer up to `u64::MAX` is also accepted |
| `Option<u128>` | the same, or `null` / omitted |
| `i32`, `u32`, `i64`, `u8`, `i8`, `usize` | JSON number |
| `f32`, `f64` | JSON number |
| `bool` | JSON boolean |
| `String` | JSON string |
| `Vec<T>` | JSON array |
| `[T; N]` | JSON array of `N` values |
| `quill_api::item::ItemStack` | see [types.md](types.md#itemstack) |
| `quill_api::types::BlockPos` | `{ "x": int, "y": int, "z": int }` |
| `Vec<(BlockPos, u32)>` | `[[{"x":..,"y":..,"z":..}, state_id], ...]` |
| `quill_api::types::MerchantOffer` | see [types.md](types.md#merchantoffer) |
| `quill_api::types::GossipType` | `"MajorNegative"`, `"MinorNegative"`, `"MinorPositive"`, `"MajorPositive"` or `"Trading"` |
| `quill_api::virtual_world::VirtualEntity` | see [types.md](types.md#virtualentity) |

`Vec<(String, i32)>` (`enchantments`) is a JSON array of two-element arrays, not objects.

## Client effects (`fx`)

### `SendFakeBlock`

Capability: `fx`

Send a fake block to a specific player (None = all players).

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `x` | `i32` |
| `y` | `i32` |
| `z` | `i32` |
| `block_state_id` | `u32` |

### `SpawnVirtualEntity`

Capability: `fx`

Spawn a client-side only entity.

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity` | `VirtualEntity` |

### `DestroyVirtualEntity`

Capability: `fx`

Remove client-side entity from client view.

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_ids` | `Vec<i32>` |

### `AttachPassengers`

Capability: `fx`

Attach virtual entity as passenger of another entity (e.g. TextDisplay nametag on player).

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `vehicle_entity_id` | `i32` |
| `passenger_entity_ids` | `Vec<i32>` |

### `SpawnTextDisplay`

Capability: `fx`

Spawn a virtual TextDisplay entity with full metadata (translation, billboard, text, opacity, see_through, background).

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `uuid` | `u128` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `translation_y` | `f32` |
| `billboard` | `u8` |
| `text` | `String` |
| `opacity` | `i8` |
| `see_through` | `bool` |
| `shadow` | `bool` |
| `background` | `i32` |

### `UpdateTextDisplay`

Capability: `fx`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `translation_y` | `Option<f32>` |
| `text` | `Option<String>` |
| `opacity` | `Option<i8>` |
| `see_through` | `Option<bool>` |
| `shadow` | `Option<bool>` |
| `background` | `Option<i32>` |

### `TeleportVirtualEntity`

Capability: `fx`

Move a client-side entity.

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `yaw` | `f32` |
| `pitch` | `f32` |

### `SendResourcePack`

Capability: `fx`

Push a server resource pack to client (for Nexo textures, 3D models, glyphs).

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `url` | `String` |
| `hash` | `String` |
| `required` | `bool` |
| `prompt` | `Option<String>` |

### `DrawMap`

Capability: `fx`

Draw pixel updates to a Minecraft Filled Map (ImageOnMap, custom mini-maps).

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `map_id` | `i32` |
| `start_x` | `u8` |
| `start_y` | `u8` |
| `width` | `u8` |
| `height` | `u8` |
| `colors` | `Vec<u8>` |

### `PlaySound`

Capability: `fx`

Play a sound at location.

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `sound` | `String` |
| `category` | `i32` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `volume` | `f32` |
| `pitch` | `f32` |

### `SpawnParticle`

Capability: `fx`

Spawn particle effect.

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `particle_id` | `i32` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `offset_x` | `f32` |
| `offset_y` | `f32` |
| `offset_z` | `f32` |
| `count` | `i32` |
| `speed` | `f32` |

### `SpawnItemDisplay`

Capability: `fx`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `uuid` | `u128` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `item` | `quill_api::item::ItemStack` |
| `translation` | `[f32; 3]` |
| `scale` | `[f32; 3]` |
| `left_rotation` | `[f32; 4]` |
| `interpolation_duration` | `i32` |

### `UpdateDisplayTransform`

Capability: `fx`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `translation` | `[f32; 3]` |
| `scale` | `[f32; 3]` |
| `left_rotation` | `[f32; 4]` |
| `interpolation_duration` | `i32` |

### `SpawnVirtualPlayer`

Capability: `fx`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `uuid` | `u128` |
| `name` | `String` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `yaw` | `f32` |
| `pitch` | `f32` |

## HUD and screens (`hud`)

### `SendTitle`

Capability: `hud`

Send Title & Subtitle.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `title` | `String` |
| `subtitle` | `Option<String>` |

### `SendActionBar`

Capability: `hud`

Send Action Bar message.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `message` | `String` |

### `OpenScreen`

Capability: `hud`

Open a container GUI for a player (Chest GUI, Shop, Menu).

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `container_id` | `i32` |
| `menu_type` | `i32` |
| `title` | `String` |

### `ShowBossBar`

Capability: `hud`

Show or create a BossBar at the top of the client screen.

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `bar_id` | `u128` |
| `title` | `String` |
| `progress` | `f32` |
| `color` | `i32` |
| `overlay` | `i32` |

### `UpdateBossBar`

Capability: `hud`

Update existing BossBar progress (0.0 to 1.0).

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `bar_id` | `u128` |
| `progress` | `f32` |

### `RemoveBossBar`

Capability: `hud`

Remove BossBar.

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `bar_id` | `u128` |

### `SetScoreboardObjective`

Capability: `hud`

Set or create a Scoreboard objective (slot 0: list/TAB, 1: sidebar, 2: below name).

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `name` | `String` |
| `title` | `String` |
| `slot` | `i32` |

### `SetScoreboardScore`

Capability: `hud`

Set a line / score on an objective.

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `objective` | `String` |
| `owner` | `String` |
| `score` | `i32` |

### `ResetScoreboardScore`

Capability: `hud`

Reset/remove a score line.

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `objective` | `Option<String>` |
| `owner` | `String` |

### `SetScoreboardTeam`

Capability: `hud`

Configure a Scoreboard team (TAB colors, prefix, suffix, collision rules).

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `name` | `String` |
| `prefix` | `Option<String>` |
| `suffix` | `Option<String>` |
| `color` | `Option<i32>` |
| `players` | `Vec<String>` |

### `SendToast`

Capability: `hud`

Display an Advancement Toast popup in the top-right corner of the client screen.

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `title` | `String` |
| `description` | `String` |
| `icon_item_id` | `u32` |
| `frame` | `i32, // 0 = task, 1 = challenge, 2 = goal` |

### `SendMessage`

Capability: `hud`

Send a chat or system message to a specific player (None = broadcast to all online players).

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `message` | `String` |

### `OpenMerchant`

Capability: `hud`

Open a merchant / villager trading window for a player.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `title` | `String` |
| `offers` | `Vec<quill_api::types::MerchantOffer>` |
| `level` | `i32` |
| `xp` | `i32` |

### `OpenInputMenu`

Capability: `hud`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `rows` | `u8` |
| `title` | `String` |
| `items` | `Vec<Option<quill_api::item::ItemStack>>` |
| `input_start` | `usize` |
| `input_end` | `usize` |

### `CloseMenu`

Capability: `hud`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |

### `BroadcastMessage`

Capability: `hud`

| Field | Type |
| --- | --- |
| `message` | `String` |

### `SetTitleTimes`

Capability: `hud`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `fade_in` | `i32` |
| `stay` | `i32` |
| `fade_out` | `i32` |

### `SetTabList`

Capability: `hud`

| Field | Type |
| --- | --- |
| `player_uuid` | `Option<u128>` |
| `header` | `String` |
| `footer` | `String` |

### `OpenBook`

Capability: `hud`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `hand` | `i32` |

## Player state (`player_state`)

### `TeleportPlayer`

Capability: `player_state`

Teleport an actual player.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `yaw` | `f32` |
| `pitch` | `f32` |

### `SetPlayerGameMode`

Capability: `player_state`

Change player game mode (0: survival, 1: creative, 2: adventure, 3: spectator).

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `game_mode` | `i32` |

### `SetPlayerFlying`

Capability: `player_state`

Toggle player flying.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `flying` | `bool` |

### `SetContainerSlot`

Capability: `player_state`

Set a slot in an opened container.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `container_id` | `i32` |
| `slot` | `i16` |
| `item` | `Option<quill_api::item::ItemStack>` |

### `GiveItem`

Capability: `player_state`

Give an item directly to a player's inventory.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `item` | `quill_api::item::ItemStack` |

### `SendPluginMessage`

Capability: `player_state`

Send plugin message over custom channel (BungeeCord / Velocity proxy channel).

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `channel` | `String` |
| `data` | `Vec<u8>` |

### `SetPlayerHealth`

Capability: `player_state`

Set player health and food stats.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `health` | `f32` |
| `food` | `i32` |
| `saturation` | `f32` |

### `SetPlayerAttribute`

Capability: `player_state`

Set a player's attribute base value (e.g. minecraft:max_health) and sync it to clients.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `attribute` | `String` |
| `value` | `f64` |

### `SetPlayerCursor`

Capability: `player_state`

Set the item a player carries on the menu cursor.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `item` | `Option<quill_api::item::ItemStack>` |

### `SetPlayerVelocity`

Capability: `player_state`

Set player velocity / motion vector.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `vx` | `f64` |
| `vy` | `f64` |
| `vz` | `f64` |

### `SetPlayerInventorySlot`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `slot` | `i32` |
| `item` | `Option<quill_api::item::ItemStack>` |

### `AddPotionEffect`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `target_player` | `u128` |
| `effect` | `String` |
| `duration_ticks` | `i32` |
| `amplifier` | `i32` |

### `ClearPotionEffects`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `target_player` | `u128` |

### `GiveExperience`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `target_player` | `u128` |
| `amount` | `i32` |

### `SetFoodLevel`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `target_player` | `u128` |
| `food_level` | `i32` |

### `TeleportPlayerWorld`

Capability: `player_state`

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `world` | `String` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `yaw` | `f32` |
| `pitch` | `f32` |

## World and entity mutation (`world_mutate`)

### `SetWorldBlock`

Capability: `world_mutate`

Modify real block in the server world.

| Field | Type |
| --- | --- |
| `x` | `i32` |
| `y` | `i32` |
| `z` | `i32` |
| `block_state_id` | `u32` |

### `SetCustomBlock`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `x` | `i32` |
| `y` | `i32` |
| `z` | `i32` |
| `name` | `String` |

### `SetBlockBatch`

Capability: `world_mutate`

Batch modification of real blocks in the server world (WorldEdit / FAWE / Schematic).

| Field | Type |
| --- | --- |
| `blocks` | `Vec<(quill_api::types::BlockPos, u32)>` |

### `CreateExplosion`

Capability: `world_mutate`

Trigger an explosion.

| Field | Type |
| --- | --- |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `power` | `f32` |
| `fire` | `bool` |

### `SetWeather`

Capability: `world_mutate`

Set world weather.

| Field | Type |
| --- | --- |
| `raining` | `bool` |
| `thundering` | `bool` |

### `SetTime`

Capability: `world_mutate`

Set world time of day.

| Field | Type |
| --- | --- |
| `time` | `i64` |

### `SetVillagerGossip`

Capability: `world_mutate`

Adjust a villager's gossip / reputation towards a specific player.

| Field | Type |
| --- | --- |
| `villager_entity_id` | `i32` |
| `player_uuid` | `u128` |
| `gossip_type` | `quill_api::types::GossipType` |
| `value` | `i32` |

### `SpawnEntity`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `kind` | `String` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |

### `DropItem`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `item` | `quill_api::item::ItemStack` |

### `SummonEntity`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `kind` | `String` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `nbt` | `Option<String>` |

### `MobNavigate`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |
| `reach` | `i32` |
| `speed` | `f64` |

### `MobFollow`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `target_entity_id` | `i32` |
| `speed` | `f64` |

### `MobStop`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |

### `MobLookAt`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `x` | `f64` |
| `y` | `f64` |
| `z` | `f64` |

### `MobAttack`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `target_entity_id` | `i32` |

### `SetEntityRotation`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `yaw` | `f32` |
| `pitch` | `f32` |

### `SetEntityAttribute`

Capability: `world_mutate`

Set an entity's attribute base value (e.g. minecraft:max_health) and sync it to clients.

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `attribute` | `String` |
| `value` | `f64` |

### `MergeEntityNbt`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `nbt` | `String` |

### `RemoveEntity`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |

### `SetBlockEntityNbt`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `pos` | `[i32; 3]` |
| `nbt` | `String` |

### `DamageEntity`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `entity_id` | `i32` |
| `amount` | `f32` |

### `SetEntityEquipment`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `slot` | `u8` |
| `item` | `Option<quill_api::item::ItemStack>` |

### `SetEntityInvisible`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `target_player` | `Option<u128>` |
| `entity_id` | `i32` |
| `invisible` | `bool` |

### `FillCuboid`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `min` | `[i32; 3]` |
| `max` | `[i32; 3]` |
| `block_state_id` | `u32` |

### `SetSignLines`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `pos` | `[i32; 3]` |
| `lines` | `[String; 4]` |

### `SetBlockContainerSlot`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `pos` | `[i32; 3]` |
| `slot` | `usize` |
| `item` | `Option<quill_api::item::ItemStack>` |

### `SaveSchematic`

Capability: `world_mutate`

| Field | Type |
| --- | --- |
| `name` | `String` |
| `min` | `[i32; 3]` |
| `max` | `[i32; 3]` |

## Administration (`admin`)

### `KickPlayer`

Capability: `admin`

Disconnect a player with a custom reason.

| Field | Type |
| --- | --- |
| `player_uuid` | `u128` |
| `reason` | `String` |

### `RunConsoleCommand`

Capability: `admin`

| Field | Type |
| --- | --- |
| `command` | `String` |

### `LoadSpongeSchematic`

Capability: `admin`

| Field | Type |
| --- | --- |
| `name` | `String` |
| `path` | `String` |

### `SetGameRule`

Capability: `admin`

| Field | Type |
| --- | --- |
| `name` | `String` |
| `value` | `String` |

### `SetDifficulty`

Capability: `admin`

| Field | Type |
| --- | --- |
| `difficulty` | `i32` |

### `SetWorldBorder`

Capability: `admin`

| Field | Type |
| --- | --- |
| `center_x` | `f64` |
| `center_z` | `f64` |
| `size` | `f64` |

### `SetSpawnPoint`

Capability: `admin`

| Field | Type |
| --- | --- |
| `x` | `i32` |
| `y` | `i32` |
| `z` | `i32` |
| `yaw` | `f32` |
| `pitch` | `f32` |

## Examples

Give an item:

```json
{"GiveItem":{"player_uuid":"12345678901234567890123456789012","item":{"item_id":1,"count":1,"custom_name":"<gold>Sword</gold>","lore":[],"custom_model_data":null,"item_model":null,"unbreakable":false,"enchantments":[["minecraft:sharpness",5]]}}}
```

Spawn a hologram:

```json
{"SpawnTextDisplay":{"target_player":null,"entity_id":9001,"uuid":"12345678901234567890123456789012","x":0.5,"y":70.0,"z":0.5,"translation_y":0.0,"billboard":1,"text":"<gold>Shop</gold>","opacity":-1,"see_through":false,"shadow":true,"background":0}}
```

Open a menu and fill one slot:

```json
{"OpenScreen":{"player_uuid":"12345678901234567890123456789012","container_id":10,"menu_type":0,"title":"Shop"}}
{"SetContainerSlot":{"player_uuid":"12345678901234567890123456789012","container_id":10,"slot":0,"item":{"item_id":1,"count":1,"custom_name":null,"lore":[],"custom_model_data":null,"item_model":null,"unbreakable":false}}}
```

Fill a region and batch-set blocks:

```json
{"FillCuboid":{"min":[-2,64,-2],"max":[2,64,2],"block_state_id":1}}
{"SetBlockBatch":{"blocks":[[{"x":0,"y":64,"z":0},1],[{"x":1,"y":64,"z":0},1]]}}
```
