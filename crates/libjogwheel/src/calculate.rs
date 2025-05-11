//! This module contains most of the math needed for libjogwheel
//!

use std::ops::Neg;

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

pub fn calc_position_interval_to_jogwheel_angle(
    position_interval: f64,
    intervals_per_round: f64,
) -> f64 {
    (position_interval / intervals_per_round) * 360.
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
pub fn calc_angle_per_seconds_from_position_interval(
    position_interval: f64,
    intervals_per_round: f64,
    interval_len_samples: f64,
    sample_rate: f64,
) -> f64 {
    let angle = calc_position_interval_to_jogwheel_angle(position_interval, intervals_per_round);
    angle * (sample_rate / interval_len_samples)
}

pub fn calc_tempo_from_angle_per_seconds(angle_per_seconds: f64, rounds_per_minute: f64) -> f64 {
    angle_per_seconds / calc_angle_per_second_for_tempo_one(rounds_per_minute)
}

pub fn calc_tempo_angle_per_second(
    position_interval: f64,
    tempo_start_angle_per_second: f64,
    intervals_per_round: f64,
    interval_len_samples: f64,
    sample_rate: f64,
) -> f64 {
    println!("position_interval={position_interval}");
    let angle = calc_position_interval_to_jogwheel_angle(position_interval, intervals_per_round);
    println!("angle={angle}");
    println!("interval_len_samples={interval_len_samples}");
    let interval_len_seconds = interval_len_samples / sample_rate;
    println!("interval_len_seconds={interval_len_seconds}");
    let d = interval_len_seconds;
    println!("tempo_start_angle_per_second={tempo_start_angle_per_second}");
    let tempo_end_angle_per_second = ((angle - tempo_start_angle_per_second) / d.powi(2)) * 2. * d
        + tempo_start_angle_per_second;
    println!("tempo_end_angle_per_second={tempo_end_angle_per_second}");
    tempo_end_angle_per_second
}

pub fn calc_tempo(
    position_interval: f64,
    tempo_start: f64,
    rounds_per_minute: f64,
    intervals_per_round: f64,
    interval_len_samples: f64,
    sample_rate: f64,
) -> (f64, f64) {
    let angle_per_second_for_tempo_one = calc_angle_per_second_for_tempo_one(rounds_per_minute);
    println!("angle_per_second_for_tempo_one={angle_per_second_for_tempo_one}");
    let tempo_start_angle_per_second = tempo_start * angle_per_second_for_tempo_one;
    println!("tempo_start_angle_per_second={tempo_start_angle_per_second}");
    let tempo_angle_per_second = calc_tempo_angle_per_second(
        position_interval,
        tempo_start_angle_per_second,
        intervals_per_round,
        interval_len_samples,
        sample_rate,
    );
    println!("tempo_angle_per_second={tempo_angle_per_second}");

    let result = tempo_angle_per_second / angle_per_second_for_tempo_one;

    // Sometimes the solution for $integral_0^d f(X) \dx = "angle"$ gives us not
    // the result we want. This happens if f(x) $forall 0<= x <=d$ has values
    // greater and smaller zero, or said differently, the resulting tempo curve
    // crosses 0 and  thus would result in direction changing ($>0$ means
    // forward playback, $<0$ backwards and $0$ stop).
    if result.signum() != position_interval.signum() {
        let position_angle =
            calc_position_interval_to_jogwheel_angle(position_interval, intervals_per_round);
        let x = (tempo_start.neg() * interval_len_samples.powi(2))
            / ((position_angle - tempo_start * interval_len_samples) * 2.);
        return (x, 0.0);
    }

    (interval_len_samples, result)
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

pub fn calc_angle_per_second_for_tempo_one(rounds_per_minute: f64) -> f64 {
    (rounds_per_minute / 60.) * 360.
}

pub fn calc_interval_per_second_for_tempo_one(
    rounds_per_minute: f64,
    intervals_per_round: f64,
) -> f64 {
    calc_angle_per_second_for_tempo_one(rounds_per_minute) * (intervals_per_round / 360.)
}

#[cfg(test)]
mod test {
    use crate::calculate::{
        calc_angle_per_second_for_tempo_one, calc_angle_per_seconds_from_position_interval,
        calc_position_interval_to_jogwheel_angle, calc_position_interval_to_jogwheel_rounds,
        calc_relative_progress_samples, calc_samples_to_seconds, calc_seconds_to_samples,
        calc_tempo, calc_tempo_angle_per_second, calc_tempo_from_angle_per_seconds,
    };
    use crate::dummy_player::DummyPlayer;
    use crate::{INTERVALS_PER_ROUND, ROUNDS_PER_MINUTE};

    use super::{
        calc_position_interval_to_position_seconds, calc_position_seconds_to_jogwheel_interval,
    };

    use approx::{abs_diff_eq, relative_eq};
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
    pub fn test_calc_position_interval_to_jogwheel_angle() {
        let test_case = |interval, assert_rounds, ipr| {
            assert_eq!(
                calc_position_interval_to_jogwheel_angle(interval, ipr),
                assert_rounds
            )
        };

        const INTERVALS_PER_ROUND: f64 = 2048.;

        test_case(0., 0., INTERVALS_PER_ROUND);
        test_case(2048., 360., INTERVALS_PER_ROUND);
        test_case(1024., 180., INTERVALS_PER_ROUND);
        test_case(4096., 720., INTERVALS_PER_ROUND);
        test_case(12., 2.109375, INTERVALS_PER_ROUND);
    }

    #[test]
    pub fn test_calc_position_interval_to_jogwheel_rounds() {
        let test_case = |interval, assert_rounds, ipr| {
            assert_eq!(
                calc_position_interval_to_jogwheel_rounds(interval, ipr),
                assert_rounds
            )
        };

        const INTERVALS_PER_ROUND: f64 = 2048.;

        test_case(0., 0., INTERVALS_PER_ROUND);
        test_case(2048., 1.0, INTERVALS_PER_ROUND);
        test_case(1024., 0.5, INTERVALS_PER_ROUND);
        test_case(4096., 2., INTERVALS_PER_ROUND);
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
    fn test_calc_angle_per_second_for_tempo_one() {
        let test_case = |rpm, result| assert_eq!(calc_angle_per_second_for_tempo_one(rpm), result);

        const RPM: f64 = 33. + 1. / 3.;

        test_case(RPM, 200.);
    }
    #[test]
    fn test_calc_tempo_from_angle_per_seconds() {
        let test_case = |angle_per_seconds, rounds_per_minute, assert_tempo| {
            assert_eq!(
                calc_tempo_from_angle_per_seconds(angle_per_seconds, rounds_per_minute),
                assert_tempo
            )
        };

        const RPM: f64 = 33. + 1. / 3.;

        test_case((360. * RPM) / 60., RPM, 1.0);
        test_case((360. * RPM * 0.5) / 60., RPM, 0.5);
        test_case((360. * RPM * 0.25) / 60., RPM, 0.25);
        test_case(0., RPM, 0.);
        test_case((360. * RPM * 2.) / 60., RPM, 2.);
    }
    #[test]
    fn test_calc_tempo_angle_per_second() {
        fn test_case(
            position_interval: f64,
            tempo_start_angle_per_second: f64,
            intervals_per_round: f64,
            interval_len_samples: f64,
            sample_rate: f64,
            assert: f64,
        ) {
            assert_eq!(
                calc_tempo_angle_per_second(
                    position_interval,
                    tempo_start_angle_per_second,
                    intervals_per_round,
                    interval_len_samples,
                    sample_rate,
                ),
                assert
            );
        };
        const SAMPLE_RATE: f64 = 48_000.;
        const INTERVALS_PER_ROUND: f64 = 2048.;
        const ROUNDS_PER_MINUTE: f64 = 33. + 1. / 3.;
        let x: f64 = calc_angle_per_second_for_tempo_one(ROUNDS_PER_MINUTE);

        println!("test case 1");
        test_case(
            (INTERVALS_PER_ROUND * ROUNDS_PER_MINUTE) / 60.,
            1.0 * x,
            INTERVALS_PER_ROUND,
            SAMPLE_RATE * 1.,
            SAMPLE_RATE,
            1.0 * x,
        );

        println!("test case 2");
        test_case(
            0.,
            0. * x,
            INTERVALS_PER_ROUND,
            SAMPLE_RATE * 1.,
            SAMPLE_RATE,
            0. * x,
        );

        println!("\r\ntest case 3\r\n");
        test_case(
            (INTERVALS_PER_ROUND * ROUNDS_PER_MINUTE) / 60. / 2.,
            1.0 * x,
            INTERVALS_PER_ROUND,
            SAMPLE_RATE * 1.,
            SAMPLE_RATE,
            0.5 * x,
        );
    }

    #[test]
    fn test_calc_tempo() {
        let test_case = |name: &str,
                         position_interval,
                         assert: (f64, f64),
                         tempo_start,
                         rounds_per_minute,
                         intervals_per_round,
                         interval_len_samples,
                         sample_rate| {
            println!("");
            println!("test case {name}");
            println!("---------");

            let result = calc_tempo(
                position_interval,
                tempo_start,
                rounds_per_minute,
                intervals_per_round,
                interval_len_samples,
                sample_rate,
            );
            assert_eq!(result, assert);
        };

        const RPM: f64 = 33. + 1. / 3.;
        const IPR: f64 = 2048.;
        const SAMPLE_RATE: f64 = 48_000.;

        test_case(
            "#1",
            (2048. * RPM) / 60.,
            (SAMPLE_RATE, 1.0),
            1.0,
            RPM,
            IPR,
            SAMPLE_RATE,
            SAMPLE_RATE,
        );
        test_case(
            "#2",
            (2048. * RPM) / 60. / 2.,
            (SAMPLE_RATE, 1.0),
            0.0,
            RPM,
            IPR,
            SAMPLE_RATE,
            SAMPLE_RATE,
        );
        test_case(
            "#3",
            (2048. * RPM) / 60. / 20.,
            (24005.001041883726, 0.0),
            1.0,
            RPM,
            IPR,
            SAMPLE_RATE,
            SAMPLE_RATE,
        );
        // test_case(
        //     "#4",
        //     (2048. * RPM) / 60. / 0.75,
        //     0.5,
        //     1.0,
        //     RPM,
        //     IPR,
        //     SAMPLE_RATE,
        //     SAMPLE_RATE,
        // );
        // test_case(
        //     "#5",
        //     (2048. * RPM * 0.5) / 60.,
        //     0.5,
        //     0.5,
        //     RPM,
        //     IPR,
        //     SAMPLE_RATE,
        //     SAMPLE_RATE,
        // );
        // test_case(
        //     "#6",
        //     (2048. * RPM * 2.0) / 60.,
        //     2.0,
        //     2.0,
        //     RPM,
        //     IPR,
        //     SAMPLE_RATE,
        //     SAMPLE_RATE,
        // );
        // test_case(
        //     "#7",
        //     (2048. * RPM * 2.0) / 120.,
        //     2.0,
        //     0.,
        //     RPM,
        //     IPR,
        //     SAMPLE_RATE / 2.,
        //     SAMPLE_RATE,
        // );
        // test_case("#8", 0., 0., 0., RPM, IPR, SAMPLE_RATE, SAMPLE_RATE);
    }

    #[test]
    fn test_calc_angle_per_seconds_from_position_interval() {
        let test_case = |position_interval: f64,
                         assert_angle_per_second: f64,
                         intervals_per_round: f64,
                         interval_len_samples: f64,
                         sample_rate: f64| {
            assert_eq!(
                calc_angle_per_seconds_from_position_interval(
                    position_interval,
                    intervals_per_round,
                    interval_len_samples,
                    sample_rate,
                ),
                assert_angle_per_second
            )
        };

        const IPR: f64 = 2048.;
        const SAMPLE_RATE: f64 = 48_000.;

        // test_case(12., 200., IPR, 12., SAMPLE_RATE);
        test_case(2048., 360., IPR, SAMPLE_RATE, SAMPLE_RATE);
        test_case(1024., 180., IPR, SAMPLE_RATE, SAMPLE_RATE);
        test_case(0., 0., IPR, SAMPLE_RATE, SAMPLE_RATE);
        test_case(
            (2048. * (33. + 1. / 3.)) / 60.,
            200.,
            IPR,
            SAMPLE_RATE,
            SAMPLE_RATE,
        );
    }
}
