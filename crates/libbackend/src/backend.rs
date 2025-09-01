use libplayer::{Beat, BeatPosition, PlayerCommand, PlayerStateMetadata, Time};
use rtrb::{Consumer, Producer};
use serde::{Deserialize, Serialize};
use std::{
    any::Any,
    collections::VecDeque,
    env,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use crate::{
    audio_engine::{AudioEngineCommand, AudioEngineToGUIMessage},
    command::Command,
    error::BackendError,
    keyboardbindings::{
        Deck, KeyboardBindings, LCDJKeyCode, LCDJKeyCombination, key_event::LCDJKeyEvent,
    },
    library::{Library, LibraryCommand, LibraryEvent, MarkPlayedKind},
    state::{
        DEFAULT_WAVEFORM_SPAN_BEATS, MAX_WAVEFORM_SPAN_BEATS, MIN_WAVEFORM_SPAN_BEATS,
        MainMenuState, PopupResult, PopupState, PopupTrait, State, WaveformMode,
    },
};

const FROM_AUDIO_RECV_LOOP_SLEEP: Duration = Duration::from_millis(1000 / 30);

pub type DeckIndex = usize;

#[derive(Debug)]
pub enum BeatSize {
    Absolute(f32),
    Double,
    Halve,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum BackendCommand {
    SelectDeck(DeckIndex),
    CloneDeck {
        from: DeckIndex,
        to: DeckIndex,
        sync_selected_deck: bool,
    },
    WaveformMode(Option<WaveformMode>),
    WaveformSpan(WaveformSpan),
    MarkDeckPlayed(Deck, Option<bool>),
    FullScreen(Option<bool>),
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum WaveformSpan {
    Double,
    Halve,
    Reset,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum BackendEvent {
    ClearImages,
    FullScreen(Option<bool>),
}

/// Start and control the backend.
/// This starts multiple threads including the audio thread.
pub struct Backend {
    stop: Arc<AtomicBool>,
    to_audio_dispatcher_thread: JoinHandle<()>,
    from_audio_dispatcher_thread: JoinHandle<()>,
    pub to_audio_mpsc_tx: crossbeam::channel::Sender<AudioEngineCommand>,
    from_audio_mpsc_rx: crossbeam::channel::Receiver<AudioEngineToGUIMessage>,
    #[allow(dead_code)]
    from_audio_mpsc_tx: crossbeam::channel::Sender<AudioEngineToGUIMessage>,
    pub state: State,
    pub library: Library,

    pub keyboard_bindings: KeyboardBindings,

    pub event_queue: VecDeque<BackendEvent>,
}

impl Backend {
    pub fn new(
        mut from_audio_rx: Consumer<AudioEngineToGUIMessage>,
        mut to_audio_tx: Producer<AudioEngineCommand>,
    ) -> Result<Self, BackendError> {
        let (to_audio_mpsc_tx, to_audio_mpsc_rx) = crossbeam::channel::bounded(2048);
        let (from_audio_mpsc_tx, from_audio_mpsc_rx) = crossbeam::channel::bounded(2048);

        let stop = Arc::new(AtomicBool::new(false));

        let cloned_stop = stop.clone();
        let to_audio_dispatcher_thread = std::thread::spawn(move || {
            debug!("to_audio_dispatcher_thread started");
            while !cloned_stop.load(Ordering::Relaxed) {
                if let Ok(to_audio_message) = to_audio_mpsc_rx.recv() {
                    to_audio_tx.push(to_audio_message).unwrap();
                }
            }
            debug!("to_audio_dispatcher_thread stopped");
        });

        let cloned_stop = stop.clone();
        let from_audio_mpsc_tx_clone = from_audio_mpsc_tx.clone();
        let from_audio_dispatcher_thread = std::thread::spawn(move || {
            debug!("from_audio_dispatcher_thread started");
            while !cloned_stop.load(Ordering::Relaxed) {
                if let Ok(message) = from_audio_rx.pop() {
                    if let Err(err) = from_audio_mpsc_tx_clone.send(message) {
                        debug!("channel `from_audio_mpsc_tx closed` with err={err}");
                        break;
                    };
                } else {
                    std::thread::sleep(FROM_AUDIO_RECV_LOOP_SLEEP);
                }
            }
            debug!("from_audio_dispatcher_thread stopped");
        });

        // Load keyboard bindings
        let keyboard_bindings = if let Some(config_dir) = dirs::config_dir() {
            match std::fs::read_to_string(config_dir.join("librecdj/keyboard.ron")) {
                Ok(input) => match KeyboardBindings::load_from_str(&input) {
                    Ok(keyboard_bindings) => keyboard_bindings,
                    Err(err) => {
                        panic!(
                            "Failed loading keyboard bindings.\n{}",
                            err.to_pretty_error(&input)
                        );
                    }
                },
                Err(_) => KeyboardBindings::default(),
            }
        } else {
            KeyboardBindings::default()
        };

        let library_path = env::var("LIBRARY")
            .map(PathBuf::from)
            .map_err(|_| BackendError::LibraryEnvironmentVariableNotSet)?;

        let history_path = env::var("HISTORY").ok().map(PathBuf::from);

        Ok(Self {
            stop,
            to_audio_dispatcher_thread,
            from_audio_dispatcher_thread,
            to_audio_mpsc_tx,
            from_audio_mpsc_rx,
            from_audio_mpsc_tx,
            state: State::default(),
            library: Library::new(library_path, history_path),
            keyboard_bindings,
            event_queue: VecDeque::new(),
        })
    }

    pub fn calculate_state(&mut self) {
        // trace!("Calculating state");
        let mut state_changed = false;
        // trace!("Processing messages from audio thread");
        while let Ok(message) = self.from_audio_mpsc_rx.try_recv() {
            state_changed = true;
            // debug!("message={message:?}");

            match message {
                AudioEngineToGUIMessage::PlayerStates(player_states) =>
                {
                    #[allow(clippy::needless_range_loop)]
                    for deck_index in 0..4 {
                        player_states[deck_index]
                            .clone_into(&mut self.state.decks[deck_index].player_state);
                    }
                }
                AudioEngineToGUIMessage::Waveform(deck_index, waveform) => {
                    debug!("Received waveform for deck {}", deck_index);
                    self.state.decks[deck_index].waveform = Some(waveform);
                }
                AudioEngineToGUIMessage::LibraryCommand(library_action) => {
                    self.library_command(library_action);
                }
                AudioEngineToGUIMessage::BackendCommand(backend_action) => {
                    self.backend_command(backend_action);
                }
            }
        }

        // trace!("Updating library state");
        self.library.update(&mut self.state.library);

        while let Some(event) = self.library.event() {
            debug!("Received library event. library_event={event:#?}");
            match event {
                LibraryEvent::Load {
                    deck_index,
                    file,
                    play,
                } => {
                    let main_bpm = self.calculate_main_bpm();
                    let sync_bpm = if main_bpm == 0.0 {
                        None
                    } else {
                        Some(main_bpm)
                    };
                    debug!("main_bpm={main_bpm:?} sync_bpm={sync_bpm:?}");
                    self.state.decks[deck_index].waveform.take();
                    let path = file.path;
                    self.deck_command(
                        deck_index,
                        PlayerCommand::Load {
                            path: path.clone(),
                            play: Some(play),
                        },
                    );
                    self.deck_command(deck_index, PlayerCommand::Play(Some(play), None));

                    if let Some(metadata) = &file.metadata {
                        self.state.decks[deck_index].metadata = metadata.clone().into();
                        self.state.decks[deck_index].path = path;
                    }
                    let bpm = file.metadata.and_then(|m| m.bpm);
                    if let (Some(bpm), Some(sync_bpm)) = (bpm, sync_bpm) {
                        let tempo = calculate_tempo_to_match_bpm(bpm, sync_bpm);
                        self.deck_command(
                            deck_index,
                            PlayerCommand::Tempo(libplayer::TempoKind::Absolute(tempo)),
                        );
                    }
                    self.deck_command(
                        deck_index,
                        PlayerCommand::SetMetadata(PlayerStateMetadata { bpm }),
                    );
                }
                LibraryEvent::SetMarkPlayed(path, played) => {
                    for index in 0..self.state.decks.len() {
                        let deck = &self.state.decks[index];
                        if deck.path == path {
                            self.audio_engine_command(AudioEngineCommand::Deck {
                                index,
                                time: 0,
                                command: PlayerCommand::SetMarkPlayed(played),
                            });
                        }
                    }
                }
                LibraryEvent::ClearImages => self.push_event(BackendEvent::ClearImages),
            }
        }

        for i in 0..4 {
            // Update [`BeatPosition`]
            let deck = &self.state.decks[i];
            let bpm = deck.player_state.bpm().unwrap_or(0.0);
            let playhead_secs = deck.player_state.playhead_secs().unwrap_or(0.0);
            self.state.beat[i].bpm = bpm;
            let cue_pos_secs = deck.player_state.cue_position_secs().unwrap_or(0.0);
            self.state.positions[i] = BeatPosition {
                position_secs: playhead_secs,
                first_beat_secs: cue_pos_secs,
                bpm: bpm as f64,
            };
        }

        self.state.beat[4].bpm = self.calculate_main_bpm();
        if state_changed {
            //debug!("calculate_state: state_changed: {:?}", self.state);
        }
        // trace!("Done calculating state");
    }

    fn calculate_main_bpm(&self) -> f32 {
        let mut count_bpm = [(0.0, 0); 4];

        for i in 0..4 {
            let is_playing = self.state.decks[i].player_state.playing();
            if !is_playing {
                continue;
            }

            let bpm = match self.state.decks[i].player_state.bpm() {
                Some(bpm) => bpm,
                None => continue,
            };

            // We only want and need a precision of 2 decimal places
            let bpm = (bpm * 100.0).round();
            #[allow(clippy::needless_range_loop)]
            for c in 0..4 {
                if count_bpm[c].0 == bpm {
                    count_bpm[c].1 += 1;
                    break;
                } else if count_bpm[c].0 == 0.0 {
                    count_bpm[c].0 = bpm;
                    count_bpm[c].1 = 1;
                    break;
                }
            }
        }
        count_bpm.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

        let main_bpm = if count_bpm[3].1 == 1 && count_bpm[2].1 == 1 {
            0.0
        } else {
            count_bpm.last().unwrap().0 / 100.0
        };

        if main_bpm == 0.0 {
            if let Some(first_loaded_deck) = self
                .state
                .decks
                .iter()
                .find(|deck| deck.player_state.loaded())
            {
                first_loaded_deck.player_state.bpm().unwrap_or(0.0)
            } else {
                0.0
            }
        } else {
            main_bpm
        }
    }

    pub(crate) fn push_event(&mut self, event: BackendEvent) {
        self.event_queue.push_back(event);
    }

    pub fn pop_event(&mut self) -> Option<BackendEvent> {
        self.event_queue.pop_front()
    }

    pub fn deck_command(&mut self, deck_index: usize, command: PlayerCommand) {
        self.audio_engine_command(AudioEngineCommand::Deck {
            index: deck_index,
            time: 0,
            command,
        });
    }

    pub fn library_command(&mut self, action: LibraryCommand) {
        if let Err(_err) = self.library.dispatch(action) {
            error!("GUI to library channel full");
        }
    }

    /// TODO: Move into AudioEngineCommand
    pub fn backend_command(&mut self, action: BackendCommand) {
        match action {
            BackendCommand::SelectDeck(deck) => {
                self.set_selected_deck(deck);
            }
            BackendCommand::WaveformMode(waveform_mode) => {
                self.state.waveform_state.mode = match waveform_mode {
                    Some(waveform_mode) => waveform_mode,
                    None => self.state.waveform_state.mode.toggle(),
                }
            }
            BackendCommand::WaveformSpan(waveform_span) => match waveform_span {
                WaveformSpan::Double => {
                    self.state.waveform_state.span_size_beats = Beat(
                        (self.state.waveform_state.span_size_beats.into_f32() * 2.)
                            .min(MAX_WAVEFORM_SPAN_BEATS),
                    );
                }
                WaveformSpan::Halve => {
                    self.state.waveform_state.span_size_beats = Beat(
                        (self.state.waveform_state.span_size_beats.into_f32() / 2.)
                            .max(MIN_WAVEFORM_SPAN_BEATS),
                    );
                }
                WaveformSpan::Reset => {
                    self.state.waveform_state.span_size_beats = Beat(DEFAULT_WAVEFORM_SPAN_BEATS);
                }
            },
            BackendCommand::CloneDeck {
                from,
                to,
                sync_selected_deck,
            } => {
                // We can't clone from the same deck to the same deck
                if from == to {
                    error!("Tried to clone deck to itself");
                    return;
                }
                self.state.decks[to].metadata = self.state.decks[from].metadata.clone();
                self.state.decks[to].waveform = self.state.decks[from].waveform.clone();
                if let Err(_err) = self
                    .to_audio_mpsc_tx
                    .send(AudioEngineCommand::CloneDeck { from, to })
                {
                    error!("Gui to audio channel full!");
                    return;
                }
                if sync_selected_deck {
                    self.set_selected_deck(to);
                }
            }
            BackendCommand::MarkDeckPlayed(deck, played) => {
                let paths: Vec<String> = match deck {
                    Deck::One | Deck::Two | Deck::Three | Deck::Four => {
                        vec![self.state.decks[deck.as_usize()].path.to_owned()]
                    }

                    Deck::All => vec![
                        self.state.decks[0].path.to_owned(),
                        self.state.decks[1].path.to_owned(),
                        self.state.decks[2].path.to_owned(),
                        self.state.decks[3].path.to_owned(),
                    ],
                    Deck::Selected => vec![
                        self.state.decks[self.state.selected_deck_index]
                            .path
                            .to_owned(),
                    ],
                };
                paths.into_iter().for_each(|path| {
                    self.library_command(LibraryCommand::MarkPlayed(
                        MarkPlayedKind::Path(path),
                        played,
                    ));
                });
            }
            BackendCommand::FullScreen(toggle) => {
                self.push_event(BackendEvent::FullScreen(toggle));
            }
        }
    }

    pub fn audio_engine_command(&mut self, audio_engine_command: AudioEngineCommand) {
        if let Err(_err) = self.to_audio_mpsc_tx.send(audio_engine_command) {
            error!("GUI to audio channel full!");
        };
    }

    pub fn command(&mut self, command: Command) {
        match command {
            Command::Backend(backend_command) => self.backend_command(backend_command),
            Command::AudioEngine(ae_command) => self.audio_engine_command(ae_command),
            Command::Library(library_command) => self.library_command(library_command),
        }
    }

    pub fn on_key(&mut self, key: LCDJKeyEvent) -> bool {
        debug!("on_key: key_event={key:?}");
        if let Some(mut popup) = self.state.popup.take() {
            let interaction_result = popup.on_interaction(self, &key);
            match interaction_result {
                PopupResult::Continue => self.state.popup = Some(popup),
                PopupResult::Close => {}
            }
            // No further keybindings should get executed
            return false;
        }

        // Some basic keys that we prioritize over the keybindings
        // for now
        'handle_by_keybinding: {
            match key.combination() {
                LCDJKeyCombination::Single(LCDJKeyCode::Esc) if key.is_press() => {
                    if self.state.popup.is_none() {
                        self.state.popup = Some(PopupState::MainMenu(MainMenuState::default()));
                    } else {
                        self.state.popup = None;
                    }
                }
                LCDJKeyCombination::Single(LCDJKeyCode::Enter) if key.is_press() => {
                    // Load track to deck
                    self.library_command(LibraryCommand::Move {
                        load: Some((self.selected_deck(), false)),
                        position: crate::library::Position::Relative(0),
                    });
                }
                LCDJKeyCombination::Single(LCDJKeyCode::Up)
                | LCDJKeyCombination::Single(LCDJKeyCode::Down)
                | LCDJKeyCombination::Single(LCDJKeyCode::Left)
                | LCDJKeyCombination::Single(LCDJKeyCode::Right)
                | LCDJKeyCombination::Single(LCDJKeyCode::PageUp)
                | LCDJKeyCombination::Single(LCDJKeyCode::PageDown)
                    if key.is_press_or_repeat() =>
                {
                    let action = {
                        match key.combination() {
                            LCDJKeyCombination::Single(LCDJKeyCode::Left) => LibraryCommand::Back,
                            LCDJKeyCombination::Single(LCDJKeyCode::Right) => {
                                LibraryCommand::Select { load: None }
                            }
                            LCDJKeyCombination::Ctrl(LCDJKeyCode::Up) => LibraryCommand::Move {
                                position: crate::library::Position::Relative(-1),
                                load: Some((self.selected_deck(), true)),
                            },
                            LCDJKeyCombination::Single(LCDJKeyCode::Up) => LibraryCommand::Move {
                                position: crate::library::Position::Relative(-1),
                                load: None,
                            },
                            LCDJKeyCombination::Single(LCDJKeyCode::Down) => LibraryCommand::Move {
                                position: crate::library::Position::Relative(1),
                                load: None,
                            },
                            LCDJKeyCombination::Ctrl(LCDJKeyCode::Down) => LibraryCommand::Move {
                                position: crate::library::Position::Relative(1),
                                load: Some((self.selected_deck(), true)),
                            },
                            _ => break 'handle_by_keybinding,
                        }
                    };
                    self.library.dispatch(action).expect("Dispatch failed");
                }
                _ => (),
            }
        }

        let event_kind = key.kind();
        let key_combination = key.combination();
        let selected_deck = self.selected_deck();

        debug!("on_key combination={key_combination:?} kind={event_kind:?}");
        let commands = self
            .keyboard_bindings
            .on_key_combination(key_combination, event_kind)
            .map(|kcmds| {
                kcmds
                    .into_iter()
                    .map(|kcmd| kcmd.into_command(selected_deck))
            });
        if let Some(commands) = commands {
            for command in commands.into_iter() {
                self.command(command);
            }
        }
        false
    }

    #[allow(unused)]
    pub fn stop(self) -> Result<(), Box<dyn Any + Send>> {
        self.stop.store(true, Ordering::Relaxed);
        self.to_audio_dispatcher_thread.join()?;
        self.from_audio_dispatcher_thread.join()?;
        Ok(())
    }

    pub fn set_selected_deck(&mut self, deck_index: usize) {
        if deck_index > self.state.decks.len() {
            error!("deck_index > self.state.decks.len()");
            return;
        }
        self.state.selected_deck_index = deck_index;
    }

    pub fn selected_deck(&self) -> usize {
        self.state.selected_deck_index
    }
}

fn calculate_tempo_to_match_bpm(original_bpm: f32, target_bpm: f32) -> f32 {
    target_bpm / original_bpm
}

#[cfg(test)]
mod tests {
    use crate::backend::calculate_tempo_to_match_bpm;

    #[test]
    fn test_calculate_tempo_to_match_bpm() {
        assert_eq!(calculate_tempo_to_match_bpm(100.0, 200.0), 2.0);
        assert_eq!(calculate_tempo_to_match_bpm(100.0, 50.0), 0.5);
    }
}
