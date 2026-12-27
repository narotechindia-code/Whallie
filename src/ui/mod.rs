pub mod ambience;
pub mod aurora_shader;
pub mod chrome;
pub mod dialogs;
pub mod home;
pub mod music;
pub mod playlists;
pub mod settings;
pub mod video;

use crate::icons::{draw_icon, Icon};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Painter, Rect, Response, Sense, Stroke, Ui,
};

/// Authentic Windows 11 Settings/Explorer card with subtle 1px border & 6px corners.
pub fn paint_glass_card(p: &Painter, rect: Rect, radius: f32, theme: &WhallieTheme, hovered: bool) {
    let r = (radius.min(8.0)).max(4.0) as u8;
    let fill = if hovered { theme.glass_fill_hover } else { theme.glass_fill };
    p.rect_filled(rect, CornerRadius::same(r), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(r),
        Stroke::new(1.0_f32, theme.glass_border),
        egui::StrokeKind::Inside,
    );
}

pub fn glass_frame(theme: &WhallieTheme, radius: f32, pad: f32, _strong: bool) -> egui::Frame {
    let r = (radius.min(8.0)).max(4.0) as u8;
    egui::Frame::NONE
        .fill(theme.glass_fill)
        .stroke(Stroke::new(1.0_f32, theme.control_border))
        .corner_radius(CornerRadius::same(r))
        .inner_margin(egui::Margin::same(pad as i8))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 20,
            spread: 0,
            color: theme.shadow_soft,
        })
}

/// Paints a WinUI 3 elevated push-button background (outer hairline + subtle bevel edge).
fn paint_win11_button_chrome(
    p: &Painter,
    rect: Rect,
    theme: &WhallieTheme,
    hovered: bool,
    down: bool,
    active: bool,
    accent_solid: bool,
) {
    let cr = CornerRadius::same(4);
    let (bg, border, bevel) = if accent_solid {
        (
            if down { theme.accent_pressed } else if hovered { theme.accent_hover } else { theme.accent },
            if down { theme.accent_pressed } else { theme.accent },
            Color32::from_rgba_unmultiplied(0, 0, 0, if theme.is_dark { 36 } else { 52 }),
        )
    } else if active {
        (theme.chip_active, theme.accent, theme.accent)
    } else if down {
        (theme.control_pressed, theme.control_border, theme.control_border)
    } else if hovered {
        (theme.control_hover, theme.control_border, theme.control_bevel)
    } else {
        (theme.control_fill, theme.control_border, theme.control_bevel)
    };

    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    // Subtle elevation bevel hairline (bottom on light mode, top on dark mode — exact WinUI 3!)
    let bevel_y = if theme.is_dark && !accent_solid {
        rect.top() + 1.0
    } else {
        rect.bottom() - 1.0
    };
    p.line_segment(
        [pos2(rect.left() + 4.0, bevel_y), pos2(rect.right() - 4.0, bevel_y)],
        Stroke::new(1.0_f32, bevel),
    );
}

/// Flat Windows 11 toolbar / transport icon button (exact `size × size` square, 4px hover box).
pub fn circle_icon_btn(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    theme: &WhallieTheme,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    paint_icon_btn_at(ui.painter(), rect, icon, theme, resp.hovered(), resp.is_pointer_button_down_on(), active);
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Direct painter helper so fixed-rect toolbars (like the bottom player bar) align to sub-pixel perfection.
pub fn paint_icon_btn_at(
    p: &Painter,
    rect: Rect,
    icon: Icon,
    theme: &WhallieTheme,
    hovered: bool,
    down: bool,
    active: bool,
) {
    let bg = if active {
        theme.accent_soft
    } else if down {
        theme.control_pressed
    } else if hovered {
        theme.glass_fill_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        p.rect_filled(rect, CornerRadius::same(4), bg);
    }
    if active {
        // Subtle dot indicator beneath active toggle (like Windows 11 Media Player Shuffle/Repeat!)
        p.circle_filled(pos2(rect.center().x, rect.bottom() - 3.5), 1.8, theme.accent);
    }
    let fg = if active {
        theme.accent
    } else if hovered {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    draw_icon(p, rect.center(), rect.height().min(rect.width()) * 0.48, icon, fg);
}

/// Circular Windows 11 accent Play/Pause button.
pub fn play_circle_btn(
    ui: &mut Ui,
    playing: bool,
    diameter: f32,
    theme: &WhallieTheme,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::click());
    paint_play_btn_at(ui.painter(), rect, playing, theme, resp.hovered(), resp.is_pointer_button_down_on());
    resp
}

pub fn paint_play_btn_at(
    p: &Painter,
    rect: Rect,
    playing: bool,
    theme: &WhallieTheme,
    hovered: bool,
    down: bool,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let bg = if down {
        theme.accent_pressed
    } else if hovered {
        theme.accent_hover
    } else {
        theme.accent
    };
    p.circle_filled(c, r, bg);
    let icon_center = if playing { c } else { pos2(c.x + r * 0.08, c.y) };
    draw_icon(
        p,
        icon_center,
        r * 0.90,
        if playing { Icon::Pause } else { Icon::Play },
        theme.accent_text,
    );
}

/// Unified Windows 11 push button (always exact `CONTROL_H = 32px` tall for crisp row alignment!).
pub fn pill_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    theme: &WhallieTheme,
    active: bool,
    accent_solid: bool,
) -> Response {
    let fg = if accent_solid {
        theme.accent_text
    } else if active {
        theme.accent
    } else {
        theme.text_primary
    };

    let font = poppins_medium(13.2);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let pad_x = 18.0;
    let size = vec2(galley.size().x + icon_w + pad_x * 2.0, CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let p = ui.painter();

    paint_win11_button_chrome(p, rect, theme, hovered, down, active, accent_solid);

    let total_content = icon_w + galley.size().x;
    let mut x = rect.center().x - total_content * 0.5;
    if let Some(ic) = icon {
        draw_icon(p, pos2(x + 8.0, rect.center().y), 16.0, ic, fg);
        x += icon_w;
    }
    p.galley(pos2(x, rect.center().y - galley.size().y * 0.5), galley, fg);
    resp
}

/// Authentic Windows 11 ToggleSwitch.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, theme: &WhallieTheme) -> Response {
    let size = vec2(40.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let p = ui.painter();
    let bg = lerp_color(Color32::TRANSPARENT, theme.accent, t);
    p.rect_filled(rect, CornerRadius::same(10), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, if *on { theme.accent } else { theme.text_muted }),
        egui::StrokeKind::Inside,
    );
    let knob_x = rect.left() + 10.0 + t * 20.0;
    let knob_col = if *on { theme.accent_text } else { theme.text_secondary };
    p.circle_filled(pos2(knob_x, rect.center().y), if resp.hovered() { 6.8 } else { 5.8 }, knob_col);
    resp
}

/// Direct-rect Windows 11 seek/volume slider returning `Some(new_frac)` on click or drag.
pub fn scrub_bar_at(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    value: f32,
    theme: &WhallieTheme,
) -> Option<f32> {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    let val = value.clamp(0.0, 1.0);
    let track_h = 3.5;
    let track_rect = Rect::from_center_size(rect.center(), vec2(rect.width(), track_h));
    let p = ui.painter();

    p.rect_filled(track_rect, CornerRadius::same(2), theme.track_bg);
    let fill_w = (track_rect.width() * val).max(0.0);
    if fill_w > 0.5 {
        p.rect_filled(Rect::from_min_size(track_rect.min, vec2(fill_w, track_h)), CornerRadius::same(2), theme.accent);
    }

    let knob_x = track_rect.left() + fill_w;
    let outer_r = if hovered { 8.0 } else { 6.2 };
    p.circle_filled(pos2(knob_x, rect.center().y), outer_r, theme.glass_fill);
    p.circle_stroke(pos2(knob_x, rect.center().y), outer_r, Stroke::new(1.0_f32, theme.control_bevel));
    p.circle_filled(pos2(knob_x, rect.center().y), if hovered { 4.6 } else { 3.2 }, theme.accent);

    if (resp.clicked() || resp.dragged()) && track_rect.width() > 1.0 {
        resp.interact_pointer_pos()
            .map(|pos| ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0))
    } else {
        None
    }
}

pub fn gloss_scrub_bar(
    ui: &mut Ui,
    value: f32,
    width: f32,
    height: f32,
    theme: &WhallieTheme,
    _accent_override: Option<Color32>,
) -> (Response, Option<f32>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height.max(18.0)), Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    let val = value.clamp(0.0, 1.0);
    let track_h = 3.5;
    let track_rect = Rect::from_center_size(rect.center(), vec2(rect.width(), track_h));
    let p = ui.painter();

    p.rect_filled(track_rect, CornerRadius::same(2), theme.track_bg);
    let fill_w = (track_rect.width() * val).max(0.0);
    if fill_w > 0.5 {
        p.rect_filled(Rect::from_min_size(track_rect.min, vec2(fill_w, track_h)), CornerRadius::same(2), theme.accent);
    }

    let knob_x = track_rect.left() + fill_w;
    let outer_r = if hovered { 8.0 } else { 6.2 };
    p.circle_filled(pos2(knob_x, rect.center().y), outer_r, theme.glass_fill);
    p.circle_stroke(pos2(knob_x, rect.center().y), outer_r, Stroke::new(1.0_f32, theme.control_bevel));
    p.circle_filled(pos2(knob_x, rect.center().y), if hovered { 4.6 } else { 3.2 }, theme.accent);

    let changed = if (resp.clicked() || resp.dragged()) && rect.width() > 1.0 {
        resp.interact_pointer_pos()
            .map(|pos| ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0))
    } else {
        None
    };
    (resp, changed)
}

pub fn labeled_slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    theme: &WhallieTheme,
) -> bool {
    let mut changed = false;
    let min = *range.start();
    let max = *range.end();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).font(poppins(12.2)).color(theme.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = if (max - min) <= 5.0 {
                    format!("{:.2}{}", *value, suffix)
                } else {
                    format!("{:.0}{}", *value, suffix)
                };
                ui.label(egui::RichText::new(text).font(poppins(11.2)).color(theme.text_muted));
            });
        });
        let norm = if (max - min).abs() > 1e-6 { (*value - min) / (max - min) } else { 0.0 };
        let w = ui.available_width().max(80.0);
        let (_, new_norm) = gloss_scrub_bar(ui, norm, w, 18.0, theme, None);
        if let Some(nn) = new_norm {
            *value = min + nn * (max - min);
            changed = true;
        }
    });
    changed
}

/// Clean Windows 11 media thumbnail (real album art / extracted video frame, cropped cleanly).
pub fn draw_artwork(
    p: &Painter,
    rect: Rect,
    radius: f32,
    tex: Option<&egui::TextureHandle>,
    _accent: Option<[u8; 3]>,
    is_video: bool,
    theme: &WhallieTheme,
) {
    let cr = CornerRadius::same((radius.min(6.0)).max(4.0) as u8);
    if let Some(t) = tex {
        // Aspect-fill (cover crop) so thumbnails never stretch or squash
        let sz = t.size_vec2();
        let uv = if sz.x > 0.0 && sz.y > 0.0 && rect.width() > 0.0 && rect.height() > 0.0 {
            let src_ar = sz.x / sz.y;
            let dst_ar = rect.width() / rect.height();
            if src_ar > dst_ar {
                let vis = dst_ar / src_ar;
                let pad = (1.0 - vis) * 0.5;
                Rect::from_min_max(pos2(pad, 0.0), pos2(1.0 - pad, 1.0))
            } else {
                let vis = src_ar / dst_ar;
                let pad = (1.0 - vis) * 0.5;
                Rect::from_min_max(pos2(0.0, pad), pos2(1.0, 1.0 - pad))
            }
        } else {
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
        };
        p.image(t.id(), rect, uv, Color32::WHITE);
        p.rect_stroke(rect, cr, Stroke::new(1.0_f32, theme.glass_border), egui::StrokeKind::Inside);
        return;
    }
    p.rect_filled(rect, cr, theme.tile_bg);
    draw_icon(
        p,
        rect.center(),
        rect.width().min(rect.height()) * 0.34,
        if is_video { Icon::Video } else { Icon::Music },
        theme.text_muted,
    );
    p.rect_stroke(rect, cr, Stroke::new(1.0_f32, theme.glass_border), egui::StrokeKind::Inside);
}

/// Windows 11 Settings-style row card: title (+ optional description) left, control right,
/// all vertically dead-centered on the same horizontal axis.
pub fn settings_card(
    ui: &mut Ui,
    title: &str,
    description: Option<&str>,
    theme: &WhallieTheme,
    add_control: impl FnOnce(&mut Ui),
) {
    let h = if description.is_some() { 64.0 } else { 52.0 };
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    paint_glass_card(ui.painter(), rect, 6.0, theme, false);

    let text_x = rect.left() + 16.0;
    if let Some(desc) = description {
        let g_t = ui.painter().layout_no_wrap(title.to_string(), poppins_medium(13.0), theme.text_primary);
        let g_d = ui.painter().layout_no_wrap(desc.to_string(), poppins(11.4), theme.text_muted);
        let total = g_t.size().y + 2.0 + g_d.size().y;
        let top = rect.center().y - total * 0.5;
        ui.painter().galley(pos2(text_x, top), g_t, theme.text_primary);
        ui.painter().galley(pos2(text_x, top + 20.0), g_d, theme.text_muted);
    } else {
        let g_t = ui.painter().layout_no_wrap(title.to_string(), poppins_medium(13.0), theme.text_primary);
        ui.painter().galley(pos2(text_x, rect.center().y - g_t.size().y * 0.5), g_t, theme.text_primary);
    }

    let ctrl_rect = Rect::from_min_max(
        pos2(rect.left() + w * 0.48, rect.top()),
        pos2(rect.right() - 16.0, rect.bottom()),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(ctrl_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        add_control,
    );
}

pub fn section_heading(ui: &mut Ui, title: &str, subtitle: Option<&str>, theme: &WhallieTheme) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(egui::RichText::new(title).font(poppins_semibold(16.0)).color(theme.text_primary));
        if let Some(sub) = subtitle {
            ui.label(egui::RichText::new(sub).font(poppins(11.8)).color(theme.text_muted));
        }
    });
}

pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, body: &str, theme: &WhallieTheme) {
    let avail = ui.available_size();
    let box_h = 180.0f32.min(avail.y.max(140.0));
    let (rect, _) = ui.allocate_exact_size(vec2(avail.x, box_h), Sense::hover());
    paint_glass_card(ui.painter(), rect, 6.0, theme, false);
    let c = rect.center();
    draw_icon(ui.painter(), pos2(c.x, c.y - 26.0), 26.0, icon, theme.text_muted);
    ui.painter().text(pos2(c.x, c.y + 10.0), Align2::CENTER_CENTER, title, poppins_semibold(14.0), theme.text_primary);
    ui.painter().text(pos2(c.x, c.y + 32.0), Align2::CENTER_CENTER, body, poppins(12.0), theme.text_muted);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}
