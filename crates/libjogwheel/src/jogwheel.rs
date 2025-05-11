use std::{convert::Into, ops::Neg};

use crate::{
    calculate::{
        calc_angle_per_second_for_tempo_one, calc_interval_per_second_for_tempo_one,
        calc_seconds_to_samples, calc_tempo,
    },
    filter::LowPass,
};
use libsampleaccurate::{
    sample_accurate::SampleAccurateTrait,
    timed_parameter::{TimedParameter, TimedParameterTrait},
    units::RelativeSampleTime,
};
use tracing::{trace, warn};

const FILTER_DECAY: f64 = 0.8;
const TIMED_PARAMETER_SIZE: usize = 8;
const MAX_TIME_BETWEEN_JOGWHEEL_INTERVALS_SECONDS: f32 = 0.02;

#[derive(Default, Clone, Copy, Debug)]
pub enum JogwheelState {
    #[default]
    Stopped,
    Rotating {
        last_interval: i64,
    },
}

impl JogwheelState {
    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime>>(
        &mut self,
        advance_time: IntoRelativeSampleTime,
    ) {
        let advance_time: RelativeSampleTime = advance_time.into();
        match self {
            JogwheelState::Stopped => (),
            JogwheelState::Rotating {
                ref mut last_interval,
            } => {
                *last_interval -= Into::<i64>::into(advance_time);
            }
        }
    }
}

pub struct Jogwheel {
    state: JogwheelState,

    rpm: f32,
    intervals_per_round: usize,
    sample_rate: u32,

    filter: LowPass,

    is_scratching: bool,

    pub timed_tempo: TimedParameter<f32, TIMED_PARAMETER_SIZE>,
}

impl Jogwheel {
    pub fn new(intervals_per_round: f64, rpm: f64) -> Self {
        Self {
            state: JogwheelState::Stopped,

            intervals_per_round: intervals_per_round as usize,
            rpm: rpm as f32,
            sample_rate: 48_000,

            filter: LowPass::new(FILTER_DECAY),

            is_scratching: false,

            timed_tempo: TimedParameter::new(0.0),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate;
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn set_scratching(&mut self, is_scratching: bool) {
        self.is_scratching = is_scratching;
    }

    pub fn scratching(&self) -> bool {
        self.is_scratching
    }
    pub fn interval(&mut self, time: u32, interval: i32) {
        // let interval = self.filter.insert(interval as f64) as i32;
        self.interval_unfiltered(time, interval);
    }

    /// Insert an interval value
    pub fn interval_unfiltered(&mut self, time: u32, interval: i32) {
        let last_interval = self.timed_tempo.last_point().to_owned();
        trace!("interval_unfiltered({time}, {interval})");

        match self.state {
            JogwheelState::Stopped => {
                // println!(
                //     "max_time_between_intervals_as_samples={} sample_rate={}",
                //     self.max_time_between_intervals_as_samples() as f32,
                //     self.sample_rate() as f32
                // );

                let frame_size_samples = self.max_samples_between_intervals();
                // println!("frame_size_seconds={frame_size_seconds}");
                let (tempo_interval_samples, tempo_end) =
                    self.calculate_tempo(interval as f64, 0.0, frame_size_samples as f64);
                // TODO: Use x
                println!("stopped tempo_end={tempo_end}");

                // trace!(
                //     "insert_line({}..{}, {}..={})",
                //     time_delayed,
                //     time_delayed + self.max_time_between_intervals_as_samples(),
                //     0.0,
                //     tempo
                // );
                let time_start = time + self.max_samples_between_intervals();
                let time_end = time_start + tempo_interval_samples as u32;

                if time_end < last_interval.0.into() {
                    warn!("Tried inserting a timed interval earlier then what we have in the queue. time_end={} last_time={}", time_end, last_interval.0.0);
                    panic!();
                }
                self.timed_tempo
                    .insert_line(time_start..time_end, 0.0..=tempo_end as f32);
                self.state = JogwheelState::Rotating {
                    last_interval: time.into(),
                }
            }
            JogwheelState::Rotating {
                last_interval: last_jogwheel_interval,
            } => {
                let samples_between_intervals: u32 =
                    (time as i64 - last_jogwheel_interval).unsigned_abs() as u32;

                // println!("rotationg check samples_between_intervals={samples_between_intervals} time={time} last_interval={last_interval}");
                // TODO: We had a return here in case of check erroring, why?
                self.check(samples_between_intervals).ok();

                let start_tempo = self.timed_tempo.last_point().1;
                let (tempo_interval_samples, tempo_end) = self.calculate_tempo(
                    interval as f64,
                    start_tempo as f64,
                    samples_between_intervals as f64,
                );
                // TODO: Use x

                // if tempo.is_nan() || tempo.is_infinite() {
                //     panic!();
                // }
                let time_end =
                    time + self.max_samples_between_intervals() + tempo_interval_samples as u32;
                if time_end < last_interval.0.into() {
                    warn!("Tried inserting a timed interval earlier then what we have in the queue. time_end={} last_time={}", time_end, last_interval.0.0);
                    panic!();
                }

                self.timed_tempo.insert_point(time_end, tempo_end as f32);
                // trace!(
                //     "insert_point({}, {})",
                //     time_delayed + self.max_time_between_intervals_as_samples(),
                //     tempo
                // );
                println!(
                    "rotating tempo_end={tempo_end} samples_between_intervals={samples_between_intervals}"
                );

                self.state = JogwheelState::Rotating {
                    last_interval: time.into(),
                }
            }
        }
    }

    // Make sure we are not waiting for a new interval longer then [`MAX_TIME_BETWHEEN_JOGWHEEL_INTERVALS_MS`]
    pub fn check(&mut self, time: u32) -> Result<(), ()> {
        if let JogwheelState::Rotating { last_interval } = &self.state {
            let samples_between: u32 = (time as i64 - last_interval.neg()) as u32;
            let seconds_between = samples_between as f32 / self.sample_rate() as f32 / 1000.;

            if seconds_between > MAX_TIME_BETWEEN_JOGWHEEL_INTERVALS_SECONDS {
                println!("to be stopped tempo=0.0");
                // println!(
                //     "time={time} max_time_between_intervals_as_samples={}",
                //     self.max_time_between_intervals_as_samples()
                // );
                self.filter.insert(0.0);
                self.timed_tempo
                    .insert_point(time + self.max_samples_between_intervals(), 0.0);
                self.state = JogwheelState::Stopped;
                return Err(());
            }
        }
        Ok(())
    }

    pub fn max_samples_between_intervals(&self) -> u32 {
        calc_seconds_to_samples(
            MAX_TIME_BETWEEN_JOGWHEEL_INTERVALS_SECONDS as f64,
            self.sample_rate() as f64,
        ) as u32
    }

    pub fn intervals_per_second_for_tempo_one(&self) -> f32 {
        calc_interval_per_second_for_tempo_one(self.rpm as f64, self.intervals_per_round as f64)
            as f32
    }

    pub fn calculate_tempo(
        &self,
        interval: f64,
        start_tempo: f64,
        chunk_samples: f64,
    ) -> (f64, f64) {
        calc_tempo(
            interval,
            start_tempo,
            self.rpm as f64,
            self.intervals_per_round as f64,
            chunk_samples,
            self.sample_rate as f64,
        )
    }
}

impl SampleAccurateTrait for Jogwheel {
    fn front_time(&self) -> Option<RelativeSampleTime> {
        self.timed_tempo.front_time()
    }

    fn next_time_after<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &self,
        time: IntoRelativeSampleTime,
    ) -> Option<RelativeSampleTime> {
        self.timed_tempo.next_time_after(time)
    }

    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        advance_until: IntoRelativeSampleTime,
    ) {
        // println!(
        //     "advance_until={}",
        //     Into::<u32>::into(Into::<RelativeSampleTime>::into(advance_until))
        // );
        self.timed_tempo.advance_until(advance_until);
        self.state.advance_until(advance_until);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        calculate::calc_position_interval_to_position_seconds, dummy_player::DummyPlayer,
        ROUNDS_PER_MINUTE,
    };

    use super::*;
    use libsampleaccurate::sample_accurate::SampleAccurateIterator;
    use test_log::test;

    #[test]
    fn test_jogwheel() {
        const ROUNDS_PER_MINUTE: f64 = 33. + 1. / 3.;
        const INTERVALS_PER_ROUND: f64 = 2048.;
        const SAMPLE_RATE_OUT: u32 = 48_000;
        let mut dummy_player = DummyPlayer::new(0.0);
        let mut jogwheel = Jogwheel::new(INTERVALS_PER_ROUND, ROUNDS_PER_MINUTE);
        jogwheel.set_sample_rate(SAMPLE_RATE_OUT);
        jogwheel.interval(12, 1);
        jogwheel.interval(14, 2);
        jogwheel.interval(16, 3);
        jogwheel.interval(18, 2);
        jogwheel.interval(19, 1);

        let frame_size = 48_000;
        jogwheel.check(frame_size).expect("Should be ok");

        let mut span_iterator = SampleAccurateIterator::new(frame_size.into());
        while let Some(span) = span_iterator.next2(&jogwheel) {
            let chunk_size: u32 = Into::<u32>::into(span.end) - Into::<u32>::into(span.start);
            let tempo = jogwheel.timed_tempo.value_at(span.end) as f64;
            println!("{}..{} tempo={}", span.start, span.end, tempo);
            dummy_player.set_tempo(tempo);
            dummy_player.process(chunk_size as f64, SAMPLE_RATE_OUT as f64);
        }
        jogwheel.advance_until(frame_size);

        assert_eq!(
            dummy_player.position_seconds,
            calc_position_interval_to_position_seconds(9.0, INTERVALS_PER_ROUND, ROUNDS_PER_MINUTE)
        );
    }
}
