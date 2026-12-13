//! Per-vehicle visuals (Slice 2): distinct procedural bodies for the
//! SUV, bus and tractor + semi-trailer, plus the first-person cabin
//! dressing for every vehicle. The sedan keeps its GLB body/interior;
//! the others are built from shared low-poly primitives with PBR
//! materials (paint / glass / trim / emissive lamps), sized to the
//! physics specs so wheelbase, track and silhouettes read correctly
//! in chase and cockpit views. Car space: +X forward, Y up, +Z right.
//! Driver sits on the left (z < 0).

use crate::stage::VehicleKind;
use bevy::prelude::*;

/// Procedural cabin dressing, visible only in first person.
#[derive(Component)]
pub struct CabinRoot;
/// Exterior parts (glasshouse, roof, pillars) hidden in first person
/// so they do not block the road; hood/front clip stay visible.
#[derive(Component)]
pub struct ExteriorOnly;
/// In-cockpit steering wheel, rotated by the touch-wheel angle.
#[derive(Component)]
pub struct CockpitWheel;
/// Procedural road wheel: steers (front) and spins with road speed.
#[derive(Component)]
pub struct VisualWheel {
    pub front: bool,
    pub base: Vec3,
}
/// Semi-trailer body root (origin at the kingpin), posed from the
/// articulation state each frame.
#[derive(Component)]
pub struct TrailerRoot;

/// Driver eye point in car space per vehicle.
pub fn eye_point(kind: VehicleKind) -> Vec3 {
    match kind {
        VehicleKind::SedanRwd => Vec3::new(0.18, 1.04, 0.0),
        VehicleKind::SuvAwd => Vec3::new(0.28, 1.34, -0.40),
        VehicleKind::VanFwd => Vec3::new(0.60, 1.45, -0.42),
        // Bus/truck drivers sit high and far forward, ahead of / over
        // the front axle.
        VehicleKind::Bus => Vec3::new(4.55, 2.08, -0.62),
        VehicleKind::Trailer => Vec3::new(2.52, 2.02, -0.55),
    }
}

/// Chase camera (distance behind, height, look-ahead) per vehicle so
/// the whole bus / combination fits the frame.
pub fn chase_params(kind: VehicleKind) -> (f32, f32, f32) {
    match kind {
        VehicleKind::SedanRwd => (9.0, 3.4, 6.0),
        VehicleKind::SuvAwd => (10.5, 3.9, 6.5),
        VehicleKind::VanFwd => (11.0, 4.2, 7.0),
        VehicleKind::Bus => (16.5, 6.2, 7.0),
        // High and far so the tractor stays visible over the trailer
        // roof and articulation reads in chase view.
        VehicleKind::Trailer => (23.0, 10.0, 0.0),
    }
}

/// Guardrail half-width allowance per vehicle (body half width).
pub fn body_half_width(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::SedanRwd => 0.95,
        VehicleKind::SuvAwd => 1.0,
        VehicleKind::VanFwd => 1.05,
        VehicleKind::Bus | VehicleKind::Trailer => 1.30,
    }
}

/// Headlight beam origin in car space per vehicle (front clip
/// centre, lamp height); the spotlight itself is spawned by main.
pub fn headlight_pose(kind: VehicleKind) -> Vec3 {
    match kind {
        VehicleKind::SedanRwd => Vec3::new(2.30, 0.80, 0.0),
        VehicleKind::SuvAwd => Vec3::new(2.46, 0.92, 0.0),
        VehicleKind::VanFwd => Vec3::new(2.50, 1.00, 0.0),
        VehicleKind::Bus => Vec3::new(5.74, 1.22, 0.0),
        VehicleKind::Trailer => Vec3::new(3.58, 1.30, 0.0),
    }
}

struct Palette {
    paint: Handle<StandardMaterial>,
    paint2: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    trim: Handle<StandardMaterial>,
    chrome: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
    hub: Handle<StandardMaterial>,
    headlight: Handle<StandardMaterial>,
    taillight: Handle<StandardMaterial>,
    amber: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
}

fn palette(
    materials: &mut Assets<StandardMaterial>,
    paint: Color,
    paint2: Color,
    headlights: bool,
) -> Palette {
    // Lamp emissive follows the stage weather: bright lenses when
    // the stage runs headlights (night/blizzard/dusk), dim glass
    // in daylight stages.
    let headlight_emissive = if headlights {
        LinearRgba::rgb(900.0, 950.0, 1050.0)
    } else {
        LinearRgba::rgb(6.0, 7.0, 8.0)
    };
    let taillight_emissive = if headlights {
        LinearRgba::rgb(700.0, 30.0, 25.0)
    } else {
        LinearRgba::rgb(60.0, 4.0, 3.0)
    };
    let mut mat = |base: Color, roughness: f32, metallic: f32, emissive: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: base,
            perceptual_roughness: roughness,
            metallic,
            emissive,
            ..default()
        })
    };
    Palette {
        paint: mat(paint, 0.38, 0.15, LinearRgba::BLACK),
        paint2: mat(paint2, 0.45, 0.10, LinearRgba::BLACK),
        glass: mat(Color::srgb(0.035, 0.06, 0.09), 0.08, 0.35, LinearRgba::rgb(0.01, 0.03, 0.06)),
        trim: mat(Color::srgb(0.045, 0.048, 0.055), 0.72, 0.05, LinearRgba::BLACK),
        chrome: mat(Color::srgb(0.62, 0.65, 0.70), 0.28, 0.9, LinearRgba::BLACK),
        tyre: mat(Color::srgb(0.018, 0.018, 0.020), 0.94, 0.0, LinearRgba::BLACK),
        hub: mat(Color::srgb(0.45, 0.47, 0.52), 0.35, 0.85, LinearRgba::BLACK),
        headlight: mat(
            Color::srgb(0.95, 0.97, 1.0),
            0.18,
            0.1,
            headlight_emissive,
        ),
        taillight: mat(
            Color::srgb(0.55, 0.03, 0.03),
            0.25,
            0.1,
            taillight_emissive,
        ),
        amber: mat(
            Color::srgb(0.95, 0.55, 0.08),
            0.3,
            0.0,
            LinearRgba::rgb(800.0, 380.0, 40.0),
        ),
        white: mat(Color::srgb(0.92, 0.93, 0.95), 0.5, 0.05, LinearRgba::BLACK),
    }
}

#[allow(clippy::too_many_arguments)]
fn part(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    size: Vec3,
    pos: Vec3,
    rot: Vec3,
    material: Handle<StandardMaterial>,
    exterior_only: bool,
) {
    let mut entity = parent.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos).with_rotation(Quat::from_euler(
            EulerRot::XYZ,
            rot.x,
            rot.y,
            rot.z,
        )),
    ));
    if exterior_only {
        entity.insert(ExteriorOnly);
    }
}

fn bx(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    size: Vec3,
    pos: Vec3,
    material: Handle<StandardMaterial>,
) {
    part(parent, meshes, size, pos, Vec3::ZERO, material, false);
}

fn bx_ext(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    size: Vec3,
    pos: Vec3,
    material: Handle<StandardMaterial>,
) {
    part(parent, meshes, size, pos, Vec3::ZERO, material, true);
}

fn wheel(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    pal: &Palette,
    pos: Vec3,
    radius: f32,
    width: f32,
    front: bool,
) {
    parent
        .spawn((
            VisualWheel { front, base: pos },
            Transform::from_translation(pos),
            Visibility::default(),
        ))
        .with_children(|w| {
            // Tyre + hub: cylinders with axis along Z (axle).
            for (r, len, material) in [
                (radius, width, pal.tyre.clone()),
                (radius * 0.58, width + 0.02, pal.hub.clone()),
                (radius * 0.20, width + 0.05, pal.trim.clone()),
            ] {
                w.spawn((
                    Mesh3d(meshes.add(Cylinder::new(r, len))),
                    MeshMaterial3d(material),
                    Transform::from_rotation(Quat::from_rotation_x(
                        std::f32::consts::FRAC_PI_2,
                    )),
                ));
            }
            // Five spokes so spin reads at speed.
            for i in 0..5 {
                let a = i as f32 * std::f32::consts::TAU / 5.0;
                w.spawn((
                    Mesh3d(meshes.add(Cuboid::new(radius * 0.95, radius * 0.20, width + 0.04))),
                    MeshMaterial3d(pal.trim.clone()),
                    Transform::from_rotation(Quat::from_rotation_z(a)),
                ));
            }
        });
}

fn arch(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    pal: &Palette,
    pos: Vec3,
    radius: f32,
) {
    parent.spawn((
        Mesh3d(meshes.add(Torus::new(0.055, radius + 0.06))),
        MeshMaterial3d(pal.trim.clone()),
        Transform::from_translation(pos),
    ));
}

fn mirrors(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    pal: &Palette,
    x: f32,
    y: f32,
    half_w: f32,
    arm: f32,
) {
    for side in [-1.0f32, 1.0] {
        bx(parent, meshes, Vec3::new(0.05, 0.05, arm),
           Vec3::new(x, y + 0.10, side * (half_w + arm * 0.5)), pal.trim.clone());
        bx(parent, meshes, Vec3::new(0.07, 0.34, 0.16),
           Vec3::new(x, y, side * (half_w + arm)), pal.trim.clone());
        bx(parent, meshes, Vec3::new(0.02, 0.30, 0.13),
           Vec3::new(x - 0.045, y, side * (half_w + arm)), pal.glass.clone());
    }
}

/// Spawn the procedural body for SUV / bus / tractor under the car
/// tilt node. Sedan (GLB) and van (unused) spawn nothing here.
pub fn spawn_vehicle_body(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    kind: VehicleKind,
    headlights: bool,
) {
    match kind {
        VehicleKind::SuvAwd => spawn_suv(parent, meshes, materials, headlights),
        VehicleKind::Bus => spawn_bus(parent, meshes, materials, headlights),
        VehicleKind::Trailer => spawn_tractor(parent, meshes, materials, headlights),
        VehicleKind::SedanRwd | VehicleKind::VanFwd => {}
    }
}

fn spawn_suv(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    headlights: bool,
) {
    // Deep blue metallic SUV, 4.85 m long, high glasshouse.
    let pal = palette(
        materials,
        Color::srgb(0.030, 0.075, 0.20),
        Color::srgb(0.05, 0.05, 0.06),
        headlights,
    );
    // Lower body + shoulder.
    bx(parent, meshes, Vec3::new(4.70, 0.66, 1.92), Vec3::new(0.0, 0.62, 0.0), pal.paint.clone());
    bx(parent, meshes, Vec3::new(4.55, 0.20, 1.86), Vec3::new(-0.02, 0.99, 0.0), pal.paint.clone());
    // Sloped hood and front clip.
    part(parent, meshes, Vec3::new(1.15, 0.10, 1.78), Vec3::new(1.72, 1.06, 0.0),
         Vec3::new(0.0, 0.0, -0.10), pal.paint.clone(), false);
    bx(parent, meshes, Vec3::new(0.18, 0.52, 1.88), Vec3::new(2.34, 0.66, 0.0), pal.paint.clone());
    bx(parent, meshes, Vec3::new(0.06, 0.30, 1.30), Vec3::new(2.44, 0.78, 0.0), pal.trim.clone());
    bx(parent, meshes, Vec3::new(0.05, 0.07, 1.34), Vec3::new(2.45, 0.95, 0.0), pal.chrome.clone());
    for side in [-1.0f32, 1.0] {
        bx(parent, meshes, Vec3::new(0.06, 0.13, 0.44), Vec3::new(2.44, 0.92, side * 0.70), pal.headlight.clone());
        bx(parent, meshes, Vec3::new(0.06, 0.12, 0.46), Vec3::new(-2.36, 0.94, side * 0.68), pal.taillight.clone());
        // Side skirt + door crease + handles.
        bx(parent, meshes, Vec3::new(2.35, 0.16, 0.06), Vec3::new(-0.08, 0.34, side * 0.97), pal.trim.clone());
        bx(parent, meshes, Vec3::new(2.60, 0.045, 0.03), Vec3::new(-0.05, 0.88, side * 0.97), pal.chrome.clone());
        for hx in [0.62, -0.62] {
            bx(parent, meshes, Vec3::new(0.22, 0.035, 0.03), Vec3::new(hx, 0.96, side * 0.97), pal.chrome.clone());
        }
    }
    bx(parent, meshes, Vec3::new(0.22, 0.30, 1.90), Vec3::new(2.30, 0.34, 0.0), pal.trim.clone());
    bx(parent, meshes, Vec3::new(0.20, 0.34, 1.90), Vec3::new(-2.32, 0.44, 0.0), pal.trim.clone());
    // Glasshouse (exterior only) + roof + pillars + rails + spoiler.
    bx_ext(parent, meshes, Vec3::new(2.55, 0.58, 1.76), Vec3::new(-0.28, 1.36, 0.0), pal.glass.clone());
    part(parent, meshes, Vec3::new(0.75, 0.05, 1.70), Vec3::new(1.12, 1.34, 0.0),
         Vec3::new(0.0, 0.0, 0.62), pal.glass.clone(), true);
    bx_ext(parent, meshes, Vec3::new(2.75, 0.09, 1.84), Vec3::new(-0.30, 1.69, 0.0), pal.paint.clone());
    for side in [-1.0f32, 1.0] {
        bx_ext(parent, meshes, Vec3::new(2.30, 0.05, 0.07), Vec3::new(-0.30, 1.77, side * 0.72), pal.chrome.clone());
        for px in [0.92, -0.05, -1.42] {
            bx_ext(parent, meshes, Vec3::new(0.09, 0.60, 0.06), Vec3::new(px, 1.36, side * 0.89), pal.paint.clone());
        }
    }
    part(parent, meshes, Vec3::new(0.42, 0.05, 1.70), Vec3::new(-1.78, 1.72, 0.0),
         Vec3::new(0.0, 0.0, -0.18), pal.paint.clone(), true);
    mirrors(parent, meshes, &pal, 1.02, 1.24, 0.94, 0.16);
    // Wheels: wheelbase 2.85 (a=1.31, b=1.54), track 1.64, r=0.37.
    for (x, front) in [(1.31, true), (-1.54, false)] {
        for side in [-1.0f32, 1.0] {
            wheel(parent, meshes, &pal, Vec3::new(x, 0.37, side * 0.82), 0.37, 0.28, front);
            arch(parent, meshes, &pal, Vec3::new(x, 0.40, side * 0.95), 0.37);
        }
    }
    // Exhausts.
    for side in [-1.0f32, 1.0] {
        parent.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.045, 0.22))),
            MeshMaterial3d(pal.chrome.clone()),
            Transform::from_translation(Vec3::new(-2.42, 0.30, side * 0.62))
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        ));
    }
}

fn spawn_bus(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    headlights: bool,
) {
    // White/teal city bus, 11 m, flat front, window band, destination
    // sign. CG at origin: nose x=5.68, tail x=-5.32, roof y=3.12.
    let pal = palette(
        materials,
        Color::srgb(0.88, 0.90, 0.92),
        Color::srgb(0.02, 0.42, 0.50),
        headlights,
    );
    bx_ext(parent, meshes, Vec3::new(11.0, 2.30, 2.50), Vec3::new(0.18, 1.78, 0.0), pal.paint.clone());
    bx_ext(parent, meshes, Vec3::new(11.0, 0.55, 2.52), Vec3::new(0.18, 0.72, 0.0), pal.paint2.clone());
    bx_ext(parent, meshes, Vec3::new(10.9, 0.16, 2.42), Vec3::new(0.18, 3.02, 0.0), pal.paint.clone());
    // Window band + pillars (exterior only: cockpit sees through).
    bx_ext(parent, meshes, Vec3::new(10.55, 0.98, 2.54), Vec3::new(0.05, 2.38, 0.0), pal.glass.clone());
    for side in [-1.0f32, 1.0] {
        for i in 0..8 {
            let x = 4.55 - i as f32 * 1.32;
            bx_ext(parent, meshes, Vec3::new(0.10, 0.98, 0.05), Vec3::new(x, 2.38, side * 1.28), pal.paint.clone());
        }
        // Accent stripe + skirt line.
        bx(parent, meshes, Vec3::new(10.95, 0.14, 0.03), Vec3::new(0.18, 1.62, side * 1.26), pal.paint2.clone());
        bx(parent, meshes, Vec3::new(10.95, 0.06, 0.03), Vec3::new(0.18, 1.06, side * 1.27), pal.trim.clone());
    }
    // Front face: windshield, destination sign, lamps, bumper.
    part(parent, meshes, Vec3::new(0.08, 1.25, 2.34), Vec3::new(5.66, 2.30, 0.0),
         Vec3::new(0.0, 0.0, 0.06), pal.glass.clone(), true);
    bx(parent, meshes, Vec3::new(0.07, 0.34, 1.70), Vec3::new(5.70, 3.02, 0.0), pal.trim.clone());
    bx(parent, meshes, Vec3::new(0.04, 0.24, 1.55), Vec3::new(5.74, 3.02, 0.0), pal.amber.clone());
    bx(parent, meshes, Vec3::new(0.10, 0.55, 2.50), Vec3::new(5.70, 0.55, 0.0), pal.trim.clone());
    bx(parent, meshes, Vec3::new(0.06, 0.42, 1.15), Vec3::new(5.72, 1.18, 0.0), pal.trim.clone());
    for side in [-1.0f32, 1.0] {
        bx(parent, meshes, Vec3::new(0.07, 0.22, 0.52), Vec3::new(5.72, 1.22, side * 0.92), pal.headlight.clone());
        bx(parent, meshes, Vec3::new(0.07, 0.10, 0.30), Vec3::new(5.72, 0.98, side * 0.98), pal.amber.clone());
        bx(parent, meshes, Vec3::new(0.07, 0.55, 0.20), Vec3::new(-5.34, 1.55, side * 1.08), pal.taillight.clone());
    }
    bx(parent, meshes, Vec3::new(0.06, 0.95, 2.10), Vec3::new(-5.34, 2.42, 0.0), pal.glass.clone());
    bx(parent, meshes, Vec3::new(0.10, 0.50, 2.50), Vec3::new(-5.34, 0.55, 0.0), pal.trim.clone());
    // Passenger doors (right side): glazed double doors front + middle.
    for dx in [4.55, 0.55] {
        bx_ext(parent, meshes, Vec3::new(1.24, 2.05, 0.05), Vec3::new(dx, 1.55, 1.27), pal.glass.clone());
        bx(parent, meshes, Vec3::new(0.05, 2.05, 0.06), Vec3::new(dx, 1.55, 1.28), pal.trim.clone());
        bx(parent, meshes, Vec3::new(1.24, 0.08, 0.06), Vec3::new(dx, 0.58, 1.28), pal.trim.clone());
    }
    // Roof AC pod.
    bx_ext(parent, meshes, Vec3::new(4.6, 0.22, 1.70), Vec3::new(-0.4, 3.20, 0.0), pal.white.clone());
    mirrors(parent, meshes, &pal, 5.55, 2.55, 1.25, 0.38);
    // Wheels: wheelbase 6.0 (a=3.48, b=2.52), track 2.05, r=0.48.
    for (x, front) in [(3.48, true), (-2.52, false)] {
        for side in [-1.0f32, 1.0] {
            wheel(parent, meshes, &pal, Vec3::new(x, 0.48, side * 1.03), 0.48, 0.34, front);
            arch(parent, meshes, &pal, Vec3::new(x, 0.52, side * 1.24), 0.48);
        }
    }
}

fn spawn_tractor(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    headlights: bool,
) {
    // Cab-over tractor: nose x=3.62, cab back x=0.85, fifth wheel at
    // hitch x=-1.2. Red cab, grey chassis, aluminium tanks.
    let pal = palette(
        materials,
        Color::srgb(0.52, 0.045, 0.05),
        Color::srgb(0.16, 0.17, 0.19),
        headlights,
    );
    // Chassis rails + rear deck.
    for side in [-1.0f32, 1.0] {
        bx(parent, meshes, Vec3::new(5.6, 0.28, 0.16), Vec3::new(0.55, 0.78, side * 0.42), pal.paint2.clone());
    }
    bx(parent, meshes, Vec3::new(2.6, 0.08, 1.70), Vec3::new(-0.85, 0.96, 0.0), pal.paint2.clone());
    // Fifth-wheel plate at the hitch.
    parent.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.46, 0.09))),
        MeshMaterial3d(pal.trim.clone()),
        Transform::from_translation(Vec3::new(-1.2, 1.18, 0.0)),
    ));
    // Cab main volume + lower step band.
    bx_ext(parent, meshes, Vec3::new(2.55, 2.15, 2.48), Vec3::new(2.22, 1.95, 0.0), pal.paint.clone());
    bx_ext(parent, meshes, Vec3::new(2.45, 0.62, 2.40), Vec3::new(2.28, 0.68, 0.0), pal.paint2.clone());
    // Windshield (sloped, exterior only) + side glass + sun visor.
    part(parent, meshes, Vec3::new(0.08, 1.05, 2.28), Vec3::new(3.52, 2.48, 0.0),
         Vec3::new(0.0, 0.0, 0.10), pal.glass.clone(), true);
    part(parent, meshes, Vec3::new(0.55, 0.05, 2.42), Vec3::new(3.62, 3.06, 0.0),
         Vec3::new(0.0, 0.0, -0.16), pal.paint.clone(), true);
    for side in [-1.0f32, 1.0] {
        bx_ext(parent, meshes, Vec3::new(1.55, 0.82, 0.05), Vec3::new(2.55, 2.52, side * 1.25), pal.glass.clone());
        bx(parent, meshes, Vec3::new(0.05, 0.10, 0.30), Vec3::new(2.05, 1.72, side * 1.26), pal.chrome.clone());
        // Steps below the door.
        bx(parent, meshes, Vec3::new(0.85, 0.07, 0.34), Vec3::new(2.75, 0.42, side * 1.18), pal.trim.clone());
        bx(parent, meshes, Vec3::new(0.85, 0.07, 0.28), Vec3::new(2.75, 0.72, side * 1.14), pal.trim.clone());
        // Fuel tank (aluminium cylinder along the frame).
        parent.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.34, 1.55))),
            MeshMaterial3d(pal.chrome.clone()),
            Transform::from_translation(Vec3::new(0.35, 0.62, side * 0.88))
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        ));
    }
    // Front grille, lamps, bumper, roof deflector.
    bx(parent, meshes, Vec3::new(0.08, 0.85, 1.90), Vec3::new(3.52, 1.28, 0.0), pal.trim.clone());
    for i in 0..3 {
        bx(parent, meshes, Vec3::new(0.04, 0.07, 1.80), Vec3::new(3.57, 1.02 + i as f32 * 0.26, 0.0), pal.chrome.clone());
    }
    bx(parent, meshes, Vec3::new(0.16, 0.42, 2.48), Vec3::new(3.55, 0.52, 0.0), pal.paint2.clone());
    for side in [-1.0f32, 1.0] {
        bx(parent, meshes, Vec3::new(0.07, 0.24, 0.48), Vec3::new(3.56, 1.30, side * 0.98), pal.headlight.clone());
        bx(parent, meshes, Vec3::new(0.07, 0.10, 0.30), Vec3::new(3.56, 1.04, side * 1.02), pal.amber.clone());
        bx(parent, meshes, Vec3::new(0.07, 0.18, 0.34), Vec3::new(-2.28, 0.78, side * 0.95), pal.taillight.clone());
    }
    part(parent, meshes, Vec3::new(1.25, 0.07, 2.30), Vec3::new(2.05, 3.42, 0.0),
         Vec3::new(0.0, 0.0, 0.42), pal.paint.clone(), true);
    bx_ext(parent, meshes, Vec3::new(2.45, 0.14, 2.44), Vec3::new(2.22, 3.08, 0.0), pal.paint.clone());
    mirrors(parent, meshes, &pal, 3.42, 2.62, 1.24, 0.34);
    // Wheels: wheelbase 3.9 (a=2.42, b=1.48), track 2.0, r=0.50.
    for (x, front) in [(2.42, true), (-1.48, false)] {
        for side in [-1.0f32, 1.0] {
            wheel(parent, meshes, &pal, Vec3::new(x, 0.50, side * 1.0), 0.50, 0.36, front);
            if front {
                arch(parent, meshes, &pal, Vec3::new(x, 0.54, side * 1.22), 0.50);
            }
        }
    }
    // Drive-axle mudguards.
    for side in [-1.0f32, 1.0] {
        part(parent, meshes, Vec3::new(1.45, 0.07, 0.52), Vec3::new(-1.48, 1.06, side * 1.0),
             Vec3::ZERO, pal.trim.clone(), false);
    }
}

/// Semi-trailer box van, origin at the kingpin, +X toward the tractor.
/// Cargo box spans x +1.4 .. -12.2, axle group at x=-8.
pub fn spawn_trailer(
    commands: &mut Commands,
    scene_root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    headlights: bool,
) {
    let pal = palette(
        materials,
        Color::srgb(0.90, 0.91, 0.93),
        Color::srgb(0.02, 0.30, 0.62),
        headlights,
    );
    commands
        .spawn((ChildOf(scene_root), TrailerRoot, Transform::default(), Visibility::default()))
        .with_children(|parent| {
            // Cargo box + roof + front wall.
            bx(parent, meshes, Vec3::new(13.6, 2.72, 2.55), Vec3::new(-5.4, 2.38, 0.0), pal.paint.clone());
            bx(parent, meshes, Vec3::new(13.7, 0.10, 2.60), Vec3::new(-5.4, 3.78, 0.0), pal.white.clone());
            // Side ribs + accent band + reflective strip.
            for side in [-1.0f32, 1.0] {
                bx(parent, meshes, Vec3::new(13.55, 0.55, 0.03), Vec3::new(-5.4, 3.05, side * 1.29), pal.paint2.clone());
                bx(parent, meshes, Vec3::new(13.55, 0.10, 0.03), Vec3::new(-5.4, 1.18, side * 1.29), pal.amber.clone());
                for i in 0..13 {
                    let x = 0.9 - i as f32 * 1.05;
                    bx(parent, meshes, Vec3::new(0.07, 2.55, 0.03), Vec3::new(x, 2.38, side * 1.29), pal.white.clone());
                }
                // Side guard rail + landing gear leg.
                bx(parent, meshes, Vec3::new(5.2, 0.10, 0.06), Vec3::new(-3.6, 0.62, side * 1.22), pal.chrome.clone());
                bx(parent, meshes, Vec3::new(0.16, 1.05, 0.16), Vec3::new(-1.15, 0.55, side * 1.05), pal.trim.clone());
                bx(parent, meshes, Vec3::new(0.42, 0.08, 0.34), Vec3::new(-1.15, 0.05, side * 1.05), pal.trim.clone());
            }
            // Rear doors + lights + bumper.
            bx(parent, meshes, Vec3::new(0.08, 2.60, 2.48), Vec3::new(-12.24, 2.38, 0.0), pal.white.clone());
            bx(parent, meshes, Vec3::new(0.05, 2.60, 0.07), Vec3::new(-12.30, 2.38, 0.0), pal.trim.clone());
            for side in [-1.0f32, 1.0] {
                for dz in [0.45, 0.95] {
                    bx(parent, meshes, Vec3::new(0.05, 2.45, 0.06), Vec3::new(-12.30, 2.38, side * dz), pal.chrome.clone());
                }
                bx(parent, meshes, Vec3::new(0.07, 0.30, 0.42), Vec3::new(-12.30, 1.05, side * 1.02), pal.taillight.clone());
            }
            bx(parent, meshes, Vec3::new(0.14, 0.32, 2.50), Vec3::new(-12.28, 0.52, 0.0), pal.trim.clone());
            // Underrun / chassis + kingpin plate.
            bx(parent, meshes, Vec3::new(12.8, 0.22, 1.30), Vec3::new(-5.6, 0.95, 0.0), pal.trim.clone());
            // Axle group wheels at x=-8 (tandem look: -7.55 / -8.45
            // visual pairs around the physics axle centre).
            for x in [-7.55, -8.45] {
                for side in [-1.0f32, 1.0] {
                    wheel(parent, meshes, &pal, Vec3::new(x, 0.50, side * 1.0), 0.50, 0.36, false);
                }
            }
            for side in [-1.0f32, 1.0] {
                bx(parent, meshes, Vec3::new(0.06, 0.55, 0.55), Vec3::new(-9.05, 0.42, side * 1.0), pal.trim.clone());
            }
        });
}

/// First-person cabin dressing per vehicle: roof/headliner, pillars,
/// visors, mirrors, door cards -- and for the procedural vehicles a
/// full dash with instrument cluster, centre screen and a steering
/// wheel that turns with the touch wheel (the sedan's GLB interior
/// already provides dash + wheel). Visible only in first person.
pub fn spawn_cabin(
    commands: &mut Commands,
    scene_root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    kind: VehicleKind,
) {
    let headliner = materials.add(StandardMaterial {
        base_color: Color::srgb(0.40, 0.41, 0.43),
        perceptual_roughness: 0.95,
        emissive: LinearRgba::rgb(0.045, 0.045, 0.05),
        ..default()
    });
    let leather = materials.add(StandardMaterial {
        base_color: Color::srgb(0.070, 0.072, 0.082),
        perceptual_roughness: 0.72,
        emissive: LinearRgba::rgb(0.018, 0.018, 0.024),
        ..default()
    });
    let accent = materials.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.050, 0.070),
        perceptual_roughness: 0.60,
        ..default()
    });
    let mirror = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.08, 0.12),
        metallic: 0.2,
        perceptual_roughness: 0.30,
        emissive: LinearRgba::rgb(0.01, 0.025, 0.05),
        ..default()
    });
    let screen = materials.add(StandardMaterial {
        base_color: Color::srgb(0.010, 0.016, 0.028),
        perceptual_roughness: 0.25,
        emissive: LinearRgba::rgb(0.0, 0.04, 0.09),
        ..default()
    });
    let dial = materials.add(StandardMaterial {
        base_color: Color::srgb(0.02, 0.03, 0.05),
        perceptual_roughness: 0.3,
        emissive: LinearRgba::rgb(0.10, 0.35, 0.55),
        ..default()
    });

    // Cabin geometry per vehicle, derived from the eye point so the
    // framing matches the sedan's approved first-person composition:
    // dash top just below the eye line, header above, pillars at the
    // edges. (eye, dash_x, dash_y, half_width, roof_y, wheel_radius)
    let eye = eye_point(kind);
    let (dash_x, dash_y, half_w, roof_y, wheel_r) = match kind {
        VehicleKind::SedanRwd => (1.20, 0.875, 0.80, 1.385, 0.0),
        VehicleKind::SuvAwd => (1.28, 1.08, 0.88, 1.66, 0.20),
        VehicleKind::VanFwd => (1.45, 1.16, 0.92, 1.80, 0.21),
        VehicleKind::Bus => (5.42, 1.62, 1.18, 2.86, 0.27),
        VehicleKind::Trailer => (3.38, 1.58, 1.16, 2.92, 0.25),
    };
    if kind == VehicleKind::SedanRwd {
        // The sedan cabin keeps its exact approved geometry (the GLB
        // interior provides dash/wheel; this is roof/pillars/mirrors).
        let parts: Vec<(Vec3, Vec3, f32, Handle<StandardMaterial>)> = vec![
            (Vec3::new(1.75, 0.04, 1.56), Vec3::new(-0.02, 1.385, 0.0), 0.0, headliner.clone()),
            (Vec3::new(0.16, 0.08, 1.52), Vec3::new(0.84, 1.335, 0.0), 0.0, headliner.clone()),
            (Vec3::new(0.03, 0.065, 0.22), Vec3::new(0.88, 1.22, 0.30), 0.0, mirror.clone()),
            (Vec3::new(0.03, 0.05, 0.04), Vec3::new(0.89, 1.27, 0.30), 0.0, leather.clone()),
            (Vec3::new(0.38, 0.05, 1.46), Vec3::new(1.20, 0.875, 0.0), 0.0, leather.clone()),
            (Vec3::new(0.03, 0.13, 0.26), Vec3::new(1.16, 0.905, 0.38), 0.16, screen.clone()),
        ];
        let mut parts = parts;
        for side in [-1.0f32, 1.0] {
            parts.extend([
                (Vec3::new(0.07, 0.70, 0.09), Vec3::new(0.96, 1.06, side * 0.72), 0.72, leather.clone()),
                (Vec3::new(0.24, 0.02, 0.44), Vec3::new(0.76, 1.285, side * 0.41), -0.42, headliner.clone()),
                (Vec3::new(1.55, 0.48, 0.06), Vec3::new(0.28, 0.68, side * 0.80), 0.0, leather.clone()),
                (Vec3::new(0.95, 0.05, 0.09), Vec3::new(0.28, 0.74, side * 0.755), 0.0, accent.clone()),
                (Vec3::new(0.06, 0.12, 0.21), Vec3::new(1.22, 0.99, side * 0.86), 0.0, leather.clone()),
                (Vec3::new(0.02, 0.10, 0.19), Vec3::new(1.185, 0.99, side * 0.86), 0.0, mirror.clone()),
                (Vec3::new(1.55, 0.055, 0.06), Vec3::new(0.02, 1.285, side * 0.77), 0.0, leather.clone()),
                (Vec3::new(0.08, 0.78, 0.07), Vec3::new(-0.58, 0.96, side * 0.78), 0.0, leather.clone()),
            ]);
        }
        commands
            .spawn((ChildOf(scene_root), CabinRoot, Transform::default(), Visibility::Hidden))
            .with_children(|parent| {
                for (size, pos, rot_z, material) in parts {
                    parent.spawn((
                        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
                        MeshMaterial3d(material),
                        Transform::from_translation(pos)
                            .with_rotation(Quat::from_rotation_z(rot_z)),
                    ));
                }
            });
        return;
    }
    let header_x = eye.x + (dash_x - eye.x) * 0.72;
    let mut parts: Vec<(Vec3, Vec3, f32, Handle<StandardMaterial>)> = vec![
        // Roof panel / headliner and windshield header beam.
        (
            Vec3::new((dash_x - eye.x) * 2.4, 0.04, half_w * 2.0),
            Vec3::new(eye.x - 0.15, roof_y, 0.0),
            0.0,
            headliner.clone(),
        ),
        (
            Vec3::new(0.16, 0.09, half_w * 2.0),
            Vec3::new(header_x, roof_y - 0.05, 0.0),
            0.0,
            headliner.clone(),
        ),
        // Rear-view mirror + stem.
        (Vec3::new(0.03, 0.075, 0.26), Vec3::new(header_x + 0.03, roof_y - 0.17, 0.10), 0.0, mirror.clone()),
        (Vec3::new(0.03, 0.06, 0.04), Vec3::new(header_x + 0.03, roof_y - 0.10, 0.10), 0.0, leather.clone()),
        // Dash-top pad + centre infotainment screen.
        (
            Vec3::new(0.42, 0.06, half_w * 2.0 - 0.06),
            Vec3::new(dash_x, dash_y, 0.0),
            0.0,
            leather.clone(),
        ),
        (
            Vec3::new(0.03, 0.16, 0.30),
            Vec3::new(dash_x - 0.06, dash_y + 0.05, 0.22),
            0.16,
            screen.clone(),
        ),
    ];
    for side in [-1.0f32, 1.0] {
        parts.extend([
            // A-pillar: dash corner up to the header.
            (
                Vec3::new(0.08, roof_y - dash_y + 0.25, 0.10),
                Vec3::new((dash_x + header_x) * 0.5, (dash_y + roof_y) * 0.5, side * (half_w - 0.06)),
                0.55,
                leather.clone(),
            ),
            // Sun visor, front edge tilted down.
            (
                Vec3::new(0.26, 0.02, 0.48),
                Vec3::new(header_x - 0.10, roof_y - 0.10, side * half_w * 0.52),
                -0.42,
                headliner.clone(),
            ),
            // Door card + armrest accent.
            (
                Vec3::new(1.55, 0.52, 0.06),
                Vec3::new(eye.x + 0.10, dash_y - 0.28, side * half_w),
                0.0,
                leather.clone(),
            ),
            (
                Vec3::new(0.95, 0.05, 0.09),
                Vec3::new(eye.x + 0.10, dash_y - 0.20, side * (half_w - 0.05)),
                0.0,
                accent.clone(),
            ),
            // Side mirror housing + glass.
            (
                Vec3::new(0.06, 0.16, 0.24),
                Vec3::new(dash_x + 0.02, dash_y + 0.16, side * (half_w + 0.10)),
                0.0,
                leather.clone(),
            ),
            (
                Vec3::new(0.02, 0.14, 0.21),
                Vec3::new(dash_x - 0.02, dash_y + 0.16, side * (half_w + 0.10)),
                0.0,
                mirror.clone(),
            ),
            // Window top rail + B-pillar frame the side glass opening.
            (
                Vec3::new(1.55, 0.055, 0.06),
                Vec3::new(eye.x - 0.15, roof_y - 0.10, side * (half_w - 0.03)),
                0.0,
                leather.clone(),
            ),
            (
                Vec3::new(0.08, roof_y - dash_y + 0.30, 0.07),
                Vec3::new(eye.x - 0.78, (dash_y + roof_y) * 0.5 - 0.05, side * (half_w - 0.02)),
                0.0,
                leather.clone(),
            ),
        ]);
    }

    commands
        .spawn((ChildOf(scene_root), CabinRoot, Transform::default(), Visibility::Hidden))
        .with_children(|parent| {
            for (size, pos, rot_z, material) in parts {
                parent.spawn((
                    Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
                    MeshMaterial3d(material),
                    Transform::from_translation(pos)
                        .with_rotation(Quat::from_rotation_z(rot_z)),
                ));
            }
            if wheel_r > 0.0 {
                // Dash face, instrument cluster with two dials, column
                // and the steering wheel (turns with the touch wheel).
                let driver_z = eye.z;
                parent.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.30, 0.55, half_w * 2.0 - 0.10))),
                    MeshMaterial3d(leather.clone()),
                    Transform::from_translation(Vec3::new(dash_x - 0.05, dash_y - 0.30, 0.0)),
                ));
                parent.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.10, 0.20, 0.52))),
                    MeshMaterial3d(leather.clone()),
                    Transform::from_translation(Vec3::new(dash_x - 0.22, dash_y + 0.02, driver_z)),
                ));
                for dz in [-0.14f32, 0.14] {
                    parent.spawn((
                        Mesh3d(meshes.add(Cylinder::new(0.085, 0.03))),
                        MeshMaterial3d(dial.clone()),
                        Transform::from_translation(Vec3::new(
                            dash_x - 0.28,
                            dash_y + 0.03,
                            driver_z + dz,
                        ))
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                }
                let wheel_pos = Vec3::new(eye.x + 0.52, eye.y - 0.20, driver_z);
                // Column from dash to wheel centre.
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.035, 0.55))),
                    MeshMaterial3d(leather.clone()),
                    Transform::from_translation(Vec3::new(
                        wheel_pos.x + 0.24,
                        wheel_pos.y + 0.05,
                        driver_z,
                    ))
                    .with_rotation(Quat::from_rotation_z(1.25)),
                ));
                parent
                    .spawn((
                        CockpitWheel,
                        Transform::from_translation(wheel_pos)
                            .with_rotation(Quat::from_rotation_z(0.32)),
                        Visibility::default(),
                    ))
                    .with_children(|w| {
                        // Rim torus in the YZ plane (normal = +X).
                        w.spawn((
                            Mesh3d(meshes.add(Torus::new(0.028, wheel_r))),
                            MeshMaterial3d(leather.clone()),
                            Transform::from_rotation(Quat::from_rotation_y(
                                std::f32::consts::FRAC_PI_2,
                            )),
                        ));
                        // Spokes + hub + top marker.
                        w.spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.035, 0.055, wheel_r * 1.9))),
                            MeshMaterial3d(leather.clone()),
                            Transform::from_xyz(0.0, -wheel_r * 0.18, 0.0),
                        ));
                        w.spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.035, wheel_r * 0.95, 0.055))),
                            MeshMaterial3d(leather.clone()),
                            Transform::from_xyz(0.0, -wheel_r * 0.45, 0.0),
                        ));
                        w.spawn((
                            Mesh3d(meshes.add(Cylinder::new(0.075, 0.07))),
                            MeshMaterial3d(accent.clone()),
                            Transform::from_rotation(Quat::from_rotation_z(
                                std::f32::consts::FRAC_PI_2,
                            )),
                        ));
                        w.spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.04, 0.07, 0.05))),
                            MeshMaterial3d(accent.clone()),
                            Transform::from_xyz(0.0, wheel_r, 0.0),
                        ));
                    });
            }
        });
}
