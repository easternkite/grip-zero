//! Four-wheel vehicle dynamics for GRIP ZERO (pure Rust, no engine dependency).
//!
//! Model: planar rigid body (surge, sway, yaw) with four independent wheels. Every wheel has
//! its own spin speed, normal load (static + longitudinal + lateral weight transfer), slip ratio,
//! slip angle and a combined-slip Magic-Formula tyre force clipped by a friction ellipse.
//! Drivetrain: engine (inertia + throttle lag) -> torque converter with lock-up ->
//! gearbox (auto shift map / manual / neutral, timed shifts with torque interruption)
//! -> open differential. Mild ABS/TCS model the standard-fit driver aids of a modern
//! sedan. Tyres: combined-slip Magic-Formula curve with load sensitivity and
//! relaxation-length force lag, tuned for progressive breakaway on low-mu surfaces.

use std::f32::consts::PI;

pub const G: f32 = 9.81;
pub const FIXED_DT: f32 = 1.0 / 240.0;
/// Duration of one automatic gear change (torque interruption window).
pub const SHIFT_TIME: f32 = 0.38;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drivetrain {
    Fwd,
    Rwd,
    Awd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearMode {
    Auto,
    Manual,
}

#[derive(Clone, Debug)]
pub struct VehicleSpec {
    pub name: &'static str,
    pub mass: f32,
    pub wheelbase: f32,
    pub track: f32,
    pub cg_height: f32,
    /// Fraction of the weight carried by the front axle.
    pub front_weight: f32,
    pub yaw_inertia: f32,
    pub drivetrain: Drivetrain,
    pub peak_torque_nm: f32,
    pub idle_rpm: f32,
    pub redline_rpm: f32,
    pub gear_ratios: Vec<f32>,
    pub reverse_ratio: f32,
    pub final_drive: f32,
    pub wheel_radius: f32,
    pub wheel_inertia: f32,
    pub max_brake_torque: f32,
    pub max_steer: f32,
    /// Steering wheel travel lock-to-lock in degrees (sedan 540 = +/-270).
    /// Drives the virtual touch wheel and cockpit wheel rotation.
    pub steering_wheel_lock_deg: f32,
    pub drag_area: f32,
}

impl VehicleSpec {
    pub fn sports_rwd() -> Self {
        // Stage-1 sedan, tuned to a Grandeur-class 3.0 NA reference:
        // ~285 Nm, 6500 rpm redline, 8-speed automatic ratios.
        Self {
            name: "3.0 NA Sedan (RWD)",
            mass: 1580.0,
            wheelbase: 2.89,
            track: 1.62,
            cg_height: 0.52,
            front_weight: 0.54,
            yaw_inertia: 2600.0,
            drivetrain: Drivetrain::Rwd,
            peak_torque_nm: 310.0,
            idle_rpm: 750.0,
            redline_rpm: 6500.0,
            gear_ratios: vec![4.81, 3.27, 2.24, 1.61, 1.20, 0.95, 0.76, 0.62],
            reverse_ratio: 3.87,
            final_drive: 3.51,
            wheel_radius: 0.34,
            wheel_inertia: 1.6,
            max_brake_torque: 5200.0,
            max_steer: 0.52,
            steering_wheel_lock_deg: 540.0,
            drag_area: 0.66,
        }
    }

    pub fn suv_awd() -> Self {
        Self {
            name: "Trail SUV (AWD)",
            mass: 2050.0,
            wheelbase: 2.85,
            track: 1.64,
            cg_height: 0.74,
            front_weight: 0.54,
            yaw_inertia: 3300.0,
            drivetrain: Drivetrain::Awd,
            peak_torque_nm: 480.0,
            idle_rpm: 800.0,
            redline_rpm: 6200.0,
            gear_ratios: vec![4.2, 2.5, 1.65, 1.2, 0.95, 0.78],
            reverse_ratio: 3.6,
            final_drive: 3.9,
            wheel_radius: 0.37,
            wheel_inertia: 2.2,
            max_brake_torque: 6800.0,
            max_steer: 0.5,
            steering_wheel_lock_deg: 576.0,
            drag_area: 0.95,
        }
    }

    pub fn delivery_fwd() -> Self {
        Self {
            name: "Delivery Van (FWD)",
            mass: 3200.0,
            wheelbase: 3.4,
            track: 1.75,
            cg_height: 1.05,
            front_weight: 0.48,
            yaw_inertia: 6800.0,
            drivetrain: Drivetrain::Fwd,
            peak_torque_nm: 520.0,
            idle_rpm: 800.0,
            redline_rpm: 4800.0,
            gear_ratios: vec![4.6, 2.7, 1.7, 1.2, 0.9, 0.72],
            reverse_ratio: 4.0,
            final_drive: 4.3,
            wheel_radius: 0.42,
            wheel_inertia: 3.2,
            max_brake_torque: 9800.0,
            max_steer: 0.46,
            steering_wheel_lock_deg: 720.0,
            drag_area: 1.6,
        }
    }

}

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// -1 (left) .. +1 (right)
    pub steer: f32,
    pub throttle: f32,
    pub brake: f32,
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selector {
    Park,
    Reverse,
    Neutral,
    Drive,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WheelState {
    pub omega: f32,
    pub load_n: f32,
    pub slip_ratio: f32,
    pub slip_angle: f32,
    pub fx: f32,
    pub fy: f32,
    /// 0..1 fraction of the friction limit currently used.
    pub usage: f32,
}

/// Wheel order: FL, FR, RL, RR.
pub const FL: usize = 0;
pub const FR: usize = 1;
pub const RL: usize = 2;
pub const RR: usize = 3;

#[derive(Clone, Debug)]
pub struct Vehicle {
    pub spec: VehicleSpec,
    /// World plane position (forward axis of the road is +x).
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    /// Body-frame velocities and yaw rate.
    pub vx: f32,
    pub vy: f32,
    pub yaw_rate: f32,
    pub steer_angle: f32,
    pub wheels: [WheelState; 4],
    pub selector: Selector,
    pub mode: GearMode,
    pub gear: usize,
    pub rpm: f32,
    pub ax: f32,
    pub ay: f32,
    pub pitch: f32,
    pub roll: f32,
    pub shift_cooldown: f32,
    /// Lagged throttle actually delivered to the engine (tip-in smoothing).
    pub throttle_actual: f32,
    /// Seconds remaining in an in-progress gear change (0 = not shifting).
    pub shift_timer: f32,
    /// Gear being engaged at the midpoint of the current shift.
    pub pending_gear: Option<usize>,
    /// How long a kickdown condition has persisted (kickdown delay).
    pub kickdown_timer: f32,
    /// TCS torque factor 0.25..1 (1 = no intervention).
    pub tcs_factor: f32,
    /// Torque-converter lock-up clutch engaged.
    pub lockup: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub mu: f32,
    pub name: &'static str,
}

/// Copyable snapshot of the scalar VehicleSpec fields used per substep.
#[derive(Clone, Copy)]
struct SpecScalars {
    mass: f32,
    wheelbase: f32,
    track: f32,
    cg_height: f32,
    front_weight: f32,
    yaw_inertia: f32,
    drivetrain: Drivetrain,
    peak_torque_nm: f32,
    idle_rpm: f32,
    redline_rpm: f32,
    gear_count: usize,
    wheel_radius: f32,
    wheel_inertia: f32,
    max_brake_torque: f32,
    max_steer: f32,
    drag_area: f32,
}

impl SpecScalars {
    fn from(spec: &VehicleSpec) -> Self {
        Self {
            mass: spec.mass,
            wheelbase: spec.wheelbase,
            track: spec.track,
            cg_height: spec.cg_height,
            front_weight: spec.front_weight,
            yaw_inertia: spec.yaw_inertia,
            drivetrain: spec.drivetrain,
            peak_torque_nm: spec.peak_torque_nm,
            idle_rpm: spec.idle_rpm,
            redline_rpm: spec.redline_rpm,
            gear_count: spec.gear_ratios.len(),
            wheel_radius: spec.wheel_radius,
            wheel_inertia: spec.wheel_inertia,
            max_brake_torque: spec.max_brake_torque,
            max_steer: spec.max_steer,
            drag_area: spec.drag_area,
        }
    }
    fn a(&self) -> f32 {
        self.wheelbase * (1.0 - self.front_weight)
    }
    fn b(&self) -> f32 {
        self.wheelbase * self.front_weight
    }
}

impl Vehicle {
    pub fn new(spec: VehicleSpec, x: f32, y: f32, heading: f32, speed: f32) -> Self {
        let mut v = Self {
            x,
            y,
            heading,
            vx: speed,
            vy: 0.0,
            yaw_rate: 0.0,
            steer_angle: 0.0,
            wheels: [WheelState::default(); 4],
            selector: Selector::Drive,
            mode: GearMode::Auto,
            gear: 1,
            rpm: spec.idle_rpm,
            ax: 0.0,
            ay: 0.0,
            pitch: 0.0,
            roll: 0.0,
            shift_cooldown: 0.0,
            throttle_actual: 0.0,
            shift_timer: 0.0,
            pending_gear: None,
            kickdown_timer: 0.0,
            tcs_factor: 1.0,
            lockup: false,
            spec,
        };
        // Start in a gear that matches the initial speed (the game spawns
        // rolling at 18 m/s): pick the gear whose turbine rpm sits in the
        // mid range instead of bouncing off the limiter in 1st.
        if speed > 1.0 {
            let wheel_rpm = speed / v.spec.wheel_radius * 60.0 / (2.0 * PI);
            let mut best = 1usize;
            let mut best_err = f32::MAX;
            for (i, ratio) in v.spec.gear_ratios.iter().enumerate() {
                let rpm = wheel_rpm * ratio * v.spec.final_drive;
                let err = (rpm - v.spec.redline_rpm * 0.45).abs();
                if err < best_err {
                    best_err = err;
                    best = i + 1;
                }
            }
            v.gear = best;
            v.rpm = (wheel_rpm * v.spec.gear_ratios[best - 1] * v.spec.final_drive)
                .clamp(v.spec.idle_rpm, v.spec.redline_rpm);
        }
        let w = speed / v.spec.wheel_radius;
        for wheel in &mut v.wheels {
            wheel.omega = w;
        }
        v
    }

    pub fn speed(&self) -> f32 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }

    pub fn speed_kmh(&self) -> f32 {
        self.speed() * 3.6
    }

    /// Body slip angle at the CG in degrees.
    pub fn body_slip_deg(&self) -> f32 {
        if self.vx.abs() < 1.0 {
            0.0
        } else {
            (self.vy / self.vx.abs()).atan().to_degrees()
        }
    }

    pub fn shift_up(&mut self) {
        self.mode = GearMode::Manual;
        let target = (self.gear + 1).min(self.spec.gear_ratios.len());
        self.begin_shift(target);
    }

    pub fn shift_down(&mut self) {
        self.mode = GearMode::Manual;
        let target = self.gear.saturating_sub(1).max(1);
        self.begin_shift(target);
    }

    /// Start a timed gear change: torque is interrupted over SHIFT_TIME
    /// and the new ratio engages at the midpoint, like a real automatic.
    fn begin_shift(&mut self, target: usize) {
        if target == self.gear || self.shift_timer > 0.0 {
            return;
        }
        self.pending_gear = Some(target);
        self.shift_timer = SHIFT_TIME;
        self.shift_cooldown = SHIFT_TIME + 0.55;
        self.lockup = false;
        self.kickdown_timer = 0.0;
    }

    pub fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            GearMode::Auto => GearMode::Manual,
            GearMode::Manual => GearMode::Auto,
        };
    }

    pub fn cycle_selector(&mut self) {
        self.selector = match self.selector {
            Selector::Drive => Selector::Neutral,
            Selector::Neutral => Selector::Drive,
            Selector::Reverse => Selector::Neutral,
            Selector::Park => Selector::Drive,
        };
    }

    fn engine_torque(&self, rpm: f32) -> f32 {
        let s = &self.spec;
        let x = ((rpm - s.idle_rpm) / (s.redline_rpm - s.idle_rpm)).clamp(0.0, 1.2);
        // Naturally-aspirated curve: strong from low rpm, broad plateau
        // peaking around 30-50% of the rev range, gentle falloff to the
        // redline (peak power just below the limiter).
        let curve = if x < 0.30 {
            0.72 + 0.28 * (x / 0.30)
        } else {
            1.0 - 0.16 * ((x - 0.30) / 0.70).powi(2)
        };
        (s.peak_torque_nm * curve).max(0.0)
    }

    fn overall_ratio(&self) -> f32 {
        let s = &self.spec;
        match self.selector {
            Selector::Park | Selector::Neutral => 0.0,
            Selector::Reverse => -s.reverse_ratio * s.final_drive,
            Selector::Drive => s.gear_ratios[self.gear - 1] * s.final_drive,
        }
    }

    /// Magic-formula-like friction curve: returns the fraction (0..1.05) of mu*Fz for a
    /// normalised combined slip `sigma` (1.0 == peak).
    fn curve(sigma: f32) -> f32 {
        // Peak at sigma ~= 1.0, then a gradual falloff: ~95% at sigma 2,
        // ~86% at sigma 5, asymptote ~76% (sliding mu below peak mu, as on
        // real tyres). The previous coefficients peaked at sigma 1.46 and
        // stayed above 92% everywhere, so breakaway gave almost no force
        // cue before the car was fully sliding.
        let b = 1.9;
        let c = 1.45;
        let e = 0.1;
        let bs = b * sigma;
        (c * (bs - e * (bs - bs.atan())).atan()).sin()
    }

    #[allow(dead_code)] // 240 Hz reference entry, used by tests
    pub fn step(&mut self, input: Controls, surface_at: &dyn Fn(f32, f32) -> Surface, dt: f32) {
        self.step_hz(input, surface_at, dt, 1.0 / FIXED_DT);
    }

    /// Step at an explicit substep rate. Desktop/web use 240 Hz; mobile
    /// uses 120 Hz for thermals (half the substeps). The tyre/wheel
    /// integration stays stable at 120 Hz -- forces are friction-limited
    /// (especially on ice, mu 0.12) and wheel-speed updates are damped by
    /// the brake-torque clamp -- which the 120 Hz tests below verify
    /// against the 240 Hz reference behaviour.
    pub fn step_hz(&mut self, input: Controls, surface_at: &dyn Fn(f32, f32) -> Surface, dt: f32, hz: f32) {
        let fixed_dt = 1.0 / hz.max(1.0);
        let steps = ((dt / fixed_dt).round() as usize).max(1);
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.substep(input, surface_at, h);
        }
    }

    fn substep(&mut self, input: Controls, surface_at: &dyn Fn(f32, f32) -> Surface, dt: f32) {
        // Copy the scalar spec fields instead of cloning the whole spec
        // (which allocated the gear-ratio Vec on every substep).
        let spec = SpecScalars::from(&self.spec);
        let throttle = input.throttle.clamp(0.0, 1.0);
        let brake = input.brake.clamp(0.0, 1.0);

        // Steering: rate limited like a driver winding a 540-degree wheel
        // (full lock-to-lock in ~0.65 s), with speed-sensitive authority:
        // full input at speed asks for roughly the dry-grip lateral limit
        // instead of several times it. The old map still allowed 0.27 rad
        // at 100 km/h (3x the angle the tyres can use), so any big input
        // saturated the front axle instantly and the rear followed with no
        // build-up -- the abrupt wet/ice slide Bennett reported.
        let speed = self.speed();
        let lock = (34.0 / (speed * speed + 34.0 / spec.max_steer)).min(spec.max_steer);
        let target = input.steer.clamp(-1.0, 1.0) * lock;
        let rate = 1.6 * dt;
        self.steer_angle += (target - self.steer_angle).clamp(-rate, rate);

        // Throttle tip-in lag: the pedal asks, the engine follows over
        // ~0.1 s (drive-by-wire + intake filling), so torque never steps.
        let tau = if throttle > self.throttle_actual { 0.10 } else { 0.05 };
        self.throttle_actual += (throttle - self.throttle_actual) * (dt / tau).min(1.0);
        let thr = self.throttle_actual;

        // Automatic gearbox: throttle-dependent shift map. Light throttle
        // upshifts early (~2300 rpm), full throttle holds to ~6150 rpm;
        // kickdown needs the condition to persist ~0.22 s (the delay a
        // real automatic takes to decide) and never targets a gear that
        // would over-rev.
        self.shift_cooldown = (self.shift_cooldown - dt).max(0.0);
        if self.shift_timer > 0.0 {
            self.shift_timer -= dt;
            if self.shift_timer <= SHIFT_TIME * 0.5 {
                if let Some(target) = self.pending_gear.take() {
                    self.gear = target;
                }
            }
            if self.shift_timer <= 0.0 {
                self.shift_timer = 0.0;
                self.pending_gear = None;
            }
        } else if self.mode == GearMode::Auto
            && self.selector == Selector::Drive
            && self.shift_cooldown <= 0.0
        {
            let range = spec.redline_rpm - spec.idle_rpm;
            let up_rpm = spec.idle_rpm + range * (0.22 + 0.72 * thr.powf(1.5));
            let down_rpm = spec.idle_rpm + range * (0.10 + 0.55 * thr * thr);
            if self.rpm > up_rpm && self.gear < spec.gear_count {
                self.begin_shift(self.gear + 1);
            } else if self.rpm < down_rpm && self.gear > 1 {
                // A deep kickdown (full pedal, rpm far below the map)
                // drops two gears at once, as an 8-speed does.
                let drop = if thr > 0.9 && self.gear > 2 && self.rpm < down_rpm * 0.78 {
                    2
                } else {
                    1
                };
                // Resulting rpm after the downshift must stay usable.
                let step = self.spec.gear_ratios[self.gear - 1 - drop]
                    / self.spec.gear_ratios[self.gear - 1];
                if self.rpm * step < spec.redline_rpm * 0.92 {
                    if thr > 0.75 {
                        self.kickdown_timer += dt;
                        if self.kickdown_timer >= 0.22 {
                            self.begin_shift(self.gear - drop);
                        }
                    } else {
                        self.begin_shift(self.gear - drop);
                    }
                }
            } else {
                self.kickdown_timer = 0.0;
            }
        }
        // Torque interruption during a shift: full cut at the midpoint,
        // ramping back as the new clutch pack engages.
        let shift_factor = if self.shift_timer > 0.0 {
            let phase = 1.0 - self.shift_timer / SHIFT_TIME;
            0.15 + 0.85 * (2.0 * phase - 1.0).abs()
        } else {
            1.0
        };

        // Normal loads with weight transfer from last step's accelerations.
        let a = spec.a();
        let b = spec.b();
        let weight = spec.mass * G;
        let long_t = spec.mass * self.ax * spec.cg_height / spec.wheelbase;
        let lat_t_total = spec.mass * self.ay * spec.cg_height / spec.track;
        let front_static = weight * b / spec.wheelbase;
        let rear_static = weight * a / spec.wheelbase;
        let front_axle = (front_static - long_t).max(weight * 0.08);
        let rear_axle = (rear_static + long_t).max(weight * 0.08);
        // Lateral transfer split by axle stiffness (front slightly stiffer).
        let front_share = 0.55;
        let dfz_front = lat_t_total * front_share;
        let dfz_rear = lat_t_total * (1.0 - front_share);
        // Positive ay (acceleration to the left) loads the right wheels.
        let loads = [
            (front_axle * 0.5 - dfz_front).max(weight * 0.02),
            (front_axle * 0.5 + dfz_front).max(weight * 0.02),
            (rear_axle * 0.5 - dfz_rear).max(weight * 0.02),
            (rear_axle * 0.5 + dfz_rear).max(weight * 0.02),
        ];

        // --- Powertrain -------------------------------------------------
        // Engine speed is a state with inertia, coupled to the wheels
        // through a torque converter -- NOT derived from wheel speed.
        // (Deriving rpm from driven-wheel omega meant full throttle spun
        // the wheels, rpm instantly read ~7000, and the gearbox upshifted
        // through three gears from standstill.)
        let ratio = self.overall_ratio();
        let driven: &[usize] = match spec.drivetrain {
            Drivetrain::Fwd => &[FL, FR],
            Drivetrain::Rwd => &[RL, RR],
            Drivetrain::Awd => &[FL, FR, RL, RR],
        };
        let mean_omega = driven.iter().map(|&i| self.wheels[i].omega).sum::<f32>()
            / driven.len() as f32;
        // Turbine (gearbox input) speed in rpm, signed with direction.
        let turbine_rpm = mean_omega * ratio * 60.0 / (2.0 * PI);

        // Soft rev limiter + engine friction / pumping drag off-throttle.
        let limiter = ((spec.redline_rpm - self.rpm) / 300.0).clamp(0.0, 1.0);
        let friction_t = (1.0 - thr) * (16.0 + 0.010 * self.rpm);
        // Pedal map: 30% pedal requests ~40% torque, as on a real
        // drive-by-wire sedan (linear torque request feels dead).
        let engine_net_t =
            self.engine_torque(self.rpm) * thr.powf(0.75) * limiter - friction_t;
        // Engine + converter rotating inertia (kg m^2).
        let engine_inertia = 0.14 + spec.peak_torque_nm / 4000.0;

        // TCS: cut drive torque when a driven wheel spins well past the
        // peak-slip point; restore slowly. Standard-fit on the reference
        // sedan, and what keeps a wet/ice launch progressive instead of
        // an instant flare to the limiter. Disabled with the handbrake.
        let max_driven_slip = driven
            .iter()
            .map(|&i| self.wheels[i].slip_ratio)
            .fold(0.0f32, f32::max);
        if max_driven_slip > 0.28 && !input.handbrake {
            let floor = if max_driven_slip > 0.6 { 0.20 } else { 0.40 };
            self.tcs_factor = (self.tcs_factor * (-6.0 * dt).exp()).max(floor);
        } else {
            self.tcs_factor = (self.tcs_factor + dt * 2.5).min(1.0);
        }

        let wheel_torque_total = if ratio == 0.0 {
            // Neutral / Park: free-revving against engine inertia only,
            // idle governor pulls rpm back when the pedal is released.
            let gov = if thr < 0.05 {
                (spec.idle_rpm - self.rpm) * 0.05
            } else {
                0.0
            };
            self.rpm += (engine_net_t + gov) / engine_inertia * dt * 60.0 / (2.0 * PI);
            self.lockup = false;
            0.0
        } else {
            let sr = (turbine_rpm / self.rpm.max(1.0)).clamp(-0.2, 1.2);
            // Lock-up clutch: engages at cruise in 3rd+, releases for
            // shifts, kickdown and hard acceleration.
            if self.lockup
                && (self.shift_timer > 0.0
                    || (thr > 0.88 && self.gear < 4)
                    || sr < 0.75
                    || speed < 6.0)
            {
                self.lockup = false;
            } else if !self.lockup
                && self.shift_timer <= 0.0
                && ((self.gear >= 3 && sr > 0.90 && thr < 0.80 && speed > 8.0)
                    // Cruise lock-up strategy: at light throttle the
                    // clutch engages and pulls rpm down to turbine speed
                    // instead of slipping ~500 rpm indefinitely.
                    || (self.gear >= 4 && thr < 0.35 && speed > 10.0 && turbine_rpm > 1200.0)
                    || (self.gear >= 3 && sr > 0.90 && speed > 15.0))
            {
                self.lockup = true;
            }
            if self.lockup {
                // Mechanically coupled: rpm tracks the turbine, engine
                // torque (minus friction) flows straight through.
                let target = turbine_rpm.max(spec.idle_rpm);
                self.rpm += (target - self.rpm) * (10.0 * dt).min(1.0);
                engine_net_t * ratio * 0.95 * shift_factor * self.tcs_factor
            } else {
                // Open converter. Absorption follows the capacity-factor
                // law T = (rpm / K(sr))^2: at stall (sr=0) the converter
                // absorbs full engine torque at ~38% of redline, so launch
                // rpm flares smoothly to the stall point and then climbs
                // with road speed. Torque multiplication fades from 1.85
                // at stall to 1.0 at the coupling point (sr ~0.85).
                let stall_rpm = spec.redline_rpm * 0.33;
                let k0 = stall_rpm / (0.95 * spec.peak_torque_nm).sqrt();
                let k = k0 * (1.0 + 0.60 * sr.clamp(0.0, 1.0).powi(2));
                // Fluid-coupling form: absorbed torque follows
                // (pump^2 - turbine^2) / K^2, so it naturally reverses on
                // overrun (turbine faster than engine drags rpm up and
                // brakes the wheels) instead of needing a special case.
                let absorbed = (self.rpm.powi(2) - turbine_rpm.powi(2)) / k.powi(2);
                self.rpm += (engine_net_t - absorbed) / engine_inertia
                    * dt
                    * 60.0
                    / (2.0 * PI);
                let multiplication = 1.85 - 0.85 * (sr / 0.85).clamp(0.0, 1.0);
                absorbed * multiplication * ratio * 0.92 * shift_factor * self.tcs_factor
            }
        };
        self.rpm = self.rpm.clamp(spec.idle_rpm * 0.85, spec.redline_rpm * 1.02);
        let per_driven = wheel_torque_total / driven.len() as f32;

        // Brake torque: 62% front / 38% rear.
        let brake_front = brake * spec.max_brake_torque * 0.62 * 0.5;
        let brake_rear = brake * spec.max_brake_torque * 0.38 * 0.5;

        let cos_d = self.steer_angle.cos();
        let sin_d = self.steer_angle.sin();
        let positions = [
            (a, spec.track * 0.5),
            (a, -spec.track * 0.5),
            (-b, spec.track * 0.5),
            (-b, -spec.track * 0.5),
        ];

        let mut fbx = 0.0;
        let mut fby = 0.0;
        let mut torque = 0.0;
        let heading = self.heading;

        for i in 0..4 {
            let (px, py) = positions[i];
            let front = i < 2;
            let delta = if front { self.steer_angle } else { 0.0 };
            // Contact patch world position -> surface friction.
            let wx = self.x + px * heading.cos() - py * heading.sin();
            let wy = self.y + px * heading.sin() + py * heading.cos();
            let surf = surface_at(wx, wy);
            let mu = surf.mu;

            let vwx = self.vx - self.yaw_rate * py;
            let vwy = self.vy + self.yaw_rate * px;
            let (cd, sd) = if front { (cos_d, sin_d) } else { (1.0, 0.0) };
            let v_long = vwx * cd + vwy * sd;
            let v_lat = -vwx * sd + vwy * cd;

            let wheel = &mut self.wheels[i];
            wheel.load_n = loads[i];
            let denom = v_long.abs().max(1.2);
            let slip_ratio = (wheel.omega * spec.wheel_radius - v_long) / denom;
            let slip_angle = (v_lat / denom).atan();

            // Peak slips by surface: dry tyres peak around 11% slip ratio
            // / 5.7 deg slip angle, ice around 6% / 3.1 deg -- earlier on
            // slippery surfaces, but not so early that the usable window
            // vanishes (the old ice peak at 4.7 deg with instant force
            // build-up made breakaway a step change).
            let k_peak = 0.05 + 0.07 * mu;
            let a_peak = 0.045 + 0.06 * mu;
            let sx = slip_ratio / k_peak;
            let sy = slip_angle.tan() / a_peak.tan();
            let sigma = (sx * sx + sy * sy).sqrt();
            // Load sensitivity: a tyre's mu falls as load rises, so weight
            // transfer costs total grip -- the mechanism that makes
            // lift-off / trail-braking rotate the car progressively.
            let fz_ref = weight * 0.25;
            let mu_eff = mu * (fz_ref / wheel.load_n.max(1.0)).powf(0.12).clamp(0.82, 1.12);
            let limit = mu_eff * wheel.load_n;
            let mag = limit * Self::curve(sigma);
            let (fx_t, fy_t) = if sigma > 1e-4 {
                (mag * sx / sigma, -mag * sy / sigma)
            } else {
                (0.0, 0.0)
            };
            // Tyre relaxation: force builds over ~0.45 m of rolling, not
            // instantly. This is the single biggest progressiveness term
            // in step-steer and breakaway -- yaw response ramps instead
            // of stepping.
            // Longitudinal force relaxes over rolling distance of the
            // tyre surface (wheel speed counts at launch, otherwise the
            // car bogs for ~0.3 s from standstill); lateral over vehicle
            // travel.
            let relax_x =
                1.0 - (-(v_long.abs().max((wheel.omega * spec.wheel_radius).abs()).max(1.5))
                    * dt
                    / 0.35)
                    .exp();
            let relax_y = 1.0 - (-v_long.abs().max(1.5) * dt / 0.45).exp();
            let fx = wheel.fx + (fx_t - wheel.fx) * relax_x;
            let fy = wheel.fy + (fy_t - wheel.fy) * relax_y;

            wheel.slip_ratio = slip_ratio;
            wheel.slip_angle = slip_angle;
            wheel.fx = fx;
            wheel.fy = fy;
            wheel.usage = (fx.hypot(fy) / limit.max(1.0)).clamp(0.0, 1.2);

            // Wheel rotation.
            let mut t = 0.0;
            if driven.contains(&i) {
                t += per_driven;
            }
            // ABS: release brake torque as the wheel approaches lock so
            // braking stays near peak slip (and steering alive) on ice
            // instead of sliding at the lower locked-wheel mu. The brake
            // hardware itself is sized to reach the tyre limit -- the old
            // torque cap made dry braking brake-limited at ~60 m.
            let abs_factor = if slip_ratio < -0.16 && !input.handbrake {
                (1.0 - (-slip_ratio - 0.16) * 5.0).clamp(0.10, 1.0)
            } else {
                1.0
            };
            // TCS brake intervention on a spinning driven wheel keeps
            // wheel (and therefore turbine) speed near road speed.
            let tcs_brake = if driven.contains(&i) && slip_ratio > 0.35 && !input.handbrake {
                spec.max_brake_torque * 0.16 * ((slip_ratio - 0.35) * 2.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let brake_t = (if front { brake_front } else { brake_rear }) * abs_factor
                + tcs_brake
                + if input.handbrake && !front { spec.max_brake_torque * 0.55 } else { 0.0 };
            let net = t - fx * spec.wheel_radius;
            let mut omega = wheel.omega + net / spec.wheel_inertia * dt;
            // Brake torque opposes rotation and cannot reverse it.
            let brake_dw = brake_t / spec.wheel_inertia * dt;
            if omega.abs() <= brake_dw {
                omega = 0.0;
            } else {
                omega -= omega.signum() * brake_dw;
            }
            wheel.omega = omega;

            // Rotate wheel-frame force into body frame.
            let bx = fx * cd - fy * sd;
            let by = fx * sd + fy * cd;
            fbx += bx;
            fby += by;
            torque += px * by - py * bx;
            let _ = delta;
        }

        // Aero drag + rolling resistance + very low speed damping.
        let v = self.speed();
        let drag = 0.5 * 1.2 * spec.drag_area * v * v;
        let rolling = spec.mass * G * 0.012;
        if v > 0.05 {
            fbx -= (drag + rolling) * self.vx / v;
            fby -= (drag + rolling) * self.vy / v;
        }

        let dvx = fbx / spec.mass + self.vy * self.yaw_rate;
        let dvy = fby / spec.mass - self.vx * self.yaw_rate;
        let dr = torque / spec.yaw_inertia - self.yaw_rate * 0.18;

        self.ax = fbx / spec.mass;
        self.ay = fby / spec.mass;
        self.vx += dvx * dt;
        self.vy += dvy * dt;
        self.yaw_rate += dr * dt;

        // Standstill: hold the car when braking / parked to kill numerical creep.
        if self.speed() < 0.25 && (brake > 0.1 || self.selector == Selector::Park) && throttle < 0.05 {
            self.vx *= 0.9;
            self.vy *= 0.9;
            self.yaw_rate *= 0.9;
        }

        let (s, c) = self.heading.sin_cos();
        self.x += (self.vx * c - self.vy * s) * dt;
        self.y += (self.vx * s + self.vy * c) * dt;
        self.heading += self.yaw_rate * dt;

        // Body attitude for visuals (spring-damper-like smoothing of load transfer).
        let target_pitch = (long_t / weight).clamp(-0.12, 0.12) * 0.6;
        let target_roll = (-lat_t_total * spec.track / (weight * spec.track)).clamp(-0.2, 0.2) * 0.6;
        self.pitch += (target_pitch - self.pitch) * (6.0 * dt).min(1.0);
        self.roll += (target_roll - self.roll) * (6.0 * dt).min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dry(_: f32, _: f32) -> Surface {
        Surface { mu: 0.95, name: "dry" }
    }
    fn wet(_: f32, _: f32) -> Surface {
        Surface { mu: 0.62, name: "wet" }
    }
    fn snow(_: f32, _: f32) -> Surface {
        Surface { mu: 0.28, name: "snow" }
    }
    fn ice(_: f32, _: f32) -> Surface {
        Surface { mu: 0.14, name: "ice" }
    }

    fn run(v: &mut Vehicle, c: Controls, surf: &dyn Fn(f32, f32) -> Surface, secs: f32) {
        let mut t = 0.0;
        while t < secs {
            v.step(c, surf, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn accelerates_forward_on_dry_asphalt() {
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 0.0);
        run(&mut v, Controls { throttle: 1.0, ..Default::default() }, &dry, 6.0);
        assert!(v.speed_kmh() > 70.0, "speed {}", v.speed_kmh());
        assert!(v.vy.abs() < 0.5);
    }

    #[test]
    fn braking_distance_much_longer_on_ice() {
        let dist = |surf: &dyn Fn(f32, f32) -> Surface| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 22.0);
            run(&mut v, Controls { brake: 1.0, ..Default::default() }, surf, 12.0);
            v.x
        };
        let d_dry = dist(&dry);
        let d_ice = dist(&ice);
        assert!(d_ice > d_dry * 4.0, "dry {d_dry} ice {d_ice}");
    }

    #[test]
    fn steering_on_ice_has_far_less_lateral_grip() {
        let peak_ay = |surf: &dyn Fn(f32, f32) -> Surface| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 20.0);
            let mut peak = 0.0f32;
            for _ in 0..120 {
                v.step(Controls { steer: 1.0, ..Default::default() }, surf, 1.0 / 60.0);
                peak = peak.max(v.ay.abs());
            }
            peak
        };
        assert!(peak_ay(&dry) > peak_ay(&ice) * 3.0);
    }

    #[test]
    fn rwd_throttle_on_ice_spins_wheels() {
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 5.0);
        run(&mut v, Controls { throttle: 1.0, ..Default::default() }, &ice, 1.0);
        assert!(v.wheels[RL].slip_ratio > 0.3, "slip {}", v.wheels[RL].slip_ratio);
    }

    #[test]
    fn neutral_has_no_drive_torque() {
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 15.0);
        v.selector = Selector::Neutral;
        run(&mut v, Controls { throttle: 1.0, ..Default::default() }, &dry, 2.0);
        assert!(v.speed_kmh() < 54.0);
    }

    fn run_hz(v: &mut Vehicle, c: Controls, surf: &dyn Fn(f32, f32) -> Surface, secs: f32, hz: f32) {
        let mut t = 0.0;
        while t < secs {
            v.step_hz(c, surf, 1.0 / 60.0, hz);
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn mobile_120hz_matches_240hz_braking_and_accel() {
        // Ice braking distance at the mobile 120 Hz rate must stay close
        // to the 240 Hz reference (no stability/handling regression).
        let dist = |hz: f32| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 22.0);
            run_hz(&mut v, Controls { brake: 1.0, ..Default::default() }, &ice, 12.0, hz);
            v.x
        };
        let (d240, d120) = (dist(240.0), dist(120.0));
        assert!((d120 - d240).abs() / d240 < 0.05, "ice braking 240Hz {d240} 120Hz {d120}");

        let speed = |hz: f32| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 0.0);
            run_hz(&mut v, Controls { throttle: 1.0, ..Default::default() }, &dry, 6.0, hz);
            v.speed_kmh()
        };
        let (s240, s120) = (speed(240.0), speed(120.0));
        assert!((s120 - s240).abs() / s240 < 0.03, "accel 240Hz {s240} 120Hz {s120}");
    }

    #[test]
    fn mobile_120hz_ice_steering_and_abuse_stay_finite() {
        // Full-lock steering on ice at 120 Hz: lateral grip stays low
        // (no numerical grip explosion) and state stays finite.
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 20.0);
        let mut peak = 0.0f32;
        for _ in 0..120 {
            v.step_hz(Controls { steer: 1.0, ..Default::default() }, &ice, 1.0 / 60.0, 120.0);
            peak = peak.max(v.ay.abs());
            assert!(v.x.is_finite() && v.vx.is_finite() && v.yaw_rate.is_finite());
        }
        assert!(peak < 3.0, "ice peak ay at 120Hz {peak}");

        let mut v = Vehicle::new(VehicleSpec::delivery_fwd(), 0.0, 0.0, 0.0, 30.0);
        for i in 0..2000 {
            let c = Controls {
                steer: if (i / 40) % 2 == 0 { 1.0 } else { -1.0 },
                throttle: 1.0,
                brake: if i % 90 < 30 { 1.0 } else { 0.0 },
                handbrake: i % 200 < 20,
            };
            v.step_hz(c, &ice, 1.0 / 60.0, 120.0);
            assert!(v.x.is_finite() && v.vx.is_finite() && v.yaw_rate.is_finite());
        }
    }

    #[test]
    fn state_stays_finite_under_abuse() {
        let mut v = Vehicle::new(VehicleSpec::delivery_fwd(), 0.0, 0.0, 0.0, 30.0);
        for i in 0..2000 {
            let c = Controls {
                steer: if (i / 40) % 2 == 0 { 1.0 } else { -1.0 },
                throttle: 1.0,
                brake: if i % 90 < 30 { 1.0 } else { 0.0 },
                handbrake: i % 200 < 20,
            };
            v.step(c, &ice, 1.0 / 60.0);
            assert!(v.x.is_finite() && v.vx.is_finite() && v.yaw_rate.is_finite());
        }
    }
    #[test]
    fn full_throttle_launch_rpm_builds_progressively() {
        // Regression: rpm used to be derived from driven-wheel speed, so
        // full throttle from standstill instantly read ~7000 rpm and the
        // gearbox upshifted 1-2-3-4 within 1.6 s. With converter +
        // engine inertia, launch rpm flares to the ~2300 rpm stall point
        // and climbs with road speed; first upshift comes at ~6000+ rpm.
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 0.0);
        let mut max_rpm_first_half = 0.0f32;
        let mut first_shift: Option<(f32, f32)> = None;
        let mut t = 0.0f32;
        let mut t100 = None;
        while t < 15.0 {
            let gear_before = v.gear;
            v.step(Controls { throttle: 1.0, ..Default::default() }, &dry, 1.0 / 60.0);
            t += 1.0 / 60.0;
            if t <= 0.5 {
                max_rpm_first_half = max_rpm_first_half.max(v.rpm);
            }
            if first_shift.is_none() && v.gear != gear_before {
                first_shift = Some((t, v.speed_kmh()));
            }
            if t100.is_none() && v.speed_kmh() >= 100.0 {
                t100 = Some(t);
            }
        }
        assert!(max_rpm_first_half < 3200.0, "launch rpm spike {max_rpm_first_half}");
        let (shift_t, shift_kmh) = first_shift.expect("must upshift");
        assert!(shift_t > 1.8, "first upshift too early at {shift_t}s");
        assert!((30.0..48.0).contains(&shift_kmh), "1-2 shift at {shift_kmh} km/h");
        // Grandeur-class 3.0 NA reference: 0-100 km/h in the high-7 to
        // mid-8 second range.
        let t100 = t100.expect("must reach 100 km/h");
        assert!((6.8..9.2).contains(&t100), "0-100 {t100}s");
    }

    #[test]
    fn part_throttle_upshifts_early_and_kickdown_downshifts() {
        // 30% pedal: early upshifts around 2600-2800 rpm, reaching a high
        // gear at town speed instead of holding 1st to the limiter.
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 0.0);
        let mut shift_rpms = Vec::new();
        let mut prev_gear = v.gear;
        let mut prev_rpm = v.rpm;
        for _ in 0..(20 * 60) {
            v.step(Controls { throttle: 0.3, ..Default::default() }, &dry, 1.0 / 60.0);
            if v.gear > prev_gear {
                shift_rpms.push(prev_rpm);
            }
            prev_gear = v.gear;
            prev_rpm = v.rpm;
        }
        assert!(v.gear >= 4, "part-throttle gear {}", v.gear);
        assert!(
            shift_rpms.iter().all(|&r| r < 3400.0),
            "part-throttle shift rpms {shift_rpms:?}"
        );

        // Kickdown: settle at an 80 km/h cruise, then floor it -- the box
        // must drop at least one gear (after its decision delay) and rpm
        // must jump into the power band.
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 80.0 / 3.6);
        run(&mut v, Controls { throttle: 0.18, ..Default::default() }, &dry, 10.0);
        let cruise_gear = v.gear;
        let cruise_rpm = v.rpm;
        run(&mut v, Controls { throttle: 1.0, ..Default::default() }, &dry, 1.2);
        assert!(v.gear < cruise_gear, "kickdown gear {} -> {}", cruise_gear, v.gear);
        assert!(v.rpm > cruise_rpm + 1200.0, "kickdown rpm {cruise_rpm} -> {}", v.rpm);
    }

    #[test]
    fn braking_distances_match_surface_benchmarks() {
        // 100-0 km/h, full brake (ABS active). Benchmarks for a modern
        // sedan on summer tyres: dry ~38-45 m, wet ~55-70 m, packed snow
        // ~120-160 m, ice ~240-320 m.
        let dist = |surf: &dyn Fn(f32, f32) -> Surface| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 100.0 / 3.6);
            let mut t = 0.0;
            while v.speed_kmh() > 1.0 && t < 60.0 {
                v.step(Controls { brake: 1.0, ..Default::default() }, surf, 1.0 / 60.0);
                t += 1.0 / 60.0;
            }
            v.x
        };
        let (d, w, sn, i) = (dist(&dry), dist(&wet), dist(&snow), dist(&ice));
        assert!((36.0..48.0).contains(&d), "dry braking {d} m");
        assert!((55.0..78.0).contains(&w), "wet braking {w} m");
        assert!((120.0..175.0).contains(&sn), "snow braking {sn} m");
        assert!((235.0..340.0).contains(&i), "ice braking {i} m");
    }

    #[test]
    fn steady_cornering_lateral_g_by_surface() {
        // Skidpad-style ramp to full steering input at a surface-
        // appropriate speed, holding speed with throttle. Peak lateral
        // acceleration should track mu: dry ~0.85-0.95 g, wet ~0.55-0.65,
        // snow ~0.25-0.30, ice ~0.12-0.16 -- and the car must not spin
        // (body slip stays bounded) while getting there.
        let peak_g = |surf: &dyn Fn(f32, f32) -> Surface, v0: f32| {
            let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, v0);
            let mut peak = 0.0f32;
            let mut t = 0.0f32;
            while t < 7.0 {
                let steer = (t / 4.0).min(1.0);
                let thr = ((v0 - v.speed()) * 0.25).clamp(0.0, 0.7);
                v.step(
                    Controls { steer, throttle: thr, ..Default::default() },
                    surf,
                    1.0 / 60.0,
                );
                t += 1.0 / 60.0;
                if t > 1.5 {
                    peak = peak.max(v.ay.abs());
                }
            }
            assert!(v.body_slip_deg().abs() < 25.0, "spun: slip {}", v.body_slip_deg());
            peak / G
        };
        let (d, w, sn, i) = (peak_g(&dry, 25.0), peak_g(&wet, 20.0), peak_g(&snow, 14.0), peak_g(&ice, 11.0));
        assert!((0.78..1.0).contains(&d), "dry lat g {d}");
        assert!((0.48..0.70).contains(&w), "wet lat g {w}");
        assert!((0.20..0.34).contains(&sn), "snow lat g {sn}");
        assert!((0.10..0.19).contains(&i), "ice lat g {i}");
    }

    #[test]
    fn step_steer_on_ice_builds_yaw_progressively() {
        // 60 km/h on ice, sudden 30% steering input: yaw rate must build
        // over a few hundred ms (tyre relaxation + steering rate), peak
        // lateral g stays at the ice limit, and the car does not snap
        // into a spin within the first second.
        let mut v = Vehicle::new(VehicleSpec::sports_rwd(), 0.0, 0.0, 0.0, 60.0 / 3.6);
        let mut yaw_at_100ms = 0.0f32;
        let mut peak_yaw = 0.0f32;
        let mut peak_ay = 0.0f32;
        for i in 0..180 {
            v.step(Controls { steer: 0.3, ..Default::default() }, &ice, 1.0 / 60.0);
            if i == 6 {
                yaw_at_100ms = v.yaw_rate.abs();
            }
            peak_yaw = peak_yaw.max(v.yaw_rate.abs());
            peak_ay = peak_ay.max(v.ay.abs());
            if i == 60 {
                assert!(
                    v.heading.abs() < 0.35,
                    "heading after 1 s {} rad",
                    v.heading
                );
            }
        }
        assert!(peak_ay < 2.0, "ice peak ay {peak_ay}");
        assert!(
            yaw_at_100ms < peak_yaw * 0.75,
            "yaw stepped instantly: {yaw_at_100ms} vs peak {peak_yaw}"
        );
    }

}
