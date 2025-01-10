use std::collections::VecDeque;

use crate::RelativeSampleTime;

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
        const Size: usize,
    >(
        &mut self,
        time: IntoTime,
        items: [T; Size],
    ) {
        items.into_iter().for_each(|item| {
            self.insert_at_time(time, item);
        });
    }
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
            Ok(pos) => {
                self[pos].1 = item;
            }
            Err(insert_pos) => {
                if insert_pos >= self.capacity() {
                    warn!(
                        "AutomaticParameter growing over initial capacity. This might cause xrun."
                    );
                }
                self.insert(insert_pos, (time.into(), item));
            }
        }
    }
}
