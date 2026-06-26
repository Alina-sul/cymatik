//! Terminal keyboard input: a virtual piano plus live controls.
//!
//! Phase 1 has no GUI yet, so notes and parameters are driven from the computer
//! keyboard via `crossterm` in raw mode. Each note key triggers a note; the
//! audio thread plays a fixed musical gate per trigger so the full ADSR shape is
//! heard. This module becomes `gui/keyboard.rs` once the egui shell lands in
//! Phase 2 (which also brings real note-hold via key up/down events).

use crate::dsp::config;
use crate::dsp::config::ENV_PRESETS;
use crate::dsp::filter::FilterType;
use crate::dsp::osc::Waveform;
use crate::dsp::pitch::midi_to_hz;
use crate::params::SharedParams;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::io::Write;
use std::sync::Arc;

/// Maps a keyboard character to a MIDI note number, laying out a chromatic
/// "virtual piano" along the bottom letter row (C4 up to E5).
fn key_to_midi(c: char) -> Option<u8> {
    let note = match c {
        'z' => 60, // C4
        's' => 61, // C#4
        'x' => 62, // D4
        'd' => 63, // D#4
        'c' => 64, // E4
        'v' => 65, // F4
        'g' => 66, // F#4
        'b' => 67, // G4
        'h' => 68, // G#4
        'n' => 69, // A4
        'j' => 70, // A#4
        'm' => 71, // B4
        ',' => 72, // C5
        'l' => 73, // C#5
        '.' => 74, // D5
        ';' => 75, // D#5
        '/' => 76, // E5
        _ => return None,
    };
    Some(note)
}

/// Mutable view of the parameters the keyboard nudges, kept here so up/down keys
/// can adjust relative to the current value and print a readable status line.
struct InputState {
    wave_index: u8,
    filter_index: u8,
    preset_index: u8,
    cutoff_hz: f32,
    resonance: f32,
    noise_level: f32,
}

impl InputState {
    fn new() -> Self {
        Self {
            wave_index: 0,
            filter_index: 0,
            preset_index: 0,
            cutoff_hz: config::DEFAULT_CUTOFF_HZ,
            resonance: config::DEFAULT_RESONANCE,
            noise_level: config::DEFAULT_NOISE_LEVEL,
        }
    }

    /// Prints the current control state on one line (raw mode needs `\r`).
    fn print_status(&self) {
        let wave = Waveform::from_index(self.wave_index);
        let filter = FilterType::from_index(self.filter_index);
        let preset = ENV_PRESETS[self.preset_index as usize % ENV_PRESETS.len()].0;
        print!(
            "\r  wave: {:<8} filter: {:<9} env: {:<6} cutoff: {:>6.0} Hz  Q: {:>4.2}  noise: {:>3.0}%   \r",
            format!("{wave:?}"),
            format!("{filter:?}"),
            preset,
            self.cutoff_hz,
            self.resonance,
            self.noise_level * 100.0,
        );
        let _ = std::io::stdout().flush();
    }
}

/// Prints the key map. Called before entering raw mode.
fn print_help() {
    println!("\n  sound-vis — Phase 1 (primitives)\n");
    println!("  Play (chromatic, C4..E5):  z s x d c v g b h n j m , l . ; /");
    println!("  Waveform:  1 sine   2 triangle   3 saw   4 square");
    println!("  Filter type:  f (cycles low-pass / high-pass / band-pass)");
    println!("  Cutoff:  [ down   ] up        Resonance:  - down   = up");
    println!("  Envelope shape:  p (cycles pluck / pad / stab / swell)");
    println!("  Noise:  9 down   0 up");
    println!("  Quit:  Esc  or  Ctrl-C\n");
}

/// Runs the keyboard loop until the user quits. Restores the terminal on the
/// way out; the caller dropping the stream is what stops audio.
pub fn run(shared: Arc<SharedParams>) -> std::io::Result<()> {
    print_help();
    let mut state = InputState::new();
    state.print_status();

    terminal::enable_raw_mode()?;
    let result = event_loop(&shared, &mut state);
    let _ = terminal::disable_raw_mode();
    println!(); // leave the cursor on a fresh line; dropping the stream stops audio
    result
}

/// The blocking read loop. Returns `Ok(())` when the user asks to quit.
fn event_loop(shared: &Arc<SharedParams>, state: &mut InputState) -> std::io::Result<()> {
    loop {
        let Event::Key(key) = event::read()? else {
            continue;
        };
        // Ignore key-repeat and key-release; act only on a fresh press.
        if key.kind != KeyEventKind::Press {
            continue;
        }

        // Ctrl-C quits (raw mode swallows the signal).
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
            return Ok(());
        }

        match key.code {
            KeyCode::Esc => return Ok(()),
            KeyCode::Char(c) => {
                if let Some(note) = key_to_midi(c) {
                    shared.trigger_note(midi_to_hz(note));
                    continue; // status line unchanged on a note
                }
                handle_control(c, shared, state);
            }
            _ => {}
        }
    }
}

/// Applies a non-note control key and reprints the status line.
fn handle_control(c: char, shared: &Arc<SharedParams>, state: &mut InputState) {
    match c {
        '1' | '2' | '3' | '4' => {
            state.wave_index = c as u8 - b'1';
            shared.set_waveform(Waveform::from_index(state.wave_index));
        }
        'f' => {
            state.filter_index = (state.filter_index + 1) % 3;
            shared.set_filter_type(state.filter_index);
        }
        'p' => {
            state.preset_index = (state.preset_index + 1) % ENV_PRESETS.len() as u8;
            shared.set_env_preset(state.preset_index);
        }
        '[' => {
            state.cutoff_hz =
                (state.cutoff_hz * 0.8).clamp(config::CUTOFF_MIN_HZ, config::CUTOFF_MAX_HZ);
            shared.set_cutoff(state.cutoff_hz);
        }
        ']' => {
            state.cutoff_hz =
                (state.cutoff_hz * 1.25).clamp(config::CUTOFF_MIN_HZ, config::CUTOFF_MAX_HZ);
            shared.set_cutoff(state.cutoff_hz);
        }
        '-' => {
            state.resonance =
                (state.resonance * 0.8).clamp(config::RESONANCE_MIN, config::RESONANCE_MAX);
            shared.set_resonance(state.resonance);
        }
        '=' => {
            state.resonance =
                (state.resonance * 1.25).clamp(config::RESONANCE_MIN, config::RESONANCE_MAX);
            shared.set_resonance(state.resonance);
        }
        '9' => {
            state.noise_level =
                (state.noise_level - 0.1).clamp(config::NOISE_LEVEL_MIN, config::NOISE_LEVEL_MAX);
            shared.set_noise_level(state.noise_level);
        }
        '0' => {
            state.noise_level =
                (state.noise_level + 0.1).clamp(config::NOISE_LEVEL_MIN, config::NOISE_LEVEL_MAX);
            shared.set_noise_level(state.noise_level);
        }
        _ => return, // unmapped key: nothing to redraw
    }
    state.print_status();
}
