# Capabilities and permissions

## The five capabilities

Every `VirtualAction` reports one capability through `required_cap()`:

| Capability | Covers |
| --- | --- |
| `fx` | `SendFakeBlock`, `SpawnVirtualEntity`, `DestroyVirtualEntity`, `AttachPassengers`, `SpawnTextDisplay`, `UpdateTextDisplay`, `TeleportVirtualEntity`, `SendResourcePack`, `DrawMap`, `PlaySound`, `SpawnParticle`, `SpawnItemDisplay`, `UpdateDisplayTransform`, `SpawnVirtualPlayer` |
| `hud` | `SendTitle`, `SetTitleTimes`, `SendActionBar`, `SetTabList`, `OpenBook`, `OpenScreen`, `ShowBossBar`, `UpdateBossBar`, `RemoveBossBar`, `SetScoreboardObjective`, `SetScoreboardScore`, `ResetScoreboardScore`, `SetScoreboardTeam`, `SendToast`, `SendMessage`, `OpenMerchant`, `OpenInputMenu`, `CloseMenu`, `BroadcastMessage` |
| `player_state` | `TeleportPlayer`, `SetPlayerGameMode`, `SetPlayerFlying`, `SetContainerSlot`, `GiveItem`, `SendPluginMessage`, `SetPlayerHealth`, `SetPlayerAttribute`, `SetPlayerCursor`, `SetPlayerVelocity`, `SetPlayerInventorySlot`, `AddPotionEffect`, `ClearPotionEffects`, `GiveExperience`, `SetFoodLevel`, `TeleportPlayerWorld` |
| `world_mutate` | `SetWorldBlock`, `SetCustomBlock`, `SetBlockBatch`, `CreateExplosion`, `SetWeather`, `SetTime`, `SetVillagerGossip`, `SpawnEntity`, `DropItem`, `SummonEntity`, `MobNavigate`, `MobFollow`, `MobStop`, `MobLookAt`, `MobAttack`, `SetEntityRotation`, `SetEntityAttribute`, `MergeEntityNbt`, `RemoveEntity`, `SetBlockEntityNbt`, `DamageEntity`, `SetEntityEquipment`, `SetEntityInvisible`, `FillCuboid`, `SetSignLines`, `SetBlockContainerSlot`, `SaveSchematic` |
| `admin` | `KickPlayer`, `RunConsoleCommand`, `LoadSpongeSchematic`, `SetGameRule`, `SetDifficulty`, `SetWorldBorder`, `SetSpawnPoint` |

`Capability::ALL` is the five in that order; `Capability::as_str()` gives the manifest spelling.

## Granting capabilities

A plugin manifest's optional `capabilities` field lists what the plugin may use:

```toml
capabilities = ["fx", "hud"]
```

The capability is recorded when the plugin is loaded (`scan_plugins_dir`, async load and `/plugin
load`) and checked when the server drains the action queue, before the action reaches the match in
`quill_bridge.rs`:

- The plugin that sent the action must have the action's capability.
- A denied action is dropped and a warning names the plugin and the capability.
- The rest of the action queue for that tick still runs.

## Defaults and failure modes

- **No `capabilities` key** means the plugin is trusted with every capability. Manifests written
  before capabilities existed keep working.
- **An unknown capability name** (`["fx", "hudx"]`) fails the manifest parse; the plugin is recorded
  with an empty capability list, so every action is denied. This is fail-closed on purpose.
- **`capabilities = []`** grants nothing.
- **A Lua script** has no manifest and is trusted with everything.
- **A missing plugin entry** (an action whose plugin is not in the registry) is treated as trusted,
  because the registration and the action may come from different load paths.

## Which actions are checked

Every action queued while a plugin's callback runs is checked. The runtime sets the current plugin
around each plugin call (events, commands, scheduled callbacks, raw events, custom block/entity
ticks), and the queue records that name for both the generic and the typed helpers:

- Rust: `quill_guest::emit_action(&action)` -> `quill_action(json)` host function.
- Lua: `quill.action(table)`.
- Typed helpers (`quill.send_action_bar`, `quill_send_fake_block`, ...) and any helper the host
  exposes to the plugin.

Actions pushed by the host itself, outside any plugin call, have no plugin name and are not checked.

## What capabilities are not

- They are a plugin-level gate, not a player permission system. Player permissions live in
  `permissions.json` and are exposed to plugins through `has_permission`.
- They do not limit the size of a batch, the depth of a path or the count of entity actions. A plugin
  with `world_mutate` can still queue a `FillCuboid` large enough to slow a tick; that guard belongs
  in the bridge and is not part of this mechanism yet.
- They do not stop `RunConsoleCommand` from running privileged console commands once `admin` is
  granted.
- They are per category on purpose: one grant covers a group, so adding a new action to an existing
  category does not need a permission update.

## Changing grants

Edit `plugins/<name>.toml` and run `/plugin reload` (or restart). The capability registry is updated
on both the startup scan and the load path.
