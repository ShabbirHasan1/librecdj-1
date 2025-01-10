use std::{collections::VecDeque, convert::Into, ops::Range};

use crate::{
    parameter::{
        AutomationParameter, AutomationParameterQueueTrait, AutomationParameterTrait, ValueAt,
    },
    RelativeSampleTime,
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
    fn advance_until(&mut self, advance_time: RelativeSampleTime);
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

    fn advance_until(&mut self, advance_time: RelativeSampleTime) {
        self.a.advance_until(advance_time);
        self.b.advance_until(advance_time);
    }
}

impl<T> SampleAccurateTrait for AutomationParameter<T>
where
    T: Copy + std::fmt::Debug,
    Self: AutomationParameterTrait<T>,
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

    fn advance_until(&mut self, advance_time: RelativeSampleTime) {
        match self.value_at2(advance_time) {
            ValueAt::Real(pos, _) | ValueAt::Interpolated(pos, _) => {
                let pos = pos.min(self.queue().len().saturating_sub(1));
                self.queue_mut().drain(0..pos);
                self.queue_mut()
                    .iter_mut()
                    .for_each(|(time, _)| time.saturating_sub_assign(advance_time));
            }
            ValueAt::NotAvailable if !self.queue.is_empty() => {
                let pos = self.queue().len().saturating_sub(1);
                self.queue_mut().drain(0..pos);
                self.queue_mut()
                    .iter_mut()
                    .for_each(|(time, _)| time.saturating_sub_assign(advance_time));
            }
            _ => (),
        }
    }
}

impl<T> SampleAccurateTrait for VecDeque<(RelativeSampleTime, T)>
where
    Self: std::fmt::Debug,
{
    fn front_time(&self) -> Option<RelativeSampleTime> {
        self.front().map(|(time, _)| time.to_owned().into())
    }

    fn next_time_after<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &self,
        time: IntoRelativeSampleTime,
    ) -> Option<RelativeSampleTime> {
        let find_closest_point = |time: RelativeSampleTime| {
            self.binary_search_by(|x| Into::<RelativeSampleTime>::into(x.0).cmp(&time))
        };
        let time: RelativeSampleTime = time.into();
        match find_closest_point(time + 1.into()) {
            Ok(pos) | Err(pos) => self.get(pos).map(|x| x.0.into()),
        }
    }

    fn advance_until(&mut self, advance_time: RelativeSampleTime) {
        let advance_pos = self.iter().position(|x| match x {
            (time, _) if Into::<RelativeSampleTime>::into(*time) == advance_time => true,
            (time, _) if Into::<RelativeSampleTime>::into(*time) > advance_time => {
                warn!("Advancing Queue in a way that entries are skipped");
                true
            }
            _ => false,
        });
        // println!("{:#?}", self);
        // println!("advance_pos={advance_pos:?}");
        if let Some(advance_pos) = advance_pos {
            self.drain(0..advance_pos);
        }
        self.iter_mut().for_each(|(time, _)| {
            *time = time.saturating_sub(advance_time);
        });
    }
}

pub struct SampleAccurateIterator<CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>> {
    cb: CB,
    time: RelativeSampleTime,
    until: RelativeSampleTime,
}

impl<CB> SampleAccurateIterator<CB>
where
    CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>,
{
    pub fn new(until: RelativeSampleTime, cb: CB) -> Self {
        Self {
            cb,
            time: 0.into(),
            until,
        }
    }
}

impl<CB> Iterator for SampleAccurateIterator<CB>
where
    CB: FnMut(RelativeSampleTime) -> Option<RelativeSampleTime>,
{
    type Item = Range<RelativeSampleTime>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.time >= self.until {
            return None;
        }

        let last_time = self.time;
        let next_time = (self.cb)(last_time).unwrap_or(self.until);

        self.time = next_time;
        Some(last_time..next_time)
    }
}

pub struct SampleAccurateIterator2 {
    start: RelativeSampleTime,
    end: RelativeSampleTime,
    until: RelativeSampleTime,
}

impl SampleAccurateIterator2 {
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
        if self.start >= self.until {
            return None;
        }

        let next_end = cb(self.end).unwrap_or(self.until).min(self.until);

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
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, ops::Range};

    use super::{SampleAccurateIterator, SampleAccurateTrait};
    use crate::{parameter::AutomationParameter, RelativeSampleTime};
    use pretty_assertions::assert_eq;
    use test_log::test;

    #[test]
    fn check_sample_accurate_automatable_parameter() {
        // Case 1
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.front_time(), Some(1.into()));
        parameter_a.advance_until(4.into());
        assert_eq!(parameter_a.queue, vec![(0.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 2
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.front_time(), Some(1.into()));
        parameter_a.advance_until(1.into());
        assert_eq!(parameter_a.queue, vec![(0.into(), 0.0), (3.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 3
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(0, 42.0);

        assert_eq!(parameter_a.front_time(), Some(0.into()));
        parameter_a.advance_until(100.into());
        assert_eq!(parameter_a.queue, vec![(0.into(), 42.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));

        // Case 3
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(0, 42.0);
        parameter_a.insert_point(1, 44.0);
        parameter_a.insert_point(12, 300.0);
        parameter_a.insert_point(100, 12.0);

        assert_eq!(parameter_a.front_time(), Some(0.into()));
        parameter_a.advance_until(102.into());
        assert_eq!(parameter_a.queue, vec![(0.into(), 12.0)]);
        assert_eq!(parameter_a.front_time(), Some(0.into()));
    }

    #[test]
    fn check_sample_accurate_next_time_after_automatable_parameter() {
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(parameter_a.next_time_after(0), Some(1.into()));
        assert_eq!(parameter_a.next_time_after(1), Some(4.into()));
        assert_eq!(parameter_a.next_time_after(4), None);
    }

    #[test]
    fn check_sample_accurate_iterator_automatable_parameter() {
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        assert_eq!(
            SampleAccurateIterator::new(12.into(), |time| parameter_a.next_time_after(time))
                .collect::<Vec<Range<RelativeSampleTime>>>(),
            vec![0.into()..1.into(), 1.into()..4.into(), 4.into()..12.into()]
        );
    }

    #[test]
    fn check_sample_accurate_next_time_after_vec_deque() {
        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(command_queue.next_time_after(0), Some(4.into()));
        assert_eq!(command_queue.next_time_after(4), Some(12.into()));
        assert_eq!(command_queue.next_time_after(12), None);
    }

    #[test]
    fn check_sample_accurate_advance_until_vec_deque() {
        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        command_queue.advance_until(12.into());
        assert_eq!(command_queue, vec![(0.into(), 42)]);
    }

    #[test]
    fn check_sample_accurate_iterator_vec_deque() {
        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(
            SampleAccurateIterator::new(12.into(), |time| command_queue.next_time_after(time))
                .collect::<Vec<Range<RelativeSampleTime>>>(),
            vec![0.into()..4.into(), 4.into()..12.into()]
        );
    }
    #[test]
    fn check_sample_accurate_iterator_zip_automatable_parameter_vec_deque() {
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(
            SampleAccurateIterator::new(12.into(), |time| parameter_a
                .zip(&mut command_queue)
                .next_time_after(time))
            .collect::<Vec<Range<RelativeSampleTime>>>(),
            vec![0.into()..1.into(), 1.into()..4.into(), 4.into()..12.into()]
        );

        parameter_a.zip(&mut command_queue).advance_until(24.into());

        println!("{:#?}", parameter_a.queue);
        println!("{:#?}", command_queue);
        assert_eq!(
            SampleAccurateIterator::new(12.into(), |time| parameter_a
                .zip(&mut command_queue)
                .next_time_after(time))
            .collect::<Vec<Range<RelativeSampleTime>>>(),
            vec![0.into()..12.into()]
        );
    }

    #[test]
    fn check_sample_accurate() {
        let mut parameter_a: AutomationParameter<f32> = AutomationParameter::new(8);
        let mut command_queue: VecDeque<(RelativeSampleTime, i64)> = VecDeque::with_capacity(8);

        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        command_queue.push_back((4.into(), 24));

        assert_eq!(
            parameter_a.zip(&mut command_queue).front_time(),
            Some(1.into())
        );
        parameter_a.zip(&mut command_queue).advance_until(1.into());

        assert_eq!(
            parameter_a.zip(&mut command_queue).front_time(),
            Some(2.into())
        );
    }
}
