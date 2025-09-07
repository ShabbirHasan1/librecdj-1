use crate::{
    backend::Backend,
    keyboardbindings::{LCDJKeyCombination, LCDJKeyEventKind, key_event::LCDJKeyEvent},
    library::{LibraryItem, LibraryItemFile},
    state::{DeletePlaylistItemState, PopupState, Screen},
};

use super::{PopupResult, PopupTrait};

#[derive(Default, Debug, PartialEq, Clone)]
pub struct MainMenuState {}

impl PopupTrait for MainMenuState {
    fn on_interaction(&mut self, backend: &mut Backend, event: &LCDJKeyEvent) -> PopupResult {
        debug!("Hello! event={event:?}");
        if event.kind() == &LCDJKeyEventKind::Press {
            match event.combination() {
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Esc) => {
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('q')) => {
                    backend.state.screen = Screen::Exit;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('a')) => {
                    backend.state.popup =
                        PopupState::open_add_to_playlist(backend.configuration.clone());
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('n')) => {
                    backend.state.popup = PopupState::open_new_playlist();
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('d')) => {
                    if let Some((selected, LibraryItem::File(LibraryItemFile { name, .. }))) =
                        backend.state.library.selected()
                    {
                        backend.state.popup =
                            Some(PopupState::DeletePlaylistItem(DeletePlaylistItemState {
                                selected,
                                filename: name.clone(),
                            }));
                    }
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('j')) => {
                    if backend.state.library.sections.is_empty() {
                        return PopupResult::Continue;
                    }
                    backend.state.popup = PopupState::open_jump_to_section(
                        &backend.state.library.items,
                        &backend.state.library.sections,
                    );
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('m')) => {
                    if backend.state.library.sections.is_empty() {
                        return PopupResult::Continue;
                    }
                    backend.state.popup = PopupState::open_move_to_section(
                        &backend.state.library.items,
                        &backend.state.library.sections,
                    );
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(crate::keyboardbindings::LCDJKeyCode::Char('e')) => {
                    let selected_library_item =
                        &backend.state.library.items[backend.state.library.selected];

                    let library_item_path = match selected_library_item {
                        LibraryItem::Dir(_) => return PopupResult::Continue,
                        LibraryItem::File(LibraryItemFile { path, .. }) => path,
                        LibraryItem::Section { name: _ } => return PopupResult::Continue,
                    };
                    backend.state.popup = PopupState::open_edit_metadata(&library_item_path);
                    return PopupResult::Close;
                }

                _ => (),
            }
        }
        PopupResult::Continue
    }
}
