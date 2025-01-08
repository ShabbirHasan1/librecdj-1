use std::{
    borrow::Borrow,
    collections::VecDeque,
    ops::{Range, RangeBounds, RangeInclusive},
};

use crate::RelativeSampleTime;

#[derive(Debug, PartialEq, Clone, Default)]
pub struct SpanEnd {
    time_end: RelativeSampleTime,
    value_end: f32,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ValueAt<T> {
    Real(usize, T),
    Interpolated(usize, T),
    NotAvailable,
}

#[derive(Debug, PartialEq, Clone, Default)]
pub struct AutomationParameter<T> {
    pub queue: VecDeque<(RelativeSampleTime, T)>,
}

pub trait AutomationParameterQueueTrait<T> {
    fn queue(&self) -> &VecDeque<(RelativeSampleTime, T)>;
    fn queue_mut(&mut self) -> &mut VecDeque<(RelativeSampleTime, T)>;
}

pub trait AutomationParameterTrait<T: Copy + Clone>
where
    Self: AutomationParameterQueueTrait<T>,
{
    fn find_closest_point<IntoTime: Into<RelativeSampleTime>>(
        &self,
        time: IntoTime,
    ) -> Result<usize, usize> {
        let time: RelativeSampleTime = time.into();
        self.queue().binary_search_by(|(t, _)| t.cmp(&time))
    }

    fn value_at<IntoTime: Into<RelativeSampleTime> + Copy>(&mut self, time: IntoTime) -> Option<T> {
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
            Err(insert_pos) if insert_pos == self.queue().len() => {
                // Point would be after the qeueu
                let point_before = self.queue_mut()[insert_pos - 1];
                ValueAt::Interpolated(insert_pos, point_before.1)
            }

            Err(insert_pos) if insert_pos > 0 && insert_pos != self.queue().len() => {
                // time is between two points so we can interpolate
                let point_before = self.queue_mut()[insert_pos - 1];
                let point_after = self.queue_mut()[insert_pos];

                println!("insert_pos={insert_pos} len={}", self.queue().len());

                let delta_before_after = point_after.0 - point_before.0;
                let delta_before_insert = time_at - point_before.0;
                let ratio: f32 = delta_before_insert.0 as f32 / delta_before_after.0 as f32;
                let value_interpolated = Self::interpolate(point_before.1, point_after.1, ratio);

                ValueAt::Interpolated(insert_pos, value_interpolated)
            }
            Err(pos) => {
                // queue is empty so we can't know
                ValueAt::NotAvailable
            }
        }
    }

    fn insert_point<IntoTime: Into<RelativeSampleTime> + Copy>(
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
            ValueAt::Real(_pos, _value_at) => None,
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
    ) {
        self.insert_point(time.start, value.start().to_owned());
        self.insert_point(time.end, value.end().to_owned());
    }

    fn advance_by<IntoTime: Into<RelativeSampleTime> + Copy>(&mut self, advance_time: IntoTime) {
        let advance_time: RelativeSampleTime = advance_time.into();
        if let Some(end_pos) = self.insert_interpolated_point(advance_time) {
            self.queue_mut().drain(0..end_pos);
            self.queue_mut()
                .iter_mut()
                .for_each(|(time, value)| *time -= advance_time);
        };
    }
}

impl<T> AutomationParameter<T> {
    pub fn new(queue_size: usize) -> Self {
        Self {
            queue: VecDeque::with_capacity(queue_size),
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

impl AutomationParameterTrait<f32> for AutomationParameter<f32> {
    fn interpolate(a: f32, b: f32, ratio: f32) -> f32 {
        linear_interpolation(a, b, ratio)
    }
}

impl<T> AutomationParameterQueueTrait<T> for AutomationParameter<T> {
    fn queue(&self) -> &VecDeque<(RelativeSampleTime, T)> {
        &self.queue
    }
    fn queue_mut(&mut self) -> &mut VecDeque<(RelativeSampleTime, T)> {
        &mut self.queue
    }
}

impl<T, Number, const Size: usize> From<&[(Number, T); Size]> for AutomationParameter<T>
where
    T: Copy + Clone,
    Number: num_traits::PrimInt + Into<RelativeSampleTime>,
{
    fn from(value: &[(Number, T); Size]) -> Self {
        let mut automation_parameter = AutomationParameter::new(value.len() * 2);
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
        parameter::{linear_interpolation, AutomationParameterTrait},
        RelativeSampleTime,
    };

    use super::AutomationParameter;

    #[test]
    pub fn check_sample_accurate_parameter() {
        let mut p = AutomationParameter::new(8);

        p.insert_line(0..12, 0.0..=1.0);
        p.insert_line(12..24, 1.0..=0.0);

        assert_eq!(
            p.queue,
            [(0.into(), 0.0), (12.into(), 1.0), (24.into(), 0.0)]
        );

        assert_eq!(p.value_at(25), Some(0.0));
        assert_eq!(p.value_at(24), Some(0.0));
        assert_eq!(
            p.value_at(23),
            Some(linear_interpolation(1.0, 0.0, 11.0 / 12.0))
        );

        p.advance_by(2);

        assert_eq!(
            p.queue,
            [
                (0.into(), linear_interpolation(0.0, 1.0, 2.0 / 12.0)),
                (10.into(), 1.0),
                (22.into(), 0.0)
            ]
        );
    }
}
