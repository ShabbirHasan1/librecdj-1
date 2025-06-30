use serde::{Deserialize, Serialize};

use crate::keyboardbindings::{key_code::LCDJKey, key_event::LCDJKeyEvent};

#[derive(Debug, Deserialize, Serialize, Hash, PartialEq, Eq, Clone)]
#[serde(try_from = "String")]
pub struct MultipleKeyCombinations(Vec<LCDJKeyCombination>);

impl MultipleKeyCombinations {
    pub fn into_inner(self) -> Vec<LCDJKeyCombination> {
        self.0
    }
}

impl TryFrom<String> for MultipleKeyCombinations {
    type Error = KeyFromStrError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let key_combinations = value
            .split(" ")
            .map(LCDJKeyCombination::try_from)
            .collect::<Result<Vec<LCDJKeyCombination>, KeyFromStrError>>()?;

        if key_combinations.is_empty() {
            return Err(KeyFromStrError);
        }
        Ok(Self(key_combinations))
    }
}

#[derive(Debug, Deserialize, Serialize, Hash, PartialEq, Eq, Clone)]
#[serde(try_from = "String")]
pub enum LCDJKeyCombination {
    Single(LCDJKey),
    Alt(LCDJKey),
    AltShift(LCDJKey),
    Ctrl(LCDJKey),
    Shift(LCDJKey),
    CtrlShift(LCDJKey),
    CtrlAlt(LCDJKey),
    CtrlAltShift(LCDJKey),
}

impl std::fmt::Display for LCDJKeyCombination {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct KeyFromStrError;

impl TryFrom<&str> for LCDJKeyCombination {
    type Error = KeyFromStrError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Ok(if value.starts_with("C-") {
            LCDJKeyCombination::Ctrl(LCDJKey::try_from(
                value.chars().skip(2).collect::<String>(),
            )?)
        } else if value.starts_with("S-") {
            LCDJKeyCombination::Shift(LCDJKey::try_from(
                value.chars().skip(2).collect::<String>(),
            )?)
        } else if value.starts_with("A-") {
            LCDJKeyCombination::Alt(LCDJKey::try_from(
                value.chars().skip(2).collect::<String>(),
            )?)
        } else if value.starts_with("AS-") {
            LCDJKeyCombination::AltShift(LCDJKey::try_from(
                value.chars().skip(3).collect::<String>(),
            )?)
        } else if value.starts_with("CS-") {
            LCDJKeyCombination::CtrlShift(LCDJKey::try_from(
                value.chars().skip(3).collect::<String>(),
            )?)
        } else if value.starts_with("CA-") {
            LCDJKeyCombination::CtrlAlt(LCDJKey::try_from(
                value.chars().skip(3).collect::<String>(),
            )?)
        } else if value.starts_with("CAS-") {
            LCDJKeyCombination::CtrlAltShift(LCDJKey::try_from(
                value.chars().skip(4).collect::<String>(),
            )?)
        } else {
            LCDJKeyCombination::Single(LCDJKey::try_from(value.to_string())?)
        })
    }
}
impl TryFrom<String> for LCDJKeyCombination {
    type Error = KeyFromStrError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::try_from(value.as_str())
    }
}

impl std::fmt::Display for KeyFromStrError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("KeyFromStrError")
    }
}

pub struct LCDJModifiers {
    /// Either of the alt keys are down (option ⌥ on Mac).
    pub alt: bool,

    /// Either of the control keys are down.
    /// When checking for keyboard shortcuts, consider using [`Self::command`] instead.
    pub ctrl: bool,

    /// Either of the shift keys are down.
    pub shift: bool,

    /// The Mac ⌘ Command key. Should always be set to `false` on other platforms.
    pub mac_cmd: bool,

    /// On Windows and Linux, set this to the same value as `ctrl`.
    /// On Mac, this should be set whenever one of the ⌘ Command keys are down (same as `mac_cmd`).
    /// This is so that egui can, for instance, select all text by checking for `command + A`
    /// and it will work on both Mac and Windows.
    pub command: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LCDJEvent {
    Text(String),
    Key(LCDJKeyEvent),
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_key_combination_from_string() {
        macro_rules! test_case {
            ($s: tt, $expect: expr) => {
                assert_eq!(LCDJKeyCombination::try_from($s.to_string()), Ok($expect));
            };
        }

        test_case!("C-S", LCDJKeyCombination::Ctrl(LCDJKey::Char('S')));
        test_case!("A-S", LCDJKeyCombination::Alt(LCDJKey::Char('S')));
        test_case!("CA-S", LCDJKeyCombination::CtrlAlt(LCDJKey::Char('S')));
        test_case!("AS-S", LCDJKeyCombination::AltShift(LCDJKey::Char('S')));
        test_case!("CS-S", LCDJKeyCombination::CtrlShift(LCDJKey::Char('S')));
        test_case!(
            "CAS-S",
            LCDJKeyCombination::CtrlAltShift(LCDJKey::Char('S'))
        );
        test_case!("CAS-Up", LCDJKeyCombination::CtrlAltShift(LCDJKey::Up));
    }

    #[test]
    fn check_multiple_key_combination_from_string() {
        macro_rules! test_case {
            ($s: tt, $expect: expr) => {
                assert_eq!(
                    MultipleKeyCombinations::try_from($s.to_string()),
                    Ok($expect)
                );
            };
        }
        test_case!(
            "q o",
            MultipleKeyCombinations(vec![
                LCDJKeyCombination::Single(LCDJKey::Char('q')),
                LCDJKeyCombination::Single(LCDJKey::Char('o')),
            ])
        );
    }
}
