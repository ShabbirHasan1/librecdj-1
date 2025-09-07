use crate::{
    keyboardbindings::{LCDJKeyCode, LCDJKeyCombination, key_event::LCDJKeyEvent},
    state::TextInput,
};

use super::{PopupResult, PopupTrait};

#[derive(Debug, Clone)]
pub struct NewPlaylistState {
    pub path: TextInput,
}

impl NewPlaylistState {
    pub fn new(path: &str) -> Self {
        NewPlaylistState {
            path: TextInput::new(path.into()),
        }
    }
}

impl PopupTrait for NewPlaylistState {
    fn on_interaction(
        &mut self,
        backend: &mut crate::backend::Backend,
        key: &LCDJKeyEvent,
    ) -> super::PopupResult {
        match key.combination() {
            LCDJKeyCombination::Single(LCDJKeyCode::Esc) if key.is_press() => {
                return PopupResult::Close;
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Enter) if key.is_press() => {
                backend.library_command(crate::library::LibraryCommand::NewPlaylist {
                    file: format!("{}.m3u", self.path.value),
                });

                return PopupResult::Close;
            }
            _ => {
                self.path.on_key(key.to_owned());
            }
        }
        PopupResult::Continue
    }
}
