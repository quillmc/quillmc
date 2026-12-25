//! WASM plugin instance execution using the wasmi runtime.

use crate::wasm::manifest::PluginManifest;
use quill_api::command::{Command, CommandArg, CommandArgValue, CommandSender};
use quill_api::event::*;
use quill_api::plugin::{Plugin, PluginMetadata};
use std::sync::{Arc, Mutex};
use wasmi::{Engine, Instance, Linker, Module, Store};

pub struct WasmStoreData {
    limits: wasmi::StoreLimits,
}

const WASM_CALL_FUEL: u64 = 20_000_000;

#[derive(Default)]
pub struct WasmSharedData {
    pub active_cmd: String,
    pub active_args: Vec<String>,
    pub active_typed_args: Vec<String>,
    pub active_replies: Vec<String>,
    pub active_suggestions: Vec<String>,
    pub active_sender_name: String,
    pub active_chat_message: String,
    pub active_permission_node: String,
    pub active_placeholder_param: String,
    pub active_placeholder_result: Option<String>,
    pub active_chat_result: Option<String>,
    pub active_packet_data: Vec<u8>,
    pub active_address: String,
    pub active_event_name: String,
    pub active_event_payload: String,
}

pub struct WasmPlaceholderExpansion {
    pub identifier: String,
    pub store_cell: Arc<Mutex<Option<Arc<Mutex<Store<WasmStoreData>>>>>>,
    pub instance_cell: Arc<Mutex<Option<Instance>>>,
    pub data: Arc<Mutex<WasmSharedData>>,
}

impl quill_api::placeholder::PlaceholderExpansion for WasmPlaceholderExpansion {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn on_placeholder_request(
        &self,
        player: Option<&quill_api::types::PlayerRef>,
        params: &str,
    ) -> Option<String> {
        let (uuid_hi, uuid_lo) = match player {
            Some(p) => ((p.uuid >> 64) as i64, p.uuid as i64),
            None => (0, 0),
        };

        {
            let mut d = self.data.lock().ok()?;
            d.active_placeholder_param = params.to_string();
            d.active_placeholder_result = None;
            d.active_sender_name = player.map(|p| p.name.clone()).unwrap_or_default();
        }

        let store_arc = self.store_cell.lock().ok()?.clone()?;
        let instance = *self.instance_cell.lock().ok()?;
        let instance = instance?;

        let mut store = store_arc.try_lock().ok()?;
        let _ = store.set_fuel(WASM_CALL_FUEL);
        if let Ok(func) =
            instance.get_typed_func::<(i64, i64), i32>(&*store, "quill_on_placeholder_request")
        {
            let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
        }

        let mut d = self.data.lock().ok()?;
        d.active_placeholder_result.take()
    }
}

pub struct WasmCommand {
    pub plugin_name: String,
    pub name: String,
    pub args_spec: Vec<CommandArg>,
    pub store: Arc<Mutex<Store<WasmStoreData>>>,
    pub instance: Instance,
    pub data: Arc<Mutex<WasmSharedData>>,
}

impl WasmCommand {
    fn run(
        &self,
        sender: &CommandSender,
        args: &[&str],
        parsed: &[CommandArgValue],
        replies: &mut Vec<String>,
    ) -> bool {
        let (uuid_hi, uuid_lo) = match sender {
            CommandSender::Player(p) => ((p.uuid >> 64) as i64, p.uuid as i64),
            CommandSender::Console => (0, 0),
        };

        {
            let Ok(mut d) = self.data.lock() else {
                return false;
            };
            d.active_cmd = self.name.clone();
            d.active_args = args.iter().map(|s| s.to_string()).collect();
            d.active_typed_args = parsed
                .iter()
                .map(|arg| serde_json::to_string(arg).unwrap_or_default())
                .collect();
            d.active_replies.clear();
            d.active_sender_name = match sender {
                CommandSender::Player(p) => p.name.clone(),
                CommandSender::Console => "Console".to_string(),
            };
        }

        let Ok(mut store) = self.store.lock() else {
            return false;
        };
        let _ = store.set_fuel(WASM_CALL_FUEL);

        let res = if let Ok(func) = self
            .instance
            .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_command")
        {
            func.call(&mut *store, (uuid_hi, uuid_lo)).unwrap_or(0)
        } else {
            0
        };

        if let Ok(mut d) = self.data.lock() {
            replies.append(&mut d.active_replies);
        }

        res != 0
    }
}

impl Command for WasmCommand {
    fn name(&self) -> &str {
        &self.name
    }
    fn plugin_name(&self) -> Option<&str> {
        Some(&self.plugin_name)
    }
    fn args(&self) -> &[CommandArg] {
        &self.args_spec
    }
    fn execute(&self, sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool {
        self.run(sender, args, &[], replies)
    }
    fn execute_typed(
        &self,
        sender: &CommandSender,
        args: &[&str],
        parsed: &[CommandArgValue],
        replies: &mut Vec<String>,
    ) -> bool {
        self.run(sender, args, parsed, replies)
    }

    fn tab_complete(&self, sender: &CommandSender, args: &[&str]) -> Vec<String> {
        let (uuid_hi, uuid_lo) = match sender {
            CommandSender::Player(p) => ((p.uuid >> 64) as i64, p.uuid as i64),
            CommandSender::Console => (0, 0),
        };

        {
            let Ok(mut d) = self.data.lock() else {
                return Vec::new();
            };
            d.active_cmd = self.name.clone();
            d.active_args = args.iter().map(|s| s.to_string()).collect();
            d.active_typed_args.clear();
            d.active_suggestions.clear();
            d.active_sender_name = match sender {
                CommandSender::Player(p) => p.name.clone(),
                CommandSender::Console => "Console".to_string(),
            };
        }

        let Ok(mut store) = self.store.lock() else {
            return Vec::new();
        };
        let _ = store.set_fuel(WASM_CALL_FUEL);

        if let Ok(func) = self
            .instance
            .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_tab_complete")
        {
            let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
        }

        if let Ok(mut d) = self.data.lock() {
            std::mem::take(&mut d.active_suggestions)
        } else {
            Vec::new()
        }
    }
}

pub struct WasmPluginInstance {
    manifest: PluginManifest,
    store: Arc<Mutex<Store<WasmStoreData>>>,
    instance: Instance,
    data: Arc<Mutex<WasmSharedData>>,
}

impl WasmPluginInstance {
    pub fn load(manifest: PluginManifest, wasm_bytes: &[u8]) -> Result<Self, String> {
        let mut config = wasmi::Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm_bytes)
            .map_err(|e| format!("Failed to parse WASM module: {e}"))?;

        let mut store = Store::new(
            &engine,
            WasmStoreData {
                limits: wasmi::StoreLimitsBuilder::new()
                    .memory_size(64 * 1024 * 1024)
                    .build(),
            },
        );
        store.limiter(|state| &mut state.limits);
        let _ = store.set_fuel(1_000_000_000);
        let mut linker = Linker::new(&engine);

        // Host imports: logging
        linker
            .define(
                "env",
                "quill_log",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, level: i32| {
                        log::info!("[WASM Plugin] Log level: {level}");
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_log: {e}"))?;

        // Host imports: fake block (client-side only block)
        linker
            .define(
                "env",
                "quill_send_fake_block",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     x: i32,
                     y: i32,
                     z: i32,
                     block_state_id: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        crate::virtual_queue::send_fake_block(
                            target,
                            x,
                            y,
                            z,
                            block_state_id as u32,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_fake_block: {e}"))?;

        // Host imports: spawn virtual entity
        linker
            .define(
                "env",
                "quill_spawn_virtual_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     entity_id: i32,
                     entity_type: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let x = f64::from_bits(x_bits as u64);
                        let y = f64::from_bits(y_bits as u64);
                        let z = f64::from_bits(z_bits as u64);
                        let ent = quill_api::virtual_world::VirtualEntity::new(
                            entity_id,
                            entity_type,
                            x,
                            y,
                            z,
                        );
                        crate::virtual_queue::spawn_virtual_entity(target, ent);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_virtual_entity: {e}"))?;

        // Host imports: destroy virtual entity
        linker
            .define(
                "env",
                "quill_destroy_virtual_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     entity_id: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        crate::virtual_queue::destroy_virtual_entity(target, vec![entity_id]);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_destroy_virtual_entity: {e}"))?;

        // Host imports: attach passengers
        linker
            .define(
                "env",
                "quill_attach_passengers",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     vehicle_id: i32,
                     passenger_id: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        crate::virtual_queue::attach_passengers(
                            target,
                            vehicle_id,
                            vec![passenger_id],
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_attach_passengers: {e}"))?;

        // Host imports: spawn text display
        linker
            .define(
                "env",
                "quill_spawn_text_display",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     entity_id: i32,
                     translation_y_bits: i32,
                     billboard: i32,
                     text_ptr: i32,
                     text_len: i32,
                     opacity: i32,
                     see_through: i32,
                     background: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let translation_y = f32::from_bits(translation_y_bits as u32);
                        let text = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; text_len.max(0) as usize];
                            if mem.read(&caller, text_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        let uuid = (0x0000_1337_0000_0000_u128) | (entity_id as u32 as u128);
                        crate::virtual_queue::spawn_text_display(
                            target,
                            entity_id,
                            uuid,
                            0.0,
                            0.0,
                            0.0,
                            translation_y,
                            billboard as u8,
                            &text,
                            opacity as i8,
                            (see_through & 1) != 0,
                            (see_through & 2) != 0,
                            background,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_text_display: {e}"))?;

        // Host imports: update text display
        linker
            .define(
                "env",
                "quill_update_text_display",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     entity_id: i32,
                     translation_y_bits: i32,
                     text_ptr: i32,
                     text_len: i32,
                     opacity: i32,
                     see_through: i32,
                     background: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let translation_y = if translation_y_bits == -1 {
                            None
                        } else {
                            Some(f32::from_bits(translation_y_bits as u32))
                        };
                        let text = if text_len >= 0 {
                            if let Some(mem) = caller
                                .get_export("memory")
                                .and_then(wasmi::Extern::into_memory)
                            {
                                let mut buf = vec![0u8; text_len as usize];
                                if mem.read(&caller, text_ptr as usize, &mut buf).is_ok() {
                                    std::str::from_utf8(&buf).ok().map(|s| s.to_string())
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        let op = if opacity == -999 {
                            None
                        } else {
                            Some(opacity as i8)
                        };
                        let st = if see_through < 0 {
                            None
                        } else {
                            Some((see_through & 1) != 0)
                        };
                        let sh = if see_through < 0 {
                            None
                        } else {
                            Some((see_through & 2) != 0)
                        };
                        let bg = if background == -999 {
                            None
                        } else {
                            Some(background)
                        };
                        crate::virtual_queue::update_text_display(
                            target,
                            entity_id,
                            translation_y,
                            text.as_deref(),
                            op,
                            st,
                            sh,
                            bg,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_update_text_display: {e}"))?;

        // Host imports: get player entity id
        linker
            .define(
                "env",
                "quill_get_player_entity_id",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::get_player_entity_id(uuid).unwrap_or(-1)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_player_entity_id: {e}"))?;

        // Host imports: is player sneaking
        linker
            .define(
                "env",
                "quill_is_player_sneaking",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if crate::manager::is_player_sneaking(uuid) {
                            1
                        } else {
                            0
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_is_player_sneaking: {e}"))?;

        // Host imports: teleport player
        linker
            .define(
                "env",
                "quill_teleport_player",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64,
                     yaw_bits: i32,
                     pitch_bits: i32| {
                        let player_uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let x = f64::from_bits(x_bits as u64);
                        let y = f64::from_bits(y_bits as u64);
                        let z = f64::from_bits(z_bits as u64);
                        let yaw = f32::from_bits(yaw_bits as u32);
                        let pitch = f32::from_bits(pitch_bits as u32);
                        crate::virtual_queue::teleport_player(player_uuid, x, y, z, yaw, pitch);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_teleport_player: {e}"))?;

        // Host imports: set world block
        linker
            .define(
                "env",
                "quill_set_world_block",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     block_state_id: i32| {
                        crate::virtual_queue::set_world_block(x, y, z, block_state_id as u32);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_world_block: {e}"))?;

        // Host imports: connect player to another proxy server (BungeeCord / Velocity)
        linker
            .define(
                "env",
                "quill_connect_server",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut buf).is_ok()
                                && let Ok(server_name) = std::str::from_utf8(&buf)
                            {
                                let player_uuid =
                                    ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                                crate::proxy::connect_to_server(player_uuid, server_name);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_connect_server: {e}"))?;

        // Host imports: async Discord webhook notification
        linker
            .define(
                "env",
                "quill_send_discord_webhook",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     url_ptr: i32,
                     url_len: i32,
                     msg_ptr: i32,
                     msg_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut url_buf = vec![0u8; url_len.max(0) as usize];
                            let mut msg_buf = vec![0u8; msg_len.max(0) as usize];
                            if mem.read(&caller, url_ptr as usize, &mut url_buf).is_ok()
                                && mem.read(&caller, msg_ptr as usize, &mut msg_buf).is_ok()
                                && let (Ok(url), Ok(msg)) =
                                    (std::str::from_utf8(&url_buf), std::str::from_utf8(&msg_buf))
                            {
                                crate::http::send_discord_webhook(url, msg, None);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_discord_webhook: {e}"))?;

        let plugin_name = manifest.name.clone();
        // Host imports: persistent key-value storage set
        linker
            .define(
                "env",
                "quill_storage_set",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          key_ptr: i32,
                          key_len: i32,
                          val_ptr: i32,
                          val_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut key_buf = vec![0u8; key_len.max(0) as usize];
                            let mut val_buf = vec![0u8; val_len.max(0) as usize];
                            if mem.read(&caller, key_ptr as usize, &mut key_buf).is_ok()
                                && mem.read(&caller, val_ptr as usize, &mut val_buf).is_ok()
                                && let (Ok(key), Ok(val)) =
                                    (std::str::from_utf8(&key_buf), std::str::from_utf8(&val_buf))
                            {
                                crate::storage::storage_set(&plugin_name, key, val);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_storage_set: {e}"))?;

        let plugin_storage_name = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_storage_get",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          key_ptr: i32,
                          key_len: i32,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut kbuf = vec![0u8; key_len.max(0) as usize];
                            if mem.read(&caller, key_ptr as usize, &mut kbuf).is_ok()
                                && let Ok(key) = std::str::from_utf8(&kbuf)
                                && let Some(val) =
                                    crate::storage::storage_get(&plugin_storage_name, key)
                            {
                                let bytes = val.as_bytes();
                                let copy_len = bytes.len().min(max_len.max(0) as usize);
                                if mem
                                    .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                    .is_ok()
                                {
                                    return bytes.len() as i32;
                                }
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_storage_get: {e}"))?;

        let plugin_files_dir = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_file_exists",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          path_ptr: i32,
                          path_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; path_len.max(0) as usize];
                            if mem.read(&caller, path_ptr as usize, &mut buf).is_ok()
                                && let Ok(rel) = std::str::from_utf8(&buf)
                            {
                                let clean = rel.trim_start_matches('/').replace("..", "");
                                let path = std::path::Path::new("plugins")
                                    .join(&plugin_files_dir)
                                    .join(clean);
                                return if path.exists() { 1 } else { 0 };
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_file_exists: {e}"))?;

        let plugin_write_dir = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_write_file",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          path_ptr: i32,
                          path_len: i32,
                          content_ptr: i32,
                          content_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut pbuf = vec![0u8; path_len.max(0) as usize];
                            let mut cbuf = vec![0u8; content_len.max(0) as usize];
                            if mem.read(&caller, path_ptr as usize, &mut pbuf).is_ok()
                                && mem.read(&caller, content_ptr as usize, &mut cbuf).is_ok()
                                && let Ok(rel) = std::str::from_utf8(&pbuf)
                            {
                                let clean = rel.trim_start_matches('/').replace("..", "");
                                let path = std::path::Path::new("plugins")
                                    .join(&plugin_write_dir)
                                    .join(clean);
                                if let Some(parent) = path.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                if std::fs::write(path, &cbuf).is_ok() {
                                    return 1;
                                }
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_write_file: {e}"))?;

        let plugin_read_dir = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_read_file",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          path_ptr: i32,
                          path_len: i32,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut pbuf = vec![0u8; path_len.max(0) as usize];
                            if mem.read(&caller, path_ptr as usize, &mut pbuf).is_ok()
                                && let Ok(rel) = std::str::from_utf8(&pbuf)
                            {
                                let clean = rel.trim_start_matches('/').replace("..", "");
                                let path = std::path::Path::new("plugins")
                                    .join(&plugin_read_dir)
                                    .join(clean);
                                if let Ok(bytes) = std::fs::read(path) {
                                    let copy_len = bytes.len().min(max_len.max(0) as usize);
                                    if mem
                                        .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                        .is_ok()
                                    {
                                        return bytes.len() as i32;
                                    }
                                }
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_read_file: {e}"))?;

        let plugin_db = manifest.name.clone();
        // Host imports: database SQL execution
        linker
            .define(
                "env",
                "quill_db_execute_sql",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          sql_ptr: i32,
                          sql_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut sql_buf = vec![0u8; sql_len.max(0) as usize];
                            if mem.read(&caller, sql_ptr as usize, &mut sql_buf).is_ok()
                                && let Ok(sql) = std::str::from_utf8(&sql_buf)
                            {
                                return match crate::database::db_execute_sql(&plugin_db, sql) {
                                    Ok(n) => n as i32,
                                    Err(_) => -1,
                                };
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_db_execute_sql: {e}"))?;

        let plugin_db_upsert = manifest.name.clone();
        // Host imports: database upsert
        linker
            .define(
                "env",
                "quill_db_upsert",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          table_ptr: i32,
                          table_len: i32,
                          key_ptr: i32,
                          key_len: i32,
                          val_ptr: i32,
                          val_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; table_len.max(0) as usize];
                            let mut kbuf = vec![0u8; key_len.max(0) as usize];
                            let mut vbuf = vec![0u8; val_len.max(0) as usize];
                            if mem.read(&caller, table_ptr as usize, &mut tbuf).is_ok()
                                && mem.read(&caller, key_ptr as usize, &mut kbuf).is_ok()
                                && mem.read(&caller, val_ptr as usize, &mut vbuf).is_ok()
                                && let (Ok(table), Ok(key), Ok(val)) = (
                                    std::str::from_utf8(&tbuf),
                                    std::str::from_utf8(&kbuf),
                                    std::str::from_utf8(&vbuf),
                                )
                            {
                                crate::database::db_upsert(&plugin_db_upsert, table, key, val);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_db_upsert: {e}"))?;

        let plugin_db_get = manifest.name.clone();
        // Host imports: database get
        linker
            .define(
                "env",
                "quill_db_get",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          table_ptr: i32,
                          table_len: i32,
                          key_ptr: i32,
                          key_len: i32,
                          out_ptr: i32,
                          max_out_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; table_len.max(0) as usize];
                            let mut kbuf = vec![0u8; key_len.max(0) as usize];
                            if mem.read(&caller, table_ptr as usize, &mut tbuf).is_ok()
                                && mem.read(&caller, key_ptr as usize, &mut kbuf).is_ok()
                                && let (Ok(table), Ok(key)) =
                                    (std::str::from_utf8(&tbuf), std::str::from_utf8(&kbuf))
                                && let Some(val) =
                                    crate::database::db_get(&plugin_db_get, table, key)
                            {
                                let bytes = val.as_bytes();
                                let len = bytes.len().min(max_out_len.max(0) as usize);
                                if mem
                                    .write(&mut caller, out_ptr as usize, &bytes[..len])
                                    .is_ok()
                                {
                                    return bytes.len() as i32;
                                }
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_db_get: {e}"))?;

        let plugin_db_del = manifest.name.clone();
        // Host imports: database delete
        linker
            .define(
                "env",
                "quill_db_delete",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          table_ptr: i32,
                          table_len: i32,
                          key_ptr: i32,
                          key_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; table_len.max(0) as usize];
                            let mut kbuf = vec![0u8; key_len.max(0) as usize];
                            if mem.read(&caller, table_ptr as usize, &mut tbuf).is_ok()
                                && mem.read(&caller, key_ptr as usize, &mut kbuf).is_ok()
                                && let (Ok(table), Ok(key)) =
                                    (std::str::from_utf8(&tbuf), std::str::from_utf8(&kbuf))
                            {
                                return if crate::database::db_delete(&plugin_db_del, table, key) {
                                    1
                                } else {
                                    0
                                };
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_db_delete: {e}"))?;

        let plugin_db_all = manifest.name.clone();
        // Host imports: database select all (JSON serialized)
        linker
            .define(
                "env",
                "quill_db_select_all",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          table_ptr: i32,
                          table_len: i32,
                          out_ptr: i32,
                          max_out_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; table_len.max(0) as usize];
                            if mem.read(&caller, table_ptr as usize, &mut tbuf).is_ok()
                                && let Ok(table) = std::str::from_utf8(&tbuf)
                            {
                                let rows = crate::database::db_select_all(&plugin_db_all, table);
                                if let Ok(json) = serde_json::to_string(&rows) {
                                    let bytes = json.as_bytes();
                                    let len = bytes.len().min(max_out_len.max(0) as usize);
                                    if mem
                                        .write(&mut caller, out_ptr as usize, &bytes[..len])
                                        .is_ok()
                                    {
                                        return bytes.len() as i32;
                                    }
                                }
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_db_select_all: {e}"))?;

        let data = Arc::new(Mutex::new(WasmSharedData::default()));
        let instance_cell: Arc<Mutex<Option<Instance>>> = Arc::new(Mutex::new(None));
        let store_arc_cell: Arc<Mutex<Option<Arc<Mutex<Store<WasmStoreData>>>>>> =
            Arc::new(Mutex::new(None));

        // Host imports: suggest tab completion
        let suggest_data = data.clone();
        linker
            .define(
                "env",
                "quill_suggest",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, text_ptr: i32, text_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; text_len.max(0) as usize];
                            if mem.read(&caller, text_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                                && let Ok(mut d) = suggest_data.lock()
                            {
                                d.active_suggestions.push(s.to_string());
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_suggest: {e}"))?;

        // Host imports: reply message to command sender
        let reply_data = data.clone();
        linker
            .define(
                "env",
                "quill_reply",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, text_ptr: i32, text_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; text_len.max(0) as usize];
                            if mem.read(&caller, text_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                                && let Ok(mut d) = reply_data.lock()
                            {
                                d.active_replies.push(s.to_string());
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_reply: {e}"))?;

        // Host imports: get current command name
        let cmd_name_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_command_name",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let cmd = if let Ok(d) = cmd_name_data.lock() {
                            d.active_cmd.clone()
                        } else {
                            return -1;
                        };
                        let bytes = cmd.as_bytes();
                        let copy_len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                .is_ok()
                        {
                            return copy_len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_command_name: {e}"))?;

        // Host imports: get argument count
        let typed_arg_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_typed_arg",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          index: i32,
                          out_ptr: i32,
                          out_max: i32|
                          -> i32 {
                        let text = if let Ok(d) = typed_arg_data.lock() {
                            if index < 0 || index as usize >= d.active_typed_args.len() {
                                return -1;
                            }
                            d.active_typed_args[index as usize].clone()
                        } else {
                            return -1;
                        };
                        let bytes = text.as_bytes();
                        let copy_len = bytes.len().min(out_max.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, out_ptr as usize, &bytes[..copy_len])
                                .is_ok()
                        {
                            return copy_len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_typed_arg: {e}"))?;

        let arg_count_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_arg_count",
                wasmi::Func::wrap(
                    &mut store,
                    move |_caller: wasmi::Caller<WasmStoreData>| -> i32 {
                        if let Ok(d) = arg_count_data.lock() {
                            d.active_args.len() as i32
                        } else {
                            0
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_arg_count: {e}"))?;

        // Host imports: get argument at index
        let arg_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_arg",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          index: i32,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let arg = if let Ok(d) = arg_data.lock() {
                            if index >= 0 && (index as usize) < d.active_args.len() {
                                d.active_args[index as usize].clone()
                            } else {
                                return -1;
                            }
                        } else {
                            return -1;
                        };
                        let bytes = arg.as_bytes();
                        let copy_len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                .is_ok()
                        {
                            return copy_len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_arg: {e}"))?;

        // Host imports: get sender name
        let sender_name_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_sender_name",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let name = if let Ok(d) = sender_name_data.lock() {
                            d.active_sender_name.clone()
                        } else {
                            return -1;
                        };
                        let bytes = name.as_bytes();
                        let copy_len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                .is_ok()
                        {
                            return copy_len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_sender_name: {e}"))?;

        // Host imports: kick player
        linker
            .define(
                "env",
                "quill_kick_player",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     reason_ptr: i32,
                     reason_len: i32| {
                        let player_uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let reason = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; reason_len.max(0) as usize];
                            if mem.read(&caller, reason_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("Kicked").to_string()
                            } else {
                                "Kicked".to_string()
                            }
                        } else {
                            "Kicked".to_string()
                        };
                        crate::virtual_queue::kick_player(player_uuid, &reason);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_kick_player: {e}"))?;

        // Host imports: broadcast chat
        linker
            .define(
                "env",
                "quill_broadcast",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, msg_ptr: i32, msg_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; msg_len.max(0) as usize];
                            if mem.read(&caller, msg_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::broadcast_chat(s);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_broadcast: {e}"))?;

        // Host imports: send message to specific player or all
        linker
            .define(
                "env",
                "quill_send_message",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     msg_ptr: i32,
                     msg_len: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; msg_len.max(0) as usize];
                            if mem.read(&caller, msg_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::send_message(target, s);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_message: {e}"))?;

        // Host imports: find player name by UUID
        linker
            .define(
                "env",
                "quill_find_player_name",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(name) = crate::manager::find_player_name_by_uuid(uuid) {
                            let bytes = name.as_bytes();
                            let copy_len = bytes.len().min(max_len.max(0) as usize);
                            if let Some(mem) = caller
                                .get_export("memory")
                                .and_then(wasmi::Extern::into_memory)
                                && mem
                                    .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                    .is_ok()
                            {
                                return copy_len as i32;
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_find_player_name: {e}"))?;

        // Host imports: find player UUID by name
        linker
            .define(
                "env",
                "quill_find_player_uuid",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     hi_ptr: i32,
                     lo_ptr: i32|
                     -> i32 {
                        let name = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                return 0;
                            }
                        } else {
                            return 0;
                        };
                        if let Some((uuid, _)) = crate::manager::find_player_by_name(&name) {
                            let hi = ((uuid >> 64) as i64).to_le_bytes();
                            let lo = (uuid as i64).to_le_bytes();
                            if let Some(mem) = caller
                                .get_export("memory")
                                .and_then(wasmi::Extern::into_memory)
                                && mem.write(&mut caller, hi_ptr as usize, &hi).is_ok()
                                && mem.write(&mut caller, lo_ptr as usize, &lo).is_ok()
                            {
                                return 1;
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_find_player_uuid: {e}"))?;

        // Host imports: get online players count
        linker
            .define(
                "env",
                "quill_get_online_players_count",
                wasmi::Func::wrap(&mut store, |_caller: wasmi::Caller<WasmStoreData>| -> i32 {
                    crate::manager::get_online_player_names().len() as i32
                }),
            )
            .map_err(|e| format!("Failed to link quill_get_online_players_count: {e}"))?;

        // Host imports: get online player name at index
        linker
            .define(
                "env",
                "quill_get_online_player_at",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     idx: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let names = crate::manager::get_online_player_names();
                        if idx >= 0 && (idx as usize) < names.len() {
                            let bytes = names[idx as usize].as_bytes();
                            let copy_len = bytes.len().min(max_len.max(0) as usize);
                            if let Some(mem) = caller
                                .get_export("memory")
                                .and_then(wasmi::Extern::into_memory)
                                && mem
                                    .write(&mut caller, buf_ptr as usize, &bytes[..copy_len])
                                    .is_ok()
                            {
                                return copy_len as i32;
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_online_player_at: {e}"))?;

        // Host imports: permission check
        linker
            .define(
                "env",
                "quill_has_permission",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     node_ptr: i32,
                     node_len: i32|
                     -> i32 {
                        if uuid_hi == 0 && uuid_lo == 0 {
                            return 1;
                        }
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; node_len.max(0) as usize];
                            if mem.read(&caller, node_ptr as usize, &mut buf).is_ok()
                                && let Ok(node) = std::str::from_utf8(&buf)
                            {
                                return if crate::manager::has_permission(uuid, node) {
                                    1
                                } else {
                                    0
                                };
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_has_permission: {e}"))?;

        // Host imports: set user permission
        linker
            .define(
                "env",
                "quill_set_permission",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32,
                     node_ptr: i32,
                     node_len: i32,
                     val: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut name_buf = vec![0u8; name_len.max(0) as usize];
                            let mut node_buf = vec![0u8; node_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut name_buf).is_ok()
                                && mem.read(&caller, node_ptr as usize, &mut node_buf).is_ok()
                                && let (Ok(name), Ok(node)) = (
                                    std::str::from_utf8(&name_buf),
                                    std::str::from_utf8(&node_buf),
                                )
                            {
                                crate::manager::set_user_permission(uuid, name, node, val != 0);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_permission: {e}"))?;

        // Host imports: unset user permission
        linker
            .define(
                "env",
                "quill_unset_permission",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     node_ptr: i32,
                     node_len: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut node_buf = vec![0u8; node_len.max(0) as usize];
                            if mem.read(&caller, node_ptr as usize, &mut node_buf).is_ok()
                                && let Ok(node) = std::str::from_utf8(&node_buf)
                            {
                                crate::manager::unset_user_permission(uuid, node);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_unset_permission: {e}"))?;

        // Host imports: set player op
        linker
            .define(
                "env",
                "quill_set_player_op",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32,
                     op: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut name_buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut name_buf).is_ok()
                                && let Ok(name) = std::str::from_utf8(&name_buf)
                            {
                                crate::manager::set_player_op(uuid, name, op != 0);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_player_op: {e}"))?;

        // Host imports: check player op
        linker
            .define(
                "env",
                "quill_is_player_op",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if crate::manager::is_player_op(uuid) {
                            1
                        } else {
                            0
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_is_player_op: {e}"))?;

        // Host imports: send action bar
        linker
            .define(
                "env",
                "quill_send_action_bar",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     msg_ptr: i32,
                     msg_len: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; msg_len.max(0) as usize];
                            if mem.read(&caller, msg_ptr as usize, &mut buf).is_ok()
                                && let Ok(msg) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::send_action_bar(uuid, msg);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_action_bar: {e}"))?;

        // Host imports: send title
        linker
            .define(
                "env",
                "quill_send_title",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     title_ptr: i32,
                     title_len: i32,
                     sub_ptr: i32,
                     sub_len: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; title_len.max(0) as usize];
                            let title = if mem.read(&caller, title_ptr as usize, &mut tbuf).is_ok()
                            {
                                std::str::from_utf8(&tbuf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            };
                            let sub = if sub_len > 0 {
                                let mut sbuf = vec![0u8; sub_len as usize];
                                if mem.read(&caller, sub_ptr as usize, &mut sbuf).is_ok() {
                                    std::str::from_utf8(&sbuf).ok().map(|s| s.to_string())
                                } else {
                                    None
                                }
                            } else {
                                None
                            };
                            crate::virtual_queue::send_title(uuid, &title, sub.as_deref());
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_title: {e}"))?;

        // Host imports: set gamemode
        linker
            .define(
                "env",
                "quill_set_gamemode",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64, gm: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::set_player_gamemode(uuid, gm);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_gamemode: {e}"))?;

        // Host imports: set flying
        linker
            .define(
                "env",
                "quill_set_flying",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     flying: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::set_player_flying(uuid, flying != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_flying: {e}"))?;

        // Host imports: set player health and food
        linker
            .define(
                "env",
                "quill_set_player_health",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     health_bits: i32,
                     food: i32,
                     sat_bits: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let health = f32::from_bits(health_bits as u32);
                        let sat = f32::from_bits(sat_bits as u32);
                        crate::virtual_queue::set_player_health(uuid, health, food, sat);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_player_health: {e}"))?;

        // Host imports: set player velocity
        linker
            .define(
                "env",
                "quill_set_player_velocity",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     vx_bits: i64,
                     vy_bits: i64,
                     vz_bits: i64| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let vx = f64::from_bits(vx_bits as u64);
                        let vy = f64::from_bits(vy_bits as u64);
                        let vz = f64::from_bits(vz_bits as u64);
                        crate::virtual_queue::set_player_velocity(uuid, vx, vy, vz);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_player_velocity: {e}"))?;

        linker
            .define(
                "env",
                "quill_spawn_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     kind_ptr: i32,
                     kind_len: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64| {
                        let kind = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; kind_len.max(0) as usize];
                            if mem.read(&caller, kind_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::virtual_queue::spawn_entity(
                            &kind,
                            f64::from_bits(x_bits as u64),
                            f64::from_bits(y_bits as u64),
                            f64::from_bits(z_bits as u64),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_damage_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, entity_id: i32, amount_bits: i32| {
                        crate::virtual_queue::damage_entity(
                            entity_id,
                            f32::from_bits(amount_bits as u32),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_damage_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_add_potion_effect",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     eff_ptr: i32,
                     eff_len: i32,
                     duration: i32,
                     amplifier: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let effect = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; eff_len.max(0) as usize];
                            if mem.read(&caller, eff_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::virtual_queue::add_potion_effect(uuid, &effect, duration, amplifier);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_add_potion_effect: {e}"))?;

        linker
            .define(
                "env",
                "quill_clear_potion_effects",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::clear_potion_effects(uuid);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_clear_potion_effects: {e}"))?;

        linker
            .define(
                "env",
                "quill_give_experience",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     amount: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::give_experience(uuid, amount);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_give_experience: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_food_level",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     food_level: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::set_food_level(uuid, food_level);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_food_level: {e}"))?;

        linker
            .define(
                "env",
                "quill_broadcast_message",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, msg_ptr: i32, msg_len: i32| {
                        let msg = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; msg_len.max(0) as usize];
                            if mem.read(&caller, msg_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::virtual_queue::broadcast_message(&msg);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_broadcast_message: {e}"))?;

        linker
            .define(
                "env",
                "quill_run_console_command",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, cmd_ptr: i32, cmd_len: i32| {
                        let cmd = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; cmd_len.max(0) as usize];
                            if mem.read(&caller, cmd_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::virtual_queue::run_console_command(&cmd);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_run_console_command: {e}"))?;

        let sched_plugin_later = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_schedule_later",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          cb_ptr: i32,
                          cb_len: i32,
                          delay: i64|
                          -> i64 {
                        let cb = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; cb_len.max(0) as usize];
                            if mem.read(&caller, cb_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::manager::schedule_later(
                            &sched_plugin_later,
                            &cb,
                            delay.max(1) as u64,
                        ) as i64
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_schedule_later: {e}"))?;

        let sched_plugin_timer = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_schedule_timer",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          cb_ptr: i32,
                          cb_len: i32,
                          delay: i64,
                          period: i64|
                          -> i64 {
                        let cb = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; cb_len.max(0) as usize];
                            if mem.read(&caller, cb_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf).unwrap_or("").to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        crate::manager::schedule_timer(
                            &sched_plugin_timer,
                            &cb,
                            delay.max(1) as u64,
                            period.max(1) as u64,
                        ) as i64
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_schedule_timer: {e}"))?;

        linker
            .define(
                "env",
                "quill_cancel_task",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, task_id: i64| -> i32 {
                        i32::from(crate::manager::cancel_task(task_id.max(0) as u64))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_cancel_task: {e}"))?;

        linker
            .define(
                "env",
                "quill_spawn_item_display",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     item_id: i32,
                     custom_model_data: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64| {
                        let mut item = quill_api::item::ItemStack::new(item_id, 1);
                        if custom_model_data > 0 {
                            item.custom_model_data = Some(custom_model_data);
                        }
                        let uuid = (0x0000_1338_0000_0000_u128) | (entity_id as u32 as u128);
                        crate::virtual_queue::spawn_item_display(
                            None,
                            entity_id,
                            uuid,
                            f64::from_bits(x_bits as u64),
                            f64::from_bits(y_bits as u64),
                            f64::from_bits(z_bits as u64),
                            item,
                            [0.0, 0.0, 0.0],
                            [1.0, 1.0, 1.0],
                            [0.0, 0.0, 0.0, 1.0],
                            0,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_item_display: {e}"))?;

        linker
            .define(
                "env",
                "quill_update_display_transform",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     tx_bits: i32,
                     ty_bits: i32,
                     tz_bits: i32,
                     sx_bits: i32,
                     sy_bits: i32,
                     sz_bits: i32,
                     qx_bits: i32,
                     qy_bits: i32,
                     qz_bits: i32,
                     qw_bits: i32,
                     interp_ticks: i32| {
                        crate::virtual_queue::update_display_transform(
                            None,
                            entity_id,
                            [
                                f32::from_bits(tx_bits as u32),
                                f32::from_bits(ty_bits as u32),
                                f32::from_bits(tz_bits as u32),
                            ],
                            [
                                f32::from_bits(sx_bits as u32),
                                f32::from_bits(sy_bits as u32),
                                f32::from_bits(sz_bits as u32),
                            ],
                            [
                                f32::from_bits(qx_bits as u32),
                                f32::from_bits(qy_bits as u32),
                                f32::from_bits(qz_bits as u32),
                                f32::from_bits(qw_bits as u32),
                            ],
                            interp_ticks,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_update_display_transform: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_entity_equipment",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     slot: i32,
                     item_id: i32,
                     custom_model_data: i32| {
                        let item = if item_id > 0 {
                            let mut st = quill_api::item::ItemStack::new(item_id, 1);
                            if custom_model_data > 0 {
                                st.custom_model_data = Some(custom_model_data);
                            }
                            Some(st)
                        } else {
                            None
                        };
                        crate::virtual_queue::set_entity_equipment(
                            None,
                            entity_id,
                            slot.clamp(0, 255) as u8,
                            item,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_entity_equipment: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_entity_invisible",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, entity_id: i32, invisible: i32| {
                        crate::virtual_queue::set_entity_invisible(None, entity_id, invisible != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_entity_invisible: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_block",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, x: i32, y: i32, z: i32| -> i32 {
                        crate::manager::get_block(x, y, z)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_block: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_held_item_id",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::get_player_held_item(uuid).0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_held_item_id: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_held_item_count",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::get_player_held_item(uuid).1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_held_item_count: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_held_item_cmd",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::get_player_held_item(uuid).2
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_held_item_cmd: {e}"))?;

        linker
            .define(
                "env",
                "quill_fill_cuboid",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     min_x: i32,
                     min_y: i32,
                     min_z: i32,
                     max_x: i32,
                     max_y: i32,
                     max_z: i32,
                     state_id: i32| {
                        crate::virtual_queue::fill_cuboid(
                            [min_x, min_y, min_z],
                            [max_x, max_y, max_z],
                            state_id as u32,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_fill_cuboid: {e}"))?;

        linker
            .define(
                "env",
                "quill_chunk_set_block",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     state_id: i32| {
                        crate::manager::chunk_gen_set_block(x, y, z, state_id as u32);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_chunk_set_block: {e}"))?;

        linker
            .define(
                "env",
                "quill_pack_add_file",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     path_ptr: i32,
                     path_len: i32,
                     data_ptr: i32,
                     data_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut pbuf = vec![0u8; path_len.max(0) as usize];
                            let mut dbuf = vec![0u8; data_len.max(0) as usize];
                            if mem.read(&caller, path_ptr as usize, &mut pbuf).is_ok()
                                && mem.read(&caller, data_ptr as usize, &mut dbuf).is_ok()
                                && let Ok(path) = std::str::from_utf8(&pbuf)
                            {
                                crate::pack_server::pack_add_file(path, &dbuf);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pack_add_file: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_block_container_size",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, x: i32, y: i32, z: i32| -> i32 {
                        crate::manager::get_block_container_size(x, y, z) as i32
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_block_container_size: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_block_container_slot_id",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     slot: i32|
                     -> i32 {
                        crate::manager::get_block_container_slot(x, y, z, slot.max(0) as usize).0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_block_container_slot_id: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_block_container_slot_count",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     slot: i32|
                     -> i32 {
                        crate::manager::get_block_container_slot(x, y, z, slot.max(0) as usize).1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_block_container_slot_count: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_block_container_slot",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     slot: i32,
                     item_id: i32,
                     count: i32| {
                        let item = (item_id > 0 && count > 0)
                            .then(|| quill_api::item::ItemStack::new(item_id, count));
                        crate::virtual_queue::set_block_container_slot(
                            [x, y, z],
                            slot.max(0) as usize,
                            item,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_block_container_slot: {e}"))?;

        linker
            .define(
                "env",
                "quill_teleport_player_world",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     w_ptr: i32,
                     w_len: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let world = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; w_len.max(0) as usize];
                            if mem.read(&caller, w_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf)
                                    .unwrap_or("minecraft:overworld")
                                    .to_string()
                            } else {
                                "minecraft:overworld".to_string()
                            }
                        } else {
                            "minecraft:overworld".to_string()
                        };
                        crate::virtual_queue::teleport_player_world(
                            uuid,
                            &world,
                            f64::from_bits(x_bits as u64),
                            f64::from_bits(y_bits as u64),
                            f64::from_bits(z_bits as u64),
                            0.0,
                            0.0,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_teleport_player_world: {e}"))?;

        linker
            .define(
                "env",
                "quill_spawn_virtual_player",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     target_hi: i64,
                     target_lo: i64,
                     entity_id: i32,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64| {
                        let target = if target_hi == 0 && target_lo == 0 {
                            None
                        } else {
                            Some(((target_hi as u128) << 64) | (target_lo as u64 as u128))
                        };
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let name = if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut buf).is_ok() {
                                std::str::from_utf8(&buf)
                                    .unwrap_or("ReplayGhost")
                                    .to_string()
                            } else {
                                "ReplayGhost".to_string()
                            }
                        } else {
                            "ReplayGhost".to_string()
                        };
                        crate::virtual_queue::spawn_virtual_player(
                            target,
                            entity_id,
                            uuid,
                            &name,
                            f64::from_bits(x_bits as u64),
                            f64::from_bits(y_bits as u64),
                            f64::from_bits(z_bits as u64),
                            0.0,
                            0.0,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_virtual_player: {e}"))?;

        let file_plugin = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_save_file",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          name_ptr: i32,
                          name_len: i32,
                          data_ptr: i32,
                          data_len: i32|
                          -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut nbuf = vec![0u8; name_len.max(0) as usize];
                            let mut dbuf = vec![0u8; data_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut nbuf).is_ok()
                                && mem.read(&caller, data_ptr as usize, &mut dbuf).is_ok()
                                && let Ok(fname) = std::str::from_utf8(&nbuf)
                            {
                                return i32::from(crate::manager::save_plugin_file(
                                    &file_plugin,
                                    fname,
                                    &dbuf,
                                ));
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_save_file: {e}"))?;

        linker
            .define(
                "env",
                "quill_save_schematic",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     min_x: i32,
                     min_y: i32,
                     min_z: i32,
                     max_x: i32,
                     max_y: i32,
                     max_z: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut buf).is_ok()
                                && let Ok(name) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::save_schematic(
                                    name,
                                    [min_x, min_y, min_z],
                                    [max_x, max_y, max_z],
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_save_schematic: {e}"))?;

        linker
            .define(
                "env",
                "quill_load_schematic",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     path_ptr: i32,
                     path_len: i32|
                     -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut nbuf = vec![0u8; name_len.max(0) as usize];
                            let mut pbuf = vec![0u8; path_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut nbuf).is_ok()
                                && mem.read(&caller, path_ptr as usize, &mut pbuf).is_ok()
                                && let (Ok(name), Ok(path)) =
                                    (std::str::from_utf8(&nbuf), std::str::from_utf8(&pbuf))
                            {
                                return i32::from(crate::manager::load_schematic(name, path));
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_load_schematic: {e}"))?;

        linker
            .define(
                "env",
                "quill_paste_schematic",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     x: i32,
                     y: i32,
                     z: i32,
                     ignore_air: i32|
                     -> i32 {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut nbuf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut nbuf).is_ok()
                                && let Ok(name) = std::str::from_utf8(&nbuf)
                            {
                                return i32::from(crate::manager::paste_schematic(
                                    name,
                                    x,
                                    y,
                                    z,
                                    ignore_air != 0,
                                ));
                            }
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_paste_schematic: {e}"))?;

        // Host imports: play sound
        linker
            .define(
                "env",
                "quill_play_sound",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     sound_ptr: i32,
                     sound_len: i32,
                     category: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64,
                     vol_bits: i32,
                     pitch_bits: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let x = f64::from_bits(x_bits as u64);
                        let y = f64::from_bits(y_bits as u64);
                        let z = f64::from_bits(z_bits as u64);
                        let vol = f32::from_bits(vol_bits as u32);
                        let pitch = f32::from_bits(pitch_bits as u32);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; sound_len.max(0) as usize];
                            if mem.read(&caller, sound_ptr as usize, &mut buf).is_ok()
                                && let Ok(snd) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::play_sound(
                                    target, snd, category, x, y, z, vol, pitch,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_play_sound: {e}"))?;

        // Host imports: spawn particle
        linker
            .define(
                "env",
                "quill_spawn_particle",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     particle_id: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64,
                     ox_bits: i32,
                     oy_bits: i32,
                     oz_bits: i32,
                     count: i32,
                     speed_bits: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let x = f64::from_bits(x_bits as u64);
                        let y = f64::from_bits(y_bits as u64);
                        let z = f64::from_bits(z_bits as u64);
                        let ox = f32::from_bits(ox_bits as u32);
                        let oy = f32::from_bits(oy_bits as u32);
                        let oz = f32::from_bits(oz_bits as u32);
                        let speed = f32::from_bits(speed_bits as u32);
                        crate::virtual_queue::spawn_particle(
                            target,
                            particle_id,
                            x,
                            y,
                            z,
                            ox,
                            oy,
                            oz,
                            count,
                            speed,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_spawn_particle: {e}"))?;

        // Host imports: create explosion
        linker
            .define(
                "env",
                "quill_create_explosion",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64,
                     power_bits: i32,
                     fire: i32| {
                        let x = f64::from_bits(x_bits as u64);
                        let y = f64::from_bits(y_bits as u64);
                        let z = f64::from_bits(z_bits as u64);
                        let power = f32::from_bits(power_bits as u32);
                        crate::virtual_queue::create_explosion(x, y, z, power, fire != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_create_explosion: {e}"))?;

        // Host imports: set weather
        linker
            .define(
                "env",
                "quill_set_weather",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, raining: i32, thundering: i32| {
                        crate::virtual_queue::set_weather(raining != 0, thundering != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_weather: {e}"))?;

        // Host imports: set time
        linker
            .define(
                "env",
                "quill_set_time",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, time: i64| {
                        crate::virtual_queue::set_time(time);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_time: {e}"))?;

        // Host imports: give item
        linker
            .define(
                "env",
                "quill_give_item",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     item_id: i32,
                     count: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::virtual_queue::give_item(
                            uuid,
                            quill_api::ItemStack::new(item_id, count),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_give_item: {e}"))?;

        linker
            .define(
                "env",
                "quill_give_item_named",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     item_ptr: i32,
                     item_len: i32,
                     count: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; item_len.max(0) as usize];
                            if mem.read(&caller, item_ptr as usize, &mut buf).is_ok()
                                && let Ok(item) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::give_item_named(uuid, item, count);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_give_item_named: {e}"))?;

        // Host imports: open inventory / container GUI
        linker
            .define(
                "env",
                "quill_open_inventory",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     container_id: i32,
                     menu_type: i32,
                     title_ptr: i32,
                     title_len: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; title_len.max(0) as usize];
                            if mem.read(&caller, title_ptr as usize, &mut buf).is_ok()
                                && let Ok(title) = std::str::from_utf8(&buf)
                            {
                                crate::virtual_queue::open_inventory(
                                    uuid,
                                    container_id,
                                    menu_type,
                                    title,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_open_inventory: {e}"))?;

        // Host imports: set container slot
        linker
            .define(
                "env",
                "quill_set_container_slot",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     container_id: i32,
                     slot: i32,
                     item_id: i32,
                     count: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let item = if item_id <= 0 || count <= 0 {
                            None
                        } else {
                            Some(quill_api::ItemStack::new(item_id, count))
                        };
                        crate::virtual_queue::set_container_slot(
                            uuid,
                            container_id,
                            slot as i16,
                            item,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_container_slot: {e}"))?;

        // Host imports: dynamically register command from WASM
        let reg_data = data.clone();
        let reg_store_cell = store_arc_cell.clone();
        let reg_inst_cell = instance_cell.clone();
        let reg_plugin_name = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_register_command",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, name_ptr: i32, name_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut buf).is_ok()
                                && let Ok(name) = std::str::from_utf8(&buf)
                            {
                                let clean = name.trim().trim_start_matches('/').to_string();
                                if !clean.is_empty()
                                    && let Some(inst) = *reg_inst_cell.lock().unwrap()
                                    && let Some(s) = reg_store_cell.lock().unwrap().clone()
                                {
                                    let cmd = Arc::new(WasmCommand {
                                        plugin_name: reg_plugin_name.clone(),
                                        name: clean,
                                        args_spec: Vec::new(),
                                        store: s,
                                        instance: inst,
                                        data: reg_data.clone(),
                                    });
                                    crate::manager::register_plugin_command(&reg_plugin_name, cmd);
                                }
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_command: {e}"))?;

        let alias_plugin_name = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_register_command_alias",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          cmd_ptr: i32,
                          cmd_len: i32,
                          alias_ptr: i32,
                          alias_len: i32| {
                        let (Some(command), Some(alias)) = (
                            read_wasm_str(&caller, cmd_ptr, cmd_len),
                            read_wasm_str(&caller, alias_ptr, alias_len),
                        ) else {
                            return;
                        };
                        crate::manager::register_command_alias(
                            &alias_plugin_name,
                            command.trim().trim_start_matches('/'),
                            &alias,
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_command_alias: {e}"))?;

        let reg_args_plugin_name = manifest.name.clone();
        let reg_args_data = data.clone();
        let reg_args_store_cell = store_arc_cell.clone();
        let reg_args_inst_cell = instance_cell.clone();
        linker
            .define(
                "env",
                "quill_register_command_args",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          name_ptr: i32,
                          name_len: i32,
                          args_ptr: i32,
                          args_len: i32| {
                        let (Some(name), Some(args)) = (
                            read_wasm_str(&caller, name_ptr, name_len),
                            read_wasm_str(&caller, args_ptr, args_len),
                        ) else {
                            return;
                        };
                        let clean = name.trim().trim_start_matches('/').to_string();
                        if clean.is_empty() {
                            return;
                        }
                        let args_spec: Vec<CommandArg> =
                            args.split(',').filter_map(CommandArg::from_name).collect();
                        if let Some(inst) = *reg_args_inst_cell.lock().unwrap()
                            && let Some(s) = reg_args_store_cell.lock().unwrap().clone()
                        {
                            let cmd = Arc::new(WasmCommand {
                                plugin_name: reg_args_plugin_name.clone(),
                                name: clean,
                                args_spec,
                                store: s,
                                instance: inst,
                                data: reg_args_data.clone(),
                            });
                            crate::manager::register_plugin_command(&reg_args_plugin_name, cmd);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_command_args: {e}"))?;

        // Host imports: set scoreboard objective
        linker
            .define(
                "env",
                "quill_set_scoreboard_objective",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32,
                     title_ptr: i32,
                     title_len: i32,
                     slot: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut nbuf = vec![0u8; name_len.max(0) as usize];
                            let mut tbuf = vec![0u8; title_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut nbuf).is_ok()
                                && mem.read(&caller, title_ptr as usize, &mut tbuf).is_ok()
                                && let (Ok(name), Ok(title)) =
                                    (std::str::from_utf8(&nbuf), std::str::from_utf8(&tbuf))
                            {
                                crate::virtual_queue::set_scoreboard_objective(
                                    target, name, title, slot,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_scoreboard_objective: {e}"))?;

        // Host imports: set scoreboard score
        linker
            .define(
                "env",
                "quill_set_scoreboard_score",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     obj_ptr: i32,
                     obj_len: i32,
                     owner_ptr: i32,
                     owner_len: i32,
                     score: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut obuf = vec![0u8; obj_len.max(0) as usize];
                            let mut ownbuf = vec![0u8; owner_len.max(0) as usize];
                            if mem.read(&caller, obj_ptr as usize, &mut obuf).is_ok()
                                && mem.read(&caller, owner_ptr as usize, &mut ownbuf).is_ok()
                                && let (Ok(obj), Ok(owner)) =
                                    (std::str::from_utf8(&obuf), std::str::from_utf8(&ownbuf))
                            {
                                crate::virtual_queue::set_scoreboard_score(
                                    target, obj, owner, score,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_scoreboard_score: {e}"))?;

        // Host imports: reset scoreboard score
        linker
            .define(
                "env",
                "quill_reset_scoreboard_score",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     obj_ptr: i32,
                     obj_len: i32,
                     owner_ptr: i32,
                     owner_len: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut ownbuf = vec![0u8; owner_len.max(0) as usize];
                            if mem.read(&caller, owner_ptr as usize, &mut ownbuf).is_ok()
                                && let Ok(owner) = std::str::from_utf8(&ownbuf)
                            {
                                let obj = if obj_len > 0 {
                                    let mut obuf = vec![0u8; obj_len as usize];
                                    if mem.read(&caller, obj_ptr as usize, &mut obuf).is_ok() {
                                        std::str::from_utf8(&obuf).ok().map(|s| s.to_string())
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                crate::virtual_queue::reset_scoreboard_score(
                                    target,
                                    obj.as_deref(),
                                    owner,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_reset_scoreboard_score: {e}"))?;

        // Host imports: set scoreboard team
        linker
            .define(
                "env",
                "quill_set_scoreboard_team",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     name_ptr: i32,
                     name_len: i32,
                     prefix_ptr: i32,
                     prefix_len: i32,
                     suffix_ptr: i32,
                     suffix_len: i32,
                     color: i32,
                     players_ptr: i32,
                     players_len: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut nbuf = vec![0u8; name_len.max(0) as usize];
                            if mem.read(&caller, name_ptr as usize, &mut nbuf).is_ok()
                                && let Ok(name) = std::str::from_utf8(&nbuf)
                            {
                                let prefix = if prefix_len > 0 {
                                    let mut pbuf = vec![0u8; prefix_len as usize];
                                    if mem.read(&caller, prefix_ptr as usize, &mut pbuf).is_ok() {
                                        std::str::from_utf8(&pbuf).ok().map(|s| s.to_string())
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                let suffix = if suffix_len > 0 {
                                    let mut sbuf = vec![0u8; suffix_len as usize];
                                    if mem.read(&caller, suffix_ptr as usize, &mut sbuf).is_ok() {
                                        std::str::from_utf8(&sbuf).ok().map(|s| s.to_string())
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                let players = if players_len > 0 {
                                    let mut plbuf = vec![0u8; players_len as usize];
                                    if mem.read(&caller, players_ptr as usize, &mut plbuf).is_ok() {
                                        if let Ok(s) = std::str::from_utf8(&plbuf) {
                                            let trimmed = s.trim();
                                            if trimmed.starts_with('[') {
                                                serde_json::from_str::<Vec<String>>(trimmed)
                                                    .unwrap_or_default()
                                            } else {
                                                trimmed
                                                    .split([',', ';', '\n'])
                                                    .map(|p| p.trim().to_string())
                                                    .filter(|p| !p.is_empty())
                                                    .collect()
                                            }
                                        } else {
                                            Vec::new()
                                        }
                                    } else {
                                        Vec::new()
                                    }
                                } else {
                                    Vec::new()
                                };
                                let color_opt = if color >= 0 { Some(color) } else { None };
                                crate::virtual_queue::set_scoreboard_team(
                                    target,
                                    name,
                                    prefix.as_deref(),
                                    suffix.as_deref(),
                                    color_opt,
                                    players,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_scoreboard_team: {e}"))?;

        // Host imports: show boss bar
        linker
            .define(
                "env",
                "quill_show_boss_bar",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     bar_hi: i64,
                     bar_lo: i64,
                     title_ptr: i32,
                     title_len: i32,
                     progress_bits: i32,
                     color: i32,
                     overlay: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let bar_id = ((bar_hi as u128) << 64) | (bar_lo as u64 as u128);
                        let progress = f32::from_bits(progress_bits as u32);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; title_len.max(0) as usize];
                            if mem.read(&caller, title_ptr as usize, &mut tbuf).is_ok()
                                && let Ok(title) = std::str::from_utf8(&tbuf)
                            {
                                crate::virtual_queue::show_boss_bar(
                                    target, bar_id, title, progress, color, overlay,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_show_boss_bar: {e}"))?;

        // Host imports: update boss bar
        linker
            .define(
                "env",
                "quill_update_boss_bar",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     bar_hi: i64,
                     bar_lo: i64,
                     progress_bits: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let bar_id = ((bar_hi as u128) << 64) | (bar_lo as u64 as u128);
                        let progress = f32::from_bits(progress_bits as u32);
                        crate::virtual_queue::update_boss_bar(target, bar_id, progress);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_update_boss_bar: {e}"))?;

        // Host imports: remove boss bar
        linker
            .define(
                "env",
                "quill_remove_boss_bar",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     bar_hi: i64,
                     bar_lo: i64| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        let bar_id = ((bar_hi as u128) << 64) | (bar_lo as u64 as u128);
                        crate::virtual_queue::remove_boss_bar(target, bar_id);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_remove_boss_bar: {e}"))?;

        // Host imports: send toast
        linker
            .define(
                "env",
                "quill_send_toast",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     title_ptr: i32,
                     title_len: i32,
                     desc_ptr: i32,
                     desc_len: i32,
                     icon_item_id: i32,
                     frame: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut tbuf = vec![0u8; title_len.max(0) as usize];
                            let mut dbuf = vec![0u8; desc_len.max(0) as usize];
                            if mem.read(&caller, title_ptr as usize, &mut tbuf).is_ok()
                                && mem.read(&caller, desc_ptr as usize, &mut dbuf).is_ok()
                                && let (Ok(title), Ok(desc)) =
                                    (std::str::from_utf8(&tbuf), std::str::from_utf8(&dbuf))
                            {
                                crate::virtual_queue::send_toast(
                                    target,
                                    title,
                                    desc,
                                    icon_item_id as u32,
                                    frame,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_toast: {e}"))?;

        // Host imports: draw map
        linker
            .define(
                "env",
                "quill_draw_map",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     map_id: i32,
                     start_x: i32,
                     start_y: i32,
                     width: i32,
                     height: i32,
                     colors_ptr: i32,
                     colors_len: i32| {
                        let target = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut colors = vec![0u8; colors_len.max(0) as usize];
                            if mem.read(&caller, colors_ptr as usize, &mut colors).is_ok() {
                                crate::virtual_queue::draw_map(
                                    target,
                                    map_id,
                                    start_x as u8,
                                    start_y as u8,
                                    width as u8,
                                    height as u8,
                                    colors,
                                );
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_draw_map: {e}"))?;

        // Host imports: set block batch
        linker
            .define(
                "env",
                "quill_set_block_batch",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, blocks_ptr: i32, count: i32| {
                        if count <= 0 {
                            return;
                        }
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let byte_len = (count as usize) * 16;
                            let mut buf = vec![0u8; byte_len];
                            if mem.read(&caller, blocks_ptr as usize, &mut buf).is_ok() {
                                let mut blocks = Vec::with_capacity(count as usize);
                                for chunk in buf.as_chunks::<16>().0 {
                                    let x = i32::from_le_bytes(chunk[0..4].try_into().unwrap());
                                    let y = i32::from_le_bytes(chunk[4..8].try_into().unwrap());
                                    let z = i32::from_le_bytes(chunk[8..12].try_into().unwrap());
                                    let state =
                                        u32::from_le_bytes(chunk[12..16].try_into().unwrap());
                                    blocks.push((quill_api::BlockPos::new(x, y, z), state));
                                }
                                crate::virtual_queue::set_block_batch(blocks);
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_block_batch: {e}"))?;

        // Host imports: register global permission hook from WASM
        let perm_store_cell = store_arc_cell.clone();
        let perm_inst_cell = instance_cell.clone();
        let perm_data = data.clone();
        linker
            .define(
                "env",
                "quill_register_permission_hook",
                wasmi::Func::wrap(&mut store, move |_caller: wasmi::Caller<WasmStoreData>| {
                    let store_cell = perm_store_cell.clone();
                    let inst_cell = perm_inst_cell.clone();
                    let d_cell = perm_data.clone();
                    crate::manager::set_permission_hook(Some(Arc::new(move |uuid, node| {
                        if let Ok(mut d) = d_cell.lock() {
                            d.active_permission_node = node.to_string();
                        }
                        let store_arc = store_cell.lock().ok()?.clone()?;
                        let instance = *inst_cell.lock().ok()?;
                        let instance = instance?;
                        let mut store = store_arc.try_lock().ok()?;
                        let _ = store.set_fuel(WASM_CALL_FUEL);
                        if let Ok(func) = instance
                            .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_check_permission")
                        {
                            let uuid_hi = (uuid >> 64) as i64;
                            let uuid_lo = uuid as i64;
                            match func.call(&mut *store, (uuid_hi, uuid_lo)) {
                                Ok(1) => return Some(true),
                                Ok(0) => return Some(false),
                                _ => return None,
                            }
                        }
                        None
                    })));
                }),
            )
            .map_err(|e| format!("Failed to link quill_register_permission_hook: {e}"))?;

        // Host imports: get permission node being checked
        let get_perm_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_permission_node",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let node = if let Ok(d) = get_perm_data.lock() {
                            d.active_permission_node.clone()
                        } else {
                            return -1;
                        };
                        let bytes = node.as_bytes();
                        let len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..len])
                                .is_ok()
                        {
                            return len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_permission_node: {e}"))?;

        // Host imports: get active chat message
        let chat_msg_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_chat_message",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let msg = if let Ok(d) = chat_msg_data.lock() {
                            d.active_chat_message.clone()
                        } else {
                            return -1;
                        };
                        let bytes = msg.as_bytes();
                        let len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..len])
                                .is_ok()
                        {
                            return len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_chat_message: {e}"))?;

        let packet_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_packet_data",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let bytes = if let Ok(d) = packet_data.lock() {
                            d.active_packet_data.clone()
                        } else {
                            return -1;
                        };
                        let len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..len])
                                .is_ok()
                        {
                            return len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_packet_data: {e}"))?;

        // Host imports: register placeholder expansion from WASM
        let pl_store_cell = store_arc_cell.clone();
        let pl_inst_cell = instance_cell.clone();
        let pl_data = data.clone();
        linker
            .define(
                "env",
                "quill_register_placeholder",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, id_ptr: i32, id_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; id_len.max(0) as usize];
                            if mem.read(&caller, id_ptr as usize, &mut buf).is_ok()
                                && let Ok(id) = std::str::from_utf8(&buf)
                            {
                                let expansion = WasmPlaceholderExpansion {
                                    identifier: id.trim().to_ascii_lowercase(),
                                    store_cell: pl_store_cell.clone(),
                                    instance_cell: pl_inst_cell.clone(),
                                    data: pl_data.clone(),
                                };
                                crate::placeholder::register_expansion(Box::new(expansion));
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_placeholder: {e}"))?;

        // Host imports: get placeholder param
        let ph_param_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_placeholder_param",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let param = if let Ok(d) = ph_param_data.lock() {
                            d.active_placeholder_param.clone()
                        } else {
                            return -1;
                        };
                        let bytes = param.as_bytes();
                        let len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..len])
                                .is_ok()
                        {
                            return len as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_placeholder_param: {e}"))?;

        // Host imports: set placeholder result
        let ph_res_data = data.clone();
        linker
            .define(
                "env",
                "quill_set_placeholder_result",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, res_ptr: i32, res_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; res_len.max(0) as usize];
                            if mem.read(&caller, res_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                                && let Ok(mut d) = ph_res_data.lock()
                            {
                                d.active_placeholder_result = Some(s.to_string());
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_placeholder_result: {e}"))?;

        // Host imports: parse/set placeholders in text
        linker
            .define(
                "env",
                "quill_set_placeholders",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     text_ptr: i32,
                     text_len: i32,
                     out_ptr: i32,
                     max_out_len: i32|
                     -> i32 {
                        let uuid = if uuid_hi == 0 && uuid_lo == 0 {
                            None
                        } else {
                            Some(((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128))
                        };
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; text_len.max(0) as usize];
                            if mem.read(&caller, text_ptr as usize, &mut buf).is_ok()
                                && let Ok(text) = std::str::from_utf8(&buf)
                            {
                                let player_ref = uuid.map(|u| {
                                    let name = crate::manager::find_player_name_by_uuid(u)
                                        .unwrap_or_else(|| "Unknown".to_string());
                                    quill_api::types::PlayerRef::new(u, name)
                                });
                                let res =
                                    crate::placeholder::set_placeholders(player_ref.as_ref(), text);
                                let bytes = res.as_bytes();
                                let len = bytes.len().min(max_out_len.max(0) as usize);
                                if mem
                                    .write(&mut caller, out_ptr as usize, &bytes[..len])
                                    .is_ok()
                                {
                                    return len as i32;
                                }
                            }
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_placeholders: {e}"))?;

        // Host imports: set chat format
        linker
            .define(
                "env",
                "quill_set_chat_format",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, fmt_ptr: i32, fmt_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; fmt_len.max(0) as usize];
                            if mem.read(&caller, fmt_ptr as usize, &mut buf).is_ok()
                                && let Ok(fmt) = std::str::from_utf8(&buf)
                            {
                                crate::manager::set_chat_format(fmt.trim_end_matches('\0'));
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_chat_format: {e}"))?;

        let chat_result_data = data.clone();
        linker
            .define(
                "env",
                "quill_set_chat_result",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>, res_ptr: i32, res_len: i32| {
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                        {
                            let mut buf = vec![0u8; res_len.max(0) as usize];
                            if mem.read(&caller, res_ptr as usize, &mut buf).is_ok()
                                && let Ok(s) = std::str::from_utf8(&buf)
                                && let Ok(mut d) = chat_result_data.lock()
                            {
                                d.active_chat_result = Some(s.to_string());
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_chat_result: {e}"))?;

        fn read_wasm_str(
            caller: &wasmi::Caller<WasmStoreData>,
            ptr: i32,
            len: i32,
        ) -> Option<String> {
            let mem = caller
                .get_export("memory")
                .and_then(wasmi::Extern::into_memory)?;
            let mut buf = vec![0u8; len.max(0) as usize];
            mem.read(caller, ptr as usize, &mut buf).ok()?;
            String::from_utf8(buf).ok()
        }

        fn read_wasm_bytes(
            caller: &wasmi::Caller<WasmStoreData>,
            ptr: i32,
            len: i32,
        ) -> Option<Vec<u8>> {
            let mem = caller
                .get_export("memory")
                .and_then(wasmi::Extern::into_memory)?;
            let mut buf = vec![0u8; len.max(0) as usize];
            mem.read(caller, ptr as usize, &mut buf).ok()?;
            Some(buf)
        }

        fn write_wasm_str(
            caller: &mut wasmi::Caller<WasmStoreData>,
            ptr: i32,
            max_len: i32,
            s: &str,
        ) -> i32 {
            let Some(mem) = caller
                .get_export("memory")
                .and_then(wasmi::Extern::into_memory)
            else {
                return -1;
            };
            let bytes = s.as_bytes();
            let len = bytes.len().min(max_len.max(0) as usize);
            if mem.write(caller, ptr as usize, &bytes[..len]).is_ok() {
                len as i32
            } else {
                -1
            }
        }

        linker
            .define(
                "env",
                "quill_shared_set_str",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     k_ptr: i32,
                     k_len: i32,
                     v_ptr: i32,
                     v_len: i32| {
                        if let (Some(k), Some(v)) = (
                            read_wasm_str(&caller, k_ptr, k_len),
                            read_wasm_str(&caller, v_ptr, v_len),
                        ) {
                            crate::manager::shared_set_str(k, v);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_set_str: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_get_str",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     k_ptr: i32,
                     k_len: i32,
                     out_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(k) = read_wasm_str(&caller, k_ptr, k_len) else {
                            return -1;
                        };
                        let Some(val) = crate::manager::shared_get_str(&k) else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, out_ptr, max_len, &val)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_get_str: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_set_i64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: i64| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len) {
                            crate::manager::shared_set_i64(k, val);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_set_i64: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_get_i64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i64 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| crate::manager::shared_get_i64(&k))
                            .unwrap_or(0)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_get_i64: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_set_f64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: f64| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len) {
                            crate::manager::shared_set_f64(k, val);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_set_f64: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_get_f64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> f64 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| crate::manager::shared_get_f64(&k))
                            .unwrap_or(0.0)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_get_f64: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_set_bool",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: i32| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len) {
                            crate::manager::shared_set_bool(k, val != 0);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_set_bool: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_get_bool",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i32 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| crate::manager::shared_get_bool(&k))
                            .map_or(-1, i32::from)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_get_bool: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_has",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i32 {
                        let Some(k) = read_wasm_str(&caller, k_ptr, k_len) else {
                            return 0;
                        };
                        i32::from(
                            crate::manager::shared_store()
                                .read()
                                .is_ok_and(|s| s.contains_key(&k)),
                        )
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_has: {e}"))?;

        linker
            .define(
                "env",
                "quill_shared_delete",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i32 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .map_or(0, |k| i32::from(crate::manager::shared_delete(&k)))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_shared_delete: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_set_str",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     k_ptr: i32,
                     k_len: i32,
                     v_ptr: i32,
                     v_len: i32| {
                        if let (Some(k), Some(v)) = (
                            read_wasm_str(&caller, k_ptr, k_len),
                            read_wasm_str(&caller, v_ptr, v_len),
                        ) && let Ok(mut ctx) = crate::manager::active_event_context().lock()
                        {
                            ctx.set_str(k, v);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_set_str: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_get_str",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     k_ptr: i32,
                     k_len: i32,
                     out_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(k) = read_wasm_str(&caller, k_ptr, k_len) else {
                            return -1;
                        };
                        let val = crate::manager::active_event_context()
                            .lock()
                            .ok()
                            .and_then(|ctx| ctx.get_str(&k).map(str::to_string));
                        match val {
                            Some(s) => write_wasm_str(&mut caller, out_ptr, max_len, &s),
                            None => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_get_str: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_set_i64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: i64| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len)
                            && let Ok(mut ctx) = crate::manager::active_event_context().lock()
                        {
                            ctx.set_i64(k, val);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_set_i64: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_get_i64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i64 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| {
                                crate::manager::active_event_context()
                                    .lock()
                                    .ok()
                                    .and_then(|ctx| ctx.get_i64(&k))
                            })
                            .unwrap_or(0)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_get_i64: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_set_f64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: f64| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len)
                            && let Ok(mut ctx) = crate::manager::active_event_context().lock()
                        {
                            ctx.set_f64(k, val);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_set_f64: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_get_f64",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> f64 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| {
                                crate::manager::active_event_context()
                                    .lock()
                                    .ok()
                                    .and_then(|ctx| ctx.get_f64(&k))
                            })
                            .unwrap_or(0.0)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_get_f64: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_set_bool",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32, val: i32| {
                        if let Some(k) = read_wasm_str(&caller, k_ptr, k_len)
                            && let Ok(mut ctx) = crate::manager::active_event_context().lock()
                        {
                            ctx.set_bool(k, val != 0);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_set_bool: {e}"))?;

        linker
            .define(
                "env",
                "quill_event_get_bool",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, k_ptr: i32, k_len: i32| -> i32 {
                        read_wasm_str(&caller, k_ptr, k_len)
                            .and_then(|k| {
                                crate::manager::active_event_context()
                                    .lock()
                                    .ok()
                                    .and_then(|ctx| ctx.get_bool(&k))
                            })
                            .map_or(-1, i32::from)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_event_get_bool: {e}"))?;

        let prio_plugin_name = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_set_event_priority",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          ev_ptr: i32,
                          ev_len: i32,
                          prio: i32|
                          -> i32 {
                        let Some(ev) = read_wasm_str(&caller, ev_ptr, ev_len) else {
                            return 0;
                        };
                        let Some(p) = u8::try_from(prio)
                            .ok()
                            .and_then(quill_api::event::EventPriority::from_u8)
                        else {
                            return 0;
                        };
                        crate::manager::set_plugin_event_priority(&prio_plugin_name, &ev, p);
                        1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_event_priority: {e}"))?;

        linker
            .define(
                "env",
                "quill_register_custom_item",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     base_ptr: i32,
                     base_len: i32,
                     cmd: i32| {
                        let Some(name) = read_wasm_str(&caller, name_ptr, name_len) else {
                            return;
                        };
                        let Some(base) = read_wasm_str(&caller, base_ptr, base_len) else {
                            return;
                        };
                        let cmd = (cmd != 0 && cmd != i32::MIN).then_some(cmd);
                        crate::manager::register_custom_item(&name, &base, None, cmd);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_custom_item: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_packet_data",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, ptr: i32, len: i32| {
                        if let Some(bytes) = read_wasm_bytes(&caller, ptr, len) {
                            crate::manager::set_packet_data_override(bytes);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_packet_data: {e}"))?;

        linker
            .define(
                "env",
                "quill_register_custom_block",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     state_id: i32| {
                        if let Some(name) = read_wasm_str(&caller, name_ptr, name_len) {
                            crate::manager::register_custom_block(&name, state_id as u32);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_custom_block: {e}"))?;

        linker
            .define(
                "env",
                "quill_register_custom_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     base_ptr: i32,
                     base_len: i32| {
                        let Some(name) = read_wasm_str(&caller, name_ptr, name_len) else {
                            return;
                        };
                        let Some(base) = read_wasm_str(&caller, base_ptr, base_len) else {
                            return;
                        };
                        crate::manager::register_custom_entity(&name, &base);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_register_custom_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_block",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     x: i32,
                     y: i32,
                     z: i32,
                     ptr: i32,
                     len: i32| {
                        if let Some(name) = read_wasm_str(&caller, ptr, len) {
                            crate::virtual_queue::set_custom_block(x, y, z, &name);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_block: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_block_hardness",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, ptr: i32, len: i32, hardness: f32| {
                        if let Some(name) = read_wasm_str(&caller, ptr, len) {
                            crate::manager::set_custom_block_hardness(&name, hardness);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_block_hardness: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_block_drops",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     item_ptr: i32,
                     item_len: i32,
                     count: i32| {
                        if let (Some(name), Some(item)) = (
                            read_wasm_str(&caller, name_ptr, name_len),
                            read_wasm_str(&caller, item_ptr, item_len),
                        ) {
                            crate::manager::set_custom_block_drops(
                                &name,
                                &item,
                                count.max(1) as u32,
                            );
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_block_drops: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_entity_health",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, ptr: i32, len: i32, health: f32| {
                        if let Some(name) = read_wasm_str(&caller, ptr, len) {
                            crate::manager::set_custom_entity_health(&name, health);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_entity_health: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_offline_player_data",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          uuid_hi: i64,
                          uuid_lo: i64,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some(data) = crate::manager::load_offline_player_data(uuid) else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, buf_ptr, max_len, &data.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_offline_player_data: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_player_position",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     out_ptr: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some((x, y, z, yaw, pitch)) = crate::manager::get_player_position(uuid)
                        else {
                            return -1;
                        };
                        let mut bytes = Vec::with_capacity(32);
                        bytes.extend_from_slice(&x.to_le_bytes());
                        bytes.extend_from_slice(&y.to_le_bytes());
                        bytes.extend_from_slice(&z.to_le_bytes());
                        bytes.extend_from_slice(&yaw.to_le_bytes());
                        bytes.extend_from_slice(&pitch.to_le_bytes());
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem.write(&mut caller, out_ptr as usize, &bytes).is_ok()
                        {
                            return 1;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_player_position: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_player_health",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     out_ptr: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some((health, food)) = crate::manager::get_player_health(uuid) else {
                            return -1;
                        };
                        let mut bytes = Vec::with_capacity(8);
                        bytes.extend_from_slice(&health.to_le_bytes());
                        bytes.extend_from_slice(&food.to_le_bytes());
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem.write(&mut caller, out_ptr as usize, &bytes).is_ok()
                        {
                            return 1;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_player_health: {e}"))?;

        linker
            .define(
                "env",
                "quill_pack_build_and_serve",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     url_ptr: i32,
                     url_max: i32,
                     hash_ptr: i32,
                     hash_max: i32|
                     -> i32 {
                        let (url, hash) = crate::pack_server::pack_build_and_serve();
                        let url_len = write_wasm_str(&mut caller, url_ptr, url_max, &url);
                        let hash_len = write_wasm_str(&mut caller, hash_ptr, hash_max, &hash);
                        if url_len >= 0 && hash_len >= 0 { 1 } else { -1 }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pack_build_and_serve: {e}"))?;

        linker
            .define(
                "env",
                "quill_send_resource_pack",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     url_ptr: i32,
                     url_len: i32,
                     hash_ptr: i32,
                     hash_len: i32,
                     required: i32,
                     prompt_ptr: i32,
                     prompt_len: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some(url) = read_wasm_str(&caller, url_ptr, url_len) else {
                            return;
                        };
                        let Some(hash) = read_wasm_str(&caller, hash_ptr, hash_len) else {
                            return;
                        };
                        let prompt = if prompt_len > 0 {
                            read_wasm_str(&caller, prompt_ptr, prompt_len)
                        } else {
                            None
                        };
                        crate::virtual_queue::send_resource_pack(
                            uuid,
                            &url,
                            &hash,
                            required != 0,
                            prompt.as_deref(),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_send_resource_pack: {e}"))?;

        linker
            .define(
                "env",
                "quill_teleport_virtual_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     target_hi: i64,
                     target_lo: i64,
                     entity_id: i32,
                     x_bits: i64,
                     y_bits: i64,
                     z_bits: i64,
                     yaw_bits: i32,
                     pitch_bits: i32| {
                        let target = if target_hi == 0 && target_lo == 0 {
                            None
                        } else {
                            Some(((target_hi as u128) << 64) | (target_lo as u64 as u128))
                        };
                        crate::virtual_queue::teleport_virtual_entity(
                            target,
                            entity_id,
                            f64::from_bits(x_bits as u64),
                            f64::from_bits(y_bits as u64),
                            f64::from_bits(z_bits as u64),
                            f32::from_bits(yaw_bits as u32),
                            f32::from_bits(pitch_bits as u32),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_teleport_virtual_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_drop_item",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     x: f64,
                     y: f64,
                     z: f64,
                     item_id: i32,
                     count: i32| {
                        crate::virtual_queue::drop_item(
                            x,
                            y,
                            z,
                            quill_api::item::ItemStack::new(item_id, count.max(1)),
                        );
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_drop_item: {e}"))?;

        linker
            .define(
                "env",
                "quill_summon_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     kind_ptr: i32,
                     kind_len: i32,
                     x: f64,
                     y: f64,
                     z: f64,
                     nbt_ptr: i32,
                     nbt_len: i32| {
                        let Some(kind) = read_wasm_str(&caller, kind_ptr, kind_len) else {
                            return;
                        };
                        let nbt = if nbt_len > 0 {
                            read_wasm_str(&caller, nbt_ptr, nbt_len)
                        } else {
                            None
                        };
                        crate::virtual_queue::summon_entity(&kind, x, y, z, nbt.as_deref());
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_summon_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_death_keep",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     keep_inventory: i32,
                     keep_level: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::set_death_keep(uuid, keep_inventory != 0, keep_level != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_death_keep: {e}"))?;

        linker
            .define(
                "env",
                "quill_create_custom_inventory",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     id: i32,
                     size: i32,
                     title_ptr: i32,
                     title_len: i32| {
                        let title =
                            read_wasm_str(&caller, title_ptr, title_len).unwrap_or_default();
                        crate::manager::create_custom_inventory(id, size.max(0) as usize, &title);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_create_custom_inventory: {e}"))?;

        linker
            .define(
                "env",
                "quill_remove_custom_inventory",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, id: i32| -> i32 {
                        i32::from(crate::manager::remove_custom_inventory(id))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_remove_custom_inventory: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_inventory_slot",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     id: i32,
                     slot: i32,
                     item_id: i32,
                     count: i32,
                     name_ptr: i32,
                     name_len: i32,
                     custom_model_data: i32| {
                        let name = if name_len > 0 {
                            read_wasm_str(&caller, name_ptr, name_len)
                        } else {
                            None
                        };
                        let item = (item_id > 0 && count > 0).then(|| {
                            let mut stack = quill_api::item::ItemStack::new(item_id, count);
                            stack.custom_name = name;
                            if custom_model_data != 0 && custom_model_data != i32::MIN {
                                stack.custom_model_data = Some(custom_model_data);
                            }
                            stack
                        });
                        crate::manager::set_custom_inventory_slot(id, slot.max(0) as usize, item);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_inventory_slot: {e}"))?;

        linker
            .define(
                "env",
                "quill_open_custom_inventory",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     id: i32,
                     menu_type: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::open_custom_inventory(uuid, id, menu_type);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_open_custom_inventory: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_custom_inventory_interactive",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, id: i32, interactive: i32| {
                        crate::manager::set_custom_inventory_interactive(id, interactive != 0);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_custom_inventory_interactive: {e}"))?;

        let address_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_player_address",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let address = if let Ok(d) = address_data.lock() {
                            d.active_address.clone()
                        } else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, buf_ptr, max_len, &address)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_player_address: {e}"))?;

        let event_name_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_event_name",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let name = if let Ok(d) = event_name_data.lock() {
                            d.active_event_name.clone()
                        } else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, buf_ptr, max_len, &name)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_event_name: {e}"))?;

        let event_payload_data = data.clone();
        linker
            .define(
                "env",
                "quill_get_event_payload",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          buf_ptr: i32,
                          max_len: i32|
                          -> i32 {
                        let payload = if let Ok(d) = event_payload_data.lock() {
                            d.active_event_payload.clone()
                        } else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, buf_ptr, max_len, &payload)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_event_payload: {e}"))?;

        linker
            .define(
                "env",
                "quill_find_known_uuid_by_name",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     hi_ptr: i32,
                     lo_ptr: i32|
                     -> i32 {
                        let Some(name) = read_wasm_str(&caller, name_ptr, name_len) else {
                            return 0;
                        };
                        let Some(uuid) = crate::manager::find_known_uuid_by_name(&name) else {
                            return 0;
                        };
                        let hi = ((uuid >> 64) as i64).to_le_bytes();
                        let lo = (uuid as i64).to_le_bytes();
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem.write(&mut caller, hi_ptr as usize, &hi).is_ok()
                            && mem.write(&mut caller, lo_ptr as usize, &lo).is_ok()
                        {
                            return 1;
                        }
                        0
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_find_known_uuid_by_name: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_known_names",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let text = serde_json::to_string(&crate::manager::get_known_names(uuid))
                            .unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_known_names: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_known_ips",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let text = serde_json::to_string(&crate::manager::get_known_ips(uuid))
                            .unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_known_ips: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_known_uuids_by_ip",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     ip_ptr: i32,
                     ip_len: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(ip) = read_wasm_str(&caller, ip_ptr, ip_len) else {
                            return -1;
                        };
                        let ids: Vec<String> = crate::manager::get_known_uuids_by_ip(&ip)
                            .into_iter()
                            .map(|u| u.to_string())
                            .collect();
                        let text = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_known_uuids_by_ip: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_known_uuids_by_name",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     name_ptr: i32,
                     name_len: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(name) = read_wasm_str(&caller, name_ptr, name_len) else {
                            return -1;
                        };
                        let ids: Vec<String> = crate::manager::get_known_uuids_by_name(&name)
                            .into_iter()
                            .map(|u| u.to_string())
                            .collect();
                        let text = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_known_uuids_by_name: {e}"))?;

        linker
            .define(
                "env",
                "quill_read_server_file",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     path_ptr: i32,
                     path_len: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(path) = read_wasm_str(&caller, path_ptr, path_len) else {
                            return -1;
                        };
                        let Some(bytes) = crate::manager::read_server_file(&path) else {
                            return -1;
                        };
                        let len = bytes.len().min(max_len.max(0) as usize);
                        if let Some(mem) = caller
                            .get_export("memory")
                            .and_then(wasmi::Extern::into_memory)
                            && mem
                                .write(&mut caller, buf_ptr as usize, &bytes[..len])
                                .is_ok()
                        {
                            return bytes.len() as i32;
                        }
                        -1
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_read_server_file: {e}"))?;

        linker
            .define(
                "env",
                "quill_write_server_file",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     path_ptr: i32,
                     path_len: i32,
                     data_ptr: i32,
                     data_len: i32|
                     -> i32 {
                        let Some(path) = read_wasm_str(&caller, path_ptr, path_len) else {
                            return 0;
                        };
                        let Some(data) = read_wasm_bytes(&caller, data_ptr, data_len) else {
                            return 0;
                        };
                        i32::from(crate::manager::write_server_file(&path, &data))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_write_server_file: {e}"))?;

        linker
            .define(
                "env",
                "quill_pdc_set",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     scope_ptr: i32,
                     scope_len: i32,
                     key_ptr: i32,
                     key_len: i32,
                     value_ptr: i32,
                     value_len: i32| {
                        let Some(scope) = read_wasm_str(&caller, scope_ptr, scope_len) else {
                            return;
                        };
                        let Some(key) = read_wasm_str(&caller, key_ptr, key_len) else {
                            return;
                        };
                        let Some(value) = read_wasm_str(&caller, value_ptr, value_len) else {
                            return;
                        };
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&value) {
                            crate::manager::pdc_set(&scope, &key, value);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pdc_set: {e}"))?;

        linker
            .define(
                "env",
                "quill_pdc_get",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     scope_ptr: i32,
                     scope_len: i32,
                     key_ptr: i32,
                     key_len: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(scope) = read_wasm_str(&caller, scope_ptr, scope_len) else {
                            return -1;
                        };
                        let Some(key) = read_wasm_str(&caller, key_ptr, key_len) else {
                            return -1;
                        };
                        let Some(value) = crate::manager::pdc_get(&scope, &key) else {
                            return -1;
                        };
                        write_wasm_str(&mut caller, buf_ptr, max_len, &value.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pdc_get: {e}"))?;

        linker
            .define(
                "env",
                "quill_pdc_delete",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     scope_ptr: i32,
                     scope_len: i32,
                     key_ptr: i32,
                     key_len: i32|
                     -> i32 {
                        let (Some(scope), Some(key)) = (
                            read_wasm_str(&caller, scope_ptr, scope_len),
                            read_wasm_str(&caller, key_ptr, key_len),
                        ) else {
                            return 0;
                        };
                        i32::from(crate::manager::pdc_delete(&scope, &key))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pdc_delete: {e}"))?;

        linker
            .define(
                "env",
                "quill_pdc_keys",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     scope_ptr: i32,
                     scope_len: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(scope) = read_wasm_str(&caller, scope_ptr, scope_len) else {
                            return -1;
                        };
                        let text = serde_json::to_string(&crate::manager::pdc_keys(&scope))
                            .unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_pdc_keys: {e}"))?;

        linker
            .define(
                "env",
                "quill_economy_balance",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, uuid_hi: i64, uuid_lo: i64| -> f64 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::economy_balance(uuid)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_economy_balance: {e}"))?;

        linker
            .define(
                "env",
                "quill_economy_set_balance",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     amount: f64| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::economy_set_balance(uuid, amount);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_economy_set_balance: {e}"))?;

        linker
            .define(
                "env",
                "quill_economy_deposit",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     amount: f64|
                     -> f64 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::economy_deposit(uuid, amount)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_economy_deposit: {e}"))?;

        linker
            .define(
                "env",
                "quill_economy_withdraw",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     amount: f64|
                     -> f64 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        crate::manager::economy_withdraw(uuid, amount).unwrap_or(-1.0)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_economy_withdraw: {e}"))?;

        let async_plugin = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_schedule_async_later",
                wasmi::Func::wrap(
                    &mut store,
                    move |caller: wasmi::Caller<WasmStoreData>,
                          cb_ptr: i32,
                          cb_len: i32,
                          delay_ms: i64| {
                        if let Some(callback) = read_wasm_str(&caller, cb_ptr, cb_len) {
                            crate::manager::schedule_async_later(
                                &async_plugin,
                                &callback,
                                delay_ms.max(0) as u64,
                            );
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_schedule_async_later: {e}"))?;

        linker
            .define(
                "env",
                "quill_write_offline_player_data",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     snbt_ptr: i32,
                     snbt_len: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some(snbt) = read_wasm_str(&caller, snbt_ptr, snbt_len) else {
                            return 0;
                        };
                        i32::from(crate::manager::write_offline_player_data(uuid, &snbt))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_write_offline_player_data: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_custom_inventory_slot",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     id: i32,
                     slot: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(item) =
                            crate::manager::get_custom_inventory_slot(id, slot.max(0) as usize)
                        else {
                            return -1;
                        };
                        let value = serde_json::json!({
                            "item_id": item.item_id,
                            "count": item.count,
                            "custom_name": item.custom_name,
                            "custom_model_data": item.custom_model_data,
                        });
                        write_wasm_str(&mut caller, buf_ptr, max_len, &value.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_custom_inventory_slot: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_entities",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>, buf_ptr: i32, max_len: i32| -> i32 {
                        let list: Vec<serde_json::Value> = crate::manager::list_entity_snapshots()
                            .into_iter()
                            .map(|e| {
                                serde_json::json!({
                                    "id": e.id,
                                    "kind": e.kind,
                                    "x": e.x,
                                    "y": e.y,
                                    "z": e.z,
                                    "health": e.health,
                                })
                            })
                            .collect();
                        let text =
                            serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_entities: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_entity",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     id: i32,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let Some(e) = crate::manager::get_entity_snapshot(id) else {
                            return -1;
                        };
                        let value = serde_json::json!({
                            "id": e.id,
                            "kind": e.kind,
                            "x": e.x,
                            "y": e.y,
                            "z": e.z,
                            "health": e.health,
                        });
                        write_wasm_str(&mut caller, buf_ptr, max_len, &value.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_entity: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_connect",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     host_ptr: i32,
                     host_len: i32,
                     port: i32,
                     timeout_ms: i64|
                     -> i64 {
                        let Some(host) = read_wasm_str(&caller, host_ptr, host_len) else {
                            return -1;
                        };
                        match crate::net::tcp_connect(&host, port as u16, timeout_ms.max(1) as u64)
                        {
                            Ok(id) => id as i64,
                            Err(_) => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_connect: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_send",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>, id: i64, ptr: i32, len: i32| -> i32 {
                        let Some(data) = read_wasm_bytes(&caller, ptr, len) else {
                            return -1;
                        };
                        match crate::net::tcp_send(id as u64, &data) {
                            Ok(sent) => sent as i32,
                            Err(_) => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_send: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_recv",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     id: i64,
                     out_ptr: i32,
                     max_len: i32,
                     timeout_ms: i64|
                     -> i32 {
                        match crate::net::tcp_recv(
                            id as u64,
                            max_len.max(0) as usize,
                            timeout_ms.max(1) as u64,
                        ) {
                            Ok(bytes) => {
                                if let Some(mem) = caller
                                    .get_export("memory")
                                    .and_then(wasmi::Extern::into_memory)
                                    && mem.write(&mut caller, out_ptr as usize, &bytes).is_ok()
                                {
                                    bytes.len() as i32
                                } else {
                                    -1
                                }
                            }
                            Err(e) if e == "timeout" => -2,
                            Err(_) => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_recv: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_close",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, id: i64| -> i32 {
                        i32::from(crate::net::tcp_close(id as u64))
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_close: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_listen",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     host_ptr: i32,
                     host_len: i32,
                     port: i32|
                     -> i64 {
                        let Some(host) = read_wasm_str(&caller, host_ptr, host_len) else {
                            return -1;
                        };
                        match crate::net::tcp_listen(&host, port as u16) {
                            Ok(id) => id as i64,
                            Err(_) => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_listen: {e}"))?;

        linker
            .define(
                "env",
                "quill_tcp_accept",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, id: i64, timeout_ms: i64| -> i64 {
                        match crate::net::tcp_accept(id as u64, timeout_ms.max(1) as u64) {
                            Ok(conn) => conn as i64,
                            Err(_) => -1,
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_tcp_accept: {e}"))?;

        linker
            .define(
                "env",
                "quill_mob_navigate",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     x: f64,
                     y: f64,
                     z: f64,
                     reach: i32,
                     speed: f64| {
                        crate::virtual_queue::mob_navigate(entity_id, x, y, z, reach, speed);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_mob_navigate: {e}"))?;

        linker
            .define(
                "env",
                "quill_mob_follow",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     target_entity_id: i32,
                     speed: f64| {
                        crate::virtual_queue::mob_follow(entity_id, target_entity_id, speed);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_mob_follow: {e}"))?;

        linker
            .define(
                "env",
                "quill_mob_stop",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>, entity_id: i32| {
                        crate::virtual_queue::mob_stop(entity_id);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_mob_stop: {e}"))?;

        linker
            .define(
                "env",
                "quill_mob_look_at",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     x: f64,
                     y: f64,
                     z: f64| {
                        crate::virtual_queue::mob_look_at(entity_id, x, y, z);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_mob_look_at: {e}"))?;

        linker
            .define(
                "env",
                "quill_mob_attack",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     target_entity_id: i32| {
                        crate::virtual_queue::mob_attack(entity_id, target_entity_id);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_mob_attack: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_entity_rotation",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     yaw: f32,
                     pitch: f32| {
                        crate::virtual_queue::set_entity_rotation(entity_id, yaw, pitch);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_entity_rotation: {e}"))?;

        linker
            .define(
                "env",
                "quill_merge_entity_nbt",
                wasmi::Func::wrap(
                    &mut store,
                    |caller: wasmi::Caller<WasmStoreData>,
                     entity_id: i32,
                     nbt_ptr: i32,
                     nbt_len: i32| {
                        if let Some(nbt) = read_wasm_str(&caller, nbt_ptr, nbt_len) {
                            crate::virtual_queue::merge_entity_nbt(entity_id, &nbt);
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_merge_entity_nbt: {e}"))?;

        linker
            .define(
                "env",
                "quill_set_player_inventory_slot",
                wasmi::Func::wrap(
                    &mut store,
                    |_caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     slot: i32,
                     item_id: i32,
                     count: i32| {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let item = (item_id > 0)
                            .then(|| quill_api::item::ItemStack::new(item_id, count.max(1)));
                        crate::virtual_queue::set_player_inventory_slot(uuid, slot, item);
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_set_player_inventory_slot: {e}"))?;

        linker
            .define(
                "env",
                "quill_get_player_inventory",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     uuid_hi: i64,
                     uuid_lo: i64,
                     buf_ptr: i32,
                     max_len: i32|
                     -> i32 {
                        let uuid = ((uuid_hi as u128) << 64) | (uuid_lo as u64 as u128);
                        let Some(inventory) = crate::manager::get_player_inventory(uuid) else {
                            return -1;
                        };
                        let list: Vec<serde_json::Value> = inventory
                            .into_iter()
                            .enumerate()
                            .filter_map(|(i, item)| {
                                item.map(|item| {
                                    serde_json::json!({
                                        "slot": i,
                                        "item_id": item.item_id,
                                        "count": item.count,
                                        "custom_name": item.custom_name,
                                        "custom_model_data": item.custom_model_data,
                                    })
                                })
                            })
                            .collect();
                        let text =
                            serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string());
                        write_wasm_str(&mut caller, buf_ptr, max_len, &text)
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_get_player_inventory: {e}"))?;

        linker
            .define(
                "env",
                "quill_list_ops",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>, out_ptr: i32, out_max: i32| -> i32 {
                        let payload = serde_json::json!({
                            "ops": crate::manager::api_op_names(),
                            "actions": quill_api::virtual_world::ACTION_NAMES,
                        });
                        write_wasm_str(&mut caller, out_ptr, out_max, &payload.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_list_ops: {e}"))?;

        linker
            .define(
                "env",
                "quill_call",
                wasmi::Func::wrap(
                    &mut store,
                    |mut caller: wasmi::Caller<WasmStoreData>,
                     op_ptr: i32,
                     op_len: i32,
                     args_ptr: i32,
                     args_len: i32,
                     out_ptr: i32,
                     out_max: i32|
                     -> i32 {
                        let Some(op) = read_wasm_str(&caller, op_ptr, op_len) else {
                            let err = serde_json::json!({
                                "ok": false,
                                "error": "invalid op string"
                            });
                            return write_wasm_str(&mut caller, out_ptr, out_max, &err.to_string());
                        };
                        let args_text = if args_len > 0 {
                            read_wasm_str(&caller, args_ptr, args_len).unwrap_or_default()
                        } else {
                            String::new()
                        };
                        let args = if args_text.trim().is_empty() {
                            serde_json::Value::Null
                        } else {
                            match serde_json::from_str::<serde_json::Value>(&args_text) {
                                Ok(value) => value,
                                Err(e) => {
                                    let err = serde_json::json!({
                                        "ok": false,
                                        "error": format!("invalid args JSON: {e}")
                                    });
                                    return write_wasm_str(
                                        &mut caller,
                                        out_ptr,
                                        out_max,
                                        &err.to_string(),
                                    );
                                }
                            }
                        };
                        let response =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                crate::manager::api_call(&op, &args)
                            }));
                        let payload = match response {
                            Ok(Ok(result)) => serde_json::json!({
                                "ok": true,
                                "result": result
                            }),
                            Ok(Err(error)) => serde_json::json!({
                                "ok": false,
                                "error": error
                            }),
                            Err(_) => serde_json::json!({
                                "ok": false,
                                "error": "internal quill error"
                            }),
                        };
                        write_wasm_str(&mut caller, out_ptr, out_max, &payload.to_string())
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_call: {e}"))?;

        let action_plugin_name = manifest.name.clone();
        linker
            .define(
                "env",
                "quill_action",
                wasmi::Func::wrap(
                    &mut store,
                    move |mut caller: wasmi::Caller<WasmStoreData>,
                          json_ptr: i32,
                          json_len: i32,
                          err_ptr: i32,
                          err_max: i32|
                          -> i32 {
                        let Some(text) = read_wasm_str(&caller, json_ptr, json_len) else {
                            let _ = write_wasm_str(
                                &mut caller,
                                err_ptr,
                                err_max,
                                "invalid action JSON",
                            );
                            return 0;
                        };
                        match serde_json::from_str::<quill_api::virtual_world::VirtualAction>(&text)
                        {
                            Ok(action) => {
                                crate::virtual_queue::push_action_from(&action_plugin_name, action);
                                1
                            }
                            Err(e) => {
                                let _ = write_wasm_str(
                                    &mut caller,
                                    err_ptr,
                                    err_max,
                                    &format!("invalid action: {e}"),
                                );
                                0
                            }
                        }
                    },
                ),
            )
            .map_err(|e| format!("Failed to link quill_action: {e}"))?;

        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| format!("Failed to instantiate WASM module: {e}"))?;

        *instance_cell.lock().unwrap() = Some(instance);
        let store_arc = Arc::new(Mutex::new(store));
        *store_arc_cell.lock().unwrap() = Some(store_arc.clone());

        Ok(Self {
            manifest,
            store: store_arc,
            instance,
            data,
        })
    }
}

impl Drop for WasmPluginInstance {
    fn drop(&mut self) {
        crate::manager::unregister_plugin_commands(&self.manifest.name);
    }
}

// Implement Plugin trait for the Wasm plugin
impl Plugin for WasmPluginInstance {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: self.manifest.name.clone(),
            version: self.manifest.version.clone(),
            description: self.manifest.description.clone(),
            authors: self.manifest.author.clone().into_iter().collect(),
            is_script: false,
        }
    }

    fn event_priority(&self, event_name: &str) -> quill_api::event::EventPriority {
        crate::manager::get_plugin_event_priority(&self.manifest.name, event_name)
    }

    fn on_enable(&mut self) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_enable")
                && let Err(e) = func.call(&mut *store, ())
            {
                log::error!(
                    "Error executing quill_on_enable for {}: {e}",
                    self.manifest.name
                );
            }
        }

        for cmd_name in &self.manifest.commands {
            let clean = cmd_name.trim().trim_start_matches('/').to_string();
            if !clean.is_empty() {
                let args_spec = self
                    .manifest
                    .command_args
                    .get(&clean)
                    .map(|list| {
                        list.iter()
                            .filter_map(|name| CommandArg::from_name(name))
                            .collect()
                    })
                    .unwrap_or_default();
                let cmd = Arc::new(WasmCommand {
                    plugin_name: self.manifest.name.clone(),
                    name: clean,
                    args_spec,
                    store: self.store.clone(),
                    instance: self.instance,
                    data: self.data.clone(),
                });
                crate::manager::register_plugin_command(&self.manifest.name, cmd);
            }
        }
    }

    fn on_disable(&mut self) {
        crate::manager::unregister_plugin_commands(&self.manifest.name);
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_disable")
                && let Err(e) = func.call(&mut *store, ())
            {
                log::error!(
                    "Error executing quill_on_disable for {}: {e}",
                    self.manifest.name
                );
            }
        }
    }

    fn on_server_tick(&mut self, event: &ServerTickEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64,), ()>(&*store, "quill_on_tick")
            {
                let _ = func.call(&mut *store, (event.tick as i64,));
            }
        }
    }

    fn on_block_break(&mut self, event: &mut BlockBreakEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(&*store, "quill_on_block_break")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_chat(&mut self, event: &mut PlayerChatEvent) {
        if let Ok(mut d) = self.data.lock() {
            d.active_chat_message = event
                .formatted
                .as_deref()
                .unwrap_or(&event.message)
                .to_string();
            d.active_sender_name = event.player.name.clone();
            d.active_chat_result = None;
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_chat")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
        if let Ok(mut d) = self.data.lock()
            && let Some(res) = d.active_chat_result.take()
        {
            event.formatted = Some(res);
        }
    }

    fn on_player_command(&mut self, event: &mut PlayerCommandPreprocessEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_command")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_move(&mut self, event: &mut PlayerMoveEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i64, i64, i64, i64, i64, i64), i32>(
                    &*store,
                    "quill_on_player_move",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let x1 = event.from[0].to_bits() as i64;
                let y1 = event.from[1].to_bits() as i64;
                let z1 = event.from[2].to_bits() as i64;
                let x2 = event.to[0].to_bits() as i64;
                let y2 = event.to[1].to_bits() as i64;
                let z2 = event.to[2].to_bits() as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, x1, y1, z1, x2, y2, z2))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_packet_send(&mut self, event: &mut PacketSendEvent) {
        if let Ok(mut d) = self.data.lock() {
            d.active_packet_data = event.data.clone();
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_packet_send")
            {
                let uuid_hi = (event.player_uuid >> 64) as i64;
                let uuid_lo = event.player_uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.packet_id))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_packet_receive(&mut self, event: &mut PacketReceiveEvent) {
        if let Ok(mut d) = self.data.lock() {
            d.active_packet_data = event.data.clone();
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_packet_receive")
            {
                let uuid_hi = (event.player_uuid >> 64) as i64;
                let uuid_lo = event.player_uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.packet_id))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_plugin_message(&mut self, event: &mut PluginMessageEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_plugin_message")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let data_len = event.data.len() as i32;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, data_len))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_interact(&mut self, event: &mut PlayerInteractEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_player_interact",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let action_code = match event.action {
                    quill_api::event::InteractAction::RightClickBlock => 0,
                    quill_api::event::InteractAction::RightClickAir => 1,
                    quill_api::event::InteractAction::RightClickEntity => 2,
                    quill_api::event::InteractAction::LeftClickBlock => 3,
                    quill_api::event::InteractAction::LeftClickAir => 4,
                    quill_api::event::InteractAction::LeftClickEntity => 5,
                    quill_api::event::InteractAction::Physical => 6,
                };
                let (bx, by, bz) = event
                    .target_block
                    .map(|b| (b.x, b.y, b.z))
                    .unwrap_or((0, -1, 0));
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, action_code, event.hand, bx, by, bz),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_bucket_empty(&mut self, event: &mut PlayerBucketEmptyEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_player_bucket_empty",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_bucket_fill(&mut self, event: &mut PlayerBucketFillEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_player_bucket_fill",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_shear_entity(&mut self, event: &mut PlayerShearEntityEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self.instance.get_typed_func::<(i64, i64, i32, i32), i32>(
                &*store,
                "quill_on_player_shear_entity",
            ) {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.entity_id, i32::from(event.off_hand)),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_login(&mut self, event: &mut PlayerLoginEvent) {
        if let Ok(mut d) = self.data.lock() {
            d.active_replies.clear();
            d.active_sender_name = event.player.name.clone();
            d.active_address = event.address.clone();
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_login")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
        if let Ok(mut d) = self.data.lock()
            && !d.active_replies.is_empty()
        {
            event.kick_message = Some(d.active_replies.join("\n"));
            d.active_replies.clear();
        }
    }

    fn on_player_join(&mut self, event: &PlayerJoinEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_join")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_player_quit(&mut self, event: &PlayerQuitEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_player_quit")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_block_place(&mut self, event: &mut BlockPlaceEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(&*store, "quill_on_block_place")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_entity_damage(&mut self, event: &mut EntityDamageEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i64, i64, i32), i32>(&*store, "quill_on_entity_damage")
            {
                let (uuid_hi, uuid_lo) = event
                    .attacker_player
                    .as_ref()
                    .map(|p| ((p.uuid >> 64) as i64, p.uuid as i64))
                    .unwrap_or((0, 0));
                let dmg_bits = event.damage.to_bits() as i32;
                if let Ok(res) = func.call(
                    &mut *store,
                    (event.target_entity_id, uuid_hi, uuid_lo, dmg_bits),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_inventory_click(&mut self, event: &mut InventoryClickEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_inventory_click",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (
                        uuid_hi,
                        uuid_lo,
                        event.container_id,
                        event.slot as i32,
                        event.button as i32,
                        event.click_type,
                    ),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_death(&mut self, event: &PlayerDeathEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_player_death")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_player_respawn(&mut self, event: &mut PlayerRespawnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_player_respawn")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_player_teleport(&mut self, event: &mut PlayerTeleportEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, f64, f64, f64, f64, f64, f64), i32>(
                    &*store,
                    "quill_on_player_teleport",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (
                        uuid_hi,
                        uuid_lo,
                        event.from.x,
                        event.from.y,
                        event.from.z,
                        event.to.x,
                        event.to.y,
                        event.to.z,
                    ),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_drop_item(&mut self, event: &mut PlayerDropItemEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_drop_item")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_pickup_item(&mut self, event: &mut PlayerPickupItemEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_pickup_item")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.remaining))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_item_consume(&mut self, event: &mut PlayerItemConsumeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_item_consume")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_game_mode_change(&mut self, event: &mut PlayerGameModeChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_game_mode_change")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) =
                    func.call(&mut *store, (uuid_hi, uuid_lo, event.new_game_mode as i32))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_toggle_sneak(&mut self, event: &mut PlayerToggleSneakEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_toggle_sneak")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, i32::from(event.is_sneaking)),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_toggle_sprint(&mut self, event: &mut PlayerToggleSprintEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_toggle_sprint")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, i32::from(event.is_sprinting)),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_server_shutdown(&mut self, _event: &ServerShutdownEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_server_shutdown")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_world_save(&mut self, _event: &WorldSaveEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_world_save")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_chunk_load(&mut self, event: &ChunkLoadEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), ()>(&*store, "quill_on_chunk_load")
            {
                let _ = func.call(
                    &mut *store,
                    (event.chunk_x, event.chunk_z, i32::from(event.is_new_chunk)),
                );
            }
        }
    }

    fn on_chunk_unload(&mut self, event: &mut ChunkUnloadEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_chunk_unload")
                && let Ok(res) = func.call(&mut *store, (event.chunk_x, event.chunk_z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_spawn(&mut self, event: &mut EntitySpawnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64), i32>(&*store, "quill_on_entity_spawn")
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        event.location.x,
                        event.location.y,
                        event.location.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_death(&mut self, event: &EntityDeathEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), ()>(&*store, "quill_on_entity_death")
            {
                let _ = func.call(&mut *store, (event.entity_id, event.dropped_exp));
            }
        }
    }

    fn on_entity_explode(&mut self, event: &mut EntityExplodeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64, f32), i32>(
                    &*store,
                    "quill_on_entity_explode",
                )
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        event.location.x,
                        event.location.y,
                        event.location.z,
                        event.radius,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_projectile_launch(&mut self, event: &mut ProjectileLaunchEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_projectile_launch")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.entity_id, event.shooter_entity_id.unwrap_or(-1)),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_projectile_hit(&mut self, event: &mut ProjectileHitEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_projectile_hit")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.entity_id, event.hit_entity_id.unwrap_or(-1)),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_sign_change(&mut self, event: &mut SignChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(&*store, "quill_on_sign_change")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_craft_item(&mut self, event: &mut CraftItemEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32), i32>(&*store, "quill_on_craft_item")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.result.item_id, event.result.count),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_furnace_smelt(&mut self, event: &mut FurnaceSmeltEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32, i32, i32), i32>(&*store, "quill_on_furnace_smelt")
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.pos.x,
                        event.pos.y,
                        event.pos.z,
                        event.source.item_id,
                        event.result.item_id,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_redstone(&mut self, event: &BlockRedstoneEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32, i32, i32), ()>(&*store, "quill_on_block_redstone")
            {
                let _ = func.call(
                    &mut *store,
                    (
                        event.pos.x,
                        event.pos.y,
                        event.pos.z,
                        event.old_current,
                        event.new_current,
                    ),
                );
            }
        }
    }

    fn on_block_piston_extend(&mut self, event: &mut BlockPistonExtendEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_piston_extend")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_piston_retract(&mut self, event: &mut BlockPistonRetractEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_piston_retract")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_food_level_change(&mut self, event: &mut FoodLevelChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_food_level_change")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.food_level))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_exp_change(&mut self, event: &mut PlayerExpChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_exp_change")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.amount)) {
                    event.amount = res;
                }
            }
        }
    }

    fn on_entity_potion_effect(&mut self, event: &mut EntityPotionEffectEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self.instance.get_typed_func::<(i32, i32, i32, i32), i32>(
                &*store,
                "quill_on_entity_potion_effect",
            ) && let Ok(res) = func.call(
                &mut *store,
                (
                    event.entity_id,
                    event.effect_id,
                    event.duration_ticks,
                    event.amplifier,
                ),
            ) && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_advancement_done(&mut self, event: &PlayerAdvancementDoneEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_player_advancement_done")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_player_portal(&mut self, event: &mut PlayerPortalEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_portal")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_weather_change(&mut self, event: &mut WeatherChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<i32, i32>(&*store, "quill_on_weather_change")
                && let Ok(res) = func.call(&mut *store, i32::from(event.to_weather_state))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_thunder_change(&mut self, event: &mut ThunderChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<i32, i32>(&*store, "quill_on_thunder_change")
                && let Ok(res) = func.call(&mut *store, i32::from(event.to_thunder_state))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_lightning_strike(&mut self, event: &mut LightningStrikeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_lightning_strike")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_burn(&mut self, event: &mut BlockBurnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_burn")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_ignite(&mut self, event: &mut BlockIgniteEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_ignite")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_grow(&mut self, event: &mut BlockGrowEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_grow")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_spread(&mut self, event: &mut BlockSpreadEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_block_spread",
                )
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.from.x,
                        event.from.y,
                        event.from.z,
                        event.to.x,
                        event.to.y,
                        event.to.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_harvest_block(&mut self, event: &mut PlayerHarvestBlockEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_player_harvest_block",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (
                        uuid_hi,
                        uuid_lo,
                        event.pos.x,
                        event.pos.y,
                        event.pos.z,
                        event.block_state_id,
                    ),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_entity_change_block(&mut self, event: &mut EntityChangeBlockEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i64, i64, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_entity_change_block",
                )
            {
                let (uuid_hi, uuid_lo) = match event.player.as_ref() {
                    Some(player) => ((player.uuid >> 64) as i64, player.uuid as i64),
                    None => (0, 0),
                };
                if let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        uuid_hi,
                        uuid_lo,
                        event.pos.x,
                        event.pos.y,
                        event.pos.z,
                    ),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_entity_regain_health(&mut self, event: &mut EntityRegainHealthEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f32), i32>(&*store, "quill_on_entity_regain_health")
                && let Ok(res) = func.call(&mut *store, (event.entity_id, event.amount))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_damage(&mut self, event: &mut BlockDamageEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(&*store, "quill_on_block_damage")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.pos.x, event.pos.y, event.pos.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_animation(&mut self, event: &mut PlayerAnimationEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_animation")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_bed_enter(&mut self, event: &mut PlayerBedEnterEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_player_bed_enter",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.bed.x, event.bed.y, event.bed.z),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_bed_leave(&mut self, event: &PlayerBedLeaveEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32, i32), ()>(
                    &*store,
                    "quill_on_player_bed_leave",
                )
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.bed.x, event.bed.y, event.bed.z),
                );
            }
        }
    }

    fn on_player_interact_entity(&mut self, event: &mut PlayerInteractEntityEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self.instance.get_typed_func::<(i64, i64, i32, i32), i32>(
                &*store,
                "quill_on_player_interact_entity",
            ) {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.target_entity_id, event.hand),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_kick(&mut self, event: &mut PlayerKickEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_kick")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_creature_spawn(&mut self, event: &mut CreatureSpawnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64), i32>(&*store, "quill_on_creature_spawn")
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        event.location.x,
                        event.location.y,
                        event.location.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_item_spawn(&mut self, event: &mut ItemSpawnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32, f64, f64, f64), i32>(
                    &*store,
                    "quill_on_item_spawn",
                )
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        event.item.item_id,
                        event.item.count,
                        event.location.x,
                        event.location.y,
                        event.location.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_target(&mut self, event: &mut EntityTargetEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_entity_target")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.entity_id, event.target_entity_id.unwrap_or(-1)),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_shoot_bow(&mut self, event: &mut EntityShootBowEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, f32), i32>(&*store, "quill_on_entity_shoot_bow")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.entity_id, event.projectile_entity_id, event.force),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_vehicle_enter(&mut self, event: &mut VehicleEnterEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_vehicle_enter")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.vehicle_entity_id, event.entered_entity_id),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_vehicle_exit(&mut self, event: &mut VehicleExitEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_vehicle_exit")
                && let Ok(res) = func.call(
                    &mut *store,
                    (event.vehicle_entity_id, event.exited_entity_id),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_vehicle_move(&mut self, event: &VehicleMoveEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64), ()>(&*store, "quill_on_vehicle_move")
            {
                let _ = func.call(
                    &mut *store,
                    (event.vehicle_entity_id, event.to.x, event.to.y, event.to.z),
                );
            }
        }
    }

    fn on_enchant_item(&mut self, event: &mut EnchantItemEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32), i32>(&*store, "quill_on_enchant_item")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.item.item_id, event.exp_level_cost),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_inventory_open(&mut self, event: &mut InventoryOpenEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_inventory_open")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.container_id))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_portal_create(&mut self, event: &mut PortalCreateEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), i32>(&*store, "quill_on_portal_create")
                && let Ok(res) = func.call(&mut *store, ())
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_broadcast_message(&mut self, event: &mut BroadcastMessageEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), i32>(&*store, "quill_on_broadcast_message")
                && let Ok(res) = func.call(&mut *store, ())
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_server_list_ping(&mut self, event: &mut ServerListPingEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), i32>(&*store, "quill_on_server_list_ping")
                && let Ok(res) = func.call(&mut *store, (event.online_players, event.max_players))
                && res >= 0
            {
                event.max_players = res;
            }
        }
    }

    fn on_world_unload(&mut self, event: &mut WorldUnloadEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), i32>(&*store, "quill_on_world_unload")
                && let Ok(res) = func.call(&mut *store, ())
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_server_init(&mut self, _event: &ServerInitEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_server_init")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_world_load(&mut self, _event: &WorldLoadEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_world_load")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_block_explode(&mut self, event: &mut BlockExplodeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_explode")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_from_to(&mut self, event: &mut BlockFromToEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32, i32, i32, i32), i32>(
                    &*store,
                    "quill_on_block_from_to",
                )
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.from.x,
                        event.from.y,
                        event.from.z,
                        event.to.x,
                        event.to.y,
                        event.to.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_damage_by_entity(&mut self, event: &mut EntityDamageByEntityEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, f32), i32>(&*store, "quill_on_entity_damage_by_entity")
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.target_entity_id,
                        event.damager_entity_id,
                        event.damage,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_damage_by_block(&mut self, event: &mut EntityDamageByBlockEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f32), i32>(&*store, "quill_on_entity_damage_by_block")
                && let Ok(res) = func.call(&mut *store, (event.target_entity_id, event.damage))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_inventory_close(&mut self, event: &InventoryCloseEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), ()>(&*store, "quill_on_inventory_close")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo, event.container_id));
            }
        }
    }

    fn on_inventory_drag(&mut self, event: &mut InventoryDragEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_inventory_drag")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.container_id))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_item_held(&mut self, event: &mut PlayerItemHeldEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32), i32>(&*store, "quill_on_player_item_held")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.previous_slot, event.new_slot),
                ) && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_swap_hand_items(&mut self, event: &mut PlayerSwapHandItemsEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), i32>(&*store, "quill_on_player_swap_hand_items")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_toggle_flight(&mut self, event: &mut PlayerToggleFlightEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32), i32>(&*store, "quill_on_player_toggle_flight")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                if let Ok(res) = func.call(&mut *store, (uuid_hi, uuid_lo, event.is_flying as i32))
                    && res != 0
                {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_prepare_item_craft(&mut self, event: &PrepareItemCraftEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64), ()>(&*store, "quill_on_prepare_item_craft")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(&mut *store, (uuid_hi, uuid_lo));
            }
        }
    }

    fn on_server_command(&mut self, event: &mut ServerCommandEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), i32>(&*store, "quill_on_server_command")
                && let Ok(res) = func.call(&mut *store, ())
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_scheduled_task(&mut self, callback: &str) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self.instance.get_typed_func::<(), ()>(&*store, callback) {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_chunk_generate(
        &mut self,
        _world_name: &str,
        chunk_x: i32,
        chunk_z: i32,
        _buffer: &mut quill_api::world::ChunkBuffer,
    ) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32), ()>(&*store, "quill_on_chunk_generate")
            {
                let _ = func.call(&mut *store, (chunk_x, chunk_z));
            }
        }
    }

    fn on_mob_ai_tick(
        &mut self,
        entity_id: i32,
        _kind: &str,
        x: f64,
        y: f64,
        z: f64,
    ) -> Option<[f64; 3]> {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64), i32>(&*store, "quill_on_mob_ai_tick")
                && let Ok(res) = func.call(&mut *store, (entity_id, x, y, z))
                && res != 0
                && let Ok(ctx) = crate::manager::active_event_context().lock()
                && let (Some(tx), Some(ty), Some(tz)) = (
                    ctx.get_f64("ai_target_x"),
                    ctx.get_f64("ai_target_y"),
                    ctx.get_f64("ai_target_z"),
                )
            {
                return Some([tx, ty, tz]);
            }
        }
        None
    }

    fn on_custom_block_tick(&mut self, _name: &str, _world: &str, pos: [i32; 3]) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), ()>(&*store, "quill_on_custom_block_tick")
            {
                let _ = func.call(&mut *store, (pos[0], pos[1], pos[2]));
            }
        }
    }

    fn on_custom_entity_tick(&mut self, entity_id: i32, _name: &str, pos: [f64; 3], health: f32) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64, f32), ()>(
                    &*store,
                    "quill_on_custom_entity_tick",
                )
            {
                let _ = func.call(&mut *store, (entity_id, pos[0], pos[1], pos[2], health));
            }
        }
    }

    fn on_block_fade(&mut self, event: &mut BlockFadeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_fade")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_form(&mut self, event: &mut BlockFormEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, i32, i32), i32>(&*store, "quill_on_block_form")
                && let Ok(res) = func.call(&mut *store, (event.pos.x, event.pos.y, event.pos.z))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_time_skip(&mut self, event: &mut TimeSkipEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64,), i32>(&*store, "quill_on_time_skip")
                && let Ok(res) = func.call(&mut *store, (event.skip_amount,))
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_level_change(&mut self, event: &PlayerLevelChangeEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i64, i64, i32, i32), ()>(&*store, "quill_on_player_level_change")
            {
                let uuid_hi = (event.player.uuid >> 64) as i64;
                let uuid_lo = event.player.uuid as i64;
                let _ = func.call(
                    &mut *store,
                    (uuid_hi, uuid_lo, event.old_level, event.new_level),
                );
            }
        }
    }

    fn on_item_despawn(&mut self, event: &mut ItemDespawnEvent) {
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(i32, f64, f64, f64), i32>(&*store, "quill_on_item_despawn")
                && let Ok(res) = func.call(
                    &mut *store,
                    (
                        event.entity_id,
                        event.location.x,
                        event.location.y,
                        event.location.z,
                    ),
                )
                && res != 0
            {
                event.cancelled = true;
            }
        }
    }

    fn on_raw_event(&mut self, name: &str, payload: &str) {
        if let Ok(mut d) = self.data.lock() {
            d.active_event_name = name.to_string();
            d.active_event_payload = payload.to_string();
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_event")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }

    fn on_service_call(&mut self, service: &str, payload: &str) {
        if let Ok(mut d) = self.data.lock() {
            d.active_event_name = service.to_string();
            d.active_event_payload = payload.to_string();
        }
        if let Ok(mut store) = self.store.lock() {
            let _ = store.set_fuel(WASM_CALL_FUEL);
            if let Ok(func) = self
                .instance
                .get_typed_func::<(), ()>(&*store, "quill_on_service_call")
            {
                let _ = func.call(&mut *store, ());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quill_api::types::{BlockPos, PlayerRef};

    static VIRTUAL_QUEUE_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_wasm_lifecycle_and_events() {
        let wat_code = r#"
            (module
                (import "env" "quill_log" (func $log (param i32)))
                (func (export "quill_on_enable")
                    i32.const 1
                    call $log
                )
                (func (export "quill_on_block_break") (param i64 i64 i32 i32 i32) (result i32)
                    ;; Cancel break if x == 100
                    local.get 2
                    i32.const 100
                    i32.eq
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "TestProtection".to_string(),
            version: "1.0.0".to_string(),
            author: Some("Dev".to_string()),
            description: Some("Protects blocks".to_string()),
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance = WasmPluginInstance::load(manifest, &wasm_bytes)
            .expect("should instantiate wasm module");

        // Test metadata
        assert_eq!(instance.metadata().name, "TestProtection");

        // Test enable
        instance.on_enable();

        // Test block break at x=50 (not cancelled)
        let player = PlayerRef::new(12345, "TestPlayer");
        let mut event_allow = BlockBreakEvent {
            player: player.clone(),
            pos: BlockPos::new(50, 64, 50),
            block_state_id: 1,
            cancelled: false,
        };
        instance.on_block_break(&mut event_allow);
        assert!(!event_allow.cancelled);

        // Test block break at x=100 (cancelled by WASM module)
        let mut event_cancel = BlockBreakEvent {
            player,
            pos: BlockPos::new(100, 64, 50),
            block_state_id: 1,
            cancelled: false,
        };
        instance.on_block_break(&mut event_cancel);
        assert!(event_cancel.cancelled);
    }

    #[test]
    fn test_wasm_packetevents_and_virtual_blocks() {
        let _lock = VIRTUAL_QUEUE_TEST_LOCK.lock().unwrap();
        let wat_code = r#"
            (module
                (import "env" "quill_send_fake_block" (func $send_fake (param i64 i64 i32 i32 i32 i32)))
                (func (export "quill_on_enable")
                    ;; Send fake diamond block (state 100) at 10, 64, 10
                    i64.const 0
                    i64.const 12345
                    i32.const 10
                    i32.const 64
                    i32.const 10
                    i32.const 100
                    call $send_fake
                )
                (func (export "quill_on_packet_send") (param i64 i64 i32) (result i32)
                    ;; Cancel packet if packet_id == 42
                    local.get 2
                    i32.const 42
                    i32.eq
                )
                (func (export "quill_on_player_move") (param i64 i64 i64 i64 i64 i64 i64 i64) (result i32)
                    ;; Cancel movement (anti-fly/freeze)
                    i32.const 1
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "VirtualPacketPlugin".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            description: None,
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance = WasmPluginInstance::load(manifest, &wasm_bytes)
            .expect("instantiate virtual packet plugin");

        // Drain any previous actions
        let _ = crate::virtual_queue::drain_actions();

        instance.on_enable();

        let actions = crate::virtual_queue::drain_actions();
        assert_eq!(actions.len(), 1);
        match &actions[0] {
            quill_api::virtual_world::VirtualAction::SendFakeBlock {
                target_player,
                x,
                y,
                z,
                block_state_id,
            } => {
                assert_eq!(*target_player, Some(12345));
                assert_eq!(*x, 10);
                assert_eq!(*y, 64);
                assert_eq!(*z, 10);
                assert_eq!(*block_state_id, 100);
            }
            other => panic!("Unexpected action: {:?}", other),
        }

        // Test packet send cancel (PacketEvents)
        let mut pkt_normal = PacketSendEvent {
            player_uuid: 12345,
            packet_id: 10,
            data: Vec::new(),
            cancelled: false,
        };
        instance.on_packet_send(&mut pkt_normal);
        assert!(!pkt_normal.cancelled);

        let mut pkt_blocked = PacketSendEvent {
            player_uuid: 12345,
            packet_id: 42,
            data: Vec::new(),
            cancelled: false,
        };
        instance.on_packet_send(&mut pkt_blocked);
        assert!(pkt_blocked.cancelled);

        // Test player move cancel
        let mut move_event = PlayerMoveEvent {
            player: PlayerRef::new(12345, "Steve"),
            from: [0.0, 64.0, 0.0],
            to: [0.0, 70.0, 0.0],
            cancelled: false,
        };
        instance.on_player_move(&mut move_event);
        assert!(move_event.cancelled);
    }

    #[test]
    fn test_wasm_storage_and_proxy() {
        let _lock = VIRTUAL_QUEUE_TEST_LOCK.lock().unwrap();
        let wat_code = r#"
            (module
                (import "env" "quill_connect_server" (func $connect (param i64 i64 i32 i32)))
                (import "env" "quill_storage_set" (func $storage_set (param i32 i32 i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "lobby")
                (data (i32.const 16) "coins")
                (data (i32.const 32) "500")

                (func (export "quill_on_enable")
                    ;; connect player 999 to "lobby" (offset 0, len 5)
                    i64.const 0
                    i64.const 999
                    i32.const 0
                    i32.const 5
                    call $connect

                    ;; save coins = 500
                    i32.const 16
                    i32.const 5
                    i32.const 32
                    i32.const 3
                    call $storage_set
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "ProxyStorageWasm".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            description: None,
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance = WasmPluginInstance::load(manifest, &wasm_bytes)
            .expect("instantiate wasm proxy storage module");

        let _ = crate::virtual_queue::drain_actions();
        instance.on_enable();

        // Check proxy connect action was queued
        let actions = crate::virtual_queue::drain_actions();
        assert_eq!(actions.len(), 1);
        match &actions[0] {
            quill_api::virtual_world::VirtualAction::SendPluginMessage {
                player_uuid,
                channel,
                ..
            } => {
                assert_eq!(*player_uuid, 999);
                assert_eq!(channel, "bungeecord:main");
            }
            other => panic!("Unexpected action: {:?}", other),
        }

        // Check storage set persisted
        let val = crate::storage::storage_get("ProxyStorageWasm", "coins");
        assert_eq!(val.as_deref(), Some("500"));
    }

    #[test]
    fn test_wasm_command_registration_and_tab_complete() {
        let wat_code = r#"
            (module
                (import "env" "quill_register_command" (func $register_command (param i32 i32)))
                (import "env" "quill_reply" (func $reply (param i32 i32)))
                (import "env" "quill_suggest" (func $suggest (param i32 i32)))
                (memory (export "memory") 1)
                ;; Data: "feed" at 0, "Fed player!" at 16, "apple" at 32
                (data (i32.const 0) "feed")
                (data (i32.const 16) "Fed player!")
                (data (i32.const 32) "apple")

                (func (export "quill_on_enable")
                    i32.const 0
                    i32.const 4
                    call $register_command
                )

                (func (export "quill_on_command") (param i64 i64) (result i32)
                    i32.const 16
                    i32.const 11
                    call $reply
                    i32.const 1
                )

                (func (export "quill_on_tab_complete") (param i64 i64)
                    i32.const 32
                    i32.const 5
                    call $suggest
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "FeedWasm".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            description: None,
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance =
            WasmPluginInstance::load(manifest, &wasm_bytes).expect("instantiate wasm feed module");

        instance.on_enable();

        // Verify command registered in manager
        assert!(crate::manager::registered_command_names().contains(&"feed".to_string()));

        let sender = quill_api::command::CommandSender::Player(PlayerRef::new(1, "Steve"));
        let reg = crate::manager::commands_registry().read().unwrap();
        let cmd = reg.get("feed").expect("feed command registered");

        // Test tab completion
        let completions = cmd.tab_complete(&sender, &[]);
        assert_eq!(completions, vec!["apple"]);

        // Test execute command
        let mut replies = Vec::new();
        let handled = cmd.execute(&sender, &[], &mut replies);
        assert!(handled);
        assert_eq!(replies, vec!["Fed player!"]);
    }

    #[test]
    fn test_wasm_scoreboard_bossbar_and_toast() {
        let _lock = VIRTUAL_QUEUE_TEST_LOCK.lock().unwrap();
        let wat_code = r#"
            (module
                (import "env" "quill_set_scoreboard_objective" (func $set_obj (param i64 i64 i32 i32 i32 i32 i32)))
                (import "env" "quill_set_scoreboard_score" (func $set_score (param i64 i64 i32 i32 i32 i32 i32)))
                (import "env" "quill_set_scoreboard_team" (func $set_team (param i64 i64 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
                (import "env" "quill_show_boss_bar" (func $show_bar (param i64 i64 i64 i64 i32 i32 i32 i32 i32)))
                (import "env" "quill_send_toast" (func $send_toast (param i64 i64 i32 i32 i32 i32 i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "sidebar")
                (data (i32.const 16) "Horizon")
                (data (i32.const 32) "Coins: 100")
                (data (i32.const 48) "vip")
                (data (i32.const 64) "[VIP] ")
                (data (i32.const 80) "Steve")
                (data (i32.const 96) "Boss Event")
                (data (i32.const 112) "Achievement")
                (data (i32.const 128) "Unlocked!")

                (func (export "quill_on_enable")
                    i64.const 0
                    i64.const 0
                    i32.const 0
                    i32.const 7
                    i32.const 16
                    i32.const 7
                    i32.const 1
                    call $set_obj

                    i64.const 0
                    i64.const 0
                    i32.const 0
                    i32.const 7
                    i32.const 32
                    i32.const 10
                    i32.const 15
                    call $set_score

                    i64.const 0
                    i64.const 0
                    i32.const 48
                    i32.const 3
                    i32.const 64
                    i32.const 6
                    i32.const 0
                    i32.const 0
                    i32.const 10
                    i32.const 80
                    i32.const 5
                    call $set_team

                    i64.const 0
                    i64.const 0
                    i64.const 1
                    i64.const 2
                    i32.const 96
                    i32.const 10
                    i32.const 1056964608
                    i32.const 0
                    i32.const 0
                    call $show_bar

                    i64.const 0
                    i64.const 0
                    i32.const 112
                    i32.const 11
                    i32.const 128
                    i32.const 9
                    i32.const 1
                    i32.const 0
                    call $send_toast
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "ScoreboardWasm".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            description: None,
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance = WasmPluginInstance::load(manifest, &wasm_bytes)
            .expect("instantiate wasm scoreboard module");

        let _ = crate::virtual_queue::drain_actions();
        instance.on_enable();

        let actions = crate::virtual_queue::drain_actions();
        assert_eq!(actions.len(), 5);

        match &actions[0] {
            quill_api::virtual_world::VirtualAction::SetScoreboardObjective {
                player_uuid,
                name,
                title,
                slot,
            } => {
                assert_eq!(*player_uuid, None);
                assert_eq!(name, "sidebar");
                assert_eq!(title, "Horizon");
                assert_eq!(*slot, 1);
            }
            other => panic!("Expected SetScoreboardObjective, got {:?}", other),
        }

        match &actions[1] {
            quill_api::virtual_world::VirtualAction::SetScoreboardScore {
                player_uuid,
                objective,
                owner,
                score,
            } => {
                assert_eq!(*player_uuid, None);
                assert_eq!(objective, "sidebar");
                assert_eq!(owner, "Coins: 100");
                assert_eq!(*score, 15);
            }
            other => panic!("Expected SetScoreboardScore, got {:?}", other),
        }

        match &actions[2] {
            quill_api::virtual_world::VirtualAction::SetScoreboardTeam {
                player_uuid,
                name,
                prefix,
                suffix,
                color,
                players,
            } => {
                assert_eq!(*player_uuid, None);
                assert_eq!(name, "vip");
                assert_eq!(prefix.as_deref(), Some("[VIP] "));
                assert_eq!(suffix.as_deref(), None);
                assert_eq!(*color, Some(10));
                assert_eq!(players, &vec!["Steve".to_string()]);
            }
            other => panic!("Expected SetScoreboardTeam, got {:?}", other),
        }

        match &actions[3] {
            quill_api::virtual_world::VirtualAction::ShowBossBar {
                player_uuid,
                bar_id,
                title,
                progress,
                color,
                overlay,
            } => {
                assert_eq!(*player_uuid, None);
                assert_eq!(*bar_id, ((1u128) << 64) | 2u128);
                assert_eq!(title, "Boss Event");
                assert!((progress - 0.5).abs() < 1e-4);
                assert_eq!(*color, 0);
                assert_eq!(*overlay, 0);
            }
            other => panic!("Expected ShowBossBar, got {:?}", other),
        }

        match &actions[4] {
            quill_api::virtual_world::VirtualAction::SendToast {
                player_uuid,
                title,
                description,
                icon_item_id,
                frame,
            } => {
                assert_eq!(*player_uuid, None);
                assert_eq!(title, "Achievement");
                assert_eq!(description, "Unlocked!");
                assert_eq!(*icon_item_id, 1);
                assert_eq!(*frame, 0);
            }
            other => panic!("Expected SendToast, got {:?}", other),
        }
    }

    #[test]
    fn test_wasm_permission_hook_and_placeholders() {
        let _lock = VIRTUAL_QUEUE_TEST_LOCK.lock().unwrap();
        let wat_code = r#"
            (module
                (import "env" "quill_register_permission_hook" (func $reg_perm))
                (import "env" "quill_register_placeholder" (func $reg_ph (param i32 i32)))
                (import "env" "quill_set_placeholder_result" (func $set_ph_res (param i32 i32)))
                (import "env" "quill_set_chat_format" (func $set_chat_fmt (param i32 i32)))
                (memory (export "memory") 1)
                ;; Data: "wperms" at 0 (len 6), "Admin" at 16 (len 5), "format" at 32 (len 25)
                (data (i32.const 0) "wperms")
                (data (i32.const 16) "Admin")
                (data (i32.const 32) "<red>[A]</red> {message}")

                (func (export "quill_on_enable")
                    ;; Register permission hook
                    call $reg_perm

                    ;; Register placeholder "wperms"
                    i32.const 0
                    i32.const 6
                    call $reg_ph

                    ;; Set chat format
                    i32.const 32
                    i32.const 24
                    call $set_chat_fmt
                )

                ;; Check permission: if uuid_lo == 777 return 1 (allowed), else 0 (denied)
                (func (export "quill_on_check_permission") (param i64 i64) (result i32)
                    local.get 1
                    i64.const 777
                    i64.eq
                )

                ;; On placeholder request: set result "Admin" (offset 16, len 5)
                (func (export "quill_on_placeholder_request") (param i64 i64) (result i32)
                    i32.const 16
                    i32.const 5
                    call $set_ph_res
                    i32.const 1
                )
            )
        "#;

        let wasm_bytes = wat::parse_str(wat_code).expect("valid wat");
        let manifest = PluginManifest {
            name: "PermPlaceholderWasm".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            description: None,
            depends: Vec::new(),
            soft_depends: Vec::new(),
            commands: Vec::new(),
            command_args: Default::default(),
        };

        let mut instance = WasmPluginInstance::load(manifest, &wasm_bytes)
            .expect("instantiate wasm perm placeholder module");

        instance.on_enable();

        // 1. Verify permission hook works through central has_permission
        assert!(crate::manager::has_permission(777, "wperms.admin"));
        assert!(!crate::manager::has_permission(888, "wperms.admin"));

        // 2. Verify placeholder expansion works through central set_placeholders
        let expanded = crate::placeholder::set_placeholders(None, "Rank: %wperms_group%");
        assert_eq!(expanded, "Rank: Admin");

        // 3. Verify chat format set
        assert_eq!(
            crate::manager::get_chat_format(),
            "<red>[A]</red> {message}"
        );

        // Cleanup permission hook
        crate::manager::set_permission_hook(None);
    }
}
