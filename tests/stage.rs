//! Stage-voice integration tests: the grid, the semitone bin mapping, and the
//! oscillator bank (silence, pitch, click-free onsets, timbre morph, playhead).

use cymatik::dsp::config;
use cymatik::dsp::stage::{StageBank, StageGrid, bin_freq};

const SR: f32 = 48_000.0;

/// A grid with one full row: `bin` sounds in every time column.
fn row_grid(bin: usize, timbre: f32) -> StageGrid {
    let mut g = StageGrid::default();
    for col in 0..config::STAGE_TIME_STEPS {
        g.amp[col][bin] = 1.0;
        g.timbre[col][bin] = timbre;
    }
    g
}

/// Renders `n` samples from the bank over `grid` (sine timbre path unless the
/// grid says otherwise; `table` is the drawn-wavetable morph target).
fn render(bank: &mut StageBank, grid: &StageGrid, table: &[f32], n: usize) -> Vec<f32> {
    (0..n).map(|_| bank.tick(grid, 1.0, table)).collect()
}

/// Estimates frequency by zero-crossing count (fine for a single sine).
fn zero_crossing_freq(samples: &[f32]) -> f32 {
    let crossings = samples
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count();
    crossings as f32 * SR / samples.len() as f32
}

#[test]
fn grid_content_detection() {
    let mut g = StageGrid::default();
    assert!(!g.has_content());
    g.amp[3][7] = 0.5;
    assert!(g.has_content());
}

#[test]
fn bin_freq_is_equal_tempered_from_the_stage_floor() {
    assert!((bin_freq(0) - config::STAGE_MIN_FREQ_HZ).abs() < 1e-3);
    // One octave up = 12 bins = exactly double.
    assert!((bin_freq(12) - 2.0 * bin_freq(0)).abs() < 1e-2);
    assert!((bin_freq(24) - 4.0 * bin_freq(0)).abs() < 1e-2);
}

#[test]
fn empty_grid_stays_silent() {
    let mut bank = StageBank::new(SR);
    let out = render(&mut bank, &StageGrid::default(), &[], 4_800);
    assert!(out.iter().all(|&s| s == 0.0));
    assert!(bank.is_quiet());
}

#[test]
fn full_row_sounds_at_the_bin_frequency() {
    let bin = 24; // two octaves above the floor
    let mut bank = StageBank::new(SR);
    let grid = row_grid(bin, 0.0);
    // Skip the onset ramp, then measure a full second.
    render(&mut bank, &grid, &[], 4_800);
    let out = render(&mut bank, &grid, &[], SR as usize);
    assert!(!bank.is_quiet());
    let f = zero_crossing_freq(&out);
    assert!(
        (f - bin_freq(bin)).abs() / bin_freq(bin) < 0.02,
        "measured {f} Hz, expected {}",
        bin_freq(bin)
    );
}

#[test]
fn onset_is_smoothed_not_stepped() {
    let mut bank = StageBank::new(SR);
    let grid = row_grid(30, 0.0);
    let out = render(&mut bank, &grid, &[], 2_400);
    let max_step = out
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    // A hard cell edge would jump by ~STAGE_GAIN in one sample; the one-pole
    // slew keeps per-sample movement well below that.
    assert!(max_step < 0.05, "max per-sample step {max_step}");
}

#[test]
fn timbre_morphs_toward_the_drawn_wavetable() {
    // A square-ish drawn cycle, clearly different from a sine.
    let table: Vec<f32> = (0..config::WAVETABLE_LEN)
        .map(|i| {
            if i < config::WAVETABLE_LEN / 2 {
                1.0
            } else {
                -1.0
            }
        })
        .collect();
    let render_settled = |timbre: f32| {
        let mut bank = StageBank::new(SR);
        let grid = row_grid(24, timbre);
        render(&mut bank, &grid, &table, 4_800);
        render(&mut bank, &grid, &table, 4_800)
    };
    let sine_out = render_settled(0.0);
    let table_out = render_settled(1.0);
    // The waveforms must actually differ (beyond tiny numeric noise).
    let diff = sine_out
        .iter()
        .zip(&table_out)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        diff > 0.05,
        "timbre morph changed nothing (max diff {diff})"
    );
}

#[test]
fn playhead_sweeps_and_wraps() {
    let mut bank = StageBank::new(SR);
    // Half a 1-second loop → phase 0.5; a full loop wraps back near zero.
    bank.advance_silent(SR as usize / 2, 1.0);
    assert!((bank.playhead() - 0.5).abs() < 1e-3);
    bank.advance_silent(SR as usize / 2, 1.0);
    assert!(bank.playhead() < 1e-3 || bank.playhead() > 0.999);
}

#[test]
fn single_cell_sounds_only_in_its_column() {
    let mut grid = StageGrid::default();
    grid.amp[0][24] = 1.0; // first column only
    let mut bank = StageBank::new(SR);
    // First column of a 1 s loop: sound. Late in the loop: faded to silence.
    let early = render(&mut bank, &grid, &[], 2_000);
    bank.advance_silent(SR as usize / 2, 1.0);
    let late = render(&mut bank, &grid, &[], 2_000);
    assert!(early.iter().any(|&s| s.abs() > 0.01));
    assert!(late.iter().all(|&s| s.abs() < 0.01));
}

// --- Modifier chain (Phase C) ---

#[test]
fn chain_lowpass_attenuates_a_high_row() {
    use cymatik::dsp::stage::StageChain;
    use cymatik::dsp::voice::VoiceParams;
    use cymatik::measure::rms;

    let bin = 40; // ~660 Hz, far above the closed cutoff below
    let rms_with_cutoff = |cutoff: f32| {
        let mut bank = StageBank::new(SR);
        let mut chain = StageChain::new(SR);
        let p = VoiceParams {
            cutoff_hz: cutoff,
            delay_mix: 0.0,
            ..Default::default()
        };
        chain.set_params(&p);
        let grid = row_grid(bin, 0.0);
        // Settle the onset ramp + filter, then measure.
        for _ in 0..4_800 {
            chain.process(bank.tick(&grid, 1.0, &[]), &p);
        }
        let out: Vec<f32> = (0..SR as usize)
            .map(|_| chain.process(bank.tick(&grid, 1.0, &[]), &p))
            .collect();
        rms(&out)
    };
    let open = rms_with_cutoff(20_000.0);
    let closed = rms_with_cutoff(100.0);
    assert!(
        closed < open * 0.25,
        "closed-filter rms {closed} not well below open {open}"
    );
}

#[test]
fn chain_delay_rings_after_the_stage_goes_quiet() {
    use cymatik::dsp::stage::StageChain;
    use cymatik::dsp::voice::VoiceParams;

    // Wet-only mix: the output is exactly the echo.
    let p = VoiceParams {
        delay_time: 0.01,
        delay_feedback: 0.0,
        delay_mix: 1.0,
        ..Default::default()
    };
    let mut chain = StageChain::new(SR);
    chain.set_params(&p);
    // A short burst, then silence: the echo must surface in the tail.
    for _ in 0..480 {
        chain.process(0.5, &p);
    }
    let tail: Vec<f32> = (0..960).map(|_| chain.process(0.0, &p)).collect();
    assert!(tail.iter().any(|&s| s.abs() > 0.01), "no delay tail heard");
}

#[test]
fn bank_voices_the_cells_waveform() {
    use cymatik::dsp::osc::Waveform;
    // A full row at the back (timbre 1) with the saw waveform must differ from
    // the same row voiced as sine.
    let settled = |wf: Waveform| {
        let mut grid = StageGrid::default();
        for col in 0..config::STAGE_TIME_STEPS {
            grid.amp[col][24] = 1.0;
            grid.timbre[col][24] = 1.0;
            grid.waveform[col][24] = wf.to_index();
        }
        let mut bank = StageBank::new(SR);
        render(&mut bank, &grid, &[], 4_800);
        render(&mut bank, &grid, &[], 4_800)
    };
    let sine = settled(Waveform::Sine);
    let saw = settled(Waveform::Saw);
    let diff = sine
        .iter()
        .zip(&saw)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        diff > 0.05,
        "saw cell did not differ from sine (max diff {diff})"
    );
}
