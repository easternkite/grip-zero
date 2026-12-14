//! Pure run-ending rules (v0.3.2): impact severity, damage touches,
//! stuck / spin-out / wrong-way detection and the per-stage timeout.
//!
//! Before v0.3.2 a rail contact only ended the run at extreme values
//! (|vy| > 4.5 m/s, or > 38 m/s with a large heading), light contacts
//! incremented `rail_touches` every frame with no limit, and there was
//! no stuck or timeout ending at all -- so on stages where the cones
//! were not hit a run could bounce along the rail forever. These rules
//! apply identically to every stage; only the timeout is derived from
//! the stage's own star thresholds.
//!
//! Everything here is a pure function / small state machine with no
//! Bevy types so the thresholds are unit-testable without a scene.

use crate::stage::ObjectiveDef;

// ---------------------------------------------------------------------------
// Impact severity
// ---------------------------------------------------------------------------

/// Lateral closing speed (m/s, toward the rail) at or above which a
/// rail hit is a hard crash regardless of heading.
pub const HARD_CLOSING_MPS: f32 = 3.2;
/// Closing speed that is already a hard crash when the car also meets
/// the rail at a bad heading angle.
pub const HARD_CLOSING_BAD_HEADING_MPS: f32 = 2.2;
/// Heading angle toward the rail (degrees from the course tangent)
/// that counts as "bad" for the lower closing-speed threshold.
pub const BAD_HEADING_DEG: f32 = 28.0;
/// Heading toward the rail this steep at speed is a head-on-ish hit:
/// the nose, not the flank, takes the rail.
pub const HEAD_ON_HEADING_DEG: f32 = 65.0;
pub const HEAD_ON_MIN_SPEED_MPS: f32 = 8.0;
/// A contact counts as a damage touch at or above this closing speed,
/// or when sliding along the rail fast at an angle (below).
pub const TOUCH_CLOSING_MPS: f32 = 0.9;
pub const TOUCH_SLIDE_MIN_SPEED_MPS: f32 = 12.0;
pub const TOUCH_SLIDE_MIN_HEADING_DEG: f32 = 12.0;
/// Damage touches that end the run (the car is too beaten up).
pub const MAX_RAIL_TOUCHES: u32 = 3;
/// Minimum seconds between two counted touches, on top of the
/// contact-episode latch: one scrape episode counts once.
pub const TOUCH_COOLDOWN_S: f32 = 1.2;
/// Cone hit at or above this speed is a crash; slower, it counts as
/// one damage touch instead (same budget as rail touches).
pub const CONE_CRASH_MIN_SPEED_MPS: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    /// Gentle scrape: bounce off, no damage counted.
    Scrape,
    /// Medium hit: one damage touch (subject to episode/cooldown).
    Touch,
    /// Hard hit: run ends immediately.
    Hard,
}

/// Classify a guardrail contact.
///
/// `closing_mps` is the velocity component toward the rail (positive
/// = moving into it; callers pass `vy * side`). `heading_toward_deg`
/// is the heading angle toward that rail in degrees (positive = nose
/// pointing into the rail, negative = pointing away). `speed_mps` is
/// total road speed.
pub fn classify_rail_impact(closing_mps: f32, heading_toward_deg: f32, speed_mps: f32) -> Impact {
    let closing = closing_mps.max(0.0);
    if closing >= HARD_CLOSING_MPS
        || (closing >= HARD_CLOSING_BAD_HEADING_MPS && heading_toward_deg >= BAD_HEADING_DEG)
        || (heading_toward_deg >= HEAD_ON_HEADING_DEG && speed_mps >= HEAD_ON_MIN_SPEED_MPS)
    {
        Impact::Hard
    } else if closing >= TOUCH_CLOSING_MPS
        || (speed_mps >= TOUCH_SLIDE_MIN_SPEED_MPS
            && heading_toward_deg >= TOUCH_SLIDE_MIN_HEADING_DEG)
    {
        Impact::Touch
    } else {
        Impact::Scrape
    }
}

/// Classify a cone hit by road speed (see CONE_CRASH_MIN_SPEED_MPS).
pub fn classify_cone_impact(speed_mps: f32) -> Impact {
    if speed_mps >= CONE_CRASH_MIN_SPEED_MPS {
        Impact::Hard
    } else {
        Impact::Touch
    }
}

// ---------------------------------------------------------------------------
// Damage touches: one count per contact episode, with a cooldown.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct DamageTracker {
    pub touches: u32,
    /// Latched while the car stays in rail contact; cleared only once
    /// it is clearly back inside the course (hysteresis in main), so a
    /// multi-frame scrape is a single episode.
    in_contact: bool,
    cooldown_s: f32,
}

impl DamageTracker {
    /// Advance timers; call once per physics frame.
    pub fn tick(&mut self, dt: f32) {
        self.cooldown_s = (self.cooldown_s - dt).max(0.0);
    }

    /// Register a Touch-class rail contact. Returns true when this
    /// contact actually counted (new episode + cooldown expired).
    pub fn register_rail_touch(&mut self) -> bool {
        if self.in_contact || self.cooldown_s > 0.0 {
            self.in_contact = true;
            return false;
        }
        self.in_contact = true;
        self.cooldown_s = TOUCH_COOLDOWN_S;
        self.touches += 1;
        true
    }

    /// Register a damage touch that is not a rail episode (slow cone
    /// hit). Cones are single-use objects, so no episode latch; the
    /// shared cooldown still prevents instant double-counting with a
    /// simultaneous rail scrape.
    pub fn register_other_touch(&mut self) -> bool {
        if self.cooldown_s > 0.0 {
            return false;
        }
        self.cooldown_s = TOUCH_COOLDOWN_S;
        self.touches += 1;
        true
    }

    /// The car is clearly off the rail again: the next contact is a
    /// new episode.
    pub fn clear_contact(&mut self) {
        self.in_contact = false;
    }

    pub fn is_wrecked(&self) -> bool {
        self.touches >= MAX_RAIL_TOUCHES
    }
}

// ---------------------------------------------------------------------------
// Stuck / spin-out / wrong-way
// ---------------------------------------------------------------------------

/// No stuck verdicts during this opening window (rolling start +
/// settling), seconds of run time.
pub const STUCK_GRACE_S: f32 = 5.0;
/// Below this road speed the car counts as stopped.
pub const STUCK_SPEED_MPS: f32 = 0.8;
/// Stopped this long (after grace) ends the run as 주행 불가.
pub const STUCK_TIME_S: f32 = 6.0;
/// Heading further than this from the course tangent is reversed.
pub const REVERSED_HEADING_DEG: f32 = 120.0;
/// Reversed and near-stopped this long ends the run (spin-out).
pub const REVERSED_STOPPED_TIME_S: f32 = 4.0;
pub const REVERSED_STOPPED_SPEED_MPS: f32 = 2.5;
/// Driving the wrong way (reversed heading at speed) this long ends
/// the run; generous so a spin recovery is never punished.
pub const WRONG_WAY_TIME_S: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct StuckTracker {
    stopped_s: f32,
    reversed_stopped_s: f32,
    wrong_way_s: f32,
}

impl StuckTracker {
    /// Feed one frame; returns true when the run should end as
    /// 주행 불가 (stuck, spun out, or sustained wrong-way).
    /// `heading_deg` is heading relative to the course tangent.
    pub fn update(&mut self, dt: f32, elapsed_s: f32, speed_mps: f32, heading_deg: f32) -> bool {
        if elapsed_s < STUCK_GRACE_S {
            return false;
        }
        let reversed = heading_deg.abs() > REVERSED_HEADING_DEG;
        if speed_mps < STUCK_SPEED_MPS {
            self.stopped_s += dt;
        } else {
            self.stopped_s = 0.0;
        }
        if reversed && speed_mps < REVERSED_STOPPED_SPEED_MPS {
            self.reversed_stopped_s += dt;
        } else {
            self.reversed_stopped_s = 0.0;
        }
        if reversed && speed_mps >= REVERSED_STOPPED_SPEED_MPS {
            self.wrong_way_s += dt;
        } else {
            self.wrong_way_s = 0.0;
        }
        self.stopped_s >= STUCK_TIME_S
            || self.reversed_stopped_s >= REVERSED_STOPPED_TIME_S
            || self.wrong_way_s >= WRONG_WAY_TIME_S
    }
}

// ---------------------------------------------------------------------------
// Timeout
// ---------------------------------------------------------------------------

/// Hard time limit for a stage, derived from its star thresholds so
/// every stage (present and future) ends even if the car keeps moving
/// slowly without crashing: 1.8x the 2-star time when one is set,
/// otherwise 2.0x the 3-star time (the current catalog gates 2 stars
/// on rail touches only). Falls back to a slow crawl over the finish
/// distance so the limit is always finite.
pub fn timeout_s(objective: Option<&ObjectiveDef>, finish_s: f32) -> f32 {
    if let Some(objective) = objective {
        if let Some(star2) = objective.star2.max_time_s {
            return star2 * 1.8;
        }
        if let Some(star3) = objective.star3.max_time_s {
            return star3 * 2.0;
        }
    }
    (finish_s / 5.0).clamp(90.0, 600.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage;

    #[test]
    fn hard_impact_thresholds() {
        // Closing speed alone.
        assert_eq!(classify_rail_impact(3.2, 0.0, 10.0), Impact::Hard);
        assert_eq!(classify_rail_impact(4.5, 5.0, 20.0), Impact::Hard);
        // Lower closing speed + bad heading.
        assert_eq!(classify_rail_impact(2.2, 28.0, 12.0), Impact::Hard);
        assert_eq!(classify_rail_impact(2.6, 40.0, 15.0), Impact::Hard);
        // Same closing speed, shallow heading: only a touch.
        assert_eq!(classify_rail_impact(2.6, 10.0, 15.0), Impact::Touch);
        // Head-on-ish heading at speed, even with modest closing.
        assert_eq!(classify_rail_impact(1.0, 65.0, 8.0), Impact::Hard);
        assert_eq!(classify_rail_impact(1.0, 80.0, 20.0), Impact::Hard);
        // Head-on heading but crawling: not a hard crash.
        assert_ne!(classify_rail_impact(0.5, 80.0, 3.0), Impact::Hard);
        // Heading away from the rail never triggers the angle rules.
        assert_eq!(classify_rail_impact(1.5, -70.0, 20.0), Impact::Touch);
    }

    #[test]
    fn touch_and_scrape_thresholds() {
        assert_eq!(classify_rail_impact(0.9, 0.0, 8.0), Impact::Touch);
        assert_eq!(classify_rail_impact(0.4, 15.0, 14.0), Impact::Touch); // fast slide
        assert_eq!(classify_rail_impact(0.4, 5.0, 14.0), Impact::Scrape);
        assert_eq!(classify_rail_impact(0.2, 0.0, 4.0), Impact::Scrape);
        assert_eq!(classify_rail_impact(0.0, 0.0, 0.0), Impact::Scrape);
    }

    #[test]
    fn cone_impact_by_speed() {
        assert_eq!(classify_cone_impact(6.0), Impact::Hard);
        assert_eq!(classify_cone_impact(25.0), Impact::Hard);
        assert_eq!(classify_cone_impact(5.9), Impact::Touch);
        assert_eq!(classify_cone_impact(0.0), Impact::Touch);
    }

    #[test]
    fn one_touch_per_contact_episode_with_cooldown() {
        let mut damage = DamageTracker::default();
        // A 60-frame scrape counts once.
        assert!(damage.register_rail_touch());
        for _ in 0..60 {
            damage.tick(1.0 / 60.0);
            assert!(!damage.register_rail_touch());
        }
        assert_eq!(damage.touches, 1);
        // Leaving the rail ends the episode, but the cooldown still
        // blocks an immediate re-count.
        damage.clear_contact();
        assert!(!damage.register_rail_touch());
        // After the cooldown a fresh episode counts again.
        damage.clear_contact();
        damage.tick(TOUCH_COOLDOWN_S);
        assert!(damage.register_rail_touch());
        assert_eq!(damage.touches, 2);
        assert!(!damage.is_wrecked());
        // Third counted touch wrecks the car.
        damage.clear_contact();
        damage.tick(TOUCH_COOLDOWN_S);
        assert!(damage.register_rail_touch());
        assert!(damage.is_wrecked());
    }

    #[test]
    fn slow_cone_touch_shares_damage_budget() {
        let mut damage = DamageTracker::default();
        assert!(damage.register_other_touch());
        assert!(!damage.register_other_touch()); // cooldown
        damage.tick(TOUCH_COOLDOWN_S);
        assert!(damage.register_other_touch());
        damage.tick(TOUCH_COOLDOWN_S);
        assert!(damage.register_other_touch());
        assert!(damage.is_wrecked());
    }

    #[test]
    fn stuck_after_grace_only() {
        let mut stuck = StuckTracker::default();
        // Stopped during the grace window never ends the run.
        for _ in 0..600 {
            assert!(!stuck.update(1.0 / 60.0, 2.0, 0.0, 0.0));
        }
        // Stopped for STUCK_TIME_S after grace ends it.
        let mut ended = false;
        for i in 0..(60 * 7) {
            if stuck.update(1.0 / 60.0, STUCK_GRACE_S + i as f32 / 60.0, 0.3, 10.0) {
                ended = true;
                break;
            }
        }
        assert!(ended);
        // Moving again resets the timer.
        let mut stuck = StuckTracker::default();
        for _ in 0..300 {
            assert!(!stuck.update(1.0 / 60.0, 10.0, 0.0, 0.0));
        }
        assert!(!stuck.update(1.0 / 60.0, 15.0, 5.0, 0.0));
        for _ in 0..300 {
            assert!(!stuck.update(1.0 / 60.0, 16.0, 0.0, 0.0));
        }
    }

    #[test]
    fn spin_out_and_wrong_way_end_the_run() {
        // Reversed + near stopped: 4 s.
        let mut stuck = StuckTracker::default();
        let mut frames = 0;
        while !stuck.update(1.0 / 60.0, 10.0, 1.5, 150.0) {
            frames += 1;
            assert!(frames < 60 * 6);
        }
        assert!(frames >= 60 * 3);
        // Wrong way at speed: 8 s, and a brief reversal is forgiven.
        let mut stuck = StuckTracker::default();
        for _ in 0..(60 * 4) {
            assert!(!stuck.update(1.0 / 60.0, 10.0, 9.0, -170.0));
        }
        assert!(!stuck.update(1.0 / 60.0, 14.0, 9.0, 0.0)); // recovered
        let mut ended = false;
        for _ in 0..(60 * 9) {
            if stuck.update(1.0 / 60.0, 15.0, 9.0, 175.0) {
                ended = true;
                break;
            }
        }
        assert!(ended);
    }

    #[test]
    fn every_catalog_stage_has_a_finite_timeout() {
        for stage in stage::catalog() {
            let limit = timeout_s(stage.objective.as_ref(), stage.finish_s());
            assert!(limit.is_finite() && limit > 0.0, "{} timeout {limit}", stage.id);
            // Generous: at least the 3-star time, never absurd.
            if let Some(star3) = stage.objective.and_then(|o| o.star3.max_time_s) {
                assert!(limit >= star3 * 1.5, "{} timeout {limit} vs star3 {star3}", stage.id);
            }
            assert!(limit < 420.0, "{} timeout {limit}", stage.id);
        }
    }

    #[test]
    fn timeout_derivation() {
        use crate::stage::{ObjectiveDef, ObjectiveKind, StarThreshold};
        let objective = ObjectiveDef {
            kind: ObjectiveKind::ReachFinish,
            finish_s: 1000.0,
            star3: StarThreshold { max_time_s: Some(60.0), max_rail_touches: Some(0) },
            star2: StarThreshold { max_time_s: Some(90.0), max_rail_touches: Some(2) },
        };
        assert!((timeout_s(Some(&objective), 1000.0) - 162.0).abs() < 0.01);
        let star3_only = ObjectiveDef {
            star2: StarThreshold { max_time_s: None, max_rail_touches: Some(2) },
            ..objective
        };
        assert!((timeout_s(Some(&star3_only), 1000.0) - 120.0).abs() < 0.01);
        assert!(timeout_s(None, 1000.0).is_finite());
    }
}
