use crate::library::LibraryItemFile;

#[derive(Debug, Clone)]
pub enum LibraryEvent {
    Load {
        deck_index: usize,
        file: LibraryItemFile,
        play: bool,
    },
    SetMarkPlayed(String, bool),
    ClearImages,
}
