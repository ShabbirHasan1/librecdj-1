use std::{
    collections::VecDeque,
    fmt::Display,
    ops::{Range, RangeInclusive},
};

use crate::units::RelativeSampleTime;

#[derive(Debug, PartialEq, Clone, Default)]
pub struct SpanEnd {
    time_end: RelativeSampleTime,
    value_end: f32,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ValueAt<T> {
    // TODO: Use RelativeSampleTime over usize
    Real(usize, T),
    // TODO: Use RelativeSampleTime over usize
    Interpolated(usize, T),
    NotAvailable,
}

#[derive(Debug, PartialEq, Clone, Default)]
pub struct TimedParameter<T, const SIZE: usize> {
    pub queue: VecDeque<(RelativeSampleTime, T)>,
}

pub trait TimedParameterQueueTrait<T> {
    fn queue(&self) -> &VecDeque<(RelativeSampleTime, T)>;
    fn queue_mut(&mut self) -> &mut VecDeque<(RelativeSampleTime, T)>;
}

pub trait TimedParameterTrait<T: Copy + Clone + Display>
where
    Self: TimedParameterQueueTrait<T>,
{
    fn find_closest_point<IntoTime: Into<RelativeSampleTime>>(
        &self,
        time: IntoTime,
    ) -> Result<usize, usize> {
        let time: RelativeSampleTime = time.into();
        self.queue().binary_search_by(|(t, _)| t.cmp(&time))
    }

    fn value_at<IntoTime: Into<RelativeSampleTime> + Copy>(&mut self, time: IntoTime) -> T {
        #[allow(clippy::expect_used)]
        self.value_at_option(time).expect("Is queue empty?")
    }

    fn value_at_option<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        time: IntoTime,
    ) -> Option<T> {
        match self.value_at2(time) {
            ValueAt::Real(_, value) | ValueAt::Interpolated(_, value) => Some(value),
            ValueAt::NotAvailable => None,
        }
    }

    fn interpolate(a: T, b: T, ratio: f32) -> T {
        if ratio <= 0.5 {
            a
        } else {
            b
        }
    }

    fn value_at2<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        time: IntoTime,
    ) -> ValueAt<T> {
        let time_at: RelativeSampleTime = time.into();
        match self.find_closest_point(time_at) {
            Ok(pos) => ValueAt::Real(pos, self.queue_mut()[pos].1),
            Err(insert_pos) if insert_pos == self.queue().len() && !self.queue().is_empty() => {
                // Point would be after the qeueu
                let point_before = self.queue_mut()[insert_pos - 1];
                ValueAt::Interpolated(insert_pos, point_before.1)
            }

            Err(insert_pos) if insert_pos > 0 && insert_pos != self.queue().len() => {
                // time is between two points so we can interpolate
                let point_before = self.queue_mut()[insert_pos - 1];
                let point_after = self.queue_mut()[insert_pos];

                let delta_before_after = point_after.0 - point_before.0;
                let delta_before_insert = time_at - point_before.0;
                let ratio: f32 = delta_before_insert.0 as f32 / delta_before_after.0 as f32;
                let value_interpolated = Self::interpolate(point_before.1, point_after.1, ratio);

                ValueAt::Interpolated(insert_pos, value_interpolated)
            }
            Err(pos) => ValueAt::NotAvailable,
        }
    }

    fn insert_point<IntoTime: Into<RelativeSampleTime> + Copy>(&mut self, time: IntoTime, value: T)
    where
        T: Display,
    {
        trace!("insert_point({}, {})", time.into(), value);
        self._insert_point(time, value)
    }
    fn _insert_point<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        time: IntoTime,
        value: T,
    ) {
        match self.find_closest_point(time) {
            Ok(pos) => {
                self.queue_mut()[pos].1 = value;
            }
            Err(insert_pos) => {
                if insert_pos >= self.queue().capacity() {
                    warn!(
                        "AutomaticParameter growing over initial capacity. This might cause xrun."
                    );
                }
                self.queue_mut().insert(insert_pos, (time.into(), value));
            }
        }
    }

    fn insert_interpolated_point<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        insert_time: IntoTime,
    ) -> Option<usize> {
        let insert_time: RelativeSampleTime = insert_time.into();
        match self.value_at2(insert_time) {
            ValueAt::Real(pos, _value_at) => Some(pos),
            ValueAt::Interpolated(insert_pos, value) => {
                self.queue_mut().insert(insert_pos, (insert_time, value));
                Some(insert_pos)
            }
            ValueAt::NotAvailable => None,
        }
    }

    fn insert_line<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        time: Range<IntoTime>,
        value: RangeInclusive<T>,
    ) where
        T: Display,
    {
        trace!(
            "insert_line({}..{}, {}..={})",
            std::convert::Into::<RelativeSampleTime>::into(time.start),
            std::convert::Into::<RelativeSampleTime>::into(time.end),
            value.start(),
            value.end()
        );
        self._insert_point(time.start, value.start().to_owned());
        self._insert_point(time.end, value.end().to_owned());
    }

    fn last_point(&self) -> &(RelativeSampleTime, T)
    where
        T: Display + std::fmt::Debug,
    {
        let iter = self.queue().iter();
        println!("{:?}", iter.collect::<Vec<&(RelativeSampleTime, T)>>());
        #[allow(clippy::expect_used)]
        self.queue()
            .iter()
            .last()
            .expect("Queue should not be empty")
    }
}

impl<T, const SIZE: usize> TimedParameter<T, SIZE>
where
    T: Display,
{
    pub fn new(init: T) -> Self {
        let mut result = Self::new_empty();
        result.insert_point(0, init);
        result
    }

    pub fn new_empty() -> Self {
        Self {
            queue: VecDeque::with_capacity(SIZE),
        }
    }

    pub(crate) fn find_closest_point<IntoTime: Into<RelativeSampleTime>>(
        &self,
        time: IntoTime,
    ) -> Result<usize, usize> {
        let time: RelativeSampleTime = time.into();
        self.queue.binary_search_by(|(t, _)| t.cmp(&time))
    }

    pub fn insert_point<IntoTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        time: IntoTime,
        value: T,
    ) {
        trace!("insert_point({}, {})", time.into(), value);
        match self.find_closest_point(time) {
            Ok(pos) => {
                self.queue[pos].1 = value;
            }
            Err(insert_pos) => {
                if insert_pos >= self.queue.capacity() {
                    warn!(
                        "AutomaticParameter growing over initial capacity. This might cause xrun."
                    );
                }
                self.queue.insert(insert_pos, (time.into(), value));
            }
        }
    }
}

impl<const SIZE: usize> TimedParameterTrait<f32> for TimedParameter<f32, SIZE> {
    fn interpolate(a: f32, b: f32, ratio: f32) -> f32 {
        linear_interpolation(a, b, ratio)
    }
}

impl<const SIZE: usize> TimedParameterTrait<i32> for TimedParameter<i32, SIZE> {
    fn interpolate(a: i32, b: i32, ratio: f32) -> i32 {
        linear_interpolation(a as f32, b as f32, ratio) as i32
    }
}

impl<T, const SIZE: usize> TimedParameterQueueTrait<T> for TimedParameter<T, SIZE> {
    fn queue(&self) -> &VecDeque<(RelativeSampleTime, T)> {
        &self.queue
    }
    fn queue_mut(&mut self) -> &mut VecDeque<(RelativeSampleTime, T)> {
        &mut self.queue
    }
}

impl<T, Number, const SIZE: usize> From<&[(Number, T); SIZE]> for TimedParameter<T, SIZE>
where
    T: Copy + Clone + Display,
    Number: num_traits::PrimInt + Into<RelativeSampleTime>,
{
    fn from(value: &[(Number, T); SIZE]) -> Self {
        let mut automation_parameter: TimedParameter<T, SIZE> = TimedParameter::new_empty();
        value
            .iter()
            .for_each(|v| automation_parameter.insert_point(v.0, v.1));
        automation_parameter
    }
}

pub fn linear_interpolation(point_a: f32, point_b: f32, ratio: f32) -> f32 {
    point_a * (1.0 - ratio) + (point_b * ratio)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use test_log::test;

    use crate::{
        sample_accurate::{SampleAccurateIterator, SampleAccurateTrait},
        timed_parameter::{linear_interpolation, TimedParameterTrait},
    };

    use super::TimedParameter;

    #[test]
    pub fn check_timed_parameter() {
        let mut p = TimedParameter::<f32, 8>::new(0.0);

        p.insert_line(0..12, 0.0..=1.0);
        p.insert_line(12..24, 1.0..=0.0);

        assert_eq!(
            p.queue,
            [(0.into(), 0.0), (12.into(), 1.0), (24.into(), 0.0)]
        );

        assert_eq!(p.value_at(25), 0.0);
        assert_eq!(p.value_at(24), 0.0);
        assert_eq!(p.value_at(23), linear_interpolation(1.0, 0.0, 11.0 / 12.0));
    }

    #[test]
    pub fn check_timed_parameter_bug_no1() {
        let mut p = TimedParameter::<_, 8>::new(0.0);
        p.insert_point(23, 1.0);
        p.advance_until(100);
        assert_eq!(p.value_at(0), 1.0);
        assert_eq!(p.value_at(200), 1.0);
    }
    #[test]
    fn check_sample_accurate_timed_parameter() {
        // Case 1
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.front_time(), Some(1.into()));
        parameter_a.advance_until(4);
        assert_eq!(parameter_a.queue, vec![(0.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 2
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.front_time(), Some(1.into()));
        parameter_a.advance_until(1);
        assert_eq!(parameter_a.queue, vec![(0.into(), 0.0), (3.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 3
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(0, 42.0);

        assert_eq!(parameter_a.front_time(), Some(0.into()));
        parameter_a.advance_until(100);
        assert_eq!(parameter_a.queue, vec![(0.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 4
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(0, 42.0);
        parameter_a.insert_point(1, 44.0);
        parameter_a.insert_point(12, 300.0);
        parameter_a.insert_point(100, 12.0);

        assert_eq!(parameter_a.front_time(), Some(0.into()));
        parameter_a.advance_until(102);
        assert_eq!(parameter_a.queue, vec![(0.into(), 12.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 5
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(0, 42.0);
        parameter_a.insert_point(1, 44.0);
        parameter_a.insert_point(12, 300.0);
        parameter_a.insert_point(100, 12.0);

        assert_eq!(parameter_a.front_time(), Some(0.into()));
        parameter_a.advance_until(1);
        assert_eq!(
            parameter_a.queue,
            vec![(0.into(), 44.0), (11.into(), 300.0), (99.into(), 12.0)]
        );
        parameter_a.advance_until(1);
        assert_eq!(
            parameter_a.queue,
            vec![
                (0.into(), linear_interpolation(44.0, 300.0, 1.0 / 11.0)),
                (10.into(), 300.0),
                (98.into(), 12.0)
            ]
        );
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 6
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_line(0..1440, 0.0..=1.0);
        assert_eq!(parameter_a.value_at_option(0), Some(0.0));

        assert_eq!(parameter_a.next_time_after(0), Some(1440.into()));
        parameter_a.advance_until(1024);
        assert_eq!(
            parameter_a.value_at_option(0),
            Some(linear_interpolation(0.0, 1.0, 1024.0 / 1440.0))
        );

        assert_eq!(parameter_a.next_time_after(0), Some(416.into()));
        parameter_a.advance_until(416);
        assert_eq!(parameter_a.value_at_option(0), Some(1.0));
        assert_eq!(parameter_a.queue, vec![(0.into(), 1.0)]);
    }

    #[test]
    fn check_sample_accurate_next_time_after_timed_parameter() {
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.next_time_after(0), Some(1.into()));
        assert_eq!(parameter_a.next_time_after(1), Some(4.into()));
        assert_eq!(parameter_a.next_time_after(4), None);
        assert_eq!(parameter_a.next_time_after(12), None);
    }

    #[test]
    fn check_sample_accurate_iterator_timed_parameter() {
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(
            SampleAccurateIterator::new(12.into())
                .collect(|time| parameter_a.next_time_after(time)),
            vec![0.into()..1.into(), 1.into()..4.into(), 4.into()..12.into()]
        );
    }
}
