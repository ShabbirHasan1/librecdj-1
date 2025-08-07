use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, LazyLock};

use eframe::egui::{
    self, Color32, CornerRadius, Id, Image, InnerResponse, LayerId, Layout, Rect, RichText, Sense,
    Shape, Stroke, TextWrapMode, Ui, UiBuilder, Vec2, Widget, pos2, vec2,
};
use libbackend::library::{LibraryItem, LibraryItemFile};

use crate::colors::{COLOR_LIBRARY_BACKGROUND, deck_color};
use crate::egui_extension::LibreCDJUI;

const LIBRARY_PADDING_LEFT: f32 = 10.0;
const LIBRARY_COLUMN_SPACING: f32 = 28.0;
const LIBRARY_MIN_ITEM_HEIGHT: f32 = 20.0;

pub static SIGNAL_LIBRARY_CURRENT_AMOUNT_ITEMS: LazyLock<Arc<AtomicU16>> =
    LazyLock::new(|| Arc::new(AtomicU16::new(0)));

pub struct LibraryWidget<'a> {
    pub library_state: &'a libbackend::library::LibraryState,
    pub selected_deck: usize,
}

use libbackend::backend::Backend;

use super::decks::WIDTH_INDICATOR;
impl<'a> LibraryWidget<'a> {
    pub fn new(backend: &'a Backend) -> Self {
        Self {
            library_state: &backend.state.library,
            selected_deck: backend.selected_deck(),
        }
    }
}

impl egui::Widget for LibraryWidget<'_> {
    fn ui(mut self, ui: &mut Ui) -> egui::Response {
        let available_size = ui.available_size();
        ui.style_no_spacing();

        ui.horizontal(|ui| {
            ui.container(WIDTH_INDICATOR, available_size.y, |ui| {
                let painter = ui.painter();
                let line_start = pos2(ui.cursor().min.x + WIDTH_INDICATOR / 2., ui.cursor().min.y);
                let line_end = pos2(line_start.x, line_start.y + ui.available_height());
                painter.add(Shape::LineSegment {
                    points: [line_start, line_end],
                    stroke: Stroke::new(1.5, Color32::BLACK),
                });
            });
            ui.container(None, None, |ui| {
                ui.vertical(|ui| {
                    let height = available_size.y;
                    let width = available_size.x;

                    ui.painter().rect_filled(
                        ui.available_rect(),
                        CornerRadius::default(),
                        COLOR_LIBRARY_BACKGROUND,
                    );

                    // Draw library path
                    ui.add_horizontal_full_space(Vec2::new(width, 40.0), |ui| {
                        ui.label(self.library_state.path.to_string_lossy().to_string())
                    });
                    let height = height - 40.0;
                    let count_fitting_items = (height / LIBRARY_MIN_ITEM_HEIGHT).floor() as usize;
                    SIGNAL_LIBRARY_CURRENT_AMOUNT_ITEMS.store(
                        TryInto::<u16>::try_into(count_fitting_items).expect("U16 to small") + 1,
                        Ordering::Relaxed,
                    );

                    let virtual_list_range = {
                        let half_fitting_items = count_fitting_items / 2;
                        let selected = self.library_state.selected as i64;
                        let start = selected - half_fitting_items as i64;
                        let end = selected - 1 + half_fitting_items as i64;
                        (start, end)
                    };
                    let real_item_height = height / (count_fitting_items as f32);

                    for library_item_index in virtual_list_range.0..=virtual_list_range.1 {
                        ui.add_horizontal_full_space(Vec2::new(width, real_item_height), |ui| {
                            self.item(ui, library_item_index);
                        });
                    }

                    // Draw cover image
                    let cover_width = available_size.x * 0.2;
                    let cover_height = cover_width;
                    let cover_size = vec2(cover_width, cover_height);

                    if let Some((
                        _,
                        LibraryItem::File(LibraryItemFile {
                            name,
                            path,
                            metadata: Some(metadata),
                            played,
                            picture: Some(picture),
                        }),
                    )) = self.library_state.selected()
                    {
                        ui.scope_builder(
                            UiBuilder::new()
                                .layer_id(LayerId::new(egui::Order::Foreground, Id::new("cover"))),
                            |ui| {
                                let available_size = ui.window_size();
                                // println!("available_size={available_size:?}");
                                let cover_pos_a = pos2(0., 0.);
                                let cover_pos_b = pos2(
                                    available_size.x - cover_width,
                                    available_size.y - cover_height,
                                );
                                ui.allocate_rect(
                                    Rect::from_two_pos(cover_pos_a, cover_pos_b),
                                    Sense::empty(),
                                );
                                ui.horizontal(|ui| {
                                    ui.add_space(available_size.x - cover_width);
                                    ui.fill(Some(cover_width), Some(cover_height), Color32::RED);
                                    let file_extension = match picture.mime_type {
                                        Some(ref file_extension) => file_extension
                                            .as_str()
                                            .replace("image/", "")
                                            .to_lowercase(),
                                        None => "jpeg".to_string(),
                                    };
                                    let path = format!("bytes://{path}.{file_extension}");
                                    ui.add(
                                        Image::new(
                                            Image::from_bytes(path, picture.data.clone())
                                                .source(ui.ctx()),
                                        )
                                        .fit_to_exact_size(vec2(cover_width, cover_height)),
                                    );
                                });
                            },
                        );
                    }
                    // ui.allocate_ui_at_rect(Vec2::new(cover_width, cover_height), |ui| {
                    // });
                });
            });
        })
        .response
    }
}

impl LibraryWidget<'_> {
    pub fn item(&mut self, ui: &mut Ui, library_item_index: i64) {
        let available_rect = ui.available_rect();
        fn add_col<R>(
            ui: &mut Ui,
            width: f32,
            height: f32,
            add_contents: impl FnOnce(&mut Ui) -> R,
        ) -> InnerResponse<R> {
            ui.container(width, height, |ui| {
                ui.set_min_width(width);
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                add_contents(ui)
            })
        }

        if library_item_index > self.library_state.items.len() as i64 - 1
            || library_item_index < 0
            || self.library_state.items.is_empty()
        {
            ui.painter().rect_filled(
                available_rect,
                CornerRadius::default(),
                COLOR_LIBRARY_BACKGROUND,
            );
            ui.add_space(LIBRARY_PADDING_LEFT);
            add_col(ui, 30.0, available_rect.height(), |ui| ui.label("..."));
            return;
        }
        let library_item_index: usize = library_item_index as usize;
        if let Some(item) = self.library_state.items.get(library_item_index) {
            let is_selected = library_item_index == self.library_state.selected;

            ui.painter().rect_filled(
                available_rect,
                CornerRadius::default(),
                if is_selected {
                    deck_color(self.selected_deck)
                } else {
                    COLOR_LIBRARY_BACKGROUND
                },
            );

            let mut render_library_item = |bpm: Option<f32>,
                                           key: &str,
                                           artist: &str,
                                           track_title: &str,
                                           mood: &str,
                                           comment: &str,
                                           played: bool| {
                let ui_label_strikedthrough_if_played = |ui: &mut Ui, text: &str| {
                    let mut rich_text = RichText::new(text);
                    if played {
                        rich_text = rich_text.strikethrough();
                    }
                    ui.label(rich_text)
                };
                ui.add_space(LIBRARY_PADDING_LEFT);
                let available_width = ui.available_width() - 2. * LIBRARY_PADDING_LEFT;
                add_col(ui, 0.05 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, &format!("{:.2}", bpm.unwrap_or(0.0)))
                });
                ui.add_space(LIBRARY_COLUMN_SPACING);
                add_col(ui, 0.025 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, key)
                });
                ui.add_space(LIBRARY_COLUMN_SPACING);
                add_col(ui, 0.2 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, artist)
                });
                ui.add_space(LIBRARY_COLUMN_SPACING);
                add_col(ui, 0.2 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, track_title)
                });
                ui.add_space(LIBRARY_COLUMN_SPACING);
                add_col(ui, 0.15 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, mood)
                });
                ui.add_space(LIBRARY_COLUMN_SPACING);
                add_col(ui, 0.3 * available_width, available_rect.height(), |ui| {
                    ui_label_strikedthrough_if_played(ui, comment)
                });
            };
            match item {
                libbackend::library::LibraryItem::Dir(dir_name) => {
                    ui.add_space(LIBRARY_PADDING_LEFT);
                    add_col(ui, ui.available_width(), available_rect.height(), |ui| {
                        ui.label(dir_name)
                    });
                }
                libbackend::library::LibraryItem::Section { name } => {
                    ui.add_space(LIBRARY_PADDING_LEFT);
                    add_col(ui, ui.available_width(), available_rect.height(), |ui| {
                        ui.label(format!("-- {name} --"))
                    });
                }
                libbackend::library::LibraryItem::File(LibraryItemFile {
                    name,
                    path: _,
                    metadata,
                    played,
                    picture: _,
                }) => {
                    if let Some(metadata) = metadata {
                        render_library_item(
                            metadata.bpm,
                            &metadata.key,
                            &metadata.artist,
                            &metadata.title,
                            &metadata.mood,
                            &metadata.comment,
                            *played,
                        );
                    } else {
                        ui.add_space(LIBRARY_PADDING_LEFT);
                        add_col(ui, ui.available_width(), available_rect.height(), |ui| {
                            ui.label(name)
                        });
                    }
                }
            }
        } else {
            ui.painter().rect_filled(
                available_rect,
                CornerRadius::default(),
                COLOR_LIBRARY_BACKGROUND,
            );
        }
    }
}
