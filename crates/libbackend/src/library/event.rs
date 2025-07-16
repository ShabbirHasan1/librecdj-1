use crate::library::LibraryItemFile;

pub enum LibraryEvent {
    Load {
        deck_index: usize,
        file: LibraryItemFile,
        play: bool,
    },
}
