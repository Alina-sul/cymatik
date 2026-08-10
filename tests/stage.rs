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
    use cymatik::dsp::form::{Primitive, SculptField, wavetable_from_form};
    // A single partial is a sine regardless of roughness or primitive —
    // thinness, not roughness, gives a pure tone.
    let table = wavetable_from_form(Primitive::Sphere, 0.7, 1, &SculptField::default());
    for (i, &s) in table.iter().enumerate() {
        let phase = i as f32 / table.len() as f32;
        let sine = (std::f32::consts::TAU * phase).sin();
        assert!((s - sine).abs() < 1e-4, "sample {i}: {s} vs {sine}");
    }
}

#[test]
fn roughness_tilts_brighter() {
    use cymatik::dsp::form::{Primitive, SculptField, wavetable_from_form};
    use cymatik::measure::{Analyzer, spectral_centroid};
    // With the same partials, a higher roughness tilts energy up (brighter).
    let centroid = |r: f32| {
        let table = wavetable_from_form(Primitive::Pyramid, r, 8, &SculptField::default());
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
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, Primitive, filtered_partials};
    use cymatik::dsp::voice::VoiceParams;
    // A low-pass at ~2× the fundamental leaves the low partials but shrinks the
    // high ones — so the upper surface ripples get smaller.
    let v = VoiceParams {
        filter_type: FilterType::Low,
        cutoff_hz: 440.0,
        ..Default::default()
    };
    let amps = filtered_partials(
        Primitive::Pyramid,
        1.0,
        MAX_FORM_PARTIALS,
        (&v).into(),
        220.0,
        SR,
    );
    assert!(
        amps[0] > amps[MAX_FORM_PARTIALS - 1] * 3.0,
        "filter didn't tilt partials"
    );
}

// --- Primitive = timbre family (Phase F) ---

/// Projects one wavetable cycle onto the `k`-th harmonic sine — the partial's
/// amplitude in the table (no FFT needed).
fn harmonic_projection(table: &[f32], k: usize) -> f32 {
    let n = table.len() as f32;
    2.0 / n
        * table
            .iter()
            .enumerate()
            .map(|(i, &s)| s * (std::f32::consts::TAU * k as f32 * i as f32 / n).sin())
            .sum::<f32>()
}

#[test]
fn box_wavetable_has_no_even_harmonics() {
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, Primitive, SculptField, wavetable_from_form};
    // Hollow: the box family is odd harmonics only (the square family).
    let table = wavetable_from_form(
        Primitive::Box,
        1.0,
        MAX_FORM_PARTIALS,
        &SculptField::default(),
    );
    for k in [2, 4, 6] {
        assert!(
            harmonic_projection(&table, k).abs() < 1e-3,
            "even harmonic {k} present in a box wavetable"
        );
    }
    for k in [1, 3, 5] {
        assert!(
            harmonic_projection(&table, k) > 0.01,
            "odd harmonic {k} missing from a box wavetable"
        );
    }
}

#[test]
fn sphere_wavetable_is_fundamental_dominant() {
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, Primitive, SculptField, wavetable_from_form};
    // Pure/round: even at full roughness an orb's overtones stay well below
    // its fundamental.
    let table = wavetable_from_form(
        Primitive::Sphere,
        1.0,
        MAX_FORM_PARTIALS,
        &SculptField::default(),
    );
    let fundamental = harmonic_projection(&table, 1);
    for k in 2..=MAX_FORM_PARTIALS {
        assert!(
            harmonic_projection(&table, k).abs() < fundamental * 0.5,
            "overtone {k} rivals an orb's fundamental"
        );
    }
}

#[test]
fn pyramid_wavetable_has_all_harmonics() {
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, Primitive, SculptField, wavetable_from_form};
    // Bright: the pyramid family is all harmonics (the saw family).
    let table = wavetable_from_form(
        Primitive::Pyramid,
        1.0,
        MAX_FORM_PARTIALS,
        &SculptField::default(),
    );
    for k in 2..=8 {
        assert!(
            harmonic_projection(&table, k) > 0.01,
            "harmonic {k} missing from a pyramid wavetable"
        );
    }
}

#[test]
fn filtered_partials_respect_the_family() {
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, Primitive, filtered_partials};
    use cymatik::dsp::voice::VoiceParams;
    // The drawn ripples inherit the family: a box shell has no even orders.
    let v = VoiceParams::default();
    let amps = filtered_partials(
        Primitive::Box,
        1.0,
        MAX_FORM_PARTIALS,
        (&v).into(),
        220.0,
        SR,
    );
    assert_eq!(amps[1], 0.0);
    assert_eq!(amps[3], 0.0);
    assert!(amps[0] > 0.0 && amps[2] > 0.0);
}

#[test]
fn lfo_sample_is_the_raw_bipolar_wave() {
    use cymatik::dsp::form::lfo_sample;
    use cymatik::dsp::lfo::LfoTarget;
    use cymatik::dsp::voice::VoiceParams;
    let on = VoiceParams {
        lfo_target: LfoTarget::Amp,
        lfo_depth: 0.8,
        ..Default::default()
    };
    let off = VoiceParams {
        lfo_target: LfoTarget::Off,
        ..on
    };
    // Off -> always zero.
    assert_eq!(lfo_sample(&off, 0.3), 0.0);
    // On -> the unscaled sine: depth is applied by `LfoTarget::modulation`.
    let peak = (0..100)
        .map(|i| lfo_sample(&on, i as f32 / 100.0))
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(
        (peak - 1.0).abs() < 0.02,
        "sample should peak at 1 ({peak})"
    );
    assert!(lfo_sample(&on, 0.25) > 0.5 && lfo_sample(&on, 0.75) < -0.5);
}

#[test]
fn tremolo_modulation_only_ever_dips() {
    use cymatik::dsp::lfo::LfoTarget;
    // The drawn form and the audio share this routing, so a form must never
    // bulge above its resting size: tremolo rides between (1 - depth) and 1.
    for i in 0..64 {
        let lfo = (std::f32::consts::TAU * i as f32 / 64.0).sin();
        let m = LfoTarget::Amp.modulation(lfo, 1.0);
        assert!(
            m.amp_scale <= 1.0 + 1e-6 && m.amp_scale >= -1e-6,
            "amp_scale {} left [0, 1]",
            m.amp_scale
        );
    }
    assert!((LfoTarget::Amp.modulation(1.0, 0.8).amp_scale - 1.0).abs() < 1e-6);
    assert!((LfoTarget::Amp.modulation(-1.0, 0.8).amp_scale - 0.2).abs() < 1e-6);
}

#[test]
fn filter_and_pitch_modulation_use_the_configured_ranges() {
    use cymatik::dsp::config;
    use cymatik::dsp::lfo::LfoTarget;
    // At full depth the LFO peak reaches exactly the configured span — the
    // drawn form and the heard sound both read these constants.
    let filter = LfoTarget::Filter.modulation(1.0, 1.0);
    assert!(
        (filter.cutoff_ratio - 2.0f32.powf(config::LFO_FILTER_OCTAVES)).abs() < 1e-4,
        "cutoff_ratio {} is not {} octaves",
        filter.cutoff_ratio,
        config::LFO_FILTER_OCTAVES
    );
    let pitch = LfoTarget::Pitch.modulation(1.0, 1.0);
    let want = 2.0f32.powf(config::LFO_PITCH_SEMITONES / config::SEMITONES_PER_OCTAVE);
    assert!((pitch.pitch_ratio - want).abs() < 1e-4);
    // An untargeted stage is always neutral.
    assert_eq!(filter.pitch_ratio, 1.0);
    assert_eq!(pitch.amp_scale, 1.0);
}

// --- Sculpt → sound (Phase G) ---

#[test]
fn sculpt_partials_peak_at_the_bump_repetition_rate() {
    use cymatik::dsp::form::{SCULPT_U, SculptField, sculpt_partials};
    // A field whose bumps repeat k times along the length must feed harmonic k.
    for k in [3usize, 5] {
        let mut field = SculptField::default();
        for (i, row) in field.cells.iter_mut().enumerate() {
            let u = (i as f32 + 0.5) / SCULPT_U as f32;
            let v = (std::f32::consts::TAU * k as f32 * u).sin();
            row.iter_mut().for_each(|c| *c = v);
        }
        let amps = sculpt_partials(&field);
        for (slot, &amp) in amps.iter().enumerate() {
            if slot != k - 1 {
                assert!(
                    amps[k - 1] > amp * 3.0,
                    "k={k}: slot {slot} ({amp}) rivals the bump rate ({})",
                    amps[k - 1]
                );
            }
        }
    }
}

#[test]
fn sculpt_partials_ignore_bump_position() {
    use cymatik::dsp::form::{SCULPT_U, SculptField, sculpt_partials};
    // Only the repetition rate matters, not where the bumps sit: a phase
    // shift must not change the harmonic magnitudes.
    let field_at = |phase: f32| {
        let mut field = SculptField::default();
        for (i, row) in field.cells.iter_mut().enumerate() {
            let u = (i as f32 + 0.5) / SCULPT_U as f32;
            let v = (std::f32::consts::TAU * 4.0 * u + phase).sin();
            row.iter_mut().for_each(|c| *c = v);
        }
        sculpt_partials(&field)
    };
    let (a, b) = (field_at(0.0), field_at(1.3));
    for (slot, (x, y)) in a.iter().zip(&b).enumerate() {
        assert!((x - y).abs() < 0.02, "slot {slot}: {x} vs {y}");
    }
}

#[test]
fn a_flat_field_adds_nothing() {
    use cymatik::dsp::form::{SculptField, sculpt_partials};
    let flat = SculptField::default();
    assert!(flat.is_flat());
    assert!(sculpt_partials(&flat).iter().all(|&a| a == 0.0));
}

// --- Literal loop-time envelope hull (Phase I) ---

#[test]
fn the_hull_is_the_gated_envelope_at_real_seconds() {
    use cymatik::dsp::form::envelope_hull;
    let voice = VoiceParams {
        adsr: cymatik::dsp::env::AdsrParams {
            attack: 1.0,
            decay: 0.5,
            sustain: 0.6,
            release: 0.3,
        },
        ..Default::default()
    };
    // A note shorter than its attack never reaches full level: the hull is a
    // monotonic rise ending mid-attack.
    let short = envelope_hull(&voice, 0.5);
    assert!(short[0] < 1e-3);
    assert!(short.windows(2).all(|w| w[1] >= w[0]), "rise not monotonic");
    let end = *short.last().unwrap();
    assert!((end - 0.5).abs() < 0.01, "0.5 s into a 1 s attack ≈ 0.5");

    // A long note peaks early (the 1 s attack is a sliver of 8 s) and then
    // sits at sustain to the very end — release rings *after* the span, so
    // no fade is drawn inside it.
    let long = envelope_hull(&voice, 8.0);
    let peak = long.iter().cloned().fold(0.0f32, f32::max);
    assert!(peak > 0.99, "attack should reach full level");
    let peak_at = long.iter().position(|&v| v > 0.99).unwrap();
    assert!(
        (peak_at as f32) < long.len() as f32 * 0.15,
        "a 1 s attack on an 8 s note peaks in the first eighth"
    );
    assert!((long.last().unwrap() - 0.6).abs() < 1e-3, "ends at sustain");
}

#[test]
fn a_longer_note_squeezes_the_attack_to_its_edge() {
    use cymatik::dsp::form::envelope_hull;
    let voice = VoiceParams {
        adsr: cymatik::dsp::env::AdsrParams {
            attack: 0.5,
            decay: 0.2,
            sustain: 0.7,
            release: 0.2,
        },
        ..Default::default()
    };
    // The same envelope occupies a smaller fraction of a longer note — the
    // point of literal loop time (a proportional hull would look identical).
    let frac_at_full = |secs: f32| {
        let hull = envelope_hull(&voice, secs);
        hull.iter().position(|&v| v > 0.99).unwrap() as f32 / hull.len() as f32
    };
    assert!(frac_at_full(4.0) < 0.5 * frac_at_full(1.0));
}
