//! Stage definitions as data (stage expansion Slices 1-3; the
//! built-in catalog is the 8-stage lineup, all playable).
//!
//! Every stage is described by a text definition in [`STAGE_DATA`]:
//! identity/card fields, vehicle, course centerline shape, surface
//! (mu) map, weather/time of day, objective + star thresholds, start
//! pose and cone placements. Adding a stage is a data-only change:
//! append a `stage ... end` block below; the stage-select cards, the
//! physics surface lookup, the environment generation (centerline +
//! surface ribbons) and the finish/star evaluation all read the same
//! definition. No code changes are needed for a new straight, flat
//! stage on an existing vehicle.
//!
//! Coordinates: `s` is distance along the course from the start line
//! (metres), `lateral` is the physics-plane offset (positive =
//! driver's left, matching `Vehicle::y`). The environment's lateral
//! axis points to the driver's right, so `environment.rs` flips the
//! sign when it turns surface segments into ribbons.
//!
//! Course curves, `grade_percent` (slope) and `banking_deg` are
//! simulated: the physics drives in centreline (Frenet) coordinates
//! (`x` = arc length `s`, `y` = lateral, heading relative to the
//! tangent) with grade/banking gravity from
//! [`CourseDef::profile_at`]. All four vehicles (sedan, SUV, bus,
//! trailer truck with articulation physics) are playable.
//! Deliberately declared but not yet simulated (next slice):
//! `stop_in_zone` objectives parse and validate, but only
//! `reach_finish` is evaluated, so [`StageDef::is_playable`] stays
//! false for a stage that uses one. Split-mu surface segments
//! (a lateral strip with different mu) already work end to end,
//! because the physics queries the surface per wheel contact patch.

use crate::physics::{CourseProfile, Surface, VehicleSpec};
use std::collections::HashSet;
use std::fmt;
use std::sync::OnceLock;

/// The built-in stage catalog, in stage-select order.
///
/// Format (one directive per line, `#` comments, `key=value` options):
/// `stage <id>` ... `end` blocks with `title` / `subtitle` /
/// `vehicle_label` (free text to end of line), `vehicle`, `card_art`,
/// `unlocked`, `steering_lock_deg`, `start_*`, `half_width_m`,
/// `approach_m`, `runout_m`, `weather key=value...`,
/// `objective key=value...`, `course straight|curve key=value...`,
/// `surface <kind> <s_start> <s_end> [mu=] [lat_min=] [lat_max=]`,
/// and `cone <s> <lateral>` lines. Locked stages may omit the
/// course/surface/objective block until their content is designed;
/// an unlocked stage must define all of it (validated at parse time).
pub const STAGE_DATA: &str = r#"
# Stage 1 -- the original sedan stage. Every value below reproduces
# the pre-refactor hardcoded stage exactly: 1400 m straight, wet ->
# black ice -> packed snow -> dry with a second black-ice patch at
# 1100-1200 m, rolling start at 18 m/s, 3 stars for a clean run
# under 80 s.
stage black_ice_bridge
title 블랙아이스 교량
subtitle 젖은 노면부터 빙판까지
vehicle sedan_rwd
vehicle_label 후륜 세단
card_art stage-01-black-ice-bridge
unlocked true
steering_lock_deg 540
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 18
half_width_m 6
approach_m 140
runout_m 160
weather time=day precipitation=none fog_density=0.00075 fog_color=0.242,0.350,0.525 clear_color=0.55,0.65,0.78 sun_illuminance=27900 sun_color=1,0.96,0.88 sun_dir=0.5283,0.7420,0.4128 ambient_color=0.75,0.82,0.95 ambient_brightness=358 skybox_brightness=2550 env_intensity=1054 exposure_ev100=11.65 headlights=false
objective kind=reach_finish finish_s=1400 star3_time_s=80 star3_max_rail=0 star2_max_rail=2
course straight length=1400 grade_percent=0 banking_deg=0
surface wet_asphalt 0 250
surface black_ice 250 600
surface packed_snow 600 900
surface dry_asphalt 900 1100
surface black_ice 1100 1200
surface dry_asphalt 1200 1400
cone 180 2
cone 320 -2.5
cone 430 1
cone 700 -1.5
cone 820 2.5
cone 1000 0
cone 1250 -2
end

# Slice 3: the 8-stage lineup. Every stage is playable (no locks);
# lengths and 3-star times are tuned per vehicle (bus/trailer get
# longer, slower courses; the night highway is fast and wet).
# Stage 2 -- SUV, steep downhill into a decreasing-radius spiral
# (R260 -> R170 -> R110, all right) on black ice; the packed-snow
# strip on the outside (driver's left) is the escape line.
stage icy_downhill_ramp
title 빙판 내리막 램프
subtitle 줄어드는 반경, 빙판 제동
vehicle suv_awd
vehicle_label SUV
card_art stage-02-icy-downhill-ramp
unlocked true
steering_lock_deg 576
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 14
half_width_m 6.5
approach_m 140
runout_m 180
weather time=dusk precipitation=snow precipitation_rate=0.35 fog_density=0.0028 fog_color=0.272,0.252,0.386 clear_color=0.58,0.56,0.68 sun_illuminance=12400 sun_color=1,0.82,0.66 sun_dir=-0.55,0.38,0.45 ambient_color=0.70,0.73,0.88 ambient_brightness=275 skybox_brightness=1360 env_intensity=682 exposure_ev100=10.95 headlights=true
objective kind=reach_finish finish_s=1116 star3_time_s=92 star3_max_rail=0 star2_max_rail=2
course straight length=380 grade_percent=-7 banking_deg=0
course curve radius=260 angle_deg=30 direction=right grade_percent=-6 banking_deg=-3
course curve radius=170 angle_deg=35 direction=right grade_percent=-6 banking_deg=-4
course curve radius=110 angle_deg=40 direction=right grade_percent=-5 banking_deg=-5
course straight length=420 grade_percent=-2 banking_deg=0
surface packed_snow 0 380
surface black_ice 380 800
surface packed_snow 380 697 lat_min=2.5
surface wet_asphalt 800 1117
cone 300 2.5
cone 560 -3
cone 900 2
end

# Stage 3 -- sedan, split-mu strips: left wheels dry / right wheels
# black ice, then the grip flips sides mid-course. The yaw moment
# under braking is the lesson; a gentle left curve sits in phase 1.
stage split_surface
title 스플릿 노면
subtitle 좌우 그립이 갈리는 길
vehicle sedan_rwd
vehicle_label 후륜 세단
card_art stage-03-split-surface
unlocked true
steering_lock_deg 540
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 18
half_width_m 6
approach_m 140
runout_m 160
weather time=dawn precipitation=snow precipitation_rate=0.2 fog_density=0.0018 fog_color=0.362,0.386,0.495 clear_color=0.66,0.68,0.76 sun_illuminance=14725 sun_color=1,0.86,0.72 sun_dir=0.58,0.36,-0.42 ambient_color=0.74,0.78,0.90 ambient_brightness=297 skybox_brightness=1615 env_intensity=775 exposure_ev100=11.15 headlights=true
objective kind=reach_finish finish_s=954 star3_time_s=62 star3_max_rail=0 star2_max_rail=2
course straight length=350 grade_percent=0 banking_deg=0
course curve radius=300 angle_deg=20 direction=left grade_percent=0 banking_deg=3
course straight length=500 grade_percent=-1 banking_deg=0
surface dry_asphalt 0 250
surface black_ice 250 750
surface dry_asphalt 250 500 lat_min=0
surface dry_asphalt 500 750 lat_max=0
surface wet_asphalt 750 955
cone 180 -2
cone 620 2.5
cone 860 -2
end

# Stage 4 -- SUV, whiteout blizzard in the city: dense bright fog
# (density 0.010, ~30% transmittance at 100 m), deep snow to slush,
# a black-ice patch at the second intersection, headlights on.
stage blizzard_city
title 눈보라 시내
subtitle 화이트아웃, 앞이 안 보여요
vehicle suv_awd
vehicle_label SUV
card_art stage-04-blizzard-city
unlocked true
steering_lock_deg 576
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 13
half_width_m 7
approach_m 150
runout_m 170
weather time=day precipitation=blizzard precipitation_rate=1 fog_density=0.010 fog_color=0.556,0.620,0.724 clear_color=0.80,0.84,0.90 sun_illuminance=9300 sun_color=0.94,0.96,1 sun_dir=0.35,0.62,0.30 ambient_color=0.84,0.88,0.96 ambient_brightness=495 skybox_brightness=765 env_intensity=434 exposure_ev100=11.45 headlights=true
objective kind=reach_finish finish_s=1119 star3_time_s=98 star3_max_rail=0 star2_max_rail=2
course straight length=300 grade_percent=0 banking_deg=0
course curve radius=140 angle_deg=45 direction=left grade_percent=1 banking_deg=2
course straight length=280 grade_percent=0 banking_deg=0
course curve radius=140 angle_deg=45 direction=right grade_percent=-1 banking_deg=-2
course straight length=320 grade_percent=0 banking_deg=0
surface deep_snow 0 300
surface packed_snow 300 800
surface black_ice 640 720
surface slush 800 1120
cone 220 3
cone 560 -3
cone 940 3
end

# Stage 5 -- bus pendulum: S-curves on snow in a 12 t bus; catch
# the rear stepping out without over-correcting. Ice patch on the
# second curve entry.
stage bus_pendulum
title 버스 펜듈럼
subtitle 흔들리는 차체 잡기
vehicle bus
vehicle_label 버스
card_art stage-05-bus-pendulum
unlocked true
steering_lock_deg 1080
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 11
half_width_m 7
approach_m 160
runout_m 180
weather time=day precipitation=snow precipitation_rate=0.55 fog_density=0.0032 fog_color=0.467,0.540,0.671 clear_color=0.74,0.79,0.87 sun_illuminance=15500 sun_color=0.95,0.97,1 sun_dir=0.35,0.62,0.30 ambient_color=0.80,0.85,0.94 ambient_brightness=418 skybox_brightness=1700 env_intensity=744 exposure_ev100=11.25 headlights=true
objective kind=reach_finish finish_s=1195 star3_time_s=118 star3_max_rail=0 star2_max_rail=2
course straight length=320 grade_percent=1 banking_deg=0
course curve radius=150 angle_deg=40 direction=left grade_percent=0 banking_deg=3
course straight length=300 grade_percent=-1 banking_deg=0
course curve radius=130 angle_deg=40 direction=right grade_percent=0 banking_deg=-3
course straight length=380 grade_percent=0 banking_deg=0
surface deep_snow 0 320
surface packed_snow 320 820
surface black_ice 725 815
surface slush 820 1196
cone 200 -3
cone 580 3
cone 980 -3
end

# Stage 6 -- sedan mountain hairpins: two banked switchbacks
# (R75 left 110 deg, R65 right 115 deg) on packed snow, black ice
# on the second hairpin entry, wet run to the finish.
stage mountain_hairpins
title 산길 헤어핀
subtitle 뱅킹 타고 돌아나가기
vehicle sedan_rwd
vehicle_label 후륜 세단
card_art stage-06-mountain-hairpins
unlocked true
steering_lock_deg 540
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 15
half_width_m 6
approach_m 140
runout_m 170
weather time=dawn precipitation=snow precipitation_rate=0.3 fog_density=0.0024 fog_color=0.386,0.362,0.467 clear_color=0.68,0.66,0.74 sun_illuminance=11625 sun_color=1,0.80,0.62 sun_dir=0.62,0.30,-0.40 ambient_color=0.74,0.76,0.90 ambient_brightness=275 skybox_brightness=1360 env_intensity=713 exposure_ev100=10.95 headlights=true
objective kind=reach_finish finish_s=1174 star3_time_s=96 star3_max_rail=0 star2_max_rail=2
course straight length=300 grade_percent=4 banking_deg=0
course curve radius=75 angle_deg=110 direction=left grade_percent=3 banking_deg=6
course straight length=260 grade_percent=2 banking_deg=0
course curve radius=65 angle_deg=115 direction=right grade_percent=2 banking_deg=-6
course straight length=340 grade_percent=-2 banking_deg=0
surface packed_snow 0 300
surface slush 300 444
surface packed_snow 444 704
surface black_ice 704 790
surface packed_snow 790 900
surface wet_asphalt 900 1175
cone 240 2
cone 580 -2.5
cone 980 2
end

# Stage 7 -- trailer jackknife watch: long downhill with graded
# curves and black-ice patches exactly on both curve entries;
# brake early and straight, or the trailer comes around.
stage trailer_jackknife
title 트레일러 잭나이프 주의
subtitle 내리막 빙판, 제동은 직선에서
vehicle trailer
vehicle_label 트레일러
card_art stage-07-trailer-jackknife
unlocked true
steering_lock_deg 900
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 13
half_width_m 7
approach_m 180
runout_m 220
weather time=dusk precipitation=snow precipitation_rate=0.35 fog_density=0.0026 fog_color=0.315,0.272,0.412 clear_color=0.62,0.58,0.70 sun_illuminance=10850 sun_color=1,0.80,0.62 sun_dir=-0.52,0.34,0.48 ambient_color=0.72,0.74,0.88 ambient_brightness=264 skybox_brightness=1275 env_intensity=682 exposure_ev100=10.85 headlights=true
objective kind=reach_finish finish_s=1599 star3_time_s=138 star3_max_rail=0 star2_max_rail=2
course straight length=480 grade_percent=-5 banking_deg=0
course curve radius=210 angle_deg=30 direction=left grade_percent=-6 banking_deg=5
course straight length=420 grade_percent=-7 banking_deg=0
course curve radius=180 angle_deg=35 direction=right grade_percent=-5 banking_deg=-5
course straight length=480 grade_percent=-2 banking_deg=0
surface packed_snow 0 480
surface black_ice 480 590
surface packed_snow 590 1010
surface black_ice 1010 1120
surface packed_snow 1120 1600
surface wet_asphalt 1120 1600 lat_max=-2
cone 340 3
cone 820 -3.5
cone 1380 3
end

# Stage 8 -- sedan night wet highway: long fast straights and
# gentle curves on wet asphalt (mu 0.62, standing-water section
# mu 0.45), rain, night lighting and headlights.
stage night_wet_highway
title 야간 빗길 고속도로
subtitle 젖은 노면, 헤드라이트 켜고
vehicle sedan_rwd
vehicle_label 후륜 세단
card_art stage-08-night-wet-highway
unlocked true
steering_lock_deg 540
start_s 0
start_lateral 0
start_heading_deg 0
start_speed_mps 24
half_width_m 7.5
approach_m 180
runout_m 220
weather time=night precipitation=rain precipitation_rate=0.75 fog_density=0.0024 fog_color=0.001,0.002,0.005 clear_color=0.015,0.03,0.06 sun_illuminance=542 sun_color=0.65,0.75,1 sun_dir=-0.40,0.80,0.30 ambient_color=0.35,0.45,0.65 ambient_brightness=60.5 skybox_brightness=136 env_intensity=136 exposure_ev100=8.85 headlights=true
objective kind=reach_finish finish_s=1924 star3_time_s=96 star3_max_rail=0 star2_max_rail=2
course straight length=600 grade_percent=0 banking_deg=0
course curve radius=450 angle_deg=18 direction=right grade_percent=-1 banking_deg=-2
course straight length=550 grade_percent=0 banking_deg=0
course curve radius=380 angle_deg=20 direction=left grade_percent=1 banking_deg=2
course straight length=500 grade_percent=0 banking_deg=0
surface wet_asphalt 0 900
surface wet_asphalt 900 1250 mu=0.45
surface wet_asphalt 1250 1925
cone 500 3
cone 1050 -3
cone 1600 3
end
"#;

/// Vehicle a stage is driven with. Every kind has a physics spec:
/// sedan, SUV, delivery van, bus, and the tractor + semi-trailer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    SedanRwd,
    SuvAwd,
    VanFwd,
    Bus,
    Trailer,
}

impl VehicleKind {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "sedan_rwd" => Some(Self::SedanRwd),
            "suv_awd" => Some(Self::SuvAwd),
            "van_fwd" => Some(Self::VanFwd),
            "bus" => Some(Self::Bus),
            "trailer" => Some(Self::Trailer),
            _ => None,
        }
    }

    /// Physics spec for this vehicle.
    pub fn spec(self) -> Option<VehicleSpec> {
        match self {
            Self::SedanRwd => Some(VehicleSpec::sports_rwd()),
            Self::SuvAwd => Some(VehicleSpec::suv_awd()),
            Self::VanFwd => Some(VehicleSpec::delivery_fwd()),
            Self::Bus => Some(VehicleSpec::bus()),
            Self::Trailer => Some(VehicleSpec::trailer_truck()),
        }
    }
}

/// Road surface material. Carries the default peak friction
/// coefficient (vs real-world references for a sedan on
/// summer/all-season tyres: dry asphalt 0.9-1.0, wet asphalt
/// 0.5-0.7, packed snow 0.2-0.3, ice / black ice 0.1-0.2), the HUD
/// name, and the environment texture/roughness used to draw it.
/// A segment may override mu/texture/roughness in its definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    DryAsphalt,
    WetAsphalt,
    BlackIce,
    PackedSnow,
    DeepSnow,
    Slush,
    Gravel,
}

impl SurfaceKind {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "dry_asphalt" => Some(Self::DryAsphalt),
            "wet_asphalt" => Some(Self::WetAsphalt),
            "black_ice" => Some(Self::BlackIce),
            "packed_snow" => Some(Self::PackedSnow),
            "deep_snow" => Some(Self::DeepSnow),
            "slush" => Some(Self::Slush),
            "gravel" => Some(Self::Gravel),
            _ => None,
        }
    }

    pub fn mu(self) -> f32 {
        match self {
            Self::DryAsphalt => 0.95,
            Self::WetAsphalt => 0.62,
            Self::BlackIce => 0.14,
            Self::PackedSnow => 0.28,
            // Starting points for future stages; tune when they ship.
            Self::DeepSnow => 0.18,
            Self::Slush => 0.35,
            Self::Gravel => 0.55,
        }
    }

    pub fn hud_name(self) -> &'static str {
        match self {
            Self::DryAsphalt => "DRY ASPHALT",
            Self::WetAsphalt => "WET ASPHALT",
            Self::BlackIce => "BLACK ICE",
            Self::PackedSnow => "PACKED SNOW",
            Self::DeepSnow => "DEEP SNOW",
            Self::Slush => "SLUSH",
            Self::Gravel => "GRAVEL",
        }
    }

    /// PBR texture stem under `assets/textures/` (`<stem>_diff.jpg`...).
    pub fn texture_stem(self) -> &'static str {
        match self {
            Self::DryAsphalt | Self::WetAsphalt | Self::Gravel => "asphalt_01",
            Self::BlackIce | Self::Slush => "asphalt_snow",
            Self::PackedSnow | Self::DeepSnow => "snow_02",
        }
    }

    pub fn roughness(self) -> f32 {
        match self {
            Self::DryAsphalt => 0.9,
            Self::WetAsphalt => 0.55,
            Self::BlackIce => 0.07,
            Self::PackedSnow => 0.85,
            Self::DeepSnow => 0.95,
            Self::Slush => 0.35,
            Self::Gravel => 0.95,
        }
    }
}

/// One surface segment: `kind` material over `s` in
/// `[s_start, s_end)` and, for split-mu strips, a lateral band
/// `[lat_min, lat_max)` in physics coordinates (positive = driver's
/// left; `None` = unbounded, i.e. full road width). Segments are
/// applied in definition order: a later segment wins where they
/// overlap, so a split-mu stage is a full-width base segment plus
/// lateral strip overlays on top of it.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceSegment {
    pub kind: SurfaceKind,
    pub s_start: f32,
    pub s_end: f32,
    pub lat_min: Option<f32>,
    pub lat_max: Option<f32>,
    /// Resolved peak friction coefficient (kind default or `mu=`).
    pub mu: f32,
    pub texture: Option<String>,
    pub roughness: Option<f32>,
}

impl SurfaceSegment {
    pub fn contains(&self, s: f32, lateral: f32) -> bool {
        s >= self.s_start && s < self.s_end && self.lateral_contains(lateral)
    }

    pub fn lateral_contains(&self, lateral: f32) -> bool {
        self.lat_min.is_none_or(|min| lateral >= min)
            && self.lat_max.is_none_or(|max| lateral < max)
    }

    pub fn is_full_width(&self) -> bool {
        self.lat_min.is_none() && self.lat_max.is_none()
    }

    pub fn texture_stem(&self) -> &str {
        self.texture.as_deref().unwrap_or_else(|| self.kind.texture_stem())
    }

    pub fn roughness(&self) -> f32 {
        self.roughness.unwrap_or_else(|| self.kind.roughness())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnDirection {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CourseShape {
    Straight { length_m: f32 },
    Curve { radius_m: f32, angle_deg: f32, direction: TurnDirection },
}

/// One leg of the course centerline. `grade_percent` is slope
/// (rise over run x 100, positive = uphill) and `banking_deg` is
/// road camber (positive = banked into a left turn); both feed the
/// generated centerline elevation/profile now and the physics in
/// the next slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CourseSegment {
    pub shape: CourseShape,
    pub grade_percent: f32,
    pub banking_deg: f32,
}

impl CourseSegment {
    pub fn length_m(&self) -> f32 {
        match self.shape {
            CourseShape::Straight { length_m } => length_m,
            CourseShape::Curve { radius_m, angle_deg, .. } => {
                radius_m * angle_deg.to_radians()
            }
        }
    }

    /// Signed centreline curvature (1/m, positive = turns left).
    pub fn curvature(&self) -> f32 {
        match self.shape {
            CourseShape::Straight { .. } => 0.0,
            CourseShape::Curve { radius_m, direction, .. } => {
                let sign = match direction {
                    TurnDirection::Left => 1.0,
                    TurnDirection::Right => -1.0,
                };
                sign / radius_m
            }
        }
    }

    fn profile(&self) -> CourseProfile {
        CourseProfile {
            grade_percent: self.grade_percent,
            banking_deg: self.banking_deg,
            curvature: self.curvature(),
        }
    }
}

/// A generated centerline point in world coordinates
/// (x forward, y up, z = -physics lateral).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoursePoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// The driving course: centerline legs plus the dressed approach
/// before the start line and runout after the finish.
#[derive(Clone, Debug, PartialEq)]
pub struct CourseDef {
    pub half_width_m: f32,
    pub approach_m: f32,
    pub runout_m: f32,
    pub segments: Vec<CourseSegment>,
}

impl CourseDef {
    pub fn length_m(&self) -> f32 {
        self.segments.iter().map(CourseSegment::length_m).sum()
    }

    /// Arc-length coordinate of the first generated centerline point.
    pub fn start_s(&self) -> f32 {
        -self.approach_m
    }

    /// Slope/banking/curvature at arc length `s`, for the physics.
    /// The approach (s < 0) is flat and straight; the runout keeps the
    /// last leg's grade but straightens and un-banks, matching the
    /// generated centreline. Transitions ease over +/-12 m around each
    /// leg boundary (a real road does not step its grade or camber),
    /// so gravity and curvature never jump in one substep.
    pub fn profile_at(&self, s: f32) -> CourseProfile {
        // (start_s, profile) intervals in order.
        let mut intervals: Vec<(f32, CourseProfile)> =
            vec![(f32::NEG_INFINITY, CourseProfile::FLAT)];
        let mut at = 0.0;
        for segment in &self.segments {
            intervals.push((at, segment.profile()));
            at += segment.length_m();
        }
        let runout = CourseProfile {
            grade_percent: self.segments.last().map_or(0.0, |seg| seg.grade_percent),
            banking_deg: 0.0,
            curvature: 0.0,
        };
        intervals.push((at, runout));

        let blend = |a: CourseProfile, b: CourseProfile, t: f32| {
            let t = t.clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t); // smoothstep
            CourseProfile {
                grade_percent: a.grade_percent + (b.grade_percent - a.grade_percent) * t,
                banking_deg: a.banking_deg + (b.banking_deg - a.banking_deg) * t,
                curvature: a.curvature + (b.curvature - a.curvature) * t,
            }
        };
        const EASE_M: f32 = 12.0;
        for pair in intervals.windows(2) {
            let boundary = pair[1].0;
            if (s - boundary).abs() < EASE_M && boundary.is_finite() {
                return blend(pair[0].1, pair[1].1, (s - (boundary - EASE_M)) / (2.0 * EASE_M));
            }
        }
        intervals
            .iter()
            .rev()
            .find(|(start, _)| s >= *start)
            .map(|(_, profile)| *profile)
            .unwrap_or(CourseProfile::FLAT)
    }

    /// Generate the centerline polyline (approach + course + runout)
    /// the environment dresses. Points are in world coordinates;
    /// consecutive collinear points are merged, so a straight course
    /// generates exactly its two endpoints, as the old hardcoded
    /// `RoadCenterline::straight_x` did.
    pub fn centerline_points(&self) -> Vec<CoursePoint> {
        // Integrate in the physics plane (x forward, y = driver's
        // left, heading 0 = +x, positive heading turns left), then
        // map to world (x, elevation, -y).
        let mut plane: Vec<(f32, f32, f32)> = Vec::new(); // (x, y, elevation)
        let (mut x, mut y, mut elevation, mut heading) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        if self.approach_m > 0.0 {
            plane.push((-self.approach_m, 0.0, 0.0));
        }
        plane.push((x, y, elevation));
        for segment in &self.segments {
            let length = segment.length_m();
            let rise = length * segment.grade_percent / 100.0;
            match segment.shape {
                CourseShape::Straight { .. } => {
                    x += length * heading.cos();
                    y += length * heading.sin();
                    elevation += rise;
                    plane.push((x, y, elevation));
                }
                CourseShape::Curve { radius_m, angle_deg, direction } => {
                    let sign = match direction {
                        TurnDirection::Left => 1.0,
                        TurnDirection::Right => -1.0,
                    };
                    let sweep = sign * angle_deg.to_radians();
                    // Centre of the arc, radius_m to the turn side.
                    let cx = x - sign * radius_m * heading.sin();
                    let cy = y + sign * radius_m * heading.cos();
                    let steps = ((angle_deg / 5.0).ceil() as usize)
                        .max((length / 10.0).ceil() as usize)
                        .max(1);
                    let (start_x, start_y, start_elev) = (x, y, elevation);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let a = sweep * t;
                        let (sin, cos) = a.sin_cos();
                        let dx = start_x - cx;
                        let dy = start_y - cy;
                        x = cx + dx * cos - dy * sin;
                        y = cy + dx * sin + dy * cos;
                        elevation = start_elev + rise * t;
                        plane.push((x, y, elevation));
                    }
                    heading += sweep;
                }
            }
        }
        if self.runout_m > 0.0 {
            let grade = self.segments.last().map_or(0.0, |s| s.grade_percent);
            x += self.runout_m * heading.cos();
            y += self.runout_m * heading.sin();
            elevation += self.runout_m * grade / 100.0;
            plane.push((x, y, elevation));
        }
        // Merge collinear runs (straight approach/course/runout).
        let mut merged: Vec<(f32, f32, f32)> = Vec::with_capacity(plane.len());
        for point in plane {
            merged.push(point);
            while merged.len() >= 3 {
                let n = merged.len();
                let (a, b, c) = (merged[n - 3], merged[n - 2], merged[n - 1]);
                let ab = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
                let bc = (c.0 - b.0, c.1 - b.1, c.2 - b.2);
                let cross = (
                    ab.1 * bc.2 - ab.2 * bc.1,
                    ab.2 * bc.0 - ab.0 * bc.2,
                    ab.0 * bc.1 - ab.1 * bc.0,
                );
                let cross_len =
                    (cross.0 * cross.0 + cross.1 * cross.1 + cross.2 * cross.2).sqrt();
                let dot = ab.0 * bc.0 + ab.1 * bc.1 + ab.2 * bc.2;
                if cross_len < 1e-3 && dot > 0.0 {
                    merged.remove(n - 2);
                } else {
                    break;
                }
            }
        }
        merged
            .into_iter()
            .map(|(x, y, elevation)| CoursePoint { x, y: elevation, z: -y })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeOfDay {
    Dawn,
    Day,
    Dusk,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precipitation {
    None,
    Rain,
    Snow,
    Blizzard,
}

/// Weather / time-of-day / lighting for a stage. The defaults are
/// the current daytime look; a night or fog stage overrides the
/// fields it needs (`time=night fog_density=0.01 headlights=true`).
/// Colours are sRGB triples except `fog_color_linear`, matching the
/// Bevy constructors they feed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherDef {
    pub time_of_day: TimeOfDay,
    pub precipitation: Precipitation,
    /// 0..=1 intensity of the precipitation, when any.
    pub precipitation_rate: f32,
    pub fog_density: f32,
    pub fog_color_linear: [f32; 3],
    pub clear_color_srgb: [f32; 3],
    pub sun_illuminance: f32,
    pub sun_color_srgb: [f32; 3],
    pub sun_direction: [f32; 3],
    pub ambient_color_srgb: [f32; 3],
    pub ambient_brightness: f32,
    pub skybox_brightness: f32,
    pub env_intensity: f32,
    pub exposure_ev100: f32,
    pub headlights: bool,
}

impl Default for WeatherDef {
    fn default() -> Self {
        Self {
            time_of_day: TimeOfDay::Day,
            precipitation: Precipitation::None,
            precipitation_rate: 0.0,
            fog_density: 0.00075,
            fog_color_linear: [0.242, 0.350, 0.525],
            clear_color_srgb: [0.55, 0.65, 0.78],
            sun_illuminance: 27_900.0,
            sun_color_srgb: [1.0, 0.96, 0.88],
            sun_direction: [0.5283, 0.7420, 0.4128],
            ambient_color_srgb: [0.75, 0.82, 0.95],
            ambient_brightness: 358.0,
            skybox_brightness: 2_550.0,
            env_intensity: 1_054.0,
            exposure_ev100: 11.65,
            headlights: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ObjectiveKind {
    /// Cross `finish_s` (the current gameplay).
    ReachFinish,
    /// Stop inside a zone (braking stages); declared now, evaluated
    /// in a later slice, so such a stage is not playable yet.
    StopInZone { zone_start_s: f32, zone_end_s: f32, max_speed_mps: Option<f32> },
}

/// Star award thresholds. A constraint that is `None` does not gate
/// the star. `max_time_s` is exclusive (finish strictly under it),
/// matching the original `elapsed < 80.0` rule.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StarThreshold {
    pub max_time_s: Option<f32>,
    pub max_rail_touches: Option<u32>,
}

impl StarThreshold {
    fn met(&self, elapsed_s: f32, rail_touches: u32) -> bool {
        self.max_time_s.is_none_or(|max| elapsed_s < max)
            && self.max_rail_touches.is_none_or(|max| rail_touches <= max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectiveDef {
    pub kind: ObjectiveKind,
    pub finish_s: f32,
    pub star3: StarThreshold,
    pub star2: StarThreshold,
}

impl ObjectiveDef {
    pub fn stars(&self, elapsed_s: f32, rail_touches: u32) -> u8 {
        if self.star3.met(elapsed_s, rail_touches) {
            3
        } else if self.star2.met(elapsed_s, rail_touches) {
            2
        } else {
            1
        }
    }
}

/// Rolling-start pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartDef {
    pub s: f32,
    pub lateral: f32,
    pub heading_deg: f32,
    pub speed_mps: f32,
}

impl Default for StartDef {
    fn default() -> Self {
        Self { s: 0.0, lateral: 0.0, heading_deg: 0.0, speed_mps: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeDef {
    pub s: f32,
    pub lateral: f32,
}

/// One stage, fully described by its data definition.
#[derive(Clone, Debug, PartialEq)]
pub struct StageDef {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub vehicle: VehicleKind,
    pub vehicle_label: String,
    /// Stage-select card artwork stem under `assets/ui/`.
    pub card_art: String,
    pub unlocked: bool,
    /// Steering-wheel travel lock-to-lock in degrees; applied to the
    /// vehicle spec so the touch/cockpit wheel turns the real angle.
    pub steering_wheel_lock_deg: f32,
    pub start: StartDef,
    pub course: Option<CourseDef>,
    pub surfaces: Vec<SurfaceSegment>,
    pub weather: WeatherDef,
    pub objective: Option<ObjectiveDef>,
    pub cones: Vec<ConeDef>,
}

impl StageDef {
    /// Playable right now: unlocked, fully defined, on a vehicle
    /// with a physics spec, on a course/objective the current
    /// physics and gameplay support. Anything else shows as
    /// "준비 중" on the stage-select card.
    pub fn is_playable(&self) -> bool {
        self.unlocked
            && self.vehicle.spec().is_some()
            && self.course.is_some()
            && matches!(
                self.objective.map(|o| o.kind),
                Some(ObjectiveKind::ReachFinish)
            )
            && !self.surfaces.is_empty()
    }

    /// Physics spec with this stage's steering lock applied.
    pub fn vehicle_spec(&self) -> Option<VehicleSpec> {
        self.vehicle.spec().map(|mut spec| {
            spec.steering_wheel_lock_deg = self.steering_wheel_lock_deg;
            spec
        })
    }

    pub fn course_length_m(&self) -> f32 {
        self.course.as_ref().map_or(0.0, CourseDef::length_m)
    }

    pub fn road_half_width_m(&self) -> f32 {
        self.course.as_ref().map_or(6.0, |c| c.half_width_m)
    }

    pub fn finish_s(&self) -> f32 {
        self.objective.map_or_else(|| self.course_length_m(), |o| o.finish_s)
    }

    /// Surface segment at a course position. Later segments win
    /// where they overlap (split-mu overlays). Outside every
    /// segment's `s` range the nearest segment on the same lateral
    /// band applies, so reversing before the start line or rolling
    /// past the finish keeps the edge surface, as the old zone
    /// function did.
    pub fn surface_segment_at(&self, s: f32, lateral: f32) -> Option<&SurfaceSegment> {
        if let Some(segment) =
            self.surfaces.iter().rev().find(|seg| seg.contains(s, lateral))
        {
            return Some(segment);
        }
        let mut best: Option<(&SurfaceSegment, f32)> = None;
        for segment in &self.surfaces {
            if !segment.lateral_contains(lateral) {
                continue;
            }
            let distance = if s < segment.s_start {
                segment.s_start - s
            } else {
                s - segment.s_end
            };
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some((segment, distance));
            }
        }
        best.map(|(segment, _)| segment)
    }

    /// Physics surface at a course position.
    pub fn surface_at(&self, s: f32, lateral: f32) -> Surface {
        match self.surface_segment_at(s, lateral) {
            Some(segment) => {
                Surface { mu: segment.mu, name: segment.kind.hud_name() }
            }
            None => Surface { mu: SurfaceKind::DryAsphalt.mu(), name: "DRY ASPHALT" },
        }
    }
}

/// The parsed built-in catalog (parsed once, on first use).
pub fn catalog() -> &'static [StageDef] {
    static CATALOG: OnceLock<Vec<StageDef>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        parse_stage_data(STAGE_DATA)
            .expect("built-in stage data must parse and validate")
    })
}

/// First playable stage; the scene is dressed for it at startup.
pub fn initial_stage() -> &'static StageDef {
    catalog()
        .iter()
        .find(|stage| stage.is_playable())
        .expect("catalog must contain a playable stage")
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageParseError {
    /// 1-based line in the definition text; 0 for validation errors
    /// that belong to a whole stage.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for StageParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "stage data line {}: {}", self.line, self.message)
        } else {
            write!(f, "stage data: {}", self.message)
        }
    }
}

impl std::error::Error for StageParseError {}

fn err(line: usize, message: impl Into<String>) -> StageParseError {
    StageParseError { line, message: message.into() }
}

/// Parse and validate a stage catalog in the [`STAGE_DATA`] format.
pub fn parse_stage_data(text: &str) -> Result<Vec<StageDef>, StageParseError> {
    let mut stages = Vec::new();
    let mut builder: Option<StageBuilder> = None;
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, rest) = match line.split_once(char::is_whitespace) {
            Some((key, rest)) => (key, rest.trim()),
            None => (line, ""),
        };
        match key {
            "stage" => {
                if builder.is_some() {
                    return Err(err(line_no, "`stage` before previous `end`"));
                }
                if rest.is_empty()
                    || !rest
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                {
                    return Err(err(line_no, format!("invalid stage id `{rest}`")));
                }
                builder = Some(StageBuilder::new(rest.to_string()));
            }
            "end" => {
                let Some(done) = builder.take() else {
                    return Err(err(line_no, "`end` without `stage`"));
                };
                stages.push(done.finish()?);
            }
            _ => {
                let Some(current) = builder.as_mut() else {
                    return Err(err(line_no, format!("`{key}` outside a stage block")));
                };
                current.directive(line_no, key, rest)?;
            }
        }
    }
    if let Some(open) = builder {
        return Err(err(0, format!("stage `{}` is missing its `end`", open.id)));
    }
    if stages.is_empty() {
        return Err(err(0, "no stages defined"));
    }
    let mut ids = HashSet::new();
    for stage in &stages {
        if !ids.insert(stage.id.as_str()) {
            return Err(err(0, format!("duplicate stage id `{}`", stage.id)));
        }
        validate_stage(stage)?;
    }
    Ok(stages)
}

#[derive(Default)]
struct StageBuilder {
    id: String,
    title: Option<String>,
    subtitle: Option<String>,
    vehicle: Option<VehicleKind>,
    vehicle_label: Option<String>,
    card_art: Option<String>,
    unlocked: bool,
    steering_wheel_lock_deg: Option<f32>,
    start: StartDef,
    half_width_m: Option<f32>,
    approach_m: Option<f32>,
    runout_m: Option<f32>,
    course_segments: Vec<CourseSegment>,
    surfaces: Vec<SurfaceSegment>,
    weather: WeatherDef,
    objective: Option<ObjectiveDef>,
    finish_s: Option<f32>,
    cones: Vec<ConeDef>,
    seen: HashSet<&'static str>,
}

impl StageBuilder {
    fn new(id: String) -> Self {
        Self { id, ..Default::default() }
    }

    fn once(&mut self, line: usize, key: &'static str) -> Result<(), StageParseError> {
        if self.seen.insert(key) {
            Ok(())
        } else {
            Err(err(line, format!("duplicate `{key}` in stage `{}`", self.id)))
        }
    }

    fn directive(
        &mut self,
        line: usize,
        key: &str,
        rest: &str,
    ) -> Result<(), StageParseError> {
        match key {
            "title" => {
                self.once(line, "title")?;
                self.title = Some(non_empty(line, key, rest)?);
            }
            "subtitle" => {
                self.once(line, "subtitle")?;
                self.subtitle = Some(non_empty(line, key, rest)?);
            }
            "vehicle_label" => {
                self.once(line, "vehicle_label")?;
                self.vehicle_label = Some(non_empty(line, key, rest)?);
            }
            "vehicle" => {
                self.once(line, "vehicle")?;
                self.vehicle = Some(VehicleKind::parse(rest).ok_or_else(|| {
                    err(line, format!("unknown vehicle `{rest}`"))
                })?);
            }
            "card_art" => {
                self.once(line, "card_art")?;
                self.card_art = Some(single_token(line, key, rest)?);
            }
            "unlocked" => {
                self.once(line, "unlocked")?;
                self.unlocked = parse_bool(line, key, rest)?;
            }
            "steering_lock_deg" => {
                self.once(line, "steering_lock_deg")?;
                self.steering_wheel_lock_deg = Some(parse_f32(line, key, rest)?);
            }
            "start_s" => self.start.s = parse_f32(line, key, rest)?,
            "start_lateral" => self.start.lateral = parse_f32(line, key, rest)?,
            "start_heading_deg" => {
                self.start.heading_deg = parse_f32(line, key, rest)?
            }
            "start_speed_mps" => {
                self.start.speed_mps = parse_f32(line, key, rest)?
            }
            "half_width_m" => {
                self.once(line, "half_width_m")?;
                self.half_width_m = Some(parse_f32(line, key, rest)?);
            }
            "approach_m" => {
                self.once(line, "approach_m")?;
                self.approach_m = Some(parse_f32(line, key, rest)?);
            }
            "runout_m" => {
                self.once(line, "runout_m")?;
                self.runout_m = Some(parse_f32(line, key, rest)?);
            }
            "weather" => self.weather_directive(line, rest)?,
            "objective" => {
                self.once(line, "objective")?;
                self.objective_directive(line, rest)?;
            }
            "course" => self.course_directive(line, rest)?,
            "surface" => self.surface_directive(line, rest)?,
            "cone" => {
                let mut parts = rest.split_whitespace();
                let s = parse_f32(line, "cone s", parts.next().unwrap_or(""))?;
                let lateral =
                    parse_f32(line, "cone lateral", parts.next().unwrap_or(""))?;
                if parts.next().is_some() {
                    return Err(err(line, "`cone` takes <s> <lateral>"));
                }
                self.cones.push(ConeDef { s, lateral });
            }
            _ => return Err(err(line, format!("unknown directive `{key}`"))),
        }
        Ok(())
    }

    fn weather_directive(
        &mut self,
        line: usize,
        rest: &str,
    ) -> Result<(), StageParseError> {
        for (key, value) in key_values(line, rest)? {
            let w = &mut self.weather;
            match key {
                "time" => {
                    w.time_of_day = match value {
                        "dawn" => TimeOfDay::Dawn,
                        "day" => TimeOfDay::Day,
                        "dusk" => TimeOfDay::Dusk,
                        "night" => TimeOfDay::Night,
                        _ => return Err(err(line, format!("unknown time `{value}`"))),
                    }
                }
                "precipitation" => {
                    w.precipitation = match value {
                        "none" => Precipitation::None,
                        "rain" => Precipitation::Rain,
                        "snow" => Precipitation::Snow,
                        "blizzard" => Precipitation::Blizzard,
                        _ => {
                            return Err(
                                err(line, format!("unknown precipitation `{value}`"))
                            )
                        }
                    }
                }
                "precipitation_rate" => {
                    w.precipitation_rate = parse_f32(line, key, value)?
                }
                "fog_density" => w.fog_density = parse_f32(line, key, value)?,
                "fog_color" => w.fog_color_linear = parse_rgb(line, key, value)?,
                "clear_color" => w.clear_color_srgb = parse_rgb(line, key, value)?,
                "sun_illuminance" => {
                    w.sun_illuminance = parse_f32(line, key, value)?
                }
                "sun_color" => w.sun_color_srgb = parse_rgb(line, key, value)?,
                "sun_dir" => w.sun_direction = parse_rgb(line, key, value)?,
                "ambient_color" => {
                    w.ambient_color_srgb = parse_rgb(line, key, value)?
                }
                "ambient_brightness" => {
                    w.ambient_brightness = parse_f32(line, key, value)?
                }
                "skybox_brightness" => {
                    w.skybox_brightness = parse_f32(line, key, value)?
                }
                "env_intensity" => w.env_intensity = parse_f32(line, key, value)?,
                "exposure_ev100" => {
                    w.exposure_ev100 = parse_f32(line, key, value)?
                }
                "headlights" => w.headlights = parse_bool(line, key, value)?,
                _ => return Err(err(line, format!("unknown weather key `{key}`"))),
            }
        }
        Ok(())
    }

    fn objective_directive(
        &mut self,
        line: usize,
        rest: &str,
    ) -> Result<(), StageParseError> {
        let mut kind = None;
        let (mut zone_start, mut zone_end, mut zone_max_speed) = (None, None, None);
        let mut objective = ObjectiveDef {
            kind: ObjectiveKind::ReachFinish,
            finish_s: 0.0,
            star3: StarThreshold::default(),
            star2: StarThreshold::default(),
        };
        for (key, value) in key_values(line, rest)? {
            match key {
                "kind" => kind = Some(value.to_string()),
                "finish_s" => self.finish_s = Some(parse_f32(line, key, value)?),
                "zone_start_s" => zone_start = Some(parse_f32(line, key, value)?),
                "zone_end_s" => zone_end = Some(parse_f32(line, key, value)?),
                "zone_max_speed_mps" => {
                    zone_max_speed = Some(parse_f32(line, key, value)?)
                }
                "star3_time_s" => {
                    objective.star3.max_time_s = Some(parse_f32(line, key, value)?)
                }
                "star3_max_rail" => {
                    objective.star3.max_rail_touches =
                        Some(parse_u32(line, key, value)?)
                }
                "star2_time_s" => {
                    objective.star2.max_time_s = Some(parse_f32(line, key, value)?)
                }
                "star2_max_rail" => {
                    objective.star2.max_rail_touches =
                        Some(parse_u32(line, key, value)?)
                }
                _ => return Err(err(line, format!("unknown objective key `{key}`"))),
            }
        }
        objective.kind = match kind.as_deref() {
            None | Some("reach_finish") => ObjectiveKind::ReachFinish,
            Some("stop_in_zone") => ObjectiveKind::StopInZone {
                zone_start_s: zone_start.ok_or_else(|| {
                    err(line, "stop_in_zone needs zone_start_s")
                })?,
                zone_end_s: zone_end
                    .ok_or_else(|| err(line, "stop_in_zone needs zone_end_s"))?,
                max_speed_mps: zone_max_speed,
            },
            Some(other) => {
                return Err(err(line, format!("unknown objective kind `{other}`")))
            }
        };
        self.objective = Some(objective);
        Ok(())
    }

    fn course_directive(
        &mut self,
        line: usize,
        rest: &str,
    ) -> Result<(), StageParseError> {
        let (shape_name, options) = match rest.split_once(char::is_whitespace) {
            Some((name, options)) => (name, options),
            None => (rest, ""),
        };
        let (mut length, mut radius, mut angle, mut direction) =
            (None, None, None, None);
        let (mut grade, mut banking) = (0.0, 0.0);
        for (key, value) in key_values(line, options)? {
            match key {
                "length" => length = Some(parse_f32(line, key, value)?),
                "radius" => radius = Some(parse_f32(line, key, value)?),
                "angle_deg" => angle = Some(parse_f32(line, key, value)?),
                "direction" => {
                    direction = Some(match value {
                        "left" => TurnDirection::Left,
                        "right" => TurnDirection::Right,
                        _ => {
                            return Err(
                                err(line, format!("unknown direction `{value}`"))
                            )
                        }
                    })
                }
                "grade_percent" => grade = parse_f32(line, key, value)?,
                "banking_deg" => banking = parse_f32(line, key, value)?,
                _ => return Err(err(line, format!("unknown course key `{key}`"))),
            }
        }
        let shape = match shape_name {
            "straight" => CourseShape::Straight {
                length_m: length
                    .ok_or_else(|| err(line, "straight course needs length="))?,
            },
            "curve" => CourseShape::Curve {
                radius_m: radius
                    .ok_or_else(|| err(line, "curve course needs radius="))?,
                angle_deg: angle
                    .ok_or_else(|| err(line, "curve course needs angle_deg="))?,
                direction: direction
                    .ok_or_else(|| err(line, "curve course needs direction="))?,
            },
            other => return Err(err(line, format!("unknown course shape `{other}`"))),
        };
        self.course_segments.push(CourseSegment {
            shape,
            grade_percent: grade,
            banking_deg: banking,
        });
        Ok(())
    }

    fn surface_directive(
        &mut self,
        line: usize,
        rest: &str,
    ) -> Result<(), StageParseError> {
        let mut parts = rest.split_whitespace();
        let kind_text = parts.next().unwrap_or("");
        let kind = SurfaceKind::parse(kind_text)
            .ok_or_else(|| err(line, format!("unknown surface kind `{kind_text}`")))?;
        let s_start = parse_f32(line, "surface s_start", parts.next().unwrap_or(""))?;
        let s_end = parse_f32(line, "surface s_end", parts.next().unwrap_or(""))?;
        let mut segment = SurfaceSegment {
            kind,
            s_start,
            s_end,
            lat_min: None,
            lat_max: None,
            mu: kind.mu(),
            texture: None,
            roughness: None,
        };
        for token in parts {
            let (key, value) = token
                .split_once('=')
                .ok_or_else(|| err(line, format!("expected key=value, got `{token}`")))?;
            match key {
                "mu" => segment.mu = parse_f32(line, key, value)?,
                "lat_min" => segment.lat_min = Some(parse_f32(line, key, value)?),
                "lat_max" => segment.lat_max = Some(parse_f32(line, key, value)?),
                "texture" => segment.texture = Some(value.to_string()),
                "roughness" => {
                    segment.roughness = Some(parse_f32(line, key, value)?)
                }
                _ => return Err(err(line, format!("unknown surface key `{key}`"))),
            }
        }
        self.surfaces.push(segment);
        Ok(())
    }

    fn finish(self) -> Result<StageDef, StageParseError> {
        let id = self.id.clone();
        let required = {
            let id = id.clone();
            move |field: &str| err(0, format!("stage `{id}` is missing `{field}`"))
        };
        let course = if self.course_segments.is_empty() {
            if self.half_width_m.is_some()
                || self.approach_m.is_some()
                || self.runout_m.is_some()
            {
                return Err(err(
                    0,
                    format!("stage `{id}` sets course dimensions but no `course` legs"),
                ));
            }
            None
        } else {
            Some(CourseDef {
                half_width_m: self.half_width_m.unwrap_or(6.0),
                approach_m: self.approach_m.unwrap_or(140.0),
                runout_m: self.runout_m.unwrap_or(160.0),
                segments: self.course_segments,
            })
        };
        let mut objective = self.objective;
        if let Some(objective) = objective.as_mut() {
            // finish_s defaults to the course length.
            objective.finish_s = self
                .finish_s
                .unwrap_or_else(|| course.as_ref().map_or(0.0, CourseDef::length_m));
        }
        Ok(StageDef {
            id,
            title: self.title.ok_or_else(|| required("title"))?,
            subtitle: self.subtitle.ok_or_else(|| required("subtitle"))?,
            vehicle: self.vehicle.ok_or_else(|| required("vehicle"))?,
            vehicle_label: self
                .vehicle_label
                .ok_or_else(|| required("vehicle_label"))?,
            card_art: self.card_art.ok_or_else(|| required("card_art"))?,
            unlocked: self.unlocked,
            steering_wheel_lock_deg: self
                .steering_wheel_lock_deg
                .ok_or_else(|| required("steering_lock_deg"))?,
            start: self.start,
            course,
            surfaces: self.surfaces,
            weather: self.weather,
            objective,
            cones: self.cones,
        })
    }
}

fn non_empty(line: usize, key: &str, rest: &str) -> Result<String, StageParseError> {
    if rest.is_empty() {
        Err(err(line, format!("`{key}` needs a value")))
    } else {
        Ok(rest.to_string())
    }
}

fn single_token(line: usize, key: &str, rest: &str) -> Result<String, StageParseError> {
    if rest.is_empty() || rest.split_whitespace().count() != 1 {
        Err(err(line, format!("`{key}` needs one token")))
    } else {
        Ok(rest.to_string())
    }
}

fn parse_f32(line: usize, key: &str, text: &str) -> Result<f32, StageParseError> {
    let value: f32 = text
        .parse()
        .map_err(|_| err(line, format!("`{key}` is not a number: `{text}`")))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(err(line, format!("`{key}` must be finite: `{text}`")))
    }
}

fn parse_u32(line: usize, key: &str, text: &str) -> Result<u32, StageParseError> {
    text.parse()
        .map_err(|_| err(line, format!("`{key}` is not a whole number: `{text}`")))
}

fn parse_bool(line: usize, key: &str, text: &str) -> Result<bool, StageParseError> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(err(line, format!("`{key}` must be true or false: `{text}`"))),
    }
}

fn parse_rgb(line: usize, key: &str, text: &str) -> Result<[f32; 3], StageParseError> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 3 {
        return Err(err(line, format!("`{key}` needs r,g,b: `{text}`")));
    }
    Ok([
        parse_f32(line, key, parts[0])?,
        parse_f32(line, key, parts[1])?,
        parse_f32(line, key, parts[2])?,
    ])
}

fn key_values<'a>(
    line: usize,
    rest: &'a str,
) -> Result<Vec<(&'a str, &'a str)>, StageParseError> {
    rest.split_whitespace()
        .map(|token| {
            token
                .split_once('=')
                .ok_or_else(|| err(line, format!("expected key=value, got `{token}`")))
        })
        .collect()
}

fn validate_stage(stage: &StageDef) -> Result<(), StageParseError> {
    let bad = |message: String| err(0, format!("stage `{}`: {message}", stage.id));
    if !(180.0..=1440.0).contains(&stage.steering_wheel_lock_deg) {
        return Err(bad(format!(
            "steering_lock_deg {} outside 180..=1440",
            stage.steering_wheel_lock_deg
        )));
    }
    let w = &stage.weather;
    if !(0.0..=0.05).contains(&w.fog_density) {
        return Err(bad(format!("fog_density {} outside 0..=0.05", w.fog_density)));
    }
    if !(0.0..=1.0).contains(&w.precipitation_rate) {
        return Err(bad("precipitation_rate outside 0..=1".into()));
    }
    for (name, rgb) in [
        ("fog_color", w.fog_color_linear),
        ("clear_color", w.clear_color_srgb),
        ("sun_color", w.sun_color_srgb),
        ("ambient_color", w.ambient_color_srgb),
    ] {
        if rgb.iter().any(|c| !(0.0..=1.0).contains(c)) {
            return Err(bad(format!("{name} component outside 0..=1")));
        }
    }
    if w.sun_direction.iter().all(|c| *c == 0.0) {
        return Err(bad("sun_dir must not be zero".into()));
    }
    if w.sun_illuminance < 0.0
        || w.ambient_brightness < 0.0
        || w.skybox_brightness < 0.0
        || w.env_intensity < 0.0
    {
        return Err(bad("lighting intensities must not be negative".into()));
    }

    // Course-dependent content needs a course to sit on.
    if stage.course.is_none()
        && (!stage.surfaces.is_empty()
            || stage.objective.is_some()
            || !stage.cones.is_empty())
    {
        return Err(bad(
            "surface/objective/cone data needs `course` legs".into(),
        ));
    }
    if stage.unlocked
        && (stage.course.is_none()
            || stage.objective.is_none()
            || stage.surfaces.is_empty())
    {
        return Err(bad(
            "unlocked stage needs course, surface and objective data".into(),
        ));
    }
    let Some(course) = &stage.course else { return Ok(()) };

    if !(2.0..=15.0).contains(&course.half_width_m) {
        return Err(bad(format!(
            "half_width_m {} outside 2..=15",
            course.half_width_m
        )));
    }
    if !(0.0..=1000.0).contains(&course.approach_m)
        || !(0.0..=1000.0).contains(&course.runout_m)
    {
        return Err(bad("approach_m/runout_m outside 0..=1000".into()));
    }
    for segment in &course.segments {
        match segment.shape {
            CourseShape::Straight { length_m } if length_m <= 0.0 => {
                return Err(bad("straight course length must be positive".into()))
            }
            CourseShape::Curve { radius_m, angle_deg, .. } => {
                if radius_m < 10.0 {
                    return Err(bad(format!("curve radius {radius_m} under 10 m")));
                }
                if !(0.0..=360.0).contains(&angle_deg) || angle_deg == 0.0 {
                    return Err(bad(format!(
                        "curve angle_deg {angle_deg} outside (0, 360]"
                    )));
                }
            }
            _ => {}
        }
        if !(-30.0..=30.0).contains(&segment.grade_percent) {
            return Err(bad(format!(
                "grade_percent {} outside -30..=30",
                segment.grade_percent
            )));
        }
        if !(-30.0..=30.0).contains(&segment.banking_deg) {
            return Err(bad(format!(
                "banking_deg {} outside -30..=30",
                segment.banking_deg
            )));
        }
    }
    let length = course.length_m();
    if !(10.0..=20_000.0).contains(&length) {
        return Err(bad(format!("course length {length} outside 10..=20000")));
    }

    let start = &stage.start;
    if start.s < -course.approach_m || start.s >= length {
        return Err(bad(format!("start_s {} outside the course", start.s)));
    }
    if start.lateral.abs() >= course.half_width_m {
        return Err(bad(format!(
            "start_lateral {} off the road",
            start.lateral
        )));
    }
    if !(0.0..=60.0).contains(&start.speed_mps) {
        return Err(bad(format!(
            "start_speed_mps {} outside 0..=60",
            start.speed_mps
        )));
    }

    for segment in &stage.surfaces {
        if segment.s_end <= segment.s_start {
            return Err(bad(format!(
                "surface segment {}..{} is empty",
                segment.s_start, segment.s_end
            )));
        }
        if segment.s_start < -course.approach_m
            || segment.s_end > length + course.runout_m
        {
            return Err(bad(format!(
                "surface segment {}..{} outside the dressed course",
                segment.s_start, segment.s_end
            )));
        }
        if !(0.03..=1.5).contains(&segment.mu) {
            return Err(bad(format!("surface mu {} outside 0.03..=1.5", segment.mu)));
        }
        if let (Some(min), Some(max)) = (segment.lat_min, segment.lat_max) {
            if max <= min {
                return Err(bad(format!("surface lateral band {min}..{max} is empty")));
            }
        }
        if segment
            .roughness
            .is_some_and(|r| !(0.0..=1.0).contains(&r))
        {
            return Err(bad("surface roughness outside 0..=1".into()));
        }
    }
    // The whole drivable rectangle must have a surface: check every
    // cell formed by the segment boundaries (split-mu strips add
    // lateral boundaries, overlays cover their base).
    if !stage.surfaces.is_empty() {
        let mut s_bounds = vec![0.0, length];
        let mut lat_bounds = vec![-course.half_width_m, course.half_width_m];
        for segment in &stage.surfaces {
            s_bounds.push(segment.s_start.clamp(0.0, length));
            s_bounds.push(segment.s_end.clamp(0.0, length));
            if let Some(min) = segment.lat_min {
                lat_bounds.push(min.clamp(-course.half_width_m, course.half_width_m));
            }
            if let Some(max) = segment.lat_max {
                lat_bounds.push(max.clamp(-course.half_width_m, course.half_width_m));
            }
        }
        for bounds in [&mut s_bounds, &mut lat_bounds] {
            bounds.sort_by(f32::total_cmp);
            bounds.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        }
        for s_pair in s_bounds.windows(2) {
            for lat_pair in lat_bounds.windows(2) {
                let s = (s_pair[0] + s_pair[1]) / 2.0;
                let lateral = (lat_pair[0] + lat_pair[1]) / 2.0;
                if !stage
                    .surfaces
                    .iter()
                    .any(|segment| segment.contains(s, lateral))
                {
                    return Err(bad(format!(
                        "no surface at s={s:.0} lateral={lateral:.1} (gap in the mu map)"
                    )));
                }
            }
        }
    }

    if let Some(objective) = &stage.objective {
        if objective.finish_s <= start.s || objective.finish_s > length {
            return Err(bad(format!(
                "finish_s {} outside (start_s, course length]",
                objective.finish_s
            )));
        }
        if let ObjectiveKind::StopInZone { zone_start_s, zone_end_s, .. } =
            objective.kind
        {
            if zone_start_s < 0.0 || zone_end_s > length || zone_end_s <= zone_start_s
            {
                return Err(bad(format!(
                    "stop zone {zone_start_s}..{zone_end_s} outside the course"
                )));
            }
        }
        for (name, threshold) in
            [("star3", objective.star3), ("star2", objective.star2)]
        {
            if threshold.max_time_s.is_some_and(|t| t <= 0.0) {
                return Err(bad(format!("{name}_time_s must be positive")));
            }
        }
        if let (Some(t3), Some(t2)) =
            (objective.star3.max_time_s, objective.star2.max_time_s)
        {
            if t3 > t2 {
                return Err(bad("star3 time threshold looser than star2".into()));
            }
        }
        if let (Some(r3), Some(r2)) = (
            objective.star3.max_rail_touches,
            objective.star2.max_rail_touches,
        ) {
            if r3 > r2 {
                return Err(bad("star3 rail threshold looser than star2".into()));
            }
        }
    }

    for cone in &stage.cones {
        if !(0.0..=length).contains(&cone.s)
            || cone.lateral.abs() > course.half_width_m
        {
            return Err(bad(format!(
                "cone at s={} lateral={} off the course",
                cone.s, cone.lateral
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage1() -> &'static StageDef {
        &catalog()[0]
    }

    #[test]
    fn builtin_catalog_is_the_eight_stage_lineup() {
        let stages = catalog();
        assert_eq!(stages.len(), 8);
        let titles: Vec<&str> = stages.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "블랙아이스 교량",
                "빙판 내리막 램프",
                "스플릿 노면",
                "눈보라 시내",
                "버스 펜듈럼",
                "산길 헤어핀",
                "트레일러 잭나이프 주의",
                "야간 빗길 고속도로",
            ]
        );
        let vehicles: Vec<VehicleKind> = stages.iter().map(|s| s.vehicle).collect();
        assert_eq!(
            vehicles,
            [
                VehicleKind::SedanRwd,
                VehicleKind::SuvAwd,
                VehicleKind::SedanRwd,
                VehicleKind::SuvAwd,
                VehicleKind::Bus,
                VehicleKind::SedanRwd,
                VehicleKind::Trailer,
                VehicleKind::SedanRwd,
            ]
        );
        // Per-stage card art, all distinct.
        let art: Vec<&str> = stages.iter().map(|s| s.card_art.as_str()).collect();
        let unique: std::collections::HashSet<&&str> = art.iter().collect();
        assert_eq!(unique.len(), 8, "card art must be per-stage: {art:?}");
        let locks: Vec<f32> =
            stages.iter().map(|s| s.steering_wheel_lock_deg).collect();
        assert_eq!(locks, [540.0, 576.0, 540.0, 576.0, 1080.0, 540.0, 900.0, 540.0]);
        // No locks: every stage is playable, with a sane length and a
        // 3-star time that asks for a brisk but reachable average
        // speed for its vehicle/surface (8..=22 m/s).
        for stage in stages {
            assert!(stage.is_playable(), "{} must be playable", stage.id);
            assert!(stage.unlocked, "{}", stage.id);
            let length = stage.course_length_m();
            assert!((900.0..=2000.0).contains(&length), "{} length {length}", stage.id);
            assert!(stage.finish_s() <= length && stage.finish_s() > length - 2.0,
                    "{} finish {} vs length {length}", stage.id, stage.finish_s());
            let star3 = stage.objective.unwrap().star3;
            let avg = length / star3.max_time_s.expect("star3 time");
            assert!((8.0..=22.0).contains(&avg), "{} star3 avg {avg} m/s", stage.id);
            assert_eq!(star3.max_rail_touches, Some(0), "{}", stage.id);
        }
        assert_eq!(initial_stage().id, "black_ice_bridge");

        // Stage 2: downhill + strictly decreasing curve radius on ice.
        let ramp = &stages[1];
        let radii: Vec<f32> = ramp.course.as_ref().unwrap().segments.iter()
            .filter_map(|seg| match seg.shape {
                CourseShape::Curve { radius_m, .. } => Some(radius_m),
                _ => None,
            }).collect();
        assert_eq!(radii, [260.0, 170.0, 110.0]);
        assert!(ramp.course.as_ref().unwrap().segments.iter()
            .all(|seg| seg.grade_percent < 0.0));
        assert_eq!(ramp.surface_at(500.0, -3.0).mu, SurfaceKind::BlackIce.mu());

        // Stage 3: split-mu flips sides mid-course.
        let split = &stages[2];
        assert_eq!(split.surface_at(400.0, 2.0).mu, SurfaceKind::DryAsphalt.mu());
        assert_eq!(split.surface_at(400.0, -2.0).mu, SurfaceKind::BlackIce.mu());
        assert_eq!(split.surface_at(650.0, 2.0).mu, SurfaceKind::BlackIce.mu());
        assert_eq!(split.surface_at(650.0, -2.0).mu, SurfaceKind::DryAsphalt.mu());

        // Stage 4: whiteout fog + blizzard + headlights.
        let blizzard = &stages[3];
        assert_eq!(blizzard.weather.precipitation, Precipitation::Blizzard);
        assert!(blizzard.weather.fog_density >= 0.008, "whiteout fog");
        assert!(blizzard.weather.headlights);

        // Stage 5: bus on snow curves.
        let bus = &stages[4];
        assert!(bus.course.as_ref().unwrap().segments.iter()
            .filter(|seg| seg.curvature() != 0.0).count() >= 2);
        assert_eq!(bus.surface_at(500.0, 0.0).mu, SurfaceKind::PackedSnow.mu());

        // Stage 6: real hairpins (angle >= 100 deg) with banking.
        let hairpin = &stages[5];
        let hairpins: Vec<&CourseSegment> = hairpin.course.as_ref().unwrap()
            .segments.iter()
            .filter(|seg| matches!(seg.shape,
                CourseShape::Curve { angle_deg, .. } if angle_deg >= 100.0))
            .collect();
        assert_eq!(hairpins.len(), 2);
        assert!(hairpins.iter().all(|seg| seg.banking_deg.abs() >= 5.0));

        // Stage 7: trailer downhill with ice patches on the curves.
        let trailer = &stages[6];
        assert!(trailer.course.as_ref().unwrap().segments.iter()
            .filter(|seg| seg.grade_percent <= -5.0).count() >= 3);
        assert_eq!(trailer.surface_at(530.0, 0.0).mu, SurfaceKind::BlackIce.mu());
        assert_eq!(trailer.surface_at(1060.0, 0.0).mu, SurfaceKind::BlackIce.mu());

        // Stage 8: night + rain + wet mu + headlights, dim sun.
        let night = &stages[7];
        assert_eq!(night.weather.time_of_day, TimeOfDay::Night);
        assert_eq!(night.weather.precipitation, Precipitation::Rain);
        assert!(night.weather.headlights);
        assert!(night.weather.sun_illuminance < 1000.0);
        assert_eq!(night.surface_at(300.0, 0.0).mu, SurfaceKind::WetAsphalt.mu());
        assert_eq!(night.surface_at(1000.0, 0.0).mu, 0.45);
    }

    #[test]
    fn stage1_definition_matches_hardcoded_original() {
        let stage = stage1();
        assert_eq!(stage.vehicle, VehicleKind::SedanRwd);
        assert_eq!(
            stage.vehicle_spec().unwrap().steering_wheel_lock_deg,
            540.0
        );
        assert_eq!(stage.start.speed_mps, 18.0);
        assert_eq!(stage.course_length_m(), 1400.0);
        assert_eq!(stage.road_half_width_m(), 6.0);
        assert_eq!(stage.finish_s(), 1400.0);
        let course = stage.course.as_ref().unwrap();
        assert_eq!(course.approach_m, 140.0);
        assert_eq!(course.runout_m, 160.0);
        // Straight course generates exactly the old straight_x
        // endpoints: -140 (approach) to 1400 + 160 (runout).
        assert_eq!(
            course.centerline_points(),
            [
                CoursePoint { x: -140.0, y: 0.0, z: 0.0 },
                CoursePoint { x: 1560.0, y: 0.0, z: 0.0 },
            ]
        );
        let cones: Vec<(f32, f32)> =
            stage.cones.iter().map(|c| (c.s, c.lateral)).collect();
        assert_eq!(
            cones,
            [
                (180.0, 2.0),
                (320.0, -2.5),
                (430.0, 1.0),
                (700.0, -1.5),
                (820.0, 2.5),
                (1000.0, 0.0),
                (1250.0, -2.0),
            ]
        );
        // Daytime weather is the pre-refactor lighting exactly.
        assert_eq!(stage.weather, WeatherDef::default());
        // Star rules: clean + under 80 s = 3, up to 2 rail touches
        // = 2, any other finish = 1. 80.0 itself is not under 80.
        let objective = stage.objective.unwrap();
        assert_eq!(objective.stars(79.9, 0), 3);
        assert_eq!(objective.stars(80.0, 0), 2);
        assert_eq!(objective.stars(10.0, 1), 2);
        assert_eq!(objective.stars(10.0, 2), 2);
        assert_eq!(objective.stars(10.0, 3), 1);
    }

    #[test]
    fn stage1_surface_lookup_matches_old_zones() {
        let stage = stage1();
        // (s, mu, HUD name) including every zone boundary and the
        // out-of-course fallbacks the old Zone::at provided.
        let cases = [
            (-500.0, 0.62, "WET ASPHALT"),
            (0.0, 0.62, "WET ASPHALT"),
            (249.9, 0.62, "WET ASPHALT"),
            (250.0, 0.14, "BLACK ICE"),
            (599.9, 0.14, "BLACK ICE"),
            (600.0, 0.28, "PACKED SNOW"),
            (899.9, 0.28, "PACKED SNOW"),
            (900.0, 0.95, "DRY ASPHALT"),
            (1099.9, 0.95, "DRY ASPHALT"),
            (1100.0, 0.14, "BLACK ICE"),
            (1199.9, 0.14, "BLACK ICE"),
            (1200.0, 0.95, "DRY ASPHALT"),
            (1400.0, 0.95, "DRY ASPHALT"),
            (9999.0, 0.95, "DRY ASPHALT"),
        ];
        for (s, mu, name) in cases {
            for lateral in [-5.0, 0.0, 5.0] {
                let surface = stage.surface_at(s, lateral);
                assert_eq!((surface.mu, surface.name), (mu, name), "s={s}");
            }
        }
        // Environment ribbons keep their textures/roughness per zone.
        let visuals: Vec<(&str, f32)> = stage
            .surfaces
            .iter()
            .map(|seg| (seg.texture_stem(), seg.roughness()))
            .collect();
        assert_eq!(
            visuals,
            [
                ("asphalt_01", 0.55),
                ("asphalt_snow", 0.07),
                ("snow_02", 0.85),
                ("asphalt_01", 0.9),
                ("asphalt_snow", 0.07),
                ("asphalt_01", 0.9),
            ]
        );
    }

    const SPLIT_MU_STAGE: &str = r#"
stage split_mu_test
title 분할 노면
subtitle 왼쪽 건조 오른쪽 빙판
vehicle sedan_rwd
vehicle_label 후륜 세단
card_art stage-sedan
unlocked true
steering_lock_deg 540
start_speed_mps 15
weather time=night precipitation=snow precipitation_rate=0.6 fog_density=0.01 headlights=true
objective kind=reach_finish star3_time_s=60 star3_max_rail=0 star2_time_s=90 star2_max_rail=2
course straight length=800 grade_percent=0 banking_deg=0
surface dry_asphalt 0 200
surface black_ice 200 600
surface dry_asphalt 200 600 lat_min=0
surface packed_snow 200 600 lat_max=-2
surface wet_asphalt 600 800 mu=0.5
end
"#;

    #[test]
    fn split_mu_segments_lookup_by_lateral_band() {
        let stages = parse_stage_data(SPLIT_MU_STAGE).unwrap();
        let stage = &stages[0];
        assert!(stage.is_playable());
        // finish_s defaulted to the course length.
        assert_eq!(stage.finish_s(), 800.0);
        // Night/fog weather parsed.
        assert_eq!(stage.weather.time_of_day, TimeOfDay::Night);
        assert_eq!(stage.weather.precipitation, Precipitation::Snow);
        assert_eq!(stage.weather.fog_density, 0.01);
        assert!(stage.weather.headlights);
        // 200..600: left half (lateral >= 0) dry overlay, centre
        // strip black-ice base, far right packed-snow overlay.
        assert_eq!(stage.surface_at(400.0, 3.0).mu, 0.95);
        assert_eq!(stage.surface_at(400.0, 0.0).mu, 0.95);
        assert_eq!(stage.surface_at(400.0, -1.0).mu, 0.14);
        assert_eq!(stage.surface_at(400.0, -2.0).mu, 0.14);
        assert_eq!(stage.surface_at(400.0, -3.0).mu, 0.28);
        // mu override on the last segment.
        assert_eq!(stage.surface_at(700.0, 0.0).mu, 0.5);
        assert_eq!(stage.surface_at(700.0, 0.0).name, "WET ASPHALT");
    }

    #[test]
    fn curve_slope_banking_course_generates_centerline() {
        let text = r#"
stage curve_test
title 곡선
subtitle 내리막 커브
vehicle suv_awd
vehicle_label SUV
card_art stage-suv
unlocked true
steering_lock_deg 576
objective kind=stop_in_zone zone_start_s=500 zone_end_s=560 zone_max_speed_mps=1
course straight length=300 grade_percent=-6 banking_deg=0
course curve radius=100 angle_deg=90 direction=left grade_percent=-4 banking_deg=5
course straight length=200 grade_percent=0 banking_deg=0
surface packed_snow 0 700
end
"#;
        let stages = parse_stage_data(text).unwrap();
        let stage = &stages[0];
        let course = stage.course.as_ref().unwrap();
        // 300 + quarter circle r=100 + 200.
        let expected = 500.0 + 100.0 * std::f32::consts::FRAC_PI_2;
        assert!((course.length_m() - expected).abs() < 0.01);
        // Slope/banking profile follows the legs.
        assert_eq!(course.profile_at(100.0).grade_percent, -6.0);
        let curve_profile = course.profile_at(350.0);
        assert_eq!(curve_profile.grade_percent, -4.0);
        assert_eq!(curve_profile.banking_deg, 5.0);
        assert_eq!(course.profile_at(9999.0).grade_percent, 0.0);
        // Centerline: approach start, then the course turns left
        // (world -z) and descends; the final straight heads along
        // -z, so x stops growing after the curve.
        let points = course.centerline_points();
        assert_eq!(points.first().unwrap().x, -140.0);
        let last = points.last().unwrap();
        // x: 300 straight + 100 curve run; z: -(100 curve + 200
        // straight + 160 runout); y: -18 - 2pi drop.
        assert!((last.x - 400.0).abs() < 0.5, "last {last:?}");
        assert!((last.z + 460.0).abs() < 0.5, "last {last:?}");
        assert!(last.y < -24.0 && last.y > -25.0, "last {last:?}");
        // Curve/slope/banking are simulated now, but stop_in_zone is
        // not evaluated yet, so this stage stays unplayable.
        assert!(!stage.is_playable());
        // Curvature sign/magnitude follow the legs.
        assert_eq!(course.profile_at(100.0).curvature, 0.0);
        assert!((course.profile_at(350.0).curvature - 0.01).abs() < 1e-6);
        // Approach is flat; transitions ease instead of stepping.
        assert_eq!(course.profile_at(-100.0), CourseProfile::FLAT);
        let eased = course.profile_at(300.0).grade_percent;
        assert!(eased < -4.0 && eased > -6.0, "eased grade {eased}");
    }

    #[test]
    fn eight_stages_are_data_only() {
        // The planned 8-stage lineup needs no code change: eight
        // definitions parse, validate and resolve surfaces.
        let mut text = String::new();
        for i in 0..8 {
            text.push_str(&format!(
                "stage stage_{i}\ntitle 스테이지 {i}\nsubtitle 설명 {i}\n\
                 vehicle sedan_rwd\nvehicle_label 후륜 세단\ncard_art stage-sedan\n\
                 unlocked true\nsteering_lock_deg 540\nstart_speed_mps 10\n\
                 objective kind=reach_finish star3_time_s=60 star3_max_rail=0 star2_max_rail=2\n\
                 course straight length={}\nsurface wet_asphalt 0 {}\nend\n",
                600 + i * 100,
                600 + i * 100,
            ));
        }
        let stages = parse_stage_data(&text).unwrap();
        assert_eq!(stages.len(), 8);
        assert!(stages.iter().all(StageDef::is_playable));
        assert_eq!(stages[7].course_length_m(), 1300.0);
        assert_eq!(stages[7].surface_at(650.0, 0.0).mu, 0.62);
    }

    #[test]
    fn parser_rejects_bad_definitions() {
        let valid = SPLIT_MU_STAGE;
        let cases: Vec<(String, &str)> = vec![
            (valid.replace("unlocked true", "unlocked yes"), "true or false"),
            (valid.replace("steering_lock_deg 540", "steering_lock_deg fast"), "not a number"),
            (valid.replace("vehicle sedan_rwd", "vehicle rocket"), "unknown vehicle"),
            (valid.replace("surface dry_asphalt 0 200", "surface lava 0 200"), "unknown surface kind"),
            (valid.replace("fog_density=0.01", "fog_density=0.5"), "fog_density"),
            (valid.replace("title 분할 노면", "title 분할 노면\ntitle 중복"), "duplicate"),
            (valid.replace("\nend\n", "\n"), "missing its `end`"),
            (format!("{valid}\n{valid}"), "duplicate stage id"),
            (valid.replace("course straight", "course loop"), "unknown course shape"),
            (valid.replace("weather time=night", "weather time=midnight"), "unknown time"),
            (valid.replace("objective kind=reach_finish", "objective kind=fly"), "unknown objective kind"),
            ("bogus 1\n".to_string(), "outside a stage block"),
            (valid.replace("end\n", "bogus 1\nend\n"), "unknown directive"),
        ];
        for (text, needle) in cases {
            let error = parse_stage_data(&text).unwrap_err();
            assert!(
                error.message.contains(needle),
                "expected `{needle}` in `{error}`"
            );
        }
    }

    #[test]
    fn validation_rejects_incoherent_stages() {
        let valid = SPLIT_MU_STAGE;
        let cases: Vec<(String, &str)> = vec![
            // Gap in the mu map (200..600 base removed; strips do
            // not cover the centre band).
            (valid.replace("surface black_ice 200 600\n", ""), "gap in the mu map"),
            (valid.replace("mu=0.5", "mu=3"), "mu"),
            (valid.replace("surface wet_asphalt 600 800", "surface wet_asphalt 800 600"), "empty"),
            (valid.replace("star3_max_rail=0", "star3_max_rail=5"), "star3 rail"),
            (valid.replace("star3_time_s=60", "star3_time_s=120"), "star3 time"),
            (valid.replace("length=800", "length=0"), "positive"),
            (
                valid.replace(
                    "course straight length=800 grade_percent=0 banking_deg=0",
                    "course curve radius=5 angle_deg=90 direction=left",
                ),
                "radius",
            ),
            (
                valid.replace("grade_percent=0", "grade_percent=-45"),
                "grade_percent",
            ),
            // Unlocked without an objective.
            (
                valid.replace(
                    "objective kind=reach_finish star3_time_s=60 star3_max_rail=0 star2_time_s=90 star2_max_rail=2\n",
                    "",
                ),
                "unlocked stage needs",
            ),
            // Cone off the course.
            (valid.replace("end\n", "cone 900 0\nend\n"), "cone"),
        ];
        for (text, needle) in cases {
            let error = parse_stage_data(&text).unwrap_err();
            assert!(
                error.message.contains(needle),
                "expected `{needle}` in `{error}`"
            );
        }
    }
}
