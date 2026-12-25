use quill_api::virtual_world::{ACTION_SCHEMA_VERSION, VirtualAction};
use serde::Serialize;
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
const CALL_BUFFER_SIZE: usize = 1 << 20;
#[cfg(target_arch = "wasm32")]
const ERROR_BUFFER_SIZE: usize = 1024;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn quill_action(json_ptr: *const u8, json_len: i32, err_ptr: *mut u8, err_max: i32) -> i32;
    fn quill_call(
        op_ptr: *const u8,
        op_len: i32,
        args_ptr: *const u8,
        args_len: i32,
        out_ptr: *mut u8,
        out_max: i32,
    ) -> i32;
    fn quill_list_ops(out_ptr: *mut u8, out_max: i32) -> i32;
    fn quill_chunk_set_block(x: i32, y: i32, z: i32, state_id: i32);
    fn quill_get_event_name(buf_ptr: *mut u8, max_len: i32) -> i32;
    fn quill_get_event_payload(buf_ptr: *mut u8, max_len: i32) -> i32;
    fn quill_get_typed_arg(index: i32, buf_ptr: *mut u8, max_len: i32) -> i32;
    fn quill_event_get_str(
        key_ptr: *const u8,
        key_len: i32,
        out_ptr: *mut u8,
        max_len: i32,
    ) -> i32;
    fn quill_event_set_str(key_ptr: *const u8, key_len: i32, val_ptr: *const u8, val_len: i32);
    fn quill_event_get_i64(key_ptr: *const u8, key_len: i32) -> i64;
    fn quill_event_set_i64(key_ptr: *const u8, key_len: i32, value: i64);
    fn quill_event_get_f64(key_ptr: *const u8, key_len: i32) -> f64;
    fn quill_event_set_f64(key_ptr: *const u8, key_len: i32, value: f64);
    fn quill_event_get_bool(key_ptr: *const u8, key_len: i32) -> i32;
    fn quill_event_set_bool(key_ptr: *const u8, key_len: i32, value: i32);
}

pub fn schema_version() -> u32 {
    ACTION_SCHEMA_VERSION
}

pub fn emit_action(action: &VirtualAction) -> Result<(), String> {
    let json = serde_json::to_string(action).map_err(|e| format!("serialize action: {e}"))?;
    emit_action_json(&json)
}

pub fn call<A: Serialize>(op: &str, args: A) -> Result<Value, String> {
    let args = serde_json::to_string(&args).map_err(|e| format!("serialize args: {e}"))?;
    call_json(op, &args)
}

pub fn list_ops() -> Result<Value, String> {
    list_ops_json()
}

pub fn chunk_set_block(x: i32, y: i32, z: i32, state_id: u32) -> Result<(), String> {
    chunk_set_block_impl(x, y, z, state_id)
}

pub fn event_name() -> Option<String> {
    read_event_string(EventString::Name, "")
}

pub fn event_payload() -> Option<String> {
    read_event_string(EventString::Payload, "")
}

pub fn command_typed_arg(index: i32) -> Option<Value> {
    typed_arg(index)
}

#[cfg(target_arch = "wasm32")]
fn typed_arg(index: i32) -> Option<Value> {
    let mut buffer = vec![0u8; 8192];
    let written = unsafe { quill_get_typed_arg(index, buffer.as_mut_ptr(), buffer.len() as i32) };
    if written < 0 {
        return None;
    }
    let len = (written as usize).min(buffer.len());
    serde_json::from_slice(&buffer[..len]).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn typed_arg(_index: i32) -> Option<Value> {
    None
}

pub fn event_get_str(key: &str) -> Option<String> {
    read_event_string(EventString::Key, key)
}

pub fn event_get_i64(key: &str) -> i64 {
    event_i64(key, None)
}

pub fn event_get_f64(key: &str) -> f64 {
    event_f64(key, None)
}

pub fn event_get_bool(key: &str) -> bool {
    event_bool(key, None)
}

pub fn event_set_str(key: &str, value: &str) {
    event_set_str_impl(key, value);
}

pub fn event_set_i64(key: &str, value: i64) {
    let _ = event_i64(key, Some(value));
}

pub fn event_set_f64(key: &str, value: f64) {
    let _ = event_f64(key, Some(value));
}

pub fn event_set_bool(key: &str, value: bool) {
    let _ = event_bool(key, Some(value));
}

enum EventString {
    Name,
    Payload,
    Key,
}

#[cfg(target_arch = "wasm32")]
fn read_event_string(kind: EventString, key: &str) -> Option<String> {
    let mut buffer = vec![0u8; 4096];
    let written = unsafe {
        match kind {
            EventString::Name => quill_get_event_name(buffer.as_mut_ptr(), buffer.len() as i32),
            EventString::Payload => {
                quill_get_event_payload(buffer.as_mut_ptr(), buffer.len() as i32)
            }
            EventString::Key => quill_event_get_str(
                key.as_ptr(),
                key.len() as i32,
                buffer.as_mut_ptr(),
                buffer.len() as i32,
            ),
        }
    };
    if written < 0 {
        return None;
    }
    let len = (written as usize).min(buffer.len());
    Some(String::from_utf8_lossy(&buffer[..len]).into_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_event_string(_kind: EventString, _key: &str) -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
fn event_i64(key: &str, value: Option<i64>) -> i64 {
    unsafe {
        match value {
            Some(value) => {
                quill_event_set_i64(key.as_ptr(), key.len() as i32, value);
                value
            }
            None => quill_event_get_i64(key.as_ptr(), key.len() as i32),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn event_i64(_key: &str, value: Option<i64>) -> i64 {
    value.unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn event_f64(key: &str, value: Option<f64>) -> f64 {
    unsafe {
        match value {
            Some(value) => {
                quill_event_set_f64(key.as_ptr(), key.len() as i32, value);
                value
            }
            None => quill_event_get_f64(key.as_ptr(), key.len() as i32),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn event_f64(_key: &str, value: Option<f64>) -> f64 {
    value.unwrap_or(0.0)
}

#[cfg(target_arch = "wasm32")]
fn event_bool(key: &str, value: Option<bool>) -> bool {
    unsafe {
        match value {
            Some(value) => {
                quill_event_set_bool(key.as_ptr(), key.len() as i32, i32::from(value));
                value
            }
            None => quill_event_get_bool(key.as_ptr(), key.len() as i32) != 0,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn event_bool(_key: &str, value: Option<bool>) -> bool {
    value.unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn event_set_str_impl(key: &str, value: &str) {
    unsafe {
        quill_event_set_str(
            key.as_ptr(),
            key.len() as i32,
            value.as_ptr(),
            value.len() as i32,
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn event_set_str_impl(_key: &str, _value: &str) {}

#[cfg(target_arch = "wasm32")]
fn emit_action_json(json: &str) -> Result<(), String> {
    let mut err = vec![0u8; ERROR_BUFFER_SIZE];
    let ok = unsafe {
        quill_action(
            json.as_ptr(),
            json.len() as i32,
            err.as_mut_ptr(),
            err.len() as i32,
        )
    };
    if ok != 0 {
        return Ok(());
    }
    let len = err.iter().position(|&b| b == 0).unwrap_or(err.len());
    if len == 0 {
        return Err("action rejected without a message".to_string());
    }
    Err(String::from_utf8_lossy(&err[..len]).into_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn emit_action_json(_json: &str) -> Result<(), String> {
    Err("quill-guest calls require a wasm32 plugin".to_string())
}

#[cfg(target_arch = "wasm32")]
fn read_written(buf: &[u8], written: i32) -> Result<String, String> {
    if written < 0 {
        return Err("host returned an error".to_string());
    }
    let len = written as usize;
    if len > buf.len() {
        return Err("host wrote past the buffer".to_string());
    }
    Ok(String::from_utf8_lossy(&buf[..len]).into_owned())
}

#[cfg(target_arch = "wasm32")]
fn call_json(op: &str, args: &str) -> Result<Value, String> {
    let mut out = vec![0u8; CALL_BUFFER_SIZE];
    let written = unsafe {
        quill_call(
            op.as_ptr(),
            op.len() as i32,
            args.as_ptr(),
            args.len() as i32,
            out.as_mut_ptr(),
            out.len() as i32,
        )
    };
    if written as usize == out.len() {
        return Err("result did not fit in the call buffer".to_string());
    }
    let text = read_written(&out, written)?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("invalid JSON from host: {e}"))?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("call failed")
            .to_string());
    }
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
fn call_json(_op: &str, _args: &str) -> Result<Value, String> {
    Err("quill-guest calls require a wasm32 plugin".to_string())
}

#[cfg(target_arch = "wasm32")]
fn list_ops_json() -> Result<Value, String> {
    let mut out = vec![0u8; CALL_BUFFER_SIZE];
    let written = unsafe { quill_list_ops(out.as_mut_ptr(), out.len() as i32) };
    if written as usize == out.len() {
        return Err("plugin list did not fit in the call buffer".to_string());
    }
    let text = read_written(&out, written)?;
    serde_json::from_str(&text).map_err(|e| format!("invalid JSON from host: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn list_ops_json() -> Result<Value, String> {
    Err("quill-guest calls require a wasm32 plugin".to_string())
}

#[cfg(target_arch = "wasm32")]
fn chunk_set_block_impl(x: i32, y: i32, z: i32, state_id: u32) -> Result<(), String> {
    unsafe { quill_chunk_set_block(x, y, z, state_id as i32) };
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn chunk_set_block_impl(_x: i32, _y: i32, _z: i32, _state_id: u32) -> Result<(), String> {
    Err("quill-guest calls require a wasm32 plugin".to_string())
}
