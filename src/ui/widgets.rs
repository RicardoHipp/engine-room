//! Wiederkehrende Bausteine der Oberfläche.

use egui::epaint::{Mesh, PathShape, PathStroke, Vertex, WHITE_UV};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, pos2, vec2,
};

use super::theme::{Theme, mix};

/// Zeichen aus der Windows-Symbolschrift.
pub mod icon {
    pub const MENU: &str = "\u{E700}";
    pub const SECTIONS: &str = "\u{E90C}";
    pub const MINIMIZE: &str = "\u{E921}";
    pub const RESIZE: &str = "\u{E740}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const SEARCH: &str = "\u{E721}";
    pub const PLAY: &str = "\u{F5B0}";
    pub const PAUSE: &str = "\u{F8AE}";
    pub const PREVIOUS: &str = "\u{F8AC}";
    pub const NEXT: &str = "\u{F8AD}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const ADD: &str = "\u{E710}";
    pub const MICROPHONE: &str = "\u{E720}";
    pub const HEADPHONES: &str = "\u{E7F6}";
    pub const CAMERA: &str = "\u{E714}";
    pub const SCREEN: &str = "\u{E7F4}";
    pub const SPEAKER: &str = "\u{E767}";
    pub const MUTED: &str = "\u{E74F}";
    pub const MICROPHONE_OFF: &str = "\u{F781}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const DOWN: &str = "\u{E70D}";
    pub const UP: &str = "\u{E70E}";
    pub const GLOBE: &str = "\u{E774}";
    pub const GAME: &str = "\u{E7FC}";
    pub const TASK_MANAGER: &str = "\u{E9D9}";
    pub const STYLE: &str = "\u{E790}";
    pub const GRID: &str = "\u{E80A}";
    pub const LIGHTNING: &str = "\u{E945}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const LINK: &str = "\u{E71B}";
    pub const UPDATE: &str = "\u{E895}";
    pub const APPS: &str = "\u{E71D}";
    pub const SEND: &str = "\u{E74A}";
    pub const SPARKLE: &str = "✦";
}

/// Läuft `content` in einem fest vorgegebenen Bereich.
pub fn inside<T>(ui: &mut Ui, area: Rect, layout: Layout, content: impl FnOnce(&mut Ui) -> T) -> T {
    ui.scope_builder(UiBuilder::new().max_rect(area).layout(layout), content).inner
}

/// Beschriftung mit Laufweite, wie die Überschriften der Kacheln.
pub fn spaced_text(text: &str, font: FontId, color: Color32, spacing: f32) -> LayoutJob {
    let format = TextFormat { font_id: font, color, extra_letter_spacing: spacing, ..TextFormat::default() };
    let mut job = LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_rows = 1;
    job
}

/// Kleine Überschrift über einem Titel ("ANPASSUNG").
pub fn eyebrow(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(spaced_text(&text.to_uppercase(), theme.bold(10.5), theme.muted, 1.4));
}

pub fn title(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(egui::RichText::new(text).font(theme.bold(21.0)).color(theme.text));
}

pub fn text(ui: &mut Ui, theme: &Theme, size: f32, content: &str) -> Response {
    ui.label(egui::RichText::new(content).font(theme.regular(size)).color(theme.text))
}

pub fn strong(ui: &mut Ui, theme: &Theme, size: f32, content: &str) -> Response {
    ui.label(egui::RichText::new(content).font(theme.bold(size)).color(theme.text))
}

pub fn muted(ui: &mut Ui, theme: &Theme, size: f32, content: &str) -> Response {
    ui.label(egui::RichText::new(content).font(theme.regular(size)).color(theme.muted))
}

/// Eine Zeile, die am Ende mit "…" gekürzt wird; der ganze Text als Tooltip.
pub fn one_line(ui: &mut Ui, font: FontId, color: Color32, content: &str) -> Response {
    let label = egui::Label::new(egui::RichText::new(content).font(font).color(color)).truncate();
    ui.add(label)
}

/// Meldung: `Err` in Rot.
pub fn message(ui: &mut Ui, theme: &Theme, message: &Result<String, String>) {
    let (content, color) = match message {
        Ok(content) => (content, theme.muted),
        Err(content) => (content, theme.error),
    };
    ui.label(egui::RichText::new(content).font(theme.regular(12.0)).color(color));
}

/// Abgerundete Fläche mit Farbverlauf von links oben nach rechts unten.
pub fn gradient_panel(painter: &egui::Painter, area: Rect, radius: f32, start: Color32, end: Color32, border: Stroke) {
    const STEPS: usize = 6;
    let radius = radius.min(area.width() / 2.0).min(area.height() / 2.0);
    let color_at = |point: Pos2| {
        let x = (point.x - area.left()) / area.width().max(1.0);
        let y = (point.y - area.top()) / area.height().max(1.0);
        mix(end, start, ((x + y) / 2.0).clamp(0.0, 1.0))
    };
    let corners = [
        (pos2(area.right() - radius, area.top() + radius), -90.0f32),
        (pos2(area.right() - radius, area.bottom() - radius), 0.0),
        (pos2(area.left() + radius, area.bottom() - radius), 90.0),
        (pos2(area.left() + radius, area.top() + radius), 180.0),
    ];
    let mut outline = Vec::with_capacity(4 * (STEPS + 1));
    for (center, from) in corners {
        for step in 0..=STEPS {
            let angle = (from + 90.0 * step as f32 / STEPS as f32).to_radians();
            outline.push(center + radius * vec2(angle.cos(), angle.sin()));
        }
    }
    let mut mesh = Mesh::default();
    let vertex = |pos: Pos2| Vertex { pos, uv: WHITE_UV, color: color_at(pos) };
    mesh.vertices.push(vertex(area.center()));
    mesh.vertices.extend(outline.iter().map(|&pos| vertex(pos)));
    let count = outline.len() as u32;
    for index in 0..count {
        mesh.add_triangle(0, 1 + index, 1 + (index + 1) % count);
    }
    painter.add(Shape::mesh(mesh));
    if border.width > 0.0 {
        painter.add(Shape::Path(PathShape::closed_line(outline, PathStroke::from(border))));
    }
}

pub fn card_panel(ui: &Ui, theme: &Theme, area: Rect) {
    gradient_panel(
        ui.painter(),
        area.shrink(0.5),
        f32::from(theme.radius),
        theme.card_start,
        theme.card_end,
        theme.border_stroke(),
    );
}

/// Einzelne Zeile, die mittig steht und bei Bedarf kleiner wird, bis sie in
/// `width` passt.
pub fn fitted_text(ui: &Ui, center: Pos2, text: &str, font: FontId, color: Color32, width: f32) {
    let layout = |font| ui.painter().layout_no_wrap(text.to_string(), font, color);
    let mut galley = layout(font.clone());
    if galley.size().x > width {
        galley = layout(FontId { size: font.size * width / galley.size().x, ..font });
    }
    ui.painter().galley(center - galley.size() / 2.0, galley, color);
}

/// Fortschrittsbalken; `fraction` von 0 bis 1.
pub fn meter(ui: &mut Ui, theme: &Theme, fraction: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    paint_meter(ui.painter(), theme, area, fraction);
}

pub fn paint_meter(painter: &egui::Painter, theme: &Theme, area: Rect, fraction: f32) {
    let radius = CornerRadius::same(3);
    painter.rect_filled(area, radius, theme.track);
    let filled = Rect::from_min_size(area.min, vec2(area.width() * fraction.clamp(0.0, 1.0), area.height()));
    if filled.width() >= 1.0 {
        painter.rect_filled(filled, radius, theme.accent);
    }
}

/// Schieberegler über die ganze Breite. Liefert die Antwort samt `changed()`.
pub fn slider(
    ui: &mut Ui,
    theme: &Theme,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    enabled: bool,
) -> Response {
    let (low, high) = (*range.start(), *range.end());
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (area, mut response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), sense);
    let rail = Rect::from_center_size(area.center(), vec2(area.width() - 14.0, 6.0));
    if enabled && let Some(pointer) = response.interact_pointer_pos() {
        let fraction = ((pointer.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
        let next = (low + fraction * (high - low)).round();
        if next != *value {
            *value = next;
            response.mark_changed();
        }
    }
    let fraction = ((*value - low) / (high - low)).clamp(0.0, 1.0);
    let knob = pos2(rail.left() + fraction * rail.width(), rail.center().y);
    let strength = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(rail, 3, theme.track.gamma_multiply(strength));
    painter.rect_filled(
        Rect::from_min_max(rail.min, pos2(knob.x, rail.bottom())),
        3,
        theme.accent.gamma_multiply(strength),
    );
    let size = if response.hovered() || response.dragged() { 8.0 } else { 7.0 };
    painter.circle_filled(knob, size, if enabled { theme.accent } else { mix(theme.muted, theme.card_end, 0.4) });
    if enabled {
        painter.circle_filled(knob, 2.5, theme.text);
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

/// Schaltfläche mit Rand. `size.x == 0` richtet die Breite nach dem Text.
pub fn button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let text = egui::RichText::new(label).font(theme.regular(12.5)).color(theme.text);
    ui.add(egui::Button::new(text).corner_radius(9)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Hervorgehobene Schaltfläche in der Akzentfarbe.
pub fn primary_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let text = egui::RichText::new(label).font(theme.bold(13.5)).color(readable_on(theme.accent));
    let button = egui::Button::new(text).corner_radius(10).fill(theme.accent).min_size(vec2(0.0, 36.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Text als Schaltfläche ohne Rand, etwa "Leeren".
pub fn link_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let text = egui::RichText::new(label).font(theme.regular(11.5)).color(theme.text);
    ui.scope(|ui| {
        // Sonst wäre die Fläche höher als eine Kopfzeile.
        ui.spacing_mut().interact_size.y = 18.0;
        ui.spacing_mut().button_padding.y = 1.0;
        ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

/// Schwarz oder Weiß, je nachdem, was auf `background` lesbar ist.
pub fn readable_on(background: Color32) -> Color32 {
    let luminance =
        0.299 * f32::from(background.r()) + 0.587 * f32::from(background.g()) + 0.114 * f32::from(background.b());
    if luminance > 150.0 { Color32::from_rgb(0x10, 0x14, 0x18) } else { Color32::WHITE }
}

#[derive(Clone, Copy, PartialEq)]
pub enum IconShape {
    Square,
    Circle,
    Plain,
}

/// Schaltfläche mit einem Symbol.
pub fn icon_button(ui: &mut Ui, theme: &Theme, symbol: &str, size: f32, shape: IconShape, hint: &str) -> Response {
    let (area, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_icon_button(ui, theme, area, &response, symbol, shape);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if hint.is_empty() { response } else { response.on_hover_text(hint) }
}

fn paint_icon_button(ui: &Ui, theme: &Theme, area: Rect, response: &Response, symbol: &str, shape: IconShape) {
    let radius = match shape {
        IconShape::Square => 10.0,
        IconShape::Circle => area.width() / 2.0,
        IconShape::Plain => 8.0,
    };
    let hovered = response.hovered() || response.has_focus();
    let fill = if hovered { mix(theme.accent, theme.card_end, 0.35) } else { mix(theme.accent, theme.card_end, 0.10) };
    if shape != IconShape::Plain || hovered {
        ui.painter().rect_filled(area, CornerRadius::same(radius as u8), fill);
    }
    if shape != IconShape::Plain {
        let stroke = Stroke::new(1.0_f32, if hovered { theme.glow } else { theme.border });
        ui.painter().rect_stroke(area, CornerRadius::same(radius as u8), stroke, StrokeKind::Inside);
    }
    ui.painter().text(area.center(), Align2::CENTER_CENTER, symbol, theme.icon(area.width() * 0.42), theme.text);
}

/// Taste zum Umschalten des Vollbilds mit vier Ecken: nach außen gerückt für
/// "ins Vollbild", nach innen für "zurück zum Fenster". Die Symbolschrift von
/// Windows hat dafür kein Zeichen.
pub fn fullscreen_button(ui: &mut Ui, theme: &Theme, fullscreen: bool, hint: &str) -> Response {
    const OUTER: f32 = 6.5;
    const INNER: f32 = 2.5;
    let button = icon_button(ui, theme, "", 34.0, IconShape::Square, hint);
    let (corner, end) = if fullscreen { (INNER, OUTER) } else { (OUTER, INNER) };
    let center = button.rect.center().round();
    let stroke = Stroke::new(1.4_f32, theme.text);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let point = |along_x: f32, along_y: f32| center + vec2(x * along_x, y * along_y);
        ui.painter().line(vec![point(end, corner), point(corner, corner), point(corner, end)], stroke);
    }
    button
}

/// Ein-/Ausschalter.
pub fn switch(ui: &mut Ui, theme: &Theme, on: bool) -> Response {
    let (area, response) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    paint_switch(ui.painter(), theme, area, on);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn paint_switch(painter: &egui::Painter, theme: &Theme, area: Rect, on: bool) {
    let fill = if on { theme.accent } else { theme.track };
    painter.rect(area, 12, fill, theme.border_stroke(), StrokeKind::Inside);
    let x = if on { area.right() - 12.0 } else { area.left() + 12.0 };
    painter.circle_filled(pos2(x, area.center().y), 8.0, if on { readable_on(fill) } else { theme.muted });
}

/// Auswahlliste über die verfügbare Breite; liefert den neu gewählten Eintrag.
pub fn select(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    current: Option<usize>,
    placeholder: &str,
    options: &[String],
) -> Option<usize> {
    let mut chosen = None;
    let label = current.and_then(|index| options.get(index)).map_or(placeholder, String::as_str);
    let label = egui::RichText::new(label).font(theme.regular(12.5)).color(theme.text);
    egui::ComboBox::from_id_salt(id).width(ui.available_width()).truncate().selected_text(label).show_ui(ui, |ui| {
        ui.set_max_width(ui.available_width().max(200.0));
        for (index, option) in options.iter().enumerate() {
            if ui.selectable_label(Some(index) == current, option).clicked() && Some(index) != current {
                chosen = Some(index);
            }
        }
    });
    chosen
}

/// Eingabefeld mit Rand über die verfügbare Breite.
pub fn text_field<'a>(theme: &Theme, value: &'a mut String, hint: &str, limit: usize) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(value)
        .hint_text(hint.to_string())
        .char_limit(limit)
        .font(theme.regular(13.0))
        .text_color(theme.text)
        .margin(egui::Margin::symmetric(11, 8))
        .desired_width(f32::INFINITY)
}

pub fn text_area<'a>(
    theme: &Theme,
    value: &'a mut String,
    hint: &str,
    limit: usize,
    rows: usize,
) -> egui::TextEdit<'a> {
    egui::TextEdit::multiline(value)
        .hint_text(hint.to_string())
        .char_limit(limit)
        .desired_rows(rows)
        .font(theme.regular(13.0))
        .text_color(theme.text)
        .margin(egui::Margin::symmetric(11, 8))
        .desired_width(f32::INFINITY)
}

/// Eine Zeile mit links- und rechtsbündigem Inhalt. Rechts wird zuerst
/// gezeichnet, links bekommt den Rest.
pub fn split_row(ui: &mut Ui, height: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    // Bei großer Schrift dürfen sich die Zeilen nicht überlappen.
    let height = height.max(ui.text_style_height(&egui::TextStyle::Small));
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let used = ui.scope_builder(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)), |ui| {
        right(ui);
        ui.min_rect().left()
    });
    let rest = Rect::from_min_max(area.min, pos2((used.inner - 8.0).max(area.left()), area.bottom()));
    inside(ui, rest, Layout::left_to_right(Align::Center), left);
}

/// Kopfzeile einer Kachel.
pub fn card_heading<T>(ui: &mut Ui, theme: &Theme, title: &str, right: impl FnOnce(&mut Ui) -> T) {
    split_row(
        ui,
        24.0,
        |ui| {
            let job = spaced_text(&title.to_uppercase(), theme.regular(12.0), theme.text, 1.3);
            ui.add(egui::Label::new(job).truncate());
        },
        |ui| {
            right(ui);
        },
    );
}

/// Statuswort rechts in der Kopfzeile.
pub fn status(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    let color = if theme.light { theme.accent } else { mix(theme.glow, theme.accent, 0.55) };
    one_line(ui, theme.regular(11.5), color, text)
}

/// Macht aus einem schon gezeichneten Text eine Verknüpfung.
pub fn is_link_clicked(text: Response) -> bool {
    text.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Text in der Mitte einer noch leeren Kachel.
pub fn empty_state(ui: &mut Ui, theme: &Theme, text: &str) {
    let height = (ui.available_height() - 8.0).max(30.0);
    let galley = ui.painter().layout(text.to_string(), theme.regular(12.0), theme.muted, ui.available_width() - 8.0);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let position = area.center() - vec2(0.0, galley.size().y / 2.0);
    for row in &galley.rows {
        let line = pos2(position.x - row.rect().width() / 2.0, position.y + row.rect().top());
        ui.painter().text(line, Align2::LEFT_TOP, row.text(), theme.regular(12.0), theme.muted);
    }
}

pub fn separator(ui: &mut Ui, theme: &Theme) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(area.x_range(), area.center().y, Stroke::new(1.0_f32, theme.border.gamma_multiply(0.6)));
}

/// Kontrollkästchen mit Beschriftung; liefert den neuen Zustand.
pub fn checkbox(ui: &mut Ui, theme: &Theme, checked: bool, label: &str) -> Option<bool> {
    let mut value = checked;
    let text = egui::RichText::new(label).font(theme.regular(13.0)).color(theme.text);
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.corner_radius = CornerRadius::same(5);
        }
        ui.checkbox(&mut value, text).changed().then_some(value)
    })
    .inner
}

/// Bild mit runden Ecken, das seine Fläche füllt (Überstand wird beschnitten).
pub fn cover_image(ui: &Ui, texture: &egui::TextureHandle, area: Rect, radius: u8) {
    let size = texture.size_vec2();
    let scale = (area.width() / size.x).max(area.height() / size.y);
    let visible = area.size() / (size * scale);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), visible);
    egui::Image::new(texture).uv(uv).corner_radius(radius).paint_at(ui, area);
}
