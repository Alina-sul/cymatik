//! The eframe application: lays out the panels, runs the per-frame analysis,
//! and publishes the parameter snapshot to the audio thread.
//!
//! Layout: a top title bar, then a split central area — the visualizations and
//! math panel fill the left column, while the playing keys and controls stack in
//! the right column.

use super::controls::{self, keyboard};
use super::style::{self, Theme};
use super::visuals::colormap::ColorMapEditor;
use super::visuals::draw::DrawState;
use super::visuals::math_panel::MathPanelState;
use super::visuals::render3d::StageView;
use super::visuals::scope::ScopeMode;
use super::visuals::{self, ViewData, ViewMode};
use crate::colormap::ColorMap;
use crate::dsp::config;
use crate::dsp::pitch::note_name;
use crate::dsp::stage::StageGrid;
use crate::looper::LooperState;
use crate::measure::{Analyzer, Features};
use crate::params::Params;
use crate::scope_buffer::ScopeBuffer;
use eframe::egui::{self, Color32, RichText};

/// The cymatik GUI application.
pub struct CymatikApp {
    /// Producer end of the parameter `triple_buffer`.
    params_tx: triple_buffer::Input<Params>,
    /// Held to keep the audio stream alive for the session.
    _stream: cpal::Stream,
    /// Current GUI-side control values (the slider state lives here).
    params: Params,
    theme: Theme,
    /// The theme last applied to the egui context; `None` forces a first apply.
    applied_theme: Option<Theme>,
    view_mode: ViewMode,
    scope_mode: ScopeMode,
    /// Per-stroke state for the draw-to-sound canvas.
    draw_state: DrawState,
    /// Orbit camera + availability for the 3D stage viewport.
    stage: StageView,
    math: MathPanelState,
    /// Drone toggle: keeps the gate open with no key held.
    hold: bool,
    keyboard_state: keyboard::KeyboardState,
    /// Piano note held by the pointer on the previous frame (for trigger edges).
    prev_mouse_note: Option<u8>,

    // --- Analysis (Phase 3) ---
    /// Rolling window of recent output samples from the audio thread.
    scope_buf: ScopeBuffer,
    analyzer: Analyzer,
    sample_rate: f32,
    /// Latest feature vector, recomputed each frame.
    features: Features,
    /// Reused per-frame windows (oscilloscope samples / FFT input).
    scope_window: Vec<f32>,
    analysis_window: Vec<f32>,

    // --- Looper (Phase 5) ---
    looper_state_rx: triple_buffer::Output<LooperState>,
    /// Latest looper display state, read each frame.
    looper_state: LooperState,

    // --- Stage sound (Phase B2) ---
    /// Producer end of the rasterized-scene grid `triple_buffer`.
    stage_grid_tx: triple_buffer::Input<StageGrid>,
    /// Consumer end of the audio-thread playhead position.
    stage_playhead_rx: triple_buffer::Output<f32>,

    // --- Color map (Phase 6) ---
    colormap: ColorMap,
    cmap_editor: ColorMapEditor,
    /// Whether the color editor window is open (toggled from the top bar).
    show_colors: bool,
    /// Whether the right-hand controls column is hidden so the visuals fill
    /// the window — "manage the sound by visuals only".
    controls_collapsed: bool,
    /// Stage-record mode (Phase D): while on, playing a note also places its
    /// shape on the stage at the current playhead. Off = audition only.
    record: bool,
}

impl CymatikApp {
    /// Creates the app with the parameter producer, the live audio stream, the
    /// audio→GUI sample buffer, and the device sample rate.
    pub fn new(
        params_tx: triple_buffer::Input<Params>,
        stage_grid_tx: triple_buffer::Input<StageGrid>,
        stream: cpal::Stream,
        scope_buf: ScopeBuffer,
        sample_rate: f32,
        looper_state_rx: triple_buffer::Output<LooperState>,
        stage_playhead_rx: triple_buffer::Output<f32>,
    ) -> Self {
        Self {
            params_tx,
            _stream: stream,
            params: Params::default(),
            theme: Theme::Dark,
            applied_theme: None,
            // The stage is the instrument (the shapes→sound pivot): open on it.
            view_mode: ViewMode::ThreeD,
            scope_mode: ScopeMode::Wave,
            draw_state: DrawState::default(),
            stage: StageView::default(),
            math: MathPanelState::default(),
            hold: false,
            keyboard_state: keyboard::KeyboardState::default(),
            prev_mouse_note: None,
            scope_buf,
            analyzer: Analyzer::default(),
            sample_rate,
            features: Features::default(),
            scope_window: Vec::with_capacity(config::SCOPE_LEN),
            analysis_window: Vec::with_capacity(config::FFT_SIZE),
            looper_state_rx,
            looper_state: LooperState::default(),
            stage_grid_tx,
            stage_playhead_rx,
            colormap: ColorMap::default(),
            cmap_editor: ColorMapEditor::default(),
            show_colors: false,
            controls_collapsed: false,
            record: false,
        }
    }

    /// Marks the 3D stage's GPU resources as ready (wgpu renderer active).
    pub fn set_stage_available(&mut self, on: bool) {
        self.stage.set_available(on);
    }

    /// Drains the audio→GUI ring, recomputes the feature vector + windows, and
    /// refreshes the looper display state.
    fn analyze(&mut self) {
        self.scope_buf.pump();
        self.scope_buf
            .recent(config::SCOPE_LEN, &mut self.scope_window);
        self.scope_buf
            .recent(config::FFT_SIZE, &mut self.analysis_window);
        self.features = self
            .analyzer
            .analyze(&self.analysis_window, self.sample_rate);
        self.looper_state = *self.looper_state_rx.read();

        // Stage: rasterize the scene straight into the grid buffer (no copy)
        // and pull the audio thread's playhead for the viewport sweep line.
        self.stage
            .scene
            .rasterize(self.stage_grid_tx.input_buffer_mut());
        self.stage_grid_tx.publish();
        self.stage.playhead = *self.stage_playhead_rx.read();
    }

    /// Left column: the view toggle, scope/spectrum, and math panel.
    fn draw_left(&mut self, ui: &mut egui::Ui, accent: Color32) {
        visuals::toggle(ui, &mut self.view_mode);
        ui.separator();
        let data = ViewData {
            waveform: &self.scope_window,
            spectrum: self.analyzer.spectrum(),
            features: &self.features,
            sample_rate: self.sample_rate,
            colormap: &self.colormap,
        };
        visuals::views_and_math(
            ui,
            self.view_mode,
            &mut self.scope_mode,
            &mut self.math,
            &data,
            &mut self.params.voice.wavetable,
            &mut self.params.voice.waveform,
            &mut self.draw_state,
            &mut self.stage,
            &mut self.params.stage,
            accent,
        );
    }

    /// Right column: the looper, the playing keys, then the sound controls.
    /// Returns the piano note held by the pointer this frame, if any.
    fn draw_right(&mut self, ui: &mut egui::Ui) -> Option<u8> {
        controls::right_column(
            ui,
            &mut self.params,
            &mut self.hold,
            &self.looper_state,
            self.sample_rate,
        )
    }
}

impl eframe::App for CymatikApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Apply the theme only when it changes, not every frame.
        if self.applied_theme != Some(self.theme) {
            style::apply(&ctx, self.theme);
            self.applied_theme = Some(self.theme);
        }

        // Pull the latest audio samples and recompute the feature vector.
        self.analyze();

        // Computer-keyboard play (also bumps the trigger on fresh presses).
        // In record mode the returned note-ons place shapes on the stage.
        let mut note_ons =
            keyboard::process_key_events(&ctx, &mut self.params, &mut self.keyboard_state);

        let mut mouse_note = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("cymatik");
                ui.add_space(12.0);
                status_strip(ui, &self.params);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(self.theme.toggle_label()).clicked() {
                        self.theme = self.theme.toggled();
                    }
                    if ui
                        .selectable_label(self.show_colors, "🎨 colors")
                        .on_hover_text("Show / hide the color-map editor")
                        .clicked()
                    {
                        self.show_colors = !self.show_colors;
                    }
                    // Collapse the controls so the visuals fill the window.
                    let (label, hint) = if self.controls_collapsed {
                        ("⯈ controls", "Show the controls column")
                    } else {
                        ("⯇ controls", "Hide the controls — visuals only")
                    };
                    if ui
                        .selectable_label(self.controls_collapsed, label)
                        .on_hover_text(hint)
                        .clicked()
                    {
                        self.controls_collapsed = !self.controls_collapsed;
                    }
                    // Stage-record: play a note → place its shape on the stage.
                    if ui
                        .selectable_label(self.record, "⏺ record")
                        .on_hover_text("Play notes to place shapes on the stage")
                        .clicked()
                    {
                        self.record = !self.record;
                    }
                });
            });
            ui.separator();

            // Right: keys + controls (resizable, with a draggable divider).
            // Hidden when collapsed so the visuals fill the whole window.
            if !self.controls_collapsed {
                egui::Panel::right("controls_panel")
                    .resizable(true)
                    .default_size(380.0)
                    .show(ui, |ui| {
                        mouse_note = self.draw_right(ui);
                    });
            }

            // Left: visualizations + math panel fill the remaining space.
            egui::CentralPanel::default().show(ui, |ui| {
                let accent = ui.visuals().hyperlink_color;
                self.draw_left(ui, accent);
            });
        });

        // Floating color-map editor, shown when toggled from the top bar. The
        // window's own close button keeps `show_colors` in sync.
        let mut open = self.show_colors;
        egui::Window::new("🎨 Colors")
            .open(&mut open)
            .resizable(false)
            .show(&ctx, |ui| {
                self.cmap_editor.ui(ui, &mut self.colormap);
            });
        self.show_colors = open;

        // A freshly pressed piano key is a note-on too (checked before
        // `apply_play_state` consumes `prev_mouse_note`).
        if let Some(note) = mouse_note
            && mouse_note != self.prev_mouse_note
        {
            note_ons.push(note);
        }
        // Record mode: each note-on drops its shape at the live playhead,
        // carrying the current oscillator waveform.
        if self.record {
            let waveform = self.params.voice.waveform;
            for note in note_ons {
                self.stage
                    .scene
                    .add_note_bar(note, self.stage.playhead, waveform);
            }
        }

        keyboard::apply_play_state(
            &mut self.params,
            &self.keyboard_state,
            mouse_note,
            self.hold,
            &mut self.prev_mouse_note,
        );

        // Publish the latest snapshot for the audio thread.
        self.params_tx.write(self.params);

        // Keep frames flowing so the scope animates and held notes stay live.
        ctx.request_repaint();
    }
}

/// Draws the live status readout: nearest note name + octave, frequency, and
/// gate state.
fn status_strip(ui: &mut egui::Ui, params: &Params) {
    let hz = params.voice.freq_hz;
    let (note, octave) = note_name(hz);
    ui.monospace(format!("{note}{octave:<2} {hz:>5.0} Hz"));

    let (dot, color) = if params.gate {
        ("●", ui.visuals().hyperlink_color)
    } else {
        ("○", ui.visuals().weak_text_color())
    };
    ui.label(RichText::new(dot).monospace().color(color))
        .on_hover_text(if params.gate { "sounding" } else { "idle" });
}
