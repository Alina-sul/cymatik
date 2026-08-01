# render3d — the 3D stage viewport

Raw wgpu/WGSL rendering inside the egui pass, for the Phase B **stage**: the 3D
box where placed shapes will compose sound (Y = pitch, X = loop time, Z =
timbre). Phase B0 renders the empty, orbitable stage; shapes and sound follow
in B1/B2.

No math or engine crate — the camera and geometry are hand-written on purpose,
in the same spirit as the hand-written DSP.

## Pieces

- **`camera.rs`** — minimal `Vec3`/`Mat4` (column-major, wgpu `[0, 1]` clip
  depth) and `OrbitCamera` (yaw/pitch/distance around the stage center; drag to
  orbit, scroll to zoom). Pure math, unit-tested in `tests/render3d.rs`.
- **`mesh.rs`** — the stage's line-list vertices: 12 wireframe box edges plus a
  dim floor grid. Each vertex carries a `shade` that scales the tint's alpha.
- **`shaders/stage.wgsl`** — transforms vertices by the view-projection uniform
  and tints them with the theme accent.
- **`mod.rs`** — the glue: `init` builds the GPU resources once (pipeline,
  vertex + uniform buffers) and parks them in egui-wgpu's `callback_resources`;
  `viewport` is the egui widget (input handling + a `CallbackTrait` paint
  callback that writes one small uniform per frame). Falls back to a placeholder
  when the wgpu renderer is unavailable.

## How it fits

`gui::run` sets `eframe::Renderer::Wgpu` and calls `init`; `visuals` routes the
`3D` / `both` view modes here. Everything happens GUI-side — the audio thread
never touches geometry (the stage→sound path arrives in Phase B2 as a
rasterized grid over the params `triple_buffer`).
