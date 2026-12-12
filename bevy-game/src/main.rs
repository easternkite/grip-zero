//! GRIP ZERO desktop host: Bevy PBR scene driven by the four-wheel vehicle model in `physics.rs`.

#[path = "physics.rs"]
mod physics;

use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, ShadowFilteringMethod,
    Skybox,
};
use bevy::input::touch::Touches;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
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
        .insert_resource(GlobalAmbientLight { color: Color::srgb(0.75, 0.82, 0.95), brightness: 220.0, ..default() })
        .insert_resource(DirectionalLightShadowMap {
            size: if cfg!(target_arch = "wasm32") { 2048 } else { 4096 },
        })
        .insert_resource(Game::new(0))
        .insert_resource(TouchState::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (style_car_materials, touch_input, input_and_physics, sync_car, chase_camera, sync_car_visibility, layout_touch_ui, update_hud, restart_keys).chain())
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
        metallic_roughness_texture: Some(tiled(
            assets,
            leak(format!("textures/{name}_rough.jpg")),
            false,
        )),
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
        emissive: LinearRgba::rgb(5_000.0, 4_400.0, 3_000.0),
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
        emissive: LinearRgba::rgb(60.0, 11.0, 0.0),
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
        emissive: LinearRgba::rgb(0.0, 4_000.0, 1_800.0),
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

    // Sun aligned with the HDRI sun, plus an HDRI skybox / image-based
    // lighting pair. The cubemaps are prefiltered offline (see
    // assets/CREDITS.md) so the same path works on WebGL2, where runtime
    // environment-map generation and the physical atmosphere need compute
    // shaders that are unavailable.
    let sun_dir = Vec3::new(0.5283, 0.7420, 0.4128).normalize();
    commands.spawn((
        DirectionalLight {
            illuminance: 18_000.0,
            shadow_maps_enabled: true,
            color: Color::srgb(1.0, 0.96, 0.88),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: if cfg!(target_arch = "wasm32") { 1 } else { 4 },
            minimum_distance: 0.5,
            maximum_distance: 90.0,
            first_cascade_far_bound: 18.0,
            overlap_proportion: 0.2,
        }
        .build(),
        Transform::from_translation(sun_dir * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let sky_diffuse = assets.load("environment_maps/sky_diffuse_rgb9e5.ktx2");
    let sky_specular = assets.load("environment_maps/sky_specular_rgb9e5.ktx2");
    let mut camera = commands.spawn((
        Camera3d::default(),
        Hdr,
        Exposure { ev100: 12.0 },
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.08,
            low_frequency_boost: 0.1,
            prefilter: BloomPrefilter { threshold: 1.0, threshold_softness: 0.3 },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        Msaa::Off,
        ShadowFilteringMethod::Gaussian,
        Skybox {
            image: Some(sky_specular.clone()),
            brightness: 3_000.0,
            ..default()
        },
        EnvironmentMapLight {
            diffuse_map: sky_diffuse,
            specular_map: sky_specular,
            intensity: 1_200.0,
            ..default()
        },
        Transform::from_xyz(-10.0, 4.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            // Bevy applies exposure inside the PBR shader before fog, so
            // the fog colour is in exposed radiance units matching the
            // HDRI horizon, not cd/m^2.
            color: Color::linear_rgb(0.18, 0.23, 0.32),
            falloff: FogFalloff::Exponential { density: 0.0012 },
            ..default()
        },
        MainCamera,
    ));
    // TAA needs storage textures / motion-vector support that WebGL2 lacks;
    // the web build uses SMAA instead.
    #[cfg(target_arch = "wasm32")]
    camera.insert(bevy::anti_alias::smaa::Smaa::default());
    #[cfg(not(target_arch = "wasm32"))]
    camera.insert(bevy::anti_alias::taa::TemporalAntiAliasing::default());

    // HUD bar + mobile touch controls overlay.
    spawn_touch_ui(&mut commands, &assets);
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(56.0), ..default() },
        TextColor(Color::srgb(1.0, 0.9, 0.3)),
        Node { position_type: PositionType::Absolute, left: Val::Percent(32.0), top: Val::Percent(36.0), ..default() },
        GlobalZIndex(20),
        BannerText,
    ));
}

/// Restyle the GLB's shared materials once the scene has loaded: black
/// clearcoat paint (Grandeur-like gloss), dark tinted glass and leather-like
/// interior roughness. StandardMaterial does not retain GLB material names,
/// so materials are matched by their distinctive base colours / emissives.
fn style_car_materials(
    mut done: Local<bool>,
    roots: Query<Entity, With<CarBody>>,
    children: Query<&Children>,
    mesh_materials: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if *done {
        return;
    }
    let mut handles: Vec<Handle<StandardMaterial>> = Vec::new();
    for root in &roots {
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Ok(material) = mesh_materials.get(entity) {
                if !handles.contains(&material.0) {
                    handles.push(material.0.clone());
                }
            }
            if let Ok(kids) = children.get(entity) {
                stack.extend(kids.iter());
            }
        }
    }
    if handles.is_empty() {
        return; // GLB scene not loaded yet.
    }
    for handle in handles {
        let Some(mut material) = materials.get_mut(&handle) else { continue };
        let base = material.base_color.to_linear();
        let emissive = material.emissive;
        let grey = (base.red - base.green).abs() < 0.01 && (base.green - base.blue).abs() < 0.01;
        if base.red > 0.60 && base.green < 0.02 && base.blue < 0.02
            && (0.23..0.27).contains(&material.perceptual_roughness)
            && emissive.red + emissive.green + emissive.blue < 0.1
        {
            // Paint 1 Carmine -> black clearcoat paint.
            material.base_color = Color::srgb(0.012, 0.014, 0.018);
            material.metallic = 0.0;
            material.perceptual_roughness = 0.45;
            material.clearcoat = 1.0;
            material.clearcoat_perceptual_roughness = 0.25;
            // Drop the GLB flake normal map: at this scale it reads as
            // checkerboard sparkle rather than metallic flake.
            material.normal_map_texture = None;
            material.occlusion_texture = None;
        } else if grey && (0.03..0.045).contains(&base.red)
            && (0.27..0.33).contains(&material.perceptual_roughness)
        {
            // Paint 2 Carmine -> slightly lighter black trim paint.
            material.base_color = Color::srgb(0.030, 0.032, 0.038);
            material.metallic = 0.0;
            material.perceptual_roughness = 0.30;
            material.clearcoat = 0.8;
            material.clearcoat_perceptual_roughness = 0.25;
            material.normal_map_texture = None;
            material.occlusion_texture = None;
        } else if grey && base.red > 0.95 && material.perceptual_roughness < 0.05
            && material.metallic < 0.05
        {
            // Glass (opaque white in the GLB) -> dark tinted glossy glass.
            material.base_color = Color::srgb(0.020, 0.030, 0.040);
            material.metallic = 0.0;
            material.perceptual_roughness = 0.05;
            material.clearcoat = 1.0;
            material.clearcoat_perceptual_roughness = 0.03;
            material.emissive = LinearRgba::BLACK;
        } else if emissive.red > 0.9 && (0.2..0.35).contains(&emissive.green) && emissive.blue < 0.05 {
            // Dashboard / instrument cluster: charcoal, leather roughness,
            // brighter emissive so the instruments read under ACES.
            material.base_color = Color::srgb(0.100, 0.105, 0.120);
            material.perceptual_roughness = 0.55;
            material.emissive = LinearRgba::rgb(2_500.0, 650.0, 0.0);
        } else if (0.18..0.25).contains(&base.red) && base.green < 0.02 && base.blue < 0.02 {
            // Interior 3 Carmine -> deep burgundy leather accent.
            material.base_color = Color::srgb(0.320, 0.050, 0.070);
            material.perceptual_roughness = 0.60;
        } else if grey && (0.002..0.006).contains(&base.red)
            && (0.35..0.45).contains(&material.perceptual_roughness)
        {
            // Interior 1/2 and panel sides -> charcoal plastic/leather.
            material.base_color = Color::srgb(0.090, 0.095, 0.110);
            material.perceptual_roughness = 0.65;
        } else if grey && (0.04..0.065).contains(&base.red) {
            // Mechanical metal.
            material.metallic = 0.85;
            material.perceptual_roughness = 0.45;
        }
    }
    *done = true;
}

fn input_and_physics(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    touch: Res<TouchState>,
    mut game: ResMut<Game>,
) {
    if keys.just_pressed(KeyCode::KeyC) {
        game.chase_cam = !game.chase_cam;
    }
    if game.outcome != Outcome::Running || touch.paused {
        return;
    }
    let dt = time.delta_secs().min(0.05);

    let axis = |neg: &[KeyCode], pos: &[KeyCode]| {
        (pos.iter().any(|k| keys.pressed(*k)) as i32 - neg.iter().any(|k| keys.pressed(*k)) as i32) as f32
    };
    // Screen convention: +1 = steer right. Keyboard takes precedence while
    // held; otherwise the analog touch wheel value is used. Physics steer
    // is +1 = left, hence the negation (same as the original keyboard path).
    let kb_steer = axis(&[KeyCode::KeyA, KeyCode::ArrowLeft], &[KeyCode::KeyD, KeyCode::ArrowRight]);
    let steer_screen = if kb_steer != 0.0 { kb_steer } else { touch.steer };
    let kb_throttle = keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) as i32 as f32;
    let kb_brake = keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) as i32 as f32;
    let controls = Controls {
        steer: -steer_screen,
        throttle: kb_throttle.max(touch.throttle),
        brake: kb_brake.max(touch.brake),
        handbrake: keys.pressed(KeyCode::Space) || touch.handbrake,
    };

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
    touch: Res<TouchState>,
    mut parts: Query<(&HudPart, &mut Text)>,
    mut banner: Query<&mut Text, (With<BannerText>, Without<HudPart>)>,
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
    for (part, mut text) in &mut parts {
        **text = match part {
            HudPart::Speed => format!("{:.0}", v.speed_kmh()),
            HudPart::Gear => gear.clone(),
            HudPart::Rpm => format!("{:.0}", v.rpm),
            HudPart::Info => format!(
                "{} | {} mu {:.2} | SLIP {:+.1} | GRIP {:02.0} {:02.0} {:02.0} {:02.0} | {:.0} m | {:.1} s | RAIL {}",
                v.spec.name,
                zone.name,
                zone.mu,
                v.body_slip_deg(),
                w[FL].usage * 100.0,
                w[FR].usage * 100.0,
                w[RL].usage * 100.0,
                w[RR].usage * 100.0,
                (ROAD_LENGTH - v.x).max(0.0),
                game.elapsed,
                game.rail_touches,
            ),
            HudPart::Help => continue,
        };
    }
    if let Ok(mut b) = banner.single_mut() {
        **b = if touch.paused && game.outcome == Outcome::Running {
            "PAUSED".to_string()
        } else {
            match game.outcome {
                Outcome::Running => String::new(),
                Outcome::Crashed => "ACCIDENT!  press R".to_string(),
                Outcome::Cleared(s) => format!("CLEAR  {}  press R", "*".repeat(s as usize)),
            }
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

// ---------------------------------------------------------------------------
// Mobile touch controls overlay.
//
// Layout and assets follow the approved design: realistic virtual steering
// wheel (bottom-left), machined-aluminum accelerator/brake pedals with
// analog fill bars and an amber-grip handbrake lever (bottom-right),
// dark-glass gear paddles on the screen edges (manual mode only),
// top-center glass HUD bar, and round glass icon buttons in the top
// corners. Icon-only controls, no text labels on the controls themselves.
// Assets in assets/ui/ are self-made vector art rendered to PNG.
//
// Input model: multi-touch tracked per control zone (steering + throttle +
// brake can be held simultaneously), feeding the same analog `Controls`
// struct as the keyboard. Mouse drag is supported as a fallback so the
// overlay can be exercised on desktop/web. The overlay shows by default on
// web builds and after the first touch elsewhere; keyboard driving always
// works alongside it.
// ---------------------------------------------------------------------------

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum ControlKind {
    Wheel,
    Gas,
    Brake,
    Handbrake,
    PaddleMinus,
    PaddlePlus,
    Pause,
    Restart,
    Camera,
    HudBar,
}

#[derive(Component)]
struct ControlNode(ControlKind);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum FillKind {
    Gas,
    Brake,
    Slip,
    SlipTrack,
}

#[derive(Component)]
struct FillBar(FillKind);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudPart {
    Speed,
    Gear,
    Rpm,
    Info,
    Help,
}

#[derive(Component)]
struct TouchRoot;

/// Control rectangles in logical window pixels, recomputed on resize so the
/// rendered nodes and the touch zones always agree.
#[derive(Clone, Copy)]
struct Layout {
    scale: f32,
    wheel: Rect,
    gas: Rect,
    brake: Rect,
    handbrake: Rect,
    paddle_minus: Rect,
    paddle_plus: Rect,
    pause: Rect,
    restart: Rect,
    camera: Rect,
    hud: Rect,
}

impl Default for Layout {
    fn default() -> Self {
        Self::compute(1280.0, 800.0)
    }
}

impl Layout {
    /// Reference layout is authored at 1280x800 (landscape). Controls anchor
    /// to their nearest screen edges so wider/taller windows keep thumbs in
    /// the corners and the road view clear in the middle.
    fn compute(w: f32, h: f32) -> Self {
        let s = (h / 800.0).min(w / 1280.0).clamp(0.45, 1.8);
        let place = |rx: f32, ry: f32, rw: f32, rh: f32, right: bool, bottom: bool| {
            let (ww, hh) = (rw * s, rh * s);
            let x = if right { w - (1280.0 - (rx + rw)) * s - ww } else { rx * s };
            let y = if bottom { h - (800.0 - (ry + rh)) * s - hh } else { ry * s };
            Rect::new(x, y, x + ww, y + hh)
        };
        let hud_w = 430.0 * s;
        Self {
            scale: s,
            wheel: place(39.0, 416.0, 352.0, 352.0, false, true),
            gas: place(1062.0, 450.0, 176.0, 322.0, true, true),
            brake: place(872.0, 551.0, 176.0, 221.0, true, true),
            handbrake: place(852.0, 408.0, 220.0, 140.0, true, true),
            paddle_minus: place(16.0, 285.0, 86.0, 142.0, false, false),
            paddle_plus: place(1178.0, 285.0, 86.0, 142.0, true, false),
            pause: place(22.0, 21.0, 68.0, 68.0, false, false),
            restart: place(1110.0, 21.0, 68.0, 68.0, true, false),
            camera: place(1190.0, 21.0, 68.0, 68.0, true, false),
            hud: Rect::new((w - hud_w) * 0.5, 18.0 * s, (w + hud_w) * 0.5, 90.0 * s),
        }
    }

    fn rect(&self, kind: ControlKind) -> Rect {
        match kind {
            ControlKind::Wheel => self.wheel,
            ControlKind::Gas => self.gas,
            ControlKind::Brake => self.brake,
            ControlKind::Handbrake => self.handbrake,
            ControlKind::PaddleMinus => self.paddle_minus,
            ControlKind::PaddlePlus => self.paddle_plus,
            ControlKind::Pause => self.pause,
            ControlKind::Restart => self.restart,
            ControlKind::Camera => self.camera,
            ControlKind::HudBar => self.hud,
        }
    }
}

const MOUSE_POINTER: u64 = u64::MAX;
/// Wheel drag angle that maps to full lock.
const STEER_FULL_LOCK_RAD: f32 = 1.75; // ~100 degrees
/// Visual wheel rotation at full lock.
const WHEEL_VISUAL_DEG: f32 = 115.0;

#[derive(Resource)]
struct TouchState {
    visible: bool,
    paused: bool,
    /// Analog steering, screen convention: -1 left .. +1 right.
    steer: f32,
    throttle: f32,
    brake: f32,
    handbrake: bool,
    pointers: HashMap<u64, ControlKind>,
    grab_angle: f32,
    grab_steer: f32,
    layout: Layout,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            // Web builds show the overlay immediately (mobile browsers are
            // the primary touch target); desktop reveals it on first touch.
            visible: cfg!(target_arch = "wasm32"),
            paused: false,
            steer: 0.0,
            throttle: 0.0,
            brake: 0.0,
            handbrake: false,
            pointers: HashMap::new(),
            grab_angle: 0.0,
            grab_steer: 0.0,
            layout: Layout::default(),
        }
    }
}

fn abs_node(rect: Rect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(rect.min.x),
        top: Val::Px(rect.min.y),
        width: Val::Px(rect.width()),
        height: Val::Px(rect.height()),
        ..default()
    }
}

fn rounded_node(rect: Rect, radius: f32) -> Node {
    Node {
        border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(radius))),
        ..abs_node(rect)
    }
}

fn spawn_touch_ui(commands: &mut Commands, assets: &AssetServer) {
    let img = |name: &str| ImageNode::new(assets.load(format!("ui/{name}.png")));
    let layout = Layout::default();
    let accent = Color::srgb(0.22, 0.74, 0.97);
    let unit = Color::srgb(0.62, 0.71, 0.78);

    // Top-center glass HUD bar (always visible) with speed / gear / rpm and
    // a slip bar, plus a compact surface/grip info chip underneath.
    commands.spawn((
        abs_node(layout.hud),
        img("hud_bar"),
        ControlNode(ControlKind::HudBar),
        GlobalZIndex(10),
    ));
    let hud_text = |commands: &mut Commands, part: HudPart, justify: Justify, color: Color, unit_label: Option<&str>| {
        let mut entity = commands.spawn((
            Text::new(""),
            TextFont { font_size: bevy::text::FontSize::Px(34.0), ..default() },
            TextColor(color),
            TextLayout { justify, ..default() },
            abs_node(layout.hud),
            GlobalZIndex(11),
            part,
        ));
        if let Some(label) = unit_label {
            entity.with_children(|parent| {
                parent.spawn((
                    TextSpan::new(label),
                    TextFont { font_size: bevy::text::FontSize::Px(19.0), ..default() },
                    TextColor(unit),
                ));
            });
        }
    };
    hud_text(commands, HudPart::Speed, Justify::Left, Color::WHITE, Some(" km/h"));
    hud_text(commands, HudPart::Gear, Justify::Center, accent, None);
    hud_text(commands, HudPart::Rpm, Justify::Right, Color::WHITE, Some(" rpm"));
    commands.spawn((
        rounded_node(layout.hud, 6.0),
        BackgroundColor(Color::srgba(0.12, 0.20, 0.30, 0.70)),
        FillBar(FillKind::SlipTrack),
        GlobalZIndex(11),
    ));
    commands.spawn((
        rounded_node(layout.hud, 6.0),
        BackgroundColor(accent),
        FillBar(FillKind::Slip),
        GlobalZIndex(12),
    ));
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(16.0), ..default() },
        TextColor(Color::srgb(0.85, 0.90, 0.96)),
        TextLayout { justify: Justify::Center, ..default() },
        Node {
            padding: UiRect::all(Val::Px(5.0)),
            ..rounded_node(layout.hud, 10.0)
        },
        BackgroundColor(Color::srgba(0.04, 0.06, 0.10, 0.55)),
        GlobalZIndex(11),
        HudPart::Info,
    ));
    // Keyboard help, shown only while the touch overlay is hidden.
    commands.spawn((
        Text::new("W/S gas/brake   A/D steer   Space handbrake   M auto/manual   Q/E shift   C camera   R restart   1/2/3 car"),
        TextFont { font_size: bevy::text::FontSize::Px(15.0), ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        TextLayout { justify: Justify::Center, ..default() },
        abs_node(layout.hud),
        GlobalZIndex(11),
        HudPart::Help,
    ));

    // Touch controls root (toggled by TouchState::visible).
    let initial_visibility = if cfg!(target_arch = "wasm32") {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(10),
            initial_visibility,
            TouchRoot,
        ))
        .with_children(|root| {
            let control = |root: &mut ChildSpawnerCommands, kind: ControlKind, name: &str| {
                root.spawn((
                    abs_node(layout.rect(kind)),
                    img(name),
                    UiTransform::default(),
                    ControlNode(kind),
                ));
            };
            control(root, ControlKind::Wheel, "wheel");
            control(root, ControlKind::Gas, "pedal_gas");
            control(root, ControlKind::Brake, "pedal_brake");
            control(root, ControlKind::Handbrake, "handbrake");
            control(root, ControlKind::PaddleMinus, "paddle_minus");
            control(root, ControlKind::PaddlePlus, "paddle_plus");
            control(root, ControlKind::Pause, "btn_pause");
            control(root, ControlKind::Restart, "btn_restart");
            control(root, ControlKind::Camera, "btn_camera");
            // Analog fill bars sitting in the tracks baked into the pedal art.
            root.spawn((
                rounded_node(layout.gas, 7.0),
                BackgroundColor(Color::srgb(0.13, 0.83, 0.35)),
                FillBar(FillKind::Gas),
            ));
            root.spawn((
                rounded_node(layout.brake, 7.0),
                BackgroundColor(Color::srgb(0.94, 0.27, 0.27)),
                FillBar(FillKind::Brake),
            ));
        });
}

fn wrap_angle(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    current + (target - current).clamp(-max_delta, max_delta)
}

/// Analog pedal value from touch height inside the pedal zone: touching
/// higher presses harder, with small dead zones at both ends.
fn pedal_value(rect: Rect, pos: Vec2) -> f32 {
    let v = (rect.max.y - pos.y) / rect.height().max(1.0);
    ((v - 0.06) / 0.86).clamp(0.0, 1.0)
}

fn hit_test(state: &TouchState, game: &Game, pos: Vec2) -> Option<ControlKind> {
    let layout = &state.layout;
    let manual = game.vehicle.mode == GearMode::Manual;
    let order = [
        ControlKind::Pause,
        ControlKind::Restart,
        ControlKind::Camera,
        ControlKind::PaddleMinus,
        ControlKind::PaddlePlus,
        ControlKind::Handbrake,
        ControlKind::Gas,
        ControlKind::Brake,
    ];
    for kind in order {
        if matches!(kind, ControlKind::PaddleMinus | ControlKind::PaddlePlus) && !manual {
            continue;
        }
        if layout.rect(kind).contains(pos) {
            return Some(kind);
        }
    }
    let wheel = layout.wheel;
    if pos.distance(wheel.center()) <= wheel.width() * 0.54 {
        return Some(ControlKind::Wheel);
    }
    None
}

fn pointer_press(state: &mut TouchState, game: &mut Game, id: u64, pos: Vec2) {
    let Some(kind) = hit_test(state, game, pos) else { return };
    match kind {
        ControlKind::Pause => state.paused = !state.paused,
        ControlKind::Restart => {
            *game = Game::new(game.spec_index);
            state.paused = false;
            state.steer = 0.0;
        }
        ControlKind::Camera => game.chase_cam = !game.chase_cam,
        ControlKind::PaddleMinus => game.vehicle.shift_down(),
        ControlKind::PaddlePlus => game.vehicle.shift_up(),
        ControlKind::Wheel => {
            let c = state.layout.wheel.center();
            state.grab_angle = (pos.y - c.y).atan2(pos.x - c.x);
            state.grab_steer = state.steer;
        }
        _ => {}
    }
    state.pointers.insert(id, kind);
}

fn touch_input(
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut state: ResMut<TouchState>,
    mut game: ResMut<Game>,
) {
    if keys.just_pressed(KeyCode::KeyP) || keys.just_pressed(KeyCode::Escape) {
        state.paused = !state.paused;
    }
    let dt = time.delta_secs().min(0.05);
    let cursor = windows.single().ok().and_then(|w| w.cursor_position());

    // Pointer press / release bookkeeping (touch + mouse fallback).
    for touch in touches.iter_just_pressed() {
        if !state.visible {
            // First touch only reveals the overlay; it must not also
            // trigger whatever control happens to be under the finger.
            state.visible = true;
            continue;
        }
        pointer_press(&mut state, &mut game, touch.id(), touch.position());
    }
    for touch in touches.iter_just_released().chain(touches.iter_just_canceled()) {
        state.pointers.remove(&touch.id());
    }
    if state.visible && mouse.just_pressed(MouseButton::Left) {
        if let Some(pos) = cursor {
            pointer_press(&mut state, &mut game, MOUSE_POINTER, pos);
        }
    }
    if mouse.just_released(MouseButton::Left) {
        state.pointers.remove(&MOUSE_POINTER);
    }

    // Current position of every tracked pointer.
    let mut positions: HashMap<u64, Vec2> = HashMap::new();
    for touch in touches.iter() {
        positions.insert(touch.id(), touch.position());
    }
    if mouse.pressed(MouseButton::Left) {
        if let Some(pos) = cursor {
            positions.insert(MOUSE_POINTER, pos);
        }
    }
    // Drop pointers whose touch vanished without a release event.
    state.pointers.retain(|id, _| positions.contains_key(id));

    // Steering: angle-based drag around the wheel, spring return on release.
    let wheel_pointer = state
        .pointers
        .iter()
        .find(|(_, kind)| **kind == ControlKind::Wheel)
        .map(|(id, _)| *id);
    if let Some(id) = wheel_pointer {
        if let Some(pos) = positions.get(&id) {
            let c = state.layout.wheel.center();
            if pos.distance(c) > state.layout.wheel.width() * 0.16 {
                let angle = (pos.y - c.y).atan2(pos.x - c.x);
                let delta = wrap_angle(angle - state.grab_angle);
                let target = (state.grab_steer + delta / STEER_FULL_LOCK_RAD).clamp(-1.0, 1.0);
                // Turn-rate limit so the wheel cannot snap instantly.
                state.steer = approach(state.steer, target, 5.0 * dt);
            }
        }
    } else {
        state.steer = approach(state.steer, 0.0, 3.2 * dt);
    }

    // Pedals / handbrake from whichever pointers hold those zones.
    let mut throttle_target = 0.0f32;
    let mut brake_target = 0.0f32;
    let mut handbrake = false;
    for (id, kind) in &state.pointers {
        let Some(pos) = positions.get(id) else { continue };
        match kind {
            ControlKind::Gas => throttle_target = throttle_target.max(pedal_value(state.layout.gas, *pos)),
            ControlKind::Brake => brake_target = brake_target.max(pedal_value(state.layout.brake, *pos)),
            ControlKind::Handbrake => handbrake = true,
            _ => {}
        }
    }
    state.throttle = approach(state.throttle, throttle_target, 14.0 * dt);
    state.brake = approach(state.brake, brake_target, 14.0 * dt);
    state.handbrake = handbrake;
}

/// Position/scale every overlay node from the current window size and
/// reflect live input state (wheel rotation, fill bars, pressed states).
#[allow(clippy::too_many_arguments)]
fn layout_touch_ui(
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<Game>,
    mut state: ResMut<TouchState>,
    mut controls: Query<(&ControlNode, &mut Node, &mut ImageNode, &mut UiTransform, &mut Visibility)>,
    mut fills: Query<(&FillBar, &mut Node, &mut BackgroundColor), Without<ControlNode>>,
    mut texts: Query<(&HudPart, &mut Node, &mut TextFont, &mut Visibility), (Without<ControlNode>, Without<FillBar>)>,
    mut spans: Query<&mut TextFont, (With<TextSpan>, Without<HudPart>)>,
    mut root: Query<&mut Visibility, (With<TouchRoot>, Without<ControlNode>, Without<HudPart>)>,
) {
    let Ok(window) = windows.single() else { return };
    let layout = Layout::compute(window.width(), window.height());
    state.layout = layout;
    let s = layout.scale;
    let manual = game.vehicle.mode == GearMode::Manual;
    let pressed = |kind: ControlKind| state.pointers.values().any(|k| *k == kind);

    if let Ok(mut vis) = root.single_mut() {
        *vis = if state.visible { Visibility::Inherited } else { Visibility::Hidden };
    }

    for (control, mut node, mut image, mut transform, mut vis) in &mut controls {
        let kind = control.0;
        let rect = layout.rect(kind);
        *node = abs_node(rect);
        let is_pressed = pressed(kind);
        image.color = if is_pressed {
            Color::srgb(1.22, 1.22, 1.26)
        } else {
            Color::WHITE
        };
        transform.scale = Vec2::splat(if is_pressed && kind != ControlKind::Wheel { 0.96 } else { 1.0 });
        transform.rotation = if kind == ControlKind::Wheel {
            Rot2::degrees(state.steer * WHEEL_VISUAL_DEG)
        } else {
            Rot2::IDENTITY
        };
        if matches!(kind, ControlKind::PaddleMinus | ControlKind::PaddlePlus) {
            *vis = if manual { Visibility::Inherited } else { Visibility::Hidden };
        }
    }

    // Fill bars: pedal tracks baked into the art, slip bar inside the HUD.
    let gas_track = Rect::new(
        layout.gas.min.x + layout.gas.width() * 0.224,
        layout.gas.min.y + layout.gas.height() * 0.900,
        layout.gas.min.x + layout.gas.width() * 0.776,
        layout.gas.min.y + layout.gas.height() * 0.924,
    );
    let brake_track = Rect::new(
        layout.brake.min.x + layout.brake.width() * 0.233,
        layout.brake.min.y + layout.brake.height() * 0.870,
        layout.brake.min.x + layout.brake.width() * 0.767,
        layout.brake.min.y + layout.brake.height() * 0.902,
    );
    let slip_track = Rect::new(
        layout.hud.min.x + 64.0 * s,
        layout.hud.max.y - 17.0 * s,
        layout.hud.max.x - 64.0 * s,
        layout.hud.max.y - 11.0 * s,
    );
    let slip = game.vehicle.body_slip_deg().abs();
    for (fill, mut node, mut bg) in &mut fills {
        let (track, value) = match fill.0 {
            FillKind::Gas => (gas_track, state.throttle),
            FillKind::Brake => (brake_track, state.brake),
            FillKind::Slip => (slip_track, (slip / 22.0).clamp(0.0, 1.0)),
            FillKind::SlipTrack => (slip_track, 1.0),
        };
        *node = rounded_node(
            Rect::new(
                track.min.x,
                track.min.y,
                track.min.x + track.width() * value,
                track.max.y,
            ),
            6.0 * s,
        );
        if fill.0 == FillKind::Slip {
            bg.0 = if slip > 20.0 {
                Color::srgb(0.94, 0.27, 0.27)
            } else if slip > 12.0 {
                Color::srgb(0.98, 0.65, 0.10)
            } else {
                Color::srgb(0.22, 0.74, 0.97)
            };
        }
    }

    for (part, mut node, mut font, mut vis) in &mut texts {
        match part {
            HudPart::Speed => {
                *node = abs_node(Rect::new(layout.hud.min.x + 30.0 * s, layout.hud.min.y + 12.0 * s, layout.hud.min.x + 190.0 * s, layout.hud.max.y));
                font.font_size = bevy::text::FontSize::Px(34.0 * s);
            }
            HudPart::Gear => {
                let cx = layout.hud.center().x;
                *node = abs_node(Rect::new(cx - 45.0 * s, layout.hud.min.y + 10.0 * s, cx + 45.0 * s, layout.hud.max.y));
                font.font_size = bevy::text::FontSize::Px(37.0 * s);
            }
            HudPart::Rpm => {
                *node = abs_node(Rect::new(layout.hud.max.x - 200.0 * s, layout.hud.min.y + 12.0 * s, layout.hud.max.x - 30.0 * s, layout.hud.max.y));
                font.font_size = bevy::text::FontSize::Px(34.0 * s);
            }
            HudPart::Info => {
                let w = 920.0 * s;
                let cx = layout.hud.center().x;
                *node = Node {
                    padding: UiRect::all(Val::Px(5.0 * s)),
                    ..rounded_node(
                        Rect::new(cx - w * 0.5, layout.hud.max.y + 8.0 * s, cx + w * 0.5, layout.hud.max.y + 40.0 * s),
                        10.0 * s,
                    )
                };
                font.font_size = bevy::text::FontSize::Px(15.0 * s);
            }
            HudPart::Help => {
                *node = abs_node(Rect::new(0.0, window.height() - 36.0 * s, window.width(), window.height() - 8.0 * s));
                font.font_size = bevy::text::FontSize::Px(15.0 * s);
                *vis = if state.visible { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
    }
    for mut font in &mut spans {
        font.font_size = bevy::text::FontSize::Px(19.0 * s);
    }
}
