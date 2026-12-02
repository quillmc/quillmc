//! Velocity and BungeeCord proxy integration and plugin messaging.

use quill_api::virtual_world::VirtualAction;

/// Standard BungeeCord / Velocity plugin messaging channels.
pub const BUNGEE_CHANNEL_MODERN: &str = "bungeecord:main";
pub const BUNGEE_CHANNEL_LEGACY: &str = "BungeeCord";
pub const VELOCITY_CHANNEL: &str = "velocity:main";

/// Sends a player to another server connected through BungeeCord or Velocity.
pub fn connect_to_server(player_uuid: u128, target_server: &str) {
    let mut payload = Vec::new();
    write_utf(&mut payload, "Connect");
    write_utf(&mut payload, target_server);

    crate::virtual_queue::push_action(VirtualAction::SendPluginMessage {
        player_uuid,
        channel: BUNGEE_CHANNEL_MODERN.to_string(),
        data: payload,
    });
}

/// Send a custom BungeeCord plugin message.
pub fn send_bungeecord_message(player_uuid: u128, subchannel: &str, data: &[u8]) {
    let mut payload = Vec::new();
    write_utf(&mut payload, subchannel);
    payload.extend_from_slice(data);

    crate::virtual_queue::push_action(VirtualAction::SendPluginMessage {
        player_uuid,
        channel: BUNGEE_CHANNEL_MODERN.to_string(),
        data: payload,
    });
}

/// Send a custom Velocity plugin message.
pub fn send_velocity_message(player_uuid: u128, channel: &str, data: &[u8]) {
    crate::virtual_queue::push_action(VirtualAction::SendPluginMessage {
        player_uuid,
        channel: channel.to_string(),
        data: data.to_vec(),
    });
}

/// Writes a string in Java DataOutputStream UTF format (2-byte big endian length followed by bytes).
fn write_utf(buffer: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len() as u16;
    buffer.extend_from_slice(&len.to_be_bytes());
    buffer.extend_from_slice(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bungee_connect_payload() {
        let mut buf = Vec::new();
        write_utf(&mut buf, "Connect");
        write_utf(&mut buf, "lobby");

        assert_eq!(&buf[0..2], &(7u16).to_be_bytes());
        assert_eq!(&buf[2..9], b"Connect");
        assert_eq!(&buf[9..11], &(5u16).to_be_bytes());
        assert_eq!(&buf[11..16], b"lobby");
    }
}
