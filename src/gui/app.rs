//! The eframe application: lays out the panels and publishes the parameter
//! snapshot to the audio thread each frame.
//!
//! Layout: a top title bar, then a split central area — the visualizations and
//! math panel fill the left column, while the playing keys and controls stack in
//! the right column.

use super::theme::Theme;
use super::view::ViewMode;
use super::{controls, keyboard, theme, view};
use crate::params::Params;
use eframe::egui;

/// Fraction of the central width given to the left (visualization) column.
const LEFT_FRACTION: f32 = 0.6;

/// The sound-vis GUI application.
pub struct SoundVisApp {
    /// Producer end of the parameter `triple_buffer`.
    params_tx: triple_buffer::Input<Params>,
    /// Held to keep the audio stream alive for the session.
    _stream: cpal::Stream,
    /// Current GUI-side control values (the slider state lives here).
    params: Params,
    theme: Theme,
    view_mode: ViewMode,
    /// Drone toggle: keeps the gate open with no key held.
    hold: bool,
    kb: keyboard::KeyboardState,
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
            view_mode: ViewMode::TwoD,
            hold: false,
            kb: keyboard::KeyboardState::default(),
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
        theme::apply(&ctx, self.theme);

        // Computer-keyboard play (also bumps the trigger on fresh presses).
        keyboard::process_key_events(&ctx, &mut self.params, &mut self.kb);

        let mut mouse_note = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("sound-vis");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(self.theme.toggle_label()).clicked() {
                        self.theme = self.theme.toggled();
                    }
                });
            });
            ui.separator();

            let height = ui.available_height();
            let left_width = ui.available_width() * LEFT_FRACTION;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.left_column(ui),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| mouse_note = self.right_column(ui),
                );
            });
        });

        keyboard::apply_play_state(
            &mut self.params,
            &self.kb,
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
