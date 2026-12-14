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
/// In-cockpit steering wheel, rotated by the touch-wheel angle
/// about its column axis (tilt = column rake, spokes level at 0).
#[derive(Component)]
pub struct CockpitWheel {
    pub tilt: f32,
}
/// Live instrument-cluster needle pivot (speed or rpm dial).
#[derive(Component)]
pub struct ClusterNeedle {
    pub rpm: bool,
    pub max: f32,
}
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

/// First-person vertical FOV (degrees). v0.3.5: 58 -> 65 so the
/// road owns the upper two thirds of the frame with the whole
/// modeled wheel still inside the bottom edge (Bennett: "아직도
/// 잠겨있네" + "핸들이 반신욕하고있는게 문제인거같은데").
pub const COCKPIT_FOV_DEG: f32 = 65.0;

/// Driver eye point in car space per vehicle. v0.3.5: raised a
/// further 0.05-0.06 m and nudged forward on every vehicle as
/// part of the open-cockpit reframing (see `cockpit_layout`).
pub fn eye_point(kind: VehicleKind) -> Vec3 {
    match kind {
        VehicleKind::SedanRwd => Vec3::new(0.22, 1.14, 0.0),
        VehicleKind::SuvAwd => Vec3::new(0.32, 1.44, -0.40),
        VehicleKind::VanFwd => Vec3::new(0.64, 1.55, -0.42),
        // Bus/truck drivers sit high and far forward, ahead of / over
        // the front axle.
        VehicleKind::Bus => Vec3::new(4.59, 2.19, -0.62),
        VehicleKind::Trailer => Vec3::new(2.56, 2.13, -0.55),
    }
}

/// Cockpit wheel / cluster placement per vehicle (car space), plus
/// cluster width and dial maxima:
/// `(wheel_pos, cluster_pos, cluster_w, speed_max_kmh, rpm_max)`.
///
/// v0.3.5 open cockpit: the modeled wheel moves forward and up
/// (and shrinks slightly, column more upright) so the WHOLE rim,
/// hub and spokes sit inside the frame above the lowered dash
/// pad instead of half-submerged in it; the cluster rises with
/// it so the dials read through the upper wheel opening on
/// every vehicle (SUV/bus/trailer dials were hidden behind the
/// wheel/dash before), its top staying at/below the rim-top
/// sightline so it does not block the road. The touch steering
/// wheel is unchanged.
pub fn cockpit_layout(kind: VehicleKind) -> (Vec3, Vec3, f32, f32, f32) {
    let eye = eye_point(kind);
    let driver_z = eye.z;
    match kind {
        VehicleKind::SedanRwd => (
            Vec3::new(eye.x + 0.72, eye.y - 0.27, driver_z),
            Vec3::new(1.08, 0.925, driver_z),
            0.50,
            260.0,
            7_000.0,
        ),
        VehicleKind::SuvAwd => (
            Vec3::new(eye.x + 0.78, eye.y - 0.29, driver_z),
            Vec3::new(1.18, 1.225, driver_z),
            0.50,
            240.0,
            6_800.0,
        ),
        VehicleKind::VanFwd => (
            Vec3::new(eye.x + 0.80, eye.y - 0.30, driver_z),
            Vec3::new(1.48, 1.330, driver_z),
            0.50,
            200.0,
            5_200.0,
        ),
        VehicleKind::Bus => (
            Vec3::new(eye.x + 0.88, eye.y - 0.32, driver_z),
            Vec3::new(5.52, 1.915, driver_z),
            0.56,
            140.0,
            2_600.0,
        ),
        VehicleKind::Trailer => (
            Vec3::new(eye.x + 0.92, eye.y - 0.34, driver_z),
            Vec3::new(3.52, 1.875, driver_z),
            0.54,
            140.0,
            2_500.0,
        ),
    }
}

/// Dash-pad front-top edge per vehicle `(x, y)` in car space.
/// v0.3.5: lowered 0.09-0.18 m on every vehicle so the dash
/// line sits in the bottom quarter of the frame.
#[allow(dead_code)]
pub fn dash_top(kind: VehicleKind) -> (f32, f32) {
    match kind {
        VehicleKind::SedanRwd => (1.46, 0.735),
        VehicleKind::SuvAwd => (1.56, 0.990),
        VehicleKind::VanFwd => (1.74, 1.080),
        VehicleKind::Bus => (5.72, 1.680),
        VehicleKind::Trailer => (3.66, 1.595),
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
    #[allow(dead_code)]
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
        paint: mat(paint, 0.32, 0.0, LinearRgba::BLACK),
        paint2: mat(paint2, 0.45, 0.10, LinearRgba::BLACK),
        glass: mat(Color::srgb(0.035, 0.06, 0.09), 0.06, 0.0, LinearRgba::rgb(0.01, 0.03, 0.06)),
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
    // Exterior only (v0.3.5): the cabin spawns its own slimmer
    // mirrors pushed to the frame edges; these big housings used
    // to block both sides of the first-person view.
    for side in [-1.0f32, 1.0] {
        bx_ext(parent, meshes, Vec3::new(0.05, 0.05, arm),
           Vec3::new(x, y + 0.10, side * (half_w + arm * 0.5)), pal.trim.clone());
        bx_ext(parent, meshes, Vec3::new(0.07, 0.34, 0.16),
           Vec3::new(x, y, side * (half_w + arm)), pal.trim.clone());
        bx_ext(parent, meshes, Vec3::new(0.02, 0.30, 0.13),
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

/// Materials shared by the procedural cockpit (wheel / cluster / dash
/// trim). All plain PBR, no clearcoat, so the mobile thermal profile
/// is unchanged; emissive is kept low so ACES does not blow out.
#[derive(Clone)]
struct CabinMats {
    leather: Handle<StandardMaterial>,
    leather_dark: Handle<StandardMaterial>,
    carbon: Handle<StandardMaterial>,
    chrome: Handle<StandardMaterial>,
    accent: Handle<StandardMaterial>,
    stitch: Handle<StandardMaterial>,
    mirror: Handle<StandardMaterial>,
    screen: Handle<StandardMaterial>,
    dial_face: Handle<StandardMaterial>,
    tick: Handle<StandardMaterial>,
    needle: Handle<StandardMaterial>,
    button: Handle<StandardMaterial>,
    button_glow: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
}

fn cabin_mats(
    assets: &AssetServer,
    materials: &mut Assets<StandardMaterial>,
    kind: VehicleKind,
) -> CabinMats {
    // Real CC0 leather PBR (Poly Haven "Fabric Leather 01", cropped /
    // desaturated / 512px for the mobile budget; see assets/CREDITS.md)
    // so dash, doors, seats and wheel rim carry a leather grain
    // instead of flat colour. Reflectance is kept low on matte cabin
    // surfaces: the default 0.5 turned dial faces and the hub into
    // broad grey env-map blobs in v0.3.2 screenshots.
    let leather_tex = |path: &'static str, srgb: bool| {
        use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
        assets
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    address_mode_w: ImageAddressMode::Repeat,
                    ..default()
                });
            })
            .load(path)
    };
    let diff = leather_tex("textures/leather_diff.jpg", true);
    let nor = leather_tex("textures/leather_nor_gl.jpg", false);
    let rough = leather_tex("textures/leather_rough.jpg", false);
    let leather_mat = |materials: &mut Assets<StandardMaterial>, tint: Color, rough_f: f32| {
        materials.add(StandardMaterial {
            base_color: tint,
            emissive: LinearRgba::rgb(0.014, 0.014, 0.018),
            base_color_texture: Some(diff.clone()),
            normal_map_texture: Some(nor.clone()),
            metallic_roughness_texture: Some(rough.clone()),
            perceptual_roughness: rough_f,
            metallic: 0.0,
            reflectance: 0.22,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::new(3.0, 3.0)),
            ..default()
        })
    };
    let leather = leather_mat(materials, Color::srgb(0.62, 0.62, 0.68), 0.82);
    let leather_dark = leather_mat(materials, Color::srgb(0.38, 0.38, 0.43), 0.9);
    let mut mat = |base: Color, roughness: f32, metallic: f32, emissive: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: base,
            perceptual_roughness: roughness,
            metallic,
            reflectance: if metallic > 0.5 { 0.9 } else { 0.18 },
            emissive,
            ..default()
        })
    };
    // Stitching / accent colour per vehicle: sport red sedan, silver
    // SUV, muted grey bus, amber trailer truck.
    let (stitch, accent) = match kind {
        VehicleKind::SedanRwd => (
            mat(Color::srgb(0.55, 0.04, 0.05), 0.6, 0.0, LinearRgba::rgb(0.25, 0.01, 0.01)),
            mat(Color::srgb(0.42, 0.05, 0.07), 0.45, 0.2, LinearRgba::rgb(0.06, 0.0, 0.0)),
        ),
        VehicleKind::SuvAwd => (
            mat(Color::srgb(0.65, 0.68, 0.72), 0.6, 0.0, LinearRgba::rgb(0.05, 0.05, 0.06)),
            mat(Color::srgb(0.10, 0.22, 0.42), 0.45, 0.2, LinearRgba::rgb(0.0, 0.02, 0.06)),
        ),
        VehicleKind::Bus => (
            mat(Color::srgb(0.30, 0.31, 0.33), 0.7, 0.0, LinearRgba::BLACK),
            mat(Color::srgb(0.85, 0.62, 0.05), 0.55, 0.1, LinearRgba::rgb(0.05, 0.03, 0.0)),
        ),
        _ => (
            mat(Color::srgb(0.60, 0.36, 0.05), 0.6, 0.0, LinearRgba::rgb(0.08, 0.04, 0.0)),
            mat(Color::srgb(0.45, 0.28, 0.04), 0.5, 0.15, LinearRgba::rgb(0.04, 0.02, 0.0)),
        ),
    };
    CabinMats {
        leather,
        leather_dark,
        carbon: mat(Color::srgb(0.045, 0.048, 0.058), 0.38, 0.55, LinearRgba::rgb(0.008, 0.008, 0.012)),
        chrome: mat(Color::srgb(0.62, 0.65, 0.70), 0.24, 0.92, LinearRgba::rgb(0.055, 0.058, 0.065)),
        accent,
        stitch,
        mirror: mat(
            Color::srgb(0.05, 0.08, 0.12),
            0.12,
            0.0,
            LinearRgba::rgb(0.01, 0.025, 0.05),
        ),
        screen: mat(
            Color::srgb(0.010, 0.016, 0.028),
            0.32,
            0.0,
            LinearRgba::rgb(0.0, 0.030, 0.080),
        ),
        dial_face: mat(
            Color::srgb(0.012, 0.020, 0.036),
            0.92,
            0.0,
            LinearRgba::rgb(0.004, 0.014, 0.030),
        ),
        tick: mat(
            Color::srgb(0.85, 0.90, 0.95),
            0.5,
            0.0,
            LinearRgba::rgb(0.85, 0.95, 1.05),
        ),
        needle: mat(
            Color::srgb(0.75, 0.06, 0.05),
            0.4,
            0.0,
            LinearRgba::rgb(0.95, 0.05, 0.02),
        ),
        button: mat(Color::srgb(0.025, 0.027, 0.035), 0.45, 0.3, LinearRgba::BLACK),
        button_glow: mat(
            Color::srgb(0.35, 0.75, 0.95),
            0.4,
            0.0,
            LinearRgba::rgb(0.10, 0.45, 0.70),
        ),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgba(0.55, 0.70, 0.88, 0.07),
            perceptual_roughness: 0.06,
            metallic: 0.0,
            reflectance: 0.9,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    }
}

/// Cylinder segment between two points (rim arcs, spokes).
fn seg(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    a: Vec3,
    b: Vec3,
    radius: f32,
    material: Handle<StandardMaterial>,
) {
    let dir = b - a;
    let len = dir.length().max(0.001);
    parent.spawn((
        Mesh3d(meshes.add(Cylinder::new(radius, len * 1.04).mesh().resolution(10))),
        MeshMaterial3d(material),
        Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len)),
    ));
}

/// Box stretched between two points in the wheel plane (tapered-look
/// spokes): length along the segment, `width` across, `thick` in X.
fn spoke(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    a: Vec3,
    b: Vec3,
    width: f32,
    thick: f32,
    material: Handle<StandardMaterial>,
) {
    let dir = b - a;
    let len = dir.length().max(0.001);
    parent.spawn((
        Mesh3d(meshes.add(Cuboid::new(thick, len * 1.02, width))),
        MeshMaterial3d(material),
        Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len)),
    ));
}

fn cbox(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    size: Vec3,
    pos: Vec3,
    rot: Quat,
    material: Handle<StandardMaterial>,
) {
    parent.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos).with_rotation(rot),
    ));
}

/// cbox with a Z rotation (dash/pillar rake), for cabin dressing.
fn cbox_rot(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    size: Vec3,
    pos: Vec3,
    rot_z: f32,
    material: Handle<StandardMaterial>,
) {
    cbox(parent, meshes, size, pos, Quat::from_rotation_z(rot_z), material);
}

/// Per-vehicle steering-wheel style (v0.3.1 cockpit redesign).
struct WheelStyle {
    radius: f32,
    rim_tube: f32,
    /// Bottom of the rim is squashed to this fraction of the radius
    /// (flat-bottom sport wheel); 1.0 = round.
    flat_bottom: f32,
    /// 3 = sport three-spoke, 2 = bus/truck two-spoke.
    spokes: u8,
    paddles: bool,
    buttons: bool,
    stitching: bool,
    carbon_top: bool,
    /// Column tilt (rotation about Z; negative = top away from driver).
    tilt: f32,
}

/// Cockpit wheel rim radius per vehicle (for framing tests).
#[allow(dead_code)]
pub fn cockpit_wheel_radius(kind: VehicleKind) -> f32 {
    wheel_style(kind).radius
}

/// Column tilt per vehicle (for framing tests).
#[allow(dead_code)]
pub fn cockpit_wheel_tilt(kind: VehicleKind) -> f32 {
    wheel_style(kind).tilt
}

fn wheel_style(kind: VehicleKind) -> WheelStyle {
    match kind {
        VehicleKind::SedanRwd => WheelStyle {
            radius: 0.160,
            rim_tube: 0.0215,
            flat_bottom: 0.76,
            spokes: 3,
            paddles: true,
            buttons: true,
            stitching: true,
            carbon_top: true,
            tilt: -0.20,
        },
        VehicleKind::SuvAwd => WheelStyle {
            radius: 0.172,
            rim_tube: 0.026,
            flat_bottom: 0.88,
            spokes: 3,
            paddles: true,
            buttons: true,
            stitching: true,
            carbon_top: false,
            tilt: -0.22,
        },
        VehicleKind::VanFwd => WheelStyle {
            radius: 0.178,
            rim_tube: 0.024,
            flat_bottom: 0.92,
            spokes: 3,
            paddles: false,
            buttons: true,
            stitching: false,
            carbon_top: false,
            tilt: -0.24,
        },
        VehicleKind::Bus => WheelStyle {
            radius: 0.190,
            rim_tube: 0.0160,
            flat_bottom: 1.0,
            spokes: 2,
            paddles: false,
            buttons: false,
            stitching: false,
            carbon_top: false,
            tilt: -0.30,
        },
        VehicleKind::Trailer => WheelStyle {
            radius: 0.200,
            rim_tube: 0.023,
            flat_bottom: 0.96,
            spokes: 2,
            paddles: false,
            buttons: true,
            stitching: true,
            carbon_top: false,
            tilt: -0.28,
        },
    }
}

/// Point on the rim centreline. Angle 0 = top centre, positive toward
/// the driver's right (+Z). Flat-bottom squash applied below centre.
fn rim_point(style: &WheelStyle, angle: f32) -> Vec3 {
    let r = style.radius;
    let mut y = r * angle.cos();
    let z = r * angle.sin();
    let floor = -r * style.flat_bottom;
    if y < floor {
        y = floor + (y - floor) * 0.20;
    }
    Vec3::new(0.0, y, z)
}

/// Build the detailed procedural steering wheel under `parent` at
/// `pos` (car space). The wheel entity carries `CockpitWheel` and is
/// spun about its column axis by the touch-wheel angle in main; at 0
/// degrees the spokes are level. Composition follows the cockpit
/// reference art: large rim framing the cluster, thick leather grip
/// with thumb bulges, shaped spokes, padded hub with emblem, spoke
/// buttons and (sedan/SUV) paddle shifters behind the rim.
fn spawn_steering_wheel(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    mats: &CabinMats,
    kind: VehicleKind,
    pos: Vec3,
) {
    let style = wheel_style(kind);
    let r = style.radius;
    parent
        .spawn((
            CockpitWheel { tilt: style.tilt },
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_z(style.tilt)),
            Visibility::default(),
        ))
        .with_children(|w| {
            // Rim: segmented tube along the shaped centreline so the
            // flat bottom and 10-and-2 grip bulges read as a real
            // sport wheel instead of a plain torus "donut".
            const SEGS: usize = 44;
            for i in 0..SEGS {
                let a0 = i as f32 * std::f32::consts::TAU / SEGS as f32;
                let a1 = (i + 1) as f32 * std::f32::consts::TAU / SEGS as f32;
                let mid = (a0 + a1) * 0.5;
                // Grip bulges at 10 and 2 o'clock (angle ~ +/-0.95).
                let bulge = |c: f32| (-((mid - c).powi(2)) / 0.10).exp();
                let tube = style.rim_tube
                    * (1.0 + 0.22 * (bulge(0.95) + bulge(-0.95) + bulge(std::f32::consts::TAU - 0.95)));
                let material = if style.carbon_top && (mid < 0.55 || mid > std::f32::consts::TAU - 0.55) {
                    mats.carbon.clone()
                } else {
                    mats.leather.clone()
                };
                seg(w, meshes, rim_point(&style, a0), rim_point(&style, a1), tube, material);
            }
            // Contrast stitching dashes on the driver face of the rim.
            if style.stitching {
                for i in 0..28 {
                    let a = i as f32 * std::f32::consts::TAU / 28.0;
                    if a > 2.55 && a < 3.75 {
                        continue; // flat-bottom section: no stitch row
                    }
                    let p = rim_point(&style, a);
                    cbox(
                        w,
                        meshes,
                        Vec3::new(0.004, 0.017, 0.0045),
                        Vec3::new(-style.rim_tube * 0.94, p.y, p.z),
                        Quat::from_rotation_x(a + std::f32::consts::FRAC_PI_2),
                        mats.stitch.clone(),
                    );
                }
                // Centre stripe at 12 o'clock.
                cbox(
                    w,
                    meshes,
                    Vec3::new(style.rim_tube * 2.15, 0.020, 0.011),
                    Vec3::new(0.0, r, 0.0),
                    Quat::IDENTITY,
                    mats.accent.clone(),
                );
            }
            // Paddle shifters behind the rim (fixed to the wheel so
            // they travel with it, like column paddles read in game).
            if style.paddles {
                for side in [-1.0f32, 1.0] {
                    cbox(
                        w,
                        meshes,
                        Vec3::new(0.010, r * 0.46, r * 0.21),
                        Vec3::new(0.052, r * 0.16, side * r * 0.80),
                        Quat::from_rotation_x(side * 0.18),
                        mats.carbon.clone(),
                    );
                    // + / - marking in accent on the paddle face.
                    cbox(
                        w,
                        meshes,
                        Vec3::new(0.004, 0.006, r * 0.11),
                        Vec3::new(0.045, r * 0.30, side * r * 0.80),
                        Quat::IDENTITY,
                        mats.button_glow.clone(),
                    );
                    if side > 0.0 {
                        cbox(
                            w,
                            meshes,
                            Vec3::new(0.004, r * 0.11, 0.006),
                            Vec3::new(0.045, r * 0.30, side * r * 0.80),
                            Quat::IDENTITY,
                            mats.button_glow.clone(),
                        );
                    }
                }
            }
            // Spokes: shaped arms from hub to rim, slightly dished
            // (hub toward the driver). Level at 0 degrees.
            let hub_r = r * 0.36;
            if style.spokes == 3 {
                for side in [-1.0f32, 1.0] {
                    // Main horizontal arm + lower brace = sculpted look.
                    spoke(
                        w,
                        meshes,
                        Vec3::new(-0.018, -r * 0.04, side * hub_r * 0.55),
                        Vec3::new(0.0, -r * 0.10, side * r * 0.94),
                        r * 0.30,
                        0.034,
                        mats.leather.clone(),
                    );
                    spoke(
                        w,
                        meshes,
                        Vec3::new(-0.014, -r * 0.30, side * hub_r * 0.45),
                        Vec3::new(0.0, -r * 0.16, side * r * 0.90),
                        r * 0.16,
                        0.028,
                        mats.carbon.clone(),
                    );
                    // Chrome trim line along the arm.
                    spoke(
                        w,
                        meshes,
                        Vec3::new(-0.038, -r * 0.20, side * hub_r * 0.60),
                        Vec3::new(-0.030, -r * 0.24, side * r * 0.88),
                        0.008,
                        0.006,
                        mats.chrome.clone(),
                    );
                }
                // Bottom spoke with carbon insert + accent badge.
                spoke(
                    w,
                    meshes,
                    Vec3::new(-0.016, -hub_r * 0.55, 0.0),
                    Vec3::new(0.0, -r * style.flat_bottom * 0.98, 0.0),
                    r * 0.26,
                    0.032,
                    mats.leather.clone(),
                );
                cbox(
                    w,
                    meshes,
                    Vec3::new(0.008, r * 0.30, r * 0.13),
                    Vec3::new(-0.034, -r * 0.58, 0.0),
                    Quat::IDENTITY,
                    mats.carbon.clone(),
                );
                cbox(
                    w,
                    meshes,
                    Vec3::new(0.006, r * 0.09, r * 0.16),
                    Vec3::new(-0.040, -r * 0.70, 0.0),
                    Quat::IDENTITY,
                    mats.accent.clone(),
                );
            } else {
                // Bus / truck: two broad, slightly drooped spokes.
                for side in [-1.0f32, 1.0] {
                    spoke(
                        w,
                        meshes,
                        Vec3::new(-0.012, -r * 0.02, side * hub_r * 0.50),
                        Vec3::new(0.0, -r * 0.22, side * r * 0.95),
                        r * 0.34,
                        0.038,
                        mats.leather.clone(),
                    );
                }
            }
            // Spoke button pods with backlit dots.
            if style.buttons {
                for side in [-1.0f32, 1.0] {
                    cbox(
                        w,
                        meshes,
                        Vec3::new(0.016, r * 0.30, r * 0.34),
                        Vec3::new(-0.042, -r * 0.10, side * r * 0.58),
                        Quat::from_rotation_x(side * -0.06),
                        mats.button.clone(),
                    );
                    for i in 0..3 {
                        cbox(
                            w,
                            meshes,
                            Vec3::new(0.005, 0.009, 0.009),
                            Vec3::new(
                                -0.052,
                                -r * 0.10 + (i as f32 - 1.0) * r * 0.11,
                                side * r * 0.58,
                            ),
                            Quat::IDENTITY,
                            mats.button_glow.clone(),
                        );
                    }
                }
            }
            // Hub: padded airbag cover (scaled sphere) over a
            // cylinder boss, chrome ring and winged emblem.
            w.spawn((
                Mesh3d(meshes.add(Cylinder::new(hub_r, 0.075).mesh().resolution(24))),
                MeshMaterial3d(mats.leather_dark.clone()),
                Transform::from_xyz(0.012, 0.0, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
            w.spawn((
                Mesh3d(meshes.add(Sphere::new(hub_r).mesh().ico(3).unwrap())),
                MeshMaterial3d(mats.leather.clone()),
                Transform::from_xyz(-0.026, 0.0, 0.0)
                    .with_scale(Vec3::new(0.42, 0.88, 1.05)),
            ));
            w.spawn((
                Mesh3d(meshes.add(Torus::new(0.007, hub_r * 0.60))),
                MeshMaterial3d(mats.chrome.clone()),
                Transform::from_xyz(-0.058, 0.0, 0.0)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            ));
            // Winged emblem: centre disc + swept wings.
            w.spawn((
                Mesh3d(meshes.add(Cylinder::new(hub_r * 0.26, 0.010).mesh().resolution(20))),
                MeshMaterial3d(mats.chrome.clone()),
                Transform::from_xyz(-0.062, 0.0, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
            for side in [-1.0f32, 1.0] {
                cbox(
                    w,
                    meshes,
                    Vec3::new(0.006, 0.011, hub_r * 0.78),
                    Vec3::new(-0.060, hub_r * 0.05, side * hub_r * 0.52),
                    Quat::from_rotation_x(side * 0.22),
                    mats.chrome.clone(),
                );
            }
        });
}

/// Instrument cluster behind the wheel: dark digital panel, two
/// ringed dials with tick marks and LIVE needles (speed / rpm, driven
/// in main), a centre readout bar and a shift-light strip. This
/// replaces the static "0" cluster texture the sedan GLB shipped.
fn spawn_cluster(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    mats: &CabinMats,
    pos: Vec3,
    width: f32,
    speed_max_kmh: f32,
    rpm_max: f32,
) {
    // v0.3.3 recessed cluster: a shallow panel tilted back under a
    // low cowl brow that continues the dash pad, instead of the
    // tall free-standing binnacle box that blocked the road.
    let height = width * 0.34;
    let dial_r = height * 0.42;
    parent
        .spawn((
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_z(-0.14)),
            Visibility::default(),
        ))
        .with_children(|c| {
            // Recess surround + screen, flush with the dash face.
            cbox(
                c,
                meshes,
                Vec3::new(0.045, height * 1.08, width * 1.06),
                Vec3::new(0.016, 0.0, 0.0),
                Quat::IDENTITY,
                mats.leather_dark.clone(),
            );
            cbox(
                c,
                meshes,
                Vec3::new(0.016, height, width),
                Vec3::new(-0.010, 0.0, 0.0),
                Quat::IDENTITY,
                mats.screen.clone(),
            );
            // Cowl brow: sloped lip over the panel at dash-top level,
            // with a stitch line along its front edge.
            cbox(
                c,
                meshes,
                Vec3::new(0.17, 0.020, width * 1.10),
                Vec3::new(-0.020, height * 0.57, 0.0),
                Quat::from_rotation_z(0.10),
                mats.leather.clone(),
            );
            cbox(
                c,
                meshes,
                Vec3::new(0.006, 0.005, width * 1.02),
                Vec3::new(-0.098, height * 0.52, 0.0),
                Quat::IDENTITY,
                mats.stitch.clone(),
            );
            // Side cheeks closing the recess into the dash.
            for side in [-1.0f32, 1.0] {
                cbox(
                    c,
                    meshes,
                    Vec3::new(0.10, height * 1.02, 0.018),
                    Vec3::new(-0.010, 0.0, side * width * 0.545),
                    Quat::from_rotation_y(side * 0.35),
                    mats.leather_dark.clone(),
                );
            }
            for (side, rpm, max) in [(-1.0f32, false, speed_max_kmh), (1.0, true, rpm_max)] {
                let centre = Vec3::new(-0.024, -height * 0.02, side * width * 0.27);
                // Dial face + chrome ring.
                c.spawn((
                    Mesh3d(meshes.add(Cylinder::new(dial_r, 0.010).mesh().resolution(28))),
                    MeshMaterial3d(mats.dial_face.clone()),
                    Transform::from_translation(centre)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
                c.spawn((
                    Mesh3d(meshes.add(Torus::new(0.0045, dial_r))),
                    MeshMaterial3d(mats.chrome.clone()),
                    Transform::from_translation(centre + Vec3::new(-0.007, 0.0, 0.0))
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                ));
                // Ticks: 250-degree sweep, 0 at lower-left.
                for i in 0..=10 {
                    let frac = i as f32 / 10.0;
                    let ang = (-125.0 + 250.0 * frac).to_radians();
                    let dir = Vec3::new(0.0, ang.cos(), ang.sin());
                    let major = i % 5 == 0;
                    cbox(
                        c,
                        meshes,
                        Vec3::new(0.004, dial_r * if major { 0.20 } else { 0.12 }, 0.004),
                        centre + Vec3::new(-0.009, 0.0, 0.0) + dir * dial_r * 0.86,
                        Quat::from_rotation_x(ang),
                        if rpm && frac > 0.8 {
                            mats.needle.clone()
                        } else {
                            mats.tick.clone()
                        },
                    );
                }
                // Live needle (pivot entity; main rotates it).
                c.spawn((
                    ClusterNeedle { rpm, max },
                    Transform::from_translation(centre + Vec3::new(-0.014, 0.0, 0.0)),
                    Visibility::default(),
                ))
                .with_children(|n| {
                    cbox(
                        n,
                        meshes,
                        Vec3::new(0.006, dial_r * 0.82, 0.011),
                        Vec3::new(0.0, dial_r * 0.34, 0.0),
                        Quat::IDENTITY,
                        mats.needle.clone(),
                    );
                });
                // Needle hub cap.
                c.spawn((
                    Mesh3d(meshes.add(Cylinder::new(dial_r * 0.14, 0.010).mesh().resolution(16))),
                    MeshMaterial3d(mats.chrome.clone()),
                    Transform::from_translation(centre + Vec3::new(-0.016, 0.0, 0.0))
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
            }
            // Centre digital readout bar + shift-light strip.
            cbox(
                c,
                meshes,
                Vec3::new(0.006, height * 0.20, width * 0.16),
                Vec3::new(-0.022, -height * 0.08, 0.0),
                Quat::IDENTITY,
                mats.button_glow.clone(),
            );
            for i in 0..5 {
                cbox(
                    c,
                    meshes,
                    Vec3::new(0.005, 0.010, width * 0.045),
                    Vec3::new(-0.022, height * 0.38, (i as f32 - 2.0) * width * 0.07),
                    Quat::IDENTITY,
                    if i < 3 { mats.button_glow.clone() } else { mats.needle.clone() },
                );
            }
        });
}

/// Cabin dimensions per vehicle: `(dash_x, dash pad centre y,
/// cabin half width, roof y, header x, centre-stack z, passenger
/// seat z or None)`. Split out of `spawn_cabin` so the framing
/// tests can assert sightlines against the real numbers.
pub fn cabin_dims(kind: VehicleKind) -> (f32, f32, f32, f32, f32, f32, Option<f32>) {
    // v0.3.5 open cockpit (Bennett: "아직도 잠겨있네"): the
    // headliner/header/visor/rear-view-mirror are no longer
    // spawned at all (see spawn_cabin), the dash pad drops
    // 0.11-0.18 m, and roof_y/header_x now only set where the
    // slim A-pillars exit the top of the frame -- raised and
    // pushed forward so no band crosses the windshield.
    match kind {
        VehicleKind::SedanRwd => (1.24, 0.710, 0.80, 1.95, 0.77, 0.40, Some(0.44)),
        VehicleKind::SuvAwd => (1.34, 0.965, 0.90, 2.32, 0.87, 0.22, Some(0.42)),
        VehicleKind::VanFwd => (1.52, 1.055, 0.92, 2.38, 1.19, 0.24, Some(0.44)),
        VehicleKind::Bus => (5.50, 1.655, 1.18, 3.35, 5.14, 0.34, None),
        VehicleKind::Trailer => (3.44, 1.570, 1.16, 3.40, 3.11, 0.28, Some(0.48)),
    }
}

/// A-pillar placement per vehicle: `(base_x, |z|, section_z)`.
/// v0.3.5: slim section pushed outside the cabin half width to
/// the extreme frame edges on every vehicle.
pub fn a_pillar(kind: VehicleKind) -> (f32, f32, f32) {
    let (dash_x, _dash_y, half_w, ..) = cabin_dims(kind);
    (dash_x + 0.22, half_w + 0.10, 0.028)
}

/// First-person cabin dressing per vehicle: slim A-pillars,
/// mirrors, door cards, seats, console, lowered dash with the
/// live instrument cluster and the detailed procedural steering
/// wheel. Visible only in first person.
///
/// v0.3.5 (Bennett: "아직도 잠겨있네", wheel "반신욕"): NO
/// headliner, header beam, sun visors, rear-view mirror, window
/// rails or B-pillars are spawned -- the top of the frame is
/// open road/sky on every vehicle, like the reference cockpit
/// art where the road owns the upper two thirds. The dash pad
/// drops, the eye rises, FOV widens to 65 degrees, A-pillars
/// slim to 0.028 m at the body edge, and the modeled wheel
/// moves forward/up so its whole rim clears the dash.
pub fn spawn_cabin(
    commands: &mut Commands,
    scene_root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    kind: VehicleKind,
) {
    let mats = cabin_mats(assets, materials, kind);
    let eye = eye_point(kind);
    let driver_z = eye.z;
    let (wheel_pos, cluster_pos, cluster_w, speed_max, rpm_max) = cockpit_layout(kind);
    let (dash_x, dash_y, half_w, roof_y, header_x, screen_z, seat_z) = cabin_dims(kind);
    let bus = kind == VehicleKind::Bus;

    commands
        .spawn((ChildOf(scene_root), CabinRoot, Transform::default(), Visibility::Hidden))
        .with_children(|parent| {

            // v0.3.5: no roof panel, headliner, header beam,
            // overhead console or rear-view mirror -- nothing
            // crosses the top of the windshield.

            // Two-tier dash: sloped soft-touch pad (front edge low),
            // recessed face, knee bolster, floor.
            // Dash pad in segments with an open cluster bay in front
            // of the driver: a full-width pad occludes the recessed
            // dials from the eye point.
            let bay_half = cluster_w * 0.62;
            for (z0, z1) in [
                (-half_w + 0.02, driver_z - bay_half),
                (driver_z + bay_half, half_w - 0.02),
            ] {
                if z1 - z0 > 0.05 {
                    cbox_rot(
                        parent,
                        meshes,
                        Vec3::new(0.36, 0.06, z1 - z0),
                        Vec3::new(dash_x + 0.04, dash_y, (z0 + z1) * 0.5),
                        -0.05,
                        mats.leather.clone(),
                    );
                }
            }
            // Bay floor: front strip only, under the cowl brow.
            cbox_rot(
                parent,
                meshes,
                Vec3::new(0.18, 0.05, bay_half * 2.0),
                Vec3::new(dash_x + 0.13, dash_y - 0.01, driver_z),
                -0.05,
                mats.leather.clone(),
            );
            cbox_rot(parent, meshes, 
                Vec3::new(0.26, 0.50, half_w * 2.0 - 0.10),
                Vec3::new(dash_x - 0.10, dash_y - 0.28, 0.0),
                0.0,
                mats.leather.clone(),
            );
            cbox_rot(parent, meshes, 
                Vec3::new(0.20, 0.34, half_w * 2.0 - 0.16),
                Vec3::new(dash_x - 0.16, dash_y - 0.66, 0.0),
                0.0,
                mats.leather_dark.clone(),
            );
            cbox_rot(parent, meshes, 
                Vec3::new(2.0, 0.04, half_w * 2.0 - 0.05),
                Vec3::new(eye.x + 0.35, dash_y - 0.86, 0.0),
                0.0,
                mats.leather_dark.clone(),
            );
            // Stitch row along the pad's front edge.
            let mut z = -half_w + 0.14;
            while z < half_w - 0.12 {
                cbox_rot(parent, meshes, 
                    Vec3::new(0.006, 0.004, 0.028),
                    Vec3::new(dash_x - 0.20, dash_y + 0.012, z),
                    0.0,
                    mats.stitch.clone(),
                );
                z += 0.055;
            }
            // Ambient strip + chrome line across the dash face.
            cbox_rot(parent, meshes, 
                Vec3::new(0.012, 0.008, half_w * 2.0 - 0.24),
                Vec3::new(dash_x - 0.235, dash_y - 0.09, 0.0),
                0.0,
                mats.button_glow.clone(),
            );
            cbox_rot(parent, meshes, 
                Vec3::new(0.012, 0.007, half_w * 2.0 - 0.20),
                Vec3::new(dash_x - 0.235, dash_y - 0.125, 0.0),
                0.0,
                mats.chrome.clone(),
            );
            // Centre stack: flush screen, button row, twin knobs.
            cbox_rot(parent, meshes, 
                Vec3::new(0.05, 0.36, 0.36),
                Vec3::new(dash_x - 0.20, dash_y - 0.25, screen_z),
                0.0,
                mats.leather_dark.clone(),
            );
            cbox_rot(parent, meshes, 
                Vec3::new(0.018, 0.16, 0.30),
                Vec3::new(dash_x - 0.228, dash_y - 0.11, screen_z),
                0.10,
                mats.screen.clone(),
            );
            for i in 0..4 {
                cbox_rot(parent, meshes, 
                    Vec3::new(0.008, 0.012, 0.045),
                    Vec3::new(
                        dash_x - 0.23,
                        dash_y - 0.24,
                        screen_z + (i as f32 - 1.5) * 0.07,
                    ),
                    0.0,
                    mats.button_glow.clone(),
                );
            }
            for side in [-1.0f32, 1.0] {
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.028, 0.025).mesh().resolution(18))),
                    MeshMaterial3d(mats.chrome.clone()),
                    Transform::from_translation(Vec3::new(
                        dash_x - 0.235,
                        dash_y - 0.34,
                        screen_z + side * 0.11,
                    ))
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
                // Air vents at the dash ends.
                cbox_rot(parent, meshes, 
                    Vec3::new(0.03, 0.075, 0.22),
                    Vec3::new(dash_x - 0.21, dash_y - 0.05, side * (half_w - 0.27)),
                    0.0,
                    mats.leather_dark.clone(),
                );
                for i in 0..3 {
                    cbox_rot(parent, meshes, 
                        Vec3::new(0.008, 0.006, 0.20),
                        Vec3::new(
                            dash_x - 0.228,
                            dash_y - 0.072 + i as f32 * 0.022,
                            side * (half_w - 0.27),
                        ),
                        0.0,
                        mats.chrome.clone(),
                    );
                }
            }
            // Glovebox shut line (passenger side).
            cbox_rot(parent, meshes, 
                Vec3::new(0.008, 0.006, 0.52),
                Vec3::new(dash_x - 0.235, dash_y - 0.20, half_w - 0.42),
                0.0,
                mats.leather_dark.clone(),
            );

            for side in [-1.0f32, 1.0] {
                // A-pillar: slim section raked from the dash
                // front corner up/out of the top of the frame
                // (v0.3.5, all vehicles). No sun visor.
                let (pillar_base_x, pillar_z, pillar_section_z) = a_pillar(kind);
                let a = Vec3::new(pillar_base_x, dash_y + 0.02, side * pillar_z);
                let top = Vec3::new(header_x, roof_y, side * pillar_z);
                let d = top - a;
                let len = d.length();
                cbox_rot(parent, meshes,
                    Vec3::new(0.026, len, pillar_section_z),
                    (a + top) * 0.5,
                    -(d.x / len).asin(),
                    mats.leather.clone(),
                );
                // Door card with sill at dash height, armrest,
                // chrome pull, speaker, window rail and B-pillar.
                cbox_rot(parent, meshes, 
                    Vec3::new(1.65, 0.50, 0.055),
                    Vec3::new(eye.x + 0.12, dash_y - 0.29, side * (half_w - 0.01)),
                    0.0,
                    mats.leather.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(1.65, 0.025, 0.075),
                    Vec3::new(eye.x + 0.12, dash_y - 0.035, side * (half_w - 0.01)),
                    0.0,
                    mats.leather_dark.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.85, 0.055, 0.10),
                    Vec3::new(eye.x + 0.02, dash_y - 0.25, side * (half_w - 0.075)),
                    0.0,
                    mats.leather_dark.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.80, 0.006, 0.006),
                    Vec3::new(eye.x + 0.02, dash_y - 0.215, side * (half_w - 0.045)),
                    0.0,
                    mats.stitch.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.22, 0.022, 0.028),
                    Vec3::new(eye.x + 0.44, dash_y - 0.14, side * (half_w - 0.055)),
                    0.0,
                    mats.chrome.clone(),
                );
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.085, 0.02).mesh().resolution(20))),
                    MeshMaterial3d(mats.leather_dark.clone()),
                    Transform::from_translation(Vec3::new(
                        eye.x + 0.64,
                        dash_y - 0.47,
                        side * (half_w - 0.045),
                    ))
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
                // Side mirror on a short arm at the A-pillar base;
                // bus gets the tall truck mirror.
                let (mh, my) = if bus { (0.22, dash_y + 0.34) } else { (0.09, dash_y + 0.10) };
                cbox_rot(parent, meshes,
                    Vec3::new(0.035, 0.03, 0.12),
                    Vec3::new(dash_x + 0.02, my + mh * 0.4, side * (half_w + 0.08)),
                    0.0,
                    mats.leather_dark.clone(),
                );
                cbox_rot(parent, meshes,
                    Vec3::new(0.045, mh, 0.14),
                    Vec3::new(dash_x + 0.04, my, side * (half_w + 0.15)),
                    0.0,
                    mats.leather_dark.clone(),
                );
                cbox_rot(parent, meshes,
                    Vec3::new(0.015, mh - 0.02, 0.12),
                    Vec3::new(dash_x + 0.01, my, side * (half_w + 0.15)),
                    0.0,
                    mats.mirror.clone(),
                );
            }

            // Passenger seat + centre console fill the right side
            // (bus: yellow grab pole + switch bank instead, per the
            // reference bus cockpit).
            if let Some(sz) = seat_z {
                cbox_rot(parent, meshes, 
                    Vec3::new(0.52, 0.13, 0.52),
                    Vec3::new(eye.x + 0.04, dash_y - 0.47, sz),
                    0.0,
                    mats.leather.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.14, 0.62, 0.52),
                    Vec3::new(eye.x - 0.28, dash_y - 0.15, sz),
                    0.16,
                    mats.leather.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.11, 0.16, 0.26),
                    Vec3::new(eye.x - 0.38, dash_y + 0.16, sz),
                    0.16,
                    mats.leather_dark.clone(),
                );
                for off in [-0.16f32, 0.16] {
                    cbox_rot(parent, meshes, 
                        Vec3::new(0.006, 0.50, 0.006),
                        Vec3::new(eye.x - 0.195, dash_y - 0.15, sz + off),
                        0.16,
                        mats.stitch.clone(),
                    );
                }
                let console_z = (driver_z + sz) * 0.5;
                cbox_rot(parent, meshes, 
                    Vec3::new(0.80, 0.20, 0.26),
                    Vec3::new(eye.x + 0.28, dash_y - 0.43, console_z),
                    0.0,
                    mats.leather_dark.clone(),
                );
                cbox_rot(parent, meshes, 
                    Vec3::new(0.44, 0.07, 0.24),
                    Vec3::new(eye.x + 0.02, dash_y - 0.30, console_z),
                    0.0,
                    mats.leather.clone(),
                );
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.014, 0.11).mesh().resolution(10))),
                    MeshMaterial3d(mats.chrome.clone()),
                    Transform::from_translation(Vec3::new(
                        eye.x + 0.54,
                        dash_y - 0.29,
                        console_z,
                    ))
                    .with_rotation(Quat::from_rotation_z(-0.25)),
                ));
                parent.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.032).mesh().ico(2).unwrap())),
                    MeshMaterial3d(mats.leather_dark.clone()),
                    Transform::from_translation(Vec3::new(
                        eye.x + 0.555,
                        dash_y - 0.235,
                        console_z,
                    )),
                ));
            }
            if bus {
                // Yellow vertical grab pole by the front door and a
                // switch bank left of the cluster (reference art).
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.022, roof_y - dash_y + 0.5).mesh().resolution(12))),
                    MeshMaterial3d(mats.accent.clone()),
                    Transform::from_translation(Vec3::new(
                        dash_x - 0.28,
                        (dash_y + roof_y) * 0.5 - 0.1,
                        half_w - 0.16,
                    )),
                ));
                cbox_rot(parent, meshes, 
                    Vec3::new(0.035, 0.24, 0.32),
                    Vec3::new(cluster_pos.x - 0.03, cluster_pos.y, driver_z - 0.44),
                    -0.14,
                    mats.leather_dark.clone(),
                );
                for r in 0..3 {
                    for col in 0..4 {
                        cbox_rot(parent, meshes, 
                            Vec3::new(0.008, 0.032, 0.052),
                            Vec3::new(
                                cluster_pos.x - 0.055,
                                cluster_pos.y + 0.07 - r as f32 * 0.07,
                                driver_z - 0.44 + (col as f32 - 1.5) * 0.072,
                            ),
                            0.0,
                            if (r + col) % 3 == 0 {
                                mats.needle.clone()
                            } else {
                                mats.button_glow.clone()
                            },
                        );
                    }
                }
            }

            // Cluster pedestal: fills the bay between the lowered
            // dash pad and the raised cluster so it reads as a
            // binnacle housing, not a floating panel.
            cbox(
                parent,
                meshes,
                Vec3::new(0.20, (cluster_pos.y - dash_y + 0.10).max(0.08), cluster_w * 0.72),
                Vec3::new(cluster_pos.x + 0.04, (cluster_pos.y + dash_y) * 0.5 - 0.03, driver_z),
                Quat::IDENTITY,
                mats.leather_dark.clone(),
            );
            // Column shroud from dash to wheel centre.
            cbox(
                parent,
                meshes,
                Vec3::new(0.55, 0.075, 0.14),
                Vec3::new(wheel_pos.x + 0.26, wheel_pos.y - 0.01, driver_z),
                Quat::from_rotation_z(wheel_style(kind).tilt),
                mats.leather_dark.clone(),
            );
            spawn_cluster(parent, meshes, &mats, cluster_pos, cluster_w, speed_max, rpm_max);
            spawn_steering_wheel(parent, meshes, &mats, kind, wheel_pos);
        });
}


#[cfg(test)]
mod cockpit_framing_tests {
    use super::*;

    const KINDS: [VehicleKind; 5] = [
        VehicleKind::SedanRwd,
        VehicleKind::SuvAwd,
        VehicleKind::VanFwd,
        VehicleKind::Bus,
        VehicleKind::Trailer,
    ];

    /// Angle below the eye line (degrees) of a car-space point.
    fn below_eye_deg(kind: VehicleKind, point: Vec3) -> f32 {
        let eye = eye_point(kind);
        ((eye.y - point.y) / (point.x - eye.x)).atan().to_degrees()
    }

    #[test]
    fn rim_top_clears_the_road_vanishing_area() {
        for kind in KINDS {
            let (wheel, cluster, cluster_w, ..) = cockpit_layout(kind);
            let r = cockpit_wheel_radius(kind);
            let tilt = cockpit_wheel_tilt(kind);
            // Top of the tilted rim: centre + rotated (0, r).
            let rim_top = Vec3::new(wheel.x - r * tilt.sin(), wheel.y + r * tilt.cos(), wheel.z);
            let rim_deg = below_eye_deg(kind, rim_top);
            // v0.3.5: 7-10 deg below the eye line (was 8-13 in a
            // narrower 58 deg FOV): road vanishing area clear,
            // wheel still high enough to read as a wheel.
            assert!((6.5..=10.5).contains(&rim_deg), "{kind:?} rim top {rim_deg} deg");
            // Hub in frame (65 deg vertical FOV, ~0.9 deg pitch).
            let hub_deg = below_eye_deg(kind, wheel);
            assert!(hub_deg < 24.0, "{kind:?} hub {hub_deg} deg");
            // Cluster top stays at/below the rim-top sightline so
            // it never blocks the road, and the dials read through
            // the upper wheel opening (centre between rim top and
            // hub) on EVERY vehicle.
            let cluster_top = Vec3::new(
                cluster.x,
                cluster.y + cluster_w * 0.34 * 0.5 + 0.02,
                cluster.z,
            );
            let top_deg = below_eye_deg(kind, cluster_top);
            assert!(
                top_deg > rim_deg - 1.5,
                "{kind:?} cluster top {top_deg} deg vs rim top {rim_deg} deg"
            );
            let cluster_deg = below_eye_deg(kind, cluster);
            assert!(
                cluster_deg > rim_deg + 3.0 && cluster_deg < hub_deg + 1.0,
                "{kind:?} cluster {cluster_deg} rim {rim_deg} hub {hub_deg}"
            );
            assert!(cluster_w > 0.3 && cluster_w < 0.7, "{kind:?} cluster width {cluster_w}");
        }
    }

    #[test]
    fn whole_wheel_clears_the_dash() {
        // v0.3.5 (Bennett: "핸들이 반신욕"): the rim bottom must
        // be inside the frame AND at/above the dash-pad top, so
        // the whole rim + hub + spokes are visible, not sunk
        // into the dash. Flat-bottom squash per wheel style.
        for kind in KINDS {
            let (wheel, ..) = cockpit_layout(kind);
            let style = wheel_style(kind);
            let r_bot = style.radius * style.flat_bottom;
            let rim_bottom = Vec3::new(
                wheel.x + r_bot * style.tilt.sin(),
                wheel.y - r_bot * style.tilt.cos(),
                wheel.z,
            );
            let bot_deg = below_eye_deg(kind, rim_bottom);
            // Frame bottom is ~33.4 deg below the eye line
            // (65 deg FOV, ~0.9 deg down-pitch): keep margin.
            assert!(bot_deg <= 32.0, "{kind:?} rim bottom {bot_deg} deg");
            let (_dash_x, dash_y, ..) = cabin_dims(kind);
            assert!(
                rim_bottom.y >= dash_y - 0.01,
                "{kind:?} rim bottom y {} vs dash pad top {}",
                rim_bottom.y,
                dash_y + 0.03
            );
            // Column tilt toward the driver, spokes level at 0:
            // upright-ish rake, never the old bus-like -0.52.
            assert!(
                (-0.32..=-0.15).contains(&style.tilt),
                "{kind:?} tilt {}",
                style.tilt
            );
        }
    }

    #[test]
    fn windshield_band_is_open_on_every_vehicle() {
        // v0.3.5: no headliner/header is spawned; roof_y/header_x
        // only set where the slim A-pillars exit the frame. The
        // header sightline must be at/above the frame top
        // (~31.6 deg above the eye line at 65 deg FOV) and the
        // lowered dash top at least 17.5 deg below it, for a
        // windshield band of 50+ deg (v0.3.4 SUV threshold was
        // 34 deg, sedan was ~23 deg).
        for kind in KINDS {
            let eye = eye_point(kind);
            let (_dash_x, _dash_y, _half_w, roof_y, header_x, _screen_z, _seat_z) =
                cabin_dims(kind);
            let header_deg = ((roof_y - 0.0575 - eye.y) / (header_x - eye.x))
                .atan()
                .to_degrees();
            assert!(header_deg >= 32.0, "{kind:?} header {header_deg} deg above eye");
            let (dash_front_x, dash_top_y) = dash_top(kind);
            let dash_deg = below_eye_deg(kind, Vec3::new(dash_front_x, dash_top_y, eye.z));
            assert!(dash_deg >= 17.5, "{kind:?} dash top {dash_deg} deg below eye");
            assert!(
                header_deg + dash_deg >= 50.0,
                "{kind:?} windshield band {} deg",
                header_deg + dash_deg
            );
            // A-pillars: slim section outside the cabin half
            // width, base far enough out that the driver-side
            // pillar sits at the frame edge.
            let (base_x, pillar_z, section_z) = a_pillar(kind);
            let (_dx, _dy, half_w, ..) = cabin_dims(kind);
            assert!(section_z <= 0.030, "{kind:?} pillar section {section_z}");
            assert!(pillar_z >= half_w + 0.04, "{kind:?} pillar z {pillar_z}");
            let left_deg = ((pillar_z + eye.z).abs() / (base_x - eye.x))
                .atan()
                .to_degrees();
            assert!(left_deg >= 23.0, "{kind:?} left pillar {left_deg} deg off-axis");
        }
        assert!(COCKPIT_FOV_DEG >= 64.0, "cockpit FOV {COCKPIT_FOV_DEG}");
    }
}
