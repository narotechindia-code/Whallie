//! Pixel-aligned Windows 11 Playlists & Play Queue view.

use crate::app::WhallieApp;
use crate::icons::Icon;
use crate::models::{format_time, MediaType};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use crate::ui::{circle_icon_btn, draw_artwork, empty_state, paint_glass_card, pill_button};
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Ui};

pub fn draw_playlists(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let col_gap = 16.0;
    let left_w = ((total_w - col_gap) * 0.5).max(260.0);
    let right_w = (total_w - col_gap - left_w).max(260.0);

    // Unified page header
    let (hr, _) = ui.allocate_exact_size(vec2(total_w, CONTROL_H + 8.0), Sense::hover());
    let tg = ui.painter().layout_no_wrap("Playlists".into(), poppins_semibold(24.0), theme.text_primary);
    ui.painter().galley(pos2(hr.left(), hr.center().y - tg.size().y * 0.5), tg, theme.text_primary);
    ui.add_space(12.0);

    let panel_h = (total_h - CONTROL_H - 28.0).max(240.0);
    let left_rect = Rect::from_min_size(ui.cursor().min, vec2(left_w, panel_h));
    let right_rect = Rect::from_min_size(pos2(left_rect.right() + col_gap, left_rect.top()), vec2(right_w, panel_h));

    paint_glass_card(ui.painter(), left_rect, 6.0, theme, false);
    paint_glass_card(ui.painter(), right_rect, 6.0, theme, false);

    // Left panel: Saved Playlists
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect.shrink(16.0)), |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Saved Playlists").font(poppins_semibold(15.0)).color(theme.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, "Import", Some(Icon::Download), theme, false, false).clicked() {
                    app.import_playlist_dialog();
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let iw = (ui.available_width() - 120.0).max(120.0);
            ui.add_sized(
                vec2(iw, CONTROL_H),
                egui::TextEdit::singleline(&mut app.new_playlist_name)
                    .hint_text("New playlist name...")
                    .vertical_align(egui::Align::Center),
            );
            if pill_button(ui, "Create", Some(Icon::Plus), theme, false, true).clicked() {
                app.create_playlist_from_input();
            }
        });
        ui.add_space(12.0);

        let playlists = app.playlists.clone();
        if playlists.is_empty() {
            empty_state(ui, Icon::Playlist, "No playlists yet", "Create a playlist or import M3U / M3U8 / PLS.", theme);
        } else {
            egui::ScrollArea::vertical().id_salt("pl_list_scroll").max_height(180.0).show(ui, |ui| {
                for pl in &playlists {
                    let sel = app.selected_playlist_id == Some(pl.id);
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                    if sel {
                        ui.painter().rect_filled(r, CornerRadius::same(4), theme.accent_soft);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, CornerRadius::same(4), theme.glass_fill_hover);
                    }
                    let ng = ui.painter().layout_no_wrap(pl.name.clone(), poppins_medium(12.8), if sel { theme.accent } else { theme.text_primary });
                    let cg = ui.painter().layout_no_wrap(format!("{} items", pl.item_count), poppins(10.8), theme.text_muted);
                    let top = r.center().y - (ng.size().y + cg.size().y) * 0.5;
                    ui.painter().galley(pos2(r.left() + 12.0, top), ng, if sel { theme.accent } else { theme.text_primary });
                    ui.painter().galley(pos2(r.left() + 12.0, top + 18.0), cg, theme.text_muted);
                    if resp.clicked() {
                        app.select_playlist(pl.id);
                    }
                }
            });
        }

        if let Some(pl_id) = app.selected_playlist_id {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if pill_button(ui, "Play", Some(Icon::Play), theme, false, true).clicked() {
                    app.play_selected_playlist(false);
                }
                if pill_button(ui, "Shuffle", Some(Icon::Shuffle), theme, false, false).clicked() {
                    app.play_selected_playlist(true);
                }
                if pill_button(ui, "Export", Some(Icon::Upload), theme, false, false).clicked() {
                    app.export_playlist_dialog(pl_id);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if circle_icon_btn(ui, Icon::Trash, CONTROL_H, theme, false, "Delete Playlist").clicked() {
                        app.delete_playlist(pl_id);
                    }
                });
            });
            ui.add_space(6.0);
            let mut remove_idx: Option<usize> = None;
            let mut move_op: Option<(usize, usize)> = None;
            let items = app.selected_playlist_items.clone();
            egui::ScrollArea::vertical().id_salt("pl_items_scroll").show(ui, |ui| {
                for (idx, it) in items.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{}.", idx + 1)).font(poppins(11.5)).color(theme.text_muted));
                        ui.add(egui::Label::new(egui::RichText::new(it.display_title()).font(poppins_medium(12.2)).color(theme.text_primary)).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if circle_icon_btn(ui, Icon::Close, 24.0, theme, false, "Remove").clicked() {
                                remove_idx = Some(idx);
                            }
                            if idx + 1 < items.len() && circle_icon_btn(ui, Icon::ArrowDown, 24.0, theme, false, "Move Down").clicked() { move_op = Some((idx, idx + 1)); }
                            if idx > 0 && circle_icon_btn(ui, Icon::ArrowUp, 24.0, theme, false, "Move Up").clicked() { move_op = Some((idx, idx - 1)); }
                        });
                    });
                }
            });
            if let Some(i) = remove_idx {
                app.selected_playlist_items.remove(i);
                app.persist_selected_playlist();
            } else if let Some((a, b)) = move_op {
                app.selected_playlist_items.swap(a, b);
                app.persist_selected_playlist();
            }
        }
    });

    // Right panel: Play Queue
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect.shrink(16.0)), |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Play Queue").font(poppins_semibold(15.0)).color(theme.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, "Clear", Some(Icon::Trash), theme, false, false).clicked() {
                    app.clear_queue();
                }
                if pill_button(ui, "Save", Some(Icon::Playlist), theme, false, false).clicked() {
                    app.save_queue_as_playlist();
                }
            });
        });
        ui.add_space(12.0);
        if app.queue.is_empty() {
            empty_state(ui, Icon::Queue, "Queue is empty", "Play any track or right-click an item to add it here.", theme);
        } else {
            let mut play_idx: Option<usize> = None;
            let mut remove_idx: Option<usize> = None;
            let mut swap_op: Option<(usize, usize)> = None;
            let queue = app.queue.clone();
            let cur_idx = app.queue_index;
            egui::ScrollArea::vertical().id_salt("queue_scroll").show(ui, |ui| {
                for (idx, item) in queue.iter().enumerate() {
                    let is_cur = Some(idx) == cur_idx;
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                    if is_cur {
                        ui.painter().rect_filled(r, CornerRadius::same(4), theme.accent_soft);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, CornerRadius::same(4), theme.glass_fill_hover);
                    }
                    let ar = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 18.0), vec2(36.0, 36.0));
                    let tex = app.get_artwork_tex(item, ui.ctx());
                    draw_artwork(ui.painter(), ar, 4.0, tex.as_ref(), None, item.media_type == MediaType::Video, theme);

                    let clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(ar.right() + 10.0, r.top()), pos2(r.right() - 96.0, r.bottom())));
                    clip.text(pos2(ar.right() + 10.0, r.center().y - 7.0), Align2::LEFT_CENTER, item.display_title(), poppins_medium(12.4), if is_cur { theme.accent } else { theme.text_primary });
                    clip.text(pos2(ar.right() + 10.0, r.center().y + 10.0), Align2::LEFT_CENTER, format!("{} · {}", item.display_artist(), format_time(item.duration_secs)), poppins(10.8), theme.text_muted);

                    if resp.clicked() { play_idx = Some(idx); }
                    let btn_r = Rect::from_min_max(pos2(r.right() - 92.0, r.center().y - 13.0), pos2(r.right() - 6.0, r.center().y + 13.0));
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(btn_r).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if circle_icon_btn(ui, Icon::Close, 26.0, theme, false, "Remove").clicked() { remove_idx = Some(idx); }
                        if idx + 1 < queue.len() && circle_icon_btn(ui, Icon::ArrowDown, 26.0, theme, false, "Move Down").clicked() { swap_op = Some((idx, idx + 1)); }
                        if idx > 0 && circle_icon_btn(ui, Icon::ArrowUp, 26.0, theme, false, "Move Up").clicked() { swap_op = Some((idx, idx - 1)); }
                    });
                }
            });
            if let Some(i) = play_idx { app.play_queue_index(i); }
            if let Some(i) = remove_idx { app.remove_from_queue(i); }
            if let Some((a, b)) = swap_op { app.swap_queue_items(a, b); }
        }
    });
}
