use tracing::trace;

pub struct DummyPlayer {
    pub old_tempo: f64,
    pub tempo: f64,
    pub position_seconds: f64,
}

impl Default for DummyPlayer {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl DummyPlayer {
    pub fn new(old_tempo: f64) -> Self {
        Self {
            tempo: old_tempo,
            old_tempo,
            position_seconds: 0.0,
        }
    }

    pub fn set_tempo(&mut self, tempo: f64) {
        self.tempo = tempo;
    }

    pub fn process(&mut self, frame_size_samples: f64, sample_rate: f64) {
        // println!("self.old_tempo={}", self.old_tempo);
        // println!("self.tempo={}", self.tempo);
        let relative_progress_samples =
            calc_relative_progress_samples(frame_size_samples, self.old_tempo, self.tempo);
        // println!("relative_progress_samples={relative_progress_samples}");

        let relative_progress_seconds = relative_progress_samples / sample_rate;
        // println!("relative_progress_seconds={relative_progress_seconds}");
        // println!("self.position_seconds={}", self.position_seconds);

        self.position_seconds += relative_progress_seconds;

        self.old_tempo = self.tempo;
        // println!("self.position_seconds={}", self.position_seconds);
        if relative_progress_samples > 0. {
            // println!("relative_progress_sampless={}", relative_progress_samples);
            // println!("position_seconds={}", self.position_seconds);
            // println!("tempo={}", self.tempo);
            // println!("position_angle={}", self.jogwheel_angle());
        }
    }
}

/// Calculate the theoretical advancement (in samples) of the Player
///
/// * `fs_frame_size_samples`*(FS)*
/// * `a_start_tempo` - (a)
/// * `b_end_tempo` - (b)
///
/// $$\[ \int_{0}^{FS} \dfrac{a - b}{FS} * t + b \,dt \]$$
/// $$\to $$
pub fn calc_relative_progress_samples(
    fs_frame_size_samples: f64,
    a_start_tempo: f64,
    b_end_tempo: f64,
) -> f64 {
    let fs = fs_frame_size_samples;
    let a = a_start_tempo;
    let b = b_end_tempo;

    let calc_integral = |x: f64| (((a - b) / fs) / 2.) * x.powi(2) + b * x;
    calc_integral(fs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_log::test;

    #[test]
    fn check_calc_relative_progress_samples() {
        assert_eq!(calc_relative_progress_samples(48_000., 1.0, 1.0), 48_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.5, 0.5), 24_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.75, 0.75), 36_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.0, 1.0), 24_000.);
    }

    #[test]
    fn check_dummy_player() {
        const SAMPLE_RATE: f64 = 48_000.;
        // Case 1
        println!("xxx");
        let mut dummy_player = DummyPlayer::new(1.0);
        dummy_player.set_tempo(1.0);
        dummy_player.process(SAMPLE_RATE, SAMPLE_RATE);
        assert_eq!(dummy_player.position_seconds, 1.0);
        println!("xxx");

        // Case 2
        let mut dummy_player = DummyPlayer::new(1.0);
        dummy_player.set_tempo(1.0);
        dummy_player.process(24_000., SAMPLE_RATE);
        assert_eq!(dummy_player.position_seconds, 0.5);

        // Case 3
        let mut dummy_player = DummyPlayer::new(1.0);
        dummy_player.set_tempo(1.0);
        dummy_player.process(24_000., SAMPLE_RATE);
        assert_eq!(dummy_player.position_seconds, 0.5);
        dummy_player.set_tempo(2.0);
        dummy_player.process(24_000., SAMPLE_RATE);
        assert_eq!(
            dummy_player.position_seconds,
            0.5 + calc_relative_progress_samples(24_000., 1.0, 2.0) / SAMPLE_RATE
        );
    }
}
