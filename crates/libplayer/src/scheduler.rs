#![allow(clippy::expect_used)]
#![allow(clippy::panic)]
use std::ops::{Range, Sub};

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
    pub tempo: Option<SpanCommandTempo>,
    pub gain: Option<SpanCommandGain>,
}

impl Span {
    pub fn part(self, time_part: RelativeSampleTime) -> (Span, Span) {
        assert!(time_part >= self.start);
        assert!(time_part < self.end);

        let delta: f32 = (self.end - self.start).into();
        let relative_part: f32 = (time_part - self.start).into();

        let ratio: f32 = relative_part / delta;

        let (a_gain, b_gain) = match self.gain {
            Some(gain) => {
                let (a, b) = gain.part(ratio);
                (Some(a), Some(b))
            }
            None => (None, None),
        };
        let (a_tempo, b_tempo) = match self.tempo {
            Some(tempo) => {
                let (a, b) = tempo.part(ratio);
                (Some(a), Some(b))
            }
            None => (None, None),
        };
        let a_span = Span {
            start: self.start,
            end: time_part,
            tempo: a_tempo,
            gain: a_gain,
        };

        let b_span = Span {
            start: time_part,
            end: self.end,
            tempo: b_tempo,
            gain: b_gain,
        };

        (a_span, b_span)
    }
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
    gain_start: f32,
    gain_end: f32,
}

impl SpanCommandGain {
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
    start: RelativeSampleTime,
    command: SingularCommand,
}

#[derive(Debug, PartialEq, Clone)]
pub enum SingularCommand {
    BeatJump(f32),
}

#[derive(Debug, PartialEq, Clone)]
enum SpanOrSingularCommand {
    SpanCommand(SpanCommand),
    SingularCommand(SingularCommand),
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
pub struct Scheduler {
    /// This queue holds all timed [`SpanOrSingularCommand`].
    /// To add a new timed command, use [`Scheduler::push`].
    /// All [`SpanOrSingularCommand`] are guaranteed to be ordered in this queue. This means:
    /// - A [`Singular`]s start time is always `>=` to a previous [`Singular`] or [`Span`]
    /// - Spans never overlap two or more [`Singular`] with different start time
    pub queue: Vec<SpanOrSingular>,
    last_tempo_span_index: Option<usize>,
    last_gain_span_index: Option<usize>,
    last_span_index: Option<usize>,
}

impl Scheduler {
    pub fn new(size: usize) -> Self {
        let mut scheduler = Self {
            queue: Vec::with_capacity(size),
            last_tempo_span_index: None,
            last_gain_span_index: None,
            last_span_index: None,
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
        self.last_span_index.and_then(|i| match self.queue.get(i) {
            Some(SpanOrSingular::Span(span)) => Some((i, span)),
            Some(SpanOrSingular::Singular(_)) => {
                panic!("self.last_tempo_span_index references a Singular. This should not happen");
            }
            _ => None,
        })
    }

    /// Get the last unspecified Span as mutable
    fn last_span_mut(&mut self) -> Option<(usize, &mut Span)> {
        self.last_span_index
            .and_then(|i| match self.queue.get_mut(i) {
                Some(SpanOrSingular::Span(span)) => Some((i, span)),
                Some(SpanOrSingular::Singular(_)) => {
                    panic!(
                        "self.last_tempo_span_index references a Singular. This should not happen"
                    );
                }
                _ => None,
            })
    }

    pub fn push_span(&mut self, span: Span) {
        self.queue.push(span.into());
        let insert_pos = self.queue.len().sub(1);

        // Update last*span indexes
        self.last_span_index = Some(insert_pos);
    }

    pub fn push(&mut self, item: SpanOrSingular) {
        match item {
            SpanOrSingular::Span(mut span) => {
                // Check that we don't overlap with the last span
                match self.last_span() {
                    Some((last_span_pos, last_span)) if span.start < last_span.end => {
                        warn!("Same kinded spans are overlapping.");
                        // We do overlap. This means we need to:
                        // - part the current Span at last_span.end
                        // - part the last span at span.start
                        // and then insert all those spans correctly

                        // Part current Span at last_span.end
                        let (span_command_a, span_command_b) = span.to_owned().part(last_span.end);

                        // Part last_span at span.start
                        let (last_span_command_a, last_span_command_b) =
                            last_span.to_owned().part(span.start);

                        // Overwrite last_span with the first half of the parted last_span
                        *(self.queue.get_mut(last_span_pos).expect("Unreachable")) =
                            last_span_command_a.into();

                        // Push remaining spans
                        self.push_span(last_span_command_b);
                        self.push_span(span_command_a);
                        self.push_span(span_command_b);
                    }
                    _ => {
                        // We don't overlap, so just push
                        self.push_span(span);
                    }
                };
            }
            SpanOrSingular::Singular(mut singular) => {
                // TODO: Check if we need to part last span
                match self.last_span_mut() {
                    Some((_pos, last_span)) if singular.start > last_span.start => {
                        // This singular starts after last_span.start, so we need to part last span at singular.start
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
                    _ => (),
                }
                self.queue.push(singular.into())
            }
        }
    }

    pub fn iter_next_span<'a>(&'a mut self, count: usize) -> Option<Range<usize>> {
        if self.queue.is_empty() {
            return None;
        }

        let mut start: usize = 0;
        let mut end = count;

        // Figure out the length for this span
        for (pos, span_or_singular) in self.queue.iter().enumerate() {
            match span_or_singular {
                SpanOrSingular::Span(_span) => {
                    end = pos;

                    break;
                }
                SpanOrSingular::Singular(singular) => start = singular.start.0,
            }
        }
        Some(start..end + 1)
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

struct SchedulerSpanIterator<'a> {
    scheduler: &'a mut Scheduler,
    start: RelativeSampleTime,
    end: RelativeSampleTime,
}

impl std::iter::Iterator for SchedulerSpanIterator<'_> {
    type Item = SpanOrSingularCommand;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }
}

pub fn linear_interpolation(point_a: f32, point_b: f32, ratio: f32) -> f32 {
    point_a * (1.0 - ratio) + (point_b * ratio)
}

#[cfg(test)]
mod tests {

    use crate::{
        scheduler::{SpanCommandGain, SpanCommandTempo},
        RelativeSampleTime,
    };

    use super::{Scheduler, Singular, SingularCommand, Span, SpanOrSingular};

    use pretty_assertions::{assert_eq, assert_ne};
    use test_log::test;

    #[test]
    fn check_scheduler_span_part() {
        #[inline]
        fn test_case(span: Span, time_part: usize, expect: (Span, Span)) {
            let spans = span.part(time_part.into());
            assert_eq!(spans, expect)
        }

        test_case(
            Span {
                start: 12.into(),
                end: 24.into(),
                tempo: None,
                gain: None,
            },
            15,
            (
                Span {
                    start: 12.into(),
                    end: 15.into(),
                    tempo: None,
                    gain: None,
                },
                Span {
                    start: 15.into(),
                    end: 24.into(),
                    tempo: None,
                    gain: None,
                },
            ),
        );

        test_case(
            Span {
                start: 12.into(),
                end: 24.into(),
                tempo: Some(SpanCommandTempo {
                    tempo_start: 1.0,
                    tempo_end: 2.0,
                    ramp: true,
                }),
                gain: None,
            },
            15,
            (
                Span {
                    start: 12.into(),
                    end: 15.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 1.25,
                        ramp: true,
                    }),
                    gain: None,
                },
                Span {
                    start: 15.into(),
                    end: 24.into(),
                    tempo: Some(SpanCommandTempo {
                        tempo_start: 1.25,
                        tempo_end: 2.0,
                        ramp: true,
                    }),
                    gain: None,
                },
            ),
        );

        test_case(
            Span {
                start: 12.into(),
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
            },
            15,
            (
                Span {
                    start: 12.into(),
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
                },
                Span {
                    start: 15.into(),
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
                },
            ),
        );
    }

    #[test]
    fn check_scheduler_push_overlapping_tempo_spans() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(SpanOrSingular::Span(Span {
            start: 12.into(),
            end: 24.into(),
            tempo: Some(SpanCommandTempo {
                tempo_start: 1.0,
                tempo_end: 2.0,
                ramp: true,
            }),
            gain: None,
        }));

        scheduler.push(SpanOrSingular::Span(Span {
            start: 20.into(),
            end: 30.into(),
            tempo: Some(SpanCommandTempo {
                tempo_start: 2.0,
                tempo_end: 1.0,
                ramp: true,
            }),
            gain: None,
        }));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 12.into(),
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
                Span {
                    start: 24.into(),
                    end: 30.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 2.0,
                        tempo_end: 1.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None
                }
                .into(),
            ]
        )
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_and_tempo_spans() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(
            Span {
                start: 12.into(),
                end: 24.into(),
                gain: SpanCommandGain {
                    gain_start: 0.0,
                    gain_end: 1.0,
                }
                .into(),
                tempo: None,
            }
            .into(),
        );

        scheduler.push(
            Span {
                start: 20.into(),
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
        );

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 12.into(),
                    end: 20.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 2.0 / 3.0,
                    }
                    .into(),
                    tempo: None
                }
                .into(),
                Span {
                    start: 20.into(),
                    end: 24.into(),
                    gain: SpanCommandGain {
                        gain_start: 2.0 / 3.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None
                }
                .into(),
                Span {
                    start: 20.into(),
                    end: 24.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 1.4,
                        ramp: true,
                    }
                    .into(),
                    gain: None
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: 30.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.4,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None
                }
                .into()
            ]
        )
    }

    #[test]
    fn check_scheduler_push_overlapping_gain_spans() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(
            Span {
                start: 12.into(),
                end: 24.into(),
                gain: SpanCommandGain {
                    gain_start: 0.0,
                    gain_end: 1.0,
                }
                .into(),
                tempo: None,
            }
            .into(),
        );

        assert_eq!(scheduler.last_tempo_span_index, None);
        assert_eq!(scheduler.last_gain_span_index, Some(0));
        assert_eq!(scheduler.last_span_index, Some(0));

        scheduler.push(
            Span {
                start: 20.into(),
                end: 30.into(),
                gain: SpanCommandGain {
                    gain_start: 0.0,
                    gain_end: 1.0,
                }
                .into(),
                tempo: None,
            }
            .into(),
        );

        assert_eq!(scheduler.last_tempo_span_index, None);
        assert_eq!(scheduler.last_gain_span_index, Some(1));
        assert_eq!(scheduler.last_span_index, Some(1));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 12.into(),
                    end: 24.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None
                }
                .into(),
                Span {
                    start: 24.into(),
                    end: 30.into(),
                    gain: SpanCommandGain {
                        gain_start: 0.0,
                        gain_end: 1.0,
                    }
                    .into(),
                    tempo: None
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
        );

        scheduler.push(SpanOrSingular::Singular(Singular {
            start: 12.into(),
            command: SingularCommand::BeatJump(2.0),
        }));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 12.into(),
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
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into()
            ],
        )
    }

    #[test]
    fn check_scheduler_push_span_followed_by_parting_singular() {
        let mut scheduler = Scheduler::new(16);

        scheduler.push(
            Span {
                start: 12.into(),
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
        );

        scheduler.push(SpanOrSingular::Singular(Singular {
            start: 14.into(),
            command: SingularCommand::BeatJump(2.0),
        }));

        assert_eq!(
            scheduler.queue,
            vec![
                Span {
                    start: 12.into(),
                    end: 14.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 1.0 + (2.0 / 10.0),
                        ramp: true,
                    }
                    .into(),
                    gain: None
                }
                .into(),
                Span {
                    start: 14.into(),
                    end: 20.into(),
                    tempo: SpanCommandTempo {
                        tempo_start: 1.0,
                        tempo_end: 2.0,
                        ramp: true,
                    }
                    .into(),
                    gain: None
                }
                .into(),
                Singular {
                    start: 12.into(),
                    command: SingularCommand::BeatJump(2.0),
                }
                .into()
            ],
        )
    }

    // #[test]
    // fn check_scheduler_push_span_followed_by_singular() {
    //     let mut scheduler = Scheduler::from(vec![
    //         (
    //             Span {
    //                 start: 12.into(),
    //                 end: 24.into(),
    //             },
    //             SpanCommandTempo {
    //                 tempo_start: 1.0,
    //                 tempo_end: 2.0,
    //                 ramp: true,
    //             }
    //             .into(),
    //         )
    //             .into(),
    //         Singular {
    //             start: 12.into(),
    //             command: SingularCommand::BeatJump(2.0),
    //         }
    //         .into(),
    //     ]);

    //     assert_eq!(
    //         scheduler.iter(14).collect::<Vec<SpanOrSingular>>(),
    //         vec![
    //             (
    //                 Span {
    //                     start: 12.into(),
    //                     end: 14.into(),
    //                 },
    //                 SpanCommandTempo {
    //                     tempo_start: 1.0,
    //                     tempo_end: 1.0 + (2.0 / 12.0),
    //                     ramp: true,
    //                 }
    //                 .into()
    //             )
    //                 .into(),
    //             Singular {
    //                 start: 12.into(),
    //                 command: SingularCommand::BeatJump(2.0),
    //             }
    //             .into()
    //         ]
    //     );

    //     assert_eq!(
    //         scheduler.queue,
    //         vec![(
    //             Span {
    //                 start: 14.into(),
    //                 end: 24.into()
    //             },
    //             SpanCommandTempo {
    //                 tempo_start: 1.0 + (2.0 / 12.0),
    //                 tempo_end: 2.0,
    //                 ramp: true,
    //             }
    //             .into()
    //         )
    //             .into(),]
    //     );
    // }
}
