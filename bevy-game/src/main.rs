//! GRIP ZERO desktop host: Bevy PBR scene driven by the four-wheel vehicle model in `physics.rs`.

#[path = "physics.rs"]
mod physics;

use bevy::prelude::*;
use physics::*;

const ROAD_LENGTH: f32 = 1400.0;
const ROAD_HALF_WIDTH: f32 = 6.0;
// The GLB's nose points along local +Z; rotate it onto the vehicle's
// forward axis (+X at heading 0) so the cockpit faces down the road.
const CAR_MODEL_YAW: f32 = std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    WetAsphalt,
    BlackIce,
    PackedSnow,
    DryAsphalt,
}

impl Zone {
    fn at(x: f32) -> Zone {
        match x {
            x if x < 250.0 => Zone::WetAsphalt,
            x if x < 600.0 => Zone::BlackIce,
            x if x < 900.0 => Zone::PackedSnow,
            x if (1100.0..1200.0).contains(&x) => Zone::BlackIce,
            _ => Zone::DryAsphalt,
        }
    }

    fn surface(self) -> Surface {
        match self {
            Zone::WetAsphalt => Surface { mu: 0.78, name: "WET ASPHALT" },
            Zone::BlackIce => Surface { mu: 0.12, name: "BLACK ICE" },
            Zone::PackedSnow => Surface { mu: 0.30, name: "PACKED SNOW" },
            Zone::DryAsphalt => Surface { mu: 1.0, name: "DRY ASPHALT" },
        }
    }
}

fn surface_at(x: f32, _y: f32) -> Surface {
    Zone::at(x).surface()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Running,
    Cleared(u8),
    Crashed,
}

#[derive(Resource)]
struct Game {
    vehicle: Vehicle,
    spec_index: usize,
    outcome: Outcome,
    elapsed: f32,
    rail_touches: u32,
    peak_slip_deg: f32,
    cones: Vec<(f32, f32)>,
    hit_cones: Vec<bool>,
    chase_cam: bool,
}

fn specs() -> [VehicleSpec; 3] {
    [VehicleSpec::sports_rwd(), VehicleSpec::suv_awd(), VehicleSpec::delivery_fwd()]
}

impl Game {
    fn new(spec_index: usize) -> Self {
        let cones = vec![(180.0, 2.0), (320.0, -2.5), (430.0, 1.0), (700.0, -1.5), (820.0, 2.5), (1000.0, 0.0), (1250.0, -2.0)];
        Self {
            vehicle: Vehicle::new(specs()[spec_index].clone(), 0.0, 0.0, 0.0, 18.0),
            spec_index,
            outcome: Outcome::Running,
            elapsed: 0.0,
            rail_touches: 0,
            peak_slip_deg: 0.0,
            hit_cones: vec![false; cones.len()],
            cones,
            chase_cam: false,
        }
    }
}

#[derive(Component)]
struct CarRoot;
#[derive(Component)]
struct CarTilt;
#[derive(Component)]
struct ConeVisual(usize);
#[derive(Component)]
struct HudText;
#[derive(Component)]
struct BannerText;
#[derive(Component)]
struct MainCamera;
#[derive(Component)]
struct CarBody;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "GRIP ZERO - Bevy PBR".into(),
                resolution: (1280, 800).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.55, 0.65, 0.78)))
        .insert_resource(GlobalAmbientLight { color: Color::srgb(0.75, 0.82, 0.95), brightness: 420.0, ..default() })
        .insert_resource(Game::new(0))
        .add_systems(Startup, setup)
        .add_systems(Update, (input_and_physics, sync_car, chase_camera, sync_car_visibility, update_hud, restart_keys).chain())
        .run();
}

fn tiled(images: &AssetServer, path: &'static str, srgb: bool) -> Handle<Image> {
    use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
    images.load_builder().with_settings(move |s: &mut ImageLoaderSettings| {
        s.is_srgb = srgb;
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            address_mode_w: ImageAddressMode::Repeat,
            ..default()
        });
    }).load(path)
}

fn pbr(
    assets: &AssetServer,
    name: &'static str,
    tile_u: f32,
    tile_v: f32,
    roughness: f32,
) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(tiled(assets, leak(format!("textures/{name}_diff.jpg")), true)),
        normal_map_texture: Some(tiled(assets, leak(format!("textures/{name}_nor_gl.jpg")), false)),
        perceptual_roughness: roughness,
        metallic: 0.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(tile_u, tile_v)),
        ..default()
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn world(x: f32, y: f32) -> Vec3 {
    Vec3::new(x, 0.0, -y)
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    game: Res<Game>,
) {
    // Road sections (each a textured quad lying along +X).
    let sections = [
        (0.0, 250.0, "asphalt_01", 0.55),
        (250.0, 600.0, "asphalt_snow", 0.07),
        (600.0, 900.0, "snow_02", 0.85),
        (900.0, 1100.0, "asphalt_01", 0.9),
        (1100.0, 1200.0, "asphalt_snow", 0.07),
        (1200.0, ROAD_LENGTH + 100.0, "asphalt_01", 0.9),
    ];
    for (start, end, tex, rough) in sections {
        let len = end - start;
        let mesh = Plane3d::default().mesh().size(len, ROAD_HALF_WIDTH * 2.0).build();
        let mat = pbr(&assets, tex, len / 6.0, 2.0, rough);
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(mat)),
            Transform::from_xyz((start + end) * 0.5, 0.0, 0.0),
        ));
    }

    // Snow field on both sides.
    let field = Plane3d::default().mesh().size(ROAD_LENGTH + 600.0, 400.0).build();
    commands.spawn((
        Mesh3d(meshes.add(field)),
        MeshMaterial3d(materials.add(pbr(&assets, "snow_02", 260.0, 80.0, 0.95))),
        Transform::from_xyz(ROAD_LENGTH * 0.5, -0.05, 0.0),
    ));

    // Guardrails + lamp posts.
    let rail_mesh = meshes.add(Cuboid::new(ROAD_LENGTH + 100.0, 0.45, 0.12));
    let rail_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.74, 0.78),
        metallic: 0.9,
        perceptual_roughness: 0.32,
        ..default()
    });
    for side in [-1.0, 1.0] {
        commands.spawn((
            Mesh3d(rail_mesh.clone()),
            MeshMaterial3d(rail_mat.clone()),
            Transform::from_xyz(ROAD_LENGTH * 0.5, 0.7, side * (ROAD_HALF_WIDTH + 0.15)),
        ));
    }
    let post_mesh = meshes.add(Cuboid::new(0.14, 1.1, 0.14));
    let lamp_mesh = meshes.add(Cuboid::new(0.5, 0.18, 0.5));
    let lamp_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(9.0, 8.0, 5.5),
        ..default()
    });
    let mut x = 0.0;
    while x < ROAD_LENGTH + 80.0 {
        for side in [-1.0, 1.0] {
            commands.spawn((
                Mesh3d(post_mesh.clone()),
                MeshMaterial3d(rail_mat.clone()),
                Transform::from_xyz(x, 0.55, side * (ROAD_HALF_WIDTH + 0.15)),
            ));
        }
        commands.spawn((
            Mesh3d(lamp_mesh.clone()),
            MeshMaterial3d(lamp_mat.clone()),
            Transform::from_xyz(x, 6.5, ROAD_HALF_WIDTH + 0.6),
        ));
        x += 24.0;
    }

    // Traffic cones.
    let cone_mesh = meshes.add(Cone { radius: 0.35, height: 0.9 }.mesh().resolution(24));
    let cone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.32, 0.05),
        perceptual_roughness: 0.5,
        emissive: LinearRgba::rgb(0.8, 0.15, 0.0),
        ..default()
    });
    for (i, (cx, cy)) in game.cones.iter().enumerate() {
        let p = world(*cx, *cy);
        commands.spawn((
            Mesh3d(cone_mesh.clone()),
            MeshMaterial3d(cone_mat.clone()),
            Transform::from_xyz(p.x, 0.45, p.z),
            ConeVisual(i),
        ));
    }

    // Finish gate.
    let gate_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 1.0, 0.5),
        emissive: LinearRgba::rgb(0.0, 4.0, 1.8),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.4, 0.4, ROAD_HALF_WIDTH * 2.0 + 1.0))),
        MeshMaterial3d(gate_mat),
        Transform::from_xyz(ROAD_LENGTH, 5.5, 0.0),
    ));

    // Car.
    commands
        .spawn((CarRoot, Transform::default(), Visibility::default()))
        .with_children(|parent| {
            parent
                .spawn((CarTilt, Transform::default(), Visibility::default()))
                .with_children(|tilt| {
                    tilt.spawn((
                        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/car_concept.glb"))),
                        Transform::from_rotation(Quat::from_rotation_y(CAR_MODEL_YAW)),
                        CarBody,
                    ));
                });
        });

    // Sun, camera, fog.
    commands.spawn((
        DirectionalLight { illuminance: 14_000.0, shadow_maps_enabled: true, color: Color::srgb(1.0, 0.95, 0.85), ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.6, 0.0)),
    ));
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-10.0, 4.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            color: Color::srgb(0.62, 0.70, 0.80),
            falloff: FogFalloff::Exponential { density: 0.006 },
            ..default()
        },
        MainCamera,
    ));

    // HUD.
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(22.0), ..default() },
        TextColor(Color::WHITE),
        Node { position_type: PositionType::Absolute, left: Val::Px(16.0), top: Val::Px(12.0), ..default() },
        HudText,
    ));
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(56.0), ..default() },
        TextColor(Color::srgb(1.0, 0.9, 0.3)),
        Node { position_type: PositionType::Absolute, left: Val::Percent(32.0), top: Val::Percent(36.0), ..default() },
        BannerText,
    ));
}

fn input_and_physics(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut game: ResMut<Game>) {
    if game.outcome != Outcome::Running {
        return;
    }
    let dt = time.delta_secs().min(0.05);

    let axis = |neg: &[KeyCode], pos: &[KeyCode]| {
        (pos.iter().any(|k| keys.pressed(*k)) as i32 - neg.iter().any(|k| keys.pressed(*k)) as i32) as f32
    };
    let steer = axis(&[KeyCode::KeyA, KeyCode::ArrowLeft], &[KeyCode::KeyD, KeyCode::ArrowRight]);
    let throttle = keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) as i32 as f32;
    let brake = keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) as i32 as f32;
    let controls = Controls { steer: -steer, throttle, brake, handbrake: keys.pressed(KeyCode::Space) };

    if keys.just_pressed(KeyCode::KeyE) {
        game.vehicle.shift_up();
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        game.vehicle.shift_down();
    }
    if keys.just_pressed(KeyCode::KeyM) {
        game.vehicle.toggle_mode();
    }
    if keys.just_pressed(KeyCode::KeyN) {
        game.vehicle.cycle_selector();
    }
    if keys.just_pressed(KeyCode::KeyV) {
        game.vehicle.selector = if game.vehicle.selector == Selector::Reverse { Selector::Drive } else { Selector::Reverse };
    }
    if keys.just_pressed(KeyCode::KeyC) {
        game.chase_cam = !game.chase_cam;
    }

    game.vehicle.step(controls, &surface_at, dt);
    game.elapsed += dt;
    let slip = game.vehicle.body_slip_deg().abs();
    game.peak_slip_deg = game.peak_slip_deg.max(slip);

    // Guardrails.
    let half_w = 0.95;
    let limit = ROAD_HALF_WIDTH - half_w;
    if game.vehicle.y.abs() > limit {
        let side = game.vehicle.y.signum();
        let hard = game.vehicle.vy.abs() > 4.5 || game.vehicle.speed() > 38.0 && game.vehicle.heading.sin().abs() > 0.35;
        if hard {
            game.outcome = Outcome::Crashed;
            return;
        }
        game.vehicle.y = side * limit;
        game.vehicle.vy *= -0.2;
        game.vehicle.vx *= 0.93;
        game.vehicle.yaw_rate *= 0.5;
        game.rail_touches += 1;
    }

    // Cones.
    let (vx, vy) = (game.vehicle.x, game.vehicle.y);
    for i in 0..game.cones.len() {
        let (cx, cy) = game.cones[i];
        if !game.hit_cones[i] && (cx - vx).hypot(cy - vy) < 1.5 {
            game.hit_cones[i] = true;
            game.outcome = Outcome::Crashed;
        }
    }

    if game.vehicle.x >= ROAD_LENGTH {
        let stars = if game.rail_touches == 0 && game.elapsed < 80.0 {
            3
        } else if game.rail_touches <= 2 {
            2
        } else {
            1
        };
        game.outcome = Outcome::Cleared(stars);
    }
}

fn sync_car(
    game: Res<Game>,
    mut roots: Query<&mut Transform, (With<CarRoot>, Without<CarTilt>)>,
    mut tilts: Query<&mut Transform, (With<CarTilt>, Without<CarRoot>)>,
) {
    let v = &game.vehicle;
    for mut t in &mut roots {
        t.translation = world(v.x, v.y) + Vec3::Y * 0.02;
        t.rotation = Quat::from_rotation_y(v.heading);
    }
    for mut t in &mut tilts {
        t.rotation = Quat::from_rotation_x(v.roll) * Quat::from_rotation_z(-v.pitch);
    }
}

fn chase_camera(
    game: Res<Game>,
    mut cams: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    time: Res<Time>,
) {
    let v = &game.vehicle;
    let Ok((mut cam, mut projection)) = cams.single_mut() else { return };
    if let Projection::Perspective(perspective) = &mut *projection {
        // A slightly wider first-person lens keeps the wheel, instruments and
        // dashboard in frame without losing the road ahead.
        perspective.fov = if game.chase_cam { 45.0_f32.to_radians() } else { 58.0_f32.to_radians() };
    }
    let car = world(v.x, v.y);
    let fwd = Vec3::new(v.heading.cos(), 0.0, -v.heading.sin());
    let (pos, look) = if game.chase_cam {
        // Camera follows the travel direction smoothly so slides remain readable.
        (car - fwd * 9.0 + Vec3::Y * 3.4, car + fwd * 6.0 + Vec3::Y * 0.8)
    } else {
        // Driver eye point, just behind the GLB steering wheel (wheel centre
        // is ~0.93 m ahead of the car centre; dashboard top is ~0.85 m high).
        // Pitching gently down frames the instruments, wheel and dashboard
        // along the bottom while keeping the road and horizon clear above.
        (car + fwd * 0.18 + Vec3::Y * 1.04, car + fwd * 14.0 - Vec3::Y * 0.55)
    };
    if game.chase_cam {
        let k = (time.delta_secs() * 8.0).min(1.0);
        cam.translation = cam.translation.lerp(pos, k);
    } else {
        // First person: rigidly attached to the driver's eye point, no smoothing lag.
        cam.translation = pos;
    }
    cam.look_at(look, Vec3::Y);
}

fn is_cockpit_part(name: &str) -> bool {
    // BodyUnderside is the GLB scene root and ancestor of every interior
    // node, so it must stay visible for its descendants to render. The
    // whitelist keeps the dashboard, instrument cluster, steering assembly,
    // console/floor, pedals, door cards and bonnet, while hiding the roof,
    // pillars, glass, seats and exterior panels that would block the road.
    name == "BodyUnderside"
        || name.starts_with("InteriorDash")
        || name.starts_with("InteriorSteering")
        || name.starts_with("InteriorPedal")
        || name.starts_with("InteriorDoor")
        || matches!(name, "InteriorMid" | "InteriorFloor" | "InteriorFloormats")
        || matches!(
            name,
            "BodyHood" | "BodyHoodInterior01" | "BodyHoodInterior02" | "BodyHoodTopgrill"
        )
}

fn sync_car_visibility(
    game: Res<Game>,
    roots: Query<Entity, With<CarBody>>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut visibilities: Query<&mut Visibility>,
) {
    let mut stack: Vec<(Entity, bool)> = roots.iter().map(|entity| (entity, true)).collect();
    let mut parts = Vec::new();
    while let Some((entity, is_root)) = stack.pop() {
        let name = names.get(entity).map(|name| name.as_str().to_owned()).unwrap_or_default();
        parts.push((entity, is_root, name));
        if let Ok(entity_children) = children.get(entity) {
            stack.extend(entity_children.iter().map(|child| (child, false)));
        }
    }

    for (entity, is_root, name) in parts {
        if let Ok(mut visibility) = visibilities.get_mut(entity) {
            *visibility = if game.chase_cam || is_root || is_cockpit_part(&name) {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

fn update_hud(
    game: Res<Game>,
    mut hud: Query<&mut Text, (With<HudText>, Without<BannerText>)>,
    mut banner: Query<&mut Text, (With<BannerText>, Without<HudText>)>,
) {
    let v = &game.vehicle;
    let zone = Zone::at(v.x).surface();
    let gear = match v.selector {
        Selector::Park => "P".to_string(),
        Selector::Neutral => "N".to_string(),
        Selector::Reverse => "R".to_string(),
        Selector::Drive => format!("D{}", v.gear),
    };
    let w = &v.wheels;
    let bar = |u: f32| "#".repeat((u * 8.0).round().clamp(0.0, 10.0) as usize);
    if let Ok(mut t) = hud.single_mut() {
        **t = format!(
            "{}\n{:>3.0} km/h   {}  [{}]   {:>4.0} rpm\nSURFACE {} (mu {:.2})   SLIP {:>4.1} deg\nGRIP  FL {:<10} FR {:<10}\n      RL {:<10} RR {:<10}\nLEFT {:>5.0} m   TIME {:>5.1}s   RAIL {}\n\nW/S gas/brake  A/D steer  Space handbrake\nM auto/manual  Q/E shift  N neutral  V reverse  C chase view  R restart  1/2/3 car",
            v.spec.name,
            v.speed_kmh(),
            gear,
            match v.mode { GearMode::Auto => "AUTO", GearMode::Manual => "MANUAL" },
            v.rpm,
            zone.name,
            zone.mu,
            v.body_slip_deg(),
            bar(w[FL].usage),
            bar(w[FR].usage),
            bar(w[RL].usage),
            bar(w[RR].usage),
            (ROAD_LENGTH - v.x).max(0.0),
            game.elapsed,
            game.rail_touches,
        );
    }
    if let Ok(mut b) = banner.single_mut() {
        **b = match game.outcome {
            Outcome::Running => String::new(),
            Outcome::Crashed => "ACCIDENT!  press R".to_string(),
            Outcome::Cleared(s) => format!("CLEAR  {}  press R", "*".repeat(s as usize)),
        };
    }
}

fn restart_keys(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game>) {
    let pick = if keys.just_pressed(KeyCode::Digit1) {
        Some(0)
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(1)
    } else if keys.just_pressed(KeyCode::Digit3) {
        Some(2)
    } else if keys.just_pressed(KeyCode::KeyR) {
        Some(game.spec_index)
    } else {
        None
    };
    if let Some(i) = pick {
        *game = Game::new(i);
    }
}
