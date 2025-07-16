mod midi;
pub mod midi_mapping;

#[macro_use]
mod register;
mod mappings;

pub use self::{
    mappings::*,
    midi::{MAX_MIDI, Midi},
    midi_mapping::{MidiMapping, MidiMappings},
};
