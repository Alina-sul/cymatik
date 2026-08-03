//! Keyboard play: computer keys and an on-screen piano, mapped to notes.
//!
//! Monophonic, last-press-wins. Computer-key down/up give a real gate (hold =
//! sustain, release = release stage). The GUI bumps [`Params::trigger`] on each
//! new note-on so the audio thread retriggers the envelope.

use crate::dsp::pitch::midi_to_hz;
use crate::params::Params;
use eframe::egui::{self, Key};

/// Currently held computer-keyboard notes (a stack; the top one sounds).
#[derive(Default)]
pub struct KeyboardState {
    held: Vec<u8>,
}

impl KeyboardState {
    fn press(&mut self, note: u8) {
        if !self.held.contains(&note) {
            self.held.push(note);
        }
    }

    fn release(&mut self, note: u8) {
        self.held.retain(|&n| n != note);
    }

    fn top(&self) -> Option<u8> {
        self.held.last().copied()
    }
}

/// Maps a computer key to a MIDI note: lower octave chromatic on the `z` row,
/// upper octave (white keys) on the `q` row.
fn key_to_midi(key: Key) -> Option<u8> {
    let note = match key {
        // Lower octave (C4..B4), chromatic.
        Key::Z => 60,
        Key::S => 61,
        Key::X => 62,
        Key::D => 63,
        Key::C => 64,
        Key::V => 65,
        Key::G => 66,
        Key::B => 67,
        Key::H => 68,
        Key::N => 69,
        Key::J => 70,
        Key::M => 71,
        // Upper octave (C5..B5), white keys.
        Key::Q => 72,
        Key::W => 74,
        Key::E => 76,
        Key::R => 77,
        Key::T => 79,
        Key::Y => 81,
        Key::U => 83,
        _ => return None,
    };
    Some(note)
}

/// Processes this frame's key-press/release events, updating the held-note
/// stack and bumping the trigger on each fresh press. Returns the MIDI notes
/// freshly pressed this frame (note-ons), so callers can act on them (e.g.
/// place a shape in stage-record mode).
pub fn process_key_events(
    ctx: &egui::Context,
    params: &mut Params,
    kb: &mut KeyboardState,
) -> Vec<u8> {
    let mut note_ons = Vec::new();
    ctx.input(|input| {
        for event in &input.events {
            if let egui::Event::Key {
                key,
                pressed,
                repeat,
                ..
            } = event
            {
                if *repeat {
                    continue;
                }
                if let Some(note) = key_to_midi(*key) {
                    if *pressed {
                        kb.press(note);
                        params.trigger += 1;
                        note_ons.push(note);
                    } else {
                        kb.release(note);
                    }
                }
            }
        }
    });
    note_ons
}

/// Resolves the final play state from the computer keyboard, the on-screen
/// piano, and the drone `hold` toggle, writing pitch/gate into `params`.
///
/// `mouse_note` is the piano key under a pressed pointer this frame;
/// `prev_mouse_note` carries the previous frame's value so a fresh mouse press
/// can bump the trigger.
pub fn apply_play_state(
    params: &mut Params,
    kb: &KeyboardState,
    mouse_note: Option<u8>,
    hold: bool,
    prev_mouse_note: &mut Option<u8>,
) {
    // A newly pressed piano key counts as a note-on.
    if mouse_note != *prev_mouse_note {
        if mouse_note.is_some() {
            params.trigger += 1;
        }
        *prev_mouse_note = mouse_note;
    }

    // Mouse takes priority over the computer keyboard; either opens the gate.
    match mouse_note.or_else(|| kb.top()) {
        Some(note) => {
            params.voice.freq_hz = midi_to_hz(note);
            params.gate = true;
        }
        None => params.gate = hold,
    }
}

/// Draws a one-octave clickable piano and returns the note currently held by a
/// pressed pointer, if any.
pub fn piano(ui: &mut egui::Ui) -> Option<u8> {
    const WHITE_KEYS: [(u8, &str); 8] = [
        (60, "C"),
        (62, "D"),
        (64, "E"),
        (65, "F"),
        (67, "G"),
        (69, "A"),
        (71, "B"),
        (72, "C"),
    ];

    let mut held = None;
    ui.horizontal(|ui| {
        for (note, label) in WHITE_KEYS {
            let response = ui.add_sized([44.0, 130.0], egui::Button::new(label));
            if response.is_pointer_button_down_on() {
                held = Some(note);
            }
        }
    });
    held
}
