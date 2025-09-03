use crate::{
    colors::COLOR_TEXT,
    egui_extension::LibreCDJUI,
    key_handling::on_raw_input_hook,
    widgets::{
        decks::DeckWidget,
        library::{LibraryWidget, SIGNAL_LIBRARY_CURRENT_AMOUNT_ITEMS},
        popups::Popup,
        waveform::WaveformBlockCache,
    },
};

use eframe::egui::{self, Color32, CornerRadius, Margin, Spacing, Style, Vec2, Visuals};
use egui_extras::install_image_loaders;
use libbackend::{
    backend::{Backend, BackendEvent},
    jack::JackBackend,
};
use tracing::debug;

pub struct App {
    pub backend: Backend,
    pub jack_backend: JackBackend,
    pub waveform_caches: [WaveformBlockCache; 4],
}

fn setup_fonts(ctx: &egui::Context) {
    // Start with the default fonts (we will be adding to them rather than replacing them).
    let mut fonts = egui::FontDefinitions::default();

    let hack_regular_name = "Hack-Regular";
    // Install my own font (maybe supporting non-latin characters).
    // .ttf and .otf files supported.
    fonts.font_data.insert(
        hack_regular_name.to_owned(),
        egui::FontData::from_static(include_bytes!("../fonts/Hack-Regular.ttf")).into(),
    );

    // Put my font first (highest priority) for proportional text:
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, hack_regular_name.to_owned());

    // Put my font as last fallback for monospace:
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push(hack_regular_name.to_owned());

    // Tell egui to use these fonts:
    ctx.set_fonts(fonts);
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut backend: Backend,
        jack_backend: JackBackend,
    ) -> Result<Self, anyhow::Error> {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        backend
            .library
            .set_ui_height_arc(Some(SIGNAL_LIBRARY_CURRENT_AMOUNT_ITEMS.clone()));

        setup_fonts(&cc.egui_ctx);

        install_image_loaders(&cc.egui_ctx);

        cc.egui_ctx.set_style(Style {
            spacing: Spacing {
                item_spacing: Vec2::new(0.0, 0.0),
                window_margin: Margin::same(0),
                ..Default::default()
            },
            ..Default::default()
        });

        cc.egui_ctx.set_visuals(Visuals {
            override_text_color: Some(*COLOR_TEXT),
            ..Default::default()
        });

        let waveform_caches = [
            WaveformBlockCache::new(),
            WaveformBlockCache::new(),
            WaveformBlockCache::new(),
            WaveformBlockCache::new(),
        ];

        Ok(Self {
            backend,
            jack_backend,
            waveform_caches,
        })
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Some(backend_event) = self.backend.pop_event() {
            debug!("backend_event={backend_event:?}");
            match backend_event {
                BackendEvent::ClearImages => {
                    ctx.forget_all_images();
                }
                BackendEvent::FullScreen(toggle) => match toggle {
                    Some(enable_fullscreen) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(enable_fullscreen))
                    }
                    None => {
                        let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fullscreen));
                    }
                },
            }
        }

        // Make sure image loaders never grow bigger then 100mb
        let image_loaders_unlocked = ctx.loaders().image.clone();
        let mut image_loaders = image_loaders_unlocked.lock();
        for image_loader in image_loaders.iter_mut() {
            const MAX_IMAGE_LOADER_CACHE: usize = 1024 * 1024 * 100;
            if image_loader.byte_size() >= MAX_IMAGE_LOADER_CACHE {
                image_loader.forget_all();
            }
        }

        self.backend.calculate_state();
        match self.backend.state.screen {
            libbackend::state::Screen::Main => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.painter().rect_filled(
                        ui.clip_rect(),
                        CornerRadius::default(),
                        Color32::WHITE,
                    );

                    const DECK_HEIGHT: f32 = 400.0;
                    ui.container(None, DECK_HEIGHT, |ui| {
                        ui.add(DeckWidget::new(
                            &self.backend.state.decks,
                            &self.backend.state.positions,
                            &self.backend.state.waveform_state,
                            &self.waveform_caches,
                            &self.backend.state.selected_deck_index,
                        ));
                    });
                    if ui.available_height() > 100. {
                        ui.container(None, None, |ui| {
                            ui.add(LibraryWidget::new(&self.backend));
                        });

                        if let Some(popup_state) = &mut self.backend.state.popup {
                            ui.add(Popup::new(popup_state));
                        }
                    }

                    ctx.request_repaint();
                });
            }
            libbackend::state::Screen::Exit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        on_raw_input_hook(self, ctx, raw_input)
    }
}
