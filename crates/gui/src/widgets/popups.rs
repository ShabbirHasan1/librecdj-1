use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Id, RichText, ScrollArea, Stroke, TextFormat,
    TextWrapMode, Ui,
    text::{CCursor, LayoutJob, LayoutSection},
    text_selection::{self, text_cursor_state::cursor_rect},
    vec2,
};
use libbackend::state::{
    PopupState, TextInput,
    edit_metadata::{EditMetadataState, MetadataKey},
    virtual_list::VirtualList,
};

use crate::{
    colors::{
        COLOR_BACKGROUND, COLOR_POPUP_FRAME, COLOR_ROW_A, COLOR_ROW_B, COLOR_ROW_SELECTED,
        COLOR_TEXT, COLOR_TEXT_LIGHT,
    },
    egui_extension::LibreCDJUI,
};

macro_rules! tx {
    ($($key: ident: $value: tt),+) => {
        pub mod tx {
            $(
                pub const $key: &str = $value;
            )*
        }
    }
}

tx! {
    ADD_TO_PLAYLIST: "Add to playlist",
    DELETE_PLAYLIST_ITEM: "Delete playlist item",
    MAIN: "Main",
    JUMP_TO_SECTION: "Jump to section",
    MOVE_TO_SECTION: "Move to section",
    EDIT_METADATA: "Edit Metadata",
    NEW_PLAYLIST: "New Playlist",
    QUIT: "Quit",
    CANCEL: "Cancel",
    ESC: "ESC",
    ARTIST: "Artist",
    TITLE: "Title",
    BPM: "BPM",
    KEY: "Key",
    MOOD: "Mood",
    COMMENT: "Comment"
}

const MAX_WIDTH: f32 = 300.0;
const TITLE_HEIGHT: f32 = 30.0;
const INNER_MARGIN: f32 = 3.0;
const PADDING: f32 = 20.0;
const ITEM_HEIGHT_FACTOR: f32 = 2.0;

pub struct Popup<'a> {
    popup_state: &'a mut PopupState,
}

impl<'a> Popup<'a> {
    pub fn new(popup_state: &'a mut PopupState) -> Self {
        Self { popup_state }
    }

    fn draw_vlist<T>(ui: &mut Ui, vlist: &VirtualList<T>, label_fn: impl Fn(&T) -> String) {
        let available_height = ui.available_height();
        let item_height: f32 = ui.row_height() * ITEM_HEIGHT_FACTOR;
        let count_fitting_items = (available_height / item_height).floor() as usize;
        let real_item_height = available_height / count_fitting_items as f32;

        for library_item_index in vlist.range(count_fitting_items) {
            // ui.set_min_width(width);
            ui.container(None, real_item_height, |ui| {
                ui.fill(
                    None,
                    None,
                    if library_item_index == vlist.selected as i64 {
                        *COLOR_ROW_SELECTED
                    } else if library_item_index % 2 == 0 {
                        *COLOR_ROW_A
                    } else {
                        *COLOR_ROW_B
                    },
                );
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                let label_text =
                    if library_item_index < 0 || library_item_index >= vlist.len() as i64 {
                        "...".into()
                    } else {
                        label_fn(&vlist.items[library_item_index as usize])
                    };
                Frame {
                    inner_margin: INNER_MARGIN.into(),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(label_text);
                    });
                });
            });
        }
    }
}

impl egui::Widget for Popup<'_> {
    fn ui(mut self, ui: &mut egui::Ui) -> egui::Response {
        let row_height = ui.row_height();

        const COUNT_ITEMS: f32 = 8.;
        #[allow(non_snake_case)]
        let MAX_INNER_HEIGHT: f32 = row_height * ITEM_HEIGHT_FACTOR * COUNT_ITEMS;
        #[allow(non_snake_case)]
        let MAX_HEIGHT: f32 = MAX_INNER_HEIGHT + TITLE_HEIGHT + 2. * INNER_MARGIN;

        let pos = egui::pos2(
            ui.window_width() - MAX_WIDTH - PADDING,
            ui.window_height() - MAX_HEIGHT - PADDING,
        );
        egui::Area::new(egui::Id::new("popup"))
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                ui.container(Some(MAX_WIDTH), Some(MAX_HEIGHT), |ui| {
                    Frame {
                        fill: *COLOR_BACKGROUND,
                        stroke: Stroke::new(1.0, *COLOR_POPUP_FRAME),
                        inner_margin: INNER_MARGIN.into(),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.container(
                            MAX_WIDTH - 2. * INNER_MARGIN,
                            TITLE_HEIGHT - 2. * INNER_MARGIN,
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_max_height(TITLE_HEIGHT - 2. * INNER_MARGIN);
                                    ui.label(RichText::new(tx::ESC).color(*COLOR_TEXT_LIGHT));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let menu_name = match &self.popup_state {
                                                PopupState::AddToPlaylist(_) => tx::ADD_TO_PLAYLIST,
                                                PopupState::DeletePlaylistItem(_) => {
                                                    tx::DELETE_PLAYLIST_ITEM
                                                }
                                                PopupState::MainMenu(_) => tx::MAIN,
                                                PopupState::MoveToM3USection(_) => {
                                                    tx::MOVE_TO_SECTION
                                                }
                                                PopupState::JumpToM3USection(_) => {
                                                    tx::JUMP_TO_SECTION
                                                }
                                                PopupState::EditMetadata(_) => tx::EDIT_METADATA,
                                                PopupState::NewPlaylist(_) => tx::NEW_PLAYLIST,
                                            };
                                            ui.label(menu_name);
                                        },
                                    );
                                });
                            },
                        );
                    });

                    egui::Frame {
                        fill: *COLOR_BACKGROUND,
                        stroke: Stroke::new(1.0, *COLOR_POPUP_FRAME),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.container(None, None, |ui| match &mut self.popup_state {
                            PopupState::MainMenu(_main_menu_state) => {
                                let item_height = ui.available_height() / COUNT_ITEMS;
                                let mut draw_menu_item =
                                    |key_combo: &str, label: &str, background_color: Color32| {
                                        ui.horizontal(|ui| {
                                            ui.container(None, item_height, |ui| {
                                                ui.fill(None, None, background_color);
                                                egui::Frame {
                                                    inner_margin: INNER_MARGIN.into(),
                                                    ..Default::default()
                                                }
                                                .show(ui, |ui| {
                                                    ui.label(label);
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(key_combo)
                                                                    .color(*COLOR_TEXT_LIGHT),
                                                            )
                                                        },
                                                    );
                                                });
                                            });
                                        })
                                    };
                                draw_menu_item("a", tx::ADD_TO_PLAYLIST, *COLOR_ROW_A);
                                draw_menu_item("d", tx::DELETE_PLAYLIST_ITEM, *COLOR_ROW_B);
                                draw_menu_item("j", tx::JUMP_TO_SECTION, *COLOR_ROW_A);
                                draw_menu_item("m", tx::MOVE_TO_SECTION, *COLOR_ROW_B);
                                draw_menu_item("n", tx::NEW_PLAYLIST, *COLOR_ROW_A);
                                draw_menu_item("e", tx::EDIT_METADATA, *COLOR_ROW_B);
                                draw_menu_item("q", tx::QUIT, *COLOR_ROW_A);
                                draw_menu_item("ESC", tx::CANCEL, *COLOR_ROW_B);
                            }
                            PopupState::AddToPlaylist(add_to_playlist_state) => {
                                Popup::draw_vlist(ui, &add_to_playlist_state.vlist, |item| {
                                    item.name.to_string()
                                });
                            }
                            PopupState::DeletePlaylistItem(delete_playlist_item_state) => {
                                ui.label(format!(
                                    "Do you really want to remove {} ?",
                                    delete_playlist_item_state.filename
                                ));
                            }
                            PopupState::MoveToM3USection(move_to_section_state) => {
                                Popup::draw_vlist(ui, &move_to_section_state.vlist, |item| {
                                    item.0.to_string()
                                });
                            }
                            PopupState::JumpToM3USection(jump_to_section_state) => {
                                Popup::draw_vlist(ui, &jump_to_section_state.vlist, |item| {
                                    item.0.to_string()
                                });
                            }
                            PopupState::EditMetadata(edit_metadata_state) => {
                                fn add_metadata_item<'t>(
                                    ui: &mut Ui,
                                    edit_metadata_state: &EditMetadataState,
                                    key: &MetadataKey,
                                    background: Color32,
                                ) {
                                    ui.fill(None, None, background);
                                    let row_height = ui.row_height();
                                    egui::Frame {
                                        inner_margin: INNER_MARGIN.into(),
                                        ..Default::default()
                                    }
                                    .show(ui, |ui| {
                                        let available_width =
                                            ui.available_width() - 2. * INNER_MARGIN;
                                        let label_width = available_width * 0.33;
                                        let value_width = available_width * 0.66;
                                        let height = row_height * 2.;
                                        ui.horizontal(|ui| {
                                            let label = match key {
                                                MetadataKey::Artist => tx::ARTIST,
                                                MetadataKey::Title => tx::TITLE,
                                                MetadataKey::Bpm => tx::BPM,
                                                MetadataKey::Key => tx::KEY,
                                                MetadataKey::Comment => tx::COMMENT,
                                                MetadataKey::Mood => tx::MOOD,
                                            };
                                            ui.container(label_width, height, |ui| {
                                                ui.label(label);
                                            });

                                            ui.add(TextInputWidget::new(
                                                &edit_metadata_state.items[key],
                                                key,
                                                edit_metadata_state.focus == *key,
                                            ));
                                        });
                                    });
                                }

                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Artist,
                                    *COLOR_ROW_A,
                                );
                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Title,
                                    *COLOR_ROW_B,
                                );
                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Bpm,
                                    *COLOR_ROW_A,
                                );
                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Key,
                                    *COLOR_ROW_B,
                                );
                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Comment,
                                    *COLOR_ROW_A,
                                );
                                add_metadata_item(
                                    ui,
                                    edit_metadata_state,
                                    &MetadataKey::Mood,
                                    *COLOR_ROW_B,
                                );
                            }
                            PopupState::NewPlaylist(new_playlist_state) => {
                                //
                                let row_height = ui.row_height();
                                egui::Frame {
                                    inner_margin: INNER_MARGIN.into(),
                                    ..Default::default()
                                }
                                .show(ui, |ui| {
                                    let available_width = ui.available_width() - 2. * INNER_MARGIN;
                                    let label_width = available_width * 0.33;
                                    let value_width = available_width * 0.66;
                                    let height = row_height * 2.;
                                    ui.horizontal(|ui| {
                                        ui.container(label_width, height, |ui| {
                                            ui.label("Name");
                                        });
                                        ui.add(TextInputWidget::new(
                                            &new_playlist_state.path,
                                            "new_playlist",
                                            true,
                                        ));
                                    });
                                });
                            }
                        });
                    });
                });
            });
        ui.response()
    }
}

pub struct TextInputWidget<'a> {
    text_input: &'a TextInput,
    is_focused: bool,
    key: Id,
}

impl<'a> TextInputWidget<'a> {
    pub fn new(text_input: &'a TextInput, key: impl std::hash::Hash, is_focused: bool) -> Self {
        Self {
            text_input,
            is_focused,
            key: Id::new(key),
        }
    }
}

impl egui::Widget for TextInputWidget<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let row_height = ui.row_height();
        let available_width = ui.available_width() - 2. * INNER_MARGIN;
        let value_width = available_width * 0.66;
        let height = row_height * 2.;
        let rect = ui.available_rect();
        ScrollArea::vertical()
            .max_width(value_width)
            .max_height(height)
            .id_salt(self.key)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    let text = self.text_input.value.clone();
                    let text_clip_rect = rect;
                    let painter = ui.painter_at(text_clip_rect.expand(1.0)); // expand to avoid clipping cursor
                    let galley = ui.fonts(|fonts| {
                        fonts.layout_job(LayoutJob {
                            sections: vec![LayoutSection {
                                leading_space: 0.0,
                                byte_range: 0..text.len(),
                                format: TextFormat::simple(FontId::default(), *COLOR_TEXT),
                            }],
                            text,
                            wrap: Default::default(),
                            break_on_newline: false,
                            ..Default::default()
                        })
                    });

                    let mut galley_pos = Align2::LEFT_CENTER
                        .align_size_within_rect(galley.size(), rect)
                        .intersect(rect) // limit pos to the response rect area
                        .min;
                    let ccursor = CCursor::new(self.text_input.cursor);

                    let cursor_pos = galley.pos_from_cursor(ccursor).min.x;
                    let desired_inner_size = vec2(ui.available_width(), row_height * 2.);
                    let visible_range = 0.0..=desired_inner_size.x;

                    let offset_x = if galley.size().x > desired_inner_size.x {
                        let cursor_scroll_offset = value_width / 2.;
                        if !visible_range.contains(&(cursor_pos + cursor_scroll_offset)) {
                            let max_offset_x = galley.size().x - desired_inner_size.x;
                            if cursor_pos < *visible_range.start() {
                                cursor_pos
                            } else {
                                cursor_pos - desired_inner_size.x + cursor_scroll_offset
                            }
                            .min(max_offset_x)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };

                    galley_pos -= vec2(offset_x, 0.0);
                    let primary_cursor_rect =
                        cursor_rect(&galley, &ccursor, row_height).translate(galley_pos.to_vec2());

                    if self.is_focused {
                        text_selection::visuals::paint_text_cursor(
                            ui,
                            &painter,
                            primary_cursor_rect,
                            0.0,
                        );
                    }
                    painter.galley(galley_pos, galley, *COLOR_TEXT);
                    ui.scroll_to_rect(primary_cursor_rect, None);
                });
            });
        ui.response()
    }
}
