use crate::{
    backend::Backend,
    keyboardbindings::{LCDJEvent, LCDJKey, LCDJKeyCombination},
    library::{LibraryCommand, Position},
    state::virtual_list::VirtualList,
};

use super::{PopupResult, PopupTrait, SectionItem};

#[derive(Debug)]
pub struct MoveToSectionState {
    pub vlist: VirtualList<SectionItem>,
}

impl PopupTrait for MoveToSectionState {
    fn on_event(&mut self, backend: &mut Backend, event: &LCDJEvent) -> PopupResult {
        if let LCDJEvent::Key(key) = event {
            match key.combination() {
                LCDJKeyCombination::Single(LCDJKey::Esc) if key.is_press() => {
                    return PopupResult::Close;
                }
                LCDJKeyCombination::Single(LCDJKey::Up) if key.is_press() => {
                    self.vlist.select_relative(-1)
                }
                LCDJKeyCombination::Single(LCDJKey::Down) if key.is_press() => {
                    self.vlist.select_relative(1)
                }
                LCDJKeyCombination::Single(LCDJKey::Enter) if key.is_press() => {
                    let selected_section_id = self.vlist.selected();

                    backend.library_command(LibraryCommand::MoveItem(Position::EndOfSection(
                        selected_section_id.1,
                    )));
                    return PopupResult::Close;
                }
                _ => (),
            }
        }
        PopupResult::Continue
    }
}
