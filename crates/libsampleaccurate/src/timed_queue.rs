use std::{collections::VecDeque, ops::Range};

use crate::{sample_accurate::SampleAccurateTrait, units::RelativeSampleTime};

pub type TimedQueue<T> = VecDeque<(RelativeSampleTime, T)>;

pub trait TimedQueueTrait<T> {
    fn find_closest_point<IntoTime: Into<RelativeSampleTime>>(
        &self,
        time: IntoTime,
    ) -> Result<usize, usize>;
    fn insert_at_time<IntoTime: Into<RelativeSampleTime> + Clone>(
        &mut self,
        time: IntoTime,
        item: T,
    );
    fn insert_multiple_at_time<
        IntoTime: Into<RelativeSampleTime> + Clone + Copy,
        const SIZE: usize,
    >(
        &mut self,
        time: IntoTime,
        items: [T; SIZE],
    ) {
        items.into_iter().for_each(|item| {
            self.insert_at_time(time, item);
        });
    }

    fn pop_in_span<IntoTime: Into<RelativeSampleTime>>(
        &mut self,
        span: Range<IntoTime>,
    ) -> Option<(RelativeSampleTime, T)>;
}

impl<T> TimedQueueTrait<T> for VecDeque<(RelativeSampleTime, T)> {
    fn find_closest_point<IntoTime: Into<RelativeSampleTime>>(
        &self,
        time: IntoTime,
    ) -> Result<usize, usize> {
        let time: RelativeSampleTime = time.into();
        self.binary_search_by(|(t, _)| t.cmp(&time))
    }

    fn insert_at_time<IntoTime: Into<RelativeSampleTime> + Clone>(
        &mut self,
        time: IntoTime,
        item: T,
    ) {
        match self.find_closest_point(time.clone()) {
            Ok(insert_pos) | Err(insert_pos) => {
                if insert_pos >= self.capacity() {
                    warn!(
                        "AutomaticParameter growing over initial capacity. This might cause xrun."
                    );
                }
                self.insert(insert_pos, (time.into(), item));
            }
        }
    }

    fn pop_in_span<IntoTime: Into<RelativeSampleTime>>(
        &mut self,
        span: Range<IntoTime>,
    ) -> Option<(RelativeSampleTime, T)> {
        let span: Range<RelativeSampleTime> = span.start.into()..span.end.into();
        match self.front() {
            Some((time, _command)) if *time < span.end => self.pop_front(),
            _ => None,
        }
    }
}

impl<T> SampleAccurateTrait for TimedQueue<T>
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

    fn advance_until<IntoRelativeSampleTime: Into<RelativeSampleTime> + Copy>(
        &mut self,
        advance_time: IntoRelativeSampleTime,
    ) {
        let advance_time = advance_time.into();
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

#[cfg(test)]
mod tests {
    use crate::{
        sample_accurate::{SampleAccurateIterator, SampleAccurateTrait},
        timed_parameter::TimedParameter,
        timed_queue::TimedQueue,
    };
    use pretty_assertions::assert_eq;
    use test_log::test;
    #[test]
    fn check_sample_accurate_next_time_after_timed_queue() {
        let mut command_queue: TimedQueue<i64> = TimedQueue::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(command_queue.next_time_after(0), Some(4.into()));
        assert_eq!(command_queue.next_time_after(4), Some(12.into()));
        assert_eq!(command_queue.next_time_after(12), None);
    }

    #[test]
    fn check_sample_accurate_advance_until_timed_queue() {
        let mut command_queue: TimedQueue<i64> = TimedQueue::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        command_queue.advance_until(12);
        assert_eq!(command_queue, vec![(0.into(), 42)]);
    }

    #[test]
    fn check_sample_accurate_iterator_timed_queue() {
        let mut command_queue: TimedQueue<i64> = TimedQueue::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(
            SampleAccurateIterator::new(12.into())
                .collect(|time| command_queue.next_time_after(time)),
            vec![0.into()..4.into(), 4.into()..12.into()]
        );
    }

    #[test]
    fn check_sample_accurate_iterator_zip_automatable_parameter_timed_queue() {
        let mut parameter_a: TimedParameter<f32, 8> = TimedParameter::new_empty();
        parameter_a.insert_point(1, 0.0);
        parameter_a.insert_point(4, 42.0);

        let mut command_queue: TimedQueue<i64> = TimedQueue::with_capacity(8);
        command_queue.push_back((4.into(), 24));
        command_queue.push_back((12.into(), 42));

        assert_eq!(
            SampleAccurateIterator::new(12.into())
                .collect(|time| parameter_a.zip(&mut command_queue).next_time_after(time)),
            vec![0.into()..1.into(), 1.into()..4.into(), 4.into()..12.into()]
        );

        parameter_a.zip(&mut command_queue).advance_until(24);

        println!("{:#?}", parameter_a.queue);
        println!("{:#?}", command_queue);
        assert_eq!(
            SampleAccurateIterator::new(12.into())
                .collect(|time| parameter_a.zip(&mut command_queue).next_time_after(time)),
            vec![0.into()..12.into()]
        );
    }
}
