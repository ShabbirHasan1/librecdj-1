use std::{
    marker::PhantomData,
    rc::Rc,
    sync::{Arc, Mutex},
};

use eframe::{
    egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Widget, pos2},
    emath::GuiRounding,
};
use libbackend::{
    libplayer::Time,
    libwaveform::{BlockConfig, Waveform},
    state::{WaveformMode, WaveformState},
};
use tracing::error;

use crate::{
    cache::Cache,
    colors::{
        COLOR_PLAYHEAD, COLOR_WAVEFORM_BLANK, COLOR_WAVEFORM_HIGH, COLOR_WAVEFORM_LOW,
        COLOR_WAVEFORM_MID,
    },
    egui_extension::LibreCDJUI,
    gradient::{ColorGradientOptions, Gradient},
};

#[derive(Debug, Clone)]
pub struct WaveformBlockCache {
    pub zoom: Arc<Mutex<Cache<usize, [f32; 3], BlockConfig>>>,
    pub overview: Arc<Mutex<Cache<usize, [f32; 3], BlockConfig>>>,
}

impl WaveformBlockCache {
    pub fn new() -> Self {
        Self {
            zoom: Arc::new(Mutex::new(Cache::new())),
            overview: Arc::new(Mutex::new(Cache::new())),
        }
    }
}

pub struct WaveformWidget<'a> {
    waveform: &'a Waveform,
    waveform_state: &'a WaveformState,
    playhead_seconds: f32,
    initial_bpm: Option<f32>,
    waveform_cache: &'a WaveformBlockCache,
}

impl<'a> WaveformWidget<'a> {
    pub fn new(
        waveform: &'a Waveform,
        waveform_state: &'a WaveformState,
        playhead_seconds: f32,
        initial_bpm: Option<f32>,
        waveform_cache: &'a WaveformBlockCache,
    ) -> Self {
        Self {
            waveform,
            waveform_state,
            playhead_seconds,
            initial_bpm,
            waveform_cache,
        }
    }
}

impl<'a> Widget for WaveformWidget<'a> {
    fn ui(mut self, ui: &mut eframe::egui::Ui) -> eframe::egui::Response {
        let available_size = ui.available_size();
        // println!("available_size={:?}", available_size);

        let cursor_min_x = ui.cursor().min.x;
        let cursor_min_y = ui.cursor().min.y;
        let pixels_per_point = ui.pixels_per_point();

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

        let playhead_x: f32;
        let margin_top_bottom_px = available_size.y / 16.;

        let block_height = (available_size.y - 2. * margin_top_bottom_px) / 3.;
        enum Band {
            Low,
            Mid,
            High,
        }

        let create_shape = |cursor_x: &f32, max_x: &f32, band: Band, loudness_db: f32| {
            let min = pos2(
                *cursor_x,
                cursor_min_y
                    + margin_top_bottom_px
                    + match band {
                        Band::Low => 2. * block_height,
                        Band::Mid => 1. * block_height,
                        Band::High => 0.0,
                    },
            );
            let max = pos2(
                *max_x,
                cursor_min_y
                    + margin_top_bottom_px
                    + match band {
                        Band::Low => 3. * block_height,
                        Band::Mid => 2. * block_height,
                        Band::High => 1. * block_height,
                    },
            );

            let loudness_linear = 10.0_f32.powf(loudness_db / 20.0);
            Shape::rect_filled(
                Rect::from_min_max(min, max).round_to_pixels(pixels_per_point),
                CornerRadius::default(),
                match band {
                    Band::Low => gradient_lows.lookup_color(loudness_linear),
                    Band::Mid => gradient_mids.lookup_color(loudness_linear),
                    Band::High => gradient_highs.lookup_color(loudness_linear),
                },
            )
        };

        let waveform_block_shapes: Vec<Shape> = match self.waveform_state.mode {
            WaveformMode::Zoom => {
                let blocks_per_beat = 16;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / blocks_per_beat as f32,
                };

                // dbg!(block_config.length_seconds);

                let playhead_margin_left = Time::Beat(4.0);
                let playhead_span: Time = self.waveform_state.span_size_beats.into();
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

                // Add Waveform blocks to shapes
                for i in 0..blocks_in_view {
                    let max_x = if i == 0 {
                        cursor_x + ((1. - offset_blocks) * block_width)
                    } else if i == blocks_in_view as usize - 1 {
                        cursor_x + (offset_blocks * block_width)
                    } else {
                        cursor_x + block_width
                    };

                    if cursor_block_index < 0.
                        || cursor_block_index >= self.waveform.block_count(&block_config) as f32
                    {
                        // noop
                    } else {
                        let cursor_block_index_usize = cursor_block_index as usize;
                        let mut cache_zoom = self.waveform_cache.zoom.lock().unwrap();
                        let bands_average = cache_zoom.lookup_or_insert(
                            &cursor_block_index_usize,
                            &block_config,
                            || {
                                self.waveform
                                    .block_bands_rms(&block_config, cursor_block_index_usize)
                            },
                        );
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::Low,
                            bands_average[0] + 6.,
                        ));
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::Mid,
                            bands_average[1] + 6.,
                        ));
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::High,
                            bands_average[2] + 6.,
                        ));
                    }
                    cursor_x = max_x;
                    cursor_block_index += 1.;
                }

                // println!("shapes.first={:#?}", shapes.first());

                // Set x position of playhead
                let stroke_width = block_width;
                playhead_x = cursor_min_x
                    + (playhead_margin_left.to_beats(self.waveform.sample_rate, self.initial_bpm)
                        * (blocks_per_beat as f32 + 1.)
                        * block_width
                        - stroke_width);
                shapes
            }
            WaveformMode::Overview => {
                const BLOCKS_PER_BEAT_OVERVIEW: usize = 1;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / BLOCKS_PER_BEAT_OVERVIEW as f32,
                };

                // dbg!(block_config.length_seconds);

                // The first block on the screen
                let start_block_index = 0.0;
                // println!(
                //     "start_block_index={start_block_index} block_config.length_seconds={}",
                //     block_config.length_seconds
                // );

                let beats_in_view =
                    self.waveform.count_beats(self.initial_bpm.unwrap_or(123.0)) as usize;
                // dbg!(beats_in_view);

                let blocks_in_view = beats_in_view * BLOCKS_PER_BEAT_OVERVIEW;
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

                // Add Waveform blocks to shapes
                for _i in 0..blocks_in_view {
                    // if i == 0 {
                    //    println!("cursor_x={cursor_x}");
                    // }
                    let max_x = cursor_x + block_width;

                    if cursor_block_index < 0.
                        || cursor_block_index >= self.waveform.block_count(&block_config) as f32
                    {
                        // noop
                    } else {
                        let cursor_block_index_usize = cursor_block_index as usize;
                        let mut cache_overview = self.waveform_cache.overview.lock().unwrap();
                        let bands_average = cache_overview.lookup_or_insert(
                            &cursor_block_index_usize,
                            &block_config,
                            || {
                                self.waveform
                                    .block_bands_rms(&block_config, cursor_block_index_usize)
                            },
                        );
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::Low,
                            bands_average[0] + 9.,
                        ));
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::Mid,
                            bands_average[1] + 9.,
                        ));
                        shapes.push(create_shape(
                            &cursor_x,
                            &max_x,
                            Band::High,
                            bands_average[2] + 24.,
                        ));
                    }
                    cursor_x = max_x;
                    cursor_block_index += 1.;
                }
                playhead_x = cursor_min_x
                    + if self.playhead_seconds == 0. {
                        -1.0
                    } else if self.playhead_seconds < 0. {
                        -2.0
                    } else {
                        (self.playhead_seconds / self.waveform.duration_seconds()).min(1.0)
                            * available_size.x
                    };
                shapes
            }
        };

        // Draw waveform block shapes
        ui.painter().add(waveform_block_shapes);

        // Draw playheader
        const STROKE_WIDTH: f32 = 1.0;
        ui.painter().add(Shape::dashed_line_with_offset(
            &[
                pos2(playhead_x, ui.cursor().min.y).round_to_pixel_center(pixels_per_point),
                pos2(playhead_x, ui.cursor().min.y + available_size.y)
                    .round_to_pixel_center(pixels_per_point),
            ],
            Stroke::new(STROKE_WIDTH, *COLOR_PLAYHEAD),
            &[available_size.y / 7.],
            &[available_size.y / 7.],
            available_size.y / 14.,
        ));

        ui.response()
    }
}
