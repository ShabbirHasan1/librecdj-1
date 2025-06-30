use std::net::ToSocketAddrs;

use eframe::egui;
use libbackend::keyboardbindings::{
    key_event::LCDJKeyEvent, LCDJEvent, LCDJKey, LCDJKeyCombination, LCDJKeyEventKind,
};
use tracing::{debug, trace};

use crate::app::App;

pub fn on_raw_input_hook(app: &mut App, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
    for event in raw_input.events.iter() {
        match event {
            egui::Event::Key {
                key,
                physical_key: _,
                pressed,
                repeat: _,
                modifiers,
            } => {
                debug!("event = {event:#?}");
                let lcdj_key_code = match convert_egui_key_to_lcdj_key_code(key) {
                    Some(key_code) => key_code,
                    None => continue,
                };
                let lcdj_key_combination =
                    convert_egui_modifiers_to_lcdj_key(modifiers, lcdj_key_code);

                let lcdj_key_event = LCDJKeyEvent::new(
                    lcdj_key_combination,
                    if *pressed {
                        LCDJKeyEventKind::Press
                    } else {
                        LCDJKeyEventKind::Release
                    },
                );

                trace!("lcdj_key_event={lcdj_key_event:?}");

                // Hack for having Fullscreen with F11
                if lcdj_key_event.combination() == &LCDJKeyCombination::Single(LCDJKey::F(11))
                    && lcdj_key_event.is_press()
                {
                    let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fullscreen));
                }

                app.backend.on_event(LCDJEvent::Key(lcdj_key_event));
            }
            egui::Event::Text(text) => {
                app.backend.on_event(LCDJEvent::Text(text.to_owned()));
            }
            _ => return,
        }
    }
}
pub fn convert_egui_key_to_lcdj_key_code(key: &egui::Key) -> Option<LCDJKey> {
    trace!("key={key:?}");
    Some(match key {
        egui::Key::ArrowDown => LCDJKey::Down,
        egui::Key::ArrowLeft => LCDJKey::Left,
        egui::Key::ArrowRight => LCDJKey::Right,
        egui::Key::ArrowUp => LCDJKey::Up,
        egui::Key::Escape => LCDJKey::Esc,
        egui::Key::Enter => LCDJKey::Enter,
        egui::Key::PageUp => LCDJKey::PageUp,
        egui::Key::PageDown => LCDJKey::PageDown,
        egui::Key::F1 => LCDJKey::F(1),
        egui::Key::F2 => LCDJKey::F(2),
        egui::Key::F3 => LCDJKey::F(3),
        egui::Key::F4 => LCDJKey::F(4),
        egui::Key::F5 => LCDJKey::F(5),
        egui::Key::F6 => LCDJKey::F(6),
        egui::Key::F7 => LCDJKey::F(7),
        egui::Key::F8 => LCDJKey::F(8),
        egui::Key::F9 => LCDJKey::F(9),
        egui::Key::F10 => LCDJKey::F(10),
        egui::Key::F11 => LCDJKey::F(11),
        egui::Key::F12 => LCDJKey::F(12),
        egui::Key::F13 => LCDJKey::F(13),
        egui::Key::F14 => LCDJKey::F(14),
        egui::Key::F15 => LCDJKey::F(15),
        egui::Key::F16 => LCDJKey::F(16),
        egui::Key::F17 => LCDJKey::F(17),
        egui::Key::F18 => LCDJKey::F(18),
        egui::Key::F19 => LCDJKey::F(19),
        egui::Key::F20 => LCDJKey::F(20),
        egui::Key::F21 => LCDJKey::F(21),
        egui::Key::F22 => LCDJKey::F(22),
        egui::Key::F23 => LCDJKey::F(23),
        egui::Key::F24 => LCDJKey::F(24),
        egui::Key::F25 => LCDJKey::F(25),
        egui::Key::F26 => LCDJKey::F(26),
        egui::Key::F27 => LCDJKey::F(27),
        egui::Key::F28 => LCDJKey::F(28),
        egui::Key::F29 => LCDJKey::F(29),
        egui::Key::F30 => LCDJKey::F(30),
        egui::Key::F31 => LCDJKey::F(31),
        egui::Key::F32 => LCDJKey::F(32),
        egui::Key::F33 => LCDJKey::F(33),
        egui::Key::F34 => LCDJKey::F(34),
        egui::Key::F35 => LCDJKey::F(35),
        egui::Key::A => LCDJKey::Char('a'),
        egui::Key::B => LCDJKey::Char('b'),
        egui::Key::C => LCDJKey::Char('c'),
        egui::Key::D => LCDJKey::Char('d'),
        egui::Key::E => LCDJKey::Char('e'),
        egui::Key::F => LCDJKey::Char('f'),
        egui::Key::G => LCDJKey::Char('g'),
        egui::Key::H => LCDJKey::Char('h'),
        egui::Key::I => LCDJKey::Char('i'),
        egui::Key::J => LCDJKey::Char('j'),
        egui::Key::K => LCDJKey::Char('k'),
        egui::Key::L => LCDJKey::Char('l'),
        egui::Key::M => LCDJKey::Char('m'),
        egui::Key::N => LCDJKey::Char('n'),
        egui::Key::O => LCDJKey::Char('o'),
        egui::Key::P => LCDJKey::Char('p'),
        egui::Key::Q => LCDJKey::Char('q'),
        egui::Key::R => LCDJKey::Char('r'),
        egui::Key::S => LCDJKey::Char('s'),
        egui::Key::T => LCDJKey::Char('t'),
        egui::Key::U => LCDJKey::Char('u'),
        egui::Key::V => LCDJKey::Char('v'),
        egui::Key::W => LCDJKey::Char('w'),
        egui::Key::X => LCDJKey::Char('x'),
        egui::Key::Y => LCDJKey::Char('y'),
        egui::Key::Z => LCDJKey::Char('z'),
        egui::Key::Tab => LCDJKey::Tab,
        egui::Key::Backspace => LCDJKey::Backspace,
        egui::Key::Space => LCDJKey::Char(' '),
        egui::Key::Insert => LCDJKey::Insert,
        egui::Key::Delete => LCDJKey::Delete,
        egui::Key::Home => LCDJKey::Home,
        egui::Key::End => LCDJKey::End,
        egui::Key::Copy => LCDJKey::Copy,
        egui::Key::Cut => LCDJKey::Cut,
        egui::Key::Paste => LCDJKey::Paste,
        egui::Key::Colon => LCDJKey::Char(':'),
        egui::Key::Comma => LCDJKey::Char(','),
        egui::Key::Backslash => LCDJKey::Char('\\'),
        egui::Key::Slash => LCDJKey::Char('/'),
        egui::Key::Pipe => LCDJKey::Char('|'),
        egui::Key::Questionmark => LCDJKey::Char('?'),
        egui::Key::OpenBracket => LCDJKey::Char('['),
        egui::Key::CloseBracket => LCDJKey::Char(']'),
        egui::Key::Backtick => LCDJKey::Char('`'),
        egui::Key::Minus => LCDJKey::Char('-'),
        egui::Key::Period => LCDJKey::Char('.'),
        egui::Key::Plus => LCDJKey::Char('+'),
        egui::Key::Equals => LCDJKey::Char('='),
        egui::Key::Semicolon => LCDJKey::Char(';'),
        egui::Key::Quote => LCDJKey::Char('"'),
        egui::Key::Num0 => LCDJKey::NumPad(0),
        egui::Key::Num1 => LCDJKey::NumPad(1),
        egui::Key::Num2 => LCDJKey::NumPad(2),
        egui::Key::Num3 => LCDJKey::NumPad(3),
        egui::Key::Num4 => LCDJKey::NumPad(4),
        egui::Key::Num5 => LCDJKey::NumPad(5),
        egui::Key::Num6 => LCDJKey::NumPad(6),
        egui::Key::Num7 => LCDJKey::NumPad(7),
        egui::Key::Num8 => LCDJKey::NumPad(8),
        egui::Key::Num9 => LCDJKey::NumPad(9),
        egui::Key::Exclamationmark => LCDJKey::Char('!'),
        egui::Key::OpenCurlyBracket => LCDJKey::Char('{'),
        egui::Key::CloseCurlyBracket => LCDJKey::Char('}'),
    })
}

pub fn convert_egui_modifiers_to_lcdj_key(
    modifiers: &egui::Modifiers,
    key_code: LCDJKey,
) -> LCDJKeyCombination {
    if modifiers.alt && modifiers.ctrl {
        LCDJKeyCombination::CtrlAlt(key_code)
    } else if modifiers.alt {
        LCDJKeyCombination::Alt(key_code)
    } else if modifiers.ctrl {
        LCDJKeyCombination::Ctrl(key_code)
    } else if modifiers.shift_only() {
        LCDJKeyCombination::Shift(key_code)
    } else {
        LCDJKeyCombination::Single(key_code)
    }
}
