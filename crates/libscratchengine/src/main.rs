#![feature(strict_overflow_ops)]
mod filter;
mod jack;
mod scratch_engine;

use std::{
    ops::Neg,
    time::{Duration, SystemTime},
};

use crate::jack::{Event, JackBackend};
use eframe::egui::{
    self, vec2, Color32, Pos2, Sense, Stroke, SystemTheme, Ui, Vec2, ViewportBuilder,
};
use egui_plot::{Bar, BarChart, Line, Plot, Points};
use filter::LowPass;
use jack::{position_seconds_to_jogwheel_interval, Command};
use tracing::{debug, info};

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
    angle: f32,
    lp_angle: f32,
    jack_backend: JackBackend,
    accum: i32,
    raw_points: Vec<[f64; 2]>,
    lp_points: Vec<[f64; 2]>,
    accum_points: Vec<[f64; 2]>,
    on_off_points: Vec<[f64; 2]>,
    pid_points: Vec<[f64; 2]>,
    tempo_points: Vec<[f64; 2]>,
    lp_filter: LowPass,

    player_position_points: Vec<[f64; 2]>,
    player_position_seconds: f64,
    player_tempo: f64,

    start_time: SystemTime,
}

impl MyEguiApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        let jack_backend = JackBackend::new();
        Self {
            angle: 0.0,
            lp_angle: 0.0,
            jack_backend,
            accum: 0,
            raw_points: vec![],
            lp_points: vec![],
            accum_points: vec![],
            on_off_points: vec![],
            pid_points: vec![],
            player_position_points: vec![],
            tempo_points: vec![],
            lp_filter: LowPass::new(0.8),
            player_position_seconds: 0.,
            player_tempo: 0.,
            start_time: SystemTime::now(),
        }
    }
    fn reset(&mut self) {
        self.angle = 0.0;
        self.lp_angle = 0.0;
        self.accum = 0;
        self.raw_points.clear();
        self.lp_points.clear();
        self.on_off_points.clear();
        self.accum_points.clear();
        self.player_position_points.clear();
        self.tempo_points.clear();
        self.start_time = SystemTime::now();
    }
}

impl eframe::App for MyEguiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let start_time = self.start_time;
        while !self.jack_backend.consumer_event.is_empty() {
            let event = self
                .jack_backend
                .consumer_event
                .pop()
                .expect("Failed popping");
            match event {
                Event::JogInterval { time, value } => {
                    // self.jogwheel.tick(time, value);

                    let angle = 360.0 * (value as f32) / 2048.0;
                    self.angle -= angle;
                    self.accum += value;
                    let value = value as f64;
                    let x = (time) as f64;
                    let lp_value = self.lp_filter.insert(value);
                    let lp_angle = 360.0 * (lp_value as f32) / 2048.0;
                    self.lp_angle -= lp_angle;
                    self.raw_points.push([x, value]);
                    self.lp_points.push([x, lp_value]);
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
                    let accum = position_seconds_to_jogwheel_interval(position_secs);
                    // println!("accum=({x:?}, {accum:?})");
                    self.player_position_points.push([x, accum as f64]);
                    self.player_position_seconds = position_secs;
                }
                Event::PlayerTempo { time, tempo } => {
                    let x = (time) as f64;
                    self.tempo_points.push([x, tempo]);
                    // println!("self.tempo_points={:?}", self.tempo_points);
                    println!("time={time}");
                    println!(
                        "max(self.tempo_points[0])={:?}",
                        self.tempo_points.iter().map(|x| x[0] as i64).max()
                    );
                    self.player_tempo = tempo;
                }
                Event::JogAccum { time, value } => {
                    let x = time as f64;

                    self.accum_points.push([x, value as f64]);
                }
            }
            info!("event={event:?}");
        }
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
                    Plot::new("interval").show(ui, |plot_ui| {
                        plot_ui.bar_chart(BarChart::new(on_off_bars));
                        plot_ui.line(raw_line);
                        plot_ui.points(raw_points);
                        plot_ui.line(lp_line);
                        plot_ui.points(lp_points);
                    });
                });
            });
            ui.horizontal(|ui| {
                ui.set_min_height(300.0);
                ui.vertical(|ui| {
                    ui.set_min_width(200.0);
                    draw_circle(ui, self.angle, Color32::BLUE);
                    draw_circle(ui, self.lp_angle, Color32::RED);
                    ui.label(format!(
                        "Accum: {:.2}",
                        self.accum_points.last().map(|l| l[1]).unwrap_or(0.0)
                    ));
                });
                ui.vertical_centered_justified(|ui| {
                    let accum_line =
                        Line::new(self.accum_points.clone()).color(Color32::LIGHT_YELLOW);
                    let accum_points =
                        Points::new(self.accum_points.clone()).color(Color32::LIGHT_YELLOW);
                    let player_position_line =
                        Line::new(self.player_position_points.clone()).color(Color32::LIGHT_GREEN);
                    let player_position_points = Points::new(self.player_position_points.clone())
                        .color(Color32::LIGHT_GREEN);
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
                    let angle =
                        position_seconds_to_jogwheel_interval(self.player_position_seconds).neg();
                    draw_circle(ui, angle, Color32::BLUE);
                    if ui.button("reset").clicked() {
                        self.reset();
                        self.jack_backend
                            .producer_command
                            .push(Command::Reset)
                            .expect("Queue full");
                    }
                    // ui.label(format!(
                    //     "Elapsed: {:.2}",
                    //     self.start_time.elapsed().unwrap().as_secs_f64()
                    // ));
                    ui.label(format!(
                        "Position (secs): {:.4}",
                        self.player_position_seconds
                    ));
                    let player_interval =
                        position_seconds_to_jogwheel_interval(self.player_position_seconds);
                    ui.label(format!("Position (interval): {:.2}", player_interval));
                    let error = player_interval
                        - self.accum_points.last().map(|l| l[1]).unwrap_or(0.0) as f32;
                    ui.label(format!("Error (interval): {:.2}", error));
                    ui.label(format!("Tempo: {:.2}", self.player_tempo));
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

pub fn draw_circle(ui: &mut Ui, angle: f32, color: impl Into<Color32>) {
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

    let stroke = Stroke::new(1.0, color);
    painter.circle_stroke(c, r, stroke);

    let line_point_a = rotate_point(c - vec2(0.0, r), c, angle);
    let line_point_b = rotate_point(c + vec2(0.0, r), c, angle);
    painter.line_segment([line_point_a, line_point_b], stroke);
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
