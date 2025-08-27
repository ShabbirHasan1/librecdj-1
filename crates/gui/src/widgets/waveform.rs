use std::marker::PhantomData;

use eframe::egui::{Color32, CornerRadius, Pos2, Rect, Shape, Widget};
use libbackend::{
    libplayer::Time,
    libwaveform::{BlockConfig, Waveform},
    state::WaveformMode,
};

use crate::{
    colors::{COLOR_WAVEFORM_BLANK, COLOR_WAVEFORM_HIGH, COLOR_WAVEFORM_LOW, COLOR_WAVEFORM_MID},
    gradient::{ColorGradientOptions, Gradient},
};

#[derive(Debug, Clone)]
pub struct WaveformWidget<'a> {
    waveform: &'a Waveform,
    mode: &'a WaveformMode,
    playhead_seconds: f32,
    bpm: Option<f32>,
}

impl<'a> WaveformWidget<'a> {
    pub fn new(
        waveform: &'a Waveform,
        mode: &'a WaveformMode,
        playhead_seconds: f32,
        bpm: Option<f32>,
    ) -> Self {
        Self {
            waveform,
            mode,
            playhead_seconds,
            bpm,
        }
    }
}

impl<'a> Widget for WaveformWidget<'a> {
    fn ui(self, ui: &mut eframe::egui::Ui) -> eframe::egui::Response {
        let available_size = ui.available_size();
        println!("available_size={:?}", available_size);

        let cursor_min_y = ui.cursor().min.y;

        let blocks_per_beat = 20.;

        let block_config = BlockConfig {
            length_seconds: (self.bpm.unwrap_or(123.) / 60.) / blocks_per_beat,
        };

        // Zoom
        let playhead_margin_left = Time::Beat(4.0);
        let playhead_span = Time::Beat(16.0);
        let playhead_margin_right = Time::Beat(4.0);

        // TODO: This somehow depends on the margins/spans
        let beats_in_view = available_size.x
            / (playhead_margin_left.to_beats(self.waveform.sample_rate, self.bpm)
                + playhead_span.to_beats(self.waveform.sample_rate, self.bpm)
                + playhead_margin_right.to_beats(self.waveform.sample_rate, self.bpm));
        let block_height = available_size.y / 3.;
        let blocks_in_view = ui.available_size().x / (beats_in_view * blocks_per_beat);
        let block_width = ui.available_size().x / blocks_in_view;

        let mut shapes: Vec<Shape> = Vec::with_capacity(blocks_in_view as usize + 1);

        // The first pixel on the screen refers to this second
        let start_seconds = self.playhead_seconds
            - playhead_margin_left.to_seconds(self.waveform.sample_rate, self.bpm);

        // The first block on the screen
        let start_block_index = start_seconds / block_config.length_seconds;
        let offset_blocks = start_block_index.fract();

        println!("ui.cursor={:#?}", ui.cursor());
        let mut cursor_x = ui.cursor().min.x;
        let mut cursor_block_index = start_block_index;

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

        for _i in 0..blocks_in_view as usize {
            enum Band {
                Low,
                Mid,
                High,
            }
            let create_shape = |cursor_x: &f32, band: Band, loudness_db: f32| {
                let min = Pos2::new(
                    *cursor_x,
                    cursor_min_y
                        + match band {
                            Band::Low => 2. * block_height,
                            Band::Mid => 1. * block_height,
                            Band::High => 0.0,
                        },
                );
                let max = Pos2::new(
                    *cursor_x + block_width,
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
                        Band::Low => gradient_lows.lookup_color(loudness_linear),
                        Band::Mid => gradient_mids.lookup_color(loudness_linear),
                        Band::High => gradient_highs.lookup_color(loudness_linear),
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
                    .block_bands_max(&block_config, cursor_block_index as usize);
                shapes.push(create_shape(&cursor_x, Band::Low, bands_average[0]));
                shapes.push(create_shape(&cursor_x, Band::Mid, bands_average[1]));
                shapes.push(create_shape(&cursor_x, Band::High, bands_average[2]));
            }
            cursor_x += block_width;
            cursor_block_index += 1.;
        }
        println!("shapes={:#?}", shapes.first());
        ui.painter().add(shapes);
        ui.response()
    }
}
