use anyhow::Result;
use renet::{
    RenetServer, ServerEvent,
};
use renet_netcode::{
    NetcodeServerTransport, ServerAuthentication, ServerConfig,
};
use shared::{connection_config, ClientMessage, GameState, PlayerState, ServerMessage, PROTOCOL_ID};
use std::{
    collections::HashMap,
    net::{UdpSocket, SocketAddr},
    thread,
    time::{Duration, Instant, SystemTime},
};

fn main() -> Result<()> {
    env_logger::init();
    println!("Starting Epikart Server...");

    // 1. Setup Renet Server
    let mut server = RenetServer::new(connection_config());

    // 2. Setup Transport (UDP)
    let public_addr: SocketAddr = "0.0.0.0:5000".parse()?;
    let socket = UdpSocket::bind(public_addr)?;
    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let server_config = ServerConfig {
        current_time,
        max_clients: 64,
        protocol_id: PROTOCOL_ID,
        public_addresses: vec![public_addr],
        authentication: ServerAuthentication::Unsecure,
    };
    
    let mut transport = NetcodeServerTransport::new(server_config, socket)?;

    println!("Server listening on {}", public_addr);
    if let Ok(my_ip) = local_ip_address::local_ip() {
        println!("LAN IP: {}:5000", my_ip);
    }

    // Game State
    let mut players: HashMap<u64, PlayerState> = HashMap::new();
    let mut last_updated = Instant::now();

    loop {
        let now = Instant::now();
        let duration = now - last_updated;
        last_updated = now;

        // Apply network updates
        server.update(duration);
        transport.update(duration, &mut server)?;

        // Handle events
        while let Some(event) = server.get_event() {
            match event {
                ServerEvent::ClientConnected { client_id } => {
                    println!("Player {} connected.", client_id);
                    players.insert(client_id, PlayerState {
                        id: client_id,
                        position: [0.0, 5.0, 0.0], // Start slightly in air
                        rotation: [0.0, 0.0, 0.0, 1.0],
                    });
                    
                    let message = bincode::serialize(&ServerMessage::PlayerConnected { id: client_id })?;
                    server.broadcast_message(shared::GameChannel::Reliable.id(), message);
                }
                ServerEvent::ClientDisconnected { client_id, reason } => {
                    println!("Player {} disconnected: {}", client_id, reason);
                    players.remove(&client_id);
                    
                     let message = bincode::serialize(&ServerMessage::PlayerDisconnected { id: client_id })?;
                    server.broadcast_message(shared::GameChannel::Reliable.id(), message);
                }
            }
        }

        // Handle Messages
        for client_id in server.clients_id() {
            while let Some(message) = server.receive_message(client_id, shared::GameChannel::Input.id()) {
                if let Ok(input) = bincode::deserialize::<ClientMessage>(&message) {
                    if let Some(player) = players.get_mut(&client_id) {
                        match input {
                            ClientMessage::Input { steering, throttle } => {
                                // VERY BASIC PHYSICS
                                player.position[2] += throttle * 0.5; 
                                player.position[0] += steering * 0.2;
                            }
                        }
                    }
                }
            }
        }
        
        // Broadcast Snapshot (State)
        let state = GameState {
            players: players.values().cloned().collect(),
        };
        let snapshot_bytes = bincode::serialize(&ServerMessage::Snapshot(state))?;
        server.broadcast_message(shared::GameChannel::State.id(), snapshot_bytes);

        // Send packets
        transport.send_packets(&mut server);

        // Sleep to maintain ~60Hz
        thread::sleep(Duration::from_millis(16));
    }
}
