use std::{collections::VecDeque, convert::Into, fmt::Display, ops::Range};

use crate::{
    timed_parameter::{TimedParameter, TimedParameterQueueTrait, TimedParameterTrait, ValueAt},
    timed_queue::TimedQueue,
    units::RelativeSampleTime,
};

#[derive(Debug)]
pub struct SampleAccurateZip<'a, 'b, A, B>
where
    A: SampleAccurateTrait,
    B: SampleAccurateTrait,
{
    a: &'a mut A,
    b: &'b mut B,
}

pub trait SampleAccurateTrait {
    fn front_time(&self) -> Option<RelativeSampleTime>;
    fn next_time_after<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &self,
        time: IntoRelativeSampleTime,
    ) -> Option<RelativeSampleTime>;
    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        advance_time: IntoRelativeSampleTime,
    );
    fn zip<'a, B: SampleAccurateTrait>(
        &'a mut self,
        other: &'a mut B,
    ) -> SampleAccurateZip<'a, 'a, Self, B>
    where
        Self: Sized,
    {
        SampleAccurateZip { a: self, b: other }
    }
}

/// Somehow Option<T>.min is behaving weirdly if a is None and b is Some,
/// as it will evaluate to None.
/// This min implementation is doing it properly
fn min<T>(a: Option<T>, b: Option<T>) -> Option<T>
where
    T: Ord,
{
    match (a, b) {
        (None, None) => None,
        (None, Some(b)) => Some(b),
        (Some(a), None) => Some(a),
        (Some(a), Some(b)) => Some(a.min(b)),
    }
}

impl<A, B> SampleAccurateTrait for SampleAccurateZip<'_, '_, A, B>
where
    A: SampleAccurateTrait + std::fmt::Debug,
    B: SampleAccurateTrait + std::fmt::Debug,
{
    fn front_time(&self) -> Option<RelativeSampleTime> {
        let a = self.a.front_time();
        let b = self.b.front_time();
        min(a, b)
    }

    fn next_time_after<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &self,
        time: IntoRelativeSampleTime,
    ) -> Option<RelativeSampleTime> {
        let a = self.a.next_time_after(time);
        let b = self.b.next_time_after(time);
        min(a, b)
    }

    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        advance_time: IntoRelativeSampleTime,
    ) {
        self.a.advance_until(advance_time);
        self.b.advance_until(advance_time);
    }
}

impl<T, const SIZE: usize> SampleAccurateTrait for TimedParameter<T, SIZE>
where
    T: Copy + std::fmt::Debug + Display,
    Self: TimedParameterTrait<T>,
{
    fn front_time(&self) -> Option<RelativeSampleTime> {
        self.queue().front().map(|(time, _)| time.to_owned())
    }

    fn next_time_after<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &self,
        time: IntoRelativeSampleTime,
    ) -> Option<RelativeSampleTime> {
        let time: RelativeSampleTime = time.into();
        match self.find_closest_point(time + 1.into()) {
            Ok(pos) | Err(pos) => self.queue().get(pos).map(|x| x.0),
        }
    }

    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime>>(
        &mut self,
        advance_time: IntoRelativeSampleTime,
    ) {
        let advance_time = advance_time.into();
        if let Some(pos) = self.insert_interpolated_point(advance_time) {
            // let pos = pos.wrapping_sub(1);
            self.queue_mut().drain(0..pos);
            self.queue_mut()
                .iter_mut()
                .for_each(|(time, _)| time.saturating_sub_assign(advance_time));
        }
    }
}

pub struct SampleAccurateIterator {
    start: RelativeSampleTime,
    end: RelativeSampleTime,
    until: RelativeSampleTime,
}

impl SampleAccurateIterator {
    pub fn new(until: RelativeSampleTime) -> Self {
        Self {
            start: 0.into(),
            end: 0.into(),
            until,
        }
    }

    pub fn next<CB>(&mut self, mut cb: CB) -> Option<Range<RelativeSampleTime>>
    where
        CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>,
    {
        if self.end >= self.until {
            return None;
        }

        let next_end = cb(self.end).unwrap_or(self.until).min(self.until);

        self.start = self.end;
        self.end = next_end;
        Some(self.start..self.end)
    }

    pub fn next2<T>(&mut self, value: &T) -> Option<Range<RelativeSampleTime>>
    where
        T: SampleAccurateTrait,
    {
        if self.end >= self.until {
            return None;
        }

        let next_end = value
            .next_time_after(self.end)
            .unwrap_or(self.until)
            .min(self.until);

        self.start = self.end;
        self.end = next_end;
        Some(self.start..self.end)
    }
    pub fn update<CB>(&mut self, mut cb: CB) -> Option<Range<RelativeSampleTime>>
    where
        CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>,
    {
        if self.start >= self.until {
            return None;
        }

        let updated_end = cb(self.start).unwrap_or(self.until).min(self.until);

        self.end = updated_end;
        Some(self.start..self.end)
    }

    pub fn start_end(&self) -> Range<RelativeSampleTime> {
        self.start..self.end
    }

    pub fn collect<CB>(mut self, mut cb: CB) -> Vec<Range<RelativeSampleTime>>
    where
        CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>,
    {
        let mut result = vec![];
        while let Some(span) = self.next(&mut cb) {
            result.push(span);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::SampleAccurateTrait;
    use crate::{timed_parameter::TimedParameter, units::RelativeSampleTime};

    use pretty_assertions::assert_eq;
    use std::collections::VecDeque;
    use test_log::test;

    #[test]
    fn check_sample_accurate() {
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);

        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        command_queue.push_back((4.into(), 24));

        assert_eq!(
            parameter_a.zip(&mut command_queue).front_time(),
            Some(1.into())
        );
        parameter_a.zip(&mut command_queue).advance_until(1);

        assert_eq!(
            parameter_a.zip(&mut command_queue).front_time(),
            Some(0.into())
        );
    }
}
