# render3d — the 3D stage viewport

Raw wgpu/WGSL rendering inside the egui pass, for the Phase B **stage**: the 3D
box where placed shapes compose sound (Y = pitch, X = loop time, Z = timbre).
Phase B0 built the empty, orbitable stage; Phase B1 adds placeable bars; the
scene→sound rasterization follows in B2.

No math or engine crate — the camera and geometry are hand-written on purpose,
in the same spirit as the hand-written DSP.

## Pieces

- **`camera.rs`** — minimal `Vec3`/`Mat4` (column-major, wgpu `[0, 1]` clip
  depth), `OrbitCamera` (yaw/pitch/distance around the stage center; drag to
  orbit, scroll to zoom), and `Ray` picking (`pick_ray` from viewport NDC,
  slab-method box hits, axis-plane crossings for dragging). Pure math,
  unit-tested in `tests/render3d.rs`.
- **`scene.rs`** — the placed shapes: `Shape` (axis-aligned box, clamped to the
  stage), `Scene` (add/select/delete, `MAX_SHAPES` cap matching the planned B2
  voice bank, nearest-hit picking).
- **`mesh.rs`** — line-list vertices: the stage's 12 wireframe edges + dim
  floor grid (static), and `push_box_lines` reused for each shape (rebuilt per
  frame). Each vertex carries a `shade` that scales the tint's alpha; the
  selected shape is brightest.
- **`shaders/stage.wgsl`** — transforms vertices by the view-projection uniform
  and tints them with the theme accent.
- **`mod.rs`** — the glue: `init` builds the GPU resources once (pipeline,
  vertex + uniform buffers) and parks them in egui-wgpu's `callback_resources`;
  `viewport` is the egui widget — the toolbar (add / resize / delete), input
  routing (click selects; drag on a shape moves it in the time×pitch plane, or
  the floor plane with ⇧; drag on empty space orbits), and a `CallbackTrait`
  paint callback that writes the uniform + shape lines per frame. Falls back to
  a placeholder when the wgpu renderer is unavailable.

## How it fits

`gui::run` sets `eframe::Renderer::Wgpu` and calls `init`; `visuals` routes the
`3D` / `both` view modes here. Everything happens GUI-side — the audio thread
never touches geometry (the stage→sound path arrives in Phase B2 as a
rasterized grid over the params `triple_buffer`).
