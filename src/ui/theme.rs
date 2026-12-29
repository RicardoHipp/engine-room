//! Farben, Schriften und die Umsetzung in egui.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Stroke};

use crate::model::settings::{DEFAULT_FONT_SIZE, Preferences};

pub struct ColorProfile {
    pub id: &'static str,
    pub name: &'static str,
    /// tief, Fläche, Akzent, Leuchten, weich, blass
    pub colors: [u32; 6],
}

const fn profile(id: &'static str, name: &'static str, colors: [u32; 6]) -> ColorProfile {
    ColorProfile { id, name, colors }
}

pub const COLOR_PROFILES: [ColorProfile; 11] = [
    profile("glacier-blue", "Glacier Blue", [0x0A1F44, 0x0D3E7C, 0x1579E6, 0x5BAFF9, 0xB9DEFF, 0xEAF6FF]),
    profile("cherry-cola", "Cherry Cola", [0x2B010B, 0x540012, 0x8F001A, 0xD4193C, 0xFF6B7A, 0xFFE7EA]),
    profile("pistachio", "Pistachio", [0x1B3B1A, 0x2E5D2C, 0x5B8F43, 0x8FCF6A, 0xC7E9A5, 0xF3FBE6]),
    profile("lavender", "Lavender", [0x4B2E83, 0x6C44D9, 0x9671F6, 0xBCA6FF, 0xDDD0FF, 0xF5F2FF]),
    profile("tropical-aqua", "Tropical Aqua", [0x004D4D, 0x007E7A, 0x00B3A6, 0x34DCC7, 0xA6F4EA, 0xE8FFFB]),
    profile("ruby-red", "Ruby Red", [0x5B0A14, 0x8F0417, 0xE11D3A, 0xFF4757, 0xFFA3AE, 0xFFE8EB]),
    profile("desert-sand", "Desert Sand", [0x3E2A1F, 0x6B4426, 0xA0673A, 0xD9A870, 0xF4D9B6, 0xFFF6E8]),
    profile("electric-cyan", "Electric Cyan", [0x001F2E, 0x003E5C, 0x007EA7, 0x00C2FF, 0x7BEFFF, 0xE6FCFF]),
    profile("olive-luxe", "Olive Luxe", [0x2B3A0A, 0x4D6B17, 0x7A9F2A, 0xB4D658, 0xD9EC9A, 0xF5FAE6]),
    profile("peach-sorbet", "Peach Sorbet", [0x7A2E1E, 0xC24D33, 0xFF7A59, 0xFFA98A, 0xFFD6C2, 0xFFF4EF]),
    profile("graphite", "Graphit", [0x0D0E10, 0x17191C, 0x00E676, 0x5C7466, 0x96999F, 0xF2F2F0]),
];

/// Platz des gewählten Farbprofils; unbekannte Namen ergeben das erste.
pub fn profile_index(id: Option<&str>) -> usize {
    COLOR_PROFILES.iter().position(|profile| Some(profile.id) == id).unwrap_or(0)
}

/// (Name in den Einstellungen, Datei, fette Datei)
pub const FONTS: [(&str, &str, &str); 6] = [
    ("Segoe UI", "segoeui.ttf", "seguisb.ttf"),
    ("Arial", "arial.ttf", "arialbd.ttf"),
    ("Consolas", "consola.ttf", "consolab.ttf"),
    ("Bahnschrift", "bahnschrift.ttf", "bahnschrift.ttf"),
    ("Georgia", "georgia.ttf", "georgiab.ttf"),
    ("Trebuchet MS", "trebuc.ttf", "trebucbd.ttf"),
];

pub fn color(rgb: u32) -> Color32 {
    let [_, red, green, blue] = rgb.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

/// "#RRGGBB" lesen.
pub fn parse_color(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    u32::from_str_radix(digits, 16).ok().map(color)
}

pub fn color_text(value: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", value.r(), value.g(), value.b())
}

/// Mischt `amount` (0–1) von `over` in `base`.
pub fn mix(over: Color32, base: Color32, amount: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) * amount + f32::from(b) * (1.0 - amount)).round() as u8;
    Color32::from_rgb(channel(over.r(), base.r()), channel(over.g(), base.g()), channel(over.b(), base.b()))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub light: bool,
    pub glass: bool,
    pub background: Color32,
    /// Verlauf der Kacheln von links oben nach rechts unten.
    pub card_start: Color32,
    pub card_end: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Balken, Regler und Statustexte.
    pub accent: Color32,
    pub glow: Color32,
    /// Hintergrund von Eingabefeldern und Auswahllisten.
    pub field: Color32,
    /// Dunkle Schaltflächen, etwa bei Discord.
    pub tile: Color32,
    pub track: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub radius: u8,
    pub font: String,
    pub font_scale: f32,
}

impl Theme {
    pub fn from_preferences(preferences: &Preferences) -> Self {
        let [deep, surface, accent, glow, soft, pale] =
            COLOR_PROFILES[profile_index(preferences.theme.as_deref())].colors.map(color);
        let light = preferences.is_light();
        let glass = preferences.is_glass();
        let custom = |value: &Option<String>| value.as_deref().and_then(parse_color);
        let accent = custom(&preferences.custom_accent_color).unwrap_or(accent);
        let background = custom(&preferences.custom_background_color).unwrap_or(if light { pale } else { deep });
        let card = if light { mix(soft, pale, 0.34) } else { surface };
        let text = if light { deep } else { pale };
        Self {
            light,
            glass,
            background,
            card_start: if light {
                mix(Color32::WHITE, card, 0.35)
            } else {
                mix(glow, card, if glass { 0.04 } else { 0.12 })
            },
            card_end: if light { card } else { mix(background, card, if glass { 0.25 } else { 0.06 }) },
            border: if light { mix(glow, pale, 0.38) } else { mix(glow, surface, 0.48) },
            text,
            muted: if light { surface } else { soft },
            accent,
            glow,
            field: if light { mix(Color32::WHITE, pale, 0.6) } else { mix(background, card, 0.7) },
            tile: if light || glass { mix(accent, card, 0.10) } else { Color32::from_rgb(0x20, 0x22, 0x26) },
            track: if light { mix(glow, pale, 0.3) } else { mix(glow, card, 0.16) },
            warning: Color32::from_rgb(0xF2, 0xB1, 0x5C),
            error: if light { Color32::from_rgb(0xB4, 0x23, 0x18) } else { Color32::from_rgb(0xFF, 0x8A, 0x80) },
            radius: if glass { 18 } else { 14 },
            font: preferences.font_name().to_string(),
            font_scale: preferences.font_size() as f32 / DEFAULT_FONT_SIZE as f32,
        }
    }

    pub fn regular(&self, size: f32) -> FontId {
        FontId::proportional(size * self.font_scale)
    }

    pub fn bold(&self, size: f32) -> FontId {
        FontId::new(size * self.font_scale, bold_family())
    }

    /// Maß, das mit der Schrift wächst, aber nie unter `length` schrumpft.
    pub fn scaled(&self, length: f32) -> f32 {
        length * self.font_scale.max(1.0)
    }

    /// Höhe einer Textzeile in Schriftgröße `size`.
    pub fn line(&self, size: f32) -> f32 {
        const LINE_SPACING: f32 = 1.35;
        size * self.font_scale * LINE_SPACING
    }

    /// Höhe einer Zeile, in der eine Schaltfläche steht.
    pub fn button_height(&self) -> f32 {
        (self.line(12.5) + 14.0).max(30.0)
    }

    pub fn field_height(&self) -> f32 {
        (self.line(13.0) + 16.0).max(34.0)
    }

    pub fn icon(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("icons".into()))
    }

    pub fn border_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.border)
    }

    /// Überträgt Farben und Größen auf alle egui-Bedienelemente.
    pub fn apply(&self, context: &egui::Context) {
        context.set_fonts(font_definitions(&self.font));
        let text_styles = [
            (egui::TextStyle::Small, self.regular(11.0)),
            (egui::TextStyle::Body, self.regular(13.0)),
            (egui::TextStyle::Button, self.regular(12.5)),
            (egui::TextStyle::Heading, self.bold(20.0)),
            (egui::TextStyle::Monospace, FontId::monospace(12.0 * self.font_scale)),
        ];
        let mut style = egui::Style { text_styles: text_styles.into(), ..egui::Style::default() };
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size = egui::vec2(32.0, 30.0);
        style.spacing.combo_width = 80.0;
        style.spacing.icon_width = self.scaled(18.0);
        style.spacing.icon_width_inner = self.scaled(10.0);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.animation_time = 0.0;
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.4;

        let visuals = &mut style.visuals;
        *visuals = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
        visuals.override_text_color = None;
        visuals.panel_fill = self.background;
        visuals.window_fill = self.card_end;
        visuals.window_stroke = self.border_stroke();
        visuals.extreme_bg_color = self.field;
        visuals.text_edit_bg_color = Some(self.field);
        visuals.weak_text_color = Some(self.muted.gamma_multiply(0.75));
        visuals.hyperlink_color = self.glow;
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.55);
        visuals.selection.stroke = Stroke::new(1.0_f32, self.text);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.popup_shadow = egui::Shadow::NONE;
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.handle_shape = egui::style::HandleShape::Circle;
        visuals.slider_trailing_fill = true;
        let states = [
            (&mut visuals.widgets.noninteractive, self.card_end, self.border),
            (&mut visuals.widgets.inactive, self.field, self.border),
            (&mut visuals.widgets.hovered, mix(self.accent, self.field, 0.18), self.glow),
            (&mut visuals.widgets.active, mix(self.accent, self.field, 0.32), self.glow),
            (&mut visuals.widgets.open, mix(self.accent, self.field, 0.18), self.glow),
        ];
        for (widget, fill, border) in states {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0_f32, border);
            widget.fg_stroke = Stroke::new(1.0_f32, self.text);
            widget.corner_radius = CornerRadius::same(9);
            widget.expansion = 0.0;
        }
        context.set_theme(if self.light { egui::Theme::Light } else { egui::Theme::Dark });
        context.set_global_style(style);
    }
}

fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn font_definitions(name: &str) -> FontDefinitions {
    let folder = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let mut fonts = FontDefinitions::default();
    let mut add = |key: &str, file: &str, tweak: FontTweak| -> bool {
        let Ok(bytes) = std::fs::read(format!("{folder}{file}")) else {
            return false;
        };
        fonts.font_data.insert(key.into(), Arc::new(FontData::from_owned(bytes).tweak(tweak)));
        true
    };
    let (_, regular_file, bold_file) = FONTS.into_iter().find(|(font, ..)| *font == name).unwrap_or(FONTS[0]);
    let has_regular = add("regular", regular_file, FontTweak::default());
    let has_bold = add("bold", bold_file, FontTweak::default());
    let has_symbols = add("symbols", "seguisym.ttf", FontTweak::default());
    // Windows 11, ersatzweise Windows 10.
    let has_icons =
        add("icons", "SegoeIcons.ttf", FontTweak::default()) || add("icons", "segmdl2.ttf", FontTweak::default());

    // Hinter den Windows-Schriften bleiben die mitgelieferten als Ersatz.
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |own: &[(bool, &str)]| -> Vec<String> {
        own.iter().filter(|(available, _)| *available).map(|(_, key)| key.to_string()).chain(fallback.clone()).collect()
    };
    fonts.families.insert(FontFamily::Proportional, family(&[(has_regular, "regular"), (has_symbols, "symbols")]));
    fonts
        .families
        .insert(bold_family(), family(&[(has_bold, "bold"), (has_regular, "regular"), (has_symbols, "symbols")]));
    fonts.families.insert(FontFamily::Name("icons".into()), family(&[(has_icons, "icons"), (has_symbols, "symbols")]));
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip() {
        assert_eq!(parse_color("#0a1f44"), Some(color(0x0A1F44)));
        assert_eq!(color_text(color(0x0A1F44)), "#0a1f44");
        assert_eq!(parse_color("rot"), None);
        assert_eq!(mix(Color32::WHITE, Color32::BLACK, 0.5), Color32::from_rgb(128, 128, 128));
    }

    #[test]
    fn unknown_theme_falls_back_to_the_first() {
        assert_eq!(profile_index(Some("charcoal")), 0);
        assert_eq!(profile_index(Some("graphite")), 10);
    }
}
