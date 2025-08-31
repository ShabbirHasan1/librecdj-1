use std::marker::PhantomData;

use eframe::egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Widget, pos2};
use libbackend::{
    libplayer::Time,
    libwaveform::{BlockConfig, Waveform},
    state::WaveformMode,
};

use crate::{
    colors::{COLOR_WAVEFORM_BLANK, COLOR_WAVEFORM_HIGH, COLOR_WAVEFORM_LOW, COLOR_WAVEFORM_MID},
    egui_extension::LibreCDJUI,
    gradient::{ColorGradientOptions, Gradient},
};

#[derive(Debug, Clone)]
pub struct WaveformWidget<'a> {
    waveform: &'a Waveform,
    mode: &'a WaveformMode,
    playhead_seconds: f32,
    initial_bpm: Option<f32>,
}

impl<'a> WaveformWidget<'a> {
    pub fn new(
        waveform: &'a Waveform,
        mode: &'a WaveformMode,
        playhead_seconds: f32,
        initial_bpm: Option<f32>,
    ) -> Self {
        Self {
            waveform,
            mode,
            playhead_seconds,
            initial_bpm,
        }
    }
}

impl<'a> Widget for WaveformWidget<'a> {
    fn ui(self, ui: &mut eframe::egui::Ui) -> eframe::egui::Response {
        let available_size = ui.available_size();
        println!("available_size={:?}", available_size);

        let cursor_min_x = ui.cursor().min.x;
        let cursor_min_y = ui.cursor().min.y;

        // TODO: Make gradients Lazy statics
        let gradient_lows = Gradient::with_options(&ColorGradientOptions::StartEnd {
            start: *COLOR_WAVEFORM_BLANK,
            end: *COLOR_WAVEFORM_LOW,
            steps: 128,
        });
        let gradient_mids = Gradient::with_options(&ColorGradientOptions::StartEnd {
            start: *COLOR_WAVEFORM_BLANK,
            end: *COLOR_WAVEFORM_MID,
            steps: 128,
        });
        let gradient_highs = Gradient::with_options(&ColorGradientOptions::StartEnd {
            start: *COLOR_WAVEFORM_BLANK,
            end: *COLOR_WAVEFORM_HIGH,
            steps: 128,
        });
        match self.mode {
            WaveformMode::Zoom => {
                let blocks_per_beat = 16;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / blocks_per_beat as f32,
                };

                // dbg!(block_config.length_seconds);

                let playhead_margin_left = Time::Beat(4.0);
                let playhead_span = Time::Beat(16.0);
                let playhead_margin_right = playhead_margin_left.clone();
                //
                // The first pixel on the screen refers to this second
                let start_seconds = self.playhead_seconds
                    - playhead_margin_left.to_seconds(self.waveform.sample_rate, self.initial_bpm);

                // The first block on the screen
                let start_block_index = start_seconds / block_config.length_seconds;
                // println!(
                //     "start_block_index={start_block_index} block_config.length_seconds={}",
                //     block_config.length_seconds
                // );

                let offset_blocks = {
                    let start_block_index_fract = start_block_index.fract();
                    if start_block_index_fract < 0. {
                        1.0 + start_block_index_fract
                    } else {
                        start_block_index_fract
                    }
                };

                // TODO: This somehow depends on the margins/spans
                let beats_in_view = (playhead_margin_left
                    .to_beats(self.waveform.sample_rate, self.initial_bpm)
                    + playhead_span.to_beats(self.waveform.sample_rate, self.initial_bpm)
                    + playhead_margin_right.to_beats(self.waveform.sample_rate, self.initial_bpm))
                    as usize;
                // dbg!(beats_in_view);

                let block_height = available_size.y / 3.;

                let blocks_in_view =
                    beats_in_view * blocks_per_beat + if offset_blocks == 0. { 0 } else { 1 };
                // dbg!(blocks_in_view);
                // println!("blocks_in_view={}", blocks_in_view);
                let block_width = available_size.x / blocks_in_view as f32;
                // println!("block_width={}", block_width);

                let mut shapes: Vec<Shape> = Vec::with_capacity(blocks_in_view);

                // println!(
                //     "offset_blocks={} start_block_index={}",
                //     offset_blocks, start_block_index
                // );

                // println!("ui.cursor={:#?}", ui.cursor());
                let mut cursor_x = ui.cursor().min.x;
                let mut cursor_block_index = start_block_index;

                // Draw Waveform blocks
                for i in 0..blocks_in_view {
                    // if i == 0 {
                    //    println!("cursor_x={cursor_x}");
                    // }
                    enum Band {
                        Low,
                        Mid,
                        High,
                    }
                    let max_x = if i == 0 {
                        cursor_x + ((1. - offset_blocks) * block_width)
                    } else if i == blocks_in_view as usize - 1 {
                        cursor_x + (offset_blocks * block_width)
                    } else {
                        cursor_x + block_width
                    };

                    let create_shape = |cursor_x: &f32, band: Band, loudness_db: f32| {
                        let min = pos2(
                            *cursor_x,
                            cursor_min_y
                                + match band {
                                    Band::Low => 2. * block_height,
                                    Band::Mid => 1. * block_height,
                                    Band::High => 0.0,
                                },
                        );
                        let max = pos2(
                            max_x,
                            cursor_min_y
                                + match band {
                                    Band::Low => 3. * block_height,
                                    Band::Mid => 2. * block_height,
                                    Band::High => 1. * block_height,
                                },
                        );

                        let loudness_linear = 10.0_f32.powf(loudness_db / 20.0);
                        Shape::rect_filled(
                            Rect::from_min_max(min, max),
                            CornerRadius::default(),
                            match band {
                                Band::Low => {
                                    gradient_lows.lookup_color(loudness_linear.powf(2.) * 2.)
                                }
                                Band::Mid => gradient_mids.lookup_color(loudness_linear),
                                Band::High => gradient_highs.lookup_color(loudness_linear * 3.),
                            },
                        )
                    };
                    if cursor_block_index < 0.
                        || cursor_block_index >= self.waveform.block_count(&block_config) as f32
                    {
                        // noop
                    } else {
                        let bands_average = self
                            .waveform
                            .block_bands_rms(&block_config, cursor_block_index as usize);
                        shapes.push(create_shape(&cursor_x, Band::Low, bands_average[0]));
                        shapes.push(create_shape(&cursor_x, Band::Mid, bands_average[1]));
                        shapes.push(create_shape(&cursor_x, Band::High, bands_average[2]));
                    }
                    cursor_x = max_x;
                    cursor_block_index += 1.;
                }

                println!("shapes.first={:#?}", shapes.first());
                // println!("shapes.last={:#?}", shapes.last());
                ui.painter().add(shapes);

                // Draw playhead
                // Should be directly before
                let stroke_width = block_width;
                let playhead_x = cursor_min_x
                    + (playhead_margin_left.to_beats(self.waveform.sample_rate, self.initial_bpm)
                        * (blocks_per_beat as f32 + 1.)
                        * block_width
                        - stroke_width);
                ui.painter().add(Shape::line_segment(
                    [
                        pos2(playhead_x, ui.cursor().min.y),
                        pos2(playhead_x, ui.cursor().min.y + available_size.y),
                    ],
                    Stroke::new(1.0, Color32::PURPLE),
                ));
                ui.response()
            }
            WaveformMode::Overview => {
                //
                let blocks_per_beat = 16;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / blocks_per_beat as f32,
                };

                // dbg!(block_config.length_seconds);

                //
                // The first pixel on the screen refers to this second

                // The first block on the screen
                let start_block_index = 0.0;
                // println!(
                //     "start_block_index={start_block_index} block_config.length_seconds={}",
                //     block_config.length_seconds
                // );

                // TODO: This somehow depends on the margins/spans
                let beats_in_view = (self.waveform.duration_seconds() / 60.
                    * self.initial_bpm.unwrap_or(123.0))
                    as usize;
                // dbg!(beats_in_view);

                let block_height = available_size.y / 3.;

                let blocks_in_view = beats_in_view * blocks_per_beat;
                // dbg!(blocks_in_view);
                // println!("blocks_in_view={}", blocks_in_view);
                let block_width = available_size.x / blocks_in_view as f32;
                // println!("block_width={}", block_width);

                let mut shapes: Vec<Shape> = Vec::with_capacity(blocks_in_view);

                // println!(
                //     "offset_blocks={} start_block_index={}",
                //     offset_blocks, start_block_index
                // );

                // println!("ui.cursor={:#?}", ui.cursor());
                let mut cursor_x = ui.cursor().min.x;
                let mut cursor_block_index = start_block_index;

                // Draw Waveform blocks
                for _i in 0..blocks_in_view {
                    // if i == 0 {
                    //    println!("cursor_x={cursor_x}");
                    // }
                    enum Band {
                        Low,
                        Mid,
                        High,
                    }
                    let max_x = cursor_x + block_width;

                    let create_shape = |cursor_x: &f32, band: Band, loudness_db: f32| {
                        let min = pos2(
                            *cursor_x,
                            cursor_min_y
                                + match band {
                                    Band::Low => 2. * block_height,
                                    Band::Mid => 1. * block_height,
                                    Band::High => 0.0,
                                },
                        );
                        let max = pos2(
                            max_x,
                            cursor_min_y
                                + match band {
                                    Band::Low => 3. * block_height,
                                    Band::Mid => 2. * block_height,
                                    Band::High => 1. * block_height,
                                },
                        );

                        let loudness_linear = 10.0_f32.powf(loudness_db / 20.0);
                        Shape::rect_filled(
                            Rect::from_min_max(min, max),
                            CornerRadius::default(),
                            match band {
                                Band::Low => {
                                    gradient_lows.lookup_color(loudness_linear.powf(2.) * 2.)
                                }
                                Band::Mid => gradient_mids.lookup_color(loudness_linear),
                                Band::High => gradient_highs.lookup_color(loudness_linear * 3.),
                            },
                        )
                    };
                    if cursor_block_index < 0.
                        || cursor_block_index >= self.waveform.block_count(&block_config) as f32
                    {
                        // noop
                    } else {
                        let bands_average = self
                            .waveform
                            .block_bands_rms(&block_config, cursor_block_index as usize);
                        shapes.push(create_shape(&cursor_x, Band::Low, bands_average[0]));
                        shapes.push(create_shape(&cursor_x, Band::Mid, bands_average[1]));
                        shapes.push(create_shape(&cursor_x, Band::High, bands_average[2]));
                    }
                    cursor_x = max_x;
                    cursor_block_index += 1.;
                }

                println!("shapes.first={:#?}", shapes.first());
                // println!("shapes.last={:#?}", shapes.last());
                ui.painter().add(shapes);

                // Draw playhead
                // Should be directly before

                // Draw Playhead
                // if let Some(playhead_x) = playhead_x {
                //     let playheader_x_width = 1.0;
                //     ui.painter().vline(
                //         ui.cursor().min.x + playhead_x,
                //         ui.cursor().min.y + PLAYHEAD_MARGIN_TOP_BOTTOM
                //             ..=ui.cursor().min.y + ui.available_height()
                //                 - PLAYHEAD_MARGIN_TOP_BOTTOM,
                //         Stroke::new(playheader_x_width, Color32::BLACK),
                //     );
                // }
                let stroke_width = 1.0;
                let playhead_x = cursor_min_x
                    + if self.playhead_seconds == 0. {
                        -1.0
                    } else if self.playhead_seconds < 0. {
                        -2.0
                    } else {
                        (self.playhead_seconds / self.waveform.duration_seconds()).min(1.0)
                            * available_size.x
                    };
                ui.painter().add(Shape::line_segment(
                    [
                        pos2(playhead_x, ui.cursor().min.y),
                        pos2(playhead_x, ui.cursor().min.y + available_size.y),
                    ],
                    Stroke::new(stroke_width, Color32::PURPLE),
                ));
                ui.response()
            }
        }
    }
}
