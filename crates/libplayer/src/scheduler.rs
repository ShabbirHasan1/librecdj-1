#![allow(clippy::expect_used)]
#![allow(clippy::panic)]
use std::{
    iter::{Enumerate, FilterMap},
    slice::Iter,
};

use crate::RelativeSampleTime;

#[derive(Debug, PartialEq)]
pub enum SchedulerError {
    InsertError(String),
    Full,
    Empty,
}

pub type Result<T> = std::result::Result<T, SchedulerError>;

#[derive(Debug, PartialEq, Clone)]
pub struct Span {
    pub start: RelativeSampleTime,
    pub end: RelativeSampleTime,
}

#[derive(Debug, PartialEq, Clone)]
pub enum SpanCommand {
    Tempo(SpanCommandTempo),
    Gain(SpanCommandGain),
}

impl SpanCommand {
    pub fn part(self, span: Span, time_part: RelativeSampleTime) -> ((Span, Self), (Span, Self)) {
        assert!(time_part >= span.start);
        assert!(time_part < span.end);
        match self {
            SpanCommand::Tempo(SpanCommandTempo {
                tempo_start,
                tempo_end,
                ramp,
            }) => {
                // SpanCommand::Tempo is always linear
                // so we can linearly interpolate the tempo
                let delta: f32 = (span.end - span.start).into();
                let relative_part: f32 = (time_part - span.start).into();

                let ratio: f32 = relative_part / delta;

                let tempo_part = tempo_start * (1.0 + ratio);

                let a = (
                    Span {
                        start: span.start,
                        end: time_part,
                    },
                    SpanCommand::Tempo(SpanCommandTempo {
                        tempo_start,
                        tempo_end: tempo_part,
                        ramp,
                    }),
                );

                let b = (
                    Span {
                        start: time_part,
                        end: span.end,
                    },
                    SpanCommand::Tempo(SpanCommandTempo {
                        tempo_start: tempo_part,
                        tempo_end,
                        ramp,
                    }),
                );
                (a, b)
            }
            SpanCommand::Gain(_) => todo!(),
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

impl From<SpanCommandTempo> for SpanCommand {
    fn from(val: SpanCommandTempo) -> Self {
        SpanCommand::Tempo(val)
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct SpanCommandGain {
    gain_start: f32,
    gain_end: f32,
}

impl From<SpanCommandGain> for SpanCommand {
    fn from(val: SpanCommandGain) -> Self {
        SpanCommand::Gain(val)
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Singular {
    start: RelativeSampleTime,
    command: SingularCommand,
}

#[derive(Debug, PartialEq, Clone)]
pub enum SingularCommand {
    BeatJump(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpanOrSingular {
    Span((Span, SpanCommand)),
    Singular(Singular),
}

impl From<(Span, SpanCommand)> for SpanOrSingular {
    fn from(input: (Span, SpanCommand)) -> Self {
        let (span, command) = input;
        Self::Span((span, command))
    }
}

impl From<Singular> for SpanOrSingular {
    fn from(value: Singular) -> Self {
        Self::Singular(value)
    }
}

pub struct Scheduler {
    pub singular_queue: Vec<Singular>,
    pub span_queue: Vec<(Span, SpanCommand)>,
}

impl Scheduler {
    pub fn new(size: usize) -> Self {
        let mut time_queue = Self {
            span_queue: Vec::with_capacity(size),
            singular_queue: Vec::with_capacity(size),
        };
        // Call reset so we insert the Span 0 element
        time_queue.clear();
        time_queue
    }

    pub fn clear(&mut self) {
        self.singular_queue.clear();
        self.span_queue.clear();
    }

    fn last_tempo(&self) -> Option<(usize, &Span, &SpanCommandTempo)> {
        self.span_queue
            .iter()
            .enumerate()
            .filter_map(|(index, (span, cmd))| match cmd {
                SpanCommand::Tempo(span_command_tempo) => Some((index, span, span_command_tempo)),
                SpanCommand::Gain(_) => None,
            })
            .last()
    }

    fn last_tempo_mut(&mut self) -> Option<(usize, &mut Span, &mut SpanCommandTempo)> {
        self.span_queue
            .iter_mut()
            .enumerate()
            .filter_map(|(index, (span, cmd))| match cmd {
                SpanCommand::Tempo(span_command_tempo) => Some((index, span, span_command_tempo)),
                SpanCommand::Gain(_) => None,
            })
            .last()
    }

    fn last_gain(&self) -> Option<(usize, &Span, &SpanCommandGain)> {
        self.span_queue
            .iter()
            .enumerate()
            .filter_map(|(index, (span, cmd))| match cmd {
                SpanCommand::Gain(span_command_gain) => Some((index, span, span_command_gain)),
                SpanCommand::Tempo(_) => None,
            })
            .last()
    }

    fn last_gain_mut(&mut self) -> Option<(usize, &mut Span, &mut SpanCommandGain)> {
        self.span_queue
            .iter_mut()
            .enumerate()
            .filter_map(|(index, (span, cmd))| match cmd {
                SpanCommand::Gain(span_command_gain) => Some((index, span, span_command_gain)),
                SpanCommand::Tempo(_) => None,
            })
            .last()
    }

    /// Get the last unspecified Span
    fn last_span(&self) -> Option<(usize, &Span, &SpanCommand)> {
        self.span_queue
            .iter()
            .enumerate()
            .last()
            .map(|(index, (span, command))| (index, span, command))
    }

    /// Get the last unspecified Span as mutable
    fn last_span_mut(&mut self) -> Option<(usize, &mut Span, &mut SpanCommand)> {
        self.span_queue
            .iter_mut()
            .enumerate()
            .last()
            .map(|(index, (span, command))| (index, span, command))
    }

    pub fn push(&mut self, item: SpanOrSingular) {
        match item {
            SpanOrSingular::Span((mut span, command)) => {
                // Get the last span
                let last_span = self.last_span();

                // Check that we don't overlap with the last span
                if let Some((_last_span_pos, last_span, _last_span_command)) = last_span {
                    if span.start < last_span.end {
                        // We do overlap. This means we need to:
                        // - part the current Span at last_span.end
                        // - part the last span at span.start
                        // and then insert all those spans correctly
                        span.start = last_span.end;
                    }
                }

                // Get last span of this same command type (same parametered)
                let last_command_span: Option<&mut Span> = match &command {
                    SpanCommand::Tempo(_) => self.last_tempo_mut().map(|t| t.1),
                    SpanCommand::Gain(_) => self.last_gain_mut().map(|g| g.1),
                };

                // Check that same parametered spans don't overlap
                let mut last_command_span_overlapped = false;
                if let Some(last_command_span) = last_command_span {
                    if span.start < last_command_span.end {
                        // Okay they do overlap. So postpone the current one
                        span.start = last_command_span.end;
                        last_command_span_overlapped = true;
                    }
                }

                self.span_queue.push((span, command));
            }
            SpanOrSingular::Singular(singular) => self.singular_queue.push(singular),
        }
    }

    pub fn iter(&mut self, count: usize) -> SchedulerIterator<'_> {
        SchedulerIterator::new(self, count)
    }
}

impl From<&[SpanOrSingular]> for Scheduler {
    fn from(val: &[SpanOrSingular]) -> Self {
        let mut tq = Scheduler::new(val.len());
        val.iter().for_each(|e| tq.push(e.to_owned()));
        tq
    }
}
impl From<Vec<SpanOrSingular>> for Scheduler {
    fn from(val: Vec<SpanOrSingular>) -> Self {
        let mut tq = Scheduler::new(val.len());
        val.iter().for_each(|e| tq.push(e.to_owned()));
        tq
    }
}

#[derive(Default)]
pub enum SchedulerIteratorState {
    #[default]
    INIT,
    ZONE {
        end: RelativeSampleTime,
    },
}

pub struct SchedulerIterator<'a> {
    queue: &'a mut Scheduler,
    count: usize,
    state: SchedulerIteratorState,
}

impl<'a> SchedulerIterator<'a> {
    pub fn new(queue: &'a mut Scheduler, count: usize) -> Self {
        Self {
            queue,
            count,
            state: Default::default(),
        }
    }
}

impl std::iter::Iterator for SchedulerIterator<'_> {
    type Item = SpanOrSingular;

    fn next(&mut self) -> Option<Self::Item> {
        let count: RelativeSampleTime = self.count.into();
        match self.state {
            SchedulerIteratorState::INIT => {
                if !self.queue.span_queue.is_empty() {
                    let (span, command) = self.queue.span_queue.remove(0);
                    if span.end >= count {
                        // Span exceeds self.count

                        // So we first part the zone
                        let (span_tuple_a, span_tuple_b) = command.part(span, count);

                        // Insert back in the later part of the zone
                        self.queue.span_queue.insert(0, span_tuple_b);

                        // Update the state
                        self.state = SchedulerIteratorState::ZONE {
                            end: span_tuple_a.0.end,
                        };

                        // Return the first part of the zone
                        Some(SpanOrSingular::Span(span_tuple_a))
                    } else {
                        // Span does not exceed self.count

                        // Update the state
                        self.state = SchedulerIteratorState::ZONE { end: span.end };

                        Some(SpanOrSingular::Span((span, command)))
                    }
                } else {
                    todo!()
                }
            }
            SchedulerIteratorState::ZONE { end: zone_end } => {
                // Check if we still got a singular item
                match self.queue.singular_queue.first() {
                    Some(Singular { start, command }) => {
                        // We got a singular item, is that still in our current zone?
                        if start < &zone_end {
                            Some(SpanOrSingular::Singular(
                                self.queue.singular_queue.remove(0),
                            ))
                        } else {
                            todo!()
                        }
                    }
                    None => {
                        // TODO: Maybe we need to check if there might be another zone we can still return?
                        // Or probably also continue a previous partial zone?
                        return None;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{borrow::Borrow, ops::Deref};

    use assert_no_alloc::*;
    use chrono::TimeZone;

    use crate::scheduler::{SpanCommandGain, SpanCommandTempo};

    use super::{Scheduler, Singular, SingularCommand, Span, SpanCommand, SpanOrSingular};

    use pretty_assertions::{assert_eq, assert_ne};

    #[test]
    fn check_scheduler_zone_part() {
        let (span, command): (Span, SpanCommand) = (
            Span {
                start: 12.into(),
                end: 24.into(),
            },
            SpanCommandTempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            }
            .into(),
        );

        let (zone_a, zone_b) = command.part(span, 15.into());
        assert_eq!(
            zone_a,
            (
                Span {
                    start: 12.into(),
                    end: 15.into(),
                },
                SpanCommandTempo {
                    tempo_start: 1.0,
                    tempo_end: 1.25,
                    ramp: true,
                }
                .into()
            )
        );
        assert_eq!(
            zone_b,
            (
                Span {
                    start: 15.into(),
                    end: 24.into()
                },
                SpanCommandTempo {
                    tempo_start: 1.25,
                    tempo_end: 2.0,
                    ramp: true,
                }
                .into()
            )
        );
    }

    #[test]
    fn check_scheduler_push_overlapping_tempo_spans() {
        let mut time_queue = Scheduler::new(16);

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 12.into(),
                end: 24.into(),
            },
            SpanCommandTempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            }
            .into(),
        )));

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 20.into(),
                end: 30.into(),
            },
            SpanCommandTempo {
                tempo_start: 2.0,
                tempo_end: 1.0,
                ramp: true,
            }
            .into(),
        )));

        assert_eq!(
            time_queue.span_queue,
            vec![
                (
                    Span {
                        start: 12.into(),
                        end: 24.into(),
                    },
                    SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                ),
                (
                    Span {
                        start: 24.into(),
                        end: 30.into(),
                    },
                    SpanCommandTempo {
                        tempo_start: 2.0,
                        tempo_end: 1.0,
                        ramp: true,
                    }
                    .into(),
                )
            ]
        )
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_and_tempo_spans() {
        let mut time_queue = Scheduler::new(16);

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 12.into(),
                end: 24.into(),
            },
            SpanCommandGain {
                gain_start: 0.0,
                gain_end: 1.0,
            }
            .into(),
        )));

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 20.into(),
                end: 30.into(),
            },
            SpanCommandTempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            }
            .into(),
        )));

        assert_eq!(
            time_queue.span_queue,
            vec![
                (
                    Span {
                        start: 12.into(),
                        end: 24.into(),
                    },
                    SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                ),
                (
                    Span {
                        start: 24.into(),
                        end: 30.into(),
                    },
                    SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                )
            ]
        )
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_spans() {
        let mut time_queue = Scheduler::new(16);

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 12.into(),
                end: 24.into(),
            },
            SpanCommandGain {
                gain_start: 0.0,
                gain_end: 1.0,
            }
            .into(),
        )));

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 20.into(),
                end: 30.into(),
            },
            SpanCommandGain {
                gain_start: 0.0,
                gain_end: 1.0,
            }
            .into(),
        )));

        assert_eq!(
            time_queue.span_queue,
            vec![
                (
                    Span {
                        start: 12.into(),
                        end: 20.into(),
                    },
                    SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                ),
                (
                    Span {
                        start: 24.into(),
                        end: 30.into(),
                    },
                    SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                )
            ]
        )
    }

    #[test]
    fn check_scheduler_zone_followed_by_singular() {
        let mut time_queue = Scheduler::new(16);

        time_queue.push(SpanOrSingular::Span((
            Span {
                start: 12.into(),
                end: 24.into(),
            },
            SpanCommandTempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            }
            .into(),
        )));

        time_queue.push(SpanOrSingular::Singular(Singular {
            start: 12.into(),
            command: SingularCommand::BeatJump(2.0),
        }));

        {
            let mut iter = time_queue.iter(128);
            assert_eq!(
                iter.next(),
                Some(
                    (
                        Span {
                            start: 12.into(),
                            end: 24.into(),
                        },
                        SpanCommandTempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                        .into()
                    )
                        .into()
                )
            );
            assert_eq!(
                iter.next(),
                Some(
                    Singular {
                        start: 12.into(),
                        command: SingularCommand::BeatJump(2.0),
                    }
                    .into()
                )
            );
            assert_eq!(iter.next(), None);
        }

        assert!(time_queue.singular_queue.is_empty());
        assert!(time_queue.span_queue.is_empty());
    }

    #[test]
    fn check_scheduler_partial_zone_followed_by_singular() {
        let mut time_queue = Scheduler::from(vec![
            (
                Span {
                    start: 12.into(),
                    end: 24.into(),
                },
                SpanCommandTempo {
                    tempo_start: 1.0,
                    tempo_end: 2.0,
                    ramp: true,
                }
                .into(),
            )
                .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);
        println!("hello");

        assert_eq!(
            time_queue.iter(14).collect::<Vec<SpanOrSingular>>(),
            vec![
                (
                    Span {
                        start: 12.into(),
                        end: 14.into(),
                    },
                    SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 1.0 + (2.0 / 12.0),
                        ramp: true,
                    }
                    .into()
                )
                    .into(),
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into()
            ]
        );

        assert!(time_queue.singular_queue.is_empty());
        assert_eq!(
            time_queue.span_queue,
            vec![(
                Span {
                    start: 14.into(),
                    end: 24.into()
                },
                SpanCommandTempo {
                    tempo_start: 1.0 + (2.0 / 12.0),
                    tempo_end: 2.0,
                    ramp: true,
                }
                .into()
            ),]
        );
    }
}
