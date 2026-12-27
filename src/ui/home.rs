//! Clean Windows 11 File Explorer / Media Player Home screen with pixel-locked alignment.

use crate::app::WhallieApp;
use crate::icons::{draw_icon, Icon};
use crate::models::{format_time, MediaItem, MediaType};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use crate::ui::{draw_artwork, empty_state, paint_glass_card, pill_button, section_heading};
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Ui};

pub fn draw_home(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // Header row: Title dead-centered vertically with logical left-to-right command buttons
        let header_w = (ui.available_width() - 12.0).max(200.0);
        let (header_r, _) = ui.allocate_exact_size(vec2(header_w, CONTROL_H + 8.0), Sense::hover());
        let title_g = ui.painter().layout_no_wrap("Home".into(), poppins_semibold(24.0), theme.text_primary);
        ui.painter().galley(pos2(header_r.left(), header_r.center().y - title_g.size().y * 0.5), title_g, theme.text_primary);

        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(header_r.left() + 180.0, header_r.top()), header_r.max))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // Right-to-left places primary action "Open File" cleanly on the far right (Win11 standard)
                if pill_button(ui, "Open File", Some(Icon::Play), theme, false, true).clicked() {
                    app.open_file_dialog();
                }
                if pill_button(ui, "Add Folder", Some(Icon::FolderPlus), theme, false, false).clicked() {
                    app.add_library_folder_dialog();
                }
                if app.scanning {
                    if pill_button(ui, "Cancel Scan", Some(Icon::Close), theme, false, false).clicked() {
                        app.cancel_scan();
                    }
                } else if pill_button(ui, "Refresh", Some(Icon::Refresh), theme, false, false).clicked() {
                    app.start_library_scan();
                }
            },
        );

        ui.add_space(16.0);

        if app.library.is_empty() {
            empty_state(
                ui,
                Icon::FolderPlus,
                "No media in your library yet",
                "Add a folder or open a file to start playing music and videos.",
                theme,
            );
            return;
        }

        // Continue Listening
        let cont_audio: Vec<MediaItem> = app
            .library
            .iter()
            .filter(|m| m.media_type == MediaType::Audio && (m.last_played_at.is_some() || m.resume_pos > 1.0))
            .take(6)
            .cloned()
            .collect();
        if !cont_audio.is_empty() {
            section_heading(ui, "Continue Listening", None, theme);
            ui.add_space(8.0);
            draw_media_grid(app, ui, &cont_audio, theme);
            ui.add_space(20.0);
        }

        // Continue Watching
        let cont_video: Vec<MediaItem> = app
            .library
            .iter()
            .filter(|m| m.media_type == MediaType::Video && (m.last_played_at.is_some() || m.resume_pos > 1.0))
            .take(6)
            .cloned()
            .collect();
        if !cont_video.is_empty() {
            section_heading(ui, "Continue Watching", None, theme);
            ui.add_space(8.0);
            draw_media_grid(app, ui, &cont_video, theme);
            ui.add_space(20.0);
        }

        // Recently Added
        let recent_added: Vec<MediaItem> = app.library.iter().take(12).cloned().collect();
        section_heading(ui, "Recently Added", None, theme);
        ui.add_space(8.0);
        draw_media_grid(app, ui, &recent_added, theme);

        ui.add_space(20.0);

        // Library Folders (compact Windows 11 Quick Access tiles)
        section_heading(ui, "Folders", None, theme);
        ui.add_space(8.0);
        let folders = app.folders.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for f in &folders {
                let name = std::path::Path::new(&f.path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| f.path.clone());
                let (r, resp) = ui.allocate_exact_size(vec2(216.0, 56.0), Sense::click());
                paint_glass_card(ui.painter(), r, 6.0, theme, resp.hovered());
                draw_icon(ui.painter(), pos2(r.left() + 22.0, r.center().y), 18.0, Icon::Folder, theme.accent);
                let gn = ui.painter().layout_no_wrap(name, poppins_medium(12.6), theme.text_primary);
                let gk = ui.painter().layout_no_wrap(f.kind.label().into(), poppins(11.0), theme.text_muted);
                let top_y = r.center().y - (gn.size().y + 1.0 + gk.size().y) * 0.5;
                ui.painter().galley(pos2(r.left() + 42.0, top_y), gn, theme.text_primary);
                ui.painter().galley(pos2(r.left() + 42.0, top_y + 18.0), gk, theme.text_muted);
                if resp.clicked() {
                    crate::win_integration::reveal_in_explorer(std::path::Path::new(&f.path));
                }
            }
        });
        ui.add_space(18.0);
    });
}

fn draw_media_grid(app: &mut WhallieApp, ui: &mut Ui, items: &[MediaItem], theme: &WhallieTheme) {
    let mut play_id: Option<i64> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for item in items {
            let is_vid = item.media_type == MediaType::Video;
            let w = if is_vid { 204.0 } else { 148.0 };
            let thumb_h = if is_vid { 108.0 } else { 128.0 };
            let h = thumb_h + 52.0;

            let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            paint_glass_card(ui.painter(), r, 6.0, theme, resp.hovered());

            let art_r = Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 8.0), vec2(w - 16.0, thumb_h));
            let tex = app.get_artwork_tex(item, ui.ctx());
            draw_artwork(ui.painter(), art_r, 4.0, tex.as_ref(), item.accent_rgb, is_vid, theme);

            if resp.hovered() {
                ui.painter().circle_filled(art_r.center(), 19.0, theme.accent);
                draw_icon(ui.painter(), pos2(art_r.center().x + 2.0, art_r.center().y), 17.0, Icon::Play, theme.accent_text);
            }

            // Format / duration corner badge on video thumbnails
            if is_vid && item.duration_secs > 0.0 {
                let badge = format_time(item.duration_secs);
                let bg_g = ui.painter().layout_no_wrap(badge.clone(), poppins_medium(10.0), Color32::WHITE);
                let br = Rect::from_min_size(
                    pos2(art_r.right() - bg_g.size().x - 14.0, art_r.bottom() - 22.0),
                    vec2(bg_g.size().x + 10.0, 17.0),
                );
                ui.painter().rect_filled(br, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 0, 0, 185));
                ui.painter().galley(pos2(br.center().x - bg_g.size().x * 0.5, br.center().y - bg_g.size().y * 0.5), bg_g, Color32::WHITE);
            }

            // Clean resume bar along bottom edge of thumbnail
            if item.duration_secs > 5.0 && item.resume_pos > 1.0 {
                let frac = (item.resume_pos / item.duration_secs).clamp(0.0, 1.0) as f32;
                let bar_bg = Rect::from_min_max(pos2(art_r.left(), art_r.bottom() - 3.5), pos2(art_r.right(), art_r.bottom()));
                ui.painter().rect_filled(bar_bg, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
                ui.painter().rect_filled(Rect::from_min_size(bar_bg.min, vec2(bar_bg.width() * frac, 3.5)), CornerRadius::ZERO, theme.accent);
            }

            let meta_clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + 10.0, art_r.bottom() + 2.0), pos2(r.right() - 10.0, r.bottom() - 4.0)));
            let title_g = meta_clip.layout_no_wrap(item.display_title().to_string(), poppins_medium(12.2), theme.text_primary);
            let sub = if !item.artist.trim().is_empty() {
                item.artist.clone()
            } else if !item.format.is_empty() {
                item.format.clone()
            } else {
                item.media_type.label().to_string()
            };
            let sub_g = meta_clip.layout_no_wrap(sub, poppins(10.8), theme.text_muted);
            meta_clip.galley(pos2(r.left() + 10.0, art_r.bottom() + 8.0), title_g, theme.text_primary);
            meta_clip.galley(pos2(r.left() + 10.0, art_r.bottom() + 26.0), sub_g, theme.text_muted);

            if resp.clicked() {
                play_id = Some(item.id);
            }
        }
    });
    if let Some(id) = play_id {
        app.play_media_by_id(id);
    }
}
