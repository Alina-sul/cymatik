//! Draw-to-sound canvas (Phase A): the user sketches one cycle of a waveform and
//! the drawn curve becomes the oscillator's wavetable. Dragging left → right sets
//! the amplitude at each horizontal position; gaps left by a fast stroke are
//! filled with a straight segment so the curve stays continuous.

use crate::dsp::config;
use crate::dsp::osc::Waveform;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// Cross-frame state for the draw canvas: the table index + amplitude last
/// touched during the current stroke, so gaps between pointer samples get
/// filled. `None` between strokes.
#[derive(Default)]
pub struct DrawState {
    last: Option<(usize, f32)>,
}

/// Draws the editable waveform canvas filling the available area. Dragging edits
/// `table` in place and switches `waveform` to [`Waveform::Wavetable`] so the
/// sketch is heard immediately.
pub fn canvas(
    ui: &mut egui::Ui,
    table: &mut [f32; config::WAVETABLE_LEN],
    waveform: &mut Waveform,
    state: &mut DrawState,
    accent: Color32,
) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height()),
        Sense::drag(),
    );
    let painter = ui.painter_at(rect);

    // Backing panel + center baseline.
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let grid = ui.visuals().weak_text_color().gamma_multiply(0.4);
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, grid));

    // Edit on drag: map the pointer to a table sample and fill any gap from the
    // previous frame's sample so quick strokes leave no holes.
    if let Some(pos) = response.interact_pointer_pos() {
        let (idx, amp) = pointer_to_sample(pos, rect);
        match state.last {
            Some((prev_idx, prev_amp)) if prev_idx != idx => {
                write_segment(table, (prev_idx, prev_amp), (idx, amp));
            }
            _ => table[idx] = amp,
        }
        state.last = Some((idx, amp));
        *waveform = Waveform::Wavetable;
    }
    if response.drag_stopped() {
        state.last = None;
    }

    super::centered_polyline(&painter, rect, table, Stroke::new(1.5, accent));

    let hint = ui.visuals().weak_text_color();
    painter.text(
        rect.left_top() + Vec2::new(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        "drag to sculpt one cycle",
        egui::FontId::proportional(12.0),
        hint,
    );
}

/// Maps a pointer position within `rect` to a `(table index, amplitude)` pair:
/// x spans the one-cycle table, y spans amplitude with the top = +1, bottom = −1.
fn pointer_to_sample(pos: Pos2, rect: Rect) -> (usize, f32) {
    let fx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    let idx = ((fx * config::WAVETABLE_LEN as f32) as usize).min(config::WAVETABLE_LEN - 1);
    let fy = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
    let amp = (1.0 - 2.0 * fy).clamp(-1.0, 1.0);
    (idx, amp)
}

/// Writes a straight line of samples between the two `(index, amplitude)` points
/// into `table`, so a fast stroke leaves no gap. Callers pass distinct indices.
fn write_segment(table: &mut [f32; config::WAVETABLE_LEN], from: (usize, f32), to: (usize, f32)) {
    // Order by index so the loop runs low → high regardless of stroke direction.
    let (lo, hi) = if from.0 <= to.0 {
        (from, to)
    } else {
        (to, from)
    };
    let span = (hi.0 - lo.0) as f32;
    for (offset, s) in table[lo.0..=hi.0].iter_mut().enumerate() {
        let t = offset as f32 / span;
        *s = lo.1 + (hi.1 - lo.1) * t;
    }
}
