//! Small pieces the pages and controls are built from.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};
use sedge_theme::{Palette, icons::Icon, strong};

pub fn fade(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// An icon-only button. The tip names it; a disabled one says what to do first.
pub struct IconButton {
    icon: Icon,
    tip: String,
    off_tip: Option<&'static str>,
    active: bool,
    size: f32,
}

impl IconButton {
    pub fn new(icon: Icon, tip: impl Into<String>) -> IconButton {
        IconButton {
            icon,
            tip: tip.into(),
            off_tip: None,
            active: false,
            size: 34.0,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Greys the button out when `ready` is false.
    pub fn needs(mut self, ready: bool, what_first: &'static str) -> Self {
        if !ready {
            self.off_tip = Some(what_first);
        }
        self
    }

    pub fn show(self, ui: &mut Ui, p: &Palette) -> Response {
        let enabled = self.off_tip.is_none();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.size), sense);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &self.tip));
        if ui.is_rect_visible(rect) {
            if enabled && (response.hovered() || response.has_focus()) {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(9), fade(p.window_fg, 26));
            } else if self.active {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(9), fade(p.accent_bg, 70));
            }
            let color = if !enabled {
                fade(p.window_fg, 70)
            } else if self.active {
                p.accent
            } else {
                p.window_fg
            };
            self.icon.paint(ui, rect, (self.size * 0.58).round(), color);
        }
        match self.off_tip {
            Some(first) => response.on_hover_text(format!("{} — {first}", self.tip)),
            None => response.on_hover_text(self.tip),
        }
    }
}

/// The round play / pause button.
pub fn play_button(ui: &mut Ui, p: &Palette, paused: bool, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let tip = if paused { "Play (Space)" } else { "Pause (Space)" };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
    let fill = if response.hovered() {
        sedge_theme::mix(p.accent_bg, p.accent_fg, 0.12)
    } else {
        p.accent_bg
    };
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    if response.has_focus() {
        ui.painter()
            .circle_stroke(rect.center(), size / 2.0, Stroke::new(2.0, p.accent));
    }
    let icon = if paused {
        sedge_theme::icons::PLAY
    } else {
        sedge_theme::icons::PAUSE
    };
    icon.paint(ui, rect, size * 0.46, p.accent_fg);
    response.on_hover_text(tip)
}

/// A thin draggable track. Returns the new fraction while pressed.
pub fn track(
    ui: &mut Ui,
    p: &Palette,
    name: &str,
    fraction: f32,
    width: f32,
    thickness: f32,
) -> (Response, Option<f32>) {
    let (rect, response) = ui.allocate_exact_size(vec2(width.max(24.0), 20.0), Sense::click_and_drag());
    let value = response
        .interact_pointer_pos()
        .filter(|_| response.is_pointer_button_down_on() || response.clicked())
        .map(|at| ((at.x - rect.left() - 6.0) / (rect.width() - 12.0)).clamp(0.0, 1.0));
    let shown = value.unwrap_or(fraction).clamp(0.0, 1.0);
    response.widget_info(|| WidgetInfo::slider(true, f64::from(shown) * 100.0, name));
    let line = egui::Rect::from_center_size(rect.center(), vec2(rect.width() - 12.0, thickness));
    let round = CornerRadius::same((thickness / 2.0).round() as u8);
    let x = line.left() + line.width() * shown;
    let painter = ui.painter();
    painter.rect_filled(line, round, fade(p.window_fg, 40));
    painter.rect_filled(line.with_max_x(x), round, p.accent_bg);
    if response.hovered() || response.dragged() || response.has_focus() {
        painter.circle_filled(
            pos2(x, line.center().y),
            (thickness / 2.0 + 3.0).clamp(7.0, 10.0),
            p.accent,
        );
    }
    (response, value)
}

/// A full-width row with an icon, a title and an optional note on the right.
pub fn row(
    ui: &mut Ui,
    p: &Palette,
    icon: Option<Icon>,
    title: &str,
    note: &str,
    selected: bool,
) -> Response {
    let height = 36.0;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, title));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), fade(p.accent_bg, 60));
    } else if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), fade(p.window_fg, 20));
    }
    let mut left = rect.left() + 10.0;
    if let Some(icon) = icon {
        let spot = egui::Rect::from_min_size(pos2(left, rect.top()), vec2(20.0, height));
        icon.paint(ui, spot, 18.0, if selected { p.accent } else { p.window_fg });
        left += 30.0;
    }
    let note_width = if note.is_empty() {
        0.0
    } else {
        let used = ui.painter().text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            note,
            FontId::proportional(12.0),
            p.muted,
        );
        used.width() + 12.0
    };
    clipped_text(
        ui,
        pos2(left, rect.center().y),
        rect.right() - 10.0 - note_width - left,
        title,
        14.5,
        p.window_fg,
    );
    response
}

/// One line of text, cut with an ellipsis if it's wider than `width`. Left-centered at `at`.
pub fn clipped_text(ui: &Ui, at: egui::Pos2, width: f32, text: &str, size: f32, color: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos2(at.x, at.y - galley.size().y / 2.0), galley, color);
}

pub fn section(ui: &mut Ui, p: &Palette, text: &str) {
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(text)
            .family(strong())
            .size(13.0)
            .color(p.muted),
    );
    ui.add_space(2.0);
}

/// The accent-filled button for a page's main action.
pub fn primary(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let label = egui::RichText::new(text).family(strong()).color(p.accent_fg);
    ui.add(
        egui::Button::new(label)
            .fill(p.accent_bg)
            .corner_radius(18)
            .min_size(vec2(120.0, 36.0)),
    )
}

pub fn secondary(ui: &mut Ui, text: &str) -> Response {
    let label = egui::RichText::new(text).family(strong());
    ui.add(
        egui::Button::new(label)
            .corner_radius(18)
            .min_size(vec2(120.0, 36.0)),
    )
}

/// An on/off switch. `label` names it for screen readers.
pub fn switch(ui: &mut Ui, p: &Palette, on: bool, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, label));
    let how = ui.ctx().animate_bool_with_time(response.id, on, 0.12);
    let fill = if on { p.accent_bg } else { fade(p.window_fg, 55) };
    ui.painter().rect_filled(rect, CornerRadius::same(11), fill);
    if response.has_focus() || response.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(1.5, p.accent),
            egui::StrokeKind::Outside,
        );
    }
    let x = rect.left() + 11.0 + how * 18.0;
    let knob = if on { p.accent_fg } else { p.window_fg };
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, knob);
    response
}
