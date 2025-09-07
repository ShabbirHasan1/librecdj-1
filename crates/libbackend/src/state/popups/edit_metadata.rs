use std::collections::HashMap;

use libmetadata::{Metadata, read_metadata};
use num_derive::{FromPrimitive, ToPrimitive};

use crate::{
    keyboardbindings::{LCDJKeyCode, LCDJKeyCombination, key_event::LCDJKeyEvent},
    state::{FocusShift, TextInput},
};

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

impl FocusShift for MetadataKey {}

#[derive(Debug, Default, Clone)]
pub struct MetadataStateItem {
    pub value: String,
    pub cursor: usize,
}

#[derive(Debug, Clone)]
pub struct EditMetadataState {
    pub path: String,
    pub items: HashMap<MetadataKey, TextInput>,
    pub focus: MetadataKey,
}

impl EditMetadataState {
    pub fn new(path: &str) -> Self {
        let metadata = read_metadata(path).unwrap_or_default();
        let mut items = HashMap::new();
        items.insert(MetadataKey::Artist, TextInput::new(metadata.artist));
        items.insert(MetadataKey::Title, TextInput::new(metadata.title));
        items.insert(
            MetadataKey::Bpm,
            TextInput::new(metadata.bpm.unwrap_or(0.0).to_string()),
        );
        items.insert(MetadataKey::Key, TextInput::new(metadata.key));
        items.insert(MetadataKey::Comment, TextInput::new(metadata.comment));
        items.insert(MetadataKey::Mood, TextInput::new(metadata.mood));
        EditMetadataState {
            items,
            focus: MetadataKey::Artist,
            path: path.into(),
        }
    }

    fn as_metadata(&self) -> Metadata {
        self.into()
    }

    fn focused_item(&mut self) -> &mut TextInput {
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
        }
    }
}

impl PopupTrait for EditMetadataState {
    fn on_interaction(
        &mut self,
        backend: &mut crate::backend::Backend,
        key: &LCDJKeyEvent,
    ) -> super::PopupResult {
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
            LCDJKeyCombination::Single(LCDJKeyCode::Enter) if key.is_press() => {
                let metadata: Metadata = self.as_metadata();
                let path = self.path.clone();
                backend.library_command(crate::library::LibraryCommand::WriteMetadata {
                    path,
                    metadata,
                });
                return PopupResult::Close;
            }
            _ => {
                self.focused_item().on_key(key.to_owned());
            }
        }
        PopupResult::Continue
    }
}
