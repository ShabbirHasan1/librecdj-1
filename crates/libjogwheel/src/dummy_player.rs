use crate::calculate::calc_relative_progress_samples;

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

#[cfg(test)]
mod tests {
    use super::*;
    use test_log::test;

    #[test]
    fn test_dummy_player() {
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
        dummy_player.set_tempo(0.0);
        dummy_player.process(48_000., SAMPLE_RATE);
        assert_eq!(
            dummy_player.position_seconds,
            0.5 + calc_relative_progress_samples(24_000., 1.0, 2.0) / SAMPLE_RATE + 1.0
        );

        dummy_player.process(48_000., SAMPLE_RATE);
        assert_eq!(
            dummy_player.position_seconds,
            0.5 + calc_relative_progress_samples(24_000., 1.0, 2.0) / SAMPLE_RATE + 1.0
        );
    }
}
