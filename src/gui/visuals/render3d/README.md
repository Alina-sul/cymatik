# render3d — the 3D stage viewport

Raw wgpu/WGSL rendering inside the egui pass, for the **stage**: the 3D box
where placed shapes compose sound (Y = pitch, X = loop time, Z = richness).
Since Phase E each shape *is* a full synth voice; since Phase F each is a
**primitive** — sphere, box, or pyramid — whose solid is its base timbre and
whose surface is displaced by its own sound; since Phase H that surface is a
**lit solid shell** (depth-tested, hand-written lambert) with the wire mesh
drawn faintly on top as ripple detail. The full visual↔sound rules live in
`docs/visual-sound-mapping.md` (the source of truth — edit there first).

No math or engine crate — the camera and geometry are hand-written on purpose,
in the same spirit as the hand-written DSP.

## Pieces

- **`camera.rs`** — minimal `Vec3`/`Mat4` (column-major, wgpu `[0, 1]` clip
  depth), `OrbitCamera` (yaw/pitch/distance around the stage center; drag to
  orbit, scroll to zoom), and `Ray` picking (`pick_ray` from viewport NDC,
  slab-method box hits, axis-plane crossings for dragging,
  `closest_axis_param` for the resize handles). Pure math, unit-tested in
  `tests/render3d.rs`.
- **`scene.rs`** — the placed shapes: `Shape` (an AABB carrying a `Primitive`,
  a `SculptField` (the ⌘-drag hand sculpt), `roughness`, `muted`, and a full
  `VoiceParams` whose wavetable is regenerated from the form by
  `refresh_wave`), `Scene` (add / duplicate / delete / clear / select,
  `MAX_SHAPES` cap, nearest-hit picking), and `write_snapshot` — the scene →
  `StageSnapshot` mapping (height → pitch, X-span → the note's time-span,
  muted → absent) published each frame for the audio thread's `StageVoices`.
- **`mesh.rs`** — the per-frame geometry, all carrying full per-vertex RGBA:
  a **line list** (the stage frame + dim floor grid in the theme accent, each
  shape's wire shell via `push_primitive_shell` — faint ripple detail over
  the solid, or the whole drawing when muted, plus the playhead) and a
  **solid triangle list** (`push_primitive_solid` — the same displaced
  surface as a lit quad grid whose per-vertex normals come from grid
  neighbors, plus `push_handle_octahedron`, the resize handles). Both
  surfaces are displaced along their normals by the hand sculpt plus the
  sound ripples (`ripple_bases` + `ShellFrame::ripple_at`: harmonic `k` = `k`
  humps along the length × `cos(k·θ)` lobes around the cross-section, tapered
  so poles/apexes stay pinned; × the envelope hull at literal loop time,
  sharpened by drive, breathing with the amp LFO). The unit-space budget
  `q·BASE_SHARE + n̂·(SCULPT_SHARE·s(u,t) + RIPPLE_SHARE·d(u))` (shares sum
  ≤ 1) keeps both provably inside the shape's AABB; the solid sits at
  `SOLID_INSET` of the offset so the wires ride just above it without
  z-fighting. Shells are charted by (u = length, t = cross-section perimeter
  fraction) — the same chart `nearest_surface_anchor` searches to find where
  a sculpt stroke grabbed the surface. The selected shape's AABB outline
  (`push_box_lines`, the resize bounds) shows while ⌥ is held or a handle is
  dragged.
- **`shaders/stage.wgsl`** — two entry-point pairs over one uniform: the line
  pass-through, and the solid pair whose fragment applies a fixed-key-light
  lambert (presentational only — the sound lives in the displacement).
- **`mod.rs`** — the glue: `init` builds the GPU resources once (a line and a
  solid pipeline — both declaring the depth state the pass's attachment
  requires (`DEPTH_FORMAT`, synced with `NativeOptions::depth_buffer` in
  `gui::run`; solids write depth, lines only test) — vertex + uniform
  buffers) and parks them in egui-wgpu's `callback_resources`; `viewport` is
  the egui widget — the toolbar (primitive palette / clear / sketch / loop /
  level, plus per-shape mute / duplicate / delete), input routing (click
  selects — the selection brightens and grows six per-axis resize handles;
  dragging a handle stretches its axis via `Ray::closest_axis_param`, X
  carrying the envelope coupling and Z the partial count through
  `Shape::resize_axis`; drag on a shape moves it in the time×pitch plane, or
  the floor plane with ⇧; ⌥-drag resizes; ⌘-drag sculpts — a grab-and-pull
  brush whose pull/push sign follows the surface normal's on-screen
  direction; drag on empty space orbits), and a `CallbackTrait` paint
  callback that writes the uniform + both vertex lists per frame (solids
  first, then lines). Falls back to a placeholder when the wgpu renderer is
  unavailable. Known v1 limits: the sculpt chart skips the box/pyramid end
  caps, it smears near the pyramid's apex (all t converge there), and the
  unculled open shells can shade oddly where a sculpt folds the surface.

## How it fits

`gui::run` sets `eframe::Renderer::Wgpu` and calls `init`; `visuals` routes the
`3D` / `both` view modes here. The audio thread never touches geometry: each
GUI frame writes the scene into a `StageSnapshot` (one voice slot per shape)
over its own `triple_buffer`; `dsp::stage::StageVoices` (in the audio callback)
runs one `Voice` per slot, firing note-on/off as the loop playhead crosses each
shape's X-span. The playhead position flows back audio→GUI (another
`triple_buffer`) and is drawn as the sweeping plane; the toolbar's
`loop`/`level` map to `params.stage`.
