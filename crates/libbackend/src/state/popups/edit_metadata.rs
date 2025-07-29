use std::collections::HashMap;

use libmetadata::{Metadata, read_metadata};
use num_derive::{FromPrimitive, ToPrimitive};
use num_traits::{FromPrimitive, ToPrimitive};

use crate::keyboardbindings::{LCDJKeyCode, LCDJKeyCombination};

use super::{PopupResult, PopupTrait};

#[repr(u8)]
#[derive(Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Clone, Copy, FromPrimitive, ToPrimitive)]
pub enum MetadataKey {
    Artist = 0,
    Title = 1,
    Bpm = 2,
    Key = 3,
    Comment = 4,
    Mood = 5,
}

impl MetadataKey {
    fn shift(&self, shift: i64) -> Self {
        let self_number = self.to_i64().unwrap();
        let shift_number = self_number + shift as i64;

        Self::from_i64(shift_number).unwrap_or(*self)
    }
}

#[derive(Debug, Default, Clone)]
pub struct MetadataStateItem {
    pub value: String,
    pub cursor: usize,
}

#[derive(Debug, Clone)]
pub struct EditMetadataState {
    pub path: String,
    pub items: HashMap<MetadataKey, MetadataStateItem>,
    pub focus: MetadataKey,
}

impl EditMetadataState {
    pub fn new(path: &str) -> Self {
        let metadata = read_metadata(path).unwrap_or_default();
        let mut items = HashMap::new();
        items.insert(
            MetadataKey::Artist,
            MetadataStateItem {
                value: metadata.artist,
                ..Default::default()
            },
        );
        items.insert(
            MetadataKey::Title,
            MetadataStateItem {
                value: metadata.title,
                ..Default::default()
            },
        );
        items.insert(
            MetadataKey::Bpm,
            MetadataStateItem {
                value: metadata.bpm.unwrap_or(0.0).to_string(),
                ..Default::default()
            },
        );
        items.insert(
            MetadataKey::Key,
            MetadataStateItem {
                value: metadata.key,
                ..Default::default()
            },
        );
        items.insert(
            MetadataKey::Comment,
            MetadataStateItem {
                value: metadata.comment,
                ..Default::default()
            },
        );
        items.insert(
            MetadataKey::Mood,
            MetadataStateItem {
                value: metadata.mood,
                ..Default::default()
            },
        );
        EditMetadataState {
            items,
            focus: MetadataKey::Artist,
            path: path.into(),
        }
    }

    fn as_metadata(&self) -> Metadata {
        self.into()
    }

    fn focused_item(&mut self) -> &mut MetadataStateItem {
        self.items
            .get_mut(&self.focus)
            .expect("MetadataKey not in items. This should not happen")
    }
}

impl Into<Metadata> for &EditMetadataState {
    fn into(self) -> Metadata {
        let bpm = self
            .items
            .get(&MetadataKey::Bpm)
            .map(|i| i.value.parse::<f32>().unwrap_or(0.0));
        Metadata {
            artist: self
                .items
                .get(&MetadataKey::Artist)
                .unwrap()
                .value
                .to_string(),
            title: self
                .items
                .get(&MetadataKey::Title)
                .unwrap()
                .value
                .to_string(),
            bpm,
            key: self.items.get(&MetadataKey::Key).unwrap().value.to_string(),
            comment: self
                .items
                .get(&MetadataKey::Comment)
                .unwrap()
                .value
                .to_string(),
            mood: self
                .items
                .get(&MetadataKey::Mood)
                .unwrap()
                .value
                .to_string(),
            pictures: todo!(),
        }
    }
}

impl PopupTrait for EditMetadataState {
    fn on_interaction(
        &mut self,
        backend: &mut crate::backend::Backend,
        key: &crate::keyboardbindings::key_event::LCDJKeyEvent,
    ) -> super::PopupResult {
        let string_remove_at_char_pos = |s: &mut String, char_pos: usize| {
            let remove_byte_pos = char_pos_to_byte_pos(&s, char_pos);
            s.remove(remove_byte_pos)
        };
        let mut insert_char = |ch: char| {
            let focused_item = self.focused_item();
            let insert_byte_pos = char_pos_to_byte_pos(&focused_item.value, focused_item.cursor);
            focused_item.value.insert(insert_byte_pos, ch);
            focused_item.cursor = focused_item
                .cursor
                .saturating_add(1)
                .min(focused_item.value.len());
        };

        match key.combination() {
            LCDJKeyCombination::Single(LCDJKeyCode::Esc) if key.is_press() => {
                return PopupResult::Close;
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Tab)
            | LCDJKeyCombination::Single(LCDJKeyCode::Down)
                if key.is_press() =>
            {
                self.focus = self.focus.shift(1);
            }
            LCDJKeyCombination::Shift(LCDJKeyCode::Tab)
            | LCDJKeyCombination::Single(LCDJKeyCode::Up)
                if key.is_press() =>
            {
                self.focus = self.focus.shift(-1);
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Left) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor = focused_item.cursor.saturating_sub(1).max(0);
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Right) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor = focused_item
                    .cursor
                    .saturating_add(1)
                    .min(focused_item.value.len());
            }
            LCDJKeyCombination::Shift(LCDJKeyCode::Char(ch)) if key.is_press() => {
                for ch in ch.to_uppercase().into_iter() {
                    insert_char(ch)
                }
            }
            LCDJKeyCombination::Single(LCDJKeyCode::NumPad(num)) if key.is_press() => {
                insert_char(char::from_digit(*num as u32, 10).unwrap())
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Char(ch)) if key.is_press() => insert_char(*ch),
            LCDJKeyCombination::Single(LCDJKeyCode::Backspace) if key.is_press() => {
                let focused_item = self.focused_item();
                if focused_item.cursor > 0 {
                    string_remove_at_char_pos(&mut focused_item.value, focused_item.cursor - 1);
                    focused_item.cursor -= 1;
                }
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Delete) if key.is_press() => {
                let focused_item = self.focused_item();
                if focused_item.cursor < focused_item.value.len() {
                    string_remove_at_char_pos(&mut focused_item.value, focused_item.cursor);
                }
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Enter) if key.is_press() => {
                let metadata: Metadata = self.as_metadata();
                let path = self.path.clone();
                backend.library_command(crate::library::LibraryCommand::WriteMetadata {
                    path,
                    metadata,
                });
                return PopupResult::Close;
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Home) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor = 0;
            }
            LCDJKeyCombination::Single(LCDJKeyCode::End) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor = focused_item.value.len();
            }
            LCDJKeyCombination::Ctrl(LCDJKeyCode::Right) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor =
                    cursor_next_word(&focused_item.value, focused_item.cursor, false);
            }
            LCDJKeyCombination::Ctrl(LCDJKeyCode::Left) if key.is_press() => {
                let focused_item = self.focused_item();
                focused_item.cursor =
                    cursor_next_word(&focused_item.value, focused_item.cursor, true);
            }
            _ => (),
        }
        PopupResult::Continue
    }
}
fn cursor_next_word(text: &str, cursor: usize, reverse: bool) -> usize {
    if cursor == text.len() && !reverse {
        return cursor;
    }
    let mut new_cursor = 0;
    let mut found_char = false;
    let chars = text.chars().collect::<Vec<char>>();
    if reverse {
        for (pos, ch) in chars
            .into_iter()
            .enumerate()
            .rev()
            .skip(text.len() - cursor)
        {
            if ch == ' ' && found_char == true {
                break;
            } else {
                found_char = true;
            }
            new_cursor = pos;
        }
    } else {
        for (pos, ch) in chars.into_iter().enumerate().skip(cursor) {
            if ch == ' ' && found_char == true {
                break;
            } else {
                found_char = true;
            }
            new_cursor = pos;
        }
        new_cursor = (new_cursor + 1).min(text.len());
    }
    new_cursor
}

fn char_pos_to_byte_pos(s: &str, char_pos: usize) -> usize {
    match s.char_indices().nth(char_pos).map(|ci| ci.0) {
        Some(x) => x,
        None => match s.char_indices().last().map(|ci| ci.0) {
            Some(x) => x + 1,
            None => 0,
        },
    }
}

#[cfg(test)]

mod tests {
    use super::char_pos_to_byte_pos;
    #[test]
    fn test_char_pos_to_byte_pos() {
        macro_rules! test_case {
            ($s: expr, $char_pos: expr, $assert: expr) => {
                assert_eq!(char_pos_to_byte_pos($s, $char_pos), $assert);
            };
        }

        test_case!("", 0, 0);
    }
}
