use crate::{
    backend::Backend,
    keyboardbindings::{LCDJEvent, LCDJKey, LCDJKeyCombination},
    library::{LibraryCommand, Position},
    state::virtual_list::VirtualList,
};

use super::{PopupResult, PopupTrait, SectionItem};

#[derive(Debug)]
pub struct JumpToSectionState {
    pub vlist: VirtualList<SectionItem>,
}

impl PopupTrait for JumpToSectionState {
    fn on_event(&mut self, backend: &mut Backend, event: &LCDJEvent) -> super::PopupResult {
        if let LCDJEvent::Key(key) = event {
            if key.is_press_or_repeat() {
                match key.combination() {
                    LCDJKeyCombination::Single(LCDJKey::Esc) => {
                        return PopupResult::Close;
                    }
                    LCDJKeyCombination::Single(LCDJKey::Up) => self.vlist.select_relative(-1),
                    LCDJKeyCombination::Single(LCDJKey::Down) => self.vlist.select_relative(1),
                    LCDJKeyCombination::Single(LCDJKey::Enter) => {
                        let selected_section_id = self.vlist.selected();

                        backend.library_command(LibraryCommand::Move {
                            position: Position::StartOfSection(selected_section_id.1),
                            load: None,
                        });
                        return PopupResult::Close;
                    }

                    _ => (),
                }
            }
        }

        PopupResult::Continue
    }
}
