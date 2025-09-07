use eframe::egui::Color32;
use std::cell::LazyCell;

macro_rules! colors {
    ($($key: ident: $hex: expr),*) => {
        $(
            pub const $key: LazyCell<Color32> = LazyCell::new(|| Color32::from_hex($hex).unwrap());
        )*
    }
}

colors! {
    COLOR_TEXT: "#0b0b0b",
    COLOR_TEXT_LIGHT: "#797979",
    COLOR_ROW_A: "#f3f3f3",
    COLOR_ROW_B: "#e6e6e6",
    COLOR_ROW_SELECTED: "#acc6f1",
    COLOR_DECK_A: "#98d8aa",
    COLOR_DECK_B: "#f7d060",
    COLOR_DECK_C: "#c978ff",
    COLOR_DECK_D: "#ff6d60",
    COLOR_BACKGROUND: "#ffffff",
    COLOR_POPUP_FRAME: "#000000",
    COLOR_WAVEFORM_BLANK: "#ffffff",
    COLOR_WAVEFORM_HIGH: "#8baaff",
    COLOR_WAVEFORM_MID: "#87cdcc",
    COLOR_WAVEFORM_LOW: "#d68bc9",
    COLOR_PLAYHEAD: "#ec0cffff",
    COLOR_LOOP_ACTIVE: "#00ff001a",
    COLOR_LOOP_ACTIVE_LINE: "#00ff00",
    COLOR_LOOP_INACTIVE: "#0000001a",
    COLOR_LOOP_INACTIVE_LINE: "#141414ff"

}

pub const COLOR_LIBRARY_BACKGROUND: Color32 = Color32::WHITE;

pub fn deck_color(deck_index: usize) -> Color32 {
    match deck_index {
        0 => *COLOR_DECK_A,
        1 => *COLOR_DECK_B,
        2 => *COLOR_DECK_C,
        3 => *COLOR_DECK_D,
        _ => *COLOR_DECK_A,
    }
}
