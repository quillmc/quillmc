//! Proximity Voice Chat UDP Audio Bridge (Simple Voice Chat / Plasmo Voice style).

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::thread::{self, JoinHandle};

/// 3D player position for spatial distance routing.
#[derive(Debug, Clone, Copy)]
pub struct VoicePosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl VoicePosition {
    pub fn distance_squared(&self, other: &VoicePosition) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

/// UDP proximity audio routing engine.
pub struct VoiceServer {
    running: Arc<AtomicBool>,
    positions: Arc<Mutex<HashMap<u128, VoicePosition>>>,
    clients: Arc<Mutex<HashMap<u128, SocketAddr>>>,
    max_distance_sq: f64,
    worker_handle: Option<JoinHandle<()>>,
}

impl VoiceServer {
    pub fn new(max_distance: f64) -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            positions: Arc::new(Mutex::new(HashMap::new())),
            clients: Arc::new(Mutex::new(HashMap::new())),
            max_distance_sq: max_distance * max_distance,
            worker_handle: None,
        }
    }

    pub fn update_player_position(&self, player_uuid: u128, x: f64, y: f64, z: f64) {
        let mut pos = self.positions.lock().unwrap();
        pos.insert(player_uuid, VoicePosition { x, y, z });
    }

    pub fn remove_player(&self, player_uuid: u128) {
        self.positions.lock().unwrap().remove(&player_uuid);
        self.clients.lock().unwrap().remove(&player_uuid);
    }

    pub fn register_client(&self, player_uuid: u128, addr: SocketAddr) {
        self.clients.lock().unwrap().insert(player_uuid, addr);
    }

    /// Route voice audio frame from a sender to nearby connected players.
    pub fn route_audio_frame(&self, sender_uuid: u128, _audio_data: &[u8]) -> Vec<u128> {
        let positions = self.positions.lock().unwrap();
        let clients = self.clients.lock().unwrap();

        let sender_pos = match positions.get(&sender_uuid) {
            Some(p) => *p,
            None => return Vec::new(),
        };

        let mut recipients = Vec::new();
        for (&uuid, &target_pos) in positions.iter() {
            if uuid == sender_uuid {
                continue;
            }
            if sender_pos.distance_squared(&target_pos) <= self.max_distance_sq {
                if clients.contains_key(&uuid) {
                    recipients.push(uuid);
                }
            }
        }
        recipients
    }

    /// Start non-blocking UDP server on given port (e.g. 24454).
    pub fn start(&mut self, bind_addr: &str) -> std::io::Result<()> {
        let socket = UdpSocket::bind(bind_addr)?;
        socket.set_nonblocking(true)?;

        let running = self.running.clone();
        running.store(true, Ordering::SeqCst);

        let positions = self.positions.clone();
        let clients = self.clients.clone();
        let max_distance_sq = self.max_distance_sq;

        let handle = thread::spawn(move || {
            let mut buf = [0u8; 2048];
            while running.load(Ordering::Relaxed) {
                if let Ok((len, src)) = socket.recv_from(&mut buf) {
                    if len >= 16 {
                        // First 16 bytes: player UUID
                        let uuid = u128::from_be_bytes(buf[0..16].try_into().unwrap());
                        clients.lock().unwrap().insert(uuid, src);

                        let pos_lock = positions.lock().unwrap();
                        let client_lock = clients.lock().unwrap();

                        if let Some(&sender_pos) = pos_lock.get(&uuid) {
                            for (&target_uuid, &target_pos) in pos_lock.iter() {
                                if target_uuid == uuid {
                                    continue;
                                }
                                if sender_pos.distance_squared(&target_pos) <= max_distance_sq {
                                    if let Some(&target_addr) = client_lock.get(&target_uuid) {
                                        let _ = socket.send_to(&buf[..len], target_addr);
                                    }
                                }
                            }
                        }
                    }
                } else {
                    thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });

        self.worker_handle = Some(handle);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

impl Drop for VoiceServer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proximity_routing() {
        let server = VoiceServer::new(20.0); // 20 blocks max distance

        let addr1: SocketAddr = "127.0.0.1:10001".parse().unwrap();
        let addr2: SocketAddr = "127.0.0.1:10002".parse().unwrap();
        let addr3: SocketAddr = "127.0.0.1:10003".parse().unwrap();

        server.register_client(1, addr1);
        server.register_client(2, addr2);
        server.register_client(3, addr3);

        server.update_player_position(1, 0.0, 64.0, 0.0);
        server.update_player_position(2, 5.0, 64.0, 0.0);   // 5 blocks away (in range)
        server.update_player_position(3, 100.0, 64.0, 0.0); // 100 blocks away (out of range)

        let recipients = server.route_audio_frame(1, &[0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(recipients, vec![2]);
    }
}
