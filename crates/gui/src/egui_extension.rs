use eframe::{
    Frame,
    egui::{Color32, InnerResponse, Rect, Stroke, TextWrapMode, Ui, UiBuilder, Vec2, pos2, vec2},
};

pub trait LibreCDJUI {
    fn container<R>(
        &mut self,
        width: impl Into<Option<f32>>,
        height: impl Into<Option<f32>>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R>;

    fn add_horizontal_full_space<R>(
        &mut self,
        size: Vec2,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<()>;

    fn available_rect(&self) -> Rect;

    fn style_no_spacing(&mut self);

    fn window_size(&self) -> Vec2;
    fn window_width(&self) -> f32;
    fn window_height(&self) -> f32;
    fn row_height(&self) -> f32;

    fn fill(
        &mut self,
        max_width: impl Into<Option<f32>>,
        max_height: impl Into<Option<f32>>,
        color: impl Into<Color32>,
    );
}

impl LibreCDJUI for Ui {
    fn container<R>(
        &mut self,
        width: impl Into<Option<f32>>,
        height: impl Into<Option<f32>>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let width: Option<f32> = width.into();
        let height: Option<f32> = height.into();
        let size = vec2(
            width.unwrap_or(self.available_width()),
            height.unwrap_or(self.available_height()),
        );
        let (_id, rect) = self.allocate_space(size);
        self.allocate_new_ui(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_min_width(size.x);
            ui.set_min_height(size.y);
            ui.set_max_width(size.x);
            ui.set_max_height(size.y);
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            add_contents(ui)
        })
    }

    fn add_horizontal_full_space<R>(
        &mut self,
        size: Vec2,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<()> {
        self.horizontal(|ui| {
            ui.container(size.x, size.y, add_contents);
        })
    }

    /// Just a shorter alias for [`Ui::available_rect_before_wrap`]
    fn available_rect(&self) -> Rect {
        self.available_rect_before_wrap()
    }

    /// Set horizontal and vertical item spacing to 0.0
    fn style_no_spacing(&mut self) {
        self.style_mut().spacing.item_spacing = Vec2::new(0.0, 0.0);
    }

    fn window_size(&self) -> Vec2 {
        self.ctx().screen_rect().max.to_vec2()
    }
    fn window_width(&self) -> f32 {
        self.window_size().x
    }
    fn window_height(&self) -> f32 {
        self.window_size().y
    }

    fn row_height(&self) -> f32 {
        self.fonts(|fonts| fonts.row_height(&eframe::egui::FontId::default()))
    }

    fn fill(
        &mut self,
        width: impl Into<Option<f32>>,
        height: impl Into<Option<f32>>,
        color: impl Into<Color32>,
    ) {
        let width = width.into().unwrap_or(self.available_width());
        let height = height.into().unwrap_or(self.available_height());
        let rect = Rect {
            min: self.cursor().min,
            max: pos2(self.cursor().min.x + width, self.cursor().min.y + height),
        };
        self.painter().rect(
            rect,
            0,
            color,
            Stroke::NONE,
            eframe::egui::StrokeKind::Inside,
        );
    }
}
