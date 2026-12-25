use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

static CONNECTIONS: OnceLock<Mutex<HashMap<u64, TcpStream>>> = OnceLock::new();
static LISTENERS: OnceLock<Mutex<HashMap<u64, TcpListener>>> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn connections() -> &'static Mutex<HashMap<u64, TcpStream>> {
    CONNECTIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn listeners() -> &'static Mutex<HashMap<u64, TcpListener>> {
    LISTENERS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn tcp_listen(host: &str, port: u16) -> Result<u64, String> {
    let listener = TcpListener::bind((host, port)).map_err(|e| format!("bind failed: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("nonblocking failed: {e}"))?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    listeners()
        .lock()
        .map_err(|_| "listener lock poisoned".to_string())?
        .insert(id, listener);
    Ok(id)
}

pub fn tcp_accept(listener_id: u64, timeout_ms: u64) -> Result<u64, String> {
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms.max(1));
    loop {
        let accepted = {
            let listeners = listeners()
                .lock()
                .map_err(|_| "listener lock poisoned".to_string())?;
            let listener = listeners
                .get(&listener_id)
                .ok_or_else(|| "unknown listener".to_string())?;
            listener.accept()
        };
        match accepted {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_millis(5000)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(5000)));
                let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                connections()
                    .lock()
                    .map_err(|_| "connection lock poisoned".to_string())?
                    .insert(id, stream);
                return Ok(id);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() >= deadline {
                    return Err("timeout".to_string());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(format!("accept failed: {e}")),
        }
    }
}

pub fn tcp_listener_close(id: u64) -> bool {
    listeners()
        .lock()
        .map(|mut map| map.remove(&id).is_some())
        .unwrap_or(false)
}

pub fn tcp_connect(host: &str, port: u16, timeout_ms: u64) -> Result<u64, String> {
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("resolve failed: {e}"))?
        .next()
        .ok_or_else(|| "no address".to_string())?;
    let timeout = Duration::from_millis(timeout_ms.max(1));
    let stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("connect failed: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    connections()
        .lock()
        .map_err(|_| "connection lock poisoned".to_string())?
        .insert(id, stream);
    Ok(id)
}

pub fn tcp_send(id: u64, data: &[u8]) -> Result<usize, String> {
    let mut map = connections()
        .lock()
        .map_err(|_| "connection lock poisoned".to_string())?;
    let stream = map
        .get_mut(&id)
        .ok_or_else(|| "unknown connection".to_string())?;
    stream
        .write_all(data)
        .map_err(|e| format!("write failed: {e}"))?;
    let _ = stream.flush();
    Ok(data.len())
}

pub fn tcp_recv(id: u64, max_len: usize, timeout_ms: u64) -> Result<Vec<u8>, String> {
    let mut map = connections()
        .lock()
        .map_err(|_| "connection lock poisoned".to_string())?;
    let stream = map
        .get_mut(&id)
        .ok_or_else(|| "unknown connection".to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms.max(1))));
    let mut buf = vec![0u8; max_len.clamp(1, 1 << 20)];
    match stream.read(&mut buf) {
        Ok(0) => Ok(Vec::new()),
        Ok(n) => {
            buf.truncate(n);
            Ok(buf)
        }
        Err(e)
            if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut =>
        {
            Err("timeout".to_string())
        }
        Err(e) => Err(format!("read failed: {e}")),
    }
}

pub fn tcp_close(id: u64) -> bool {
    let closed_connection = connections()
        .lock()
        .map(|mut map| map.remove(&id).is_some())
        .unwrap_or(false);
    let closed_listener = listeners()
        .lock()
        .map(|mut map| map.remove(&id).is_some())
        .unwrap_or(false);
    closed_connection || closed_listener
}
