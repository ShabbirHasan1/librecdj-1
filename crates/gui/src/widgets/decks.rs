use eframe::{
    egui::{
        self, Align, Color32, CornerRadius, FontId, FontSelection, Frame, Layout, Margin, Pos2,
        Rect, RichText, Sense, Shape, Stroke, pos2, text::LayoutJob, vec2,
    },
    epaint::{self, TextShape},
};
use libbackend::{
    libplayer::{Beat, BeatPosition},
    state::{Deck, WaveformMode, WaveformState},
};
use once_cell::sync::Lazy;
use tracing::trace;

use crate::{
    colors::{
        COLOR_TEXT, COLOR_WAVEFORM_BLANK, COLOR_WAVEFORM_HIGH, COLOR_WAVEFORM_LOW,
        COLOR_WAVEFORM_MID, deck_color,
    },
    egui_extension::LibreCDJUI,
    gradient::{ColorGradientOptions, Gradient},
    widgets::waveform::{WaveformBlockCache, WaveformWidget},
};

pub struct DeckWidget<'a> {
    decks: &'a [Deck; 4],
    positions: &'a [BeatPosition; 5],
    waveform_state: &'a WaveformState,
    waveform_caches: &'a [WaveformBlockCache; 4],
    selected_deck_index: &'a usize,
}

const PLAYHEAD_MARGIN_TOP_BOTTOM: f32 = 0.0;
pub const WIDTH_INDICATOR: f32 = 20.;
const WIDTH_INFO: f32 = 300.0;
const LETTER_RECT_PADDING: f32 = 4.0;

static WAVEFORM_TRESHOLDS: Lazy<Vec<f32>> = Lazy::new(|| {
    [0.0; 128]
        .iter()
        .enumerate()
        .map(|(i, _)| 0.0 - (0.0015 * (i as f32).powi(2)))
        .collect()
});

impl<'a> DeckWidget<'a> {
    pub fn new(
        decks: &'a [Deck; 4],
        positions: &'a [BeatPosition; 5],
        waveform_state: &'a WaveformState,
        waveform_caches: &'a [WaveformBlockCache; 4],

        selected_deck_index: &'a usize,
    ) -> Self {
        Self {
            decks,
            positions,
            waveform_state,
            waveform_caches,
            selected_deck_index,
        }
    }

    pub fn add_single_deck(&mut self, ui: &mut egui::Ui, deck_index: usize) {
        let deck = &self.decks[deck_index];
        let deck_position = &self.positions[deck_index];
        let is_deck_selected = deck_index == *self.selected_deck_index;
        let metadata = &deck.metadata;

        let available_height = ui.available_height();

        // ui.fill(None, None, Color32::RED);
        // ui.label(format!("{:?}", self.decks[deck_index].metadata))
        ui.horizontal(|ui| {
            ui.container(WIDTH_INDICATOR, available_height, |ui| {
                let painter = ui.painter();
                let line_start = pos2(ui.cursor().min.x + WIDTH_INDICATOR / 2., ui.cursor().min.y);
                let line_end = pos2(line_start.x, line_start.y + ui.available_height());
                painter.add(Shape::LineSegment {
                    points: [line_start, line_end],
                    stroke: Stroke::new(
                        1.5,
                        if is_deck_selected {
                            deck_color(deck_index)
                        } else {
                            Color32::BLACK
                        },
                    ),
                });

                let deck_letter_galley = ui.fonts(|fonts| {
                    fonts.layout_job(LayoutJob::simple(
                        deck_letter(deck_index).into(),
                        FontId::default(),
                        *COLOR_TEXT,
                        ui.available_width(),
                    ))
                });
                // let letter_box
                let letter_rect_center_pos =
                    pos2(line_start.x, line_start.y + ui.row_height() / 2.);
                let letter_rect = Rect::from_center_size(
                    letter_rect_center_pos,
                    vec2(
                        deck_letter_galley.rect.max.x + LETTER_RECT_PADDING,
                        deck_letter_galley.rect.max.y + LETTER_RECT_PADDING,
                    ),
                );

                painter.add(Shape::rect_filled(letter_rect, 0.0, deck_color(deck_index)));

                let letter_pos = pos2(
                    letter_rect_center_pos.x - deck_letter_galley.rect.max.x / 2.,
                    letter_rect_center_pos.y - deck_letter_galley.rect.max.y / 2.,
                );
                painter.add(Shape::Text(TextShape::new(
                    letter_pos,
                    deck_letter_galley,
                    Color32::WHITE,
                )));
            });
            ui.with_layout(Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(WIDTH_INFO);
                // Artist & Title
                let title = if metadata.artist.is_empty() && metadata.title.is_empty() {
                    "DISCHARGED ".to_string()
                } else {
                    format!("{} - {}", metadata.artist, metadata.title)
                };
                let mut title = RichText::new(title);
                if deck.player_state.played {
                    title = title.strikethrough();
                }
                ui.label(title);

                // Elapsed / Duration and Loop size
                draw_time_and_loop_size(ui, deck);

                // Beat Position And Beat Size
                ui.label(format_beat_position_and_beat_size(
                    deck_position.to_owned(),
                    deck.player_state.beat_size,
                ));

                // Tempo
                let tempo = deck.player_state.tempo + deck.player_state.jogwheel_tempo;
                ui.label(format!(
                    "  {}{:.03}%     {:.02}      {}",
                    if tempo < 0.0 { '-' } else { '+' },
                    tempo,
                    deck.player_state.bpm().unwrap_or(0.0),
                    deck.metadata.key
                ));

                // Comment
                ui.label(format!("  {}", metadata.comment.to_owned()));
            });
            ui.add_space(WIDTH_INDICATOR);

            ui.container(None, None, |ui| {
                let deck = &self.decks[deck_index];
                ui.add(WaveformWidget::new(
                    &deck.waveform,
                    self.waveform_state,
                    deck.player_state.playhead_secs().unwrap_or(0.) as f32,
                    deck.player_state.initial_bpm(),
                    &deck.player_state.looping,
                    &self.waveform_caches[deck_index],
                    &deck.path,
                ));
            });
        });
    }
}

impl egui::Widget for DeckWidget<'_> {
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        let deck_height = ui.available_size().y;
        ui.vertical(|ui| {
            for deck_index in 0..4 {
                ui.container(None, deck_height / 4., |ui| {
                    self.add_single_deck(ui, deck_index);
                });
            }
        })
        .response
    }
}

pub fn draw_time_and_loop_size(ui: &mut egui::Ui, deck: &Deck) {
    let (elapsed_secs, duration_secs) = if let Some(file_info) = deck.player_state.file_info {
        let position = deck.player_state.playhead_samples as f32 / file_info.sample_rate as f32;
        let duration = file_info.count_samples as f32 / file_info.sample_rate as f32;

        (Some(position), Some(duration))
    } else {
        (None, None)
    };

    let elapsed_duration = format!(
        "  {} / {}",
        if let Some(elapsed_secs) = elapsed_secs {
            format_time_elapsed(elapsed_secs)
        } else {
            " --:--:--".to_string()
        },
        if let Some(duration_secs) = duration_secs {
            format_time_length(duration_secs)
        } else {
            "--:--".to_string()
        },
    );

    let loop_size = format!(
        "       {}",
        match deck.player_state.loop_length_beat() {
            None => "Loop: 00 OFF".to_string(),
            Some(loop_size_beat) => {
                let enabled = deck.player_state.is_playhead_inside_enabled_loop();
                format!(
                    "Loop: {:02} {}",
                    loop_size_beat,
                    if enabled { "ON" } else { "OFF" }
                )
            }
        }
    );

    let style = ui.style();
    let mut layout_job = LayoutJob::default();
    RichText::new(elapsed_duration)
        .color(style.visuals.text_color())
        .append_to(
            &mut layout_job,
            style,
            FontSelection::Default,
            Align::Center,
        );
    RichText::new(loop_size)
        .color(if deck.player_state.is_playhead_inside_enabled_loop() {
            Color32::RED
        } else {
            style.visuals.text_color()
        })
        .append_to(
            &mut layout_job,
            style,
            FontSelection::Default,
            Align::Center,
        );
    let galley = ui.painter().layout_job(layout_job);
    let (galley_pos, _response) = ui.allocate_exact_size(galley.size(), Sense::empty());
    ui.painter().add(epaint::TextShape::new(
        galley_pos.left_top(),
        galley,
        Color32::RED,
    ));
}

pub fn format_time_elapsed(time_sec: f32) -> String {
    let sign = if time_sec >= 0.0 { "+" } else { "-" };
    let time_sec = time_sec.abs();
    let minutes = (time_sec / 60.0) as i32;
    let seconds = (time_sec).rem_euclid(60.0) as i32;
    let miliseconds = (time_sec * 100.0).rem_euclid(100.0) as i32;
    format!("{sign}{minutes:02}:{seconds:02}.{miliseconds:02}")
}

pub fn format_time_length(time_sec: f32) -> String {
    let minutes = (time_sec / 60.0) as i32;
    let seconds = (time_sec).rem_euclid(60.0) as i32;
    format!("{minutes:02}:{seconds:02}")
}

pub fn format_beat_position_and_beat_size(beat_position: BeatPosition, beat_size: f32) -> String {
    let mut beat = format!("{:.01}", beat_position.beat());
    if beat == "5.0" {
        beat = "1.0".to_string();
    }
    format!(
        "   {}      / {:.00}           Size: {:.00}",
        beat,
        beat_position.bar(4.0),
        beat_size
    )
}

pub fn deck_letter(deck_index: usize) -> char {
    match deck_index {
        1 => 'B',
        2 => 'C',
        3 => 'D',
        0 | _ => 'A',
    }
}
