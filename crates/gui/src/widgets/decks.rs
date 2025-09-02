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

const DECK_HEIGHT: f32 = 100.0;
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

            const WAVEFORM_MARGIN_TOP_BOTTOM: i8 = 10;
            ui.container(None, None, |ui| {
                let deck = &self.decks[deck_index];
                if let Some(waveform) = &deck.waveform {
                    let offset_top = match deck_index {
                        0 => 0.,
                        1 => 1.,
                        2 => 0.,
                        3 => 1.,
                        _ => panic!(),
                    };
                    ui.add(WaveformWidget::new(
                        waveform,
                        self.waveform_state,
                        deck.player_state.playhead_secs().unwrap_or(0.) as f32,
                        deck.player_state.initial_bpm(),
                        &self.waveform_caches[deck_index],
                        offset_top,
                    ));
                } else if self.waveform_state.mode == WaveformMode::Zoom {
                    let playhead_x = WaveformWidget::playhead_position_when_zoom(
                        ui.cursor().min.x,
                        ui.available_size().x,
                        Beat(4.),
                        self.waveform_state.span_size_beats,
                        Beat(4.),
                    );
                    WaveformWidget::render_playhead(ui, playhead_x);
                }
            });
        });
    }

    // pub fn render_waveform(&mut self, ui: &mut egui::Ui, deck_index: usize) {
    //     let deck = &self.decks[deck_index];
    //     let mode = self.waveform_mode;
    //     let waveform_width_px = ui.available_width();
    //     let bar_width_px = 1.0;
    //     let count_bars = (waveform_width_px / bar_width_px) as usize;
    //     let offset_ratio_playhead = 1. / 4.;

    //     let playhead_samples = deck.player_state.playhead_samples;

    //     if let Some(waveform) = &deck.waveform {
    //         let waveform_len = waveform.bands.len();

    //         let bpm = deck.player_state.initial_bpm().unwrap_or(128.0);

    //         // Size of each waveform chunk
    //         let len_waveform_chunk_as_samples: i64 =
    //             (waveform.sample_rate as f32 / waveform.window_size as f32 / (bpm / 60.0) / 10.0)
    //                 as i64;

    //         let waveform_playhead_pos = (playhead_samples / waveform.window_size as i64)
    //             .div_euclid(len_waveform_chunk_as_samples)
    //             * len_waveform_chunk_as_samples;

    //         let waveform_sums: Vec<[f32; 3]> = match self.waveform_mode {
    //             WaveformMode::Zoom => {
    //                 // The first position in waveform from which we want to draw
    //                 let waveform_start_pos: i64 = waveform_playhead_pos
    //                     - ((len_waveform_chunk_as_samples * count_bars as i64) as f32
    //                         * offset_ratio_playhead) as i64;
    //                 trace!(
    //                     "waveform_start_pos={waveform_start_pos} waveform_playhead_pos={waveform_playhead_pos}"
    //                 );

    //                 vec![0.0; waveform_width_px as usize]
    //                     .iter()
    //                     .enumerate()
    //                     .map(|(i, _)| {
    //                         let mut max_lo: f32 = -70.;
    //                         let mut max_mi: f32 = -70.;
    //                         let mut max_hi: f32 = -70.;

    //                         let waveform_sum_pos: i64 = waveform_start_pos + len_waveform_chunk_as_samples * i as i64;

    //                         if i == 0 {
    //                             trace!("waveform_sum_pos={waveform_sum_pos} waveform_widht={waveform_width_px} sum_len={len_waveform_chunk_as_samples}");
    //                         }

    //                         if waveform_sum_pos >= 0
    //                             && waveform_sum_pos < waveform_len as i64 - len_waveform_chunk_as_samples
    //                         {
    //                             let waveform_sum_pos = waveform_sum_pos as usize;
    //                             for c in 0..len_waveform_chunk_as_samples {
    //                                 let chunk_bands = waveform.bands[waveform_sum_pos + c as usize];
    //                                 max_lo = max_lo.max(chunk_bands[0]);
    //                                 max_mi = max_mi.max(chunk_bands[1]);
    //                                 max_hi = max_hi.max(chunk_bands[2]);
    //                             }

    //                         }
    //                         [max_lo, max_mi, max_hi]
    //                     })
    //                     .collect()
    //             }
    //             WaveformMode::Overview => {
    //                 let len_one_bar_in_samples: usize = waveform_len / count_bars;

    //                 vec![0.0; count_bars]
    //                     .iter()
    //                     .enumerate()
    //                     .map(|(i, _)| {
    //                         let mut max_lo: f32 = -70.;
    //                         let mut max_mi: f32 = -70.;
    //                         let mut max_hi: f32 = -70.;

    //                         // // Average x samples to be one bar
    //                         let pos_start = len_one_bar_in_samples * i;
    //                         let pos_end = len_one_bar_in_samples * (i + 1);
    //                         for c in pos_start..pos_end {
    //                             let chunk_bands = waveform.bands[c];

    //                             max_lo = max_lo.max(chunk_bands[0]);
    //                             max_mi = max_mi.max(chunk_bands[1]);
    //                             max_hi = max_hi.max(chunk_bands[2]);
    //                         }

    //                         [max_lo, max_mi, max_hi]
    //                     })
    //                     .collect()
    //             }
    //         };

    //         let mut shapes: Vec<Shape> = vec![];

    //         let gradient_lows = Gradient::with_options(&ColorGradientOptions::StartEnd {
    //             start: *COLOR_WAVEFORM_BLANK,
    //             end: *COLOR_WAVEFORM_LOW,
    //             steps: 128,
    //         });
    //         let gradient_mids = Gradient::with_options(&ColorGradientOptions::StartEnd {
    //             start: *COLOR_WAVEFORM_BLANK,
    //             end: *COLOR_WAVEFORM_MID,
    //             steps: 128,
    //         });
    //         let gradient_highs = Gradient::with_options(&ColorGradientOptions::StartEnd {
    //             start: *COLOR_WAVEFORM_BLANK,
    //             end: *COLOR_WAVEFORM_HIGH,
    //             steps: 128,
    //         });
    //         for (x, bands) in waveform_sums.iter().enumerate() {
    //             for y in 0..3 {
    //                 let band_loudness = bands[2 - y];
    //                 let band_loudness_linear_gain = 10.0_f32.powf(band_loudness / 20.0);
    //                 // let band_loudness_log_gain = band_loudness_linear_gain.powf(2.0);
    //                 let band_ratio = band_loudness_linear_gain;

    //                 let color = {
    //                     // let ratio = (1. / 127.) * (127. - b as f32);
    //                     let ratio = band_ratio;

    //                     if y == 0 {
    //                         // Highs
    //                         let color = gradient_highs.lookup_color(ratio);
    //                         Some(color)
    //                     } else if y == 1 {
    //                         // Mids
    //                         let color = gradient_mids.lookup_color(ratio);
    //                         Some(color)
    //                     } else {
    //                         // Lows
    //                         let color = gradient_lows.lookup_color(ratio);
    //                         Some(color)
    //                     }
    //                 };

    //                 let bar_height = ui.available_height() / 3.0;

    //                 if let Some(color) = color {
    //                     let min = Pos2::new(
    //                         ui.cursor().min.x + (x as f32 * bar_width_px),
    //                         ui.cursor().min.y + (y as f32 * bar_height),
    //                     );
    //                     let max = Pos2::new(
    //                         ui.cursor().min.x + ((x + 1) as f32 * bar_width_px),
    //                         ui.cursor().min.y + ((y + 1) as f32 * bar_height),
    //                     );
    //                     shapes.push(Shape::rect_filled(
    //                         Rect::from_min_max(min, max),
    //                         CornerRadius::default(),
    //                         color,
    //                     ))
    //                 }
    //             }
    //         }
    //         ui.painter().add(shapes);
    //     }

    //     // X Position of the playhead on the screen
    //     let playhead_x: Option<f32> = if deck.waveform.is_some() && *mode == WaveformMode::Overview
    //     {
    //         Some(if let Some(file_info) = deck.player_state.file_info {
    //             if playhead_samples >= file_info.count_samples as i64 {
    //                 waveform_width_px
    //             } else if playhead_samples == 0 {
    //                 -1.0
    //             } else if playhead_samples < 0 {
    //                 -2.0
    //             } else {
    //                 (playhead_samples as f32 / file_info.count_samples as f32) * waveform_width_px
    //             }
    //         } else {
    //             -1.0
    //         })
    //     } else if *mode == WaveformMode::Overview {
    //         None
    //     } else {
    //         Some(waveform_width_px * offset_ratio_playhead)
    //     };

    //     // Draw Playhead
    //     if let Some(playhead_x) = playhead_x {
    //         let playheader_x_width = 1.0;
    //         ui.painter().vline(
    //             ui.cursor().min.x + playhead_x,
    //             ui.cursor().min.y + PLAYHEAD_MARGIN_TOP_BOTTOM
    //                 ..=ui.cursor().min.y + ui.available_height() - PLAYHEAD_MARGIN_TOP_BOTTOM,
    //             Stroke::new(playheader_x_width, Color32::BLACK),
    //         );
    //     }
    // }
}

impl egui::Widget for DeckWidget<'_> {
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        ui.vertical(|ui| {
            for deck_index in 0..4 {
                ui.container(None, DECK_HEIGHT, |ui| {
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
