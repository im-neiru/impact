//! Real-time kick synthesis engine.
//!
//! The synthesizer is a single monophonic voice: a pitch-swept sine body with
//! a fast attack and exponential decay, plus a short burst of noise. All
//! per-sample parameters are passed to [`KickSynth::next_sample`] by the host,
//! which allows sample-accurate automation of the pitch and amplitude shaping.

use core::f32::consts::TAU;

/// A monophonic kick synthesizer.
pub struct KickSynth {
    sample_rate: f32,
    phase: f32,
    elapsed_samples: u32,
    velocity: f32,
    noise_state: u32,
    active: bool,
}

impl KickSynth {
    /// Create a new synth. `sample_rate` is clamped to a minimum of 1.0.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            phase: 0.0,
            elapsed_samples: 0,
            velocity: 1.0,
            noise_state: 0x1234_5678,
            active: false,
        }
    }

    /// Update the sample rate. Values below 1.0 are clamped.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(1.0);
    }

    /// Trigger a new note. `velocity` is clamped to `0.05..=1.0`.
    pub fn trigger(&mut self, velocity: f32) {
        self.phase = 0.0;
        self.elapsed_samples = 0;
        self.velocity = velocity.clamp(0.05, 1.0);
        self.active = true;
    }

    /// Silence the voice. Subsequent [`KickSynth::next_sample`] calls return 0.
    pub fn stop(&mut self) {
        self.active = false;
    }

    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Render the next output sample.
    ///
    /// Returns `0.0` when the voice is inactive. The voice deactivates itself
    /// once both the amplitude and noise envelopes have decayed to silence.
    ///
    /// - `start_hz`: initial pitch at note-on.
    /// - `end_hz`: resting pitch the sweep decays toward.
    /// - `pitch_decay_ms`: time constant of the pitch sweep.
    /// - `pitch_curve`: exponent shaping the pitch sweep.
    /// - `amp_decay_ms`: time constant of the amplitude envelope.
    /// - `noise_amount`: noise level `0.0..=1.0`.
    /// - `noise_decay_ms`: time constant of the noise burst.
    #[allow(clippy::too_many_arguments)]
    pub fn next_sample(
        &mut self,
        start_hz: f32,
        end_hz: f32,
        pitch_decay_ms: f32,
        pitch_curve: f32,
        amp_decay_ms: f32,
        noise_amount: f32,
        noise_decay_ms: f32,
    ) -> f32 {
        if !self.active {
            return 0.0;
        }

        let pitch_decay_s = (pitch_decay_ms * 0.001).max(0.003);
        let amp_decay_s = (amp_decay_ms * 0.001).max(0.015);
        let noise_decay_s = (noise_decay_ms * 0.001).max(0.002);

        let t = self.elapsed_samples as f32 / self.sample_rate;
        self.elapsed_samples = self.elapsed_samples.saturating_add(1);

        let pitch_norm = (-t / pitch_decay_s).exp().powf(pitch_curve.max(0.1));
        let freq = end_hz + (start_hz - end_hz).max(0.0) * pitch_norm;

        let attack = (t / 0.001).min(1.0);
        let amp_env = attack * (-4.5 * t / amp_decay_s).exp();

        let noise_env = (-4.5 * t / noise_decay_s).exp();
        let noise = self.next_noise() * noise_env * noise_amount * 0.45;

        if t > 0.002 && amp_env < 1e-4 && noise_env < 1e-4 {
            self.active = false;
            return 0.0;
        }

        self.phase += freq * TAU / self.sample_rate;
        if self.phase >= TAU {
            self.phase -= TAU;
        }

        let body = self.phase.sin() * amp_env;
        (body + noise) * self.velocity
    }
}
