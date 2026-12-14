//! GRIP ZERO audio: fully synthesized, no audio files.
//!
//! Engine/exhaust sound is real-time synthesis in the sense that matters
//! for gameplay: each vehicle gets two seamlessly looping PCM layers
//! (light-load and full-load) rendered from a per-vehicle harmonic
//! profile, and playback pitch/volume are driven every frame by the
//! physics RPM and throttle/load. Pitch follows the firing frequency
//! (`rpm / 60 * cylinders / 2` for a four-stroke), the load layer
//! crossfades in with throttle, shift torque-cut dips the load layer,
//! kickdown adds a flare boost, and lift-off at high rpm raises the
//! burble-heavy light layer. Turbo whistle (trailer truck, faint on
//! SUV/bus), tyre skid (wheel slip), wind (road speed), impacts,
//! countdown beeps, UI clicks, a result jingle and two BGM loops
//! (menu / driving) are all generated PCM too -- see
//! `assets/audio/LICENSE.md`. Nothing is sampled or downloaded, so
//! there is no third-party licence to track.
//!
//! Cost discipline (thermal profile unchanged): buffers are rendered
//! once, lazily, on the first user interaction (which is also the web
//! autoplay gate -- no `AudioPlayer` exists before it), cached per
//! vehicle, and -- v0.3.2 -- spread one buffer per frame: rendering
//! all ten common buffers (incl. two 8 s BGM loops) plus both engine
//! layers in the single tap-to-start frame was a startup freeze /
//! ANR contributor on the phone. The per-frame path only writes
//! sink speed/volume when
//! the value actually moved. No allocations in the audio update.
//! Skid/wind/BGM gains update at 20 Hz; engine pitch/volume every
//! frame so revs and shift cuts stay responsive.

use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, Decodable, PlaybackSettings, Source, Volume,
};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use std::num::NonZero;
use std::sync::Arc;
use std::time::Duration;

use crate::stage::VehicleKind;
use crate::{Flow, Game, Outcome, Screen};

/// All synthesized buffers share one sample rate. 22.05 kHz keeps the
/// render cost and memory low; engine harmonics are capped well below
/// Nyquist even at redline pitch-up (see `max_order` per profile).
pub const SAMPLE_RATE: u32 = 22_050;

// ---------------------------------------------------------------------------
// Gain budget. Buffer peaks are normalized to <= 0.85 and sink gains are
// capped so that even if every loop and a one-shot peak at the same
// instant, the mix stays at or below full scale (asserted in tests).
// BGM sits well under the engine by design.
// ---------------------------------------------------------------------------
const ENGINE_GAIN: f32 = 0.52;
const ENGINE_PEAK: f32 = 0.80;
const TURBO_GAIN: f32 = 0.07;
const TURBO_PEAK: f32 = 0.60;
const SKID_GAIN: f32 = 0.20;
const SKID_PEAK: f32 = 0.70;
const WIND_GAIN: f32 = 0.14;
const WIND_PEAK: f32 = 0.70;
const BGM_MENU_GAIN: f32 = 0.10;
const BGM_DRIVE_GAIN: f32 = 0.08;
const BGM_PEAK: f32 = 0.65;
const ONESHOT_GAIN: f32 = 0.22;
const ONESHOT_PEAK: f32 = 0.80;

// ---------------------------------------------------------------------------
// PCM source asset + decoder (Bevy `Decodable` over an in-memory buffer).
// ---------------------------------------------------------------------------

#[derive(Asset, TypePath, Clone)]
pub struct PcmSource {
    samples: Arc<[f32]>,
    sample_rate: u32,
}

impl PcmSource {
    fn new(samples: Vec<f32>) -> Self {
        Self {
            samples: samples.into(),
            sample_rate: SAMPLE_RATE,
        }
    }
}

pub struct PcmDecoder {
    samples: Arc<[f32]>,
    pos: usize,
    sample_rate: u32,
}

impl Iterator for PcmDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let sample = self.samples.get(self.pos).copied()?;
        self.pos += 1;
        Some(sample)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.samples.len() - self.pos;
        (remaining, Some(remaining))
    }
}

impl Source for PcmDecoder {
    fn current_span_len(&self) -> Option<usize> {
        if self.pos >= self.samples.len() {
            Some(0)
        } else {
            Some(self.samples.len())
        }
    }
    fn channels(&self) -> NonZero<u16> {
        NonZero::new(1).unwrap()
    }
    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(self.sample_rate).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(
            self.samples.len() as f32 / self.sample_rate as f32,
        ))
    }
}

impl Decodable for PcmSource {
    type Decoder = PcmDecoder;
    fn decoder(&self) -> PcmDecoder {
        PcmDecoder {
            samples: self.samples.clone(),
            pos: 0,
            sample_rate: self.sample_rate,
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic RNG + small DSP helpers (offline buffer rendering only).
// ---------------------------------------------------------------------------

struct Rng(u32);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        // xorshift32; deterministic so buffers (and level tests) are stable.
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    }
}

fn normalize(samples: &mut [f32], target_peak: f32) {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 1e-6 {
        let scale = target_peak / peak;
        for s in samples.iter_mut() {
            *s *= scale;
        }
    }
}

/// One-pole low-passed noise, loop-crossfaded so it repeats seamlessly.
/// `alpha` is the one-pole coefficient (smaller = darker).
fn filtered_noise_loop(rng: &mut Rng, len: usize, alpha: f32) -> Vec<f32> {
    const FADE: usize = 1_024;
    let mut raw = Vec::with_capacity(len + FADE);
    let mut lp = 0.0f32;
    for _ in 0..len + FADE {
        lp += alpha * (rng.next_f32() - lp);
        raw.push(lp);
    }
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        *sample = if i < FADE {
            let t = i as f32 / FADE as f32;
            raw[i] * t + raw[len + i] * (1.0 - t)
        } else {
            raw[i]
        };
    }
    out
}

fn soft_clip(x: f32) -> f32 {
    (x * 1.4).tanh() / 1.4f32.tanh()
}

// ---------------------------------------------------------------------------
// Per-vehicle engine profiles.
//
// The loop buffers are rendered at `base_rpm`; playback speed is
// `rpm / base_rpm`, so the firing frequency tracks RPM exactly while
// the harmonic recipe (order weights, diesel knock, intake/exhaust
// noise band, burble, turbo) gives each vehicle its character:
//
// - Sedan 3.0 NA V6 (750-6500): bright, smooth, revvy. Slow harmonic
//   decay, orders up to 48, clear half-orders, light burble on lift-off.
// - SUV (800-6200): deeper and muted. Steeper decay, fewer orders,
//   more crank/sub weight, darker noise band, faint turbo whistle.
// - Bus diesel (600-2200): low rumble, slow rev. Very steep decay,
//   strong per-firing knock pulse, dark noise, faint turbo.
// - Trailer truck diesel (600-2100): heaviest sub + knock, plus a
//   proper turbo whistle layer driven by load and rpm.
// - Van (800-4800, not in the current lineup): mid diesel-ish fallback.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct EngineProfile {
    pub kind: VehicleKind,
    pub idle_rpm: f32,
    pub redline_rpm: f32,
    pub base_rpm: f32,
    pub cylinders: f32,
    /// Harmonic amplitude decay exponent (light / full load).
    pub decay_light: f32,
    pub decay_load: f32,
    /// Highest crank order rendered (caps aliasing at redline pitch-up).
    pub max_order: f32,
    /// Half-order (1.5, 4.5, ...) weight relative to firing orders.
    pub half_order_gain: f32,
    /// Crank-order (1st/2nd) weight: sub/imbalance rumble.
    pub crank_gain: f32,
    /// Diesel knock: per-firing exponential pulse amount (0 = petrol).
    pub knock: f32,
    pub knock_decay: f32,
    /// Intake/exhaust noise: one-pole alpha (brightness) + gains.
    pub noise_alpha: f32,
    pub noise_gain_light: f32,
    pub noise_gain_load: f32,
    /// Exhaust burble amount in the light layer (lift-off character).
    pub burble_gain: f32,
    /// Turbo whistle layer gain (0 = naturally aspirated).
    pub turbo_gain: f32,
}

pub fn engine_profile(kind: VehicleKind) -> EngineProfile {
    match kind {
        VehicleKind::SedanRwd => EngineProfile {
            kind,
            idle_rpm: 750.0,
            redline_rpm: 6_500.0,
            base_rpm: 2_300.0,
            cylinders: 6.0,
            decay_light: 1.15,
            decay_load: 0.85,
            max_order: 48.0,
            half_order_gain: 0.45,
            crank_gain: 0.35,
            knock: 0.0,
            knock_decay: 6.0,
            noise_alpha: 0.35,
            noise_gain_light: 0.10,
            noise_gain_load: 0.30,
            burble_gain: 0.35,
            turbo_gain: 0.0,
        },
        VehicleKind::SuvAwd => EngineProfile {
            kind,
            idle_rpm: 800.0,
            redline_rpm: 6_200.0,
            base_rpm: 2_100.0,
            cylinders: 6.0,
            decay_light: 1.45,
            decay_load: 1.15,
            max_order: 36.0,
            half_order_gain: 0.35,
            crank_gain: 0.55,
            knock: 0.08,
            knock_decay: 5.0,
            noise_alpha: 0.20,
            noise_gain_light: 0.08,
            noise_gain_load: 0.22,
            burble_gain: 0.22,
            turbo_gain: 0.25,
        },
        VehicleKind::VanFwd => EngineProfile {
            kind,
            idle_rpm: 800.0,
            redline_rpm: 4_800.0,
            base_rpm: 1_900.0,
            cylinders: 4.0,
            decay_light: 1.30,
            decay_load: 1.00,
            max_order: 36.0,
            half_order_gain: 0.30,
            crank_gain: 0.45,
            knock: 0.25,
            knock_decay: 6.0,
            noise_alpha: 0.22,
            noise_gain_light: 0.09,
            noise_gain_load: 0.24,
            burble_gain: 0.18,
            turbo_gain: 0.35,
        },
        VehicleKind::Bus => EngineProfile {
            kind,
            idle_rpm: 600.0,
            redline_rpm: 2_200.0,
            base_rpm: 1_150.0,
            cylinders: 6.0,
            decay_light: 1.70,
            decay_load: 1.40,
            max_order: 30.0,
            half_order_gain: 0.25,
            crank_gain: 0.80,
            knock: 0.85,
            knock_decay: 7.0,
            noise_alpha: 0.10,
            noise_gain_light: 0.12,
            noise_gain_load: 0.26,
            burble_gain: 0.10,
            turbo_gain: 0.15,
        },
        VehicleKind::Trailer => EngineProfile {
            kind,
            idle_rpm: 600.0,
            redline_rpm: 2_100.0,
            base_rpm: 1_100.0,
            cylinders: 6.0,
            decay_light: 1.55,
            decay_load: 1.25,
            max_order: 36.0,
            half_order_gain: 0.28,
            crank_gain: 0.95,
            knock: 1.0,
            knock_decay: 6.0,
            noise_alpha: 0.12,
            noise_gain_light: 0.13,
            noise_gain_load: 0.30,
            burble_gain: 0.12,
            turbo_gain: 1.0,
        },
    }
}

impl EngineProfile {
    /// Four-stroke firing frequency at a given engine speed.
    pub fn firing_freq_hz(&self, rpm: f32) -> f32 {
        rpm / 60.0 * self.cylinders / 2.0
    }

    /// Playback speed that pitches the base-rpm loop to `rpm`.
    pub fn playback_speed(&self, rpm: f32) -> f32 {
        (rpm / self.base_rpm).clamp(0.2, 4.0)
    }

    pub fn rpm_frac(&self, rpm: f32) -> f32 {
        ((rpm - self.idle_rpm) / (self.redline_rpm - self.idle_rpm)).clamp(0.0, 1.0)
    }

    /// Crank-order weights for one layer: (order, amplitude) pairs.
    /// Firing orders (multiples of cylinders/2) dominate; half-orders
    /// and crank orders fill in the character between them.
    fn order_weights(&self, load: bool) -> Vec<(f32, f32)> {
        let decay = if load { self.decay_load } else { self.decay_light };
        let firing_order = self.cylinders / 2.0;
        let mut weights = Vec::new();
        let mut order = 0.5f32;
        while order <= self.max_order {
            let k = (order / firing_order).max(0.34);
            let amp = if (order / firing_order).fract().abs() < 0.01 {
                k.powf(-decay)
            } else if order < firing_order {
                // Crank / sub orders: rumble under the firing fundamental.
                self.crank_gain * (1.0 / order).powf(0.7)
            } else {
                self.half_order_gain * k.powf(-decay)
            };
            weights.push((order, amp));
            order += 0.5;
        }
        weights
    }

    /// Amplitude-weighted mean harmonic frequency of the load layer at
    /// base rpm -- a one-number brightness measure used to assert the
    /// vehicles really do sound different from each other.
    pub fn spectral_centroid_hz(&self) -> f32 {
        let crank_hz = self.base_rpm / 60.0;
        let (mut num, mut den) = (0.0f32, 0.0f32);
        for (order, amp) in self.order_weights(true) {
            num += order * crank_hz * amp;
            den += amp;
        }
        num / den.max(1e-6)
    }
}

/// Render one engine loop layer. Length is an even number of crank
/// revolutions at base rpm (~1.2 s) so every half-order is periodic
/// and the loop is seamless; the noise component is crossfaded.
fn render_engine_layer(profile: &EngineProfile, load: bool, seed: u32) -> Vec<f32> {
    let crank_hz = profile.base_rpm / 60.0;
    // Multiple of 8 so the burble gate's subharmonics are loop-periodic too.
    let crank_cycles = (((1.2 * crank_hz) as usize + 4) / 8 * 8).max(8);
    let len = (crank_cycles as f32 / crank_hz * SAMPLE_RATE as f32) as usize;
    let weights = profile.order_weights(load);
    let mut rng = Rng(seed);
    // Small deterministic phase spread: aligned phases sound like a
    // buzzer, fully random phases lose the exhaust pulse. Diesels keep
    // phases tighter (harder pulse), the sedan spreads more (smooth).
    let phase_spread = if profile.knock > 0.5 { 0.6 } else { 1.6 };
    let phases: Vec<f32> = weights
        .iter()
        .map(|_| rng.next_f32() * phase_spread)
        .collect();
    let noise_gain = if load {
        profile.noise_gain_load
    } else {
        profile.noise_gain_light
    };
    let noise = filtered_noise_loop(&mut rng, len, profile.noise_alpha);
    let burble_noise = filtered_noise_loop(&mut rng, len, 0.05);
    let firing_order = profile.cylinders / 2.0;

    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        // Crank phase in revolutions; periodic over the loop by construction.
        let crank_phase = i as f32 / len as f32 * crank_cycles as f32;
        let mut tone = 0.0f32;
        for (idx, (order, amp)) in weights.iter().enumerate() {
            tone += amp
                * (std::f32::consts::TAU * order * crank_phase + phases[idx]).sin();
        }
        // Diesel knock: a decaying thump on every firing.
        let firing_phase = crank_phase * firing_order;
        let pulse = (-firing_phase.fract() * profile.knock_decay).exp();
        let knock = profile.knock * (if load { 0.9 } else { 0.6 }) * (pulse - 0.25);
        // Exhaust noise rides the firing pulse; burble (light layer
        // only) is dark noise gated at half the firing rate with a
        // wobbling gate so lift-off pops irregularly.
        let gate = 0.55 + 0.45 * pulse;
        let burble = if load {
            0.0
        } else {
            let wobble = (std::f32::consts::TAU * crank_phase * 0.5
                + 1.7 * (std::f32::consts::TAU * crank_phase * 0.125).sin())
            .sin();
            profile.burble_gain * burble_noise[i] * (0.35 + 0.65 * wobble.max(0.0)) * gate
        };
        // Pulse-shaped amplitude: exhaust pressure rises on each
        // firing and falls between them (deeper on diesels), which
        // keeps the waveform from sounding like a steady buzzer.
        let pulse_mod = if profile.knock > 0.5 {
            0.30 + 0.70 * pulse
        } else {
            0.60 + 0.40 * pulse
        };
        *sample = soft_clip(
            tone * 0.55 * pulse_mod + knock + noise[i] * noise_gain * gate + burble,
        );
    }
    normalize(&mut out, ENGINE_PEAK);
    out
}

/// Turbo whistle loop: a near-sine around 2.9 kHz (pitched by playback
/// speed with rpm) with a faint octave and breath noise. Rendered at
/// a frequency that is an integer number of cycles over the loop.
fn render_turbo_loop() -> Vec<f32> {
    let len = SAMPLE_RATE as usize; // 1 s
    let mut rng = Rng(0x7e57_0001);
    let noise = filtered_noise_loop(&mut rng, len, 0.6);
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let vibrato = 1.0 + 0.004 * (std::f32::consts::TAU * 7.0 * t).sin();
        let phase = std::f32::consts::TAU * 2_900.0 * t * vibrato;
        *sample = phase.sin() * 0.8 + (phase * 2.0).sin() * 0.18 + noise[i] * 0.10;
    }
    normalize(&mut out, TURBO_PEAK);
    out
}

// ---------------------------------------------------------------------------
// SFX + BGM buffer rendering (all original synthesis; see LICENSE.md).
// ---------------------------------------------------------------------------

fn render_beep(freq: f32, seconds: f32) -> Vec<f32> {
    let len = (seconds * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.01).min(1.0) * (1.0 - (t / seconds).powi(3));
        *sample = ((std::f32::consts::TAU * freq * t).sin()
            + 0.25 * (std::f32::consts::TAU * freq * 2.0 * t).sin())
            * env;
    }
    normalize(&mut out, ONESHOT_PEAK);
    out
}

fn render_click() -> Vec<f32> {
    let len = (0.06 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0xc11c_0001);
    let mut out = vec![0.0f32; len];
    let mut lp = 0.0f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        lp += 0.5 * (rng.next_f32() - lp);
        *sample = (lp * 0.7 + (std::f32::consts::TAU * 1_800.0 * t).sin() * 0.5)
            * (-t * 90.0).exp();
    }
    normalize(&mut out, ONESHOT_PEAK * 0.7);
    out
}

/// Rail/crash impact: dark noise burst over a low thump. Played at
/// lower speed + higher gain for a full crash.
fn render_impact() -> Vec<f32> {
    let len = (0.45 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x19ac_7001);
    let mut out = vec![0.0f32; len];
    let mut lp = 0.0f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        lp += 0.16 * (rng.next_f32() - lp);
        let thump = (std::f32::consts::TAU * (58.0 - 18.0 * t) * t).sin() * (-t * 11.0).exp();
        *sample = soft_clip(lp * 2.2 * (-t * 16.0).exp() + thump * 0.9);
    }
    normalize(&mut out, ONESHOT_PEAK);
    out
}

/// Result jingle: short original major arpeggio (C5 E5 G5 C6).
fn render_jingle() -> Vec<f32> {
    let notes = [523.25f32, 659.25, 783.99, 1_046.5];
    let len = (1.1 * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut value = 0.0f32;
        for (n, freq) in notes.iter().enumerate() {
            let start = n as f32 * 0.14;
            if t >= start {
                let lt = t - start;
                value += ((std::f32::consts::TAU * freq * lt).sin()
                    + 0.3 * (std::f32::consts::TAU * freq * 2.0 * lt).sin())
                    * (-lt * 4.5).exp();
            }
        }
        *sample = value;
    }
    normalize(&mut out, ONESHOT_PEAK * 0.85);
    out
}

/// Tyre skid loop: band-passed noise (difference of two one-poles)
/// plus a faint squeal tone whose frequency is loop-periodic.
fn render_skid_loop() -> Vec<f32> {
    let len = 2 * SAMPLE_RATE as usize;
    let mut rng = Rng(0x5c1d_0001);
    let fast = filtered_noise_loop(&mut rng, len, 0.45);
    let slow = filtered_noise_loop(&mut rng, len, 0.06);
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let squeal = (std::f32::consts::TAU * 1_150.0 * t).sin() * 0.16
            + (std::f32::consts::TAU * 1_725.0 * t).sin() * 0.07;
        let am = 0.8 + 0.2 * (std::f32::consts::TAU * 13.0 * t).sin();
        *sample = ((fast[i] - slow[i]) * 1.6 + squeal) * am;
    }
    normalize(&mut out, SKID_PEAK);
    out
}

/// Wind loop: dark noise with slow swells; gain/pitch follow speed.
fn render_wind_loop() -> Vec<f32> {
    let len = 3 * SAMPLE_RATE as usize;
    let mut rng = Rng(0x11d0_0001);
    let dark = filtered_noise_loop(&mut rng, len, 0.035);
    let mid = filtered_noise_loop(&mut rng, len, 0.14);
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let swell = 0.75
            + 0.25 * (std::f32::consts::TAU * t / 3.0).sin()
            + 0.12 * (std::f32::consts::TAU * 2.0 * t / 3.0 + 1.3).sin();
        *sample = (dark[i] * 1.5 + mid[i] * 0.45) * swell;
    }
    normalize(&mut out, WIND_PEAK);
    out
}

// BGM: original 8-second loops composed for this project.
// Menu: Am - F - C - G pad + soft bass + sparse pentatonic arp.
// Driving: same progression at a driving pulse (8th-note bass,
// chord stabs, brighter arp), mixed under the engine.
const BGM_CHORDS: [[f32; 3]; 4] = [
    [220.00, 261.63, 329.63], // Am
    [174.61, 220.00, 261.63], // F
    [196.00, 261.63, 329.63], // C (G in bass)
    [196.00, 246.94, 293.66], // G
];
const BGM_BASS: [f32; 4] = [110.00, 87.31, 98.00, 98.00];
const BGM_ARP: [f32; 8] = [440.0, 523.25, 659.25, 523.25, 587.33, 659.25, 783.99, 659.25];

fn render_bgm_loop(driving: bool) -> Vec<f32> {
    let seconds = 8.0f32;
    let len = (seconds * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0f32; len];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let chord = ((t / 2.0) as usize) % 4;
        let chord_t = t % 2.0;
        // Raised-cosine chord envelope, overlapping neighbours so the
        // progression (and the loop point) crossfades smoothly.
        let env = (std::f32::consts::PI * chord_t / 2.0).sin().powi(2);
        let mut value = 0.0f32;
        for freq in BGM_CHORDS[chord] {
            value += (std::f32::consts::TAU * freq * t).sin() * 0.16 * env
                + (std::f32::consts::TAU * freq * 2.0 * t).sin() * 0.04 * env;
        }
        let bass = BGM_BASS[chord];
        if driving {
            // 8th-note pulse at 120 BPM (0.25 s per note).
            let step_t = t % 0.25;
            let pulse = (-step_t * 9.0).exp();
            value += (std::f32::consts::TAU * bass * t).sin() * 0.34 * pulse;
            value += (std::f32::consts::TAU * bass * 2.0 * t).sin() * 0.10 * pulse;
            // Off-beat chord stab.
            let stab_t = (t + 0.125) % 0.5;
            if stab_t < 0.12 {
                for freq in BGM_CHORDS[chord] {
                    value += (std::f32::consts::TAU * freq * 2.0 * t).sin()
                        * 0.05
                        * (-stab_t * 22.0).exp();
                }
            }
        } else {
            value += (std::f32::consts::TAU * bass * t).sin() * 0.20 * env;
        }
        // Arpeggio: one note per 0.5 s (menu) / 0.25 s (driving).
        let step = if driving { 0.25 } else { 0.5 };
        let step_idx = (t / step) as usize;
        let note = BGM_ARP[step_idx % BGM_ARP.len()] * if driving { 1.0 } else { 0.5 };
        let note_t = t % step;
        let arp_gain = if driving { 0.10 } else { 0.12 };
        value += (std::f32::consts::TAU * note * t).sin()
            * arp_gain
            * (-note_t * if driving { 7.0 } else { 3.5 }).exp();
        *sample = value;
    }
    normalize(&mut out, BGM_PEAK);
    out
}

// ---------------------------------------------------------------------------
// Physics -> audio mappings (pure functions, unit-tested).
// ---------------------------------------------------------------------------

/// Web autoplay gate: audio may only start after a real user gesture.
/// No `AudioPlayer` is spawned before this returns true.
pub fn should_unlock(key_pressed: bool, mouse_pressed: bool, touch_pressed: bool) -> bool {
    key_pressed || mouse_pressed || touch_pressed
}

/// Engine layer gains + playback speed for one frame.
/// `load` is delivered throttle 0..1 (plus kickdown flare), `shift_cut`
/// is true during the gearbox torque-interruption window.
pub fn engine_mix(
    profile: &EngineProfile,
    rpm: f32,
    load: f32,
    shift_cut: bool,
) -> (f32, f32, f32) {
    let load = load.clamp(0.0, 1.0);
    let rpm_frac = profile.rpm_frac(rpm);
    // Overall level: audible idle, swelling with revs and load.
    let total = ENGINE_GAIN * (0.30 + 0.70 * load) * (0.55 + 0.45 * rpm_frac);
    // Linear crossfade (peak sum stays bounded; see gain budget) with
    // a small mid-crossfade compensation for the RMS dip.
    let share = load.powf(1.3);
    let compensation = 1.0 + 0.15 * 4.0 * share * (1.0 - share);
    let mut light = total * (1.0 - share) * compensation;
    let mut load_vol = total * share * compensation;
    // Lift-off burble: light layer (which carries the burble) swells
    // when the throttle closes at high rpm.
    if load < 0.12 && rpm_frac > 0.35 {
        light *= 1.0 + (rpm_frac - 0.35) * 2.0;
    }
    // Shift torque-cut: the load layer drops out audibly, as in a
    // real automatic's ignition/fuel cut during the shift.
    if shift_cut {
        load_vol *= 0.30;
        light *= 0.65;
    }
    (
        light.min(ENGINE_GAIN),
        load_vol.min(ENGINE_GAIN),
        profile.playback_speed(rpm),
    )
}

/// Skid level 0..1 from the worst wheel's combined slip.
/// Slip ratio peaks near 0.11 and slip angle near 0.10 rad on dry
/// tarmac; sustained values well past peak mean sliding.
pub fn skid_level(max_slip_ratio: f32, max_slip_angle_rad: f32, speed_mps: f32) -> f32 {
    let normalized = (max_slip_ratio.abs() / 0.22).max(max_slip_angle_rad.abs() / 0.14);
    let level = ((normalized - 0.75) / 0.9).clamp(0.0, 1.0);
    let speed_factor = ((speed_mps - 2.5) / 6.0).clamp(0.0, 1.0);
    level * speed_factor
}

/// Wind level 0..1 from road speed (quadratic, like aero noise).
pub fn wind_level(speed_kmh: f32) -> f32 {
    (speed_kmh / 165.0).clamp(0.0, 1.0).powi(2)
}

// ---------------------------------------------------------------------------
// Runtime state + system.
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CommonHandles {
    skid: Handle<PcmSource>,
    wind: Handle<PcmSource>,
    turbo: Handle<PcmSource>,
    bgm_menu: Handle<PcmSource>,
    bgm_drive: Handle<PcmSource>,
    beep_low: Handle<PcmSource>,
    beep_go: Handle<PcmSource>,
    click: Handle<PcmSource>,
    impact: Handle<PcmSource>,
    jingle: Handle<PcmSource>,
}

#[derive(Default)]
struct Applied {
    light_vol: f32,
    load_vol: f32,
    turbo_vol: f32,
    engine_speed: f32,
    load_speed: f32,
    turbo_speed: f32,
    skid_vol: f32,
    skid_speed: f32,
    wind_vol: f32,
    wind_speed: f32,
    bgm_menu_vol: f32,
    bgm_drive_vol: f32,
}

#[derive(Resource)]
pub struct AudioState {
    unlocked: bool,
    muted: bool,
    /// Staged common-buffer rendering: next buffer index to render
    /// (0 = waiting for the first gesture, 1..=10 rendering).
    init_step: u8,
    /// Common handles rendered so far, in CommonHandles field order.
    common_partial: [Option<Handle<PcmSource>>; 10],
    /// Engine layer rendering in progress: (vehicle, light handle)
    /// while the load layer renders on the next frame.
    engine_pending: Option<(VehicleKind, Handle<PcmSource>)>,
    common: Option<CommonHandles>,
    engine_cache: [Option<(Handle<PcmSource>, Handle<PcmSource>)>; 5],
    engine_kind: Option<VehicleKind>,
    light_entity: Option<Entity>,
    load_entity: Option<Entity>,
    turbo_entity: Option<Entity>,
    skid_entity: Option<Entity>,
    wind_entity: Option<Entity>,
    bgm_menu_entity: Option<Entity>,
    bgm_drive_entity: Option<Entity>,
    applied: Applied,
    rpm_smooth: f32,
    load_smooth: f32,
    skid_smooth: f32,
    wind_smooth: f32,
    bgm_menu_smooth: f32,
    bgm_drive_smooth: f32,
    flare: f32,
    slow_accum: f32,
    prev_screen: Screen,
    prev_countdown_ceil: i32,
    prev_rail_touches: u32,
    prev_outcome: Outcome,
    prev_shift_timer: f32,
    loops_paused: bool,
    bgm_paused: bool,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            unlocked: false,
            muted: false,
            init_step: 0,
            common_partial: std::array::from_fn(|_| None),
            engine_pending: None,
            common: None,
            engine_cache: std::array::from_fn(|_| None),
            engine_kind: None,
            light_entity: None,
            load_entity: None,
            turbo_entity: None,
            skid_entity: None,
            wind_entity: None,
            bgm_menu_entity: None,
            bgm_drive_entity: None,
            applied: Applied {
                light_vol: -1.0,
                load_vol: -1.0,
                turbo_vol: -1.0,
                engine_speed: -1.0,
                load_speed: -1.0,
                turbo_speed: -1.0,
                skid_vol: -1.0,
                skid_speed: -1.0,
                wind_vol: -1.0,
                wind_speed: -1.0,
                bgm_menu_vol: -1.0,
                bgm_drive_vol: -1.0,
            },
            rpm_smooth: 0.0,
            load_smooth: 0.0,
            skid_smooth: 0.0,
            wind_smooth: 0.0,
            bgm_menu_smooth: 0.0,
            bgm_drive_smooth: 0.0,
            flare: 0.0,
            slow_accum: 0.0,
            prev_screen: Screen::Loading,
            prev_countdown_ceil: 4,
            prev_rail_touches: 0,
            prev_outcome: Outcome::Running,
            prev_shift_timer: 0.0,
            loops_paused: false,
            bgm_paused: false,
        }
    }
}

fn kind_index(kind: VehicleKind) -> usize {
    match kind {
        VehicleKind::SedanRwd => 0,
        VehicleKind::SuvAwd => 1,
        VehicleKind::VanFwd => 2,
        VehicleKind::Bus => 3,
        VehicleKind::Trailer => 4,
    }
}

fn spawn_loop(commands: &mut Commands, handle: &Handle<PcmSource>) -> Entity {
    commands
        .spawn((
            AudioPlayer(handle.clone()),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ))
        .id()
}

fn play_oneshot(
    commands: &mut Commands,
    handle: &Handle<PcmSource>,
    volume: f32,
    speed: f32,
    muted: bool,
) {
    if muted || volume <= 0.001 {
        return;
    }
    commands.spawn((
        AudioPlayer(handle.clone()),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(volume))
            .with_speed(speed),
    ));
}

/// Write volume/speed to a sink only when the value moved enough to
/// matter; returns false while the sink does not exist yet (Bevy
/// inserts it in PostUpdate) so the caller retries next frame.
fn apply_sink(
    sinks: &mut Query<&mut AudioSink>,
    entity: Option<Entity>,
    volume: f32,
    speed: f32,
    last_volume: &mut f32,
    last_speed: &mut f32,
) -> bool {
    let Some(entity) = entity else { return true };
    let Ok(mut sink) = sinks.get_mut(entity) else {
        return false;
    };
    if (volume - *last_volume).abs() > 0.0015 {
        sink.set_volume(Volume::Linear(volume.max(0.0)));
        *last_volume = volume;
    }
    if (speed - *last_speed).abs() > 0.002 {
        sink.set_speed(speed);
        *last_speed = speed;
    }
    true
}

fn set_paused(
    sinks: &mut Query<&mut AudioSink>,
    entities: &[Option<Entity>],
    paused: bool,
    applied: &mut bool,
) {
    if *applied == paused {
        return;
    }
    let mut all_found = true;
    for entity in entities.iter().flatten() {
        match sinks.get_mut(*entity) {
            Ok(sink) => {
                if paused {
                    sink.pause();
                } else {
                    sink.play();
                }
            }
            Err(_) => all_found = false,
        }
    }
    if all_found {
        *applied = paused;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn audio_system(
    mut commands: Commands,
    mut sources: ResMut<Assets<PcmSource>>,
    game: Res<Game>,
    flow: Res<Flow>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut state: ResMut<AudioState>,
    mut sinks: Query<&mut AudioSink>,
) {
    // Autoplay gate (web) + lazy init, staged one buffer per frame
    // (v0.3.2): the first tap used to synthesize every common buffer
    // (skid/wind/turbo loops, two 8 s BGM loops, one-shots) and both
    // engine layers in a single frame -- a visible freeze exactly
    // when the player taps to start. Now each frame renders at most
    // one buffer; loops spawn once all ten exist (~10 frames, well
    // inside the countdown), and engine layers render on their own
    // two frames below.
    if !state.unlocked {
        if state.init_step == 0 {
            let gesture = should_unlock(
                keys.get_just_pressed().next().is_some(),
                mouse.just_pressed(MouseButton::Left),
                touches.iter_just_pressed().next().is_some(),
            );
            if !gesture {
                state.prev_screen = flow.screen;
                return;
            }
            state.init_step = 1;
        }
        let step = state.init_step as usize; // 1..=10
        let handle = sources.add(PcmSource::new(match step {
            1 => render_skid_loop(),
            2 => render_wind_loop(),
            3 => render_turbo_loop(),
            4 => render_bgm_loop(false),
            5 => render_bgm_loop(true),
            6 => render_beep(660.0, 0.14),
            7 => render_beep(990.0, 0.38),
            8 => render_click(),
            9 => render_impact(),
            _ => render_jingle(),
        }));
        state.common_partial[step - 1] = Some(handle);
        state.init_step += 1;
        if state.init_step <= 10 {
            state.prev_screen = flow.screen;
            return;
        }
        let mut take = |i: usize| state.common_partial[i].take().unwrap();
        let common = CommonHandles {
            skid: take(0),
            wind: take(1),
            turbo: take(2),
            bgm_menu: take(3),
            bgm_drive: take(4),
            beep_low: take(5),
            beep_go: take(6),
            click: take(7),
            impact: take(8),
            jingle: take(9),
        };
        state.skid_entity = Some(spawn_loop(&mut commands, &common.skid));
        state.wind_entity = Some(spawn_loop(&mut commands, &common.wind));
        state.bgm_menu_entity = Some(spawn_loop(&mut commands, &common.bgm_menu));
        state.bgm_drive_entity = Some(spawn_loop(&mut commands, &common.bgm_drive));
        state.common = Some(common);
        state.unlocked = true;
        state.rpm_smooth = game.vehicle.rpm;
        info!("grip-zero: audio unlocked (staged buffer render complete)");
        state.prev_screen = flow.screen;
        return;
    }

    if keys.just_pressed(KeyCode::KeyO) {
        state.muted = !state.muted;
        info!("grip-zero: audio {}", if state.muted { "muted" } else { "unmuted" });
    }
    let master = if state.muted { 0.0 } else { 1.0 };
    let dt = time.delta_secs().min(0.05);
    let screen = flow.screen;
    let vehicle = &game.vehicle;
    let profile = engine_profile(game.stage.vehicle);

    // (Re)spawn engine layers when the vehicle changes. Buffers are
    // cached per vehicle, so switching back is free.
    if state.engine_kind != Some(game.stage.vehicle) {
        for entity in [
            state.light_entity.take(),
            state.load_entity.take(),
            state.turbo_entity.take(),
        ]
        .into_iter()
        .flatten()
        {
            commands.entity(entity).despawn();
        }
        let index = kind_index(game.stage.vehicle);
        if state.engine_cache[index].is_none() {
            // Render one engine layer per frame (v0.3.2): light this
            // frame, load + spawn next frame.
            match state.engine_pending.take() {
                Some((pending_kind, light)) if pending_kind == game.stage.vehicle => {
                    let load = sources.add(PcmSource::new(render_engine_layer(
                        &profile,
                        true,
                        0xe002_0000 + index as u32,
                    )));
                    state.engine_cache[index] = Some((light, load));
                }
                _ => {
                    let light = sources.add(PcmSource::new(render_engine_layer(
                        &profile,
                        false,
                        0xe001_0000 + index as u32,
                    )));
                    state.engine_pending = Some((game.stage.vehicle, light));
                    state.prev_screen = screen;
                    return;
                }
            }
        }
        let (light, load) = state.engine_cache[index].clone().unwrap();
        state.light_entity = Some(spawn_loop(&mut commands, &light));
        state.load_entity = Some(spawn_loop(&mut commands, &load));
        if profile.turbo_gain > 0.0 {
            let turbo = state.common.as_ref().unwrap().turbo.clone();
            state.turbo_entity = Some(spawn_loop(&mut commands, &turbo));
        }
        state.engine_kind = Some(game.stage.vehicle);
        info!(
            "grip-zero: engine audio for {:?} (idle {} redline {} firing@redline {:.0} Hz centroid {:.0} Hz)",
            profile.kind,
            profile.idle_rpm,
            profile.redline_rpm,
            profile.firing_freq_hz(profile.redline_rpm),
            profile.spectral_centroid_hz()
        );
        state.applied.light_vol = -1.0;
        state.applied.load_vol = -1.0;
        state.applied.turbo_vol = -1.0;
        state.applied.engine_speed = -1.0;
        state.rpm_smooth = vehicle.rpm;
    }

    let common = state.common.clone().unwrap();

    // --- One-shot events -------------------------------------------------
    if screen != state.prev_screen {
        let click = matches!(
            (state.prev_screen, screen),
            (Screen::StageSelect, Screen::Countdown)
                | (Screen::Paused, Screen::Playing)
                | (Screen::Paused, Screen::Countdown)
                | (Screen::Paused, Screen::StageSelect)
                | (Screen::Finished, Screen::Countdown)
                | (Screen::Finished, Screen::StageSelect)
                | (Screen::Playing, Screen::Paused)
        );
        if click {
            play_oneshot(&mut commands, &common.click, ONESHOT_GAIN * 0.8, 1.0, state.muted);
        }
        if screen == Screen::Countdown {
            state.prev_countdown_ceil = 4;
        }
        if state.prev_screen == Screen::Countdown && screen == Screen::Playing {
            play_oneshot(&mut commands, &common.beep_go, ONESHOT_GAIN, 1.0, state.muted);
        }
        state.prev_screen = screen;
    }
    if screen == Screen::Countdown {
        let ceil = flow.countdown.ceil() as i32;
        if ceil != state.prev_countdown_ceil && (1..=3).contains(&ceil) {
            play_oneshot(&mut commands, &common.beep_low, ONESHOT_GAIN, 1.0, state.muted);
        }
        state.prev_countdown_ceil = ceil;
    }
    if game.rail_touches > state.prev_rail_touches {
        let gain = ONESHOT_GAIN * (0.45 + 0.55 * (vehicle.speed_kmh() / 90.0).clamp(0.0, 1.0));
        play_oneshot(&mut commands, &common.impact, gain, 1.05, state.muted);
    }
    state.prev_rail_touches = game.rail_touches;
    if game.outcome != state.prev_outcome {
        match game.outcome {
            Outcome::Cleared(_) => {
                play_oneshot(&mut commands, &common.jingle, ONESHOT_GAIN, 1.0, state.muted)
            }
            Outcome::Crashed => {
                play_oneshot(&mut commands, &common.impact, ONESHOT_GAIN, 0.68, state.muted)
            }
            Outcome::TimedOut => {
                play_oneshot(&mut commands, &common.beep_low, ONESHOT_GAIN, 0.7, state.muted)
            }
            Outcome::Stuck => {
                play_oneshot(&mut commands, &common.impact, ONESHOT_GAIN * 0.6, 0.85, state.muted)
            }
            Outcome::Running => {}
        }
        state.prev_outcome = game.outcome;
    }
    // Shift start: exhaust pop on upshift, flare boost on kickdown.
    if state.prev_shift_timer <= 0.0 && vehicle.shift_timer > 0.0 {
        match vehicle.pending_gear {
            Some(pending) if pending > vehicle.gear => {
                play_oneshot(
                    &mut commands,
                    &common.click,
                    ONESHOT_GAIN * 0.45,
                    0.5,
                    state.muted,
                );
            }
            Some(pending) if pending < vehicle.gear && vehicle.throttle_actual > 0.7 => {
                state.flare = 1.0;
            }
            _ => {}
        }
    }
    state.prev_shift_timer = vehicle.shift_timer;
    state.flare = (state.flare - dt / 0.6).max(0.0);

    // --- Pause / background handling ------------------------------------
    let focused = windows.single().map(|w| w.focused).unwrap_or(true);
    let loops_paused = !focused || screen == Screen::Paused;
    set_paused(
        &mut sinks,
        &[
            state.light_entity,
            state.load_entity,
            state.turbo_entity,
            state.skid_entity,
            state.wind_entity,
            state.bgm_drive_entity,
        ],
        loops_paused,
        &mut state.loops_paused,
    );
    set_paused(
        &mut sinks,
        &[state.bgm_menu_entity],
        !focused,
        &mut state.bgm_paused,
    );

    // --- Engine (every frame: revs and shift cuts stay responsive) -----
    let approach = |current: f32, target: f32, rate: f32| {
        current + (target - current) * (1.0 - (-rate * dt).exp())
    };
    state.rpm_smooth = approach(state.rpm_smooth, vehicle.rpm, 14.0);
    // Limiter fuel cut drops the load layer so the bounce is audible.
    let load_target = if vehicle.limiter_cut {
        0.08
    } else {
        vehicle.throttle_actual.max(state.flare * 0.9)
    };
    state.load_smooth = approach(state.load_smooth, load_target, 9.0);
    let engine_audible = matches!(screen, Screen::Countdown | Screen::Playing);
    let (mut light_vol, mut load_vol, engine_speed) = engine_mix(
        &profile,
        state.rpm_smooth,
        state.load_smooth,
        vehicle.shift_timer > 0.0,
    );
    if !engine_audible {
        // Finished: engine settles to a quiet idle under the jingle /
        // menu BGM. Menus and pause: silent.
        let idle = if screen == Screen::Finished { 0.35 } else { 0.0 };
        light_vol = ENGINE_GAIN * 0.16 * idle;
        load_vol = 0.0;
    }
    // Rev-limiter bounce at the top end under full throttle.
    if engine_audible
        && state.rpm_smooth > profile.redline_rpm * 0.97
        && state.load_smooth > 0.5
    {
        let bounce = 0.82 + 0.18 * (time.elapsed_secs() * std::f32::consts::TAU * 16.0).sin();
        light_vol *= bounce;
        load_vol *= bounce;
    }
    let turbo_vol = if engine_audible {
        TURBO_GAIN
            * profile.turbo_gain
            * state.load_smooth
            * (0.25 + 0.75 * profile.rpm_frac(state.rpm_smooth))
            * master
    } else {
        0.0
    };
    // Light and load share one speed; apply speed via the light sink
    // bookkeeping and mirror it to the load/turbo sinks.
    let (light_entity, load_entity, turbo_entity) =
        (state.light_entity, state.load_entity, state.turbo_entity);
    let rpm_smooth = state.rpm_smooth;
    let applied = &mut state.applied;
    let mut speed_applied = applied.engine_speed;
    apply_sink(
        &mut sinks,
        light_entity,
        light_vol * master,
        engine_speed,
        &mut applied.light_vol,
        &mut speed_applied,
    );
    apply_sink(
        &mut sinks,
        load_entity,
        load_vol * master,
        engine_speed,
        &mut applied.load_vol,
        &mut applied.load_speed,
    );
    apply_sink(
        &mut sinks,
        turbo_entity,
        turbo_vol,
        // Whistle pitch climbs faster than engine speed.
        0.55 + 0.75 * profile.rpm_frac(rpm_smooth),
        &mut applied.turbo_vol,
        &mut applied.turbo_speed,
    );
    state.applied.engine_speed = speed_applied;

    // --- Skid / wind / BGM at 20 Hz --------------------------------------
    state.slow_accum += dt;
    if state.slow_accum < 0.05 {
        return;
    }
    let slow_dt = state.slow_accum;
    state.slow_accum = 0.0;
    let slow_approach = |current: f32, target: f32, rate: f32| {
        current + (target - current) * (1.0 - (-rate * slow_dt).exp())
    };
    let (mut max_ratio, mut max_angle) = (0.0f32, 0.0f32);
    for wheel in &vehicle.wheels {
        max_ratio = max_ratio.max(wheel.slip_ratio.abs());
        max_angle = max_angle.max(wheel.slip_angle.abs());
    }
    if let Some(trailer) = &vehicle.trailer {
        for wheel in &trailer.wheels {
            max_ratio = max_ratio.max(wheel.slip_ratio.abs());
            max_angle = max_angle.max(wheel.slip_angle.abs());
        }
    }
    let skid_target = if screen == Screen::Playing {
        skid_level(max_ratio, max_angle, vehicle.speed())
    } else {
        0.0
    };
    state.skid_smooth = slow_approach(state.skid_smooth, skid_target, 10.0);
    let wind_target = if matches!(screen, Screen::Playing | Screen::Countdown) {
        wind_level(vehicle.speed_kmh())
    } else {
        0.0
    };
    state.wind_smooth = slow_approach(state.wind_smooth, wind_target, 3.0);
    let (bgm_menu_target, bgm_drive_target) = match screen {
        Screen::StageSelect | Screen::Paused | Screen::Finished => (BGM_MENU_GAIN, 0.0),
        Screen::Countdown | Screen::Playing => (0.0, BGM_DRIVE_GAIN),
        Screen::Loading => (0.0, 0.0),
    };
    state.bgm_menu_smooth = slow_approach(state.bgm_menu_smooth, bgm_menu_target, 2.5);
    state.bgm_drive_smooth = slow_approach(state.bgm_drive_smooth, bgm_drive_target, 2.5);

    let (skid_entity, wind_entity, bgm_menu_entity, bgm_drive_entity) = (
        state.skid_entity,
        state.wind_entity,
        state.bgm_menu_entity,
        state.bgm_drive_entity,
    );
    let (skid_smooth, wind_smooth, bgm_menu_smooth, bgm_drive_smooth) = (
        state.skid_smooth,
        state.wind_smooth,
        state.bgm_menu_smooth,
        state.bgm_drive_smooth,
    );
    let applied = &mut state.applied;
    apply_sink(
        &mut sinks,
        skid_entity,
        SKID_GAIN * skid_smooth * master,
        0.9 + 0.3 * skid_smooth,
        &mut applied.skid_vol,
        &mut applied.skid_speed,
    );
    apply_sink(
        &mut sinks,
        wind_entity,
        WIND_GAIN * wind_smooth * master,
        0.75 + 0.45 * wind_smooth.sqrt(),
        &mut applied.wind_vol,
        &mut applied.wind_speed,
    );
    let mut dummy_speed = -1.0f32;
    apply_sink(
        &mut sinks,
        bgm_menu_entity,
        bgm_menu_smooth * master,
        1.0,
        &mut applied.bgm_menu_vol,
        &mut dummy_speed,
    );
    let mut dummy_speed = -1.0f32;
    apply_sink(
        &mut sinks,
        bgm_drive_entity,
        bgm_drive_smooth * master,
        1.0,
        &mut applied.bgm_drive_vol,
        &mut dummy_speed,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::VehicleSpec;

    const KINDS: [VehicleKind; 5] = [
        VehicleKind::SedanRwd,
        VehicleKind::SuvAwd,
        VehicleKind::VanFwd,
        VehicleKind::Bus,
        VehicleKind::Trailer,
    ];

    fn peak_rms(samples: &[f32]) -> (f32, f32) {
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        (peak, rms)
    }

    #[test]
    fn firing_frequency_tracks_rpm_per_vehicle() {
        // Four-stroke V6/I6: 3 firings per revolution.
        let sedan = engine_profile(VehicleKind::SedanRwd);
        assert!((sedan.firing_freq_hz(6_500.0) - 325.0).abs() < 0.1);
        assert!((sedan.firing_freq_hz(750.0) - 37.5).abs() < 0.1);
        let suv = engine_profile(VehicleKind::SuvAwd);
        assert!((suv.firing_freq_hz(6_200.0) - 310.0).abs() < 0.1);
        let bus = engine_profile(VehicleKind::Bus);
        assert!((bus.firing_freq_hz(2_200.0) - 110.0).abs() < 0.1);
        let trailer = engine_profile(VehicleKind::Trailer);
        assert!((trailer.firing_freq_hz(2_100.0) - 105.0).abs() < 0.1);
        // Playback speed is exactly rpm / base_rpm inside the clamp.
        for kind in KINDS {
            let p = engine_profile(kind);
            assert!((p.playback_speed(p.base_rpm) - 1.0).abs() < 1e-6);
            assert!(p.playback_speed(p.redline_rpm) > p.playback_speed(p.idle_rpm));
            // Pitch at idle/redline stays in a sane resampling range.
            assert!(p.playback_speed(p.idle_rpm) >= 0.3);
            assert!(p.playback_speed(p.redline_rpm) <= 3.0);
        }
    }

    #[test]
    fn profiles_match_physics_specs() {
        let cases = [
            (VehicleKind::SedanRwd, VehicleSpec::sports_rwd()),
            (VehicleKind::SuvAwd, VehicleSpec::suv_awd()),
            (VehicleKind::VanFwd, VehicleSpec::delivery_fwd()),
            (VehicleKind::Bus, VehicleSpec::bus()),
            (VehicleKind::Trailer, VehicleSpec::trailer_truck()),
        ];
        for (kind, spec) in cases {
            let p = engine_profile(kind);
            assert_eq!(p.idle_rpm, spec.idle_rpm, "{kind:?} idle");
            assert_eq!(p.redline_rpm, spec.redline_rpm, "{kind:?} redline");
        }
    }

    #[test]
    fn vehicles_sound_distinct() {
        let sedan = engine_profile(VehicleKind::SedanRwd);
        let suv = engine_profile(VehicleKind::SuvAwd);
        let bus = engine_profile(VehicleKind::Bus);
        let trailer = engine_profile(VehicleKind::Trailer);
        // Brightness ordering: revvy NA sedan brightest, SUV muted,
        // diesels darkest.
        assert!(sedan.spectral_centroid_hz() > suv.spectral_centroid_hz());
        assert!(suv.spectral_centroid_hz() > trailer.spectral_centroid_hz());
        assert!(trailer.spectral_centroid_hz() > bus.spectral_centroid_hz());
        // Diesel knock only on the heavy vehicles; turbo strongest on
        // the trailer truck, absent on the NA sedan.
        assert_eq!(sedan.knock, 0.0);
        assert!(bus.knock > 0.5 && trailer.knock > 0.5);
        assert_eq!(sedan.turbo_gain, 0.0);
        assert!(trailer.turbo_gain > suv.turbo_gain);
        assert!(trailer.turbo_gain > bus.turbo_gain);
        // Redline firing pitch separates petrol from diesel outright.
        assert!(sedan.firing_freq_hz(sedan.redline_rpm) > 2.5 * bus.firing_freq_hz(bus.redline_rpm));
        for kind in KINDS {
            let p = engine_profile(kind);
            eprintln!(
                "profile {kind:?}: idle {} redline {} base {} centroid {:.0} Hz knock {} turbo {}",
                p.idle_rpm,
                p.redline_rpm,
                p.base_rpm,
                p.spectral_centroid_hz(),
                p.knock,
                p.turbo_gain
            );
        }
    }

    #[test]
    fn rendered_buffers_have_sane_levels_and_no_clipping() {
        let mut report = Vec::new();
        for (index, kind) in KINDS.iter().enumerate() {
            let profile = engine_profile(*kind);
            for load in [false, true] {
                let buf = render_engine_layer(&profile, load, 0xe001_0000 + index as u32);
                let (peak, rms) = peak_rms(&buf);
                report.push(format!(
                    "engine {kind:?} {}: peak {peak:.3} rms {rms:.3} ({:.1} dBFS) len {}",
                    if load { "load" } else { "light" },
                    20.0 * rms.log10(),
                    buf.len()
                ));
                assert!(peak <= 0.85, "{kind:?} load={load} peak {peak}");
                assert!(rms > 0.05 && rms < 0.45, "{kind:?} load={load} rms {rms}");
                // Seamless loop: the wrap step is no larger than the
                // largest ordinary sample-to-sample step inside the
                // buffer (i.e. it sounds like just the next sample).
                let wrap = (buf[0] - buf[buf.len() - 1]).abs();
                let max_step = buf
                    .windows(2)
                    .fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
                assert!(
                    wrap <= max_step * 1.25,
                    "{kind:?} load={load} loop wrap {wrap} vs max step {max_step}"
                );
            }
        }
        let buffers: [(&str, Vec<f32>); 9] = [
            ("turbo", render_turbo_loop()),
            ("skid", render_skid_loop()),
            ("wind", render_wind_loop()),
            ("bgm_menu", render_bgm_loop(false)),
            ("bgm_drive", render_bgm_loop(true)),
            ("beep_low", render_beep(660.0, 0.14)),
            ("beep_go", render_beep(990.0, 0.38)),
            ("click", render_click()),
            ("impact", render_impact()),
        ];
        for (name, buf) in &buffers {
            let (peak, rms) = peak_rms(buf);
            report.push(format!(
                "{name}: peak {peak:.3} rms {rms:.3} ({:.1} dBFS) len {}",
                20.0 * rms.log10(),
                buf.len()
            ));
            assert!(peak <= 0.85, "{name} peak {peak}");
            assert!(rms > 0.02 && rms < 0.45, "{name} rms {rms}");
        }
        let (peak, rms) = peak_rms(&render_jingle());
        report.push(format!("jingle: peak {peak:.3} rms {rms:.3}"));
        assert!(peak <= 0.85 && rms > 0.02);
        for line in report {
            eprintln!("{line}");
        }
    }

    #[test]
    fn mix_gain_budget_cannot_clip() {
        // Worst case: every loop at max gain plus a one-shot, all
        // peaking in phase. Engine light+load crossfade is linear
        // with <= 1.15 compensation, so its peak sum is bounded by
        // ENGINE_GAIN * 1.15 * ENGINE_PEAK.
        let worst = ENGINE_GAIN * 1.15 * ENGINE_PEAK
            + TURBO_GAIN * TURBO_PEAK
            + SKID_GAIN * SKID_PEAK
            + WIND_GAIN * WIND_PEAK
            + BGM_MENU_GAIN.max(BGM_DRIVE_GAIN) * BGM_PEAK
            + ONESHOT_GAIN * ONESHOT_PEAK;
        assert!(worst <= 1.0, "worst-case mix peak {worst}");
        // BGM sits under the engine.
        assert!(BGM_DRIVE_GAIN * BGM_PEAK < ENGINE_GAIN * ENGINE_PEAK * 0.25);
    }

    #[test]
    fn engine_mix_responds_to_load_and_shift_cut() {
        let sedan = engine_profile(VehicleKind::SedanRwd);
        let (light_idle, load_idle, _) = engine_mix(&sedan, 750.0, 0.0, false);
        let (light_full, load_full, speed_full) = engine_mix(&sedan, 6_000.0, 1.0, false);
        assert!(light_idle > load_idle, "idle is light-layer dominated");
        assert!(load_full > light_full, "full throttle is load-layer dominated");
        assert!(load_full > load_idle * 3.0);
        assert!((speed_full - 6_000.0 / sedan.base_rpm).abs() < 1e-4);
        // Shift torque-cut audibly drops the load layer.
        let (_, load_cut, _) = engine_mix(&sedan, 6_000.0, 1.0, true);
        assert!(load_cut < load_full * 0.4);
        // Lift-off at high rpm raises the burble light layer.
        let (light_cruise, _, _) = engine_mix(&sedan, 4_500.0, 0.3, false);
        let (light_liftoff, _, _) = engine_mix(&sedan, 4_500.0, 0.0, false);
        assert!(light_liftoff > light_cruise);
    }

    #[test]
    fn skid_and_wind_mappings() {
        assert_eq!(skid_level(0.05, 0.03, 20.0), 0.0, "normal driving is silent");
        assert!(skid_level(0.4, 0.0, 20.0) > 0.8, "wheelspin skids");
        assert!(skid_level(0.0, 0.25, 20.0) > 0.8, "big slip angle skids");
        assert_eq!(skid_level(0.4, 0.25, 1.0), 0.0, "no skid at walking pace");
        assert_eq!(wind_level(0.0), 0.0);
        assert!(wind_level(60.0) < wind_level(120.0));
        assert!(wind_level(120.0) <= 1.0);
    }

    #[test]
    fn autoplay_gate_requires_gesture() {
        assert!(!should_unlock(false, false, false));
        assert!(should_unlock(true, false, false));
        assert!(should_unlock(false, true, false));
        assert!(should_unlock(false, false, true));
        // Fresh state starts locked with no players spawned.
        let state = AudioState::default();
        assert!(!state.unlocked);
        assert!(state.light_entity.is_none() && state.bgm_menu_entity.is_none());
    }
}
