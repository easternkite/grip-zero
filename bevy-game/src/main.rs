//! GRIP ZERO desktop host: Bevy PBR scene driven by the four-wheel vehicle model in `physics.rs`.

#[path = "physics.rs"]
mod physics;

mod audio;
mod environment;
mod game_rules;
mod stage;
mod vehicle_visual;

use bevy::audio::AddAudioSource;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, ShadowFilteringMethod,
    Skybox, SpotLight,
};
use bevy::input::touch::Touches;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
#[cfg_attr(not(target_os = "android"), allow(unused_imports))]
use bevy::render::settings::{
    Backends, Gles3MinorVersion, RenderCreation, WgpuFeatures, WgpuLimits, WgpuSettings,
    WgpuSettingsPriority,
};
use bevy::render::RenderPlugin;
use bevy::window::{PresentMode, PrimaryWindow};
use std::collections::{HashMap, HashSet};
use physics::*;
use vehicle_visual::{
    CabinRoot, ClusterNeedle, CockpitWheel, ExteriorOnly, TrailerRoot, VisualWheel,
};

// Road length/width, surfaces, weather and objectives are stage
// data now (see stage.rs); nothing stage-specific is hardcoded here.
// The GLB's nose points along local +Z; rotate it onto the vehicle's
// forward axis (+X at heading 0) so the cockpit faces down the road.
const CAR_MODEL_YAW: f32 = std::f32::consts::FRAC_PI_2;

/// Mobile performance profile (Android/iOS): no TAA/bloom/clearcoat,
/// single 1024 shadow cascade, reduced environment density. The desktop
/// profile (TAA, bloom, 4096x4 cascades, clearcoat) compiled so many
/// heavy pipelines on first launch that the S25 Ultra ANR'd until the
/// driver cache warmed up.
const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
const LOW_POWER: bool = MOBILE || cfg!(target_arch = "wasm32");

/// Mobile thermal profile (v0.2.1). Sustained play on the S25 Ultra made
/// the phone extremely hot: the window used the default Fifo present mode
/// on a 120 Hz panel (up to 120 fps) and rendered the HDR PBR scene at
/// full QHD+ native resolution. Mobile now renders the 3D scene into a
/// scaled render target (upscaled by the UI camera, so HUD/touch stay at
/// native resolution), paces frames to 60 fps in game (30 fps in menus),
/// and steps the render scale down further under sustained load/heat soak.
const MOBILE_FPS_GAME: f32 = 60.0;
const MOBILE_FPS_MENU: f32 = 30.0;
/// Render-scale levels for the dynamic thermal scaler (index = level).
const MOBILE_RENDER_SCALES: [f32; 3] = [0.75, 0.65, 0.55];
/// Responsive UI design frame (v0.2.3). Every menu/HUD node is authored
/// in fixed design pixels that fit a 1280x720 frame (stage-select
/// 4x2 card grid 4*284+3*16=1184 wide, ~673 tall with header/footer;
/// result panel 472 wide, ~572 tall; pause/loading/countdown smaller).
/// Bevy's
/// `UiScale` is set to `min(window_w/1280, window_h/720)` so the design
/// space the UI lays out in (`window / ui_scale`) is always at least
/// 1280x720 -- wider on 19.5:9/21:9 phones, taller on 4:3 tablets --
/// and nothing can clip at any aspect ratio. Before this, menus used
/// raw fixed pixels: fine in the 1280x800 web embed, but a Galaxy
/// S25 Ultra reports only ~891x411 logical px (3120x1440 at ~3.5x
/// density), so the 1102px card row and ~572px result panel overflowed
/// on every side. Touch controls keep their approved on-screen size:
/// the HUD layout scale in design space times `ui_scale` equals the
/// old `min(w/1280, h/800)` factor exactly (see tests).
const UI_REF_W: f32 = 1280.0;
const UI_REF_H: f32 = 720.0;

fn ui_scale_for(window_w: f32, window_h: f32) -> f32 {
    if window_w <= 0.0 || window_h <= 0.0 {
        return 1.0;
    }
    (window_w / UI_REF_W).min(window_h / UI_REF_H)
}

/// Size of the design space UI nodes lay out in for this window.
fn design_size(window_w: f32, window_h: f32) -> Vec2 {
    let scale = ui_scale_for(window_w, window_h);
    Vec2::new(window_w / scale, window_h / scale)
}

/// Keep `UiScale` matched to the window; writes only on an actual
/// change so steady-state frames never trigger a UI relayout.
fn responsive_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut ui_scale: ResMut<bevy::ui::UiScale>,
) {
    let Ok(window) = windows.single() else { return };
    let wanted = ui_scale_for(window.width(), window.height());
    if (ui_scale.0 - wanted).abs() > 0.0005 {
        ui_scale.0 = wanted;
    }
}

/// Physics rate on mobile (desktop/web keep 240 Hz).
const MOBILE_PHYSICS_HZ: f32 = 120.0;
const DESKTOP_PHYSICS_HZ: f32 = 240.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Loading,
    StageSelect,
    Countdown,
    Playing,
    Paused,
    Finished,
}

/// Dynamic thermal scaler state (mobile only; inert elsewhere).
#[derive(Resource)]
struct Thermal {
    /// Current render-scale level into MOBILE_RENDER_SCALES.
    level: usize,
    /// Handle of the scaled 3D render target (mobile only).
    target: Option<Handle<Image>>,
    /// Size the render target was last resized to.
    target_size: UVec2,
    /// EMA of frame delta while playing (seconds).
    frame_ema: f32,
    /// EMA of frame-pacer sleep while playing (seconds); large sleep =
    /// plenty of headroom at the 60 fps cap.
    sleep_ema: f32,
    /// Seconds since the last level change (hysteresis).
    since_change: f32,
    /// Continuous-play heat-soak accumulator (seconds, decays in menus).
    heat: f32,
}

impl Default for Thermal {
    fn default() -> Self {
        Self {
            level: 0,
            target: None,
            target_size: UVec2::ZERO,
            frame_ema: 1.0 / 60.0,
            sleep_ema: 0.0,
            since_change: 0.0,
            heat: 0.0,
        }
    }
}

/// Frame pacer state: next frame deadline on the monotonic clock.
#[derive(Resource, Default)]
struct FramePacer {
    next_deadline: Option<std::time::Instant>,
    last_sleep: std::time::Duration,
}

#[derive(Resource)]
struct Flow {
    screen: Screen,
    stage: usize,
    /// Stage highlighted on the select grid (arrow keys move it
    /// without rebuilding the scene; Enter/tap starts it).
    selected: usize,
    /// Best stars earned per stage this session (card display).
    best_stars: Vec<u8>,
    countdown: f32,
    load_step: u8,
    load_frames: u32,
    car_loaded: bool,
    /// Staged scene build in progress (v0.3.2): target stage, current
    /// step, whether it is the initial load (touch UI + camera upgrade
    /// + stage select afterwards) vs a stage switch (countdown
    /// afterwards), and worst frame time seen during the build.
    build_stage: Option<usize>,
    build_step: u8,
    build_initial: bool,
    build_wait: u32,
    build_frames: u32,
    build_worst_frame_ms: f32,
    /// Stage whose scene (environment + vehicle + weather) is built.
    scene_stage: Option<usize>,
    /// Bumped on every scene rebuild; per-scene caches key on it.
    scene_generation: u64,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            screen: Screen::Loading,
            stage: 0,
            selected: 0,
            best_stars: vec![0; stage::catalog().len()],
            countdown: 0.0,
            load_step: 0,
            load_frames: 0,
            car_loaded: false,
            build_stage: None,
            build_step: 0,
            build_initial: false,
            build_wait: 0,
            build_frames: 0,
            build_worst_frame_ms: 0.0,
            scene_stage: None,
            scene_generation: 0,
        }
    }
}

/// Live stage scene: root entity (despawned wholesale on a stage
/// switch), the road centreline gameplay poses from, and the
/// mesh/material assets created for this scene (removed on rebuild
/// so repeated switching does not leak assets).
#[derive(Resource, Default)]
struct SceneState {
    root: Option<Entity>,
    road: Option<environment::RoadCenterline>,
    /// Environment builder between staged build steps.
    env_builder: Option<environment::EnvironmentBuilder>,
    mesh_ids: Vec<bevy::asset::AssetId<Mesh>>,
    material_ids: Vec<bevy::asset::AssetId<StandardMaterial>>,
    pre_mesh_ids: Vec<bevy::asset::AssetId<Mesh>>,
    pre_material_ids: Vec<bevy::asset::AssetId<StandardMaterial>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    Running,
    Cleared(u8),
    Crashed,
    /// Stage time limit reached (시간 초과).
    TimedOut,
    /// Stopped / spun out / sustained wrong-way (주행 불가).
    Stuck,
}

#[derive(Resource)]
struct Game {
    /// The stage definition being driven; every course/surface/
    /// objective value comes from it.
    stage: stage::StageDef,
    vehicle: Vehicle,
    outcome: Outcome,
    elapsed: f32,
    /// Damage touches (rail episodes + slow cone hits); mirrored from
    /// `damage` for HUD / stars / audio. MAX_RAIL_TOUCHES ends the run.
    rail_touches: u32,
    damage: game_rules::DamageTracker,
    stuck: game_rules::StuckTracker,
    /// Hard stage time limit (game_rules::timeout_s).
    timeout_s: f32,
    top_speed_kmh: f32,
    peak_slip_deg: f32,
    cones: Vec<(f32, f32)>,
    hit_cones: Vec<bool>,
    chase_cam: bool,
    /// Accumulated road-wheel spin angle for procedural wheels.
    wheel_spin: f32,
}

impl Game {
    fn new(stage_index: usize) -> Self {
        let stage = stage::catalog()[stage_index].clone();
        let spec = stage
            .vehicle_spec()
            .expect("Game is only built for a playable stage");
        let cones: Vec<(f32, f32)> =
            stage.cones.iter().map(|cone| (cone.s, cone.lateral)).collect();
        let start = stage.start;
        let timeout_s = game_rules::timeout_s(stage.objective.as_ref(), stage.finish_s());
        Self {
            vehicle: Vehicle::new(
                spec,
                start.s,
                start.lateral,
                start.heading_deg.to_radians(),
                start.speed_mps,
            ),
            stage,
            outcome: Outcome::Running,
            elapsed: 0.0,
            rail_touches: 0,
            damage: game_rules::DamageTracker::default(),
            stuck: game_rules::StuckTracker::default(),
            timeout_s,
            top_speed_kmh: 0.0,
            peak_slip_deg: 0.0,
            hit_cones: vec![false; cones.len()],
            cones,
            chase_cam: true,
            wheel_spin: 0.0,
        }
    }
}

#[derive(Component)]
struct CarRoot;
#[derive(Component)]
struct CarTilt;
#[derive(Component)]
struct ConeVisual;
#[derive(Component)]
struct BannerText;
#[derive(Component)]
struct MainCamera;
#[derive(Component)]
struct CarBody;


/// Android render-backend profile (v0.3.4, Galaxy S10+ fix).
///
/// Root cause on Bennett's Galaxy S10+ (SM-G975N, Android 12,
/// Exynos 9820 / Mali-G76, Vulkan 1.1, Mali driver r32/r38 class):
/// the game was Vulkan-only. Bevy/wgpu does not compile the GLES
/// backend in by default (`bevy_render` enables vulkan/dx12/metal
/// only), and `WgpuSettings` defaulted to
/// `WgpuSettingsPriority::Functionality`, i.e. Bevy requested EVERY
/// feature and the full limits of the adapter. On a 2019 Mali
/// Vulkan driver that combination (all-features device + PBR
/// storage-buffer/compute pipelines + HDR/skybox formats) dies
/// during renderer/device/pipeline bring-up -- before any UI can
/// present -- so the phone shows a black screen / crash instead
/// of the loading screen. minSdk (26) and the arm64 ABI were
/// never the problem: Android 12 installs and launches fine.
///
/// Fix: probe the Vulkan adapter before Bevy creates its device.
/// Modern phones keep the exact v0.3.3 Vulkan profile (with GL
/// now compiled in as an automatic fallback if the Vulkan
/// adapter/surface is unavailable). Old GPUs -- Bifrost Mali
/// (G51/G52/G71/G72/G76) on a pre-r48 driver, Adreno <= 640, an
/// adapter with too few storage buffers for PBR, or no Vulkan
/// adapter at all -- get the GLES 3.0 downlevel profile: the
/// same `downlevel_webgl2_defaults` limits and uniform-buffer
/// PBR path the shipping WebGL2 build already exercises, with
/// the texture-dimension limit raised so a 3040x1440 panel and
/// the 0.75x render target fit. Thermal profile (60 fps cap,
/// 0.75 render scale + scaler) and HUD/touch are untouched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
enum RenderProfile {
    /// v0.3.3 behaviour (desktop/web/iOS, modern Android Vulkan).
    Standard,
    /// Android GLES 3.0 downlevel profile for old GPUs.
    LegacyGles,
}

/// What the Android pre-flight probe learned about the Vulkan
/// adapter (kept platform-independent so the decision is unit
/// tested on the desktop).
#[derive(Clone, Debug)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct AdapterProbe {
    name: String,
    driver_info: String,
    max_texture_dimension_2d: u32,
    max_storage_buffers_per_shader_stage: u32,
}

/// Mali driver release ("v1.r38p1-..." -> 38), same parse Bevy
/// itself uses to filter old Mali drivers out of GPU
/// preprocessing (`bevy_render::get_mali_driver_version`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn mali_driver_release(driver_info: &str) -> Option<u32> {
    let start = driver_info.find("v1.r")? + 4;
    let rest = &driver_info[start..];
    let end = rest.find('p')?;
    rest[..end].parse().ok()
}

/// GPU model number after a marker, e.g. ("Mali-G76", "Mali-G")
/// -> 76, ("Adreno (TM) 640", "Adreno") -> 640.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn gpu_model(name: &str, marker: &str) -> Option<u32> {
    let start = name.find(marker)? + marker.len();
    let digits: String = name[start..]
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// Decide the Android profile from the Vulkan probe. `None`
/// (no Vulkan adapter) always falls back to GLES.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn android_render_profile(probe: Option<&AdapterProbe>) -> (RenderProfile, &'static str) {
    let Some(probe) = probe else {
        return (RenderProfile::LegacyGles, "no Vulkan adapter");
    };
    // Bifrost-era Mali (Galaxy S8-S10 / Note8-Note10 class) on an
    // old driver: Vulkan 1.1 only, and Bevy already distrusts
    // Mali drivers < r48 for GPU preprocessing. Valhall Mali
    // (G57/G68/G77/G78/G710...) is not matched by this list.
    if let Some(model) = gpu_model(&probe.name, "Mali-G") {
        if matches!(model, 51 | 52 | 71 | 72 | 76)
            && mali_driver_release(&probe.driver_info).is_none_or(|r| r < 48)
        {
            return (RenderProfile::LegacyGles, "old Bifrost Mali Vulkan driver");
        }
    }
    // Snapdragon 845/855-era Adreno: Vulkan 1.1, same risk class.
    if let Some(model) = gpu_model(&probe.name, "Adreno") {
        if model <= 640 {
            return (RenderProfile::LegacyGles, "old Adreno Vulkan driver");
        }
    }
    // Bevy PBR's mesh-view bind group needs several fragment
    // storage buffers; below that the uniform-buffer downlevel
    // path (storage buffers = 0) is the one that runs.
    if probe.max_storage_buffers_per_shader_stage < 5 {
        return (RenderProfile::LegacyGles, "too few storage buffers for PBR");
    }
    (RenderProfile::Standard, "modern Vulkan adapter")
}

/// GLES 3.0 downlevel limits, with the texture-dimension cap
/// raised from the WebGL2 default (2048) so phone panels wider
/// than 2048 px (S10+ 3040, render target 2280 at 0.75x) fit.
/// Clamped to what the probed GPU reports, floor 4096 (the
/// GLES 3.1 guaranteed minimum; every GLES3 phone in scope
/// reports at least that).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn legacy_gles_limits(probe: Option<&AdapterProbe>) -> WgpuLimits {
    let texture_dim = probe
        .map(|p| p.max_texture_dimension_2d.clamp(4096, 8192))
        .unwrap_or(4096);
    WgpuLimits {
        max_texture_dimension_1d: texture_dim,
        max_texture_dimension_2d: texture_dim,
        ..WgpuLimits::downlevel_webgl2_defaults()
    }
}

/// Probe the Vulkan adapter (Android only). Enumerating adapters
/// loads the Vulkan driver but creates no surface/device, so it
/// cannot disturb the window Bevy is about to create; the probe
/// instance is dropped before the app starts.
#[cfg(target_os = "android")]
fn probe_vulkan_adapter() -> Option<AdapterProbe> {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Wake};
    struct Park;
    impl Wake for Park {
        fn wake(self: std::sync::Arc<Self>) {}
    }
    // wgpu's native enumerate_adapters future resolves without
    // an executor; poll it to completion with a no-op waker.
    fn block_on<F: Future>(future: F) -> F::Output {
        let waker = std::task::Waker::from(std::sync::Arc::new(Park));
        let mut cx = Context::from_waker(&waker);
        let mut future = pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                Poll::Ready(value) => return value,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let adapter = adapters.into_iter().next()?;
    let info = adapter.get_info();
    let limits = adapter.limits();
    eprintln!(
        "grip-zero: Vulkan probe: {} driver={} driver_info={} max_texture_2d={} max_storage_buffers={}",
        info.name,
        info.driver,
        info.driver_info,
        limits.max_texture_dimension_2d,
        limits.max_storage_buffers_per_shader_stage
    );
    Some(AdapterProbe {
        name: info.name,
        driver_info: info.driver_info,
        max_texture_dimension_2d: limits.max_texture_dimension_2d,
        max_storage_buffers_per_shader_stage: limits.max_storage_buffers_per_shader_stage,
    })
}

/// Build the RenderPlugin for this device. Non-Android keeps
/// Bevy's defaults exactly; Android probes and picks Vulkan
/// (standard) or GLES 3.0 downlevel (legacy). The
/// GRIP_ZERO_RENDER_BACKEND=gles|vulkan env override exists for
/// desktop-side testing of the decision path.
fn render_plugin() -> RenderPlugin {
    #[cfg(target_os = "android")]
    {
        let probe = probe_vulkan_adapter();
        let (mut profile, reason) = android_render_profile(probe.as_ref());
        match std::env::var("GRIP_ZERO_RENDER_BACKEND").as_deref() {
            Ok("gles") => profile = RenderProfile::LegacyGles,
            Ok("vulkan") => profile = RenderProfile::Standard,
            _ => {}
        }
        eprintln!("grip-zero: render profile {profile:?} ({reason})");
        let settings = match profile {
            RenderProfile::Standard => WgpuSettings {
                // Vulkan first (wgpu sorts the integrated Vulkan
                // adapter ahead of the GL "Other" adapter); GL is
                // only the automatic fallback if Vulkan adapter/
                // surface creation is unavailable on the device.
                backends: Some(Backends::VULKAN | Backends::GL),
                ..default()
            },
            RenderProfile::LegacyGles => {
                let limits = legacy_gles_limits(probe.as_ref());
                WgpuSettings {
                    backends: Some(Backends::GL),
                    priority: WgpuSettingsPriority::WebGL2,
                    // No optional features: the downlevel PBR
                    // path must not enable anything the old
                    // driver only pretends to support. (The
                    // default TEXTURE_ADAPTER_SPECIFIC_FORMAT_
                    // FEATURES force-enable is part of what we
                    // are avoiding on these drivers.)
                    features: WgpuFeatures::empty(),
                    limits: limits.clone(),
                    constrained_limits: Some(limits),
                    // ES 3.0 context: exactly the WebGL2 feature
                    // set the shipping web build runs on, no
                    // GLES 3.1 compute/storage paths.
                    gles3_minor_version: Gles3MinorVersion::Version0,
                    ..default()
                }
            }
        };
        RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(settings)),
            ..default()
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        RenderPlugin::default()
    }
}

#[bevy_main]
fn main() {
    // Log panics to stderr (logcat on Android) before dying, so
    // a device-specific renderer failure leaves evidence instead
    // of a silent black screen.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("grip-zero: panic: {info}");
    }));
    App::new()
        .add_plugins(DefaultPlugins.set(render_plugin()).set(WindowPlugin {
            primary_window: Some(Window {
                title: "GRIP ZERO - Bevy PBR".into(),
                resolution: (1280, 800).into(),
                // Web: fill the embed / phone-browser viewport instead
                // of a fixed 1280x800 canvas in the top-left corner, so
                // the responsive UI scale sees the real aspect ratio.
                // No effect on native platforms.
                fit_canvas_to_parent: true,
                // Explicit vsync; on mobile the frame pacer additionally
                // caps rendering to 60 fps so a 120 Hz panel does not
                // double GPU work (and heat) for no gameplay benefit.
                present_mode: PresentMode::Fifo,
                // iOS: borderless fullscreen landscape game surface, no
                // status bar / home indicator (orientation itself is locked
                // to landscape in ios/GripZero/Info.plist).
                #[cfg(target_os = "ios")]
                mode: bevy::window::WindowMode::BorderlessFullscreen(
                    bevy::window::MonitorSelection::Primary,
                ),
                #[cfg(target_os = "ios")]
                resizable: false,
                #[cfg(target_os = "ios")]
                prefers_home_indicator_hidden: true,
                #[cfg(target_os = "ios")]
                prefers_status_bar_hidden: true,
                #[cfg(target_os = "ios")]
                preferred_screen_edges_deferring_system_gestures:
                    bevy::window::ScreenEdge::Bottom,
                ..default()
            }),
            ..default()
        }))
        // Synthesized PCM audio (src/audio.rs); no decoder features.
        .add_audio_source::<audio::PcmSource>()
        // Scene lighting comes from the initial stage's weather data
        // (stage 1's daytime values reproduce the original look).
        .insert_resource(ClearColor({
            let c = stage::initial_stage().weather.clear_color_srgb;
            Color::srgb(c[0], c[1], c[2])
        }))
        .insert_resource(GlobalAmbientLight {
            color: {
                let c = stage::initial_stage().weather.ambient_color_srgb;
                Color::srgb(c[0], c[1], c[2])
            },
            brightness: stage::initial_stage().weather.ambient_brightness,
            ..default()
        })
        .insert_resource(DirectionalLightShadowMap {
            size: if MOBILE { 1024 } else if cfg!(target_arch = "wasm32") { 2048 } else { 4096 },
        })
        .insert_resource(Game::new(0))
        .insert_resource(audio::AudioState::default())
        .insert_resource(TouchState::default())
        .insert_resource(Flow::default())
        .insert_resource(Thermal::default())
        .insert_resource(FramePacer::default())
        .insert_resource(SceneState::default())
        .add_systems(Startup, setup)
        // Pace first so the sleep is counted in the frame delta and the
        // GPU gets a real idle gap every frame on mobile.
        .add_systems(First, pace_frame)
        .add_systems(Update, (responsive_ui_scale, scene_build_step, style_car_materials, menu_input, menu_tap_input, touch_input, input_and_physics, audio::audio_system, sync_car, sync_steering_wheel, chase_camera, sync_car_visibility, layout_touch_ui, update_hud, restart_keys, sync_menu_ui, thermal_scaler).chain())
        .run();
}

/// World pose of the vehicle from course coordinates: centreline
/// frame at `s`, lateral offset (physics +y = left = environment
/// -lateral), yaw = tangent yaw + heading-relative-to-tangent, pitch
/// from the centreline grade. Returns (position, yaw, pitch, banking).
fn road_pose(
    scene: &SceneState,
    s: f32,
    lateral: f32,
    heading: f32,
) -> (Vec3, f32, f32, f32) {
    match &scene.road {
        Some(road) => {
            let frame = road.frame(s);
            let pitch = frame
                .tangent
                .y
                .atan2((frame.tangent.x * frame.tangent.x + frame.tangent.z * frame.tangent.z).sqrt());
            (
                road.point(s, -lateral, 0.02),
                frame.yaw + heading,
                pitch,
                frame.banking_deg,
            )
        }
        None => (Vec3::new(s, 0.02, -lateral), heading, 0.0, 0.0),
    }
}

fn yaw_pitch_quat(yaw: f32, pitch: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch)
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>, mut thermal: ResMut<Thermal>) {
    // Frame one must be cheap and present immediately: a plain camera and
    // the loading UI only. The environment, car, HDRI skybox and touch
    // overlay spawn over the following frames in `scene_build_step`, so
    // first-launch shader/pipeline compilation and asset loading are
    // spread out instead of blocking the main thread into an ANR
    // (observed on Galaxy S25 Ultra: partial render + repeated
    // "not responding" dialogs until the driver cache warmed up).
    let mut camera = commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Transform::from_xyz(-10.0, 4.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y),
        MainCamera,
    ));
    if MOBILE {
        // Render the 3D scene at MOBILE_RENDER_SCALES[0] of native
        // resolution into an image; a fullscreen UI image node upscales
        // it while HUD/menus/touch stay native and crisp. The target is
        // resized to the real surface size by `thermal_scaler` once the
        // window reports it (the startup size is a placeholder).
        use bevy::render::render_resource::{
            Extent3d, TextureDimension, TextureFormat, TextureUsages,
        };
        let size = Extent3d { width: 1280, height: 720, depth_or_array_layers: 1 };
        let mut image = Image::new_fill(
            size,
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let handle = images.add(image);
        camera.insert(bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget {
            handle: handle.clone(),
            scale_factor: 1.0,
        }));
        thermal.target = Some(handle.clone());
        thermal.target_size = UVec2::new(size.width, size.height);
        // UI camera: native resolution, draws the upscaled scene image
        // plus all HUD/menu UI. It must not clear (the image covers the
        // screen) and is the default UI camera so picking targets it.
        commands.spawn((
            Camera2d,
            Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
            Msaa::Off,
            bevy::ui::IsDefaultUiCamera,
        ));
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            ImageNode { image: handle, image_mode: NodeImageMode::Stretch, ..default() },
            GlobalZIndex(-10),
        ));
    }
    spawn_menu_ui(&mut commands, &assets);
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(56.0), ..default() },
        TextColor(Color::srgb(1.0, 0.9, 0.3)),
        Node { position_type: PositionType::Absolute, left: Val::Percent(32.0), top: Val::Percent(36.0), ..default() },
        GlobalZIndex(20),
        BannerText,
    ));
}

/// Cap the frame rate on mobile by sleeping until the next frame
/// deadline at the start of the frame. 60 fps while driving/countdown,
/// 30 fps in menus/pause/results so the phone cools between rounds.
/// Desktop/web are untouched (vsync only).
fn pace_frame(flow: Res<Flow>, mut pacer: ResMut<FramePacer>) {
    if !MOBILE {
        return;
    }
    let fps = if matches!(flow.screen, Screen::Playing | Screen::Countdown) {
        MOBILE_FPS_GAME
    } else {
        MOBILE_FPS_MENU
    };
    let period = std::time::Duration::from_secs_f32(1.0 / fps);
    let now = std::time::Instant::now();
    pacer.last_sleep = std::time::Duration::ZERO;
    if let Some(deadline) = pacer.next_deadline {
        if deadline > now {
            let sleep = deadline - now;
            // Sleep most of the gap; a short final spin would burn the
            // CPU power we are trying to save, and Fifo vsync absorbs
            // the sub-millisecond wake jitter.
            std::thread::sleep(sleep);
            pacer.last_sleep = sleep;
        }
    }
    let start = std::time::Instant::now();
    // Advance from the previous deadline to keep a steady cadence, but
    // never try to catch up more than one period after a hitch.
    let next = match pacer.next_deadline {
        Some(deadline) if deadline + period > start => deadline + period,
        _ => start + period,
    };
    pacer.next_deadline = Some(next);
}

/// Keep the mobile render target at window_physical * current scale and
/// adapt the scale level to sustained load:
/// - step down if the frame EMA stays above ~18.5 ms while playing
///   (the GPU/CPU cannot hold 60 fps at the current scale),
/// - step down one level after ~4 minutes of continuous play (heat
///   soak: frame time can look fine while the phone still gets hot),
/// - step back up only with clear headroom (pacer sleeping > 4 ms on
///   average) and after a long cooldown, to avoid oscillation.
fn thermal_scaler(
    time: Res<Time>,
    flow: Res<Flow>,
    pacer: Res<FramePacer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut thermal: ResMut<Thermal>,
    mut images: ResMut<Assets<Image>>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
) {
    if !MOBILE {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    thermal.since_change += dt;
    if flow.screen == Screen::Playing {
        thermal.heat = (thermal.heat + dt).min(360.0);
        let alpha = (dt * 2.0).min(1.0);
        thermal.frame_ema += (time.delta_secs() - thermal.frame_ema) * alpha;
        thermal.sleep_ema += (pacer.last_sleep.as_secs_f32() - thermal.sleep_ema) * alpha;
    } else {
        // Menus run at 30 fps; let the soak accumulator cool off.
        thermal.heat = (thermal.heat - dt * 2.0).max(0.0);
    }

    let max_level = MOBILE_RENDER_SCALES.len() - 1;
    let mut level = thermal.level;
    if flow.screen == Screen::Playing && thermal.since_change > 2.0 {
        if thermal.frame_ema > 0.0185 && level < max_level {
            level += 1;
        } else if thermal.heat > 240.0 && level < 1 {
            level = 1;
        } else if thermal.heat < 60.0
            && thermal.sleep_ema > 0.004
            && thermal.since_change > 20.0
            && level > 0
        {
            level -= 1;
        }
    }
    if level != thermal.level {
        thermal.level = level;
        thermal.since_change = 0.0;
        thermal.frame_ema = 1.0 / MOBILE_FPS_GAME;
        info!(
            "grip-zero: thermal scaler level {} (render scale {:.2})",
            level, MOBILE_RENDER_SCALES[level]
        );
        // Deepest level also halves the shadow map; restoring is cheap
        // and only happens on a level change.
        let shadow_size = if level >= max_level { 512 } else { 1024 };
        if shadow_map.size != shadow_size {
            shadow_map.size = shadow_size;
        }
    }

    // Resize the render target to match the surface and current scale.
    let Some(handle) = thermal.target.clone() else { return };
    let Ok(window) = windows.single() else { return };
    let scale = MOBILE_RENDER_SCALES[thermal.level];
    let wanted = UVec2::new(
        ((window.physical_width() as f32 * scale) as u32).max(320),
        ((window.physical_height() as f32 * scale) as u32).max(240),
    );
    if wanted != thermal.target_size {
        if let Some(mut image) = images.get_mut(&handle) {
            image.resize(bevy::render::render_resource::Extent3d {
                width: wanted.x,
                height: wanted.y,
                depth_or_array_layers: 1,
            });
            thermal.target_size = wanted;
            info!("grip-zero: render target {}x{} (scale {:.2})", wanted.x, wanted.y, scale);
        }
    }
}

/// Snapshot mesh/material asset ids so the assets a scene creates can
/// be removed again when the scene is rebuilt.
fn capture_pre_assets(
    scene: &mut SceneState,
    meshes: &Assets<Mesh>,
    materials: &Assets<StandardMaterial>,
) {
    scene.pre_mesh_ids = meshes.iter().map(|(id, _)| id).collect();
    scene.pre_material_ids = materials.iter().map(|(id, _)| id).collect();
}

fn finish_asset_capture(
    scene: &mut SceneState,
    meshes: &Assets<Mesh>,
    materials: &Assets<StandardMaterial>,
) {
    // HashSet membership: the old Vec::contains scan was O(n^2) over
    // every mesh/material asset in the app on each scene build.
    let pre_meshes: HashSet<_> = scene.pre_mesh_ids.iter().copied().collect();
    let pre_materials: HashSet<_> = scene.pre_material_ids.iter().copied().collect();
    scene.mesh_ids = meshes
        .iter()
        .map(|(id, _)| id)
        .filter(|id| !pre_meshes.contains(id))
        .collect();
    scene.material_ids = materials
        .iter()
        .map(|(id, _)| id)
        .filter(|id| !pre_materials.contains(id))
        .collect();
    scene.pre_mesh_ids.clear();
    scene.pre_material_ids.clear();
}

/// Number of staged scene-build steps (see `scene_build_step`).
const BUILD_STEPS: u8 = 10;
/// Idle frames between build steps so the loading overlay presents
/// (and first-launch pipeline compilation is spread) between the
/// heavy spawns instead of stacking them back to back.
const BUILD_STEP_GAP_FRAMES: u32 = 1;

/// Staged scene build (v0.3.2 startup freeze fix), used for BOTH the
/// initial load and stage switches. Previously the whole stage scene
/// (environment ~1000 entities + vehicle + cabin + sun) spawned in
/// one frame -- step 0 of the old loading sequence, and synchronously
/// inside `rebuild_scene` on every stage switch -- which could block
/// the phone's main thread into a system-UI ANR at game start. Now
/// one bounded step runs per frame (with a gap frame between steps)
/// behind the loading overlay, and the countdown only starts once
/// the scene is ready:
///
/// 0 despawn old scene root        5 cones + gate + vehicle body
/// 1 drop old assets, new root +   6 cabin + trailer
///   environment builder           7 sun + weather/camera, asset capture
/// 2 environment: road/rails       8 touch UI (initial load only)
/// 3 environment: props            9 wait for the car GLB, then finish
/// 4 environment: backdrop
///
/// Worst frame time during the build is logged on completion.
#[allow(clippy::too_many_arguments)]
fn scene_build_step(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    game: Res<Game>,
    mut flow: ResMut<Flow>,
    mut scene: ResMut<SceneState>,
    cameras: Query<Entity, With<MainCamera>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    time: Res<Time>,
) {
    // Trigger: initial load, or a stage switch whose scene is stale.
    if flow.build_stage.is_none() {
        if flow.screen == Screen::Loading && flow.scene_stage.is_none() {
            flow.build_stage = Some(flow.stage);
            flow.build_initial = true;
        } else if flow.screen != Screen::Loading && flow.scene_stage != Some(flow.stage) {
            // Stage switch: show the loading overlay while rebuilding;
            // the countdown starts only after the scene is ready.
            flow.build_stage = Some(flow.stage);
            flow.build_initial = false;
            flow.screen = Screen::Loading;
        } else {
            return;
        }
        flow.build_step = 0;
        flow.build_wait = 0;
        flow.build_frames = 0;
        flow.build_worst_frame_ms = 0.0;
        flow.load_step = 0;
        flow.load_frames = 0;
        flow.car_loaded = false;
        info!(
            "grip-zero: scene build started for stage {} ({}){}",
            game.stage.id,
            game.stage.vehicle_label,
            if flow.build_initial { " [initial]" } else { "" }
        );
        return;
    }

    flow.build_frames += 1;
    flow.load_frames += 1;
    // Frame delta attributes the previous step's cost (plus render);
    // skip the first frames, whose delta predates the build.
    if flow.build_frames > 2 {
        let frame_ms = time.delta_secs() * 1000.0;
        if frame_ms > flow.build_worst_frame_ms {
            flow.build_worst_frame_ms = frame_ms;
        }
        if frame_ms > 50.0 {
            info!(
                "grip-zero: scene build slow frame {:.1} ms after step {}",
                frame_ms,
                flow.build_step.saturating_sub(1)
            );
        }
    }
    if flow.build_wait > 0 {
        flow.build_wait -= 1;
        return;
    }

    let root = scene.root;
    match flow.build_step {
        0 => {
            // Despawn the old scene wholesale (environment, vehicle,
            // cabin, trailer, sun).
            if let Some(old) = scene.root.take() {
                commands.entity(old).despawn();
            }
            scene.env_builder = None;
            scene.road = None;
            flow.scene_generation += 1;
        }
        1 => {
            // Drop the old scene's mesh/material assets so repeated
            // switching does not leak, then set up the new root and
            // environment builder (centerline only; props come later).
            for id in scene.mesh_ids.drain(..) {
                meshes.remove(id);
            }
            for id in scene.material_ids.drain(..) {
                materials.remove(id);
            }
            capture_pre_assets(&mut scene, &meshes, &materials);
            let root = commands
                .spawn((Transform::default(), Visibility::default()))
                .id();
            scene.root = Some(root);
            let builder = environment::EnvironmentBuilder::new(
                root,
                &game.stage,
                &environment::EnvironmentConfig {
                    density: if MOBILE {
                        0.55
                    } else if cfg!(target_arch = "wasm32") {
                        0.85
                    } else {
                        1.0
                    },
                },
            );
            scene.road = Some(builder.road().clone());
            scene.env_builder = Some(builder);
        }
        2 | 3 | 4 => {
            if let Some(builder) = &mut scene.env_builder {
                match flow.build_step {
                    2 => builder.spawn_road_phase(&mut commands, &assets, &mut meshes, &mut materials),
                    3 => builder.spawn_props_phase(&mut commands, &assets, &mut meshes, &mut materials),
                    _ => builder.spawn_backdrop_phase(&mut commands, &assets, &mut meshes, &mut materials),
                }
            }
            if flow.build_step == 4 {
                if let Some(builder) = scene.env_builder.take() {
                    scene.road = Some(builder.into_road());
                }
            }
        }
        5 => {
            if let (Some(root), Some(road)) = (root, &scene.road) {
                spawn_cones_gate_and_body(root, &mut commands, &assets, &mut meshes, &mut materials, &game, road);
            }
        }
        6 => {
            if let Some(root) = root {
                spawn_cabin_and_trailer(root, &mut commands, &assets, &mut meshes, &mut materials, &game);
            }
        }
        7 => {
            if let Some(root) = root {
                spawn_sun(root, &mut commands, &game);
            }
            if let Ok(camera) = cameras.single() {
                if flow.build_initial {
                    upgrade_camera(&mut commands, &assets, camera, &game.stage.weather);
                } else {
                    apply_weather(&mut commands, &assets, camera, &game.stage.weather, &mut clear, &mut ambient);
                }
            }
            finish_asset_capture(&mut scene, &meshes, &materials);
        }
        8 => {
            if flow.build_initial {
                spawn_touch_ui(&mut commands, &assets);
            }
        }
        _ => {
            // Wait for the sedan GLB (procedural vehicles flip
            // car_loaded immediately in style_car_materials), with a
            // generous cap so a failed asset load cannot hang startup.
            if !flow.car_loaded && flow.load_frames < 900 {
                return;
            }
            let stage = flow.build_stage.take().unwrap_or(flow.stage);
            flow.scene_stage = Some(stage);
            info!(
                "grip-zero: scene build complete for stage {} in {} frames, worst frame {:.1} ms",
                game.stage.id, flow.build_frames, flow.build_worst_frame_ms
            );
            if flow.build_initial {
                flow.screen = Screen::StageSelect;
                info!("grip-zero: loading complete, stage select");
            } else {
                // Countdown only now that the scene is ready.
                flow.countdown = 3.2;
                flow.screen = Screen::Countdown;
            }
            return;
        }
    }
    flow.build_step += 1;
    flow.load_step = flow.build_step.min(BUILD_STEPS - 1);
    flow.load_frames = 0;
    flow.build_wait = BUILD_STEP_GAP_FRAMES;
}

/// Apply a stage's weather/lighting to the persistent camera and
/// global light resources (the sun itself respawns with the scene).
fn apply_weather(
    commands: &mut Commands,
    assets: &AssetServer,
    camera: Entity,
    weather: &stage::WeatherDef,
    clear: &mut ClearColor,
    ambient: &mut GlobalAmbientLight,
) {
    let c = weather.clear_color_srgb;
    clear.0 = Color::srgb(c[0], c[1], c[2]);
    let a = weather.ambient_color_srgb;
    ambient.color = Color::srgb(a[0], a[1], a[2]);
    ambient.brightness = weather.ambient_brightness;
    commands.entity(camera).insert((
        Exposure { ev100: weather.exposure_ev100 },
        Skybox {
            image: Some(assets.load("environment_maps/sky_specular_rgb9e5.ktx2")),
            brightness: weather.skybox_brightness,
            ..default()
        },
        EnvironmentMapLight {
            diffuse_map: assets.load("environment_maps/sky_diffuse_rgb9e5.ktx2"),
            specular_map: assets.load("environment_maps/sky_specular_rgb9e5.ktx2"),
            intensity: weather.env_intensity,
            ..default()
        },
        DistanceFog {
            color: Color::linear_rgb(
                weather.fog_color_linear[0],
                weather.fog_color_linear[1],
                weather.fog_color_linear[2],
            ),
            falloff: FogFalloff::Exponential { density: weather.fog_density },
            ..default()
        },
    ));
}

/// Scene-build step 5: cones, finish gate, vehicle body (+ headlight
/// beam). Split from the cabin/sun spawns so no single frame builds
/// the whole vehicle (v0.3.2 staged build).
fn spawn_cones_gate_and_body(
    root: Entity,
    commands: &mut Commands,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    game: &Game,
    road: &environment::RoadCenterline,
) {
    // Traffic cones at their course (s, lateral) positions.
    let cone_mesh = meshes.add(Cone { radius: 0.35, height: 0.9 }.mesh().resolution(24));
    let cone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.32, 0.05),
        perceptual_roughness: 0.5,
        emissive: LinearRgba::rgb(60.0, 11.0, 0.0),
        ..default()
    });
    for (cs, clat) in &game.cones {
        commands.spawn((
            ChildOf(root),
            Mesh3d(cone_mesh.clone()),
            MeshMaterial3d(cone_mat.clone()),
            road.transform(*cs, -*clat, 0.45),
            ConeVisual,
        ));
    }

    // Finish gate across the road at finish_s.
    let gate_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 1.0, 0.5),
        emissive: LinearRgba::rgb(0.0, 4_000.0, 1_800.0),
        ..default()
    });
    commands.spawn((
        ChildOf(root),
        Mesh3d(meshes.add(Cuboid::new(
            0.4,
            0.4,
            game.stage.road_half_width_m() * 2.0 + 1.0,
        ))),
        MeshMaterial3d(gate_mat),
        road.transform(game.stage.finish_s(), 0.0, 5.5),
    ));

    // Vehicle body: sedan GLB, procedural bodies for the rest.
    let kind = game.stage.vehicle;
    commands
        .spawn((ChildOf(root), CarRoot, Transform::default(), Visibility::default()))
        .with_children(|parent| {
            parent
                .spawn((CarTilt, Transform::default(), Visibility::default()))
                .with_children(|tilt| {
                    if kind == stage::VehicleKind::SedanRwd {
                        tilt.spawn((
                            WorldAssetRoot(assets.load(
                                GltfAssetLabel::Scene(0).from_asset("models/car_concept.glb"),
                            )),
                            Transform::from_rotation(Quat::from_rotation_y(CAR_MODEL_YAW)),
                            CarBody,
                        ));
                    } else {
                        vehicle_visual::spawn_vehicle_body(
                            tilt,
                            meshes,
                            materials,
                            kind,
                            game.stage.weather.headlights,
                        );
                    }
                    // Headlight beam for stages whose weather runs
                    // headlights (night/blizzard/dusk): one shadowless
                    // spotlight at the front clip, aimed down the road.
                    // Lamp-lens emissive is handled per vehicle (GLB
                    // material restyle / procedural palette).
                    if game.stage.weather.headlights {
                        let pos = vehicle_visual::headlight_pose(kind);
                        tilt.spawn((
                            SpotLight {
                                color: Color::srgb(0.92, 0.96, 1.0),
                                intensity: 260_000.0,
                                range: 95.0,
                                inner_angle: 0.30,
                                outer_angle: 0.62,
                                shadow_maps_enabled: false,
                                ..default()
                            },
                            Transform::from_translation(pos).looking_at(
                                pos + Vec3::new(40.0, -3.2, 0.0),
                                Vec3::Y,
                            ),
                        ));
                    }
                });
        });

}

/// Scene-build step 6: first-person cabin dressing + semi-trailer.
fn spawn_cabin_and_trailer(
    root: Entity,
    commands: &mut Commands,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    game: &Game,
) {
    let kind = game.stage.vehicle;
    vehicle_visual::spawn_cabin(commands, root, assets, meshes, materials, kind);
    if kind == stage::VehicleKind::Trailer {
        vehicle_visual::spawn_trailer(
            commands,
            root,
            meshes,
            materials,
            game.stage.weather.headlights,
        );
    }
}

/// Scene-build step 7 (with weather/camera): the sun.
fn spawn_sun(root: Entity, commands: &mut Commands, game: &Game) {
    // Sun aligned with the HDRI sun; direction/intensity/colour are
    // the stage's weather data. Mobile gets a single 1024 cascade
    // with hardware filtering; desktop keeps 4096 x 4 Gaussian.
    let weather = &game.stage.weather;
    let sun_dir = Vec3::from_array(weather.sun_direction).normalize();
    commands.spawn((
        ChildOf(root),
        DirectionalLight {
            illuminance: weather.sun_illuminance,
            shadow_maps_enabled: true,
            color: Color::srgb(
                weather.sun_color_srgb[0],
                weather.sun_color_srgb[1],
                weather.sun_color_srgb[2],
            ),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: if LOW_POWER { 1 } else { 4 },
            minimum_distance: 0.5,
            maximum_distance: if MOBILE { 45.0 } else { 90.0 },
            first_cascade_far_bound: 18.0,
            overlap_proportion: 0.2,
        }
        .build(),
        Transform::from_translation(sun_dir * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Add the HDR/skybox/post stack to the plain startup camera once the
/// loading screen is already presenting. Mobile: FXAA only (no TAA, no
/// bloom — both were major first-launch pipeline-compile and per-frame
/// costs). Web: SMAA + bloom. Desktop: TAA + bloom.
fn upgrade_camera(commands: &mut Commands, assets: &AssetServer, camera: Entity, weather: &stage::WeatherDef) {
    let sky_diffuse = assets.load("environment_maps/sky_diffuse_rgb9e5.ktx2");
    let sky_specular = assets.load("environment_maps/sky_specular_rgb9e5.ktx2");
    let mut entity = commands.entity(camera);
    entity.insert((
        Hdr,
        Exposure { ev100: weather.exposure_ev100 },
        Tonemapping::AgX,
        if LOW_POWER { ShadowFilteringMethod::Hardware2x2 } else { ShadowFilteringMethod::Gaussian },
        Skybox {
            image: Some(sky_specular.clone()),
            brightness: weather.skybox_brightness,
            ..default()
        },
        EnvironmentMapLight {
            diffuse_map: sky_diffuse,
            specular_map: sky_specular,
            intensity: weather.env_intensity,
            ..default()
        },
        DistanceFog {
            color: Color::linear_rgb(
                weather.fog_color_linear[0],
                weather.fog_color_linear[1],
                weather.fog_color_linear[2],
            ),
            falloff: FogFalloff::Exponential { density: weather.fog_density },
            ..default()
        },
    ));
    if MOBILE {
        entity.insert(bevy::anti_alias::fxaa::Fxaa::default());
    } else {
        entity.insert(Bloom {
            intensity: 0.05,
            low_frequency_boost: 0.1,
            prefilter: BloomPrefilter { threshold: 1.2, threshold_softness: 0.3 },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        });
        #[cfg(target_arch = "wasm32")]
        entity.insert(bevy::anti_alias::smaa::Smaa::default());
        #[cfg(not(target_arch = "wasm32"))]
        entity.insert(bevy::anti_alias::taa::TemporalAntiAliasing::default());
    }
}

/// Restyle the GLB's shared materials once the scene has loaded: black
/// clearcoat paint (Grandeur-like gloss), dark tinted glass and leather-like
/// interior roughness. StandardMaterial does not retain GLB material names,
/// so materials are matched by their distinctive base colours / emissives.
fn style_car_materials(
    mut done_generation: Local<Option<u64>>,
    game: Res<Game>,
    mut flow: ResMut<Flow>,
    roots: Query<Entity, With<CarBody>>,
    children: Query<&Children>,
    mesh_materials: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if *done_generation == Some(flow.scene_generation) {
        return;
    }
    if game.stage.vehicle != stage::VehicleKind::SedanRwd {
        // Procedural bodies need no GLB material restyle.
        *done_generation = Some(flow.scene_generation);
        flow.car_loaded = true;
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
            material.clearcoat = if MOBILE { 0.0 } else { 1.0 };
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
            material.clearcoat = if MOBILE { 0.0 } else { 0.8 };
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
            material.clearcoat = if MOBILE { 0.0 } else { 1.0 };
            material.clearcoat_perceptual_roughness = 0.03;
            material.emissive = LinearRgba::BLACK;
        } else if emissive.blue > 0.9
            && (0.6..0.85).contains(&emissive.green)
            && (0.4..0.65).contains(&emissive.red)
        {
            // Headlight lens (GLB emissive 0.54/0.74/1.0): bright
            // when the stage weather runs headlights, dim glass in
            // daylight. The beam itself is the spotlight spawned in
            // spawn_car_and_lights.
            material.emissive = if game.stage.weather.headlights {
                LinearRgba::rgb(1_600.0, 1_750.0, 2_000.0)
            } else {
                LinearRgba::rgb(4.0, 5.0, 7.0)
            };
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
    *done_generation = Some(flow.scene_generation);
    flow.car_loaded = true;
}

fn input_and_physics(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    touch: Res<TouchState>,
    mut game: ResMut<Game>,
    mut flow: ResMut<Flow>,
) {
    if flow.screen != Screen::Playing {
        return;
    }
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

    // Per-wheel surface from the stage's mu map (split-mu strips
    // included) plus grade/banking/curvature profile: physics x is
    // course s, physics y is lateral, heading is relative to the
    // centreline tangent.
    {
        // Destructure so the closures can borrow the stage definition
        // while the vehicle steps mutably.
        let Game { stage: stage_def, vehicle, .. } = &mut *game;
        let stage_def: &stage::StageDef = stage_def;
        let course = stage_def.course.as_ref().expect("playable stage has a course");
        let surface_at = |s: f32, lateral: f32| stage_def.surface_at(s, lateral);
        let profile_at = |s: f32, _lateral: f32| course.profile_at(s);
        vehicle.step_course(
            controls,
            &surface_at,
            &profile_at,
            dt,
            if MOBILE { MOBILE_PHYSICS_HZ } else { DESKTOP_PHYSICS_HZ },
        );
    }
    game.wheel_spin += game.vehicle.vx / game.vehicle.spec.wheel_radius * dt;
    game.elapsed += dt;
    game.top_speed_kmh = game.top_speed_kmh.max(game.vehicle.speed_kmh());
    let slip = game.vehicle.body_slip_deg().abs();
    game.peak_slip_deg = game.peak_slip_deg.max(slip);

    // Run-ending rules (v0.3.2, game_rules): identical on every
    // stage. Hard rail impact ends the run at a clear threshold,
    // medium contacts count one damage touch per contact episode
    // (3 touches = wrecked), slow cone hits share the damage budget,
    // and stuck / spin-out / wrong-way / timeout guarantee every run
    // ends even without a crash.
    game.damage.tick(dt);
    let half_w = vehicle_visual::body_half_width(game.stage.vehicle);
    let limit = game.stage.road_half_width_m() - half_w;
    let trailer_lat = match (&game.vehicle.spec.trailer, &game.vehicle.trailer) {
        (Some(tspec), Some(tstate)) => {
            let psi = game.vehicle.heading + tstate.angle;
            Some(
                game.vehicle.y + tspec.hitch_x * game.vehicle.heading.sin()
                    - tspec.axle_from_hitch * psi.sin(),
            )
        }
        _ => None,
    };
    let rail_lat = [Some(game.vehicle.y), trailer_lat]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0);
    if rail_lat.abs() > limit {
        let side = rail_lat.signum();
        // Closing speed toward the rail and heading angle toward it.
        // Physics vy is the lateral velocity in course coordinates;
        // the trailer's swing adds lateral speed at the trailer axle
        // group, approximated from yaw rate + articulation.
        let mut closing = game.vehicle.vy * side;
        // Trailer axle group swinging into the rail closes faster
        // than the tractor's own lateral velocity: add the swing
        // rate at the axle group when the trailer is the contact.
        if let (Some(tspec), Some(tstate), Some(tlat)) =
            (&game.vehicle.spec.trailer, &game.vehicle.trailer, trailer_lat)
        {
            if tlat.abs() >= game.vehicle.y.abs() {
                let psi = game.vehicle.heading + tstate.angle;
                let trailer_vy = game.vehicle.vy
                    + tspec.hitch_x * game.vehicle.heading.cos() * game.vehicle.yaw_rate
                    - tspec.axle_from_hitch * psi.cos() * (game.vehicle.yaw_rate + tstate.yaw_rate);
                closing = closing.max(trailer_vy * side);
            }
        }
        let heading_toward_deg =
            (game.vehicle.heading.sin() * side).clamp(-1.0, 1.0).asin().to_degrees();
        let impact = game_rules::classify_rail_impact(
            closing,
            heading_toward_deg,
            game.vehicle.speed(),
        );
        if impact == game_rules::Impact::Hard {
            info!(
                "grip-zero: hard rail impact closing {:.2} m/s heading {:.0} deg speed {:.1} m/s",
                closing,
                heading_toward_deg,
                game.vehicle.speed()
            );
            game.outcome = Outcome::Crashed;
            flow.screen = Screen::Finished;
            return;
        }
        // Push the combination back inside by the overshoot and
        // bounce/damp the lateral motion.
        game.vehicle.y -= side * (rail_lat.abs() - limit);
        game.vehicle.vy *= -0.2;
        game.vehicle.vx *= 0.93;
        game.vehicle.yaw_rate *= 0.5;
        if impact == game_rules::Impact::Touch {
            game.damage.register_rail_touch();
            game.rail_touches = game.damage.touches;
            if game.damage.is_wrecked() {
                info!("grip-zero: wrecked after {} damage touches", game.rail_touches);
                game.outcome = Outcome::Crashed;
                flow.screen = Screen::Finished;
                return;
            }
        }
    } else if rail_lat.abs() < limit - 0.25 {
        // Clearly off the rail: next contact is a new episode.
        game.damage.clear_contact();
    }

    // Cones: crash at speed, one damage touch when slow (same
    // budget as rail touches, so non-cone stages still end via
    // rail damage / stuck / timeout).
    let (vx, vy) = (game.vehicle.x, game.vehicle.y);
    for i in 0..game.cones.len() {
        let (cx, cy) = game.cones[i];
        let cone_radius = if matches!(game.stage.vehicle, stage::VehicleKind::Bus | stage::VehicleKind::Trailer) { 2.3 } else { 1.5 };
        if !game.hit_cones[i] && (cx - vx).hypot(cy - vy) < cone_radius {
            game.hit_cones[i] = true;
            match game_rules::classify_cone_impact(game.vehicle.speed()) {
                game_rules::Impact::Hard => {
                    game.outcome = Outcome::Crashed;
                    flow.screen = Screen::Finished;
                    return;
                }
                _ => {
                    game.damage.register_other_touch();
                    game.rail_touches = game.damage.touches;
                    game.vehicle.vx *= 0.85;
                    game.vehicle.vy *= 0.85;
                    if game.damage.is_wrecked() {
                        game.outcome = Outcome::Crashed;
                        flow.screen = Screen::Finished;
                        return;
                    }
                }
            }
        }
    }

    if game.vehicle.x >= game.stage.finish_s() {
        let stars = game
            .stage
            .objective
            .map_or(1, |objective| objective.stars(game.elapsed, game.rail_touches));
        game.outcome = Outcome::Cleared(stars);
        let stage_index = flow.stage;
        if let Some(best) = flow.best_stars.get_mut(stage_index) {
            *best = (*best).max(stars);
        }
        flow.screen = Screen::Finished;
        return;
    }

    // Stuck / spin-out / wrong-way, then the stage time limit.
    let (elapsed_now, speed_now, heading_deg_now) = (
        game.elapsed,
        game.vehicle.speed(),
        game.vehicle.heading.to_degrees(),
    );
    if game.stuck.update(dt, elapsed_now, speed_now, heading_deg_now) {
        info!(
            "grip-zero: stuck/spin-out end at {:.1} s speed {:.2} m/s heading {:.0} deg",
            game.elapsed,
            game.vehicle.speed(),
            game.vehicle.heading.to_degrees()
        );
        game.outcome = Outcome::Stuck;
        flow.screen = Screen::Finished;
        return;
    }
    if game.elapsed >= game.timeout_s {
        info!(
            "grip-zero: timeout end at {:.1} s (limit {:.1} s)",
            game.elapsed, game.timeout_s
        );
        game.outcome = Outcome::TimedOut;
        flow.screen = Screen::Finished;
    }
}

fn sync_car(
    game: Res<Game>,
    scene: Res<SceneState>,
    mut roots: Query<&mut Transform, (With<CarRoot>, Without<CarTilt>, Without<CabinRoot>, Without<TrailerRoot>)>,
    mut tilts: Query<&mut Transform, (With<CarTilt>, Without<CarRoot>, Without<CabinRoot>, Without<TrailerRoot>)>,
    mut cabins: Query<&mut Transform, (With<CabinRoot>, Without<CarRoot>, Without<CarTilt>, Without<TrailerRoot>)>,
    mut trailers: Query<&mut Transform, (With<TrailerRoot>, Without<CarRoot>, Without<CarTilt>, Without<CabinRoot>)>,
    mut wheels: Query<(&VisualWheel, &mut Transform), (Without<CarRoot>, Without<CarTilt>, Without<CabinRoot>, Without<TrailerRoot>)>,
) {
    let v = &game.vehicle;
    let (pos, yaw, pitch, banking_deg) = road_pose(&scene, v.x, v.y, v.heading);
    let rotation = yaw_pitch_quat(yaw, pitch);
    for mut t in &mut roots {
        t.translation = pos;
        t.rotation = rotation;
    }
    // Suspension pitch/roll plus road camber (banked left = body top
    // tilts left = negative roll about the forward axis).
    let tilt = Quat::from_rotation_x(v.roll - banking_deg.to_radians())
        * Quat::from_rotation_z(-v.pitch);
    for mut t in &mut tilts {
        t.rotation = tilt;
    }
    for mut t in &mut cabins {
        t.translation = pos;
        t.rotation = rotation * tilt;
    }
    // Semi-trailer posed from the hitch point + articulation angle.
    if let (Some(tspec), Some(tstate)) = (&v.spec.trailer, &v.trailer) {
        let hitch_s = v.x + tspec.hitch_x * v.heading.cos();
        let hitch_lat = v.y + tspec.hitch_x * v.heading.sin();
        let (tpos, tyaw, tpitch, _) =
            road_pose(&scene, hitch_s, hitch_lat, v.heading + tstate.angle);
        for mut t in &mut trailers {
            t.translation = tpos;
            t.rotation = yaw_pitch_quat(tyaw, tpitch);
        }
    }
    // Procedural wheels steer and spin.
    for (wheel, mut t) in &mut wheels {
        let steer = if wheel.front { v.steer_angle } else { 0.0 };
        t.translation = wheel.base;
        t.rotation = Quat::from_rotation_y(steer) * Quat::from_rotation_z(-game.wheel_spin);
    }
}

fn chase_camera(
    game: Res<Game>,
    scene: Res<SceneState>,
    mut cams: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    time: Res<Time>,
) {
    let v = &game.vehicle;
    let Ok((mut cam, mut projection)) = cams.single_mut() else { return };
    if let Projection::Perspective(perspective) = &mut *projection {
        // A slightly wider first-person lens keeps the wheel, instruments and
        // dashboard in frame without losing the road ahead.
        // v0.3.5: cockpit FOV 58 -> 65 deg (open cockpit: road
        // owns the upper two thirds, whole modeled wheel in frame).
        perspective.fov = if game.chase_cam {
            45.0_f32.to_radians()
        } else {
            vehicle_visual::COCKPIT_FOV_DEG.to_radians()
        };
        perspective.far = if MOBILE { 1600.0 } else { 4000.0 };
    }
    let (car, yaw, pitch, _) = road_pose(&scene, v.x, v.y, v.heading);
    let fwd = Vec3::new(
        yaw.cos() * pitch.cos(),
        pitch.sin(),
        -yaw.sin() * pitch.cos(),
    );
    let right = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let (pos, look) = if game.chase_cam {
        let (dist, height, ahead) = vehicle_visual::chase_params(game.stage.vehicle);
        // Camera follows the travel direction smoothly so slides remain readable.
        (car - fwd * dist + Vec3::Y * height, car + fwd * ahead + Vec3::Y * 1.0)
    } else {
        // Driver eye point per vehicle; pitching gently down frames
        // the instruments, wheel and dashboard along the bottom
        // while keeping the road and horizon clear above. v0.3.5:
        // pitch eased further (0.40 -> 0.22 over 14 m) with the
        // raised eye / lowered dash so the road dominates.
        let eye = vehicle_visual::eye_point(game.stage.vehicle);
        let eye_world = car + fwd * eye.x + Vec3::Y * eye.y + right * eye.z;
        (eye_world, eye_world + fwd * 14.0 - Vec3::Y * 0.22)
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
    // v0.3.5: the GLB dash is hidden in first person too -- the
    // procedural lowered dash replaces it (the GLB dash sat high
    // and the modeled wheel looked half-submerged in it).
    name == "BodyUnderside"
        // Steering column shroud only: the GLB wheel itself is the
        // plain "donut" replaced by the procedural sport wheel in
        // first person (it still shows in chase view, see below).
        || name == "InteriorSteeringCylinder"
        || name.starts_with("InteriorPedal")
        || name.starts_with("InteriorDoor")
        || matches!(name, "InteriorMid" | "InteriorFloor" | "InteriorFloormats")
        || matches!(
            name,
            "BodyHood" | "BodyHoodInterior01" | "BodyHoodInterior02" | "BodyHoodTopgrill"
        )
}

#[allow(clippy::too_many_arguments)]
fn sync_car_visibility(
    game: Res<Game>,
    flow: Res<Flow>,
    roots: Query<Entity, With<CarBody>>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut visibilities: Query<&mut Visibility, (Without<CabinRoot>, Without<ExteriorOnly>)>,
    mut cabins: Query<&mut Visibility, (With<CabinRoot>, Without<ExteriorOnly>)>,
    mut exteriors: Query<&mut Visibility, (With<ExteriorOnly>, Without<CabinRoot>)>,
    mut cache: Local<Option<(u64, bool, Vec<(Entity, bool, bool, bool)>)>>,
) {
    // Re-apply on camera-mode flips and scene rebuilds (new entities).
    let applied = cache.as_ref().map(|(generation, chase, _)| (*generation, *chase));
    if applied == Some((flow.scene_generation, game.chase_cam))
        && cache.as_ref().is_some_and(|(_, _, parts)| !parts.is_empty())
    {
        return;
    }
    // Procedural cabin only in first person; procedural glasshouse /
    // roof / pillars only in chase view.
    for mut visibility in &mut cabins {
        let wanted = if game.chase_cam { Visibility::Hidden } else { Visibility::Visible };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
    for mut visibility in &mut exteriors {
        let wanted = if game.chase_cam { Visibility::Visible } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
    // Sedan GLB whitelist. The node tree is static once loaded;
    // cache the (entity, is_root, is_cockpit) list per scene.
    let needs_build = match &*cache {
        None => true,
        Some((generation, _, parts)) => *generation != flow.scene_generation || parts.len() < 20,
    };
    if needs_build {
        let mut stack: Vec<(Entity, bool)> = roots.iter().map(|entity| (entity, true)).collect();
        let mut parts = Vec::new();
        while let Some((entity, is_root)) = stack.pop() {
            let name = names.get(entity).map(|n| n.as_str()).unwrap_or("");
            let cockpit = is_cockpit_part(name);
            let glb_wheel =
                name.starts_with("InteriorSteeringWheel") || name == "InteriorSteeringEmblem";
            parts.push((entity, is_root, cockpit, glb_wheel));
            if let Ok(entity_children) = children.get(entity) {
                stack.extend(entity_children.iter().map(|child| (child, false)));
            }
        }
        if parts.len() < 20 {
            // GLB not loaded yet (or procedural vehicle): keep the
            // cache empty so this retries, but the cabin/exterior
            // toggles above already applied.
            *cache = Some((flow.scene_generation, game.chase_cam, Vec::new()));
            return;
        }
        *cache = Some((flow.scene_generation, game.chase_cam, parts));
    }
    let Some((_, applied_chase, parts)) = &mut *cache else { return };
    *applied_chase = game.chase_cam;
    for (entity, is_root, cockpit, glb_wheel) in parts.iter() {
        if let Ok(mut visibility) = visibilities.get_mut(*entity) {
            let wanted = if *glb_wheel {
                // Procedural sport wheel in first person; the GLB
                // wheel remains for the chase-view interior.
                if game.chase_cam { Visibility::Visible } else { Visibility::Hidden }
            } else if game.chase_cam || *is_root || *cockpit {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *visibility != wanted {
                *visibility = wanted;
            }
        }
    }
}

fn update_hud(
    game: Res<Game>,
    time: Res<Time>,
    mut accum: Local<f32>,
    mut parts: Query<(&HudPart, &mut Text)>,
    mut banner: Query<&mut Text, (With<BannerText>, Without<HudPart>)>,
) {
    // HUD text at 10 Hz: reformatting strings and relayouting text every
    // frame (up to 120x/s before the cap) is wasted CPU/battery; 10 Hz
    // still reads as live for speed/rpm/info.
    *accum += time.delta_secs();
    if *accum < 0.1 {
        return;
    }
    *accum = 0.0;
    let v = &game.vehicle;
    let zone = game.stage.surface_at(v.x, v.y);
    let gear = match v.selector {
        Selector::Park => "P".to_string(),
        Selector::Neutral => "N".to_string(),
        Selector::Reverse => "R".to_string(),
        Selector::Drive => {
            if v.mode == GearMode::Manual {
                format!("M{}", v.gear)
            } else {
                format!("D{}", v.gear)
            }
        }
    };
    let w = &v.wheels;
    for (part, mut text) in &mut parts {
        let new = match part {
            HudPart::Speed => format!("{:.0}", v.speed_kmh()),
            HudPart::Gear => gear.clone(),
            HudPart::Rpm => format!("{:.0}", v.rpm),
            HudPart::Info => {
                let profile = game
                    .stage
                    .course
                    .as_ref()
                    .map(|course| course.profile_at(v.x))
                    .unwrap_or(CourseProfile::FLAT);
                let trailer = match &v.trailer {
                    Some(t) => format!(" | TRAILER {:+.0}deg", t.angle_deg()),
                    None => String::new(),
                };
                format!(
                    "{} | {} mu {:.2} | GRADE {:+.0}% BANK {:+.0} | SLIP {:+.1} | GRIP {:02.0} {:02.0} {:02.0} {:02.0} | {:.0} m | {:.1} s | RAIL {}{}",
                    v.spec.name,
                    zone.name,
                    zone.mu,
                    profile.grade_percent,
                    profile.banking_deg,
                    v.body_slip_deg(),
                    w[FL].usage * 100.0,
                    w[FR].usage * 100.0,
                    w[RL].usage * 100.0,
                    w[RR].usage * 100.0,
                    (game.stage.finish_s() - v.x).max(0.0),
                    game.elapsed,
                    game.rail_touches,
                    trailer,
                )
            }
            HudPart::Help => continue,
        };
        if **text != new {
            **text = new;
        }
    }
    if let Ok(mut b) = banner.single_mut() {
        if !b.is_empty() {
            **b = String::new();
        }
    }
}

fn restart_keys(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game>, mut flow: ResMut<Flow>, mut touch: ResMut<TouchState>) {
    if !matches!(flow.screen, Screen::Playing | Screen::Paused | Screen::Finished) {
        return;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        { let stage = flow.stage; start_stage(&mut game, &mut flow, &mut touch, stage); }
    }
}

/// Reset the run and enter the countdown for `stage`.
fn start_stage(game: &mut Game, flow: &mut Flow, touch: &mut TouchState, stage: usize) {
    if !stage::catalog()[stage].is_playable() {
        return;
    }
    let chase = game.chase_cam;
    *game = Game::new(stage);
    game.chase_cam = chase;
    flow.stage = stage;
    flow.screen = Screen::Countdown;
    flow.countdown = 3.2;
    touch.paused = false;
    touch.steer = 0.0;
    touch.wheel_angle_deg = 0.0;
    touch.throttle = 0.0;
    touch.brake = 0.0;
    touch.pointers.clear();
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
    ModeToggle,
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
    Rpm,
    RpmTrack,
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

/// AUTO/MANUAL toggle pill (glass node + label), laid out beside the
/// paddle column; hit-tested as ControlKind::ModeToggle.
#[derive(Component)]
struct ModeToggleNode;
#[derive(Component)]
struct ModeToggleText;

/// Marker for the HUD unit spans (" km/h" / " rpm") so the layout pass
/// only rescales those TextSpans, not menu wordmark spans.
#[derive(Component)]
struct HudUnit;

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
    mode_toggle: Rect,
    pause: Rect,
    restart: Rect,
    camera: Rect,
    hud: Rect,
}

impl Default for Layout {
    fn default() -> Self {
        Self::compute(UI_REF_W, UI_REF_H)
    }
}

impl Layout {
    /// Reference layout is authored at 1280x800 (landscape) and evaluated
    /// in UI design space (always >=1280x720, see `ui_scale_for`), so the
    /// scale here stays in [0.9, 1.0] and rendered control size is
    /// unchanged from the pre-responsive build. Controls anchor to their
    /// nearest screen edges so wider/taller windows keep thumbs in the
    /// corners and the road view clear in the middle.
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
            handbrake: place(838.0, 408.0, 220.0, 140.0, true, true),
            paddle_minus: place(16.0, 235.0, 86.0, 142.0, false, false),
            paddle_plus: place(1178.0, 235.0, 86.0, 142.0, true, false),
            // AUTO/MANUAL toggle pill above the minus paddle, same
            // left-edge column: always visible so manual mode is
            // discoverable on touch (before v0.3.1 it was keyboard-M
            // only, so phone players could never enter it).
            mode_toggle: place(16.0, 116.0, 104.0, 100.0, false, false),
            pause: place(36.0, 24.0, 68.0, 68.0, false, false),
            restart: place(1096.0, 24.0, 68.0, 68.0, true, false),
            camera: place(1176.0, 24.0, 68.0, 68.0, true, false),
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
            ControlKind::ModeToggle => self.mode_toggle,
            ControlKind::Pause => self.pause,
            ControlKind::Restart => self.restart,
            ControlKind::Camera => self.camera,
            ControlKind::HudBar => self.hud,
        }
    }
}

const MOUSE_POINTER: u64 = u64::MAX;
/// Touch drag sensitivity: 1.0 = the virtual wheel turns exactly as far
/// as the finger travels around it, so reaching full lock takes real
/// hand-over-hand swipes like the car (sedan 540 deg lock-to-lock).
const STEER_DRAG_SENSITIVITY: f32 = 1.0;
/// Max wheel turn rate while dragging (deg/s) — keeps ice corrections
/// deliberate instead of instant.
const WHEEL_MAX_RATE_DEG: f32 = 1080.0;
/// Self-centering rate on release (deg/s).
const WHEEL_SPRING_DEG: f32 = 420.0;

#[derive(Resource)]
struct TouchState {
    visible: bool,
    paused: bool,
    /// Analog steering, screen convention: -1 left .. +1 right.
    steer: f32,
    /// Virtual steering wheel angle in degrees, clamped to the current
    /// vehicle's lock (e.g. +/-270 for the 540 deg sedan).
    wheel_angle_deg: f32,
    last_pointer_angle: f32,
    throttle: f32,
    brake: f32,
    handbrake: bool,
    pointers: HashMap<u64, ControlKind>,
    layout: Layout,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            // Web builds show the overlay immediately (mobile browsers are
            // the primary touch target); desktop reveals it on first touch.
            visible: cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios")),
            paused: false,
            steer: 0.0,
            wheel_angle_deg: 0.0,
            last_pointer_angle: 0.0,
            throttle: 0.0,
            brake: 0.0,
            handbrake: false,
            pointers: HashMap::new(),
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
    let bold: Handle<Font> = assets.load("fonts/NotoSansKR-bold-subset.ttf");
    let unit = Color::srgb(0.62, 0.71, 0.78);

    // Top-center glass HUD pill (concept 03/05) with speed / gear (accent)
    // / rpm and a thin rpm bar, plus a compact surface/grip info chip
    // underneath. The pill art is the approved glass bar; a soft accent
    // box shadow simulates the concept glow.
    commands.spawn((
        rounded_node(layout.hud, 36.0),
        img("hud_bar"),
        BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.30), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(20.0)),
        ControlNode(ControlKind::HudBar),
        GlobalZIndex(10),
    ));
    let hud_text = |commands: &mut Commands, part: HudPart, justify: Justify, color: Color, unit_label: Option<&str>| {
        let mut entity = commands.spawn((
            Text::new(""),
            TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(34.0), ..default() },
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
                    TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(19.0), ..default() },
                    TextColor(unit),
                    HudUnit,
                ));
            });
        }
    };
    hud_text(commands, HudPart::Speed, Justify::Left, Color::WHITE, Some(" km/h"));
    hud_text(commands, HudPart::Gear, Justify::Center, ACCENT, None);
    hud_text(commands, HudPart::Rpm, Justify::Right, Color::WHITE, Some(" rpm"));
    commands.spawn((
        rounded_node(layout.hud, 6.0),
        BackgroundColor(Color::srgba(0.12, 0.20, 0.30, 0.70)),
        FillBar(FillKind::RpmTrack),
        GlobalZIndex(11),
    ));
    commands.spawn((
        rounded_node(layout.hud, 6.0),
        BackgroundColor(ACCENT),
        FillBar(FillKind::Rpm),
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
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14)),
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
    let initial_visibility = if cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios")) {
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
                    // Round glass icon buttons (pause/restart/camera) get
                    // a soft drop shadow; the layout pass gives them a
                    // circular corner radius so the shadow follows the art.
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, if matches!(kind, ControlKind::Pause | ControlKind::Restart | ControlKind::Camera) { 0.40 } else { 0.0 }),
                        Val::Px(0.0),
                        Val::Px(4.0),
                        Val::Px(0.0),
                        Val::Px(14.0),
                    ),
                    ControlNode(kind),
                ));
            };
            control(root, ControlKind::Wheel, "wheel");
            control(root, ControlKind::Gas, "pedal_gas");
            control(root, ControlKind::Brake, "pedal_brake");
            control(root, ControlKind::Handbrake, "handbrake");
            control(root, ControlKind::PaddleMinus, "paddle_minus");
            control(root, ControlKind::PaddlePlus, "paddle_plus");
            // AUTO/MANUAL toggle pill above the minus paddle.
            root.spawn((
                BackgroundColor(Color::srgba(0.03, 0.06, 0.10, 0.72)),
                BorderColor::all(Color::srgba(0.22, 0.741, 0.973, 0.85)),
                Node {
                    border: UiRect::all(Val::Px(2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..rounded_node(layout.mode_toggle, 22.0)
                },
                ModeToggleNode,
            ))
            .with_children(|pill| {
                pill.spawn((
                    Text::new("AUTO"),
                    TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(21.0), ..default() },
                    TextColor(ACCENT),
                    TextLayout { justify: Justify::Center, ..default() },
                    ModeToggleText,
                ));
            });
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
        ControlKind::ModeToggle,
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

fn pointer_press(state: &mut TouchState, game: &mut Game, flow: &mut Flow, id: u64, pos: Vec2) {
    if !matches!(flow.screen, Screen::Playing | Screen::Countdown) {
        return;
    }
    let Some(kind) = hit_test(state, game, pos) else { return };
    match kind {
        ControlKind::Pause => {
            if flow.screen == Screen::Playing {
                flow.screen = Screen::Paused;
                state.paused = true;
            }
        }
        ControlKind::Restart => { let stage = flow.stage; start_stage(game, flow, state, stage) },
        ControlKind::Camera => game.chase_cam = !game.chase_cam,
        ControlKind::PaddleMinus => game.vehicle.shift_down(),
        ControlKind::PaddlePlus => game.vehicle.shift_up(),
        ControlKind::ModeToggle => game.vehicle.toggle_mode(),
        ControlKind::Wheel => {
            let c = state.layout.wheel.center();
            state.last_pointer_angle = (pos.y - c.y).atan2(pos.x - c.x);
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
    mut flow: ResMut<Flow>,
    mut positions: Local<HashMap<u64, Vec2>>,
) {
    if keys.just_pressed(KeyCode::KeyP) || keys.just_pressed(KeyCode::Escape) {
        match flow.screen {
            Screen::Playing => {
                flow.screen = Screen::Paused;
                state.paused = true;
            }
            Screen::Paused => {
                flow.screen = Screen::Playing;
                state.paused = false;
            }
            _ => {}
        }
    }
    let dt = time.delta_secs().min(0.05);
    // Pointer positions arrive in window-logical pixels; the layout
    // rects they are tested against are design pixels (window /
    // ui_scale), so convert once here.
    let to_design = windows
        .single()
        .map(|w| 1.0 / ui_scale_for(w.width(), w.height()))
        .unwrap_or(1.0);
    let cursor = windows.single().ok().and_then(|w| w.cursor_position()).map(|p| p * to_design);

    // Pointer press / release bookkeeping (touch + mouse fallback).
    for touch in touches.iter_just_pressed() {
        if !state.visible {
            // First touch only reveals the overlay; it must not also
            // trigger whatever control happens to be under the finger.
            state.visible = true;
            continue;
        }
        pointer_press(&mut state, &mut game, &mut flow, touch.id(), touch.position() * to_design);
    }
    for touch in touches.iter_just_released().chain(touches.iter_just_canceled()) {
        state.pointers.remove(&touch.id());
    }
    if state.visible && mouse.just_pressed(MouseButton::Left) {
        if let Some(pos) = cursor {
            pointer_press(&mut state, &mut game, &mut flow, MOUSE_POINTER, pos);
        }
    }
    if mouse.just_released(MouseButton::Left) {
        state.pointers.remove(&MOUSE_POINTER);
    }

    // Current position of every tracked pointer (map reused across
    // frames instead of allocating a fresh HashMap every frame).
    positions.clear();
    for touch in touches.iter() {
        positions.insert(touch.id(), touch.position() * to_design);
    }
    if mouse.pressed(MouseButton::Left) {
        if let Some(pos) = cursor {
            positions.insert(MOUSE_POINTER, pos);
        }
    }
    // Drop pointers whose touch vanished without a release event.
    state.pointers.retain(|id, _| positions.contains_key(id));

    // Steering: drag angle accumulates around the wheel centre so the
    // full lock-to-lock travel (540 deg sedan, 1080 deg bus) is reachable
    // with repeated swipes; releasing lets the wheel self-centre.
    let half_lock = game.vehicle.spec.steering_wheel_lock_deg * 0.5;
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
                let delta_deg = wrap_angle(angle - state.last_pointer_angle).to_degrees();
                state.last_pointer_angle = angle;
                let target = (state.wheel_angle_deg + delta_deg * STEER_DRAG_SENSITIVITY)
                    .clamp(-half_lock, half_lock);
                state.wheel_angle_deg =
                    approach(state.wheel_angle_deg, target, WHEEL_MAX_RATE_DEG * dt);
            }
        }
    } else if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        state.wheel_angle_deg = approach(state.wheel_angle_deg, -half_lock, WHEEL_MAX_RATE_DEG * dt);
    } else if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        state.wheel_angle_deg = approach(state.wheel_angle_deg, half_lock, WHEEL_MAX_RATE_DEG * dt);
    } else {
        state.wheel_angle_deg = approach(state.wheel_angle_deg, 0.0, WHEEL_SPRING_DEG * dt);
    }
    state.steer = (state.wheel_angle_deg / half_lock).clamp(-1.0, 1.0);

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
    flow: Res<Flow>,
    mut state: ResMut<TouchState>,
    mut controls: Query<(&ControlNode, &mut Node, &mut ImageNode, &mut UiTransform, &mut Visibility)>,
    mut fills: Query<(&FillBar, &mut Node, &mut BackgroundColor, &mut Visibility), (Without<ControlNode>, Without<TouchRoot>)>,
    mut texts: Query<(&HudPart, &mut Node, &mut TextFont, &mut Visibility, &mut TextColor), (Without<ControlNode>, Without<FillBar>, Without<ModeToggleText>, Without<ModeToggleNode>)>,
    mut toggle: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), (With<ModeToggleNode>, Without<ControlNode>, Without<HudPart>, Without<FillBar>)>,
    mut toggle_text: Query<(&mut Text, &mut TextFont, &mut TextColor), (With<ModeToggleText>, Without<HudPart>, Without<HudUnit>)>,
    mut toggle_manual: Local<Option<bool>>,
    mut spans: Query<&mut TextFont, (With<HudUnit>, Without<HudPart>)>,
    mut root: Query<&mut Visibility, (With<TouchRoot>, Without<ControlNode>, Without<HudPart>)>,
    mut last_size: Local<Option<(u32, u32, usize, usize)>>,
) {
    let Ok(window) = windows.single() else { return };
    let design = design_size(window.width(), window.height());
    let layout = Layout::compute(design.x, design.y);
    state.layout = layout;
    // Rewriting every Node/TextFont each frame forces a full UI relayout
    // each frame. Node geometry and font sizes only depend on the window
    // size, so only rewrite them on resize; per-frame work below is
    // limited to wheel rotation, fill bars, pressed state and visibility.
    let size_key = (window.physical_width(), window.physical_height(), controls.iter().count(), texts.iter().count());
    let relayout = *last_size != Some(size_key);
    *last_size = Some(size_key);
    let s = layout.scale;
    let manual = game.vehicle.mode == GearMode::Manual;
    let pressed = |kind: ControlKind| state.pointers.values().any(|k| *k == kind);

    let in_game = matches!(flow.screen, Screen::Playing | Screen::Countdown);
    if let Ok(mut vis) = root.single_mut() {
        let wanted = if state.visible && in_game { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != wanted {
            *vis = wanted;
        }
    }

    for (control, mut node, mut image, mut transform, mut vis) in &mut controls {
        let kind = control.0;
        let rect = layout.rect(kind);
        if relayout {
            // Keep the glass pill / round-button corner radii so their
            // box shadows follow the artwork instead of a square rect.
            *node = match kind {
                ControlKind::HudBar => rounded_node(rect, rect.height() * 0.5),
                ControlKind::Pause | ControlKind::Restart | ControlKind::Camera => {
                    rounded_node(rect, rect.width() * 0.5)
                }
                _ => abs_node(rect),
            };
        }
        let is_pressed = pressed(kind);
        image.color = if is_pressed {
            Color::srgb(1.22, 1.22, 1.26)
        } else {
            Color::WHITE
        };
        transform.scale = Vec2::splat(if is_pressed && kind != ControlKind::Wheel { 0.96 } else { 1.0 });
        transform.rotation = if kind == ControlKind::Wheel {
            // The virtual wheel turns the car's real angle (+/-270 deg
            // for the sedan), not a scaled hint.
            Rot2::degrees(state.wheel_angle_deg)
        } else {
            Rot2::IDENTITY
        };
        if kind == ControlKind::HudBar {
            // Hidden under the pause/result panels too: the pill used
            // to show through behind the result title.
            let wanted = if in_game { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != wanted {
                *vis = wanted;
            }
        }
        if matches!(kind, ControlKind::PaddleMinus | ControlKind::PaddlePlus) {
            let wanted = if manual { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != wanted {
                *vis = wanted;
            }
        }
    }

    // AUTO/MANUAL pill: geometry on relayout, label/colour on change.
    for (mut node, mut bg, mut border) in &mut toggle {
        if relayout {
            *node = Node {
                border: UiRect::all(Val::Px(2.0 * s)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..rounded_node(layout.mode_toggle, 22.0 * s)
            };
        }
        let wanted_bg = if manual {
            Color::srgba(0.16, 0.09, 0.02, 0.78)
        } else {
            Color::srgba(0.03, 0.06, 0.10, 0.72)
        };
        if bg.0 != wanted_bg {
            bg.0 = wanted_bg;
            *border = BorderColor::all(if manual {
                Color::srgba(0.98, 0.65, 0.10, 0.95)
            } else {
                Color::srgba(0.22, 0.741, 0.973, 0.85)
            });
        }
    }
    if *toggle_manual != Some(manual) || relayout {
        *toggle_manual = Some(manual);
        for (mut text, mut font, mut color) in &mut toggle_text {
            let label = if manual { "MANUAL" } else { "AUTO" };
            if **text != label {
                **text = label.to_string();
            }
            font.font_size = bevy::text::FontSize::Px(if manual { 19.0 } else { 22.0 } * s);
            color.0 = if manual { Color::srgb(0.98, 0.65, 0.10) } else { ACCENT };
        }
    }

    // Fill bars: pedal tracks baked into the art, rpm bar inside the HUD pill.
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
    let rpm_track = Rect::new(
        layout.hud.min.x + 64.0 * s,
        layout.hud.max.y - 17.0 * s,
        layout.hud.max.x - 64.0 * s,
        layout.hud.max.y - 11.0 * s,
    );
    let rpm_frac = (game.vehicle.rpm / game.vehicle.spec.redline_rpm).clamp(0.0, 1.0);
    for (fill, mut node, mut bg, mut vis) in &mut fills {
        // The rpm fill/track are root-level (not under TouchRoot), so
        // hide them explicitly outside gameplay or a thin bar remnant
        // shows above the pause/result panels.
        let wanted = if in_game { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != wanted {
            *vis = wanted;
        }
        let (track, value) = match fill.0 {
            FillKind::Gas => (gas_track, state.throttle),
            FillKind::Brake => (brake_track, state.brake),
            FillKind::Rpm => (rpm_track, rpm_frac),
            FillKind::RpmTrack => (rpm_track, 1.0),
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
        if fill.0 == FillKind::Rpm {
            bg.0 = if rpm_frac > 0.96 {
                Color::srgb(0.94, 0.27, 0.27)
            } else if rpm_frac > 0.82 {
                Color::srgb(0.98, 0.65, 0.10)
            } else {
                ACCENT
            };
        }
    }

    for (part, mut node, mut font, mut vis, mut color) in &mut texts {
        if matches!(part, HudPart::Gear) {
            // Amber M-gear in manual, accent D-gear in auto.
            let wanted = if manual { Color::srgb(0.98, 0.65, 0.10) } else { ACCENT };
            if color.0 != wanted {
                color.0 = wanted;
            }
        }
        if !matches!(part, HudPart::Help) {
            let wanted = if in_game { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != wanted {
                *vis = wanted;
            }
        }
        if !relayout && !matches!(part, HudPart::Help) {
            continue;
        }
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
                    border: UiRect::all(Val::Px(1.0)),
                    ..rounded_node(
                        Rect::new(cx - w * 0.5, layout.hud.max.y + 8.0 * s, cx + w * 0.5, layout.hud.max.y + 40.0 * s),
                        10.0 * s,
                    )
                };
                font.font_size = bevy::text::FontSize::Px(15.0 * s);
            }
            HudPart::Help => {
                *node = abs_node(Rect::new(0.0, design.y - 36.0 * s, design.x, design.y - 8.0 * s));
                font.font_size = bevy::text::FontSize::Px(15.0 * s);
                let wanted = if state.visible || !in_game { Visibility::Hidden } else { Visibility::Inherited };
                if *vis != wanted {
                    *vis = wanted;
                }
            }
        }
    }
    if relayout {
        for mut font in &mut spans {
            font.font_size = bevy::text::FontSize::Px(19.0 * s);
        }
    }
}

// ---------------------------------------------------------------------------
// Loading / stage-select / pause / result / countdown UI.
//
// Restyled to the approved concept direction: dark glass panels over the
// menu artwork, sky-blue (#38BDF8) accent with simulated glow (layered
// borders + blurred box shadows, since Bevy UI has no bloom), big bold
// Korean type. All text is real UI text in the bundled Noto Sans KR
// subsets (regular + bold); artwork in assets/ui/ carries no text.
// ---------------------------------------------------------------------------

/// Sky-blue accent from the concept art (#38BDF8).
const ACCENT: Color = Color::srgb(0.22, 0.741, 0.973);
/// Dimmed secondary text on glass.
const DIM: Color = Color::srgb(0.62, 0.71, 0.78);
/// Gold for earned stars.
const GOLD: Color = Color::srgb(1.0, 0.76, 0.20);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuLayer {
    Loading,
    StageSelect,
    Pause,
    Result,
    Countdown,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuLabel {
    LoadingStatus,
    Countdown,
    ResultTitle,
    ResultTime,
    ResultRail,
    ResultSpeed,
}

/// One of the three result stars (index 0..3); coloured gold or dimmed
/// from the actual outcome in `sync_menu_ui`.
#[derive(Component)]
struct ResultStar(usize);

#[derive(Component)]
struct LoadingBar;

/// One stage-select card (catalog index); border/glow/background
/// follow the selection in `sync_menu_ui`.
#[derive(Component)]
struct StageCard(usize);

/// Earned-stars text on a stage-select card (catalog index).
#[derive(Component)]
struct StageCardStars(usize);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Stage(usize),
    Resume,
    Restart,
    ToMenu,
}

#[derive(Component)]
struct MenuButton(MenuAction);

fn menu_text(
    parent: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    text: &str,
    size: f32,
    color: Color,
    justify: Justify,
) {
    parent.spawn((
        Text::new(text),
        TextFont { font: font.clone().into(), font_size: bevy::text::FontSize::Px(size), ..default() },
        TextColor(color),
        TextLayout { justify, ..default() },
        TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.45) },
    ));
}

/// GRIP (white) ZERO (sky-blue) wordmark as one text node with a span.
fn logo(parent: &mut ChildSpawnerCommands, bold: &Handle<Font>, size: f32) {
    parent
        .spawn((
            Text::new("GRIP "),
            TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(size), ..default() },
            TextColor(Color::WHITE),
            TextLayout { justify: Justify::Center, ..default() },
            TextShadow { offset: Vec2::new(0.0, 3.0), color: Color::srgba(0.0, 0.0, 0.0, 0.55) },
        ))
        .with_children(|text| {
            text.spawn((
                TextSpan::new("ZERO"),
                TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(size), ..default() },
                TextColor(ACCENT),
            ));
        });
}

fn overlay_root(layer: MenuLayer, alpha: f32, justify: JustifyContent) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: justify,
            row_gap: Val::Px(18.0),
            padding: UiRect::axes(Val::Px(40.0), Val::Px(24.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.015, 0.03, 0.06, alpha)),
        GlobalZIndex(30),
        layer,
    )
}

/// Full-screen artwork plus a dark scrim, as the first (bottom) children
/// of a menu root. Decorative only: never intercepts clicks.
fn menu_background(root: &mut ChildSpawnerCommands, assets: &AssetServer, name: &str, scrim: f32) {
    let full = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    root.spawn((
        full.clone(),
        ImageNode { image: assets.load(format!("ui/{name}.jpg")), image_mode: NodeImageMode::Stretch, ..default() },
        bevy::picking::Pickable::IGNORE,
    ));
    root.spawn((
        full,
        BackgroundColor(Color::srgba(0.02, 0.05, 0.09, scrim)),
        bevy::picking::Pickable::IGNORE,
    ));
}

/// Thin divider line inside a glass panel.
fn divider(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node { width: Val::Percent(100.0), height: Val::Px(1.0), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
    ));
}

fn action_button(
    parent: &mut ChildSpawnerCommands,
    bold: &Handle<Font>,
    action: MenuAction,
    label: &str,
    width: f32,
    primary: bool,
) {
    let (bg, border, text_color, shadow) = if primary {
        (
            ACCENT,
            Color::srgba(0.55, 0.85, 1.0, 0.9),
            Color::srgb(0.02, 0.10, 0.18),
            BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.55), Val::Px(0.0), Val::Px(0.0), Val::Px(1.0), Val::Px(22.0)),
        )
    } else {
        (
            Color::srgba(0.10, 0.16, 0.24, 0.85),
            Color::srgba(1.0, 1.0, 1.0, 0.18),
            Color::WHITE,
            BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.35), Val::Px(0.0), Val::Px(4.0), Val::Px(0.0), Val::Px(14.0)),
        )
    };
    parent
        .spawn((
            Node {
                width: Val::Px(width),
                height: Val::Px(60.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(16.0))),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            shadow,
            MenuButton(action),
        ))
        .observe(move |_: On<bevy::picking::events::PointerClick>,
                       mut game: ResMut<Game>,
                       mut flow: ResMut<Flow>,
                       mut touch: ResMut<TouchState>| {
            handle_menu_action(action, &mut game, &mut flow, &mut touch);
        })
        .with_children(|button| {
            menu_text(button, bold, label, 24.0, text_color, Justify::Center);
        });
}

/// Stage-select card size in design px: the 4x2 grid
/// (4 across + 3 gaps + root padding) must fit UI_REF_W and
/// header + heading + 2 card rows + footer must fit UI_REF_H.
const STAGE_CARD_W: f32 = 284.0;
const STAGE_CARD_H: f32 = 248.0;
/// Result panel width in design px (height is content-sized, ~572).
const RESULT_PANEL_W: f32 = 472.0;
/// Pause panel width in design px.
const PAUSE_PANEL_W: f32 = 430.0;

fn spawn_menu_ui(commands: &mut Commands, assets: &AssetServer) {
    let font: Handle<Font> = assets.load("fonts/NotoSansKR-subset.ttf");
    let bold: Handle<Font> = assets.load("fonts/NotoSansKR-bold-subset.ttf");

    // Loading screen: presented on frame one, animates while the staged
    // startup runs behind it. Artwork + scrim, huge wordmark, glowing
    // thin progress bar low on the screen (concept 01).
    commands
        .spawn(overlay_root(MenuLayer::Loading, 0.0, JustifyContent::Center))
        .with_children(|root| {
            menu_background(root, assets, "menu-bg", 0.38);
            logo(root, &bold, 96.0);
            menu_text(root, &bold, "빙판·눈길 극한 주행 시뮬레이터", 25.0, Color::srgb(0.90, 0.94, 0.98), Justify::Center);
            root.spawn(Node { height: Val::Px(96.0), ..default() });
            root.spawn((
                Node {
                    width: Val::Px(540.0),
                    height: Val::Px(9.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(5.0))),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.09, 0.55)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.28)),
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        width: Val::Percent(4.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(5.0))),
                        ..default()
                    },
                    BackgroundColor(ACCENT),
                    BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.8), Val::Px(0.0), Val::Px(0.0), Val::Px(2.0), Val::Px(14.0)),
                    LoadingBar,
                ));
            });
            root.spawn((
                Text::new("로딩 중…"),
                TextFont { font: font.clone().into(), font_size: bevy::text::FontSize::Px(20.0), ..default() },
                TextColor(Color::srgb(0.82, 0.88, 0.94)),
                TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.5) },
                MenuLabel::LoadingStatus,
            ));
        });

    // Stage select: wordmark + heading, then the 8-stage lineup as a
    // 4x2 grid of glass cards (per-stage artwork, title, vehicle,
    // subtitle, length/3-star target, earned stars). All stages are
    // playable; the selected card (arrow keys / last played) carries
    // the accent border + glow, synced in sync_menu_ui. The grid is
    // sized in design px to fit the 1280x720 reference frame, so
    // UiScale keeps every card on screen at any aspect ratio.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                row_gap: Val::Px(10.0),
                padding: UiRect::axes(Val::Px(32.0), Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.03, 0.06, 0.0)),
            GlobalZIndex(30),
            MenuLayer::StageSelect,
        ))
        .with_children(|root| {
            menu_background(root, assets, "menu-bg", 0.42);
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|header| {
                logo(header, &bold, 36.0);
                menu_text(header, &font, concat!("v", env!("CARGO_PKG_VERSION")), 16.0, DIM, Justify::Right);
            });
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|heading| {
                menu_text(heading, &bold, "스테이지 선택", 36.0, Color::WHITE, Justify::Left);
                menu_text(heading, &font, "8개 스테이지 · 전부 플레이 가능", 15.0, DIM, Justify::Right);
            });
            root.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|grid| {
                for row_start in (0..stage::catalog().len()).step_by(4) {
                    grid.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(16.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        for i in row_start..(row_start + 4).min(stage::catalog().len()) {
                            let stage = &stage::catalog()[i];
                            let selected = i == 0;
                            row.spawn((
                                Node {
                                    width: Val::Px(STAGE_CARD_W),
                                    height: Val::Px(STAGE_CARD_H),
                                    flex_direction: FlexDirection::Column,
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(18.0))),
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.09, 0.15, 0.90)),
                                BorderColor::all(if selected {
                                    ACCENT
                                } else {
                                    Color::srgba(1.0, 1.0, 1.0, 0.18)
                                }),
                                if selected {
                                    BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.55), Val::Px(0.0), Val::Px(0.0), Val::Px(2.0), Val::Px(24.0))
                                } else {
                                    BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.45), Val::Px(0.0), Val::Px(6.0), Val::Px(0.0), Val::Px(16.0))
                                },
                                MenuButton(MenuAction::Stage(i)),
                                StageCard(i),
                            ))
                            .observe(move |_: On<bevy::picking::events::PointerClick>,
                                           mut game: ResMut<Game>,
                                           mut flow: ResMut<Flow>,
                                           mut touch: ResMut<TouchState>| {
                                handle_menu_action(MenuAction::Stage(i), &mut game, &mut flow, &mut touch);
                            })
                            .with_children(|card| {
                                // Per-stage artwork (no baked text; the
                                // Korean labels below are real UI text).
                                card.spawn((
                                    Node { width: Val::Percent(100.0), height: Val::Px(124.0), ..default() },
                                    ImageNode {
                                        image: assets.load(format!("ui/{}.jpg", stage.card_art)),
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                    bevy::picking::Pickable::IGNORE,
                                ));
                                // Stage number badge over the artwork.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(10.0),
                                        top: Val::Px(10.0),
                                        padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(11.0))),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.02, 0.05, 0.09, 0.72)),
                                    BorderColor::all(Color::srgba(0.22, 0.741, 0.973, 0.65)),
                                    bevy::picking::Pickable::IGNORE,
                                ))
                                .with_children(|badge| {
                                    menu_text(badge, &bold, &format!("{:02}", i + 1), 15.0, ACCENT, Justify::Center);
                                });
                                card.spawn(Node {
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                                    ..default()
                                })
                                .with_children(|body| {
                                    menu_text(body, &bold, &stage.title, 21.0, Color::WHITE, Justify::Left);
                                    body.spawn(Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::SpaceBetween,
                                        ..default()
                                    })
                                    .with_children(|line| {
                                        menu_text(line, &font, &stage.vehicle_label, 15.0, ACCENT, Justify::Left);
                                        // Earned stars, filled in by
                                        // sync_menu_ui from Flow::best_stars.
                                        line.spawn((
                                            Text::new("☆☆☆"),
                                            TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(19.0), ..default() },
                                            TextColor(Color::srgba(0.45, 0.52, 0.62, 0.55)),
                                            TextLayout { justify: Justify::Right, ..default() },
                                            TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.45) },
                                            StageCardStars(i),
                                        ));
                                    });
                                    menu_text(body, &font, &stage.subtitle, 14.0, DIM, Justify::Left);
                                    let star3_s = stage
                                        .objective
                                        .and_then(|objective| objective.star3.max_time_s)
                                        .unwrap_or(0.0);
                                    menu_text(
                                        body,
                                        &font,
                                        &format!(
                                            "{:.1}km · ★★★ {:.0}초 이내",
                                            stage.course_length_m() / 1000.0,
                                            star3_s
                                        ),
                                        13.0,
                                        Color::srgb(0.52, 0.62, 0.72),
                                        Justify::Left,
                                    );
                                });
                                // Play affordance: glowing accent disc.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        right: Val::Px(12.0),
                                        bottom: Val::Px(12.0),
                                        width: Val::Px(38.0),
                                        height: Val::Px(38.0),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(19.0))),
                                        ..default()
                                    },
                                    BackgroundColor(ACCENT),
                                    BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.65), Val::Px(0.0), Val::Px(0.0), Val::Px(1.0), Val::Px(14.0)),
                                    bevy::picking::Pickable::IGNORE,
                                ))
                                .with_children(|play| {
                                    menu_text(play, &bold, "▶", 16.0, Color::WHITE, Justify::Center);
                                });
                            });
                        }
                    });
                }
            });
            menu_text(root, &font, "터치 또는 Enter로 시작 · 방향키로 선택 · 조향 휠은 실제 차량 각도까지 돌아갑니다", 15.0, Color::srgb(0.82, 0.88, 0.94), Justify::Center);
        });

    // Pause panel (concept 06): glass card over the dimmed game.
    commands
        .spawn(overlay_root(MenuLayer::Pause, 0.58, JustifyContent::Center))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(PAUSE_PANEL_W),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(16.0),
                    padding: UiRect::all(Val::Px(34.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(26.0))),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.09, 0.15, 0.88)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.20)),
                BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.55), Val::Px(0.0), Val::Px(14.0), Val::Px(0.0), Val::Px(42.0)),
            ))
            .with_children(|panel| {
                logo(panel, &bold, 30.0);
                menu_text(panel, &bold, "일시정지", 44.0, Color::WHITE, Justify::Center);
                divider(panel);
                action_button(panel, &bold, MenuAction::Resume, "계속하기", 362.0, true);
                action_button(panel, &bold, MenuAction::Restart, "다시 시작", 362.0, false);
                action_button(panel, &bold, MenuAction::ToMenu, "스테이지 선택", 362.0, false);
            });
        });

    // Result panel (concept 07): title, three stars, stat rows, actions.
    commands
        .spawn(overlay_root(MenuLayer::Result, 0.55, JustifyContent::Center))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(RESULT_PANEL_W),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(16.0),
                    padding: UiRect::all(Val::Px(36.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(26.0))),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.09, 0.15, 0.90)),
                BorderColor::all(Color::srgba(0.22, 0.741, 0.973, 0.55)),
                BoxShadow(vec![
                    ShadowStyle { color: Color::srgba(0.0, 0.0, 0.0, 0.55), x_offset: Val::Px(0.0), y_offset: Val::Px(14.0), spread_radius: Val::Px(0.0), blur_radius: Val::Px(42.0) },
                    ShadowStyle { color: Color::srgba(0.22, 0.741, 0.973, 0.35), x_offset: Val::Px(0.0), y_offset: Val::Px(0.0), spread_radius: Val::Px(1.0), blur_radius: Val::Px(30.0) },
                ]),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("스테이지 클리어"),
                    TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(42.0), ..default() },
                    TextColor(Color::WHITE),
                    TextLayout { justify: Justify::Center, ..default() },
                    TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.5) },
                    MenuLabel::ResultTitle,
                ));
                // Accent rule under the title, as in the concept.
                panel.spawn((
                    Node { width: Val::Px(150.0), height: Val::Px(3.0), border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(2.0))), ..default() },
                    BackgroundColor(ACCENT),
                    BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.8), Val::Px(0.0), Val::Px(0.0), Val::Px(1.0), Val::Px(12.0)),
                ));
                panel.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(14.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|stars| {
                    for i in 0..3 {
                        stars.spawn((
                            Text::new("★"),
                            TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(58.0), ..default() },
                            TextColor(GOLD),
                            TextShadow { offset: Vec2::new(0.0, 3.0), color: Color::srgba(0.0, 0.0, 0.0, 0.5) },
                            ResultStar(i),
                        ));
                    }
                });
                let stat_row = |panel: &mut ChildSpawnerCommands, label: &str, value: MenuLabel, value_color: Color| {
                    panel.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|row| {
                        menu_text(row, &font, label, 21.0, DIM, Justify::Left);
                        row.spawn((
                            Text::new("-"),
                            TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(25.0), ..default() },
                            TextColor(value_color),
                            TextLayout { justify: Justify::Right, ..default() },
                            value,
                        ));
                    });
                    divider(panel);
                };
                stat_row(panel, "기록", MenuLabel::ResultTime, Color::WHITE);
                stat_row(panel, "레일 접촉", MenuLabel::ResultRail, ACCENT);
                stat_row(panel, "최고 속도", MenuLabel::ResultSpeed, Color::WHITE);
                panel.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(14.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|buttons| {
                    action_button(buttons, &bold, MenuAction::Restart, "다시 시작", 193.0, false);
                    action_button(buttons, &bold, MenuAction::ToMenu, "스테이지 선택", 193.0, true);
                });
            });
        });

    // Countdown (concept 03): glowing number in a dark glass circle with
    // a sky-blue ring and a fainter outer halo ring.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(31),
            MenuLayer::Countdown,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(204.0),
                    height: Val::Px(204.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::all(CornerRadius::circular(Val::Px(102.0))),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.07, 0.12, 0.62)),
                BorderColor::all(ACCENT),
                Outline::new(Val::Px(2.0), Val::Px(7.0), Color::srgba(0.22, 0.741, 0.973, 0.35)),
                BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.60), Val::Px(0.0), Val::Px(0.0), Val::Px(4.0), Val::Px(40.0)),
            ))
            .with_children(|circle| {
                circle.spawn((
                    Text::new("3"),
                    TextFont { font: bold.clone().into(), font_size: bevy::text::FontSize::Px(108.0), ..default() },
                    TextColor(ACCENT),
                    TextShadow { offset: Vec2::new(0.0, 0.0), color: Color::srgba(0.22, 0.741, 0.973, 0.0) },
                    MenuLabel::Countdown,
                ));
            });
        });
}

/// Direct tap/click handling for menu buttons, independent of Bevy's
/// picking backend: with a non-1.0 `UiScale` the picking hit test no
/// longer lines up with the rendered buttons (verified in the web
/// build at 2340x1080, UiScale 1.5: clicking the first stage card did
/// nothing), which would leave the phone menus untappable. This uses
/// the same low-level touch/mouse input as the driving controls and
/// hit-tests the buttons' computed rects in physical pixels. The
/// picking observers remain as a second path; `handle_menu_action`'s
/// screen guards make a double fire harmless.
#[allow(clippy::too_many_arguments)]
fn menu_tap_input(
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Query<(
        &MenuButton,
        &bevy::ui::ComputedNode,
        &bevy::ui::UiGlobalTransform,
        &bevy::camera::visibility::InheritedVisibility,
    )>,
    mut game: ResMut<Game>,
    mut flow: ResMut<Flow>,
    mut touch: ResMut<TouchState>,
) {
    if !matches!(flow.screen, Screen::StageSelect | Screen::Paused | Screen::Finished) {
        return;
    }
    let Ok(window) = windows.single() else { return };
    let mut presses: Vec<Vec2> = touches.iter_just_pressed().map(|t| t.position()).collect();
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(pos) = window.cursor_position() {
            presses.push(pos);
        }
    }
    // ComputedNode rects/transforms are in physical pixels; pointer
    // positions are window-logical.
    let scale = window.scale_factor();
    for pos in presses {
        let point = pos * scale;
        for (button, node, transform, visibility) in &buttons {
            if visibility.get() && node.contains_point(*transform, point) {
                handle_menu_action(button.0, &mut game, &mut flow, &mut touch);
                return;
            }
        }
    }
}

fn handle_menu_action(action: MenuAction, game: &mut Game, flow: &mut Flow, touch: &mut TouchState) {
    match action {
        MenuAction::Stage(i) if flow.screen == Screen::StageSelect => {
            start_stage(game, flow, touch, i);
        }
        MenuAction::Resume if flow.screen == Screen::Paused => {
            flow.screen = Screen::Playing;
            touch.paused = false;
        }
        MenuAction::Restart if matches!(flow.screen, Screen::Paused | Screen::Finished) => {
            let stage = flow.stage;
            start_stage(game, flow, touch, stage);
        }
        MenuAction::ToMenu if matches!(flow.screen, Screen::Paused | Screen::Finished) => {
            flow.screen = Screen::StageSelect;
            flow.selected = flow.stage;
            touch.paused = false;
            if stage::catalog()[flow.stage].is_playable() {
                *game = Game::new(flow.stage);
            }
            game.chase_cam = true;
        }
        _ => {}
    }
}

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut flow: ResMut<Flow>,
    mut touch: ResMut<TouchState>,
) {
    match flow.screen {
        Screen::StageSelect => {
            // Number keys pick a stage directly (desktop/web).
            for (key, stage) in [
                (KeyCode::Digit1, 0),
                (KeyCode::Digit2, 1),
                (KeyCode::Digit3, 2),
                (KeyCode::Digit4, 3),
                (KeyCode::Digit5, 4),
                (KeyCode::Digit6, 5),
                (KeyCode::Digit7, 6),
                (KeyCode::Digit8, 7),
            ] {
                if keys.just_pressed(key) && stage < stage::catalog().len() {
                    start_stage(&mut game, &mut flow, &mut touch, stage);
                }
            }
            // Arrow keys move the highlighted card on the 4x2 grid
            // (selection only; the scene rebuilds on start).
            let last = stage::catalog().len().saturating_sub(1);
            if keys.just_pressed(KeyCode::ArrowRight) {
                flow.selected = (flow.selected + 1).min(last);
            }
            if keys.just_pressed(KeyCode::ArrowLeft) {
                flow.selected = flow.selected.saturating_sub(1);
            }
            if keys.just_pressed(KeyCode::ArrowDown) {
                flow.selected = (flow.selected + 4).min(last);
            }
            if keys.just_pressed(KeyCode::ArrowUp) {
                flow.selected = flow.selected.saturating_sub(4);
            }
            if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
                let stage = flow.selected;
                start_stage(&mut game, &mut flow, &mut touch, stage);
            }
        }
        Screen::Countdown => {
            if keys.just_pressed(KeyCode::KeyC) {
                game.chase_cam = !game.chase_cam;
            }
            flow.countdown -= time.delta_secs();
            if flow.countdown <= 0.0 {
                flow.screen = Screen::Playing;
            }
        }
        Screen::Paused => {
            // Number keys switch stage from pause (desktop/web).
            for (key, stage) in [
                (KeyCode::Digit1, 0),
                (KeyCode::Digit2, 1),
                (KeyCode::Digit3, 2),
                (KeyCode::Digit4, 3),
                (KeyCode::Digit5, 4),
                (KeyCode::Digit6, 5),
                (KeyCode::Digit7, 6),
                (KeyCode::Digit8, 7),
            ] {
                if keys.just_pressed(key) && stage < stage::catalog().len() {
                    start_stage(&mut game, &mut flow, &mut touch, stage);
                }
            }
        }
        Screen::Finished => {
            if keys.just_pressed(KeyCode::Enter) {
                let stage = flow.stage;
                start_stage(&mut game, &mut flow, &mut touch, stage);
            } else if keys.just_pressed(KeyCode::Escape) {
                flow.screen = Screen::StageSelect;
                flow.selected = flow.stage;
                game.chase_cam = true;
            }
        }
        _ => {}
    }
}

fn sync_menu_ui(
    flow: Res<Flow>,
    game: Res<Game>,
    time: Res<Time>,
    mut layers: Query<(&MenuLayer, &mut Visibility)>,
    mut texts: ParamSet<(
        Query<(&MenuLabel, &mut Text)>,
        Query<(&ResultStar, &mut TextColor)>,
        Query<(&StageCardStars, &mut Text, &mut TextColor)>,
    )>,
    mut cards: Query<(
        &StageCard,
        &mut BorderColor,
        &mut BoxShadow,
        &mut BackgroundColor,
    )>,
    mut bar: Query<&mut Node, With<LoadingBar>>,
) {
    for (layer, mut vis) in &mut layers {
        let show = match layer {
            MenuLayer::Loading => flow.screen == Screen::Loading,
            MenuLayer::StageSelect => flow.screen == Screen::StageSelect,
            MenuLayer::Pause => flow.screen == Screen::Paused,
            MenuLayer::Result => flow.screen == Screen::Finished,
            MenuLayer::Countdown => flow.screen == Screen::Countdown,
        };
        let wanted = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != wanted {
            *vis = wanted;
        }
    }
    if flow.screen == Screen::Loading {
        if let Ok(mut node) = bar.single_mut() {
            // Step progress plus a gentle pulse so the bar visibly animates
            // even while a heavy step runs between frames.
            let base = (flow.load_step as f32 + (flow.load_frames as f32 / 24.0).min(0.9))
                / BUILD_STEPS as f32;
            let pulse = (time.elapsed_secs() * 2.2).sin() * 0.012;
            node.width = Val::Percent(((base + pulse).clamp(0.03, 0.99)) * 100.0);
        }
    }
    // Earned stars from the actual outcome; a crash earns none.
    let earned = match game.outcome {
        Outcome::Cleared(stars) => stars as usize,
        _ => 0,
    };
    for (star, mut color) in &mut texts.p1() {
        let wanted = if star.0 < earned {
            GOLD
        } else {
            Color::srgba(0.45, 0.52, 0.62, 0.55)
        };
        if color.0 != wanted {
            color.0 = wanted;
        }
    }
    for (label, mut text) in &mut texts.p0() {
        let msg = match label {
            MenuLabel::LoadingStatus => match flow.load_step {
                0..=4 => "로딩 중… 도로를 깔고 있어요".to_string(),
                5..=7 => "로딩 중… 차량을 불러오고 있어요".to_string(),
                8 => "로딩 중… 조작 UI를 준비하고 있어요".to_string(),
                _ => "로딩 중… 거의 다 됐어요".to_string(),
            },
            MenuLabel::Countdown => {
                let n = flow.countdown.ceil().clamp(1.0, 3.0) as i32;
                n.to_string()
            }
            MenuLabel::ResultTitle => match game.outcome {
                Outcome::Crashed => "사고 발생".to_string(),
                Outcome::TimedOut => "시간 초과".to_string(),
                Outcome::Stuck => "주행 불가".to_string(),
                _ => "스테이지 클리어".to_string(),
            },
            MenuLabel::ResultTime => {
                let mins = (game.elapsed / 60.0) as u32;
                let secs = game.elapsed - mins as f32 * 60.0;
                format!("{mins}:{secs:05.2}")
            }
            MenuLabel::ResultRail => format!("{}회", game.rail_touches),
            MenuLabel::ResultSpeed => format!("{:.0} km/h", game.top_speed_kmh),
        };
        if **text != msg {
            **text = msg;
        }
    }
    // Stage-select cards: selected highlight + earned stars. Writes
    // only on change so steady-state frames do not relayout the UI.
    for (card, mut border, mut shadow, mut background) in &mut cards {
        let selected = card.0 == flow.selected;
        let wanted_border = BorderColor::all(if selected {
            ACCENT
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.18)
        });
        if *border != wanted_border {
            *border = wanted_border;
        }
        let wanted_shadow = if selected {
            BoxShadow::new(Color::srgba(0.22, 0.741, 0.973, 0.55), Val::Px(0.0), Val::Px(0.0), Val::Px(2.0), Val::Px(24.0))
        } else {
            BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.45), Val::Px(0.0), Val::Px(6.0), Val::Px(0.0), Val::Px(16.0))
        };
        if *shadow != wanted_shadow {
            *shadow = wanted_shadow;
        }
        let wanted_background = BackgroundColor(if selected {
            Color::srgba(0.07, 0.14, 0.22, 0.94)
        } else {
            Color::srgba(0.05, 0.09, 0.15, 0.90)
        });
        if *background != wanted_background {
            *background = wanted_background;
        }
    }
    for (card_stars, mut text, mut color) in &mut texts.p2() {
        let earned = flow.best_stars.get(card_stars.0).copied().unwrap_or(0) as usize;
        let wanted: String = (0..3)
            .map(|i| if i < earned { '★' } else { '☆' })
            .collect();
        if **text != wanted {
            **text = wanted;
        }
        let wanted_color = if earned > 0 {
            GOLD
        } else {
            Color::srgba(0.45, 0.52, 0.62, 0.55)
        };
        if color.0 != wanted_color {
            color.0 = wanted_color;
        }
    }
}

/// Rotate the in-cockpit 3D steering wheel by the same real angle as
/// the virtual touch wheel, and drive the instrument-cluster needles.
///
/// v0.3.1: every vehicle (sedan included) uses the detailed
/// procedural wheel from vehicle_visual; the sedan GLB wheel is
/// hidden in first person. The wheel entity carries its column rake
/// (`tilt`); spin composes tilt * RotX(angle) so rotation is about
/// the column axis, spokes are level at 0 degrees, and a positive
/// (rightward) touch angle reads clockwise from the driver's seat
/// (top of rim moves right). Per-vehicle lock travel is unchanged --
/// it comes from the touch wheel clamp, not from here.
fn sync_steering_wheel(
    touch: Res<TouchState>,
    game: Res<Game>,
    mut wheels: Query<(&CockpitWheel, &mut Transform), Without<ClusterNeedle>>,
    mut needles: Query<(&ClusterNeedle, &mut Transform), Without<CockpitWheel>>,
) {
    let angle = touch.wheel_angle_deg.to_radians();
    for (wheel, mut t) in &mut wheels {
        t.rotation = Quat::from_rotation_z(wheel.tilt) * Quat::from_rotation_x(angle);
    }
    // Cluster needles: 250-degree sweep, 0 at lower-left, max at
    // lower-right, matching the tick layout in vehicle_visual.
    let v = &game.vehicle;
    for (needle, mut t) in &mut needles {
        let value = if needle.rpm { v.rpm } else { v.speed_kmh() };
        let frac = (value / needle.max).clamp(0.0, 1.0);
        t.rotation = Quat::from_rotation_x((-125.0 + 250.0 * frac).to_radians());
    }
}

#[cfg(test)]
mod responsive_ui_tests {
    use super::*;

    /// Logical window sizes across the phone/tablet/web matrix,
    /// including the S25 Ultra's ~891x411 logical px (3120x1440
    /// physical at ~3.5x density) that clipped in v0.2.2.
    const MATRIX: [(f32, f32); 10] = [
        (1920.0, 1080.0), // 16:9
        (2160.0, 1080.0), // 18:9
        (3120.0, 1440.0), // 19.5:9 S25 Ultra physical-as-logical (web)
        (891.0, 411.0),   // 19.5:9 S25 Ultra logical dp (Android)
        (2400.0, 1080.0), // 20:9
        (2520.0, 1080.0), // 21:9
        (1600.0, 1200.0), // 4:3 tablet
        (1280.0, 800.0),  // web embed
        (1280.0, 720.0),  // 16:9 small
        (1280.0, 600.0),  // small-height landscape
    ];

    #[test]
    fn design_space_always_fits_reference_frame() {
        for (w, h) in MATRIX {
            let d = design_size(w, h);
            assert!(d.x >= UI_REF_W - 0.5 && d.y >= UI_REF_H - 0.5, "{w}x{h} -> {d:?}");
            // Menu extents fit the reference frame, hence every window.
            // Stage-select 4x2 grid: 4 cards + 3 column gaps + root
            // padding fit the reference width...
            assert!(4.0 * STAGE_CARD_W + 3.0 * 16.0 + 2.0 * 32.0 <= UI_REF_W);
            assert!(RESULT_PANEL_W + 2.0 * 40.0 <= UI_REF_W);
            assert!(PAUSE_PANEL_W + 2.0 * 40.0 <= UI_REF_W);
            // ...and root padding 28 + header ~42 + heading ~44 +
            // 2 card rows + 14 grid gap + footer ~19 + 4 row gaps
            // of 10 fit the reference height.
            assert!(28.0 + 42.0 + 44.0 + 2.0 * STAGE_CARD_H + 14.0 + 19.0 + 40.0 <= UI_REF_H);
        }
    }

    #[test]
    fn touch_controls_inside_design_space_without_overlap() {
        for (w, h) in MATRIX {
            let d = design_size(w, h);
            let l = Layout::compute(d.x, d.y);
            let rects = [l.wheel, l.gas, l.brake, l.handbrake, l.paddle_minus,
                         l.paddle_plus, l.mode_toggle, l.pause, l.restart, l.camera, l.hud];
            for r in rects {
                assert!(r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= d.x + 0.5 && r.max.y <= d.y + 0.5,
                        "{w}x{h} rect {r:?} outside {d:?}");
            }
            let overlaps = |a: Rect, b: Rect| {
                a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
            };
            assert!(!overlaps(l.wheel, l.paddle_minus), "{w}x{h} wheel/paddle");
            assert!(!overlaps(l.handbrake, l.gas), "{w}x{h} handbrake/gas");
            assert!(!overlaps(l.handbrake, l.brake), "{w}x{h} handbrake/brake");
            assert!(!overlaps(l.handbrake, l.paddle_plus), "{w}x{h} handbrake/paddle");
            assert!(!overlaps(l.pause, l.paddle_minus), "{w}x{h} pause/paddle");
            assert!(!overlaps(l.mode_toggle, l.pause), "{w}x{h} toggle/pause");
            assert!(!overlaps(l.mode_toggle, l.paddle_minus), "{w}x{h} toggle/paddle");
            assert!(!overlaps(l.mode_toggle, l.wheel), "{w}x{h} toggle/wheel");
            assert!(!overlaps(l.mode_toggle, l.hud), "{w}x{h} toggle/hud");
            assert!(!overlaps(l.hud, l.pause) && !overlaps(l.hud, l.restart), "{w}x{h} hud/corners");
            assert!(!overlaps(l.wheel, l.gas) && !overlaps(l.wheel, l.brake), "{w}x{h} wheel/pedals");
        }
    }

    #[test]
    fn rendered_touch_size_matches_pre_responsive_build() {
        // Bennett's approved large wheel/pedals must not shrink: design
        // size * ui_scale == old layout size at the same window.
        for (w, h) in MATRIX {
            let d = design_size(w, h);
            let new_wheel = Layout::compute(d.x, d.y).wheel.width() * ui_scale_for(w, h);
            let old_wheel = Layout::compute(w, h).wheel.width();
            assert!((new_wheel - old_wheel).abs() < 1.0, "{w}x{h}: {new_wheel} vs {old_wheel}");
        }
    }
}

#[cfg(test)]
mod render_profile_tests {
    use super::*;

    fn probe(name: &str, driver_info: &str, storage_buffers: u32) -> AdapterProbe {
        AdapterProbe {
            name: name.into(),
            driver_info: driver_info.into(),
            max_texture_dimension_2d: 8192,
            max_storage_buffers_per_shader_stage: storage_buffers,
        }
    }

    #[test]
    fn galaxy_s10_plus_mali_g76_gets_gles_downlevel() {
        // SM-G975N: Mali-G76, stock driver r32/r38 class.
        for driver in ["v1.r32p1-01bet2-mbs2v39_0", "v1.r38p1-01bet0-mbs2v41_0"] {
            let p = probe("Mali-G76", driver, 16);
            assert_eq!(android_render_profile(Some(&p)).0, RenderProfile::LegacyGles, "{driver}");
        }
        // No Vulkan adapter at all also falls back, never panics.
        assert_eq!(android_render_profile(None).0, RenderProfile::LegacyGles);
    }

    #[test]
    fn modern_phones_keep_vulkan() {
        // S25 Ultra class Adreno, Valhall Mali, current Mali driver.
        for (name, driver) in [
            ("Adreno (TM) 830", "Qualcomm"),
            ("Adreno (TM) 740", "Qualcomm"),
            ("Mali-G68", "v1.r44p1-01eac0"),
            ("Mali-G710", "v1.r48p0-01eac0"),
            ("Mali-G76", "v1.r48p0-01eac0"),
        ] {
            let p = probe(name, driver, 16);
            assert_eq!(android_render_profile(Some(&p)).0, RenderProfile::Standard, "{name}");
        }
        // Old Adreno / storage-buffer-starved adapters go legacy.
        assert_eq!(
            android_render_profile(Some(&probe("Adreno (TM) 640", "Qualcomm", 16))).0,
            RenderProfile::LegacyGles
        );
        assert_eq!(
            android_render_profile(Some(&probe("Some GPU", "", 4))).0,
            RenderProfile::LegacyGles
        );
    }

    #[test]
    fn legacy_limits_fit_s10_plus_panel() {
        let p = probe("Mali-G76", "v1.r38p1", 16);
        let limits = legacy_gles_limits(Some(&p));
        // 3040x1440 panel and 2280x1080 (0.75x) render target fit.
        assert!(limits.max_texture_dimension_2d >= 3040);
        // Downlevel PBR path: no storage buffers / compute, the
        // uniform-buffer profile the WebGL2 build exercises.
        assert_eq!(limits.max_storage_buffers_per_shader_stage, 0);
        assert_eq!(limits.max_compute_workgroup_storage_size, 0);
        assert_eq!(legacy_gles_limits(None).max_texture_dimension_2d, 4096);
    }
}
