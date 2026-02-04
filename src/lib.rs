use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::pbr::CascadeShadowConfigBuilder;
use bevy::input::mouse::{MouseButton, MouseMotion, MouseWheel};
use bevy::asset::LoadState;
use std::collections::VecDeque;
use rand::Rng;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

const TILE_SIZE: f32 = 2.0;
const MAP_SIZE: i32 = 40;
const CAMERA_SPEED: f32 = 20.0;

// ===== COMPONENTS =====

#[derive(Component)]
struct MainCamera;

#[derive(Component)]
struct CameraRig {
    target: Vec3,
    distance: f32,
    angle: f32,
    pitch: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            target: Vec3::new(-20.0, 0.0, -20.0),
            distance: 35.0,
            angle: std::f32::consts::FRAC_PI_4,
            pitch: 0.9,
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum UnitType {
    Worker,
    Soldier,
    Archer,
    Knight,
}

impl UnitType {
    fn speed(&self) -> f32 {
        match self { UnitType::Worker => 6.0, UnitType::Soldier => 5.0, UnitType::Archer => 5.5, UnitType::Knight => 4.0 }
    }
    fn max_health(&self) -> f32 {
        match self { UnitType::Worker => 50.0, UnitType::Soldier => 100.0, UnitType::Archer => 60.0, UnitType::Knight => 200.0 }
    }
    fn attack_damage(&self) -> f32 {
        match self { UnitType::Worker => 5.0, UnitType::Soldier => 15.0, UnitType::Archer => 12.0, UnitType::Knight => 25.0 }
    }
    fn attack_range(&self) -> f32 {
        match self { UnitType::Worker => 2.0, UnitType::Soldier => 2.5, UnitType::Archer => 15.0, UnitType::Knight => 3.0 }
    }
    fn scale(&self) -> f32 {
        match self { UnitType::Worker => 0.35, UnitType::Soldier => 0.4, UnitType::Archer => 0.38, UnitType::Knight => 0.5 }
    }
}

#[derive(Component)]
struct Unit {
    team: u8,
    health: f32,
    path: VecDeque<Vec3>,
    attack_target: Option<Entity>,
    attack_cooldown: f32,
}

#[derive(Component)]
struct Selected;

#[derive(Component)]
struct SelectionRing;

#[derive(Component)]
struct HealthBarBg;

#[derive(Component)]
struct HealthBarFg;

#[derive(Component)]
struct Projectile {
    velocity: Vec3,
    damage: f32,
    team: u8,
    lifetime: f32,
}

#[derive(Component)]
struct TreeMarker;

#[derive(Component)]
struct RockMarker;

// ===== RESOURCES =====

#[derive(Resource)]
struct GltfAssets {
    character: Handle<Scene>,
    enemy: Handle<Scene>,
    tree: Handle<Scene>,
    rock: Handle<Scene>,
}

#[derive(Resource, Default)]
struct AssetLoadState {
    loaded: bool,
    spawned: bool,
}

#[derive(Resource)]
struct ProceduralAssets {
    projectile_mesh: Handle<Mesh>,
    projectile_mat: Handle<StandardMaterial>,
    selection_mesh: Handle<Mesh>,
    selection_mat: Handle<StandardMaterial>,
    health_mesh: Handle<Mesh>,
    health_bg_mat: Handle<StandardMaterial>,
    health_fg_mat: Handle<StandardMaterial>,
    gold_mesh: Handle<Mesh>,
    gold_mat: Handle<StandardMaterial>,
    building_mesh: Handle<Mesh>,
    roof_mesh: Handle<Mesh>,
    player_building_mat: Handle<StandardMaterial>,
    enemy_building_mat: Handle<StandardMaterial>,
    roof_mat: Handle<StandardMaterial>,
    ground_mat: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct WaveSystem { timer: f32, wave: u32 }
impl Default for WaveSystem { fn default() -> Self { Self { timer: 30.0, wave: 0 } } }

#[derive(Resource, Default)]
struct SelectionState { start: Option<Vec2>, dragging: bool }

#[derive(Resource, Default)]
struct MouseWorld(Option<Vec3>);

// ===== MAIN =====

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn wasm_main() {
    console_error_panic_hook::set_once();
    main();
}

pub fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "CONQUEST 3D".into(),
                resolution: (1280.0, 720.0).into(),
                canvas: Some("#game".into()),
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        }))
        .init_resource::<AssetLoadState>()
        .init_resource::<WaveSystem>()
        .init_resource::<SelectionState>()
        .init_resource::<MouseWorld>()
        .add_systems(Startup, setup)
        .add_systems(Update, (
            check_assets_and_spawn,
            camera_control,
            mouse_to_world,
            selection_input,
            movement_command,
            unit_movement,
            unit_combat,
            projectile_update,
            wave_spawner,
            update_health_bars,
            update_selection_rings,
            cleanup_dead,
        ))
        .run();
}

// ===== SETUP =====

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Load GLTF scenes
    let gltf = GltfAssets {
        character: asset_server.load("models/character.glb#Scene0"),
        enemy: asset_server.load("models/enemy.glb#Scene0"),
        tree: asset_server.load("models/tree.glb#Scene0"),
        rock: asset_server.load("models/rock_large.glb#Scene0"),
    };
    commands.insert_resource(gltf);

    // Procedural assets for effects/UI
    let proc = ProceduralAssets {
        projectile_mesh: meshes.add(Sphere::new(0.2)),
        projectile_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.9, 0.2),
            emissive: LinearRgba::new(2.0, 1.5, 0.0, 1.0),
            unlit: true,
            ..default()
        }),
        selection_mesh: meshes.add(Torus::new(0.5, 0.65)),
        selection_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.0, 1.0, 0.3, 0.8),
            emissive: LinearRgba::new(0.0, 0.8, 0.2, 1.0),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        health_mesh: meshes.add(Cuboid::new(1.0, 0.12, 0.08)),
        health_bg_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.4, 0.0, 0.0), unlit: true, ..default() }),
        health_fg_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.0, 0.9, 0.0), unlit: true, ..default() }),
        gold_mesh: meshes.add(Cuboid::new(0.7, 0.7, 0.7)),
        gold_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.85, 0.1),
            metallic: 0.95,
            perceptual_roughness: 0.2,
            emissive: LinearRgba::new(0.3, 0.25, 0.0, 1.0),
            ..default()
        }),
        building_mesh: meshes.add(Cuboid::new(6.0, 4.5, 6.0)),
        roof_mesh: meshes.add(Cone { radius: 5.0, height: 3.5 }),
        player_building_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.25, 0.35, 0.6), ..default() }),
        enemy_building_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.6, 0.2, 0.15), ..default() }),
        roof_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.22, 0.1), ..default() }),
        ground_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.18, 0.4, 0.12), perceptual_roughness: 0.95, ..default() }),
    };
    // Ground
    let ground = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(MAP_SIZE as f32 * TILE_SIZE)));
    commands.spawn((
        Mesh3d(ground),
        MeshMaterial3d(proc.ground_mat.clone()),
    ));

    commands.insert_resource(proc);

    // Camera
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 35.0, 35.0).looking_at(Vec3::new(-20.0, 0.0, -20.0), Vec3::Y),
        MainCamera,
        CameraRig::default(),
    ));

    // Light
    commands.spawn((
        DirectionalLight { illuminance: 20000.0, shadows_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.75, 0.3, 0.0)),
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 100.0, ..default() }.build(),
    ));
    commands.insert_resource(AmbientLight { color: Color::srgb(0.5, 0.55, 0.7), brightness: 350.0 });

}

// ===== ASSET LOADING & WORLD SPAWN =====

fn check_assets_and_spawn(
    mut commands: Commands,
    gltf: Res<GltfAssets>,
    proc: Res<ProceduralAssets>,
    asset_server: Res<AssetServer>,
    mut state: ResMut<AssetLoadState>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // Spawn ground immediately (only once)
    if !state.loaded && !state.spawned {
        let ground = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(MAP_SIZE as f32 * TILE_SIZE)));
        commands.spawn((Mesh3d(ground), MeshMaterial3d(proc.ground_mat.clone())));
    }
    if state.spawned { return; }

    // Check all GLTF assets are loaded
    let assets = [&gltf.character, &gltf.enemy, &gltf.tree, &gltf.rock];
    for asset in &assets {
        match asset_server.load_state(asset.id()) {
            LoadState::Loaded => {},
            LoadState::Failed(_) => {
                // If GLTF fails, mark as loaded anyway so game doesn't hang
                info!("Asset failed to load, continuing anyway");
            },
            _ => return, // Still loading
        }
    }

    if state.loaded { return; }
    state.loaded = true;
    state.spawned = true;

    info!("All assets loaded, spawning world");

    let mut rng = rand::thread_rng();

    // Spawn terrain
    for x in -MAP_SIZE/2..MAP_SIZE/2 {
        for z in -MAP_SIZE/2..MAP_SIZE/2 {
            let wx = x as f32 * TILE_SIZE;
            let wz = z as f32 * TILE_SIZE;

            let dp = ((wx + 30.0).powi(2) + (wz + 30.0).powi(2)).sqrt();
            let de = ((wx - 30.0).powi(2) + (wz - 30.0).powi(2)).sqrt();
            if dp < 22.0 || de < 22.0 { continue; }

            if rng.gen::<f32>() < 0.035 {
                commands.spawn((
                    SceneRoot(gltf.tree.clone()),
                    Transform::from_xyz(wx, 0.0, wz)
                        .with_scale(Vec3::splat(0.6 + rng.gen::<f32>() * 0.4))
                        .with_rotation(Quat::from_rotation_y(rng.gen::<f32>() * std::f32::consts::TAU)),
                    TreeMarker,
                ));
            } else if rng.gen::<f32>() < 0.012 {
                commands.spawn((
                    SceneRoot(gltf.rock.clone()),
                    Transform::from_xyz(wx, 0.0, wz)
                        .with_scale(Vec3::splat(0.25 + rng.gen::<f32>() * 0.25))
                        .with_rotation(Quat::from_rotation_y(rng.gen::<f32>() * std::f32::consts::TAU)),
                    RockMarker,
                ));
            } else if rng.gen::<f32>() < 0.005 {
                for i in 0..3 {
                    commands.spawn((
                        Mesh3d(proc.gold_mesh.clone()),
                        MeshMaterial3d(proc.gold_mat.clone()),
                        Transform::from_xyz(wx + rng.gen::<f32>() - 0.5, 0.35 + i as f32 * 0.45, wz + rng.gen::<f32>() - 0.5)
                            .with_rotation(Quat::from_euler(EulerRot::XYZ, rng.gen(), rng.gen(), rng.gen())),
                    ));
                }
            }
        }
    }

    // Player base
    spawn_building(&mut commands, &proc, Vec3::new(-30.0, 0.0, -30.0), true);
    // Enemy base  
    spawn_building(&mut commands, &proc, Vec3::new(30.0, 0.0, 30.0), false);

    // Player units
    for i in 0..5 {
        let a = i as f32 * std::f32::consts::TAU / 5.0;
        spawn_unit(&mut commands, &gltf, UnitType::Worker, 0, Vec3::new(-30.0 + a.cos() * 14.0, 0.0, -30.0 + a.sin() * 14.0));
    }
    spawn_unit(&mut commands, &gltf, UnitType::Soldier, 0, Vec3::new(-20.0, 0.0, -30.0));
    spawn_unit(&mut commands, &gltf, UnitType::Soldier, 0, Vec3::new(-20.0, 0.0, -25.0));
    spawn_unit(&mut commands, &gltf, UnitType::Archer, 0, Vec3::new(-25.0, 0.0, -20.0));
    spawn_unit(&mut commands, &gltf, UnitType::Knight, 0, Vec3::new(-35.0, 0.0, -25.0));
}

fn spawn_building(commands: &mut Commands, proc: &ProceduralAssets, pos: Vec3, player: bool) {
    let mat = if player { proc.player_building_mat.clone() } else { proc.enemy_building_mat.clone() };
    commands.spawn((
        Mesh3d(proc.building_mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_translation(pos + Vec3::Y * 2.25),
    )).with_children(|p| {
        p.spawn((
            Mesh3d(proc.roof_mesh.clone()),
            MeshMaterial3d(proc.roof_mat.clone()),
            Transform::from_xyz(0.0, 4.0, 0.0),
        ));
    });
}

fn spawn_unit(commands: &mut Commands, gltf: &GltfAssets, utype: UnitType, team: u8, pos: Vec3) -> Entity {
    let scene = if team == 0 { gltf.character.clone() } else { gltf.enemy.clone() };
    commands.spawn((
        SceneRoot(scene),
        Transform::from_translation(pos).with_scale(Vec3::splat(utype.scale())),
        utype,
        Unit { team, health: utype.max_health(), path: VecDeque::new(), attack_target: None, attack_cooldown: 0.0 },
    )).id()
}

// ===== CAMERA =====

fn camera_control(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut scroll: EventReader<MouseWheel>,
    mut motion: EventReader<MouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut q: Query<(&mut Transform, &mut CameraRig), With<MainCamera>>,
) {
    let Ok((mut tf, mut rig)) = q.get_single_mut() else { return };
    let dt = time.delta_secs();

    let mut d = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { d.z -= 1.0; }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { d.z += 1.0; }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) { d.x -= 1.0; }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { d.x += 1.0; }

    if d.length() > 0.0 {
        d = d.normalize();
        let fwd = Vec3::new(rig.angle.sin(), 0.0, rig.angle.cos());
        let right = Vec3::new(fwd.z, 0.0, -fwd.x);
        rig.target += (fwd * -d.z + right * d.x) * CAMERA_SPEED * dt;
    }

    for e in scroll.read() { rig.distance = (rig.distance - e.y * 3.0).clamp(12.0, 70.0); }
    if mouse.pressed(MouseButton::Middle) {
        for e in motion.read() {
            rig.angle += e.delta.x * 0.005;
            rig.pitch = (rig.pitch - e.delta.y * 0.005).clamp(0.35, 1.3);
        }
    }

    let ext = MAP_SIZE as f32 * TILE_SIZE * 0.45;
    rig.target.x = rig.target.x.clamp(-ext, ext);
    rig.target.z = rig.target.z.clamp(-ext, ext);

    let off = Vec3::new(rig.angle.sin() * rig.pitch.cos(), rig.pitch.sin(), rig.angle.cos() * rig.pitch.cos()) * rig.distance;
    tf.translation = rig.target + off;
    tf.look_at(rig.target, Vec3::Y);
}

fn mouse_to_world(
    win: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut mw: ResMut<MouseWorld>,
) {
    let Ok(w) = win.get_single() else { return };
    let Ok((c, ct)) = cam.get_single() else { return };
    mw.0 = w.cursor_position().and_then(|p| c.viewport_to_world(ct, p).ok().and_then(|r| {
        let t = -r.origin.y / r.direction.y;
        if t > 0.0 { Some(r.origin + r.direction * t) } else { None }
    }));
}

// ===== SELECTION & COMMANDS =====

fn selection_input(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mw: Res<MouseWorld>,
    keys: Res<ButtonInput<KeyCode>>,
    mut st: ResMut<SelectionState>,
    units: Query<(Entity, &Transform, &Unit)>,
    sel: Query<Entity, With<Selected>>,
) {
    if mouse.just_pressed(MouseButton::Left) {
        st.start = mw.0.map(|p| Vec2::new(p.x, p.z));
        st.dragging = true;
    }
    if mouse.just_released(MouseButton::Left) && st.dragging {
        st.dragging = false;
        if !keys.pressed(KeyCode::ShiftLeft) && !keys.pressed(KeyCode::ShiftRight) {
            for e in &sel { commands.entity(e).remove::<Selected>(); }
        }
        if let Some(w) = mw.0 {
            let mut best: Option<(Entity, f32)> = None;
            for (e, tf, u) in &units {
                if u.team == 0 {
                    let d = tf.translation.xz().distance(w.xz());
                    if d < 2.5 && (best.is_none() || d < best.unwrap().1) { best = Some((e, d)); }
                }
            }
            if let Some((e, _)) = best { commands.entity(e).insert(Selected); }
        }
        st.start = None;
    }
}

fn movement_command(
    mouse: Res<ButtonInput<MouseButton>>,
    mw: Res<MouseWorld>,
    mut sel: Query<&mut Unit, With<Selected>>,
    enemies: Query<(Entity, &Transform, &Unit), Without<Selected>>,
) {
    if !mouse.just_pressed(MouseButton::Right) { return; }
    let Some(tgt) = mw.0 else { return };

    let mut atk = None;
    for (e, tf, u) in &enemies {
        if u.team != 0 && tf.translation.xz().distance(tgt.xz()) < 2.5 { atk = Some(e); break; }
    }

    for mut u in &mut sel {
        if let Some(e) = atk { u.attack_target = Some(e); u.path.clear(); }
        else { u.path.clear(); u.path.push_back(Vec3::new(tgt.x, 0.0, tgt.z)); u.attack_target = None; }
    }
}

// ===== UNIT SYSTEMS =====

fn unit_movement(time: Res<Time>, mut units: Query<(&mut Transform, &mut Unit, &UnitType)>) {
    let dt = time.delta_secs();
    for (mut tf, mut u, ut) in &mut units {
        if let Some(tgt) = u.path.front() {
            let dir = (*tgt - tf.translation).normalize_or_zero();
            let dir = Vec3::new(dir.x, 0.0, dir.z);
            tf.translation += dir * ut.speed() * dt;
            if dir.length() > 0.01 { tf.rotation = tf.rotation.slerp(Quat::from_rotation_y(dir.x.atan2(dir.z)), 8.0 * dt); }
            if tf.translation.xz().distance(tgt.xz()) < 0.5 { u.path.pop_front(); }
        }
    }
}

fn unit_combat(
    mut commands: Commands,
    time: Res<Time>,
    proc: Res<ProceduralAssets>,
    mut units: Query<(Entity, &mut Unit, &UnitType, &Transform)>,
) {
    let dt = time.delta_secs();
    let pos: Vec<_> = units.iter().map(|(e, u, _, t)| (e, t.translation, u.team)).collect();

    for (_, mut u, ut, tf) in &mut units {
        u.attack_cooldown -= dt;
        if u.attack_target.is_none() {
            let r = ut.attack_range() * 1.2;
            for (e, p, tm) in &pos {
                if *tm != u.team && tf.translation.distance(*p) < r { u.attack_target = Some(*e); break; }
            }
        }
        if let Some(te) = u.attack_target {
            if let Some((_, tp, tm)) = pos.iter().find(|(e, _, _)| *e == te) {
                if *tm == u.team { u.attack_target = None; continue; }
                let d = tf.translation.distance(*tp);
                if d <= ut.attack_range() {
                    if u.attack_cooldown <= 0.0 {
                        u.attack_cooldown = 1.0;
                        if *ut == UnitType::Archer {
                            let dir = (*tp - tf.translation).normalize();
                            commands.spawn((
                                Mesh3d(proc.projectile_mesh.clone()),
                                MeshMaterial3d(proc.projectile_mat.clone()),
                                Transform::from_translation(tf.translation + Vec3::Y * 1.5),
                                Projectile { velocity: dir * 22.0 + Vec3::Y * 5.0, damage: ut.attack_damage(), team: u.team, lifetime: 3.0 },
                            ));
                        }
                    }
                } else { u.path.clear(); u.path.push_back(*tp); }
            } else { u.attack_target = None; }
        }
    }

    let mut dmg = Vec::new();
    for (_, u, ut, tf) in &units {
        if *ut != UnitType::Archer && u.attack_cooldown > 0.9 {
            if let Some(te) = u.attack_target {
                if let Some((_, tp, _)) = pos.iter().find(|(e, _, _)| *e == te) {
                    if tf.translation.distance(*tp) <= ut.attack_range() { dmg.push((te, ut.attack_damage())); }
                }
            }
        }
    }
    for (e, d) in dmg { if let Ok((_, mut u, _, _)) = units.get_mut(e) { u.health -= d; } }
}

fn projectile_update(
    mut commands: Commands,
    time: Res<Time>,
    mut projs: Query<(Entity, &mut Transform, &mut Projectile)>,
    mut units: Query<(&Transform, &mut Unit), Without<Projectile>>,
) {
    let dt = time.delta_secs();
    for (e, mut tf, mut p) in &mut projs {
        p.lifetime -= dt;
        p.velocity.y -= 15.0 * dt;
        tf.translation += p.velocity * dt;
        if p.lifetime <= 0.0 || tf.translation.y < 0.0 { commands.entity(e).despawn(); continue; }
        for (utf, mut u) in &mut units {
            if u.team != p.team && tf.translation.distance(utf.translation + Vec3::Y) < 1.5 {
                u.health -= p.damage;
                commands.entity(e).despawn();
                break;
            }
        }
    }
}

fn wave_spawner(
    mut commands: Commands,
    time: Res<Time>,
    gltf: Res<GltfAssets>,
    state: Res<AssetLoadState>,
    mut wave: ResMut<WaveSystem>,
) {
    if !state.spawned { return; }
    wave.timer -= time.delta_secs();
    if wave.timer > 0.0 { return; }
    wave.wave += 1;
    wave.timer = 35.0;

    let mut rng = rand::thread_rng();
    let n = 3 + wave.wave as usize;
    for i in 0..n {
        let a = rng.gen::<f32>() * std::f32::consts::FRAC_PI_2;
        let pos = Vec3::new(30.0 + a.cos() * (i as f32 * 2.5), 0.0, 30.0 + a.sin() * (i as f32 * 2.5));
        let ut = match rng.gen_range(0..10) { 0..=5 => UnitType::Soldier, 6..=8 => UnitType::Archer, _ => UnitType::Knight };
        let e = spawn_unit(&mut commands, &gltf, ut, 1, pos);
        commands.entity(e).insert(Unit {
            team: 1, health: ut.max_health(),
            path: { let mut p = VecDeque::new(); p.push_back(Vec3::new(-30.0, 0.0, -30.0)); p },
            attack_target: None, attack_cooldown: 0.0,
        });
    }
}

// ===== UI =====

fn update_health_bars(
    mut commands: Commands,
    proc: Res<ProceduralAssets>,
    units: Query<(Entity, &Unit, &UnitType, Option<&Children>)>,
    bars: Query<Entity, Or<(With<HealthBarBg>, With<HealthBarFg>)>>,
) {
    for (e, u, ut, ch) in &units {
        let pct = (u.health / ut.max_health()).clamp(0.0, 1.0);
        let has = ch.map_or(false, |c| c.iter().any(|x| bars.get(*x).is_ok()));
        if !has {
            commands.entity(e).with_children(|p| {
                p.spawn((Mesh3d(proc.health_mesh.clone()), MeshMaterial3d(proc.health_bg_mat.clone()), Transform::from_xyz(0.0, 5.0, 0.0).with_scale(Vec3::new(2.0, 1.0, 1.0)), HealthBarBg));
                p.spawn((Mesh3d(proc.health_mesh.clone()), MeshMaterial3d(proc.health_fg_mat.clone()), Transform::from_xyz(0.0, 5.0, 0.02).with_scale(Vec3::new(2.0 * pct, 1.0, 1.0)), HealthBarFg));
            });
        }
    }
}

fn update_selection_rings(
    mut commands: Commands,
    proc: Res<ProceduralAssets>,
    sel: Query<(Entity, Option<&Children>), With<Selected>>,
    not_sel: Query<(Entity, &Children), Without<Selected>>,
    rings: Query<Entity, With<SelectionRing>>,
) {
    for (e, ch) in &sel {
        let has = ch.map_or(false, |c| c.iter().any(|x| rings.get(*x).is_ok()));
        if !has {
            commands.entity(e).with_children(|p| {
                p.spawn((Mesh3d(proc.selection_mesh.clone()), MeshMaterial3d(proc.selection_mat.clone()), Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::new(2.0, 0.4, 2.0)), SelectionRing));
            });
        }
    }
    for (_, ch) in &not_sel {
        for c in ch.iter() { if rings.get(*c).is_ok() { commands.entity(*c).despawn(); } }
    }
}

fn cleanup_dead(mut commands: Commands, units: Query<(Entity, &Unit)>) {
    for (e, u) in &units { if u.health <= 0.0 { commands.entity(e).despawn_recursive(); } }
}
