use crate::{
    backend::Backend,
    keyboardbindings::{LCDJEvent, LCDJKeyCombination, LCDJKeyEventKind},
    library::LibraryItem,
    state::{DeletePlaylistItemState, PopupState, Screen},
};

use super::{PopupResult, PopupTrait};

#[derive(Default, Debug, PartialEq, Clone)]
pub struct MainMenuState {}

impl PopupTrait for MainMenuState {
    fn on_event(&mut self, backend: &mut Backend, event: &LCDJEvent) -> PopupResult {
        debug!("Hello! event={event:?}");
        if let LCDJEvent::Key(key) = event {
            if key.kind() == &LCDJKeyEventKind::Press {
                match key.combination() {
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Esc) => {
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('q')) => {
                        backend.state.screen = Screen::Exit;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('a')) => {
                        backend.state.popup = PopupState::open_add_to_playlist();
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('d')) => {
                        if let Some((
                            selected,
                            LibraryItem::File {
                                name,
                                path: _,
                                metadata: _,
                            },
                        )) = backend.state.library.selected()
                        {
                            backend.state.popup =
                                Some(PopupState::DeletePlaylistItem(DeletePlaylistItemState {
                                    selected,
                                    filename: name.clone(),
                                }));
                        }
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('j')) => {
                        if backend.state.library.sections.is_empty() {
                            return PopupResult::Continue;
                        }
                        backend.state.popup = PopupState::open_jump_to_section(
                            &backend.state.library.items,
                            &backend.state.library.sections,
                        );
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('m')) => {
                        if backend.state.library.sections.is_empty() {
                            return PopupResult::Continue;
                        }
                        backend.state.popup = PopupState::open_move_to_section(
                            &backend.state.library.items,
                            &backend.state.library.sections,
                        );
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKey::Char('e')) => {
                        let selected_library_item =
                            &backend.state.library.items[backend.state.library.selected];

                        let library_item_path = match selected_library_item {
                            LibraryItem::Dir(_) => return PopupResult::Continue,
                            LibraryItem::File { path, .. } => path,
                            LibraryItem::Section { name: _ } => return PopupResult::Continue,
                        };
                        backend.state.popup = PopupState::open_edit_metadata(&library_item_path);
                        return PopupResult::Close;
                    }

                    _ => (),
                }
            }
        }
        PopupResult::Continue
    }
}
