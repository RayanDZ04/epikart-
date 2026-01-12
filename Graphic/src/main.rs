use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::f32::consts::PI;
const START_CAR_POS: Vec3 = Vec3::new(38.268, 0.5, -3.802);
const START_CAR_SCALE: f32 = 0.8;
const START_CAR_ROT_Y: f32 = PI; 
const CAR_MODEL_YAW_FINE_TUNE_DEG: f32 = 35.0;
const CAR_MODEL_YAW_OFFSET: f32 = CAR_MODEL_YAW_FINE_TUNE_DEG * PI / 180.0;
const START_CAM_POS: Vec3 = Vec3::new(0.0, 6.0, 12.0);
const START_CAM_TARGET: Vec3 = START_CAR_POS;
const USE_AUTO_PLACEMENT: bool = false;
const MAP_CONTROL_ENABLED: bool = true; 
#[derive(Resource, Clone, Copy)]
struct Gravity {
    accel_y: f32,
    floor_y: f32,
}

#[derive(Component, Default)]
struct Velocity(Vec3);

#[derive(Resource, Clone, Copy)]
struct CarControlSettings {
    accel: f32,
    brake: f32,
    max_speed: f32,
    turn_speed: f32,
    friction: f32,
}

#[derive(Component)]
struct MainCamera;

#[derive(Component)]
struct MapRoot;

#[derive(Component)]
struct Car;

#[derive(Resource, Clone, Copy)]
struct ZoomTarget(Vec3);

#[derive(Resource, Clone, Copy)]
struct ZoomSettings {
    speed: f32,
    min_distance: f32,
    max_distance: f32,
}

#[derive(Resource)]
struct AutoPlacementState {
    stable_frames: u8,
    last_center: Vec3,
    last_radius: f32,
    done: bool,
}

impl Default for AutoPlacementState {
    fn default() -> Self {
        Self {
            stable_frames: 0,
            last_center: Vec3::ZERO,
            last_radius: 0.0,
            done: false,
        }
    }
}


#[derive(Resource, Clone, Copy)]
struct MapManipulationSettings {
    rotate_speed_radians_per_sec: f32,
}

#[derive(Resource, Default)]
struct DragState {
    active: bool,
    last_cursor_pos: Vec2,
}

#[derive(Resource, Clone, Copy)]
struct PanSettings {
    pixels_to_world: f32,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(ZoomTarget(Vec3::ZERO))
        .insert_resource(ZoomSettings {
            speed: 10.0,
            min_distance: 1.0,
            max_distance: 500.0,
        })
        .insert_resource(AutoPlacementState::default())
        .insert_resource(MapManipulationSettings {
            rotate_speed_radians_per_sec: 1.5,
        })
        .insert_resource(DragState::default())
        .insert_resource(PanSettings { pixels_to_world: 0.002 })
        .insert_resource(Gravity {
            accel_y: -9.81,
            floor_y: 0.0,
        })
        .insert_resource(CarControlSettings {
            accel: 25.0,
            brake: 30.0,
            max_speed: 40.0,
            turn_speed: 2.8,
            friction: 6.0,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, car_drive_input.before(apply_gravity_to_car))
        .add_systems(Update, zoom_with_plus_minus)
        .add_systems(Update, rotate_map_with_arrows)
        .add_systems(Update, apply_gravity_to_car)
        .add_systems(Update, follow_camera_to_car.after(apply_gravity_to_car))
        .add_systems(Update, auto_place_camera_and_car)
        .add_systems(Update, debug_on_right_click)
        .add_systems(Update, log_camera_position_on_p)
        .add_systems(Update, drag_pan_map)
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>, mut zoom_target: ResMut<ZoomTarget>) {
    // Lumières
    commands.spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            illuminance: 10_000.0,
            shadows_enabled: false,
            ..default()
        },
        transform: Transform::from_xyz(6.0, 10.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });

    commands.spawn(PointLightBundle {
        point_light: PointLight {
            intensity: 1500.0,
            range: 100.0,
            ..default()
        },
        transform: Transform::from_xyz(0.0, 8.0, 0.0),
        ..default()
    });

    // Caméra
    commands.spawn((
        MainCamera,
        Camera3dBundle {
            transform: Transform::from_translation(START_CAM_POS).looking_at(START_CAM_TARGET, Vec3::Y),
            ..default()
        },
    ));

    let map_scene: Handle<Scene> = asset_server.load("map.glb#Scene0");
    let map_entity = commands
        .spawn((MapRoot, SceneBundle { scene: map_scene, ..default() }))
        .id();

    let car_scene: Handle<Scene> = asset_server.load("bmw.glb#Scene0");
    commands.entity(map_entity).with_children(|parent| {
        parent
            .spawn((
                Car,
                Velocity::default(),
                SpatialBundle {
                    transform: Transform::from_translation(START_CAR_POS)
                        .with_rotation(Quat::from_rotation_y(START_CAR_ROT_Y))
                        .with_scale(Vec3::splat(START_CAR_SCALE)),
                    ..default()
                },
            ))
            .with_children(|car_parent| {
                car_parent.spawn(SceneBundle {
                    scene: car_scene,
                    transform: Transform::from_rotation(Quat::from_rotation_y(PI + CAR_MODEL_YAW_OFFSET)),
                    ..default()
                });
            });
    });

    zoom_target.0 = START_CAM_TARGET;

    info!("Chargement de map.glb... Si l'écran est noir, essaie de bouger la caméra ou vérifie que la scène est bien #Scene0.");
}

fn rotate_map_with_arrows(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    settings: Res<MapManipulationSettings>,
    mut map_q: Query<&mut Transform, With<MapRoot>>,
) {
    if !MAP_CONTROL_ENABLED {
        return;
    }

    let left = keys.pressed(KeyCode::ArrowLeft);
    let right = keys.pressed(KeyCode::ArrowRight);
    let up = keys.pressed(KeyCode::ArrowUp);
    let down = keys.pressed(KeyCode::ArrowDown);

    if !left && !right && !up && !down {
        return;
    }

    let Ok(mut map_transform) = map_q.get_single_mut() else {
        return;
    };

    let yaw_dir = if left { 1.0 } else if right { -1.0 } else { 0.0 };
    if yaw_dir != 0.0 {
        let delta = yaw_dir * settings.rotate_speed_radians_per_sec * time.delta_seconds();
        map_transform.rotate_y(delta);
    }

    let pitch_dir = if up { 1.0 } else if down { -1.0 } else { 0.0 };
    if pitch_dir != 0.0 {
        let delta = pitch_dir * settings.rotate_speed_radians_per_sec * time.delta_seconds();
        map_transform.rotate_local_x(delta);
    }
}

fn zoom_with_plus_minus(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    zoom_target: Res<ZoomTarget>,
    settings: Res<ZoomSettings>,
    mut camera_q: Query<&mut Transform, With<MainCamera>>,
) {
    let zoom_in = keys.pressed(KeyCode::Equal) || keys.pressed(KeyCode::NumpadAdd);
    let zoom_out = keys.pressed(KeyCode::Minus) || keys.pressed(KeyCode::NumpadSubtract);

    if !zoom_in && !zoom_out {
        return;
    }

    let Ok(mut camera_transform) = camera_q.get_single_mut() else {
        return;
    };

    let target = zoom_target.0;
    let to_target = target - camera_transform.translation;
    let distance = to_target.length().max(0.0001);
    let direction = to_target / distance;

    let step = settings.speed * time.delta_seconds();
    let desired_distance = if zoom_in {
        (distance - step).clamp(settings.min_distance, settings.max_distance)
    } else {
        (distance + step).clamp(settings.min_distance, settings.max_distance)
    };

    camera_transform.translation = target - direction * desired_distance;
    camera_transform.look_at(target, Vec3::Y);
}

fn apply_gravity_to_car(
    time: Res<Time>,
    gravity: Res<Gravity>,
    mut car_q: Query<(&mut Transform, &mut Velocity), With<Car>>,
) {
    let Ok((mut transform, mut vel)) = car_q.get_single_mut() else {
        return;
    };

    vel.0.y += gravity.accel_y * time.delta_seconds();
    transform.translation += vel.0 * time.delta_seconds();

    if transform.translation.y < gravity.floor_y {
        transform.translation.y = gravity.floor_y;
        if vel.0.y < 0.0 {
            vel.0.y = 0.0;
        }
    }
}

fn car_drive_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<CarControlSettings>,
    mut car_q: Query<(&mut Transform, &mut Velocity), With<Car>>,
) {
    let Ok((mut transform, mut vel)) = car_q.get_single_mut() else {
        return;
    };

    let dt = time.delta_seconds();
    let forward_key = keys.pressed(KeyCode::KeyZ) || keys.pressed(KeyCode::KeyW);
    let back_key = keys.pressed(KeyCode::KeyS);
    let left_key = keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::KeyA);
    let right_key = keys.pressed(KeyCode::KeyD);

    let forward_in = (forward_key as i32) - (back_key as i32);
    let turn_in = (left_key as i32) - (right_key as i32);

    let mut forward: Vec3 = transform.forward().into();
    forward.y = 0.0;
    if forward.length_squared() < 1e-6 {
        forward = -Vec3::Z;
    }
    forward = forward.normalize();

    let mut horizontal = Vec3::new(vel.0.x, 0.0, vel.0.z);
    if forward_in != 0 {
        let accel = if forward_in > 0 { settings.accel } else { settings.brake };
        horizontal += forward * (accel * dt * forward_in as f32);
    }

    let speed = horizontal.length();
    if speed > 0.0 {
        let drop = (settings.friction * dt).min(1.0);
        horizontal *= 1.0 - drop;
    }

    let new_speed = horizontal.length();
    if new_speed > settings.max_speed {
        horizontal = horizontal.normalize() * settings.max_speed;
    }

    if turn_in != 0 && new_speed > 0.1 {
        let turn_scale = (new_speed / settings.max_speed).clamp(0.2, 1.0);
        let yaw = turn_in as f32 * settings.turn_speed * turn_scale * dt;
        transform.rotate_y(yaw);
    }

    let mut forward_after: Vec3 = transform.forward().into();
    forward_after.y = 0.0;
    if forward_after.length_squared() < 1e-6 {
        forward_after = -Vec3::Z;
    }
    forward_after = forward_after.normalize();
    horizontal = forward_after * horizontal.dot(forward_after);

    vel.0.x = horizontal.x;
    vel.0.z = horizontal.z;
}

fn follow_camera_to_car(
    car_q: Query<&GlobalTransform, With<Car>>,
    mut cam_q: Query<&mut Transform, (With<MainCamera>, Without<Car>)>,
) {
    let Ok(car_gt) = car_q.get_single() else {
        return;
    };
    let Ok(mut cam) = cam_q.get_single_mut() else {
        return;
    };

    let height = 2.4;
    let back_dist = 7.0;
    let look_ahead = 1.0;
    let side_offset = 0.0;
    let target_side_offset = -5.0;

    let car_pos = car_gt.translation();

    let mut forward: Vec3 = car_gt.forward().into(); 
    forward.y = 0.0;
    if forward.length_squared() < 1e-6 {
        forward = -Vec3::Z;
    }
    forward = forward.normalize();

    let mut right: Vec3 = car_gt.right().into();
    right.y = 0.0;
    if right.length_squared() < 1e-6 {
        right = Vec3::X;
    }
    right = right.normalize();

    let cam_pos = car_pos - forward * back_dist + right * side_offset + Vec3::Y * height;
    let target = car_pos + forward * look_ahead + right * target_side_offset + Vec3::Y * 0.9;

    cam.translation = cam_pos;
    cam.look_at(target, Vec3::Y);
}

fn log_camera_position_on_p(
    keys: Res<ButtonInput<KeyCode>>,
    camera_q: Query<&Transform, With<MainCamera>>,
) {
    if !keys.just_pressed(KeyCode::KeyP) {
        return;
    }

    let Ok(transform) = camera_q.get_single() else {
        return;
    };

    let pos = transform.translation;
    info!(
        "[pos] camera x={:.3} y={:.3} z={:.3}",
        pos.x,
        pos.y,
        pos.z
    );
}

fn auto_place_camera_and_car(
    mut state: ResMut<AutoPlacementState>,
    mut zoom_target: ResMut<ZoomTarget>,
    mut zoom_settings: ResMut<ZoomSettings>,
    mut map_root_q: Query<(Entity, &GlobalTransform, &mut Transform), (With<MapRoot>, Without<Car>, Without<MainCamera>)>,
    aabb_q: Query<(&bevy::render::primitives::Aabb, &GlobalTransform, Option<&Parent>)>,
    parent_q: Query<&Parent>,
    mut camera_q: Query<&mut Transform, (With<MainCamera>, Without<Car>, Without<MapRoot>)>,
    mut car_q: Query<&mut Transform, (With<Car>, Without<MainCamera>)>,
) {
    if !USE_AUTO_PLACEMENT {
        return;
    }

    if state.done {
        return;
    }

    let Ok((map_entity, _map_global, mut map_transform)) = map_root_q.get_single_mut() else {
        return;
    };

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut found_any = false;

    for (aabb, global, parent) in &aabb_q {
        let mut current_parent = parent.map(|p| p.get());
        let mut is_descendant = false;
        while let Some(p) = current_parent {
            if p == map_entity {
                is_descendant = true;
                break;
            }
            current_parent = parent_q.get(p).ok().map(|pp| pp.get());
        }

        if !is_descendant {
            continue;
        }
        let c = aabb.center;
        let h = aabb.half_extents;
        let corners = [
            Vec3::new(c.x - h.x, c.y - h.y, c.z - h.z),
            Vec3::new(c.x - h.x, c.y - h.y, c.z + h.z),
            Vec3::new(c.x - h.x, c.y + h.y, c.z - h.z),
            Vec3::new(c.x - h.x, c.y + h.y, c.z + h.z),
            Vec3::new(c.x + h.x, c.y - h.y, c.z - h.z),
            Vec3::new(c.x + h.x, c.y - h.y, c.z + h.z),
            Vec3::new(c.x + h.x, c.y + h.y, c.z - h.z),
            Vec3::new(c.x + h.x, c.y + h.y, c.z + h.z),
        ];

        for local_corner in corners {
            let world_corner = global.transform_point(local_corner);
            min = min.min(world_corner);
            max = max.max(world_corner);
        }

        found_any = true;
    }

    if !found_any {
        return;
    }

    let center = (min + max) * 0.5;
    let size = max - min;
    let radius = size.length().max(0.01) * 0.5;

    let eps = (radius * 0.001).max(0.01);
    if (center - state.last_center).length() < eps && (radius - state.last_radius).abs() < eps {
        state.stable_frames = state.stable_frames.saturating_add(1);
    } else {
        state.stable_frames = 0;
        state.last_center = center;
        state.last_radius = radius;
    }

    let shift = Vec3::new(center.x, 0.0, center.z);
    map_transform.translation -= shift;
    let centered_target = Vec3::new(0.0, center.y, 0.0);

    zoom_target.0 = centered_target;

    zoom_settings.min_distance = (radius * 0.03).max(0.05);
    zoom_settings.max_distance = (radius * 8.0).max(50.0);
    zoom_settings.speed = (radius * 2.0).clamp(2.0, 400.0);

    if let Ok(mut cam) = camera_q.get_single_mut() {
        cam.translation = centered_target + Vec3::new(0.0, radius * 1.0, radius * 2.0);
        cam.look_at(centered_target, Vec3::Y);
    }

    if let Ok(mut car) = car_q.get_single_mut() {
        let ground_offset = (size.y * 0.02).max(0.1);
        car.translation = Vec3::new(0.0, ground_offset, 0.0);
        let car_scale = ((radius / 60.0) * 0.4).clamp(0.02, 10.0);
        car.scale = Vec3::splat(car_scale);
        car.rotation = Quat::from_rotation_y(START_CAR_ROT_Y);
    }

    if state.stable_frames >= 5 {
        state.done = true;
    }
}

fn debug_on_right_click(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform, &Transform), With<MainCamera>>,
    zoom_target: Res<ZoomTarget>,
) {
    if !buttons.just_pressed(MouseButton::Right) {
        return;
    }

    let Ok(window) = windows.get_single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        info!("[debug] clic droit: pas de cursor_position (hors fenêtre?)");
        return;
    };

    let Ok((camera, cam_global, cam_local)) = camera_q.get_single() else {
        return;
    };

    let target = zoom_target.0;
    let zoom_distance = cam_local.translation.distance(target);

    let plane_y = target.y;
    let mut world_hit: Option<Vec3> = None;

    if let Some(ray) = camera.viewport_to_world(cam_global, cursor_pos) {
        let origin = ray.origin;
        let dir = ray.direction;
        let denom = dir.y;
        if denom.abs() > 1e-6 {
            let t = (plane_y - origin.y) / denom;
            if t.is_finite() && t >= 0.0 {
                world_hit = Some(origin + dir * t);
            }
        }
    }

    match world_hit {
        Some(p) => {
            let dir = (p - cam_local.translation).normalize_or_zero();
            info!(
                "[debug] RMB cursor_px=({:.1},{:.1}) world=({:.3},{:.3},{:.3}) dir=({:.3},{:.3},{:.3}) target=({:.3},{:.3},{:.3}) zoom_dist={:.3}",
                cursor_pos.x,
                cursor_pos.y,
                p.x,
                p.y,
                p.z,
                dir.x,
                dir.y,
                dir.z,
                target.x,
                target.y,
                target.z,
                zoom_distance
            );
        }
        None => {
            info!(
                "[debug] RMB cursor_px=({:.1},{:.1}) world=(none) target=({:.3},{:.3},{:.3}) zoom_dist={:.3}",
                cursor_pos.x,
                cursor_pos.y,
                target.x,
                target.y,
                target.z,
                zoom_distance
            );
        }
    }
}

fn drag_pan_map(
    mut drag: ResMut<DragState>,
    pan: Res<PanSettings>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&GlobalTransform, &Transform), (With<MainCamera>, Without<MapRoot>)>,
    zoom_target: Res<ZoomTarget>,
    mut map_q: Query<&mut Transform, (With<MapRoot>, Without<MainCamera>)>,
) {
    if !MAP_CONTROL_ENABLED {
        return;
    }

    let Ok(window) = windows.get_single() else {
        return;
    };

    let Some(cursor_pos) = window.cursor_position() else {
        drag.active = false;
        return;
    };
    if buttons.just_pressed(MouseButton::Left) {
        drag.active = true;
        drag.last_cursor_pos = cursor_pos;
        return;
    }

    if buttons.just_released(MouseButton::Left) {
        drag.active = false;
        return;
    }

    if !drag.active || !buttons.pressed(MouseButton::Left) {
        return;
    }

    let delta = cursor_pos - drag.last_cursor_pos;
    drag.last_cursor_pos = cursor_pos;

    let Ok((cam_global, cam_local)) = camera_q.get_single() else {
        return;
    };
    let target = zoom_target.0;
    let zoom_distance = cam_local.translation.distance(target);
    let scale = pan.pixels_to_world * zoom_distance;
    let mut right = cam_global.right();
    let mut forward = cam_global.forward();
    right.y = 0.0;
    forward.y = 0.0;
    if right.length_squared() < 1e-6 || forward.length_squared() < 1e-6 {
        return;
    }
    right = right.normalize();
    forward = forward.normalize();
    let translation = right * (delta.x * scale) - forward * (delta.y * scale);
    let Ok(mut map_transform) = map_q.get_single_mut() else {
        return;
    };
    map_transform.translation += translation;
}
