//! Whallie Windows 11 native visual theme — matching Windows 11 Notepad, File Explorer,
//! Settings, and Media Player with authentic WinUI 3 elevation borders, surfaces,
//! corner radii, and **Poppins** typography applied uniformly across the entire app.

use crate::config::AppSettings;
use crate::models::{AccentChoice, ThemeMode};
use crate::win_integration::system_prefers_dark;
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, Visuals};
use std::sync::Arc;

pub const FONT_LIGHT: &str = "PoppinsLight";
pub const FONT_MEDIUM: &str = "PoppinsMedium";
pub const FONT_SEMIBOLD: &str = "PoppinsSemiBold";
pub const FONT_BOLD: &str = "PoppinsBold";
pub const FONT_EXTRABOLD: &str = "PoppinsExtraBold";

/// Unified comfortable Windows 11 control height so EVERY button, input, combo box,
/// and icon button sits on the exact same vertical midline with generous touch/click targets.
pub const CONTROL_H: f32 = 38.0;

#[allow(dead_code)]
pub fn poppins_light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_LIGHT.into()))
}
pub fn poppins(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn poppins_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_MEDIUM.into()))
}
pub fn poppins_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_SEMIBOLD.into()))
}
#[allow(dead_code)]
pub fn poppins_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD.into()))
}
#[allow(dead_code)]
pub fn poppins_extrabold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_EXTRABOLD.into()))
}

/// Installs embedded Poppins TTF fonts uniformly across every egui font family.
pub fn install_poppins_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let reg = include_bytes!("../assets/fonts/Poppins-Regular.ttf");
    let light = include_bytes!("../assets/fonts/Poppins-Light.ttf");
    let med = include_bytes!("../assets/fonts/Poppins-Medium.ttf");
    let semi = include_bytes!("../assets/fonts/Poppins-SemiBold.ttf");
    let bold = include_bytes!("../assets/fonts/Poppins-Bold.ttf");
    let xbold = include_bytes!("../assets/fonts/Poppins-ExtraBold.ttf");

    fonts.font_data.insert("poppins_regular".into(), Arc::new(FontData::from_static(reg)));
    fonts.font_data.insert("poppins_light".into(), Arc::new(FontData::from_static(light)));
    fonts.font_data.insert("poppins_medium".into(), Arc::new(FontData::from_static(med)));
    fonts.font_data.insert("poppins_semibold".into(), Arc::new(FontData::from_static(semi)));
    fonts.font_data.insert("poppins_bold".into(), Arc::new(FontData::from_static(bold)));
    fonts.font_data.insert("poppins_extrabold".into(), Arc::new(FontData::from_static(xbold)));

    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "poppins_regular".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "poppins_regular".into());
    fonts.families.insert(FontFamily::Name(FONT_LIGHT.into()), vec!["poppins_light".into(), "poppins_regular".into()]);
    fonts.families.insert(FontFamily::Name(FONT_MEDIUM.into()), vec!["poppins_medium".into(), "poppins_regular".into()]);
    fonts.families.insert(FontFamily::Name(FONT_SEMIBOLD.into()), vec!["poppins_semibold".into(), "poppins_regular".into()]);
    fonts.families.insert(FontFamily::Name(FONT_BOLD.into()), vec!["poppins_bold".into(), "poppins_regular".into()]);
    fonts.families.insert(FontFamily::Name(FONT_EXTRABOLD.into()), vec!["poppins_extrabold".into(), "poppins_bold".into()]);

    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy)]
pub struct WhallieTheme {
    pub is_dark: bool,
    pub bg_deep: Color32,           // Window chrome / sidebar / menu bar (#202020 / #F3F3F3)
    pub bg_canvas: Color32,         // Main content canvas (#1C1C1C / #F9F9F9)
    pub glass_fill: Color32,        // Card surface (#2B2B2B / #FFFFFF)
    pub glass_fill_strong: Color32, // Bottom bar / popups (#272727 / #F3F3F3)
    pub glass_fill_hover: Color32,  // Hover fill
    pub glass_border: Color32,      // Crisp 1px card border
    pub control_fill: Color32,      // WinUI 3 default button fill
    pub control_hover: Color32,     // WinUI 3 hover button fill
    pub control_pressed: Color32,   // WinUI 3 pressed button fill
    pub control_border: Color32,    // WinUI 3 outer button stroke
    pub control_bevel: Color32,     // WinUI 3 bottom elevation edge stroke
    pub divider: Color32,           // Subtle hairline divider
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub danger: Color32,
    pub chip_fill: Color32,
    pub chip_active: Color32,
    pub track_bg: Color32,
    pub shadow_soft: Color32,
    pub tile_bg: Color32,
}

impl WhallieTheme {
    pub fn from_settings(settings: &AppSettings, _artwork_rgb: Option<[u8; 3]>) -> Self {
        let is_dark = match settings.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_prefers_dark(),
        };

        let (accent, accent_hover, accent_pressed) = match settings.accent {
            AccentChoice::WhallieBlue => {
                if is_dark {
                    (
                        Color32::from_rgb(96, 205, 255),
                        Color32::from_rgb(112, 212, 255),
                        Color32::from_rgb(76, 186, 236),
                    )
                } else {
                    (
                        Color32::from_rgb(0, 95, 184),
                        Color32::from_rgb(20, 108, 194),
                        Color32::from_rgb(0, 76, 152),
                    )
                }
            }
            other => {
                let [r, g, b] = other.rgb();
                (
                    Color32::from_rgb(r, g, b),
                    Color32::from_rgb(r.saturating_add(16), g.saturating_add(16), b.saturating_add(16)),
                    Color32::from_rgb(r.saturating_sub(18), g.saturating_sub(18), b.saturating_sub(18)),
                )
            }
        };
        let (ar, ag, ab) = (accent.r(), accent.g(), accent.b());

        if is_dark {
            // Exact Windows 11 Dark Mode (Notepad / File Explorer / Settings)
            Self {
                is_dark: true,
                bg_deep: Color32::from_rgb(32, 32, 32),           // #202020
                bg_canvas: Color32::from_rgb(28, 28, 28),         // #1C1C1C
                glass_fill: Color32::from_rgb(43, 43, 43),        // #2B2B2B
                glass_fill_strong: Color32::from_rgb(39, 39, 39), // #272727
                glass_fill_hover: Color32::from_rgb(53, 53, 53),  // #353535
                glass_border: Color32::from_rgb(56, 56, 56),      // #383838
                control_fill: Color32::from_rgb(45, 45, 45),      // #2D2D2D
                control_hover: Color32::from_rgb(56, 56, 56),     // #383838
                control_pressed: Color32::from_rgb(39, 39, 39),   // #272727
                control_border: Color32::from_rgb(64, 64, 64),    // #404040
                control_bevel: Color32::from_rgb(76, 76, 76),     // #4C4C4C (top subtle rim)
                divider: Color32::from_rgb(52, 52, 52),           // #343434
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(207, 207, 207),
                text_muted: Color32::from_rgb(154, 154, 154),
                accent,
                accent_hover,
                accent_pressed,
                accent_soft: Color32::from_rgba_unmultiplied(ar, ag, ab, 36),
                accent_text: Color32::from_rgb(12, 12, 12),
                danger: Color32::from_rgb(255, 107, 107),
                chip_fill: Color32::from_rgb(48, 48, 48),
                chip_active: Color32::from_rgba_unmultiplied(ar, ag, ab, 40),
                track_bg: Color32::from_rgb(84, 84, 84),
                shadow_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
                tile_bg: Color32::from_rgb(54, 54, 54),
            }
        } else {
            // Exact Windows 11 Light Mode (Notepad / File Explorer / Settings)
            Self {
                is_dark: false,
                bg_deep: Color32::from_rgb(243, 243, 243),           // #F3F3F3
                bg_canvas: Color32::from_rgb(249, 249, 249),         // #F9F9F9
                glass_fill: Color32::from_rgb(255, 255, 255),        // #FFFFFF
                glass_fill_strong: Color32::from_rgb(243, 243, 243), // #F3F3F3
                glass_fill_hover: Color32::from_rgb(233, 233, 233),  // #E9E9E9
                glass_border: Color32::from_rgb(229, 229, 229),      // #E5E5E5
                control_fill: Color32::from_rgb(254, 254, 254),      // #FEFEFE
                control_hover: Color32::from_rgb(246, 246, 246),     // #F6F6F6
                control_pressed: Color32::from_rgb(238, 238, 238),   // #EEEEEE
                control_border: Color32::from_rgb(224, 224, 224),    // #E0E0E0
                control_bevel: Color32::from_rgb(204, 204, 204),     // #CCCCCC (bottom elevation bevel)
                divider: Color32::from_rgb(226, 226, 226),           // #E2E2E2
                text_primary: Color32::from_rgb(26, 26, 26),
                text_secondary: Color32::from_rgb(82, 82, 82),
                text_muted: Color32::from_rgb(116, 116, 116),
                accent,
                accent_hover,
                accent_pressed,
                accent_soft: Color32::from_rgba_unmultiplied(ar, ag, ab, 24),
                accent_text: Color32::WHITE,
                danger: Color32::from_rgb(196, 43, 28),
                chip_fill: Color32::from_rgb(240, 240, 240),
                chip_active: Color32::from_rgba_unmultiplied(ar, ag, ab, 28),
                track_bg: Color32::from_rgb(198, 198, 198),
                shadow_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 24),
                tile_bg: Color32::from_rgb(234, 236, 240),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark { Visuals::dark() } else { Visuals::light() };
        visuals.panel_fill = self.bg_deep;
        visuals.window_fill = self.glass_fill;
        visuals.extreme_bg_color = self.glass_fill;
        visuals.faint_bg_color = self.chip_fill;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.window_stroke = Stroke::new(1.0_f32, self.control_border);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 20,
            spread: 0,
            color: self.shadow_soft,
        };
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: 14,
            spread: 0,
            color: self.shadow_soft,
        };

        visuals.widgets.noninteractive.bg_fill = self.glass_fill;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.glass_border);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = self.control_fill;
        visuals.widgets.inactive.weak_bg_fill = self.control_fill;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.control_border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = self.control_hover;
        visuals.widgets.hovered.weak_bg_fill = self.control_hover;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.control_bevel);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = self.control_pressed;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);

        let mut style = (*ctx.style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, CONTROL_H);
        style.spacing.combo_height = 240.0;
        style.spacing.slider_width = 160.0;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;

        style.text_styles.insert(egui::TextStyle::Heading, poppins_semibold(20.0));
        style.text_styles.insert(egui::TextStyle::Body, poppins(13.0));
        style.text_styles.insert(egui::TextStyle::Button, poppins_medium(12.5));
        style.text_styles.insert(egui::TextStyle::Small, poppins(11.0));
        style.text_styles.insert(egui::TextStyle::Monospace, poppins(12.0));
        ctx.set_style(style);
    }
}
