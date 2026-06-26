//! ADSR amplitude envelope.
//!
//! Linear segments, computed per sample from the live parameters so the times
//! can change while a note plays. Output is a gain in `[0, 1]`. The envelope is
//! gated: `note_on` starts the attack, `note_off` starts the release.

/// Attack / decay / sustain / release settings.
///
/// Times are in seconds; `sustain` is a level in `[0, 1]`.
#[derive(Clone, Copy, Debug)]
pub struct AdsrParams {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl Default for AdsrParams {
    fn default() -> Self {
        Self {
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            release: 0.3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// A gated ADSR envelope generator.
pub struct Adsr {
    sample_rate: f32,
    stage: Stage,
    /// Current output level in `[0, 1]`.
    level: f32,
    /// Per-sample decrement used during release, captured at `note_off` so the
    /// release always reaches zero in `release` seconds from wherever it began.
    release_step: f32,
}

impl Adsr {
    /// Creates an idle envelope for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            stage: Stage::Idle,
            level: 0.0,
            release_step: 0.0,
        }
    }

    /// Begins a note: jump to the attack stage from the current level (which
    /// allows smooth retriggering).
    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
    }

    /// Releases the note: ramp from the current level to zero over the
    /// release time.
    pub fn note_off(&mut self, params: &AdsrParams) {
        if self.stage != Stage::Idle {
            self.release_step = self.step_for(self.level, params.release);
            self.stage = Stage::Release;
        }
    }

    /// True while the envelope is producing sound (not fully idle).
    pub fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Advances one sample and returns the current gain in `[0, 1]`.
    pub fn next(&mut self, params: &AdsrParams) -> f32 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level += self.step_for(1.0, params.attack);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let target = params.sustain.clamp(0.0, 1.0);
                self.level -= self.step_for(1.0 - target, params.decay);
                if self.level <= target {
                    self.level = target;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = params.sustain.clamp(0.0, 1.0),
            Stage::Release => {
                self.level -= self.release_step;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }

    /// Per-sample step to traverse `span` (level units) in `time` seconds.
    /// A non-positive time yields an effectively instantaneous step.
    fn step_for(&self, span: f32, time: f32) -> f32 {
        if time <= 0.0 {
            1.0 // one sample covers the whole span
        } else {
            span / (time * self.sample_rate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn params() -> AdsrParams {
        AdsrParams {
            attack: 0.01,
            decay: 0.02,
            sustain: 0.5,
            release: 0.05,
        }
    }

    #[test]
    fn idle_is_silent_and_inactive() {
        let mut env = Adsr::new(SR);
        assert!(!env.is_active());
        assert_eq!(env.next(&params()), 0.0);
    }

    #[test]
    fn attack_reaches_peak_then_decays_to_sustain() {
        let p = params();
        let mut env = Adsr::new(SR);
        env.note_on();
        assert!(env.is_active());

        // Run well past attack+decay; level should settle at sustain.
        let mut peaked = false;
        for _ in 0..((p.attack + p.decay + 0.02) * SR) as usize {
            let v = env.next(&p);
            if v >= 0.999 {
                peaked = true;
            }
        }
        assert!(peaked, "attack never reached peak");
        assert!((env.next(&p) - p.sustain).abs() < 1e-3);
    }

    #[test]
    fn release_falls_to_zero_and_goes_idle() {
        let p = params();
        let mut env = Adsr::new(SR);
        env.note_on();
        for _ in 0..((p.attack + p.decay + 0.02) * SR) as usize {
            env.next(&p);
        }
        env.note_off(&p);
        for _ in 0..((p.release + 0.02) * SR) as usize {
            env.next(&p);
        }
        assert_eq!(env.next(&p), 0.0);
        assert!(!env.is_active());
    }
}
