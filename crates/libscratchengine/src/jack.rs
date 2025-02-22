use eframe::egui::style::Interaction;
use jack::{jack_sys::jackctl_parameter_get_long_description, AudioOut, MidiIn, Port, RawMidi};
use rtrb::{Consumer, Producer};
use tracing::{debug, info};

use crate::{scratch_engine::ScratchEngine, LowPass};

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
    scratch_engine: ScratchEngine,
    jogwheel: Jogwheel,
    jogwheel_accum: i64,
    player: DummyPlayer,
    frame_time: u32,
}

impl JackProcessHandler {
    fn handle_midi(&mut self, _client: &jack::Client, ps: &jack::ProcessScope) {
        let frame = ps.last_frame_time();
        let midi_in_port = &self.midi_in;
        for midi in midi_in_port.iter(ps) {
            let midi: Midi = midi.into();
            debug!("midi={midi:?}");
            let r#type = midi.bytes.0 >> 4;
            match midi.bytes {
                (_status, 0x51, value) if r#type == 0xB => {
                    let value = value as i32 - 64;
                    self.jogwheel.tick(midi.time, value);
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

        if let Some(tempo) = self
            .jogwheel
            .process(sample_rate_out as f64, frame_size as usize)
        {
            self.player.set_tempo(tempo as f64);
        }
        self.player
            .process(frame_size as f64, sample_rate_out as f64);

        self.producer_event.push(Event::PlayerPosition {
            time: self.frame_time + frame_size,
            position_secs: self.player.position_seconds,
        });
        self.producer_event.push(Event::PlayerTempo {
            time: self.frame_time + frame_size,
            tempo: self.player.tempo,
        });
        self.producer_event.push(Event::JogAccum {
            time: self.frame_time + frame_size,
            value: self.jogwheel_accum,
        });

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
            scratch_engine: ScratchEngine::new(0.8, jack_client.sample_rate()),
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
        let frame_size_seconds = frame_size_samples / sample_rate;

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

    pub fn accum(&self) -> f32 {
        0.0
    }

    pub fn jogwheel_angle(&self) -> f32 {
        position_seconds_to_jogwheel_interval(self.position_seconds)
    }
}

pub struct Jogwheel {
    rpm: f32,
    intervals_per_round: usize,

    filter: LowPass,

    received_tick: bool,
    is_scratching: bool,
    last_tempo: f32,

    interval_collector: f64,
}

impl Jogwheel {
    pub fn new(intervals_per_round: usize, rpm: f32) -> Self {
        Self {
            intervals_per_round,
            rpm,

            filter: LowPass::new(0.8),

            received_tick: false,
            is_scratching: false,
            last_tempo: 0.0,
            interval_collector: 0.0,
        }
    }

    pub fn set_scratching(&mut self, is_scratching: bool) {
        self.is_scratching = is_scratching;
        self.received_tick = true;
    }

    pub fn scratching(&self) -> bool {
        self.is_scratching
    }

    pub fn tick(&mut self, _time: u32, interval: i32) {
        self.interval_collector += self.filter.insert(interval as f64);
        self.received_tick = true;
    }

    /// Return the relative tempo change
    pub fn process(&mut self, sample_rate: f64, frame_size: usize) -> Option<f32> {
        if self.received_tick {
            self.received_tick = false;

            let intervals_per_second_for_tempo_one =
                (self.intervals_per_round as f32 * self.rpm as f32) / 60.;
            let frame_size_seconds = frame_size as f64 / sample_rate;

            // // let tempo = self.interval_collector as f32
            //     * (intervals_per_second_for_tempo_one * frame_size_seconds as f32);
            let tempo = (self.interval_collector / frame_size_seconds) as f32
                * (1. / intervals_per_second_for_tempo_one);

            self.last_tempo = tempo;
            self.interval_collector = 0.;

            Some(tempo)
        } else if self.last_tempo != 0.0 {
            let tempo = 0.0;

            self.last_tempo = tempo;
            self.interval_collector = 0.;
            Some(tempo)
        } else {
            None
        }
    }
}

pub fn position_seconds_to_jogwheel_interval(position_seconds: f64) -> f32 {
    let ROUNDS_PER_SECOND: f64 = ROUNDS_PER_MINUTE / 60.0;
    let position_rounds = (position_seconds * ROUNDS_PER_SECOND) as f32;
    let position_interval = position_rounds * INTERVALS_PER_ROUND as f32;

    // println!("position_angle={position_interval}");
    position_interval
}

pub fn position_seconds_to_jogwheel_angle(position_seconds: f64) -> f32 {
    position_seconds_to_jogwheel_interval(position_seconds) / INTERVALS_PER_ROUND as f32 * 360.0
}
