# Audio licence / source

All audio in GRIP ZERO is **original synthesis generated at runtime**
by `bevy-game/src/audio.rs`. There are no audio files in this
repository, nothing was sampled, downloaded, or AI-generated from
third-party material, and no external licence applies.

## What is synthesized

- **Engine / exhaust** (per vehicle): two looping PCM layers
  (light-load and full-load) rendered from a harmonic profile
  (crank orders, half-orders, diesel knock pulse, intake/exhaust
  noise, lift-off burble). Playback pitch follows the physics RPM
  (four-stroke firing frequency = rpm/60 × cylinders/2) and the
  layers crossfade with throttle/load. Profiles:
  - Sedan 3.0 NA V6 — idle 750, redline 6500, bright/smooth, no turbo.
  - SUV — idle 800, redline 6200, deeper/muted, faint turbo whistle.
  - Bus diesel — idle 600, redline 2200, low rumble + knock, faint turbo.
  - Trailer truck diesel — idle 600, redline 2100, heaviest sub/knock
    plus a load/rpm-driven turbo whistle layer.
  - Delivery van (not in the current lineup) — idle 800, redline 4800.
- **SFX**: tyre skid (wheel slip), wind (road speed), rail/crash
  impact, countdown beeps, UI click, shift exhaust pop, result
  jingle — all generated PCM.
- **BGM**: two original 8-second loops composed for this project
  (Am–F–C–G pad/bass/arpeggio; menu and driving arrangements),
  rendered from sine partials in `render_bgm_loop`. Original
  composition, no samples.

## Playback notes

- Bevy audio (`bevy_audio` feature, rodio/cpal backend) plays the
  generated buffers; no decoder features (ogg/mp3/wav) are enabled.
- Web: no audio player is created before the first user interaction
  (key/click/touch), satisfying browser autoplay policies.
- Android/iOS: same rodio/cpal path via the NativeActivity /
  Xcode builds; no extra audio permission is required.
- `O` toggles mute. Pause and window-focus loss pause the loops.
