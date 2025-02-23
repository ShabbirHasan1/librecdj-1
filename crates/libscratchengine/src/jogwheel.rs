use crate::filter::LowPass;

pub struct Jogwheel {
    rpm: f32,
    intervals_per_round: usize,

    filter: LowPass,

    received_tick: bool,
    is_scratching: bool,
    last_tempo: f32,

    interval_collector: f64,
}

impl Jogwheel {
    pub fn new(intervals_per_round: usize, rpm: f32) -> Self {
        Self {
            intervals_per_round,
            rpm,

            filter: LowPass::new(0.8),

            received_tick: false,
            is_scratching: false,
            last_tempo: 0.0,
            interval_collector: 0.0,
        }
    }

    pub fn set_scratching(&mut self, is_scratching: bool) {
        self.is_scratching = is_scratching;
        self.received_tick = true;
    }

    pub fn scratching(&self) -> bool {
        self.is_scratching
    }

    pub fn tick(&mut self, _time: u32, interval: i32) {
        self.interval_collector += self.filter.insert(interval as f64);
        self.received_tick = true;
    }

    /// Return the relative tempo change
    pub fn process(&mut self, sample_rate: f64, frame_size: usize) -> Option<f32> {
        if self.received_tick {
            self.received_tick = false;

            let intervals_per_second_for_tempo_one =
                (self.intervals_per_round as f32 * self.rpm as f32) / 60.;
            let frame_size_seconds = frame_size as f64 / sample_rate;

            // // let tempo = self.interval_collector as f32
            //     * (intervals_per_second_for_tempo_one * frame_size_seconds as f32);
            let tempo = (self.interval_collector / frame_size_seconds) as f32
                * (1. / intervals_per_second_for_tempo_one);

            self.last_tempo = tempo;
            self.interval_collector = 0.;

            Some(tempo)
        } else if self.last_tempo != 0.0 {
            let tempo = 0.0;

            self.last_tempo = tempo;
            self.interval_collector = 0.;
            Some(tempo)
        } else {
            None
        }
    }
}
