use std::path::Path;

use crate::{
    keyboardbindings::{LCDJEvent, LCDJKey, LCDJKeyCombination, LCDJKeyEventKind},
    library::{add_to_m3u, LibraryItem},
    state::{virtual_list::VirtualList, Playlist},
};

use super::{PopupResult, PopupTrait};

#[derive(Debug)]
pub struct AddToPlaylistState {
    pub vlist: VirtualList<Playlist>,
}

impl PopupTrait for AddToPlaylistState {
    fn on_event(
        &mut self,
        backend: &mut crate::backend::Backend,
        event: &LCDJEvent,
    ) -> PopupResult {
        if let LCDJEvent::Key(key) = event {
            if key.is_press_or_repeat() {
                match key.combination() {
                    LCDJKeyCombination::Single(LCDJKey::Esc) => return PopupResult::Close,
                    LCDJKeyCombination::Single(LCDJKey::Up) => self.vlist.select_relative(-1),
                    LCDJKeyCombination::Single(LCDJKey::Down) => self.vlist.select_relative(1),
                    LCDJKeyCombination::Single(LCDJKey::Enter) => {
                        let selected_library_item =
                            &backend.state.library.items[backend.state.library.selected];
                        let selected_playlist = self.vlist.selected();

                        let library_item_path = match selected_library_item {
                            LibraryItem::Dir(_) => return PopupResult::Continue,
                            LibraryItem::File { path, .. } => path,
                            LibraryItem::Section { name: _ } => return PopupResult::Continue,
                        };

                        add_to_m3u(
                            Path::new(&selected_playlist.path),
                            Path::new(&library_item_path),
                        )
                        .ok();
                        return PopupResult::Close;
                    }
                    _ => (),
                }
            }
        }
        PopupResult::Continue
    }
}
