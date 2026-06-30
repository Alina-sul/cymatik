//! The eframe application: lays out the panels and publishes the parameter
//! snapshot to the audio thread each frame.
//!
//! Layout: a top title bar, then a split central area — the visualizations and
//! math panel fill the left column, while the playing keys and controls stack in
//! the right column.

use super::theme::Theme;
use super::view::ViewMode;
use super::{controls, keyboard, theme, view};
use crate::dsp::pitch::hz_to_midi;
use crate::params::Params;
use eframe::egui::{self, RichText};

/// Note names for the status readout.
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The sound-vis GUI application.
pub struct SoundVisApp {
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
    /// Drone toggle: keeps the gate open with no key held.
    hold: bool,
    keyboard_state: keyboard::KeyboardState,
    /// Piano note held by the pointer on the previous frame (for trigger edges).
    prev_mouse_note: Option<u8>,
}

impl SoundVisApp {
    /// Creates the app with the parameter producer and the live audio stream.
    pub fn new(params_tx: triple_buffer::Input<Params>, stream: cpal::Stream) -> Self {
        Self {
            params_tx,
            _stream: stream,
            params: Params::default(),
            theme: Theme::Dark,
            applied_theme: None,
            view_mode: ViewMode::TwoD,
            hold: false,
            keyboard_state: keyboard::KeyboardState::default(),
            prev_mouse_note: None,
        }
    }

    /// Left column: the view toggle, visualizations, and the math panel.
    fn left_column(&mut self, ui: &mut egui::Ui) {
        view::toggle(ui, &mut self.view_mode);
        ui.separator();
        view::views_and_math(ui, self.view_mode);
    }

    /// Right column: the playing keys then the controls. Returns the piano note
    /// held by the pointer this frame, if any.
    fn right_column(&mut self, ui: &mut egui::Ui) -> Option<u8> {
        ui.strong("keys");
        ui.monospace("lower  Z S X D C V G B H N J M");
        ui.monospace("upper  Q W E R T Y U");
        ui.add_space(6.0);
        let mouse_note = keyboard::piano(ui);
        ui.add_space(6.0);
        ui.separator();
        controls::ui(ui, &mut self.params, &mut self.hold);
        mouse_note
    }
}

impl eframe::App for SoundVisApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Owned context handle so we can read input / set visuals while drawing.
        let ctx = ui.ctx().clone();

        // Apply the theme only when it changes, not every frame.
        if self.applied_theme != Some(self.theme) {
            theme::apply(&ctx, self.theme);
            self.applied_theme = Some(self.theme);
        }

        // Computer-keyboard play (also bumps the trigger on fresh presses).
        keyboard::process_key_events(&ctx, &mut self.params, &mut self.keyboard_state);

        let mut mouse_note = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("sound-vis");
                ui.add_space(12.0);
                status_strip(ui, &self.params);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(self.theme.toggle_label()).clicked() {
                        self.theme = self.theme.toggled();
                    }
                });
            });
            ui.separator();

            // Right: keys + controls (resizable, with a draggable divider).
            egui::Panel::right("controls_panel")
                .resizable(true)
                .default_size(380.0)
                .show(ui, |ui| {
                    mouse_note = self.right_column(ui);
                });

            // Left: visualizations + math panel fill the remaining space.
            egui::CentralPanel::default().show(ui, |ui| {
                self.left_column(ui);
            });
        });

        keyboard::apply_play_state(
            &mut self.params,
            &self.keyboard_state,
            mouse_note,
            self.hold,
            &mut self.prev_mouse_note,
        );

        // Publish the latest snapshot for the audio thread.
        self.params_tx.write(self.params);

        // Keep frames flowing so held notes / pointer state stay live.
        ctx.request_repaint();
    }
}

/// Draws the live status readout: nearest note name + octave, frequency, and
/// gate state.
fn status_strip(ui: &mut egui::Ui, params: &Params) {
    let hz = params.voice.freq_hz;
    let midi = hz_to_midi(hz).round() as i32;
    let note = NOTE_NAMES[midi.rem_euclid(12) as usize];
    let octave = midi.div_euclid(12) - 1;
    ui.monospace(format!("{note}{octave:<2} {hz:>5.0} Hz"));

    let (dot, color) = if params.gate {
        ("●", ui.visuals().hyperlink_color)
    } else {
        ("○", ui.visuals().weak_text_color())
    };
    ui.label(RichText::new(dot).monospace().color(color))
        .on_hover_text(if params.gate { "sounding" } else { "idle" });
}
