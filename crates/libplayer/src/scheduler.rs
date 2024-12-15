#![allow(clippy::expect_used)]
#![allow(clippy::panic)]
use std::{cell::RefCell, ops::Range, sync::Arc};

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
    pub command: SpanCommand,
}
impl Span {
    pub fn part(self, time_part: RelativeSampleTime) -> (Self, Self) {
        assert!(time_part >= self.start);
        assert!(time_part < self.end);
        match self.command {
            SpanCommand::Tempo {
                tempo_start,
                tempo_end,
                ramp,
            } => {
                // SpanCommand::Tempo is always linear
                // so we can linearly interpolate the tempo
                let delta: f32 = (self.end - self.start).into();
                let relative_part: f32 = (time_part - self.start).into();

                let ratio: f32 = relative_part / delta;

                let tempo_part = tempo_start * (1.0 + ratio);

                let a = Span {
                    start: self.start,
                    end: time_part,
                    command: SpanCommand::Tempo {
                        tempo_start,
                        tempo_end: tempo_part,
                        ramp,
                    },
                };

                let b = Span {
                    start: time_part,
                    end: self.end,
                    command: SpanCommand::Tempo {
                        tempo_start: tempo_part,
                        tempo_end,
                        ramp,
                    },
                };
                (a, b)
            }
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum SpanCommand {
    Tempo {
        tempo_start: f32,
        tempo_end: f32,
        ramp: bool,
    },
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
    Span(Span),
    Singular(Singular),
}

impl From<Span> for SpanOrSingular {
    fn from(value: Span) -> Self {
        Self::Span(value)
    }
}

impl From<Singular> for SpanOrSingular {
    fn from(value: Singular) -> Self {
        Self::Singular(value)
    }
}

pub struct Scheduler {
    pub singular_queue: Vec<Singular>,
    pub zone_queue: Vec<Span>,
}

impl Scheduler {
    pub fn new(size: usize) -> Self {
        let mut scheduler = Self {
            zone_queue: Vec::with_capacity(size),
            singular_queue: Vec::with_capacity(size),
        };
        // Call reset so we insert the Span 0 element
        scheduler.clear();
        scheduler
    }

    pub fn clear(&mut self) {
        self.singular_queue.clear();
        self.zone_queue.clear();
    }

    pub fn push(&mut self, item: SpanOrSingular) {
        match item {
            SpanOrSingular::Span(zone) => {
                //
                self.zone_queue.push(zone);
            }
            SpanOrSingular::Singular(singular) => {
                //
                self.singular_queue.push(singular)
            }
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
                if !self.queue.zone_queue.is_empty() {
                    let zone = self.queue.zone_queue.remove(0);
                    if zone.end >= count {
                        // Span exceeds self.count

                        // So we first part the zone
                        let (zone_a, zone_b) = zone.part(count);

                        // Insert back in the later part of the zone
                        self.queue.zone_queue.insert(0, zone_b);

                        // Update the state
                        self.state = SchedulerIteratorState::ZONE { end: zone_a.end };

                        // Return the first part of the zone
                        Some(SpanOrSingular::Span(zone_a))
                    } else {
                        // Span does not exceed self.count

                        // Update the state
                        self.state = SchedulerIteratorState::ZONE { end: zone.end };

                        Some(SpanOrSingular::Span(zone))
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

    use super::{Scheduler, Singular, SingularCommand, Span, SpanCommand, SpanOrSingular};

    use pretty_assertions::{assert_eq, assert_ne};

    #[test]
    fn check_scheduler_zone_part() {
        let zone = Span {
            start: 12.into(),
            end: 24.into(),
            command: SpanCommand::Tempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            },
        };

        let (zone_a, zone_b) = zone.part(15.into());
        assert_eq!(
            zone_a,
            Span {
                start: 12.into(),
                end: 15.into(),
                command: SpanCommand::Tempo {
                    tempo_start: 1.0,
                    tempo_end: 1.25,
                    ramp: true,
                },
            }
        );
        assert_eq!(
            zone_b,
            Span {
                start: 15.into(),
                end: 24.into(),
                command: SpanCommand::Tempo {
                    tempo_start: 1.25,
                    tempo_end: 2.0,
                    ramp: true,
                },
            }
        );
    }

    #[test]
    fn check_scheduler_zone_followed_by_singular() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(SpanOrSingular::Span(Span {
            start: 12.into(),
            end: 24.into(),
            command: SpanCommand::Tempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            },
        }));

        scheduler.push(SpanOrSingular::Singular(Singular {
            start: 12.into(),
            command: SingularCommand::BeatJump(2.0),
        }));

        {
            let mut iter = scheduler.iter(128);
            assert_eq!(
                iter.next(),
                Some(
                    Span {
                        start: 12.into(),
                        end: 24.into(),
                        command: SpanCommand::Tempo {
                            tempo_start: 1.0,
                            tempo_end: 2.0,
                            ramp: true,
                        }
                    }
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

        assert!(scheduler.singular_queue.is_empty());
        assert!(scheduler.zone_queue.is_empty());
    }

    #[test]
    fn check_scheduler_partial_zone_followed_by_singular() {
        let mut scheduler = Scheduler::from(vec![
            Span {
                start: 12.into(),
                end: 24.into(),
                command: SpanCommand::Tempo {
                    tempo_start: 1.0,
                    tempo_end: 2.0,
                    ramp: true,
                },
            }
            .into(),
            Singular {
                start: 12.into(),
                command: SingularCommand::BeatJump(2.0),
            }
            .into(),
        ]);
        println!("hello");

        assert_eq!(
            scheduler.iter(14).collect::<Vec<SpanOrSingular>>(),
            vec![
                Span {
                    start: 12.into(),
                    end: 14.into(),
                    command: SpanCommand::Tempo {
                        tempo_start: 1.0,
                        tempo_end: 1.0 + (2.0 / 12.0),
                        ramp: true,
                    }
                }
                .into(),
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into()
            ]
        );

        assert!(scheduler.singular_queue.is_empty());
        assert_eq!(
            scheduler.zone_queue,
            vec![Span {
                start: 14.into(),
                end: 24.into(),
                command: SpanCommand::Tempo {
                    tempo_start: 1.0 + (2.0 / 12.0),
                    tempo_end: 2.0,
                    ramp: true,
                }
            },]
        );
    }
}
