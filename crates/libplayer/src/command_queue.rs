use std::{collections::VecDeque, ops::Range};

use libsampleaccurate::units::RelativeSampleTime;

pub type CommandQueue<T> = VecDeque<(RelativeSampleTime, T)>;

pub trait CommandQueueTrait<T> {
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

impl<T> CommandQueueTrait<T> for VecDeque<(RelativeSampleTime, T)> {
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
