use num_derive::NumOps;
use serde::{Deserialize, Serialize};

use crate::state::PlayerStateMetadata;

/// Different ways to modify the [`crate::Player`]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum PlayerCommand {
    /// Move/Seek the playhead to a specific position
    Seek(Position),

    /// BeatSize is an alternative to Move/Seek with a settable size (beat_size)
    /// which can optionally jump with the loop. This is similar to beat jump on
    /// Traktor controllers.
    BeatSize(BeatSizeKind),

    /// Cue the track
    Cue(CueKind, Option<Time>),
    /// Put the player into reverse mode. This will make it play backwards.
    Reverse(bool),
    /// Set slip mode. When turned on this saves the current player state and
    /// when disabled returns to that. You can do cool DJ effects with this.
    Slip(bool, Option<Time>),
    /// Put into play mode
    Play(
        /// Some(true) for playing, Some(false) for pausing, None for inverting.
        Option<bool>,
        /// Set to some position to play from. None for keeping current position.
        Option<Time>,
    ),
    /// Change the tempo
    Tempo(TempoKind),
    /// Load a file into this player
    Load {
        /// Path to file
        // TODO: Shall this be a [`std::path::Path`] ?
        path: String,
        /// Set to Some(true) to play immediatly after loaded
        play: Option<bool>,
    },
    Nudge(NudgeKind),
    Loop(LoopKind),
    JogWheel(JogWheelKind),
    SetMetadata(PlayerStateMetadata),
    SetMarkPlayed(bool),
}

/// A generic time container over different units.
#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq)]
pub enum Time {
    /// Time unit in beats.
    Beat(f32),
    /// Time unit in samples.
    // TODO: Is this in relation to the original sample rate of the
    /// loaded song? Or to the resampled?
    Sample(i64),
    /// Time unit in seconds
    // TODO: Maybe Seconds is a better name?
    Seconds(f32),
}

#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq, NumOps)]
pub struct Beat(pub f32);

impl Beat {
    pub fn into_f32(&self) -> f32 {
        self.0
    }

    pub fn into_usize(&self) -> usize {
        self.0 as usize
    }

    pub fn into_time(self) -> Time {
        self.into()
    }
}

impl Into<Time> for Beat {
    fn into(self) -> Time {
        Time::Beat(self.0)
    }
}

impl Time {
    pub fn to_sample(&self, sample_rate: usize, bpm: Option<f32>) -> i64 {
        match self {
            Time::Beat(beat) => {
                let one_beat_in_samples = sample_rate as f32 * 60.0 / bpm.unwrap_or(1.0);
                (*beat * one_beat_in_samples) as i64
            }
            Time::Sample(sample) => *sample,
            Time::Seconds(time) => (*time * sample_rate as f32) as i64,
        }
    }

    pub fn to_beats(&self, sample_rate: usize, bpm: Option<f32>) -> f32 {
        match self {
            Time::Beat(beat) => *beat,
            Time::Sample(sample) => {
                let one_beat_in_samples = sample_rate as f32 * 60.0 / bpm.unwrap_or(1.0);
                *sample as f32 / one_beat_in_samples
            }
            Time::Seconds(time) => {
                let beats_per_second = bpm.unwrap_or(1.0) / 60.0;
                time * beats_per_second
            }
        }
    }

    pub fn to_seconds(&self, sample_rate: usize, bpm: Option<f32>) -> f32 {
        match self {
            Time::Beat(beats) => 60. / bpm.unwrap_or(123.) * beats,
            Time::Sample(samples) => *samples as f32 * sample_rate as f32,
            Time::Seconds(seconds) => *seconds,
        }
    }
}

/// Generic container to specificy an absolute or relative Position.
#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq)]
pub enum Position {
    Absolute(Time),
    Relative(Time),
}

impl Position {
    pub fn from_absolute_beats(beat: f32) -> Self {
        Self::Absolute(Time::Beat(beat))
    }
    pub fn from_relative_beats(beat: f32) -> Self {
        Self::Relative(Time::Beat(beat))
    }
    pub fn from_absolute_sample(sample: i64) -> Self {
        Self::Absolute(Time::Sample(sample))
    }
    pub fn from_relative_sample(sample: i64) -> Self {
        Self::Relative(Time::Sample(sample))
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
pub enum CueKind {
    /// This will set cue position and cue play the track
    Press,
    /// This will jump back to cue position if deck is not playing
    Release,
    /// Reset playhead to set cue position and always play
    Reset,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum TempoKind {
    /// Set absolute tempo
    Absolute(Tempo),
    /// Add or substract relative to the current tempo
    Relative(Tempo),

    Percent(Tempo),
}

pub type Tempo = f32;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum NudgeKind {
    Enable {
        direction: Direction,
        tempo_playing: Tempo,
        tempo_paused: Tempo,
    },
    Disable,
}

#[derive(Clone, Debug, Default, Copy, Deserialize, Serialize, PartialEq)]
pub enum Direction {
    #[default]
    Forward,
    Backward,
}

impl Direction {
    pub fn is_reverse(&self) -> bool {
        *self == Self::Backward
    }

    pub fn from_is_forward(is_forward: bool) -> Self {
        match is_forward {
            true => Direction::Forward,
            false => Direction::Backward,
        }
    }

    pub fn from_is_backward(is_backward: bool) -> Self {
        match is_backward {
            true => Direction::Backward,
            false => Direction::Forward,
        }
    }

    pub fn to_single_beat_f32(&self) -> f32 {
        match self {
            Direction::Forward => 1.0,
            Direction::Backward => -1.0,
        }
    }
}

macro_rules! implement_to_sign {
    ($fn_name:tt, $type:tt) => {
        impl Direction {
            pub fn $fn_name(&self) -> $type {
                match self {
                    Direction::Forward => 1 as $type,
                    Direction::Backward => -1 as $type,
                }
            }
        }
    };
}
implement_to_sign!(to_sign_f32, f32);
implement_to_sign!(to_sign_f64, f64);
implement_to_sign!(to_sign_i32, i32);
implement_to_sign!(to_sign_i64, i64);

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
pub enum ResizeKind {
    Multiply(f64),
    Length(Time),
}
impl ResizeKind {
    pub fn double() -> Self {
        Self::Multiply(2.0)
    }
    pub fn halve() -> Self {
        Self::Multiply(0.5)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum Conditional {
    Enable,
    Disable,
    Toggle,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum LoopSize {
    Absolute { position: Time, length: Time },
    Relative(Time),
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum LoopKind {
    /// Set a new loop
    /// With conditional this can be immediatly enabled/disabled
    /// Direction specifies if you want to have the
    /// loop in front of the playhead ([`Direction::Forward`]) or
    /// behind ([`Direction::Backward`])
    Set(Conditional, LoopSize, Direction),

    /// Resize an existing Loop
    Resize(ResizeKind, Direction),

    /// Enable/Disable/Toggle the current loop
    Enabled(Conditional),

    /// Remove the current loop
    Remove,

    /// Move the loop around
    Move(Time),
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct JogWheelKind {
    pub is_scratching: bool,
    pub interval: f64,
    pub direction_forward: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
pub enum BeatSizeKind {
    Jump {
        direction: Direction,
        with_loop: bool,
    },
    SetLoop(Direction),
    Resize(ResizeKind, Direction),
}
