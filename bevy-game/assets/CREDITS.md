# Asset credits
- models/car_concept.glb — Khronos glTF-Sample-Assets "CarConcept" (derived from Unity Fan's public-domain/CC0 Sketchfab model).
- models/truck.glb — Khronos glTF-Sample-Assets "CesiumMilkTruck" (CC-BY 4.0, Cesium).
- textures/asphalt_01, asphalt_snow, snow_02 (1K diffuse/normal/roughness) — Poly Haven, CC0.
- environment_maps/sky_diffuse_rgb9e5.ktx2, environment_maps/sky_specular_rgb9e5.ktx2 — diffuse/specular cubemaps prefiltered from the Poly Haven HDRI "Kloofendal 48d Partly Cloudy (Pure Sky)" (https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky), CC0; original by Greg Zaal, sky edits by Jarod Guest. Derived from the 2K HDR file.
- ui/*.png (steering wheel, pedals, handbrake lever, gear paddles, HUD bar, corner buttons) — original artwork created for this project (hand-authored SVG rendered to transparent PNG); no external assets.
- textures/env/*.png (building facades + emissive lit-window maps, Korean road signs, lamp glow, rumble strip) — original procedural artwork generated for this project by bevy-game/tools/gen_env_textures.py (Pillow; Korean sign text set in Noto Sans CJK, SIL OFL 1.1, rendered into the sign textures); no external assets. Environment geometry (pines, streetlights, guardrails, buildings, mountains) is procedural merged meshes in bevy-game/src/environment.rs.

- `fonts/NotoSansKR-subset.ttf`: subset of Noto Sans CJK KR (SIL Open Font
  License 1.1), glyphs limited to the menu strings + ASCII.
- audio: no audio files; engine/SFX/BGM are original runtime synthesis
  (src/audio.rs), see assets/audio/LICENSE.md.
- textures/leather_diff.jpg, leather_nor_gl.jpg, leather_rough.jpg — derived from Poly Haven "Fabric Leather 01" (https://polyhaven.com/a/fabric_leather_01), CC0; 1K maps cropped (seam removed), diffuse desaturated/darkened, resized to 512px for the mobile budget. Used for cabin leather (dash, doors, seats, wheel rim).
- Interior model search (v0.3.3): no suitable license-clean detailed car-interior model was found — Kenney Car Kit / Quaternius cars are CC0 but low-poly exterior-only with no cabin; Sketchfab CC0 concept cars (Unity Fan) are 290k-480k triangles (over the mobile thermal budget) with concept exteriors. The sedan keeps the CC0 CarConcept GLB interior shell; other cabins remain procedural, now dressed with the CC0 leather PBR above.
