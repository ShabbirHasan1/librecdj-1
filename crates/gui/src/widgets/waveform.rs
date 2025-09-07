use std::{
    cell::LazyCell,
    sync::{Arc, Mutex},
};

use eframe::{
    egui::{Color32, CornerRadius, Rect, Shape, Stroke, Ui, Widget, pos2},
    emath::GuiRounding,
};
use libbackend::{
    libplayer::{Beat, LoopState},
    libwaveform::{BlockConfig, Waveform},
    state::{WaveformMode, WaveformState},
};

use crate::{
    cache::Cache,
    colors::{
        COLOR_LOOP_ACTIVE, COLOR_LOOP_ACTIVE_LINE, COLOR_LOOP_INACTIVE, COLOR_LOOP_INACTIVE_LINE,
        COLOR_PLAYHEAD, COLOR_WAVEFORM_BLANK, COLOR_WAVEFORM_HIGH, COLOR_WAVEFORM_LOW,
        COLOR_WAVEFORM_MID,
    },
    gradient::{ColorGradientOptions, Gradient},
};

const STROKE_WIDTH: f32 = 1.0;
const PLAYHEAD_MARGIN_LEFT: Beat = Beat(8.0);
const PLAYHEAD_MARGIN_RIGHT: Beat = Beat(0.);

const GRADIENT_LOW: LazyCell<Gradient<Color32>> = LazyCell::new(|| {
    Gradient::with_options(&ColorGradientOptions::StartEnd {
        start: *COLOR_WAVEFORM_BLANK,
        end: *COLOR_WAVEFORM_LOW,
        steps: 128,
    })
});
const GRADIENT_MID: LazyCell<Gradient<Color32>> = LazyCell::new(|| {
    Gradient::with_options(&ColorGradientOptions::StartEnd {
        start: *COLOR_WAVEFORM_BLANK,
        end: *COLOR_WAVEFORM_MID,
        steps: 128,
    })
});
const GRADIENT_HIGH: LazyCell<Gradient<Color32>> = LazyCell::new(|| {
    Gradient::with_options(&ColorGradientOptions::StartEnd {
        start: *COLOR_WAVEFORM_BLANK,
        end: *COLOR_WAVEFORM_HIGH,
        steps: 128,
    })
});

#[derive(Debug, Clone)]
pub struct WaveformBlockCache {
    pub zoom: Arc<Mutex<Cache<usize, [f32; 3]>>>,
    pub overview: Arc<Mutex<Cache<usize, [f32; 3]>>>,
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
    waveform: &'a Option<Waveform>,
    waveform_state: &'a WaveformState,
    playhead_seconds: f32,
    initial_bpm: Option<f32>,
    looping: &'a Option<LoopState>,
    waveform_cache: &'a WaveformBlockCache,
    file_id: &'a str,
}

impl<'a> WaveformWidget<'a> {
    pub fn new(
        waveform: &'a Option<Waveform>,
        waveform_state: &'a WaveformState,
        playhead_seconds: f32,
        initial_bpm: Option<f32>,
        looping: &'a Option<LoopState>,
        waveform_cache: &'a WaveformBlockCache,
        file_id: &'a str,
    ) -> Self {
        Self {
            waveform,
            waveform_state,
            playhead_seconds,
            initial_bpm,
            looping,
            waveform_cache,
            file_id,
        }
    }
}

pub enum ScreenPosition {
    Exact(f32),
    OutsideLeft,
    OutsideRight,
}

impl<'a> Widget for WaveformWidget<'a> {
    fn ui(self, ui: &mut eframe::egui::Ui) -> eframe::egui::Response {
        let available_size = ui.available_size();

        let cursor_min_x = ui.cursor().min.x;
        let cursor_min_y = ui.cursor().min.y;
        let pixels_per_point = ui.pixels_per_point();

        let playhead_x: f32;
        let margin_top_bottom_px = available_size.y / 16.;

        let block_height = (available_size.y - 2. * margin_top_bottom_px) / 3.;
        enum Band {
            Low,
            Mid,
            High,
        }

        let create_block_band_shape =
            |cursor_x: &f32, max_x: &f32, band: Band, loudness_db: f32| {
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
                        Band::Low => GRADIENT_LOW.lookup_color(loudness_linear),
                        Band::Mid => GRADIENT_MID.lookup_color(loudness_linear),
                        Band::High => GRADIENT_HIGH.lookup_color(loudness_linear),
                    },
                )
            };

        let create_loop_indicator = |loop_start_screen_x: f32,
                                     loop_end_screen_x: f32,
                                     is_loop_active: bool|
         -> Vec<Shape> {
            let mut shapes: Vec<Shape> = Vec::with_capacity(3);
            let min = pos2(loop_start_screen_x, cursor_min_y + margin_top_bottom_px)
                .round_to_pixels(pixels_per_point);
            let max = pos2(
                loop_end_screen_x,
                cursor_min_y + available_size.y - margin_top_bottom_px,
            )
            .round_to_pixels(pixels_per_point);
            let shape_loop_inner = Shape::rect_filled(
                Rect::from_min_max(min, max),
                CornerRadius::default(),
                if is_loop_active {
                    *COLOR_LOOP_ACTIVE
                } else {
                    *COLOR_LOOP_INACTIVE
                },
            );

            let stroke_line = Stroke::new(
                2.0,
                if is_loop_active {
                    *COLOR_LOOP_ACTIVE_LINE
                } else {
                    *COLOR_LOOP_INACTIVE_LINE
                },
            );
            shapes.push(shape_loop_inner);
            if loop_start_screen_x > cursor_min_x
                && loop_start_screen_x < cursor_min_x + available_size.x
            {
                shapes.push(Shape::line(
                    vec![
                        pos2(loop_start_screen_x, cursor_min_y + margin_top_bottom_px),
                        pos2(
                            loop_start_screen_x,
                            cursor_min_y + available_size.y - margin_top_bottom_px,
                        ),
                    ],
                    stroke_line,
                ));
            }

            if loop_end_screen_x > cursor_min_x
                && loop_end_screen_x < cursor_min_x + available_size.x
            {
                shapes.push(Shape::line(
                    vec![
                        pos2(loop_end_screen_x, cursor_min_y + margin_top_bottom_px),
                        pos2(
                            loop_end_screen_x,
                            cursor_min_y + available_size.y - margin_top_bottom_px,
                        ),
                    ],
                    stroke_line,
                ));
            }
            shapes
        };

        let waveform_block_shapes: Vec<Shape> = match self.waveform_state.mode {
            WaveformMode::Zoom => {
                let blocks_per_beat = 16;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / blocks_per_beat as f32,
                };

                let playhead_margin_left: Beat =
                    Beat((self.waveform_state.span_size_beats.into_f32() / 2.).floor());
                let playhead_span: Beat = self.waveform_state.span_size_beats;
                let playhead_margin_right: Beat = PLAYHEAD_MARGIN_RIGHT;

                // Set x position of playhead
                playhead_x = Self::playhead_position_when_zoom(
                    cursor_min_x,
                    available_size.x,
                    playhead_margin_left,
                    playhead_span,
                    playhead_margin_right,
                );

                if let Some(waveform) = self.waveform {
                    //
                    // The first pixel on the screen refers to this second
                    let start_seconds = self.playhead_seconds
                        - playhead_margin_left
                            .into_time()
                            .to_seconds(waveform.sample_rate, self.initial_bpm);

                    // The first block on the screen
                    let start_block_index = block_config.seconds_to_block_index(start_seconds);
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
                    let beats_in_view =
                        (playhead_margin_left + playhead_span + playhead_margin_right).into_usize();

                    let blocks_in_view = beats_in_view * blocks_per_beat;
                    let block_width = available_size.x / blocks_in_view as f32;

                    // Actually we might display one block more, but this shouldn't affect the block_width
                    let blocks_in_view = blocks_in_view + if offset_blocks == 0. { 0 } else { 1 };

                    let mut shapes: Vec<Shape> = Vec::with_capacity(blocks_in_view);

                    //     "offset_blocks={} start_block_index={}",
                    //     offset_blocks, start_block_index
                    // );

                    let mut cursor_x = ui.cursor().min.x;
                    let mut cursor_block_index: i32 = start_block_index as i32;

                    // Add Waveform blocks to shapes
                    let mut cache_zoom = self.waveform_cache.zoom.lock().unwrap();
                    let mut cache_zoom = cache_zoom.validate_cache((&self.file_id, &block_config));

                    let block_index_to_sreen_x = |block_index: f32| -> f32 {
                        let block_index_relative = (block_index - start_block_index)
                            .max(-1.)
                            .min(blocks_in_view as f32);
                        println!("block_index_relative={block_index_relative}");
                        cursor_min_x + (block_index_relative * block_width)
                    };

                    for i in 0..blocks_in_view {
                        let max_x = if i == 0 {
                            cursor_x + ((1. - offset_blocks) * block_width)
                        } else if i == blocks_in_view as usize - 1 {
                            cursor_x + (offset_blocks * block_width)
                        } else {
                            cursor_x + block_width
                        };

                        if cursor_block_index < 0
                            || cursor_block_index >= waveform.block_count(&block_config) as i32
                        {
                            // noop
                        } else {
                            let cursor_block_index_usize = cursor_block_index as usize;
                            let bands_average =
                                cache_zoom.lookup_or_insert(&cursor_block_index_usize, || {
                                    waveform
                                        .block_bands_rms(&block_config, cursor_block_index_usize)
                                });
                            shapes.push(create_block_band_shape(
                                &cursor_x,
                                &max_x,
                                Band::Low,
                                bands_average[0] + 6.,
                            ));
                            shapes.push(create_block_band_shape(
                                &cursor_x,
                                &max_x,
                                Band::Mid,
                                bands_average[1] + 6.,
                            ));
                            shapes.push(create_block_band_shape(
                                &cursor_x,
                                &max_x,
                                Band::High,
                                bands_average[2] + 6.,
                            ));
                        }
                        cursor_x = max_x;
                        cursor_block_index += 1;
                    }

                    // Draw loop marker
                    if let Some(looping) = self.looping {
                        let loop_start_block_index = block_config.seconds_to_block_index(
                            looping.start as f32 / waveform.sample_rate as f32,
                        );
                        let loop_end_block_index = block_config.seconds_to_block_index(
                            looping.end as f32 / waveform.sample_rate as f32,
                        );

                        let loop_start_screen_x = block_index_to_sreen_x(loop_start_block_index);
                        let loop_end_screen_x = block_index_to_sreen_x(loop_end_block_index);

                        let playhead_samples =
                            (self.playhead_seconds * waveform.sample_rate as f32) as i64;
                        let is_loop_active = looping.is_loop_active(playhead_samples);

                        shapes.extend_from_slice(
                            create_loop_indicator(
                                loop_start_screen_x,
                                loop_end_screen_x,
                                is_loop_active,
                            )
                            .as_slice(),
                        );
                    }

                    shapes
                } else {
                    vec![]
                }
            }
            WaveformMode::Overview => {
                const BLOCKS_PER_BEAT_OVERVIEW: usize = 1;

                let block_config = BlockConfig {
                    length_seconds: (60. / self.initial_bpm.unwrap_or(123.))
                        / BLOCKS_PER_BEAT_OVERVIEW as f32,
                };

                // The first block on the screen
                let start_block_index = 0.0;

                if let Some(waveform) = self.waveform {
                    let beats_in_view =
                        waveform.count_beats(self.initial_bpm.unwrap_or(123.0)) as usize;

                    let blocks_in_view = beats_in_view * BLOCKS_PER_BEAT_OVERVIEW;
                    let block_width = available_size.x / blocks_in_view as f32;

                    let mut shapes: Vec<Shape> = Vec::with_capacity(blocks_in_view);

                    //     "offset_blocks={} start_block_index={}",
                    //     offset_blocks, start_block_index
                    // );

                    let mut cursor_x = ui.cursor().min.x;
                    let mut cursor_block_index = start_block_index;

                    let mut cache_overview = self.waveform_cache.overview.lock().unwrap();
                    let mut cache_overview =
                        cache_overview.validate_cache((&self.file_id, &block_config));

                    // Add Waveform blocks to shapes
                    for _ in 0..blocks_in_view {
                        // if i == 0 {
                        // }
                        let max_x = cursor_x + block_width;

                        if cursor_block_index < 0.
                            || cursor_block_index >= waveform.block_count(&block_config) as f32
                        {
                            // noop
                        } else {
                            let cursor_block_index_usize = cursor_block_index as usize;
                            let bands_average =
                                cache_overview.lookup_or_insert(&cursor_block_index_usize, || {
                                    waveform
                                        .block_bands_rms(&block_config, cursor_block_index_usize)
                                });
                            shapes.push(create_block_band_shape(
                                &cursor_x,
                                &max_x,
                                Band::Low,
                                bands_average[0] + 9.,
                            ));
                            shapes.push(create_block_band_shape(
                                &cursor_x,
                                &max_x,
                                Band::Mid,
                                bands_average[1] + 9.,
                            ));
                            shapes.push(create_block_band_shape(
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
                            (self.playhead_seconds / waveform.duration_seconds()).min(1.0)
                                * available_size.x
                        };
                    // Draw loop marker
                    if let Some(looping) = self.looping {
                        let loop_start_block_index = block_config.seconds_to_block_index(
                            looping.start as f32 / waveform.sample_rate as f32,
                        );
                        let loop_end_block_index = block_config.seconds_to_block_index(
                            looping.end as f32 / waveform.sample_rate as f32,
                        );

                        let block_index_to_screen_x = |block_index: f32| -> f32 {
                            cursor_min_x + (available_size.x / blocks_in_view as f32) * block_index
                        };

                        let loop_start_screen_x = block_index_to_screen_x(loop_start_block_index);
                        let loop_end_screen_x = block_index_to_screen_x(loop_end_block_index);

                        let playhead_samples =
                            (self.playhead_seconds * waveform.sample_rate as f32) as i64;
                        let is_loop_active = looping.is_loop_active(playhead_samples);

                        shapes.extend_from_slice(
                            create_loop_indicator(
                                loop_start_screen_x,
                                loop_end_screen_x,
                                is_loop_active,
                            )
                            .as_slice(),
                        );
                    }
                    shapes
                } else {
                    playhead_x = -2.;
                    vec![]
                }
            }
        };

        // Draw waveform block shapes
        ui.painter().add(waveform_block_shapes);

        // Draw playheader
        const STROKE_WIDTH: f32 = 1.0;
        ui.painter().add(Shape::line(
            vec![
                pos2(playhead_x, ui.cursor().min.y).round_to_pixels(pixels_per_point),
                pos2(playhead_x, ui.cursor().min.y + available_size.y)
                    .round_to_pixels(pixels_per_point),
            ],
            Stroke::new(STROKE_WIDTH, *COLOR_PLAYHEAD),
        ));

        Self::render_playhead(ui, playhead_x);

        ui.response()
    }
}

impl<'a> WaveformWidget<'a> {
    pub fn render_playhead(ui: &mut Ui, playhead_x: f32) {
        let pixels_per_point = ui.pixels_per_point();
        let available_size = ui.available_size();
        // Draw playheader
        ui.painter().add(Shape::line(
            vec![
                pos2(playhead_x, ui.cursor().min.y).round_to_pixels(pixels_per_point),
                pos2(playhead_x, ui.cursor().min.y + available_size.y)
                    .round_to_pixels(pixels_per_point),
            ],
            Stroke::new(STROKE_WIDTH, *COLOR_PLAYHEAD),
        ));
    }

    pub fn playhead_position_when_zoom(
        cursor_min_x: f32,
        available_size_x: f32,
        playhead_margin_left: Beat,
        playhead_span: Beat,
        playhead_margin_right: Beat,
    ) -> f32 {
        cursor_min_x
            + (available_size_x
                * (playhead_margin_left.into_f32()
                    / (playhead_margin_left.into_f32()
                        + playhead_span.into_f32()
                        + playhead_margin_right.into_f32())))
            + STROKE_WIDTH
    }
}
