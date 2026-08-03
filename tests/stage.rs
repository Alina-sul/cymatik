//! Stage voice-bank integration tests (Phase E): each shape is a `Voice` gated
//! by the loop playhead crossing its time-span.

use cymatik::dsp::config;
use cymatik::dsp::stage::{ShapeVoice, StageSnapshot, StageVoices, bin_freq};
use cymatik::dsp::voice::VoiceParams;
use cymatik::measure::rms;

const SR: f32 = 48_000.0;

/// A snapshot with one present voice at pitch `bin`, spanning `[start, end)`.
fn one_voice(bin: usize, start: f32, end: f32) -> StageSnapshot {
    let mut snap = StageSnapshot::default();
    snap.voices[0] = ShapeVoice {
        params: VoiceParams {
            freq_hz: bin_freq(bin),
            ..Default::default()
        },
        start,
        end,
        present: true,
    };
    snap
}

/// Renders `n` samples from the bank over a 1-second loop.
fn render(stage: &mut StageVoices, snap: &StageSnapshot, n: usize) -> Vec<f32> {
    stage.set_params(snap);
    (0..n).map(|_| stage.tick(snap, 1.0)).collect()
}

/// Estimates frequency by counting rising zero-crossings.
fn zero_crossing_freq(samples: &[f32]) -> f32 {
    let crossings = samples
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count();
    crossings as f32 * SR / samples.len() as f32
}

#[test]
fn bin_freq_is_equal_tempered_from_the_stage_floor() {
    assert!((bin_freq(0) - config::STAGE_MIN_FREQ_HZ).abs() < 1e-3);
    assert!((bin_freq(12) - 2.0 * bin_freq(0)).abs() < 1e-2);
    assert!((bin_freq(24) - 4.0 * bin_freq(0)).abs() < 1e-2);
}

#[test]
fn empty_snapshot_is_silent() {
    let mut stage = StageVoices::new(SR);
    let out = render(&mut stage, &StageSnapshot::default(), 4_800);
    assert!(out.iter().all(|&s| s == 0.0));
    assert!(!stage.is_active());
}

#[test]
fn absent_and_present_slots() {
    let mut snap = StageSnapshot::default();
    assert!(!snap.any_present());
    snap.voices[3].present = true;
    assert!(snap.any_present());
}

#[test]
fn a_full_span_voice_sounds_at_its_pitch() {
    let bin = 24; // two octaves above the floor
    let snap = one_voice(bin, 0.0, 1.0);
    let mut stage = StageVoices::new(SR);
    // Skip the attack, then measure a steady window.
    render(&mut stage, &snap, 4_800);
    let out = render(&mut stage, &snap, SR as usize / 2);
    assert!(stage.is_active());
    let f = zero_crossing_freq(&out);
    assert!(
        (f - bin_freq(bin)).abs() / bin_freq(bin) < 0.03,
        "measured {f} Hz, expected {}",
        bin_freq(bin)
    );
}

#[test]
fn a_voice_sounds_in_its_span_and_fades_after() {
    // A voice over the first quarter of the loop; the playhead starts at 0.
    let snap = one_voice(24, 0.0, 0.25);
    let mut stage = StageVoices::new(SR);
    let loop_out = render(&mut stage, &snap, SR as usize);
    let n = loop_out.len();
    // Loud inside the span…
    assert!(rms(&loop_out[0..n / 8]) > 0.02);
    // …and quiet late in the loop, after the release tail has died.
    assert!(rms(&loop_out[(n * 9 / 10)..]) < 0.01);
}

#[test]
fn a_muted_or_absent_voice_makes_no_sound() {
    let mut snap = one_voice(24, 0.0, 1.0);
    snap.voices[0].present = false; // muted → absent slot
    let mut stage = StageVoices::new(SR);
    let out = render(&mut stage, &snap, 4_800);
    assert!(out.iter().all(|&s| s.abs() < 1e-6));
}

#[test]
fn playhead_sweeps_and_wraps() {
    let mut stage = StageVoices::new(SR);
    stage.advance_silent(SR as usize / 2, 1.0);
    assert!((stage.playhead() - 0.5).abs() < 1e-3);
    stage.advance_silent(SR as usize / 2, 1.0);
    assert!(stage.playhead() < 1e-3 || stage.playhead() > 0.999);
}

#[test]
fn several_voices_sum_together() {
    // A chord: three present voices over the whole loop.
    let mut snap = StageSnapshot::default();
    for (slot, bin) in [(0, 12), (1, 16), (2, 19)] {
        snap.voices[slot] = ShapeVoice {
            params: VoiceParams {
                freq_hz: bin_freq(bin),
                ..Default::default()
            },
            start: 0.0,
            end: 1.0,
            present: true,
        };
    }
    let mut stage = StageVoices::new(SR);
    render(&mut stage, &snap, 4_800);
    let out = render(&mut stage, &snap, 4_800);
    assert!(rms(&out) > 0.02, "chord produced no sound");
}

// --- Form → sound (Phase E) ---

#[test]
fn one_partial_is_a_pure_sine() {
    use cymatik::dsp::form::wavetable_from_form;
    // A single partial is a sine regardless of roughness — thinness, not
    // roughness, gives a pure tone.
    let table = wavetable_from_form(0.7, 1);
    for (i, &s) in table.iter().enumerate() {
        let phase = i as f32 / table.len() as f32;
        let sine = (std::f32::consts::TAU * phase).sin();
        assert!((s - sine).abs() < 1e-4, "sample {i}: {s} vs {sine}");
    }
}

#[test]
fn roughness_tilts_brighter() {
    use cymatik::dsp::form::wavetable_from_form;
    use cymatik::measure::{Analyzer, spectral_centroid};
    // With the same partials, a higher roughness tilts energy up (brighter).
    let centroid = |r: f32| {
        let table = wavetable_from_form(r, 8);
        let buf: Vec<f32> = (0..2048).map(|i| table[i % table.len()]).collect();
        let mut an = Analyzer::default();
        an.analyze(&buf, 48_000.0);
        spectral_centroid(an.spectrum(), 48_000.0 / 2048.0)
    };
    assert!(centroid(1.0) > centroid(0.0) * 1.3);
}

#[test]
fn filtered_partials_shrink_above_the_cutoff() {
    use cymatik::dsp::filter::FilterType;
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, filtered_partials};
    use cymatik::dsp::voice::VoiceParams;
    // A low-pass at ~2× the fundamental leaves the low partials but shrinks the
    // high ones — so the upper wave-lines get smaller.
    let v = VoiceParams {
        filter_type: FilterType::Low,
        cutoff_hz: 440.0,
        ..Default::default()
    };
    let amps = filtered_partials(1.0, MAX_FORM_PARTIALS, &v, 220.0, SR);
    assert!(
        amps[0] > amps[MAX_FORM_PARTIALS - 1] * 3.0,
        "filter didn't tilt partials"
    );
}

#[test]
fn render_tone_cycle_follows_the_filter() {
    use cymatik::dsp::filter::FilterType;
    use cymatik::dsp::form::render_tone_cycle;
    use cymatik::dsp::voice::VoiceParams;
    use cymatik::measure::rms;
    // A rough (bright) wave through a near-closed low-pass loses amplitude vs
    // a wide-open one — the drawn form tracks the filter, not the raw table.
    let base = VoiceParams {
        waveform: cymatik::dsp::osc::Waveform::Wavetable,
        wavetable: cymatik::dsp::form::wavetable_from_roughness(1.0),
        filter_type: FilterType::Low,
        ..Default::default()
    };
    let open = render_tone_cycle(
        &VoiceParams {
            cutoff_hz: 20_000.0,
            ..base
        },
        220.0,
        SR,
    );
    let closed = render_tone_cycle(
        &VoiceParams {
            cutoff_hz: 200.0,
            ..base
        },
        220.0,
        SR,
    );
    assert!(
        rms(&closed) < rms(&open) * 0.9,
        "filter did not shape the form"
    );
}

#[test]
fn form_profile_shows_the_envelope_hull() {
    use cymatik::dsp::form::render_form_profile;
    use cymatik::dsp::voice::VoiceParams;
    // A plucky envelope (no sustain, quick release) empties the back half of
    // the form; a sustained one keeps it full.
    let second_half_rms = |attack: f32, sustain: f32, release: f32| {
        let mut v = VoiceParams {
            waveform: cymatik::dsp::osc::Waveform::Wavetable,
            wavetable: cymatik::dsp::form::wavetable_from_roughness(0.0),
            ..Default::default()
        };
        v.adsr.attack = attack;
        v.adsr.decay = 0.1;
        v.adsr.sustain = sustain;
        v.adsr.release = release;
        let p = render_form_profile(&v, 220.0, SR);
        rms(&p[p.len() / 2..])
    };
    let plucky = second_half_rms(0.005, 0.0, 0.05);
    let sustained = second_half_rms(0.005, 0.9, 0.4);
    assert!(
        sustained > plucky * 2.0,
        "envelope did not shape the form's hull (plucky {plucky}, sustained {sustained})"
    );
}

#[test]
fn lfo_adds_ripple_to_the_form_hull() {
    use cymatik::dsp::form::envelope_hull;
    use cymatik::dsp::lfo::LfoTarget;
    use cymatik::dsp::voice::VoiceParams;
    // The LFO makes the hull oscillate — many more direction changes (ripples)
    // than the plain attack-decay-sustain-release shape.
    let ripples = |target: LfoTarget| {
        let v = VoiceParams {
            lfo_target: target,
            lfo_rate: 8.0,
            lfo_depth: 1.0,
            ..Default::default()
        };
        let h = envelope_hull(&v);
        h.windows(3)
            .filter(|w| (w[1] - w[0]).signum() != (w[2] - w[1]).signum())
            .count()
    };
    assert!(
        ripples(LfoTarget::Amp) > ripples(LfoTarget::Off) + 3,
        "LFO did not ripple the hull ({} vs {})",
        ripples(LfoTarget::Amp),
        ripples(LfoTarget::Off)
    );
}
