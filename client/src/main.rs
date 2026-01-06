use macroquad::prelude::*;
use renet::{RenetClient};
use renet_netcode::{ClientAuthentication, NetcodeClientTransport};
use shared::{ClientMessage, GameState, ServerMessage, PROTOCOL_ID};
use std::net::{UdpSocket, SocketAddr};
use std::time::{SystemTime, Duration};

#[macroquad::main("Epikart Client")]
async fn main() {
    let server_addr: SocketAddr = "127.0.0.1:5000".parse().unwrap();
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    
    // Client ID
    let client_id = current_time.as_millis() as u64; 

    // Setup Renet Client
    let mut client = RenetClient::new(shared::connection_config());

    // Setup Transport
    let authentication = ClientAuthentication::Unsecure {
        client_id,
        protocol_id: PROTOCOL_ID,
        server_addr,
        user_data: None,
    };
    
    let mut transport = NetcodeClientTransport::new(current_time, authentication, socket).unwrap();
    
    let mut game_state = GameState { players: vec![] };

    println!("Connecting to server at {} with ID {}", server_addr, client_id);
    let mut connected = false;

    loop {
        let dt = get_frame_time(); 
        
        // 1. Process Network
        client.update(Duration::from_secs_f32(dt));
        transport.update(Duration::from_secs_f32(dt), &mut client).unwrap();

        // 2. Check connection state
        // In Renet 1.0+, `NetcodeClientTransport` manages its state internally.
        // There is usually `is_connected()` but if it's missing, we can check via `client.is_connected()` if it's synced?
        // OR we just use `transport.is_connecting()` if available, or just check `transport.disconnect()` logic.
        // Actually, if `NetcodeClientTransport` has NO `is_connected`, check `is_connecting`.
        // If neither exists, `transport.target_server_addr()` or similar?
        // Wait, I can try `client` state?
        // Actually, `renet_netcode` 1.2.0 source code has `is_connected(&self) -> bool`.
        // Why does it say it's missing? Maybe I am importing the wrong crate or version mismatch?
        // Actually, checking `transport.is_connected()` failure means it might not be public or trait bound?
        // For now, let's assume if it disconnects it throws error or returns explicit state.
        // Let's rely on `client.receive_message` working implies connection.
        
        // Let's try `transport.is_connecting()` if it exists, or just omit direct check?
        // But we want to show "Connecting..." text.
        // Let's use `transport.is_connecting`? No, that also failed?
        
        // Workaround: If we receive any packet, assume connected.
        // Or check `client.is_connected()` (which returns true if connected).
        if client.is_connected() {
            connected = true;
            // Handle Messages
            while let Some(message) = client.receive_message(shared::GameChannel::Reliable.id()) {
               if let Ok(server_msg) = bincode::deserialize::<ServerMessage>(&message) {
                   match server_msg {
                       ServerMessage::PlayerConnected { id } => println!("Player {} joined!", id),
                       ServerMessage::PlayerDisconnected { id } => println!("Player {} left!", id),
                       _ => {}
                   }
               }
            }
            
            while let Some(message) = client.receive_message(shared::GameChannel::State.id()) {
               if let Ok(server_msg) = bincode::deserialize::<ServerMessage>(&message) {
                   if let ServerMessage::Snapshot(state) = server_msg {
                       game_state = state;
                   }
               }
            }
            
            // 2. Send Input
            let mut steering = 0.0;
            let mut throttle = 0.0;
            
            if is_key_down(KeyCode::Up) { throttle += 1.0; }
            if is_key_down(KeyCode::Down) { throttle -= 1.0; }
            if is_key_down(KeyCode::Left) { steering -= 1.0; }
            if is_key_down(KeyCode::Right) { steering += 1.0; }
            
            let input = ClientMessage::Input { steering, throttle };
            let input_bytes = bincode::serialize(&input).unwrap();
            client.send_message(shared::GameChannel::Input.id(), input_bytes);
        } else {
            connected = false;
        }

        transport.send_packets(&mut client).unwrap();

        // 3. Render
        clear_background(LIGHTGRAY);
        
        // Draw grid
        for i in -10..10 {
             draw_line(i as f32 * 20.0, -200.0, i as f32 * 20.0, 200.0, 1.0, GRAY);
             draw_line(-200.0, i as f32 * 20.0, 200.0, i as f32 * 20.0, 1.0, GRAY);
        }

        for player in &game_state.players {
            let screen_x = screen_width() / 2.0 + player.position[0] * 20.0; 
            let screen_y = screen_height() / 2.0 - player.position[2] * 20.0; 
            
            let color = if player.id == client_id { BLUE } else { BLACK };
            
            draw_rectangle(screen_x - 10.0, screen_y - 10.0, 20.0, 20.0, color);
            draw_text(&format!("ID: {}", player.id), screen_x - 10.0, screen_y - 15.0, 15.0, BLACK);
        }
        
        if !connected {
            draw_text("Connecting/Not Connected...", 20.0, 20.0, 30.0, DARKGRAY);
        } else {
            draw_text("Connected!", 20.0, 20.0, 30.0, GREEN);
        }

        next_frame().await
    }
}
