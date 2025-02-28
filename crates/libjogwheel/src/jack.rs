use std::convert::Into;

use jack::{AudioOut, MidiIn, Port, RawMidi};
use libsampleaccurate::{
    sample_accurate::{SampleAccurateIterator, SampleAccurateTrait},
    timed_parameter::TimedParameterTrait,
};
use rtrb::{Consumer, Producer};
use tracing::{debug, info};

use crate::jogwheel::Jogwheel;

pub const INTERVALS_PER_ROUND: f64 = 2048.0;
pub const ROUNDS_PER_MINUTE: f64 = 33. + 1. / 3.;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Midi {
    time: u32,
    bytes: (u8, u8, u8),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Event {
    JogInterval { time: u32, value: i32 },
    JogTouch { time: u32 },
    JogRelease { time: u32 },
    JogPID { time: u32, value: f64 },
    JogAccum { time: u32, value: i64 },
    PlayerPosition { time: u32, position_secs: f64 },
    PlayerTempo { time: u32, tempo: f64 },
}
impl From<RawMidi<'_>> for Midi {
    fn from(value: RawMidi) -> Self {
        let bytes = (value.bytes[0], value.bytes[1], value.bytes[2]);
        Self {
            time: value.time,
            bytes,
        }
    }
}

/// JackProcessHandler responds to JACK's requests to generate new buffers
/// of audio to pass to the audio interface (or another JACK client).
struct JackProcessHandler {
    out_a_l: Port<AudioOut>,
    out_a_r: Port<AudioOut>,
    midi_in: Port<MidiIn>,
    producer_event: Producer<Event>,
    consumer_command: Consumer<Command>,
    jogwheel: Jogwheel,
    jogwheel_accum: i64,
    player: DummyPlayer,
    frame_time: u32,
}

impl JackProcessHandler {
    fn handle_midi(&mut self, _client: &jack::Client, ps: &jack::ProcessScope) {
        let midi_in_port = &self.midi_in;
        for midi in midi_in_port.iter(ps) {
            let midi: Midi = midi.into();
            debug!("midi={midi:?}");
            let r#type = midi.bytes.0 >> 4;
            match midi.bytes {
                (_status, 0x51, value) if r#type == 0xB => {
                    let value = value as i32 - 64;
                    self.jogwheel.interval(midi.time, value);
                    self.producer_event
                        .push(Event::JogInterval {
                            time: self.frame_time + midi.time,
                            value,
                        })
                        .expect("Failed pushing to gui channel");
                    self.jogwheel_accum += value as i64;
                    self.producer_event
                        .push(Event::JogAccum {
                            time: self.frame_time + midi.time,
                            value: self.jogwheel_accum,
                        })
                        .expect("Failed pushing to gui channel");
                }
                (_status, 0x51, 64) if r#type == 0x9 => {
                    debug!("jog touch");
                    self.producer_event
                        .push(Event::JogTouch {
                            time: self.frame_time + midi.time,
                        })
                        .expect("Failed pushing to gui channel");
                }
                (_status, 0x51, 0) if r#type == 0x8 => {
                    debug!("jog release");
                    self.producer_event
                        .push(Event::JogRelease {
                            time: self.frame_time + midi.time,
                        })
                        .expect("Failed pushing to gui channel");
                }
                _ => (),
            }
        }
    }
}

impl jack::ProcessHandler for JackProcessHandler {
    fn process(&mut self, client: &jack::Client, ps: &jack::ProcessScope) -> jack::Control {
        //assert_no_alloc::assert_no_alloc(|| {

        let sample_rate_out = client.sample_rate();
        let frame_size = ps.n_frames();

        self.jogwheel.set_sample_rate(sample_rate_out as u32);

        while !self.consumer_command.is_empty() {
            let command = self.consumer_command.pop().expect("Failed popping");
            match command {
                Command::Reset => {
                    self.jogwheel_accum = 0;
                    self.player = DummyPlayer::new();
                    self.jogwheel =
                        Jogwheel::new(INTERVALS_PER_ROUND as usize, ROUNDS_PER_MINUTE as f32)
                }
            }
        }

        self.handle_midi(client, ps);

        self.jogwheel.check(frame_size).ok();
        let mut span_iterator = SampleAccurateIterator::new(frame_size.into());
        while let Some(span) = span_iterator.next2(&self.jogwheel) {
            let chunk_size: u32 = Into::<u32>::into(span.end) - Into::<u32>::into(span.start);
            let time = span.end;
            let tempo = self.jogwheel.timed_tempo.value_at(time) as f64;
            self.player.set_tempo(tempo);
            self.producer_event
                .push(Event::PlayerTempo {
                    time: self.frame_time + Into::<u32>::into(time),
                    tempo,
                })
                .unwrap();

            println!("chunk size chunk_size={chunk_size} time={time} tempo={tempo}");

            self.player
                .process(chunk_size as f64, sample_rate_out as f64);
            self.producer_event
                .push(Event::PlayerPosition {
                    time: self.frame_time + frame_size,
                    position_secs: self.player.position_seconds,
                })
                .unwrap();
        }
        self.jogwheel.advance_until(frame_size);

        self.producer_event
            .push(Event::JogAccum {
                time: self.frame_time + frame_size,
                value: self.jogwheel_accum,
            })
            .unwrap();

        self.frame_time += frame_size;

        jack::Control::Continue
    }

    fn buffer_size(&mut self, _: &jack::Client, buffer_size_frames: jack::Frames) -> jack::Control {
        info!("buffer size changed to {buffer_size_frames} frames");
        jack::Control::Continue
    }
}

pub enum Command {
    Reset,
}

/// JackBackend initializes a new JACK client, creates and connects its ports,
/// and tells JACK to start processing.
pub struct JackBackend {
    _async_client: jack::AsyncClient<(), JackProcessHandler>,
    pub consumer_event: Consumer<Event>,
    pub producer_command: Producer<Command>,
}

impl JackBackend {
    pub fn new() -> JackBackend {
        let (producer_event, consumer_event) = rtrb::RingBuffer::new(1024);
        let (producer_command, consumer_command) = rtrb::RingBuffer::new(1024);
        let (jack_client, _status) =
            jack::Client::new("scratchengine", jack::ClientOptions::NO_START_SERVER).unwrap();

        macro_rules! register_port_audio_out {
            ($name:expr) => {
                jack_client
                    .register_port($name, jack::AudioOut)
                    .expect(&format!("Failed registering audio out port {}", $name))
            };
        }
        macro_rules! register_port_midi_in {
            ($name:expr) => {
                jack_client
                    .register_port($name, jack::MidiIn)
                    .expect(&format!("Failed registering midi in port {}", $name))
            };
        }
        let out_a_l = register_port_audio_out!("deck_a_L");
        let out_a_r = register_port_audio_out!("deck_a_R");

        let midi_in = register_port_midi_in!("sc2000");

        let process_handler = JackProcessHandler {
            out_a_l,
            out_a_r,
            midi_in,
            producer_event,
            jogwheel: Jogwheel::new(INTERVALS_PER_ROUND as usize, ROUNDS_PER_MINUTE as f32),
            player: DummyPlayer::new(),
            frame_time: 0,
            jogwheel_accum: 0,
            consumer_command,
        };

        let async_client = jack_client.activate_async((), process_handler).unwrap();
        // activate_async consumes the client but it is still needed below.

        JackBackend {
            _async_client: async_client,
            consumer_event,
            producer_command,
        }
    }
}

struct DummyPlayer {
    old_tempo: f64,
    tempo: f64,
    position_seconds: f64,
}

impl DummyPlayer {
    pub fn new() -> Self {
        Self {
            tempo: 0.0,
            old_tempo: 0.0,
            position_seconds: 0.0,
        }
    }

    pub fn set_tempo(&mut self, tempo: f64) {
        self.tempo = tempo;
    }

    pub fn process(&mut self, frame_size_samples: f64, sample_rate: f64) {
        let old_tempo_progress_samples = self.old_tempo;
        let relative_progress_samples =
            (frame_size_samples.powi(2) * (self.tempo - self.old_tempo).powi(2)).sqrt()
                * self.tempo.signum();

        let absolute_progress_samples = old_tempo_progress_samples + relative_progress_samples;
        let absolute_progress_seconds = absolute_progress_samples / sample_rate;

        self.position_seconds += absolute_progress_seconds;
        if relative_progress_samples > 0. {
            // println!("relative_progress_sampless={}", relative_progress_samples);
            // println!("position_seconds={}", self.position_seconds);
            // println!("tempo={}", self.tempo);
            // println!("position_angle={}", self.jogwheel_angle());
        }
    }
}

pub fn position_seconds_to_position_rounds(position_seconds: f64) -> f64 {
    position_seconds * rounds_per_second()
}

pub fn position_seconds_to_jogwheel_interval(position_seconds: f64) -> f64 {
    let position_rounds = position_seconds_to_position_rounds(position_seconds);
    position_rounds * INTERVALS_PER_ROUND
}

pub fn position_seconds_to_jogwheel_angle(position_seconds: f64) -> f64 {
    position_seconds_to_jogwheel_interval(position_seconds) / INTERVALS_PER_ROUND * 360.0
}

pub fn position_interval_to_jogwheel_angle(position_interval: f64) -> f64 {
    (position_interval / INTERVALS_PER_ROUND)
}

pub fn position_interval_to_rounds(position_interval: f64) -> f64 {
    (position_interval / INTERVALS_PER_ROUND)
}

pub fn rounds_per_second() -> f64 {
    ROUNDS_PER_MINUTE / 60.0
}

pub fn position_interval_to_position_seconds(position_interval: f64) -> f64 {
    position_interval_to_rounds(position_interval) / rounds_per_second()
}
