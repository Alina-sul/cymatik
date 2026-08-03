# render3d — the 3D stage viewport

Raw wgpu/WGSL rendering inside the egui pass, for the Phase B **stage**: the 3D
box where placed shapes compose sound (Y = pitch, X = loop time, Z = timbre).
Phase B0 built the empty, orbitable stage; B1 added placeable bars; B2 makes
them sound — the scene rasterizes into a time × pitch grid played by
`dsp::stage::StageBank` while the playhead plane sweeps the box.

No math or engine crate — the camera and geometry are hand-written on purpose,
in the same spirit as the hand-written DSP.

## Pieces

- **`camera.rs`** — minimal `Vec3`/`Mat4` (column-major, wgpu `[0, 1]` clip
  depth), `OrbitCamera` (yaw/pitch/distance around the stage center; drag to
  orbit, scroll to zoom), and `Ray` picking (`pick_ray` from viewport NDC,
  slab-method box hits, axis-plane crossings for dragging). Pure math,
  unit-tested in `tests/render3d.rs`.
- **`scene.rs`** — the placed shapes: `Shape` (axis-aligned box + `level` +
  `muted` + `waveform`, clamped to the stage), `Scene` (add / add-note / duplicate
  / delete / clear / select, `MAX_SHAPES` cap, nearest-hit picking), and
  `rasterize` — the shapes → `StageGrid` mapping (X → time columns, Y → semitone
  bins, Z → per-cell timbre, waveform → per-cell character, level → amplitude,
  muted → skipped) published each frame. `add_note_bar` places a played MIDI note.
- **`mesh.rs`** — line-list vertices, all carrying full per-vertex RGBA and
  rebuilt each frame: the stage frame + dim floor grid in the theme accent,
  `push_box_lines` for every shape in its pitch's map color at full
  brightness, and `push_selection_mesh` — a soft interior lattice marking the
  selected shape (instead of dimming the others).
- **`shaders/stage.wgsl`** — transforms vertices by the view-projection
  uniform and passes their colors through.
- **`mod.rs`** — the glue: `init` builds the GPU resources once (pipeline,
  vertex + uniform buffers) and parks them in egui-wgpu's `callback_resources`;
  `viewport` is the egui widget — the toolbar (add / resize / delete), input
  routing (click selects; drag on a shape moves it in the time×pitch plane, or
  the floor plane with ⇧; drag on empty space orbits), and a `CallbackTrait`
  paint callback that writes the uniform + shape lines per frame. Falls back to
  a placeholder when the wgpu renderer is unavailable.

## How it fits

`gui::run` sets `eframe::Renderer::Wgpu` and calls `init`; `visuals` routes the
`3D` / `both` view modes here. The audio thread never touches geometry: each
GUI frame rasterizes the scene into a `StageGrid` and publishes it over its own
`triple_buffer`; `dsp::stage::StageBank` (in the audio callback) scans the
column under its loop playhead and sums one oscillator per active semitone bin,
morphing sine ↔ the drawn wavetable by each cell's timbre. The playhead
position flows back audio→GUI (another `triple_buffer`) and is drawn as the
sweeping plane; the toolbar's `loop`/`level` map to `params.stage`.
