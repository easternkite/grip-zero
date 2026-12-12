//! Four-wheel vehicle dynamics for GRIP ZERO (pure Rust, no engine dependency).
//!
//! Model: planar rigid body (surge, sway, yaw) with four independent wheels. Every wheel has
//! its own spin speed, normal load (static + longitudinal + lateral weight transfer), slip ratio,
//! slip angle and a combined-slip Magic-Formula tyre force clipped by a friction ellipse.
//! Drivetrain: engine torque curve -> gearbox (auto / manual / neutral) -> open differential.

use std::f32::consts::PI;

pub const G: f32 = 9.81;
pub const FIXED_DT: f32 = 1.0 / 240.0;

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
        Self {
            name: "Concept GT (RWD)",
            mass: 1350.0,
            wheelbase: 2.7,
            track: 1.56,
            cg_height: 0.46,
            front_weight: 0.52,
            yaw_inertia: 1900.0,
            drivetrain: Drivetrain::Rwd,
            peak_torque_nm: 420.0,
            idle_rpm: 900.0,
            redline_rpm: 7200.0,
            gear_ratios: vec![3.6, 2.2, 1.5, 1.15, 0.92, 0.76],
            reverse_ratio: 3.4,
            final_drive: 3.7,
            wheel_radius: 0.33,
            wheel_inertia: 1.4,
            max_brake_torque: 2600.0,
            max_steer: 0.52,
            steering_wheel_lock_deg: 540.0,
            drag_area: 0.62,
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
            max_brake_torque: 3600.0,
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
            max_brake_torque: 5200.0,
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
            spec,
        };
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
        self.gear = (self.gear + 1).min(self.spec.gear_ratios.len());
    }

    pub fn shift_down(&mut self) {
        self.mode = GearMode::Manual;
        self.gear = self.gear.saturating_sub(1).max(1);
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
        // Broad torque plateau peaking around 55% of the rev range, falling off to the redline.
        let curve = if x < 0.55 {
            0.55 + 0.45 * (x / 0.55)
        } else {
            1.0 - 0.45 * ((x - 0.55) / 0.45).powi(2)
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
        let b = 1.6;
        let c = 1.35;
        let e = 0.0;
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

        // Steering: rate limited, reduced authority at speed (like a real rack + driver).
        let speed = self.speed();
        let lock = spec.max_steer / (1.0 + (speed / 28.0).powi(2) * 0.9);
        let target = input.steer.clamp(-1.0, 1.0) * lock;
        let rate = 2.6 * dt;
        self.steer_angle += (target - self.steer_angle).clamp(-rate, rate);

        // Automatic gearbox.
        self.shift_cooldown = (self.shift_cooldown - dt).max(0.0);
        if self.mode == GearMode::Auto && self.selector == Selector::Drive && self.shift_cooldown <= 0.0 {
            let up = spec.redline_rpm * 0.82;
            let down = spec.redline_rpm * 0.36;
            if self.rpm > up && self.gear < spec.gear_count {
                self.gear += 1;
                self.shift_cooldown = 0.45;
            } else if self.rpm < down && self.gear > 1 {
                self.gear -= 1;
                self.shift_cooldown = 0.45;
            }
        }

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
        let ay_sign = if self.ay >= 0.0 { 1.0 } else { -1.0 };
        let _ = ay_sign;
        let dfz_front = lat_t_total * front_share;
        let dfz_rear = lat_t_total * (1.0 - front_share);
        // Positive ay (acceleration to the left) loads the right wheels.
        let loads = [
            (front_axle * 0.5 - dfz_front).max(weight * 0.02),
            (front_axle * 0.5 + dfz_front).max(weight * 0.02),
            (rear_axle * 0.5 - dfz_rear).max(weight * 0.02),
            (rear_axle * 0.5 + dfz_rear).max(weight * 0.02),
        ];

        // Drivetrain torque.
        let ratio = self.overall_ratio();
        let driven: &[usize] = match spec.drivetrain {
            Drivetrain::Fwd => &[FL, FR],
            Drivetrain::Rwd => &[RL, RR],
            Drivetrain::Awd => &[FL, FR, RL, RR],
        };
        let mean_omega = driven.iter().map(|&i| self.wheels[i].omega).sum::<f32>() / driven.len() as f32;
        let engine_omega_rpm = (mean_omega * ratio.abs()).abs() * 60.0 / (2.0 * PI);
        let target_rpm = if ratio == 0.0 {
            spec.idle_rpm + throttle * (spec.redline_rpm - spec.idle_rpm) * 0.85
        } else {
            engine_omega_rpm.max(spec.idle_rpm)
        };
        self.rpm += (target_rpm - self.rpm) * (12.0 * dt).min(1.0);
        self.rpm = self.rpm.clamp(spec.idle_rpm * 0.9, spec.redline_rpm);

        let limiter = if self.rpm >= spec.redline_rpm * 0.995 { 0.0 } else { 1.0 };
        let engine_t = self.engine_torque(self.rpm) * throttle * limiter;
        // Engine braking when off-throttle in gear.
        let drag_t = if ratio != 0.0 {
            -(1.0 - throttle) * 55.0 * (self.rpm / spec.redline_rpm).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wheel_torque_total = (engine_t + drag_t) * ratio;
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

            // Surface specific peak slips: slippery surfaces peak earlier and fall off harder.
            let k_peak = 0.07 + 0.10 * mu;
            let a_peak = 0.07 + 0.09 * mu;
            let sx = slip_ratio / k_peak;
            let sy = slip_angle.tan() / a_peak.tan();
            let sigma = (sx * sx + sy * sy).sqrt();
            let limit = mu * wheel.load_n;
            let mag = limit * Self::curve(sigma);
            let (fx, fy) = if sigma > 1e-4 {
                (mag * sx / sigma, -mag * sy / sigma)
            } else {
                (0.0, 0.0)
            };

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
            let brake_t = if front { brake_front } else { brake_rear }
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
        let dr = torque / spec.yaw_inertia - self.yaw_rate * 0.15;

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
        Surface { mu: 1.0, name: "dry" }
    }
    fn ice(_: f32, _: f32) -> Surface {
        Surface { mu: 0.12, name: "ice" }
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
}
