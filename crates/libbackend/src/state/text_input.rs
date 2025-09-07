use crate::keyboardbindings::{LCDJKeyCode, LCDJKeyCombination, key_event::LCDJKeyEvent};

#[derive(Debug, Clone)]
pub struct TextInput {
    pub value: String,
    pub cursor: usize,
}

impl TextInput {
    pub fn new(value: String) -> Self {
        Self { value, cursor: 0 }
    }

    pub fn on_key(&mut self, key: LCDJKeyEvent) -> Option<LCDJKeyEvent> {
        let string_remove_at_char_pos = |s: &mut String, char_pos: usize| {
            let remove_byte_pos = char_pos_to_byte_pos(&s, char_pos);
            s.remove(remove_byte_pos)
        };
        let mut insert_char = |ch: char| {
            let insert_byte_pos = char_pos_to_byte_pos(&self.value, self.cursor);
            self.value.insert(insert_byte_pos, ch);
            self.cursor = self.cursor.saturating_add(1).min(self.value.len());
        };

        match key.combination() {
            LCDJKeyCombination::Single(LCDJKeyCode::Left) if key.is_press() => {
                self.cursor = self.cursor.saturating_sub(1).max(0);
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Right) if key.is_press() => {
                self.cursor = self.cursor.saturating_add(1).min(self.value.len());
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
                if self.cursor > 0 {
                    string_remove_at_char_pos(&mut self.value, self.cursor - 1);
                    self.cursor -= 1;
                }
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Delete) if key.is_press() => {
                if self.cursor < self.value.len() {
                    string_remove_at_char_pos(&mut self.value, self.cursor);
                }
            }
            LCDJKeyCombination::Single(LCDJKeyCode::Home) if key.is_press() => {
                self.cursor = 0;
            }
            LCDJKeyCombination::Single(LCDJKeyCode::End) if key.is_press() => {
                self.cursor = self.value.len();
            }
            LCDJKeyCombination::Ctrl(LCDJKeyCode::Right) if key.is_press() => {
                self.cursor = cursor_next_word(&self.value, self.cursor, false);
            }
            LCDJKeyCombination::Ctrl(LCDJKeyCode::Left) if key.is_press() => {
                self.cursor = cursor_next_word(&self.value, self.cursor, true);
            }
            _ => return Some(key),
        }
        None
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
