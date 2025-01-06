#![allow(clippy::expect_used)]
#![allow(clippy::panic)]
use std::{
    cell::{Ref, RefCell, RefMut},
    collections::VecDeque,
    ops::{Add, Sub},
};

use crate::{sample_loader::Samples, Position, RelativeSampleTime, Unit};

#[derive(Debug, PartialEq)]
pub enum SchedulerError {
    InsertError(String),
    Full,
    Empty,
}

pub type Result<T> = std::result::Result<T, SchedulerError>;

#[derive(Debug, PartialEq, Clone, Default)]
pub struct Span {
    pub start: RelativeSampleTime,
    pub end: Option<SpanEnd>,
}

impl Span {
    pub fn part(self, time_part: RelativeSampleTime) -> (Span, Span) {
        assert!(time_part >= self.start);

        if self.end.is_none() {
            return (
                Span {
                    start: self.start,
                    end: SpanEnd {
                        end: time_part,
                        ..Default::default()
                    }
                    .into(),
                },
                Span {
                    start: time_part,
                    ..Default::default()
                },
            );
        }

        let span_end = self.end.clone().unwrap();
        let end = span_end.end;
        assert!(time_part < end, "self={self:?} time_part={time_part}");

        let delta: f32 = (span_end.end - self.start).into();
        let relative_part: f32 = (time_part - self.start).into();

        let ratio: f32 = relative_part / delta;

        let (a_gain, b_gain) = match span_end.gain {
            Some(gain) => {
                let (a, b) = gain.part(ratio);
                (Some(a), Some(b))
            }
            None => (None, None),
        };
        let (a_tempo, b_tempo) = match span_end.tempo {
            Some(tempo) => {
                let (a, b) = tempo.part(ratio);
                (Some(a), Some(b))
            }
            None => (None, None),
        };
        let a_span = Span {
            start: self.start,
            end: SpanEnd {
                end: time_part,
                tempo: a_tempo,
                gain: a_gain,
            }
            .into(),
        };

        let b_span = Span {
            start: time_part,
            end: SpanEnd {
                end: span_end.end,
                tempo: b_tempo,
                gain: b_gain,
            }
            .into(),
        };

        (a_span, b_span)
    }

    /// Merge other [`Span`] into self. Returns true if it merged successful, false if not
    pub fn merge(&mut self, other: Span) -> bool {
        assert_eq!(
            self.start, other.start,
            "Cannot merge because self.start and other.start aren't equal"
        );

        if self.end.is_none() && other.end.is_some() {
            self.end = other.end;
            return true;
        }

        match (&mut self.end, other.end) {
            (Some(ref mut self_end), Some(other_end)) => {
                assert_eq!(
                    self_end.end, other_end.end,
                    "Cannot merge because self.end and other.end aren't equal"
                );

                // If last_span has no tempo set, apply tempo of this span
                if self_end.tempo.is_none() && other_end.tempo.is_some() {
                    self_end.tempo = other_end.tempo
                } else if self_end.tempo.is_some() && other_end.tempo.is_some() {
                    warn!("Both self_end.tempo and other_end.tempo are set. Can't merge.");
                    return false;
                }

                // If last_span has no gain set, apply tempo of this span
                if self_end.gain.is_none() && other_end.gain.is_some() {
                    self_end.gain = other_end.gain
                } else if self_end.gain.is_some() && other_end.gain.is_some() {
                    warn!("Both self_end.gain and other_end.gain are set. Can't merge.");
                    return false;
                }
            }
            (Some(_), None) => {
                // Nothing to do
            }
            (None, other_end) => {
                // No self.end is set, so we just apply other.end
                // and call it a day
                self.end = other_end;
            }
        }

        true
    }

    pub fn end(&self) -> Option<RelativeSampleTime> {
        self.end.as_ref().map(|e| e.end)
    }
    pub fn end_or_zero(&self) -> RelativeSampleTime {
        self.end().unwrap_or(0.into())
    }
}

#[derive(Debug, PartialEq, Clone, Default)]
pub struct SpanEnd {
    pub end: RelativeSampleTime,
    pub tempo: Option<SpanCommandTempo>,
    pub gain: Option<SpanCommandGain>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum SpanCommand {
    Tempo(SpanCommandTempo),
    Gain(SpanCommandGain),
}

impl SpanCommand {
    pub fn part(self, ratio: f32) -> (Self, Self) {
        match self {
            SpanCommand::Tempo(span_command_tempo) => {
                // SpanCommand::Tempo is always linear
                // so we can linearly interpolate the tempo
                let (a, b) = span_command_tempo.part(ratio);
                (a.into(), b.into())
            }
            SpanCommand::Gain(span_command_gain) => {
                let (a, b) = span_command_gain.part(ratio);
                (a.into(), b.into())
            }
        }
    }

    pub fn is_tempo(&self) -> bool {
        if let Self::Tempo(_) = self {
            return true;
        }
        false
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct SpanCommandTempo {
    tempo_start: f32,
    tempo_end: f32,
    ramp: bool,
}

impl SpanCommandTempo {
    pub fn part(self, ratio: f32) -> (Self, Self) {
        let tempo_start = self.tempo_start;
        let tempo_end = self.tempo_end;
        let ramp = self.ramp;
        let tempo_part = linear_interpolation(tempo_start, tempo_end, ratio);

        let a = SpanCommandTempo {
            tempo_start,
            tempo_end: tempo_part,
            ramp,
        };

        let b = SpanCommandTempo {
            tempo_start: tempo_part,
            tempo_end,
            ramp,
        };
        (a, b)
    }
}

impl From<SpanCommandTempo> for SpanCommand {
    fn from(val: SpanCommandTempo) -> Self {
        SpanCommand::Tempo(val)
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct SpanCommandGain {
    pub gain_start: f32,
    pub gain_end: f32,
}

impl SpanCommandGain {
    pub fn new_ramp_up() -> Self {
        Self {
            gain_start: 0.0,
            gain_end: 1.0,
        }
    }
    pub fn new_ramp_down() -> Self {
        Self {
            gain_start: 1.0,
            gain_end: 0.0,
        }
    }
    pub fn part(self, ratio: f32) -> (Self, Self) {
        // SpanCommand::Tempo is always linear
        // so we can linearly interpolate the tempo
        let gain_start = self.gain_start;
        let gain_end = self.gain_end;
        let gain_part = linear_interpolation(gain_start, gain_end, ratio);

        let a = SpanCommandGain {
            gain_start,
            gain_end: gain_part,
        };

        let b = SpanCommandGain {
            gain_start: gain_part,
            gain_end,
        };
        (a, b)
    }
}

impl From<SpanCommandGain> for SpanCommand {
    fn from(val: SpanCommandGain) -> Self {
        SpanCommand::Gain(val)
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Singular {
    pub start: RelativeSampleTime,
    pub command: SingularCommand,
}

#[derive(Debug, PartialEq, Clone)]
pub enum SingularCommand {
    BeatJump(f32),
    Play(Option<bool>, Option<Unit>),
    LoadSamples(Samples),
}

#[derive(Debug, PartialEq, Clone)]
enum SpanCommandOrSingularCommand {
    SpanCommand(SpanCommand),
    SingularCommand(SingularCommand),
}

#[derive(Debug, PartialEq, Clone)]
pub enum SpanOrSingularCommand {
    Span(Span),
    SingularCommand(SingularCommand),
}

impl From<Span> for SpanOrSingularCommand {
    fn from(span: Span) -> Self {
        Self::Span(span)
    }
}

impl From<Singular> for SpanOrSingularCommand {
    fn from(value: Singular) -> Self {
        Self::SingularCommand(value.command)
    }
}

impl From<SingularCommand> for SpanOrSingularCommand {
    fn from(value: SingularCommand) -> Self {
        Self::SingularCommand(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpanOrSingular {
    Span(Span),
    Singular(Singular),
}

impl From<Span> for SpanOrSingular {
    fn from(span: Span) -> Self {
        Self::Span(span)
    }
}

impl From<Singular> for SpanOrSingular {
    fn from(value: Singular) -> Self {
        Self::Singular(value)
    }
}

/// The Scheduler is the organ of libplayer that keeps control over
/// when commands should be executed. It's the organ that allows libplayer
/// to be sample accurate.
#[derive(Debug, Clone)]
pub struct Scheduler {
    /// This queue holds all timed [`SpanOrSingularCommand`].
    /// To add a new timed command, use [`Scheduler::push`].
    /// All [`SpanOrSingularCommand`] are guaranteed to be ordered in this queue. This means:
    /// - A [`Singular`]s start time is always `>=` to a previous [`Singular`] or [`Span`]
    /// - A [`Span`]s start time is always `>` to a previous [`Singular`] or [`Span`]
    /// - There can never be two spans with the same start time
    pub queue: VecDeque<SpanOrSingularCommand>,
    last_span_index: Option<usize>,

    /// When we call [`Scheduler::pop_until`], we use this field
    /// to keep track of until when we popped so far
    popped_until: Option<RelativeSampleTime>,
}

impl Scheduler {
    pub fn new(size: usize) -> Self {
        let mut scheduler = Self {
            queue: VecDeque::with_capacity(size),
            last_span_index: None,
            popped_until: None,
        };
        // Call reset so we insert the Span 0 element
        scheduler.clear();
        scheduler
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Get the last unspecified Span
    fn last_span(&self) -> Option<(usize, &Span)> {
        assert!(
            self.popped_until.is_none(),
            "last_span not usable while popped_until is not completely yielded"
        );
        self.last_span_index.and_then(|i| match self.queue.get(i) {
            Some(SpanOrSingularCommand::Span(span)) => Some((i, span)),
            Some(SpanOrSingularCommand::SingularCommand(_)) => {
                panic!("self.last_tempo_span_index references a Singular. This should not happen");
            }
            _ => None,
        })
    }

    /// Get the last unspecified Span as mutable
    fn last_span_mut(&mut self) -> Option<(usize, &mut Span)> {
        self.last_span_index
            .and_then(|i| match self.queue.get_mut(i) {
                Some(SpanOrSingularCommand::Span(span)) => Some((i, span)),
                Some(SpanOrSingularCommand::SingularCommand(_)) => {
                    panic!(
                        "self.last_tempo_span_index references a Singular. This should not happen"
                    );
                }
                _ => None,
            })
    }

    /// Returns the last spans end time or zero
    /// In case the last span has no end time set, we return it's start time
    pub fn last_span_end(&self) -> RelativeSampleTime {
        self.last_span()
            .map(|l| match l.1.end.as_ref() {
                Some(end) => end.end,
                None => l.1.start,
            })
            .unwrap_or(0.into())
    }

    fn push_span(&mut self, span: Span) {
        self.queue.push_back(span.into());
        let insert_pos = self.queue.len().sub(1);

        // Update last*span indexes
        self.last_span_index = Some(insert_pos);
    }

    pub fn append<const S: usize>(&mut self, mut items: [SpanOrSingularCommand; S]) {
        debug!("::push item={items:?}");
        assert!(
            self.popped_until.is_none(),
            "Cannot append while pop_until is not fully yielded"
        );

        let first_span = match &items[0] {
            SpanOrSingularCommand::Span(span) => span,
            SpanOrSingularCommand::SingularCommand(singular_command) => {
                self.queue
                    .push_back(std::convert::Into::<SpanOrSingularCommand>::into(
                        singular_command.to_owned(),
                    ));
                return;
            }
        };

        // Check if the items to append collide with an existing schedules span
        match self.last_span() {
            Some(last_span) if first_span.start < last_span.1.end_or_zero() => {
                // Yup collides, we need to postpone the whole items
                items.iter_mut().for_each(|i| {
                    if let SpanOrSingularCommand::Span(ref mut span) = i {
                        span.start += last_span.1.end_or_zero();
                        if let Some(ref mut end) = span.end {
                            end.end += last_span.1.end_or_zero()
                        }
                    }
                });
            }
            _ => (),
        }

        self.queue.extend(items);
        self.update_last_span_index();
    }
    pub fn push(&mut self, item: SpanOrSingular) {
        debug!("::push item={item:?}");
        assert!(
            self.popped_until.is_none(),
            "Cannot push while pop_until is not fully yielded"
        );
        match item {
            SpanOrSingular::Span(mut insert_span) => {
                // Check that we don't overlap with the last span
                match self.last_span_mut() {
                    Some((_last_span_pos, last_span))
                        if insert_span.start >= last_span.end_or_zero()
                            && last_span.end.is_some() =>
                    {
                        // insert_span can simply be appended
                        self.push_span(insert_span);
                    }
                    Some((_last_span_pos, last_span))
                        if insert_span.start == last_span.start
                            && insert_span.end == last_span.end =>
                    {
                        // Spans have the same start & end so let's merge insert_span into last_span
                        last_span.merge(insert_span);
                    }
                    Some((_last_span_pos, last_span))
                        if insert_span.start > last_span.start
                            && insert_span.end == last_span.end =>
                    {
                        // Spans are overlapping but end at the same time
                        // This means we need to:
                        // 1. Part last_span at insert_span.start
                        let (last_span_a, mut last_span_b) =
                            last_span.to_owned().part(insert_span.start);

                        // 2. Try to merge insert_span into last_span_b
                        if last_span_b.merge(insert_span) {
                            // 3. Overwrite last_span with last_span_a
                            *last_span = last_span_a;

                            // 4. Insert last_span_b
                            self.push_span(last_span_b);
                        } else {
                            // Seems we coulnd't merge insert_span into span_b.
                            warn!("Failed merging insert_span into span_b. Dropping this span.")
                        }
                    }
                    Some((_last_span_pos, last_span))
                        if insert_span.start > last_span.start
                            && insert_span.end() < last_span.end() =>
                    {
                        // Spans are overlapping but insert_span.end is before last_span.end
                        // This means we need to:
                        // 1. Part last_span at insert_span.start
                        let (last_span_a, last_span_b) =
                            last_span.to_owned().part(insert_span.start);

                        // 3. Part last_span_b at insert_span.end
                        let (mut last_span_b, last_span_c) =
                            last_span_b.part(insert_span.end().unwrap());

                        // 4. Merge insert_span into last_span_b
                        if last_span_b.merge(insert_span) {
                            // 2. Overwrite last_span with last_span_a
                            *last_span = last_span_a;

                            // 5. Insert last_span_b and last_span_c
                            self.push_span(last_span_b);
                            self.push_span(last_span_c);
                        } else {
                            // We couldn't merge insert_span into last_span_b.
                            // So it makes no sense to mutate/push the spans
                            warn!("Failed merging insert_span into span_b. Dropping this span.")
                        }
                    }
                    Some((_last_span_pos, last_span))
                        if insert_span.start > last_span.start
                            && insert_span.end() > last_span.end() =>
                    {
                        // Spans are overlapping but insert_span.end is after last_span.end
                        // This means we need to:
                        // 1. Part last_span at insert_span.start
                        let (last_span_a, mut last_span_b) =
                            last_span.to_owned().part(insert_span.start);

                        // 3. Part insert_span at last_span.end
                        let (insert_span_a, insert_span_b) =
                            insert_span.clone().part(last_span_b.end().unwrap());

                        // 4. Merge insert_span_a into last_span_b
                        if last_span_b.merge(insert_span_a) {
                            // 2. Overwrite last_span with last_span_a
                            *last_span = last_span_a;
                            // 5. Insert last_span_b and insert_span_b
                            self.push_span(last_span_b);
                            self.push_span(insert_span_b);
                        } else {
                            // We couldn't merge insert_span into last_span_b
                            // So we try to postpone insert_span and push it after last_span
                            insert_span.start = last_span.end().unwrap();
                            self.push_span(insert_span);
                        }
                    }
                    None if insert_span.start > 0.into() => {
                        // No last span and insert_span is bigger then zero. So add a span inbetween
                        self.push_span(Span {
                            start: 0.into(),
                            end: SpanEnd {
                                end: insert_span.start,
                                ..Default::default()
                            }
                            .into(),
                        });
                        self.push_span(insert_span);
                    }
                    _ => {
                        // We don't overlap, so just push
                        self.push_span(insert_span);
                    }
                };
            }
            SpanOrSingular::Singular(mut singular) => {
                // TODO: Check if we need to part last span
                match self.last_span_mut() {
                    Some((_pos, last_span)) if last_span.end.is_none() => {
                        // Last span has no end set yet
                        // This means we set last_span.end to singular.start
                        last_span.end = SpanEnd {
                            end: singular.start,
                            ..Default::default()
                        }
                        .into()
                    }
                    Some((_pos, last_span))
                        if singular.start > last_span.start
                            && singular.start < last_span.end_or_zero() =>
                    {
                        // This singular starts after last_span.start, but before the end of last_span.
                        // So we want to part the last_span and push the Singular in between
                        // So we need to part last span at singular.start, then apply the modification to
                        // last span, then push the singular, then the other half of the span.
                        let (last_span_a, last_span_b) = last_span.to_owned().part(singular.start);

                        // Modify last_span to be the splitted part
                        *last_span = last_span_a;

                        // Push the other splitted part
                        self.push_span(last_span_b);
                    }
                    Some((_pos, last_span)) if singular.start < last_span.start => {
                        // This singular is before last_span.start. This should not happen.
                        warn!("Tried to push a Singular that starts before last_span. Postponing this Singular");
                        singular.start = last_span.start;
                    }
                    Some((_pos, last_span)) if singular.start > last_span.end_or_zero() => {
                        // Singular won't fit into the last_span
                        // So add a new Span inbetween
                        self.push_span(Span {
                            start: singular.start,
                            end: None,
                        });
                    }
                    _ => (),
                }
                // Now push the [`Singular`]
                self.queue.push_back(singular.into());
            }
        }
    }

    pub fn iter(&mut self, count: usize) -> SchedulerIterator<'_> {
        SchedulerIterator {
            scheduler: self,
            end: count.into(),
            state: Default::default(),
        }
    }

    pub fn pop_until(&mut self, count: RelativeSampleTime) -> Option<SpanOrSingularCommand> {
        if self.popped_until.is_none() {
            self.popped_until = Some(0.into());
        }

        let result = match self.queue.pop_front() {
            Some(span_or_singular_command) => {
                // Check if we still want to get this element or not
                match span_or_singular_command {
                    SpanOrSingularCommand::Span(span) => {
                        let result = if span.start >= count {
                            // This span is already outside of our count
                            // Push the span back to the queue
                            self.queue.push_front(span.into());
                            None
                        } else if span.end_or_zero() <= count {
                            // This span ends before our iterator ends.
                            // So just return it
                            Some(span)
                        } else if span.start < count && span.end_or_zero() > count {
                            // This span is starts in our range, but ends after it.
                            // So we part it
                            trace!("This span starts in our range, but ends after it, so we need to part it");
                            let (span_a, span_b) = span.part(count);

                            let pos_next_span = self
                                .queue
                                .iter()
                                .position(|x| matches!(x, SpanOrSingularCommand::Span(_)));
                            match pos_next_span {
                                Some(pos_next_span) => {
                                    // In case we have another span, we need to insert it before the next span
                                    trace!("We have another span, so we need to insert it before the next span. pos_next_span={pos_next_span}");
                                    self.queue.insert(pos_next_span, span_b.into())
                                }

                                None => {
                                    // No next span found, which means we only have
                                    // Singulars in the queue, if all. And those
                                    // Singulars need to belong to the current Span.
                                    trace!("No next span found, pushing to back");
                                    self.queue.push_back(span_b.into())
                                }
                            };

                            Some(span_a)
                        } else {
                            unreachable!("Unreachable branch: self={self:#?} span={span:#?}")
                        };

                        if let Some(span) = &result {
                            self.popped_until = Some(span.end_or_zero())
                        }
                        result.map(|r| r.into())
                    }
                    SpanOrSingularCommand::SingularCommand(singular_command) => {
                        Some(singular_command.into())
                    }
                }
            }
            None => None,
        }
        .or_else(|| {
            let popped_until = self.popped_until.unwrap();
            if popped_until < count {
                self.popped_until = Some(count);
                return Some(
                    Span {
                        start: popped_until,
                        end: SpanEnd {
                            end: count,
                            ..Default::default()
                        }
                        .into(),
                    }
                    .into(),
                );
            } else if popped_until == count {
                self.clean_up(count);
            } else {
                unreachable!()
            }
            None
        });
        if result.is_some() && self.popped_until.is_some() {
            debug!("::pop_until count={count} result={result:?}");
        }

        result
    }

    fn update_last_span_index(&mut self) {
        self.last_span_index = self
            .queue
            .iter()
            .rev()
            .position(|x| matches!(x, SpanOrSingularCommand::Span(_)));
    }

    pub fn clean_up(&mut self, count: RelativeSampleTime) {
        if !self.queue.is_empty() {
            debug!("::clean_up queue={:#?}", self.queue);
        }
        self.queue.iter_mut().for_each(|x| {
            if let SpanOrSingularCommand::Span(span) = x {
                span.start = span.start.sub(count);
                if let Some(span_end) = &mut span.end {
                    span_end.end -= count;
                }
            }
        });
        self.popped_until = None;
        self.update_last_span_index();
    }
}

impl From<&[SpanOrSingular]> for Scheduler {
    fn from(val: &[SpanOrSingular]) -> Self {
        let mut tq = Scheduler::new(val.len() * 2);
        val.iter().for_each(|e| tq.push(e.to_owned()));
        tq
    }
}
impl From<Vec<SpanOrSingular>> for Scheduler {
    fn from(val: Vec<SpanOrSingular>) -> Self {
        Scheduler::from(val.as_slice())
    }
}

impl<const S: usize> From<[SpanOrSingular; S]> for Scheduler {
    fn from(val: [SpanOrSingular; S]) -> Self {
        Scheduler::from(val.as_slice())
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub enum SchedulerIteratorState {
    #[default]
    BeforeLastElement,
    AfterLastElement,
}

#[derive(Debug)]
pub struct SchedulerIterator<'a> {
    scheduler: &'a mut Scheduler,
    end: RelativeSampleTime,
    state: SchedulerIteratorState,
}

impl SchedulerIterator<'_> {
    /// After we found the last element in this queue, we need to clean up the queue.
    /// This means, decreasing the start & end times of each Span by self.end
    pub fn clean_up(&mut self) {
        if self.state != SchedulerIteratorState::AfterLastElement {
            self.scheduler.clean_up(self.end);
        }
    }
}

impl std::iter::Iterator for SchedulerIterator<'_> {
    type Item = SpanOrSingularCommand;

    fn next(&mut self) -> Option<Self::Item> {
        self.scheduler.pop_until(self.end)
    }
}

pub fn linear_interpolation(point_a: f32, point_b: f32, ratio: f32) -> f32 {
    point_a * (1.0 - ratio) + (point_b * ratio)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use test_log::test;

    use crate::scheduler::SpanOrSingularCommand;

    use super::{
        linear_interpolation, Scheduler, Singular, SingularCommand, Span, SpanCommandGain,
        SpanCommandTempo, SpanEnd, SpanOrSingular,
    };

    #[test]
    fn check_scheduler_span_part() {
        fn test_case(span: Span, time_part: usize, expect: (Span, Span)) {
            let spans = span.part(time_part.into());
            assert_eq!(spans, expect)
        }
        test_case(
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: None,
                    gain: None,
                }
                .into(),
            },
            15,
            (
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 15.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                },
                Span {
                    start: 15.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                },
            ),
        );

        test_case(
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }),
                    gain: None,
                }
                .into(),
            },
            15,
            (
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 15.into(),
                        tempo: Some(SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 1.25,
                            ramp: true,
                        }),
                        gain: None,
                    }
                    .into(),
                },
                Span {
                    start: 15.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: Some(SpanCommandTempo {
                            tempo_start: 1.25,
                            tempo_end: 2.0,
                            ramp: true,
                        }),
                        gain: None,
                    }
                    .into(),
                },
            ),
        );

        test_case(
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }),
                    gain: Some(SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }),
                }
                .into(),
            },
            15,
            (
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 15.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 1.25,
                            ramp: true,
                        }
                        .into(),
                        gain: SpanCommandGain {
                            gain_start: 0.0,
                            gain_end: 0.25,
                        }
                        .into(),
                    }
                    .into(),
                },
                Span {
                    start: 15.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: Some(SpanCommandTempo {
                            tempo_start: 1.25,
                            tempo_end: 2.0,
                            ramp: true,
                        }),
                        gain: SpanCommandGain {
                            gain_start: 0.25,
                            gain_end: 1.0,
                        }
                        .into(),
                    }
                    .into(),
                },
            ),
        );
    }

    #[test]
    fn check_scheduler_push_overlapping_tempo_spans() {
        let scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Span {
                start: 20.into(),
                end: SpanEnd {
                    end: 30.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 2.0,
                        tempo_end: 1.0,
                        ramp: true,
                    }),
                    gain: None,
                }
                .into(),
            }
            .into(),
        ]);
        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: SpanEnd {
                        end: 30.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 2.0,
                            tempo_end: 1.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            ],
        );
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_and_tempo_spans() {
        let scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None,
                }
                .into(),
            }
            .into(),
            Span {
                start: 20.into(),
                end: SpanEnd {
                    end: 30.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
        ]);
        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 20.into(),
                        gain: SpanCommandGain {
                            gain_start: 0.0,
                            gain_end: linear_interpolation(0.0, 1.0, 8.0 / 12.0),
                        }
                        .into(),
                        tempo: None,
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 20.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        gain: SpanCommandGain {
                            gain_start: linear_interpolation(0.0, 1.0, 8.0 / 12.0),
                            gain_end: 1.0,
                        }
                        .into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: linear_interpolation(1.0, 2.0, 4.0 / 10.0),
                            ramp: true,
                        }
                        .into(),
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: SpanEnd {
                        end: 30.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: linear_interpolation(1.0, 2.0, 4.0 / 10.0),
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            ],
        )
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_spans() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None,
                }
                .into(),
            }
            .into(),
        );

        assert_eq!(scheduler.last_span_index, Some(1));

        scheduler.push(
            Span {
                start: 20.into(),
                end: SpanEnd {
                    end: 30.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None,
                }
                .into(),
            }
            .into(),
        );

        assert_eq!(scheduler.last_span_index, Some(2));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        gain: SpanCommandGain {
                            gain_start: 0.0,
                            gain_end: 1.0,
                        }
                        .into(),
                        tempo: None
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: SpanEnd {
                        end: 30.into(),
                        gain: SpanCommandGain {
                            gain_start: 0.0,
                            gain_end: 1.0,
                        }
                        .into(),
                        tempo: None
                    }
                    .into(),
                }
                .into(),
            ]
        )
    }

    #[test]
    fn check_scheduler_push_span_followed_by_singular() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
        );

        scheduler.push(SpanOrSingular::Singular(Singular {
            start: 12.into(),
            command: SingularCommand::BeatJump(2.0),
        }));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None
                    }
                    .into(),
                }
                .into(),
                SingularCommand::BeatJump(2.0).into()
            ],
        )
    }

    #[test]
    fn check_scheduler_push_span_followed_by_parting_singular() {
        let scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),

                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Singular {
                start: 14.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 14.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 1.0 + (2.0 / 12.0),
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 14.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0 + (2.0 / 12.0),
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
                SingularCommand::BeatJump(2.0).into(),
            ],
        );
    }

    #[test]
    fn check_scheduler_iter_extend_last_span() {
        let mut scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);

        assert_eq!(
            scheduler.iter(128).collect::<Vec<SpanOrSingularCommand>>(),
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: SpanEnd {
                        end: 128.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
            ]
        );
    }

    #[test]
    fn check_scheduler_iter_part_span_inbetween() {
        let mut scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);

        // println!("before= {:#?}", scheduler.queue,);

        // println!(
        //     "iter(20)= {:#?}",
        //     scheduler.iter(20).collect::<Vec<SpanOrSingularCommand>>()
        // );

        // println!("after= {:#?}", scheduler.queue,);

        assert_eq!(
            scheduler.iter(20).collect::<Vec<SpanOrSingularCommand>>(),
            vec![
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        ..Default::default()
                    }
                    .into(),
                }
                .into(),
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 20.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: linear_interpolation(1.0, 2.0, 8.0 / 12.0),
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
                SingularCommand::BeatJump(2.0).into(),
            ]
        );

        assert_eq!(
            scheduler.queue,
            vec![Span {
                start: 0.into(),
                end: SpanEnd {
                    end: 4.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: linear_interpolation(1.0, 2.0, 8.0 / 12.0),
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),]
        )
    }

    #[test]
    fn check_scheduler_pop_until() {
        let mut scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);

        assert_eq!(
            scheduler.pop_until(128.into()),
            Some(
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(
            scheduler.pop_until(128.into()),
            Some(
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 24.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(
            scheduler.pop_until(128.into()),
            Some(
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into(),
            )
        );

        assert_eq!(
            scheduler.pop_until(128.into()),
            Some(
                Span {
                    start: 24.into(),
                    end: SpanEnd {
                        end: 128.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(scheduler.pop_until(128.into()), None);

        assert_eq!(scheduler.queue.len(), 0);

        assert_eq!(
            scheduler.pop_until(128.into()),
            Some(
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 128.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(scheduler.pop_until(128.into()), None);
    }

    #[test]
    fn check_scheduler_pop_until_part_last_span_with_singulars_followed_by_another_span() {
        let mut scheduler = Scheduler::from([
            Span {
                start: 12.into(),
                end: SpanEnd {
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
            Span {
                start: 24.into(),
                end: SpanEnd {
                    end: 36.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 2.0,
                        tempo_end: 3.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
        ]);

        assert_eq!(
            scheduler.pop_until(20.into()),
            Some(
                Span {
                    start: 0.into(),
                    end: SpanEnd {
                        end: 12.into(),
                        tempo: None,
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(
            scheduler.pop_until(20.into()),
            Some(
                Span {
                    start: 12.into(),
                    end: SpanEnd {
                        end: 20.into(),
                        tempo: SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into(),
                        gain: None,
                    }
                    .into(),
                }
                .into(),
            )
        );

        assert_eq!(
            scheduler.pop_until(20.into()),
            Some(
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into(),
            )
        );

        assert_eq!(scheduler.pop_until(20.into()), None);

        assert_eq!(scheduler.queue.len(), 1);

        assert_eq!(
            scheduler.queue,
            vec![Span {
                start: 0.into(),
                end: SpanEnd {
                    end: 128.into(),
                    tempo: None,
                    gain: None,
                }
                .into(),
            }
            .into(),]
        );
    }
}
#[test]
fn check_scheduler_push_span_that_needs_to_get_postponed() {
    let mut scheduler = Scheduler::from([
        Span {
            start: 0.into(),
            end: SpanEnd {
                end: 9666.into(),
                tempo: SpanCommandTempo {
                    tempo_start: 1.0,
                    tempo_end: 2.0,
                    ramp: true,
                }
                .into(),
                gain: None,
            }
            .into(),
        }
        .into(),
        Span {
            start: 0.into(),
            end: SpanEnd {
                end: 1024.into(),
                tempo: SpanCommandTempo {
                    tempo_start: 1.0,
                    tempo_end: 2.0,
                    ramp: true,
                }
                .into(),
                gain: None,
            }
            .into(),
        }
        .into(),
    ]);

    assert_eq!(
        scheduler.queue,
        vec![
            Span {
                start: 0.into(),
                end: SpanEnd {
                    end: 9666.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
            Span {
                start: 9666.into(),
                end: SpanEnd {
                    end: (9666 + 1024).into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None,
                }
                .into(),
            }
            .into(),
        ]
    );
}
