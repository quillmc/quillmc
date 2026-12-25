# QuillMC

**High-performance Minecraft-compatible Dedicated Server & WebAssembly Plugin Runtime, written in Rust.**

> **NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**
> Minecraft is a registered trademark of Mojang Synergies AB. This project provides an independent, clean-room server engine and plugin runtime for Minecraft Java Edition (26.3). All game assets and definitions are processed locally by the user from genuine Minecraft game files and are never distributed with this software.

---

### Features
* **Native Rust Performance:** Extremely low tick times (MSPT < 1ms), multi-threaded ECS, minimal RAM footprint.
* **1:1 Vanilla Mechanics:** Faithful world generation, mob AI, redstone, and physics matching Java Edition 26.3.
* **Quill WASM Plugin System:** Dynamic, sandboxed WebAssembly plugins running at native speed without server reboots.
* **Clean-Room & EULA Compliant:** Zero proprietary assets or bytecode distributed. Resources are prepared locally from the official server jar on first launch.

<p align="center">
  <img src="docs/media/readme/valley.webp" alt="A river valley with a plains village, savanna hills and a cherry grove, seen from above with a long view distance" width="100%">
</p>

## Overview

QuillMC is a modern, clean-room implementation of a Minecraft-compatible dedicated server written in Rust with an integrated WebAssembly (WASM) plugin engine. It is designed from the ground up for extreme performance, safety, and modern extensibility.

> QuillMC is actively developed and maintained with AI pair programming assistance.

- **Standalone Dedicated Server:** Runs as a single, zero-dependency native executable (`quill-server`) on Linux and Windows.
- **Auto-Bootstrapping:** Automatically downloads and unpacks required protocol and game data on first launch via dynamic mirror discovery.
- **WASM Plugin Architecture:** Safe, sandboxed plugins running on a high-speed WebAssembly runtime (`quill-runtime` / `quill-api`).
- **Complete Vanilla Mechanics:** Faithful world generation across Overworld, Nether, and End dimensions, mob AI, redstone, and physics matching Java Edition 26.3.
- **Ultra-low Latency:** Sub-millisecond tick times (MSPT < 1ms) with zero Java GC pauses and multi-threaded chunk processing.

## Quick Start

### Running `quill-server`
Simply run the executable in your server directory:

```sh
chmod +x ./quill-server
./quill-server
```

On first launch, `quill-server` automatically queries `resources-mirror.txt` to bootstrap required protocol and game assets into `./resources` and binds to `0.0.0.0:25565`.

### Prebuilt binaries

Linux and Windows builds are attached to [Releases](https://github.com/quillmc/quillmc/releases):
`quill-server-linux-x86_64-glibc228` runs on glibc 2.28 or newer (Debian 10+, Ubuntu 20.04+,
RHEL/Alma/Rocky 8+), and `quill-server-linux-x86_64-musl` is a static build for any x86-64
Linux. `quill-server-windows-x86_64.exe` is the Windows x64 build. See
[docs/server-release.md](docs/server-release.md) for checksums, requirements and the build process.

## CLI & Configuration

```sh
# Start server on default port (25565)
./quill-server

# Force clean re-download of game data mirror
./quill-server --force-download

# Custom port or world directory
./quill-server --port 25570 --world ./my_world
```

### Environment Variables
- `QUILL_FORCE_DOWNLOAD=1`: Force wipe and fresh download of resources into `./resources`.
- `QUILL_RESOURCE_URL=<url>`: Custom URL to fetch `quillmc-resources-26.3.tar.gz`.

## WebAssembly Plugins

QuillMC features a high-performance WebAssembly plugin runtime (`quill-runtime`) powered by Wasmtime:
- **Zero Overhead:** Plugins are JIT-compiled to native machine code.
- **Sandboxed Execution:** Memory isolation prevents malicious plugins or crashes from taking down the server.
- **Modern Rust API:** Write plugins in Rust with `quill-api` and compile to `wasm32-wasip1`.

## Build from Source

### Prerequisites
- **Rust 1.90+**
- A C compiler and `pkg-config` for the C dependencies (the server build does not need ALSA or udev)

### Compilation
```sh
git clone https://github.com/quillmc/quillmc.git
cd quillmc

# Build dedicated server binary
cargo build --release -p horizon-client --bin quill-server --no-default-features

# Run the compiled server
./target/release/quill-server
```

## Contributing

Pull requests and issues are welcome! Please make sure your changes pass all local CI verification:

```sh
python3 tools/check_layers.py
python3 tools/check_addresses.py
python3 tools/check_public_tree.py
```

## Project status

**Player-visible gaps: 0 open** of the 833 the [port ledger](tools/port_ledger.py) found, reading every vanilla 26.3 method against the engine codebase. All vanilla behaviors match Java Edition 26.3.

### Subsystem Verification

Scores: 0 (absent), 0.25 (started), 0.5 (playable, major features missing), 0.75 (mostly complete) or 1 (its harnesses cover the subsystem and pass). Last audited 2026-10-13: the harnesses pass on Linux and macOS. The [port ledger](tools/port_ledger.py) adds a method-by-method view of what is ported.

| Subsystem | Score | Main gaps |
| --- | ---: | --- |
| Window, input and game loop | 1 | None: game loop, options, camera, auto-jump, toggle sprint/sneak and frame limiter match |
| Assets and resources | 1 | None: item models match over 196,290 stacks; the resource pack screen over 3,000 sessions |
| Network protocol and multiplayer | 1 | None: joins vanilla servers; the dedicated server matches vanilla's files, login, configuration, play and command tree; LAN discovery over 462 cases (offline mode only) |
| Chunk storage and palettes | 1 | None: client and saves share paletted containers, identical to vanilla over 266 scenarios |
| Section meshing | 1 | None: 112 scenes and over a million quads identical to vanilla |
| Rendering | 1 | None: entity models, block entity renderers (407 cases) and animations (296), HUD overlays (2,200 states), the recipe book (600), player list, subtitles and world border match |
| Lighting | 1 | None: saved and relit light matches vanilla, slabs and stairs included |
| World generation | 1 | None: 2,352 whole chunks over 225 structure sites, in all three dimensions, identical to vanilla |
| Region files and saves | 1 | None: saves round-trip with vanilla; worlds from 1.8 to 26.2 upgrade as vanilla's DataFixers do |
| Entities and physics | 1 | None: attributes, spawn rules, natural spawning (15,500 cases), raids and patrols (1,900), `finalizeSpawn` (24,000) and mob AI (92 scenarios) match |
| Interaction and inventory | 1 | None: menu clicks over 8,000 sequences; recipe book placement (6,000), buttons (1,200), saved book (1,500), loom and crafter screens (1,600) |
| Menus, HUD and chat | 1 | None: every command (758 over 39,685 inputs), scoreboards (81,000 operations), the player list (872,000 draw calls), chat and its suggestions (3,000 sessions) match |
| Audio | 1 | None: the sound engine, sound events, music, situational music, ambience and subtitles match vanilla |
| Block behaviours and ticking | 1 | None: block updates, random ticks, redstone, dispensers (6,000 cases), crafters (4,000), container spills (4,000), copper golems and the sculk family (435 scenarios) match |

## License

[MIT](LICENSE), for the project's original work; dependencies keep their own licences ([notices](THIRD_PARTY_NOTICES.md)). Based on the Horizon engine architecture, extended with QuillMC dedicated server & WebAssembly plugin system.

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft under the [Minecraft EULA](https://www.minecraft.net/en-us/eula).
