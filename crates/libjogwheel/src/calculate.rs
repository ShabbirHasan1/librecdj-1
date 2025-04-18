//! This module contains most of the math needed for libjogwheel
//!

use tracing::trace;

pub fn calc_position_seconds_to_position_rounds(
    position_seconds: f64,
    rounds_per_minute: f64,
) -> f64 {
    let rounds_per_second = calc_rounds_per_second(rounds_per_minute);
    position_seconds * rounds_per_second
}

pub fn calc_position_seconds_to_jogwheel_interval(
    position_seconds: f64,
    rounds_per_minute: f64,
    intervals_per_round: f64,
) -> f64 {
    let position_rounds =
        calc_position_seconds_to_position_rounds(position_seconds, rounds_per_minute);
    position_rounds * intervals_per_round
}

pub fn calc_position_seconds_to_jogwheel_angle(
    position_seconds: f64,
    rounds_per_minute: f64,
    intervals_per_round: f64,
) -> f64 {
    calc_position_seconds_to_jogwheel_interval(
        position_seconds,
        rounds_per_minute,
        intervals_per_round,
    ) / intervals_per_round
        * 360.0
}

pub fn calc_rounds_per_second(rounds_per_minute: f64) -> f64 {
    rounds_per_minute / 60.
}

pub fn calc_intervals_per_minute(rounds_per_minute: f64, intervals_per_round: f64) -> f64 {
    rounds_per_minute * intervals_per_round
}

pub fn calc_position_interval_to_jogwheel_rounds(
    position_interval: f64,
    intervals_per_round: f64,
) -> f64 {
    position_interval / intervals_per_round
}

pub fn calc_interval_to_seconds(
    interval: f64,
    rounds_per_minute: f64,
    intervals_per_round: f64,
) -> f64 {
    let intervals_per_minute = calc_intervals_per_minute(rounds_per_minute, intervals_per_round);
    interval * (intervals_per_minute / 60.)
}

pub fn calc_samples_to_seconds(samples: f64, sample_rate: f64) -> f64 {
    samples / sample_rate
}

pub fn calc_seconds_to_samples(seconds: f64, sample_rate: f64) -> f64 {
    seconds * sample_rate
}

pub fn calc_position_interval_to_position_seconds(
    position_interval: f64,
    intervals_per_round: f64,
    rounds_per_minute: f64,
) -> f64 {
    let rounds_per_second = calc_rounds_per_second(rounds_per_minute);
    calc_position_interval_to_jogwheel_rounds(position_interval, intervals_per_round)
        / rounds_per_second
}

/// Calculate the theoretical advancement (in samples) of the Player
/// 3
///
/// * `fs_frame_size_samples`*(FS)*
/// * `a_start_tempo` - (a)
/// * `b_end_tempo` - (b)
///
///
/// ## Creating the integration:
/// tempo of player in a slice from 0 to the slice.length at time t $ tempo(t) = (a - b)/F dot t + a $
/// $ #sym.integral^F_0 a dot x + c dif x $
/// $ arrow a dot #sym.integral^F_0 x + c dif x $
/// $ arrow a dot #sym.integral^F_0 x dif x  + c dot x $
/// $ arrow a dot 1/2 dot x^2  + c dot x $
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

/// Calculte how many intervals per second a jogwheel need to yield to get
/// a paused track to tempo 1.0
#[deprecated]
pub fn calc_intervals_per_seconds_for_tempo_one(
    intervals_per_round: f64,
    rounds_per_minute: f64,
) -> f64 {
    let intervals_per_minute_for_tempo_one = intervals_per_round * rounds_per_minute;
    intervals_per_minute_for_tempo_one / 60.
}

pub fn calc_angle_per_second_for_tempo_one(rounds_per_minute: f64) -> f64 {
    (rounds_per_minute / 60.) * 360.
}

pub fn calc_tempo_for_interval(
    interval: f64,
    start_tempo: f64,
    rounds_per_minute: f64,
    intervals_per_round: f64,
    chunk_length_samples: f64,
    sample_rate: f64,
) -> f64 {
    trace!("calc_tempo_for_interval(interval={interval}, start_tempo={start_tempo}, rounds_per_minute={rounds_per_minute}, intervals_per_round={intervals_per_round}, chunk_length_samples={chunk_length_samples}, sample_rate={sample_rate})");
    3. * start_tempo
        - ((interval * rounds_per_minute * intervals_per_round)
            / (30. * chunk_length_samples * sample_rate))
}

#[cfg(test)]
mod test {
    use crate::calculate::{
        calc_angle_per_second_for_tempo_one, calc_intervals_per_seconds_for_tempo_one,
        calc_relative_progress_samples, calc_samples_to_seconds, calc_seconds_to_samples,
        calc_tempo_for_interval,
    };
    use crate::dummy_player::DummyPlayer;

    use super::{
        calc_position_interval_to_position_seconds, calc_position_seconds_to_jogwheel_interval,
    };

    use pretty_assertions::assert_eq;
    use test_log::test;

    #[test]
    pub fn test_calc_position_interval_to_position_seconds() {
        let test_case = |t, rpm, ipr| {
            assert_eq!(
                calc_position_interval_to_position_seconds(rpm * ipr * t, ipr, rpm),
                60.0 * t
            )
        };

        const RPM_33: f64 = 33. + 1. / 3.;
        const INTERVALS_PER_ROUND: f64 = 2048.;

        test_case(0.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(0.5, RPM_33, INTERVALS_PER_ROUND);
        test_case(1.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(2.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(3.5, RPM_33, INTERVALS_PER_ROUND);
    }

    #[test]
    pub fn test_calc_position_seconds_to_jogwheel_interval() {
        let test_case = |t, rpm, ipr| {
            assert_eq!(
                calc_position_seconds_to_jogwheel_interval(60.0 * t, rpm, ipr),
                rpm * ipr * t
            )
        };

        const RPM_33: f64 = 33. + 1. / 3.;
        const INTERVALS_PER_ROUND: f64 = 2048.;

        test_case(0.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(0.5, RPM_33, INTERVALS_PER_ROUND);
        test_case(1.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(2.0, RPM_33, INTERVALS_PER_ROUND);
        test_case(3.5, RPM_33, INTERVALS_PER_ROUND);
    }

    #[test]
    pub fn test_calc_samples_to_seconds() {
        let test_case =
            |samples, rate, result| assert_eq!(calc_samples_to_seconds(samples, rate), result);

        test_case(48_000.0, 48_000.0, 1.0);
        test_case(24_000.0, 48_000.0, 0.5);
        test_case(1., 48_000.0, 1.0 / 48_000.);
    }

    #[test]
    pub fn test_calc_seconds_to_samples() {
        let test_case =
            |samples, rate, result| assert_eq!(calc_seconds_to_samples(samples, rate), result);

        test_case(1.0, 48_000., 48_000.);
        test_case(2.0, 48_000., 96_000.);
        test_case(0.5, 48_000., 24_000.);
        test_case(0.02, 48_000., 960.);
    }

    #[test]
    fn test_calc_relative_progress_samples() {
        assert_eq!(calc_relative_progress_samples(48_000., 1.0, 1.0), 48_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.5, 0.5), 24_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.75, 0.75), 36_000.);
        assert_eq!(calc_relative_progress_samples(48_000., 0.0, 1.0), 24_000.);
    }

    #[test]
    fn test_calc_intervals_per_seconds_for_tempo_one() {
        let test_case = |ipr, rpm, result| {
            assert_eq!(calc_intervals_per_seconds_for_tempo_one(ipr, rpm), result)
        };
        test_case(2048., 33. + 1. / 3., 1137.7777777777778);
    }

    #[test]
    fn test_calc_angle_per_second_for_tempo_one() {
        let test_case = |rpm, result| assert_eq!(calc_angle_per_second_for_tempo_one(rpm), result);

        test_case(33. + 1. / 3., ((33.0 + 1. / 3.) * 360.) / 60.);
    }

    #[test]
    fn test_calc_tempo_for_interval() {
        const INTERVALS_PER_ROUND: f64 = 2048.0;
        const ROUNDS_PER_MINUTE: f64 = 33. + 1. / 3.;
        const SAMPLE_RATE: f64 = 48_000.;
        let test_case = |intervals_per_round,
                         rounds_per_minute,
                         sample_rate,
                         interval,
                         start_tempo,
                         chunk_length_samples,
                         result| {
            let mut dummy_player = DummyPlayer::new(calc_tempo_for_interval(
                interval,
                start_tempo,
                rounds_per_minute,
                intervals_per_round,
                chunk_length_samples,
                sample_rate,
            ));

            dummy_player.process(chunk_length_samples, SAMPLE_RATE);

            assert_eq!(dummy_player.position_seconds, result);
        };
        test_case(
            INTERVALS_PER_ROUND,
            ROUNDS_PER_MINUTE,
            SAMPLE_RATE,
            60.0,
            1.0,
            60.0 * SAMPLE_RATE,
            60.0 * SAMPLE_RATE,
        );
    }
}
