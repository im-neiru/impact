use core::f32::consts::TAU;

pub struct SineOscillator {
    sample_rate: f32,
    phase: f32,
    phase_increment: f32,
}

impl SineOscillator {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            phase_increment: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
    }

    pub fn set_note(&mut self, key: u16) {
        let frequency = 440.0 * 2.0f32.powf((key as f32 - 69.0) / 12.0);
        self.phase_increment = frequency * TAU / self.sample_rate;
    }

    pub fn stop(&mut self) {
        self.phase_increment = 0.0;
    }

    pub fn next_sample(&mut self) -> f32 {
        if self.phase_increment == 0.0 {
            return 0.0;
        }

        let sample = self.phase.sin();
        self.phase += self.phase_increment;

        if self.phase >= TAU {
            self.phase -= TAU;
        }

        sample
    }
}
