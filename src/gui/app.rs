//! The eframe application: lays out the panels and publishes the parameter
//! snapshot to the audio thread each frame.

use super::keyboard::KeyboardState;
use super::theme::Theme;
use super::{controls, keyboard, theme};
use crate::params::Params;
use eframe::egui;
use triple_buffer::Input;

/// The sound-vis GUI application.
pub struct SoundVisApp {
    /// Producer end of the parameter `triple_buffer`.
    params_tx: Input<Params>,
    /// Held to keep the audio stream alive for the session.
    _stream: cpal::Stream,
    /// Current GUI-side control values (the slider state lives here).
    params: Params,
    theme: Theme,
    /// Drone toggle: keeps the gate open with no key held.
    hold: bool,
    kb: KeyboardState,
    /// Piano note held by the pointer on the previous frame (for trigger edges).
    prev_mouse_note: Option<u8>,
}

impl SoundVisApp {
    /// Creates the app with the parameter producer and the live audio stream.
    pub fn new(params_tx: Input<Params>, stream: cpal::Stream) -> Self {
        Self {
            params_tx,
            _stream: stream,
            params: Params::default(),
            theme: Theme::Dark,
            hold: false,
            kb: KeyboardState::default(),
            prev_mouse_note: None,
        }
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

            ui.columns(2, |cols| {
                controls::ui(&mut cols[0], &mut self.params, &mut self.hold);

                let right = &mut cols[1];
                right.label("Play with the keyboard:");
                right.monospace("lower  Z S X D C V G B H N J M");
                right.monospace("upper  Q W E R T Y U");
                right.add_space(12.0);
                mouse_note = keyboard::piano(right);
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
