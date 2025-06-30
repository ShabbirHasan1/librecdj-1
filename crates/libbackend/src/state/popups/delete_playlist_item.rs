use crate::{
    backend::Backend,
    keyboardbindings::{LCDJEvent, LCDJKey, LCDJKeyCombination, LCDJKeyEventKind},
    library::LibraryCommand,
};

use super::{PopupResult, PopupTrait};

#[derive(Debug, Clone)]
pub struct DeletePlaylistItemState {
    pub selected: usize,
    pub filename: String,
}

impl PopupTrait for DeletePlaylistItemState {
    fn on_event(&mut self, backend: &mut Backend, event: &LCDJEvent) -> PopupResult {
        if let LCDJEvent::Key(key) = event {
            if key.kind() == &LCDJKeyEventKind::Press {
                match key.combination() {
                    LCDJKeyCombination::Single(LCDJKey::Enter) => {
                        backend.library_command(LibraryCommand::RemoveItem);
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(LCDJKey::Esc) => {
                        return PopupResult::Close;
                    }
                    _ => (),
                }
            }
        }

        PopupResult::Continue
    }
}
