#![feature(strict_overflow_ops)]
mod calculate;
mod dummy_player;
mod filter;
mod jack;
mod jogwheel;
mod scratch_engine;

use std::time::SystemTime;

use crate::{
    calculate::{
        calc_position_interval_to_jogwheel_rounds, calc_position_interval_to_position_seconds,
        calc_position_seconds_to_jogwheel_interval,
    },
    filter::LowPass,
    jack::Command,
    jack::{Event, JackBackend},
};
use eframe::egui::{self, vec2, Color32, Painter, Pos2, Sense, Stroke, Ui, Vec2, ViewportBuilder};
use egui_plot::{Bar, BarChart, Line, Plot, Points};
use tracing::info;

pub const ROUNDS_PER_MINUTE: f64 = 33. + 1. / 3.;
pub const INTERVALS_PER_ROUND: f64 = 2048.;

fn main() {
    tracing_subscriber::fmt::init();

    let window_size = Vec2 {
        x: 1280.0,
        y: 540.0,
    };
    let native_options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_min_inner_size(window_size),
        ..Default::default()
    };
    eframe::run_native(
        "My egui App",
        native_options,
        Box::new(|cc| Ok(Box::new(MyEguiApp::new(cc)))),
    )
    .expect("Failed starting gui");
}

struct MyEguiApp {
    jack_backend: JackBackend,
    raw_points: Vec<[f64; 2]>,
    lp_points: Vec<[f64; 2]>,
    accum_points: Vec<[f64; 2]>,
    on_off_points: Vec<[f64; 2]>,
    pid_points: Vec<[f64; 2]>,
    tempo_points: Vec<[f64; 2]>,
    lp_filter: LowPass,

    jogwheel_accum: i64,
    player_position_points: Vec<[f64; 2]>,
    player_position_seconds: f64,
    player_tempo: f64,

    start_time: SystemTime,

    last_jog_interval_samples: u64,
    points_time_between_jog_intervals_seconds: Vec<[f64; 2]>,
}

impl MyEguiApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        let jack_backend = JackBackend::new();
        Self {
            jack_backend,
            raw_points: vec![],
            lp_points: vec![],
            accum_points: vec![],
            on_off_points: vec![],
            pid_points: vec![],
            player_position_points: vec![],
            tempo_points: vec![],
            points_time_between_jog_intervals_seconds: vec![],
            lp_filter: LowPass::new(0.8),
            player_position_seconds: 0.,
            player_tempo: 0.,
            start_time: SystemTime::now(),
            jogwheel_accum: 0,

            last_jog_interval_samples: 0,
        }
    }
    fn reset(&mut self) {
        self.raw_points.clear();
        self.lp_points.clear();
        self.on_off_points.clear();
        self.accum_points.clear();
        self.player_position_points.clear();
        self.tempo_points.clear();
        self.points_time_between_jog_intervals_seconds.clear();

        self.start_time = SystemTime::now();
        self.jogwheel_accum = 0;
        self.jack_backend
            .producer_command
            .push(Command::Reset)
            .expect("Failed pushing to producer command queue");
    }
}

impl MyEguiApp {
    pub fn process_backend_events(&mut self) {
        while !self.jack_backend.consumer_event.is_empty() {
            let event = self
                .jack_backend
                .consumer_event
                .pop()
                .expect("Failed popping");
            match event {
                Event::JogInterval { time, value } => {
                    // self.jogwheel.tick(time, value);

                    let value = value as f64;
                    let x = (time) as f64;

                    // Time between jog intervals
                    let time_between_jog_intervals_seconds =
                        (time as u64 - self.last_jog_interval_samples) as f64 / 48000.0;

                    if time_between_jog_intervals_seconds < 0.03 {
                        self.points_time_between_jog_intervals_seconds
                            .push([x, time_between_jog_intervals_seconds]);
                    }

                    self.last_jog_interval_samples = time as u64;

                    // Lowpassed interval
                    let lp_value = self.lp_filter.insert(value);
                    self.lp_points.push([x, lp_value]);

                    // Non lowpassed interval
                    self.raw_points.push([x, value]);
                }
                Event::JogTouch { time } => {
                    let x = (time) as f64;
                    self.on_off_points.push([x, 64.0]);
                }
                Event::JogRelease { time } => {
                    let x = (time) as f64;
                    self.on_off_points.push([x, 0.0]);
                }
                Event::JogPID { time, value } => {
                    let x = (time) as f64;
                    self.pid_points.push([x, value]);
                }
                Event::PlayerPosition {
                    time,
                    position_secs,
                } => {
                    let x = (time) as f64;
                    let accum = calc_position_seconds_to_jogwheel_interval(
                        position_secs,
                        ROUNDS_PER_MINUTE,
                        INTERVALS_PER_ROUND,
                    );
                    // println!("accum=({x:?}, {accum:?})");
                    self.player_position_points.push([x, accum as f64]);
                    self.player_position_seconds = position_secs;
                }
                Event::PlayerTempo { time, tempo } => {
                    let x = (time) as f64;
                    self.tempo_points.push([x, tempo]);
                    // println!("self.tempo_points={:?}", self.tempo_points);
                    // println!("time={time}");
                    // println!(
                    //     "max(self.tempo_points[0])={:?}",
                    //     self.tempo_points.iter().map(|x| x[0] as i64).max()
                    // );
                    self.player_tempo = tempo;
                }
                Event::JogAccum { time, value } => {
                    let x = time as f64;

                    self.accum_points.push([x, value as f64]);
                    self.jogwheel_accum = value;
                    let angle = 360.0 * (value as f32) / 2048.0;
                }
            }
            info!("event={event:?}");
        }
    }
}

impl eframe::App for MyEguiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let start_time = self.start_time;

        self.process_backend_events();

        egui::CentralPanel::default().show(ctx, |ui| {
            // Jogwheel interval plots
            ui.horizontal(|ui| {
                ui.set_min_height(300.0);
                ui.add_space(200.0 + ui.spacing().item_spacing.x);
                ui.vertical_centered_justified(|ui| {
                    let raw_line = Line::new(self.raw_points.clone()).color(Color32::BLUE);
                    let raw_points =
                        Points::new(self.raw_points.clone()).color(Color32::LIGHT_BLUE);
                    let lp_line = Line::new(self.lp_points.clone()).color(Color32::RED);
                    let lp_points = Points::new(self.lp_points.clone()).color(Color32::LIGHT_RED);

                    let time_line =
                        Line::new(self.points_time_between_jog_intervals_seconds.clone())
                            .color(Color32::WHITE);
                    let time_points =
                        Points::new(self.points_time_between_jog_intervals_seconds.clone())
                            .color(Color32::WHITE);
                    let on_off_bars = self
                        .on_off_points
                        .iter()
                        .zip(self.on_off_points.iter().skip(1))
                        .filter_map(|(a, b)| {
                            if a[1] == 64.0 && b[1] == 0.0 {
                                return Some(
                                    Bar::new(a[0], 64.0)
                                        .width(b[0] - a[0])
                                        .fill(Color32::LIGHT_GREEN),
                                );
                            }
                            None
                        })
                        .collect();
                    ui.horizontal(|ui| {
                        ui.set_min_height(300.0);
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() / 2.);
                            Plot::new("interval").show(ui, |plot_ui| {
                                plot_ui.bar_chart(BarChart::new(on_off_bars));

                                plot_ui.line(raw_line);
                                plot_ui.points(raw_points);

                                plot_ui.line(lp_line);
                                plot_ui.points(lp_points);
                            });
                        });
                        Plot::new("time").show(ui, |plot_ui| {
                            plot_ui.points(time_points);
                        });
                    });
                });
            });
            ui.horizontal(|ui| {
                ui.set_min_height(300.0);
                ui.vertical(|ui| {
                    ui.set_min_width(200.0);
                    let jogwheel_accum = self.accum_points.last().map(|l| l[1]).unwrap_or(0.0);
                    let jogwheel_angle = calc_position_interval_to_jogwheel_rounds(
                        jogwheel_accum,
                        INTERVALS_PER_ROUND,
                    );
                    let jogwheel_position = calc_position_interval_to_position_seconds(
                        jogwheel_accum,
                        INTERVALS_PER_ROUND,
                        ROUNDS_PER_MINUTE,
                    );

                    let player_position = self.player_position_seconds;
                    let player_accum = calc_position_seconds_to_jogwheel_interval(
                        player_position,
                        ROUNDS_PER_MINUTE,
                        INTERVALS_PER_ROUND,
                    );
                    let player_angle = calc_position_interval_to_jogwheel_rounds(
                        player_accum,
                        INTERVALS_PER_ROUND,
                    );

                    draw_circle(
                        ui,
                        jogwheel_angle,
                        Color32::BLUE,
                        player_angle,
                        Color32::RED,
                    );
                    ui.label(format!("Jogwheel Accum: {jogwheel_accum:.2}",));
                    ui.label(format!("Jogwheel Degree: {:.2}°", jogwheel_angle));
                    ui.label(format!(
                        "Jogwheel Position (secs): {:.2}°",
                        jogwheel_position
                    ));

                    ui.label(format!("Player Accum: {player_accum:.2}",));
                    ui.label(format!("Player Degree: {:.2}°", player_angle));
                    //
                    ui.label(format!(
                        "Position (secs): {:.4}",
                        self.player_position_seconds
                    ));
                    let player_interval = calc_position_seconds_to_jogwheel_interval(
                        self.player_position_seconds,
                        ROUNDS_PER_MINUTE,
                        INTERVALS_PER_ROUND,
                    );
                    ui.label(format!("Position (interval): {:.2}", player_interval));
                    let error =
                        player_interval - self.accum_points.last().map(|l| l[1]).unwrap_or(0.0);
                    ui.label(format!("Error (interval): {:.2}", error));

                    let time_between_jog_intervals_seconds = self
                        .points_time_between_jog_intervals_seconds
                        .last()
                        .map(|l| l[1])
                        .unwrap_or(0.0);
                    ui.label(format!(
                        "Time between samples: {:.8}",
                        time_between_jog_intervals_seconds
                    ));
                });
                ui.vertical_centered_justified(|ui| {
                    let accum_line = Line::new(self.accum_points.clone()).color(Color32::BLUE);
                    let accum_points = Points::new(self.accum_points.clone()).color(Color32::BLUE);
                    let player_position_line =
                        Line::new(self.player_position_points.clone()).color(Color32::LIGHT_RED);
                    let player_position_points =
                        Points::new(self.player_position_points.clone()).color(Color32::LIGHT_RED);
                    Plot::new("accum").show(ui, |plot_ui| {
                        plot_ui.line(accum_line);
                        plot_ui.points(accum_points);
                        plot_ui.line(player_position_line);
                        plot_ui.points(player_position_points);
                    });
                });
            });
            ui.horizontal(|ui| {
                ui.set_min_height(300.0);
                ui.vertical(|ui| {
                    ui.set_min_width(200.0);
                    ui.label(format!("Tempo: {:.2}", self.player_tempo));
                    // draw_circle(ui, angle, Color32::BLUE);
                    if ui.button("reset").clicked() {
                        self.reset();
                        self.jack_backend
                            .producer_command
                            .push(Command::Reset)
                            .expect("Queue full");
                    }
                });
                ui.vertical_centered_justified(|ui| {
                    let tempo_line =
                        Line::new(self.tempo_points.clone()).color(Color32::LIGHT_YELLOW);
                    let tempo_points =
                        Points::new(self.tempo_points.clone()).color(Color32::LIGHT_YELLOW);
                    Plot::new("tempo").show(ui, |plot_ui| {
                        plot_ui.line(tempo_line);
                        plot_ui.points(tempo_points);
                    });
                });
            });
            ctx.request_repaint();
        });
    }
}

const CIRCLE_SIZE: f32 = 125.0;

pub fn draw_circle(
    ui: &mut Ui,
    angle_a: f64,
    color_a: impl Into<Color32>,
    angle_b: f64,
    color_b: impl Into<Color32>,
) {
    let size = Vec2::splat(CIRCLE_SIZE);
    let (response, painter) = ui.allocate_painter(size, Sense::hover());
    let rect = response.rect;
    let c = rect.center();
    let r = rect.width() / 2.0 - 1.0;
    // Middle line
    painter.line_segment(
        [c - vec2(0.0, r), c + vec2(0.0, r)],
        Stroke::new(1.0, Color32::DARK_GRAY),
    );

    fn draw_line(painter: &Painter, c: Pos2, r: f32, angle: f64, color: Color32) {
        let angle_b = angle * -360.0;
        let stroke_a = Stroke::new(1.0, color);
        painter.circle_stroke(c, r, stroke_a);

        let line_point_a = rotate_point(c - vec2(0.0, r), c, angle_b as f32);
        let line_point_b = rotate_point(c + vec2(0.0, r), c, angle_b as f32);
        painter.line_segment([line_point_a, line_point_b], stroke_a);
    }

    draw_line(&painter, c, r, angle_a, color_a.into());
    draw_line(&painter, c, r, angle_b, color_b.into());
}

pub fn rotate_point(point: Pos2, center: Pos2, angle: f32) -> Pos2 {
    let angle = angle.to_radians();
    let s: f32 = angle.sin();
    let c: f32 = angle.cos();

    // Translate point back to origin
    let translated_point = point - center;

    // Rotate point
    let translated_point = Pos2::new(
        translated_point.x * c - translated_point.y * s,
        translated_point.x * s - translated_point.y * c,
    );

    // Translate point back
    translated_point + center.to_vec2()
}
