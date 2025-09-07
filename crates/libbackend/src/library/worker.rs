use libmetadata::{picture::read_picture, read_metadata, write_metadata};
use std::io::Write;
use std::sync::Mutex;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use path_clean::PathClean;

use crossbeam::channel::{Receiver, Sender};

use crate::configuration::Configuration;
use crate::library::LibraryItemFile;

use super::{
    AtomicUIHeight, LibraryCommand, LibraryEvent, LibraryItem, LibraryState, M3USections,
    MarkPlayedKind, Position, write_m3u,
};

pub(crate) struct LibraryWorker {
    state_tx: Sender<LibraryState>,
    command_rx: Receiver<LibraryCommand>,
    send_event: Sender<LibraryEvent>,
    ui_height: Arc<RwLock<AtomicUIHeight>>,
    state: LibraryState,
    mark_played: HashMap<String, ()>,
    mark_played_playlist_file: Option<PathBuf>,
    configuration: Arc<Mutex<Configuration>>,
}

impl LibraryWorker {
    pub fn new(
        mark_played_playlist_file: Option<PathBuf>,
        state_tx: Sender<LibraryState>,
        command_rx: Receiver<LibraryCommand>,
        send_event: Sender<LibraryEvent>,
        ui_height: Arc<RwLock<AtomicUIHeight>>,
        configuration: Arc<Mutex<Configuration>>,
    ) -> Self {
        Self {
            state_tx,
            command_rx,
            send_event,
            ui_height,
            state: LibraryState {
                library_path: configuration
                    .clone()
                    .lock()
                    .unwrap()
                    .library_path
                    .to_path_buf(),
                ..Default::default()
            },
            mark_played: HashMap::new(),
            mark_played_playlist_file,
            configuration,
        }
    }

    pub fn spawn(self) {
        std::thread::spawn(move || self.run());
    }

    pub fn run(mut self) {
        loop {
            if let Ok(command) = self.command_rx.recv() {
                self.command(command)
            }
        }
    }

    pub fn command(&mut self, command: LibraryCommand) {
        debug!("library_command={command:?}");
        match command {
            LibraryCommand::Select { load } => {
                let item = match self.state.items.get(self.state.selected) {
                    Some(item) => item,
                    None => return,
                };
                match item {
                    LibraryItem::Dir(name) => {
                        self.state.library_path = self.state.library_path.join(name);
                        self.state.items =
                            refresh_folder(&self.state.library_path, &self.mark_played);
                        self.state.selected = 0;
                        self.state.is_playlist = false;

                        // We entered a new director, so clear old images
                        self.send_event.send(LibraryEvent::ClearImages).unwrap();
                    }
                    LibraryItem::File(LibraryItemFile { name, .. }) => {
                        if name.ends_with(".m3u") || name.ends_with(".m3u8") {
                            let m3u_path = self.state.library_path.join(name);
                            if let Ok((m3u_items, m3u_sections)) =
                                refresh_m3u(&m3u_path, &self.mark_played)
                            {
                                self.state.library_path = m3u_path;
                                self.state.items = m3u_items;
                                self.state.sections = m3u_sections;
                                self.state.selected = 0;
                                self.state.is_playlist = true;
                            }

                            // We loaded a playlist, so clear old images
                            self.send_event.send(LibraryEvent::ClearImages).unwrap();
                        } else if load.is_some() {
                            self.load_audio_file(self.state.selected, load);
                        }
                    }
                    _ => {}
                };
            }
            LibraryCommand::Back => {
                if let Some(parent) = self.state.library_path.parent() {
                    let parent_name = self
                        .state
                        .library_path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_string();
                    self.state.library_path = parent.to_path_buf();
                    self.state.items = refresh_folder(&self.state.library_path, &self.mark_played);
                    self.state.selected = self
                        .state
                        .items
                        .iter()
                        .position(|p| {
                            if self.state.is_playlist {
                                if let LibraryItem::File(LibraryItemFile { name, .. }) = p {
                                    return name == &parent_name;
                                }
                            } else if let LibraryItem::Dir(p) = p {
                                return *p == parent_name;
                            }
                            false
                        })
                        .unwrap_or(0);
                    self.state.sections.clear();
                    self.state.is_playlist = false;

                    // We went up in the library, so clear images
                    self.send_event.send(LibraryEvent::ClearImages).unwrap();
                };
            }
            LibraryCommand::Move { position, load } => {
                if self.state.items.is_empty() {
                    return;
                }
                self.state.selected = match position {
                    Position::Relative(relative) => (self.state.selected as i32 + relative)
                        .clamp(0, (self.state.items.len() as i32 - 1).max(0))
                        as usize,
                    Position::Start => 0,
                    Position::End => self.state.items.len() - 1,
                    Position::EndOfSection(_) => return,
                    Position::StartOfSection(section_id) => {
                        match self.state.sections.get(section_id) {
                            Some(section_pos) => *section_pos,
                            None => {
                                error!(
                                    "Tried moving section with section_id={section_id} but id does not exist"
                                );
                                0
                            }
                        }
                    }
                    Position::RelativePage(pages) => (self.state.selected as i32
                        + pages * self.page_size())
                    .clamp(0, (self.state.items.len() as i32 - 1).max(0))
                        as usize,
                };

                self.load_audio_file(self.state.selected, load);
            }
            LibraryCommand::MoveItem(position) => {
                if !self.state.is_playlist {
                    return;
                }
                let items_len = self.state.items.len() as i32;
                let item = self.state.items.remove(self.state.selected);
                let insert_pos = match position {
                    Position::Relative(relative) => {
                        let insert_pos = (self.state.selected as i32 + relative)
                            .clamp(0, items_len - 1)
                            as usize;
                        self.state.selected = insert_pos;
                        insert_pos
                    }
                    Position::Start => 0,
                    Position::End => (items_len - 1) as usize,
                    Position::EndOfSection(section_id) => {
                        match self.state.sections.get(section_id) {
                            Some(_section_pos) => {
                                if section_id == self.state.sections.len() - 1 {
                                    (items_len - 1) as usize
                                } else {
                                    self.state.sections[section_id + 1]
                                }
                            }
                            None => {
                                error!(
                                    "Tried moving library item to section with section_id={section_id} but id does not exist"
                                );
                                0
                            }
                        }
                    }
                    Position::StartOfSection(_) => return,
                    Position::RelativePage(pages) => {
                        let insert_pos = (self.state.selected as i32 + pages * self.page_size())
                            .clamp(0, items_len - 1)
                            as usize;
                        self.state.selected = insert_pos;
                        insert_pos
                    }
                };
                self.state.items.insert(insert_pos, item);
                self.state.sections = refresh_sections(&self.state.items);
                write_m3u(&self.state.library_path, &self.state.items).expect("Failed writing m3u");
            }
            LibraryCommand::RemoveItem => {
                if !self.state.is_playlist {
                    return;
                }
                self.state.items.remove(self.state.selected);
                debug!("{:?}", self.state.items);
                self.state.sections = refresh_sections(&self.state.items);
                write_m3u(&self.state.library_path, &self.state.items).expect("Failed writing m3u");
                self.send_event.send(LibraryEvent::ClearImages).unwrap();
            }
            LibraryCommand::Refresh { clear_images } => {
                (self.state.items, self.state.sections) = if self.state.is_playlist {
                    refresh_m3u(&self.state.library_path, &self.mark_played).unwrap()
                } else {
                    (
                        refresh_folder(&self.state.library_path, &self.mark_played),
                        vec![],
                    )
                };
                if clear_images {
                    self.send_event.send(LibraryEvent::ClearImages).unwrap();
                }
            }
            LibraryCommand::WriteMetadata { path, metadata } => {
                if let Err(err) = write_metadata(&path, &metadata) {
                    error!("Failed writing metadata to path={}. err={err:?}", path);
                }
                self.command(LibraryCommand::Refresh { clear_images: true });

                // We updated metadata, so clear images
                self.send_event.send(LibraryEvent::ClearImages).unwrap();
            }
            LibraryCommand::MarkPlayed(kind, played) => {
                let path = match kind {
                    MarkPlayedKind::Selected => {
                        let item = match self.state.items.get(self.state.selected) {
                            Some(item) => item,
                            None => {
                                error!("Selected item does not exist?!");
                                return;
                            }
                        };
                        match item {
                            LibraryItem::File(LibraryItemFile { path, .. }) if !path.is_empty() => {
                                path.to_owned()
                            }
                            _ => {
                                error!("Selected item is not a file, can't mark as played");
                                return;
                            }
                        }
                    }
                    MarkPlayedKind::Path(path) => path.to_owned(),
                };

                let is_played = match played {
                    // Set the track as marked
                    Some(true) => {
                        if self.mark_played.get(&path).is_none() && !path.is_empty() {
                            self.mark_played.insert(path.to_owned(), ());
                        }
                        true
                    }

                    // Set the track as not marked
                    Some(false) => {
                        if self.mark_played.get(&path).is_some() {
                            self.mark_played.remove(&path);
                        }
                        false
                    }
                    // None means toggle/flip
                    None => {
                        if self.mark_played.get(&path).is_some() && !path.is_empty() {
                            // Track is marked as played, so remove the mark
                            self.mark_played.remove(&path);
                            false
                        } else {
                            // Track is not marked as played, so mark it
                            self.mark_played.insert(path.to_owned(), ());
                            true
                        }
                    }
                };

                println!(
                    "mark_played_playlist_file={:?}",
                    self.mark_played_playlist_file
                );
                if let Some(mark_played_playlist_file) = &self.mark_played_playlist_file {
                    if is_played {
                        info!(
                            "Mark track as played. path={path:?}; history_file={mark_played_playlist_file:?}"
                        );

                        match OpenOptions::new()
                            .create(true)
                            .write(true)
                            .append(true)
                            .open(mark_played_playlist_file)
                        {
                            Ok(mut file) => {
                                let line = path.to_string();
                                if let Err(e) = writeln!(file, "{}", line) {
                                    error!("Couldn't write to file: {}", e);
                                }
                            }
                            Err(err) => {
                                error!(
                                    "Failed opening history playlist file. path={mark_played_playlist_file:?}. err={err:?}"
                                );
                            }
                        };
                    }
                }

                self.command(LibraryCommand::Refresh {
                    clear_images: false,
                });
                self.send_event
                    .send(LibraryEvent::SetMarkPlayed(path, is_played))
                    .expect("Failed sending library event");
            }
            LibraryCommand::NewPlaylist { file } => {
                let playlist_path = self.configuration.lock().unwrap().playlist_path.to_owned();
                if let Some(playlist_path) = playlist_path {
                    let new_playlist_path = playlist_path.join(file);
                    match File::create_new(&new_playlist_path) {
                        Ok(_) => {
                            info!("Create new playlist. path={new_playlist_path:?}");
                        }
                        Err(err) => {
                            error!(
                                "Failed creating new playlist. path={new_playlist_path:?}. err={err:?}"
                            );
                        }
                    }
                }
            }
        }
        let current_state = self.state.clone();
        self.state_tx
            .send(current_state)
            .expect("Error sending library state");
    }

    fn load_audio_file(&mut self, item_index: usize, load: Option<(usize, bool)>) {
        if let Some((deck_index, play)) = load {
            if let Some(LibraryItem::File(file)) = self.state.items.get(item_index) {
                if is_audio_file(&file.name) {
                    self.send_event
                        .send(LibraryEvent::Load {
                            deck_index,
                            file: file.to_owned(),
                            play,
                        })
                        .expect("Failed sending event");
                }
            }
        }
    }

    pub fn page_size(&self) -> i32 {
        ((self.ui_height() / 2) - 1) as i32
    }

    pub fn ui_height(&self) -> u16 {
        self.ui_height
            .read()
            .expect("Failed aquiring ui_height rwlock")
            .ui_height()
            .unwrap_or(10)
    }
}
fn refresh_folder(path: &Path, mark_played: &HashMap<String, ()>) -> Vec<LibraryItem> {
    if let Ok(dir_items) = path.read_dir() {
        let mut items: Vec<LibraryItem> = dir_items
            .filter_map(|f| {
                if let Ok(f) = f {
                    let name = f.file_name().to_string_lossy().into_owned();
                    let file_type = f.file_type().expect("Failed getting file type");
                    return Some(if file_type.is_dir() {
                        LibraryItem::Dir(name)
                    } else {
                        let path = path.join(&name).to_string_lossy().to_string();
                        let metadata = read_metadata(&path).ok();
                        let picture = match read_picture(&path) {
                            Ok(picture) => picture,
                            Err(err) => {
                                error!("Failed reading picture from path={path}. err={err:?}");
                                None
                            }
                        };
                        let played = mark_played.get(&path).is_some();
                        LibraryItem::File(LibraryItemFile {
                            name,
                            metadata,
                            path,
                            played,
                            picture,
                        })
                    });
                }

                None
            })
            .collect();
        let items_len = items.len();
        items.sort_by(|a, b| {
            fn weighting(item: &LibraryItem, items_len: usize) -> usize {
                match item {
                    LibraryItem::Dir(name) => name.chars().next().unwrap() as usize,
                    LibraryItem::File(LibraryItemFile { metadata, .. }) => {
                        if let Some(metadata) = &metadata {
                            'z' as usize + items_len + metadata.bpm.unwrap_or(0.0) as usize
                        } else {
                            'z' as usize + items_len
                        }
                    }
                    LibraryItem::Section { .. } => unreachable!(),
                }
            }
            if a.is_dir() || b.is_dir() || !is_audio_file(a.name()) || !is_audio_file(b.name()) {
                a.name().partial_cmp(b.name()).unwrap()
            } else {
                weighting(a, items_len)
                    .partial_cmp(&weighting(b, items_len))
                    .unwrap()
            }
        });
        return items;
    };
    vec![]
}
fn refresh_m3u(
    path: &Path,
    mark_played: &HashMap<String, ()>,
) -> Result<(Vec<LibraryItem>, M3USections), ()> {
    if !path.is_file() {
        error!("path is not file: {:?}", path);
        return Err(());
    }

    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) => {
            error!("failed opening file: {}", err);
            return Err(());
        }
    };
    let reader = BufReader::new(file);
    let mut items = vec![];
    for file_path_str in reader.lines() {
        let file_path_str = file_path_str.unwrap();

        if file_path_str.starts_with("#EXTSECT:") {
            let section_name = file_path_str
                .split(':')
                .skip(1)
                .take(1)
                .collect::<Vec<&str>>();

            if let Some(name) = section_name.first() {
                items.push(LibraryItem::Section {
                    name: name.to_string(),
                });
            }
            continue;
        } else if file_path_str.starts_with('#') {
            continue;
        }
        let file_path = Path::new(&file_path_str);
        debug!("path={path:?}");
        debug!("file_path={file_path:?}");
        let file_path = match file_path.is_absolute() {
            true => file_path.to_path_buf(),
            false => {
                let canoncial_path = path.join("..").join(file_path);
                canoncial_path.to_path_buf().clean()
            }
        };
        debug!("file_path={file_path:?}");
        let path = file_path.display().to_string();
        if !file_path.is_file() {
            continue;
        }
        let metadata = read_metadata(&path).ok();
        let played = mark_played.get(&path).is_some();
        let picture = match read_picture(&path) {
            Ok(picture) => picture,
            Err(err) => {
                error!("Failed reading picture from path={path}. err={err:?}");
                None
            }
        };
        items.push(LibraryItem::File(LibraryItemFile {
            name: file_path.file_name().unwrap().to_string_lossy().to_string(),
            path,
            metadata,
            played,
            picture,
        }));
    }
    let sections = refresh_sections(&items);
    Ok((items, sections))
}

fn refresh_sections(items: &[LibraryItem]) -> M3USections {
    let mut sections = vec![];

    for (pos, item) in items.iter().enumerate() {
        if let LibraryItem::Section { name: _ } = item {
            sections.push(pos);
        }
    }
    sections
}

pub fn is_audio_file(name: &str) -> bool {
    name.ends_with(".mp3")
        || name.ends_with(".aiff")
        || name.ends_with(".aif")
        || name.ends_with(".flac")
        || name.ends_with(".wav")
        || name.ends_with(".ogg")
}
