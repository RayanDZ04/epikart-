use renet::{ChannelConfig, ConnectionConfig, SendType};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const PROTOCOL_ID: u64 = 7;

#[derive(Debug, Serialize, Deserialize)]
pub enum ClientMessage {
    Input { steering: f32, throttle: f32 },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ServerMessage {
    PlayerConnected { id: u64 },
    PlayerDisconnected { id: u64 },
    Snapshot(GameState),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GameState {
    pub players: Vec<PlayerState>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlayerState {
    pub id: u64,
    pub position: [f32; 3],
    pub rotation: [f32; 4], // Quaternion
}

pub enum GameChannel {
    Input,
    State,
    Reliable,
}

impl From<GameChannel> for u8 {
    fn from(channel: GameChannel) -> Self {
        match channel {
            GameChannel::Input => 0,
            GameChannel::State => 1,
            GameChannel::Reliable => 2,
        }
    }
}

impl GameChannel {
    pub fn id(self) -> u8 {
        self.into()
    }
}

pub fn connection_config() -> ConnectionConfig {
    ConnectionConfig {
        available_bytes_per_tick: 64 * 1024,
        client_channels_config: vec![
            ChannelConfig {
                channel_id: GameChannel::Input.id(),
                max_memory_usage_bytes: 5 * 1024 * 1024,
                send_type: SendType::Unreliable,
            },
            ChannelConfig {
                channel_id: GameChannel::Reliable.id(),
                max_memory_usage_bytes: 5 * 1024 * 1024,
                send_type: SendType::ReliableOrdered {
                    resend_time: Duration::from_millis(300),
                },
            },
        ],
        server_channels_config: vec![
            ChannelConfig {
                channel_id: GameChannel::State.id(),
                max_memory_usage_bytes: 10 * 1024 * 1024,
                send_type: SendType::Unreliable,
            },
            ChannelConfig {
                channel_id: GameChannel::Reliable.id(),
                max_memory_usage_bytes: 5 * 1024 * 1024,
                send_type: SendType::ReliableOrdered {
                    resend_time: Duration::from_millis(300),
                },
            },
        ],
    }
}
