//! Windows 11 Media Player style Music library + aligned Explorer Details table + Aurora stage.

use crate::app::WhallieApp;
use crate::icons::{draw_icon, Icon};
use crate::models::{format_size, format_time, MediaItem, MediaType, SortBy, ViewMode, VisualizerStyle};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use crate::ui::aurora_shader::paint_visualizer;
use crate::ui::{circle_icon_btn, draw_artwork, empty_state, paint_glass_card, pill_button};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};

pub fn draw_music(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let time = ui.input(|i| i.time as f32);
    let snap = app.analysis.clone();
    let cur_audio = app.current_media.clone().filter(|m| m.media_type == MediaType::Audio);

    // Unified header & toolbar row (every widget at exact CONTROL_H height, dead-centered!)
    let hw = ui.available_width();
    let (hr, _) = ui.allocate_exact_size(vec2(hw, CONTROL_H + 8.0), Sense::hover());
    let tg = ui.painter().layout_no_wrap("Music".into(), poppins_semibold(24.0), theme.text_primary);
    ui.painter().galley(pos2(hr.left(), hr.center().y - tg.size().y * 0.5), tg, theme.text_primary);

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(pos2(hr.left() + 140.0, hr.top()), hr.max))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if circle_icon_btn(ui, Icon::List, CONTROL_H, theme, app.settings.music_view_mode == ViewMode::List, "Details View").clicked() {
                app.settings.music_view_mode = ViewMode::List;
                app.save_settings_async();
            }
            if circle_icon_btn(ui, Icon::Grid, CONTROL_H, theme, app.settings.music_view_mode == ViewMode::Grid, "Grid View").clicked() {
                app.settings.music_view_mode = ViewMode::Grid;
                app.save_settings_async();
            }
            if circle_icon_btn(ui, Icon::Folder, CONTROL_H, theme, app.settings.music_view_mode == ViewMode::Folder, "Folder View").clicked() {
                app.settings.music_view_mode = ViewMode::Folder;
                app.save_settings_async();
            }
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("music_sort")
                .selected_text(app.settings.sort_by.label())
                .height(CONTROL_H)
                .show_ui(ui, |ui| {
                    for s in [SortBy::Name, SortBy::Artist, SortBy::DateAdded, SortBy::ModifiedDate, SortBy::Duration, SortBy::FileType] {
                        if ui.selectable_value(&mut app.settings.sort_by, s, s.label()).clicked() {
                            app.save_settings_async();
                        }
                    }
                });
            ui.add_sized(
                vec2(200.0, CONTROL_H),
                egui::TextEdit::singleline(&mut app.search_query)
                    .hint_text("Search music...")
                    .vertical_align(egui::Align::Center),
            );
            if pill_button(ui, "Visualizer", Some(Icon::Sparkles), theme, app.settings.visualizer.enabled, false).clicked() {
                app.settings.visualizer.enabled = !app.settings.visualizer.enabled;
                app.save_settings_async();
            }
        },
    );

    ui.add_space(12.0);

    // Compact Now Playing / Aurora Visualizer card (only shown when active)
    if cur_audio.is_some() || app.settings.visualizer.enabled {
        let sw = ui.available_width();
        let sh = if app.settings.visualizer.enabled { 188.0 } else { 96.0 };
        let (sr, _) = ui.allocate_exact_size(vec2(sw, sh), Sense::hover());
        paint_glass_card(ui.painter(), sr, 6.0, theme, false);

        if app.settings.visualizer.enabled {
            let vis_cfg = app.settings.visualizer.clone();
            paint_visualizer(ui.painter(), sr.shrink(1.0), &vis_cfg, vis_cfg.style, vis_cfg.palette, &snap, time, 5.0);
        }

        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(sr.shrink2(vec2(18.0, 14.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    let art_sz = (sh - 28.0).clamp(68.0, 140.0);
                    let (ar, _) = ui.allocate_exact_size(vec2(art_sz, art_sz), Sense::hover());
                    let tex = cur_audio.as_ref().and_then(|m| app.get_artwork_tex(m, ui.ctx()));
                    draw_artwork(ui.painter(), ar, 4.0, tex.as_ref(), None, false, theme);
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let title = cur_audio.as_ref().map(|m| m.display_title().to_string()).unwrap_or_else(|| "Select a track to play".into());
                        let artist = cur_audio.as_ref().map(|m| m.display_artist().to_string()).unwrap_or_else(|| "Real-time FFT Aurora responds to audio playback".into());
                        let text_main = if app.settings.visualizer.enabled { Color32::WHITE } else { theme.text_primary };
                        let text_sub = if app.settings.visualizer.enabled { Color32::from_rgb(214, 222, 238) } else { theme.text_secondary };
                        ui.label(egui::RichText::new(title).font(poppins_semibold(18.0)).color(text_main));
                        ui.label(egui::RichText::new(artist).font(poppins(12.5)).color(text_sub));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            egui::ComboBox::from_id_salt("vis_style_dd")
                                .selected_text(app.settings.visualizer.style.label())
                                .width(136.0)
                                .show_ui(ui, |ui| {
                                    for st in VisualizerStyle::ALL {
                                        if ui.selectable_value(&mut app.settings.visualizer.style, *st, st.label()).clicked() {
                                            app.settings.visualizer.enabled = true;
                                            app.save_settings_async();
                                        }
                                    }
                                });
                            if pill_button(ui, "Wave Adjuster", Some(Icon::Sliders), theme, app.show_wave_adjuster, false).clicked() {
                                app.show_wave_adjuster = !app.show_wave_adjuster;
                            }
                            if pill_button(ui, "Ambience", Some(Icon::Sparkles), theme, app.settings.ambience.mode.is_active(), false).clicked() {
                                app.show_ambience_overlay = true;
                            }
                        });
                    });
                });
            },
        );
        ui.add_space(12.0);
    }

    let items = app.filtered_media(MediaType::Audio);
    if items.is_empty() {
        empty_state(
            ui,
            Icon::Music,
            "No music tracks found",
            "Use File > Add Folder or Open File to add MP3, FLAC, WAV, AAC, M4A, OGG, or Opus audio.",
            theme,
        );
        return;
    }

    let mut play_id: Option<i64> = None;
    let mut queue_item: Option<MediaItem> = None;
    let mut add_pl: Option<(i64, i64)> = None;
    let playlists = app.playlists.clone();
    let current_id = cur_audio.as_ref().map(|m| m.id);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        match app.settings.music_view_mode {
            ViewMode::Grid => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    for item in &items {
                        let w = 160.0;
                        let h = 204.0;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                        let is_cur = Some(item.id) == current_id;
                        paint_glass_card(ui.painter(), r, 6.0, theme, resp.hovered() || is_cur);
                        let art_r = Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 8.0), vec2(w - 16.0, 144.0));
                        let tex = app.get_artwork_tex(item, ui.ctx());
                        draw_artwork(ui.painter(), art_r, 4.0, tex.as_ref(), None, false, theme);
                        if resp.hovered() {
                            ui.painter().circle_filled(art_r.center(), 19.0, theme.accent);
                            draw_icon(ui.painter(), pos2(art_r.center().x + 2.0, art_r.center().y), 17.0, Icon::Play, theme.accent_text);
                        }
                        let mc = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + 10.0, art_r.bottom() + 2.0), pos2(r.right() - 10.0, r.bottom() - 4.0)));
                        let tg = mc.layout_no_wrap(item.display_title().to_string(), poppins_medium(12.0), if is_cur { theme.accent } else { theme.text_primary });
                        let ag = mc.layout_no_wrap(item.display_artist().to_string(), poppins(10.8), theme.text_muted);
                        mc.galley(pos2(r.left() + 10.0, art_r.bottom() + 8.0), tg, if is_cur { theme.accent } else { theme.text_primary });
                        mc.galley(pos2(r.left() + 10.0, art_r.bottom() + 26.0), ag, theme.text_muted);
                        if resp.clicked() { play_id = Some(item.id); }
                    }
                });
            }
            ViewMode::Folder => {
                let mut by_dir: std::collections::BTreeMap<String, Vec<&MediaItem>> = std::collections::BTreeMap::new();
                for it in &items {
                    let dir = std::path::Path::new(&it.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                    by_dir.entry(dir).or_default().push(it);
                }
                for (dir, list) in by_dir {
                    ui.collapsing(egui::RichText::new(format!("{}  ({})", dir, list.len())).font(poppins_medium(12.4)).color(theme.text_primary), |ui| {
                        for item in list {
                            draw_track_row(app, ui, item, current_id == Some(item.id), theme, &playlists, &mut play_id, &mut queue_item, &mut add_pl);
                        }
                    });
                }
            }
            ViewMode::List => {
                // Explorer-style fixed column headers
                let cw = ui.available_width();
                let (hr, _) = ui.allocate_exact_size(vec2(cw, 28.0), Sense::hover());
                let p = ui.painter();
                p.text(pos2(hr.left() + 56.0, hr.center().y), Align2::LEFT_CENTER, "Title", poppins_medium(11.2), theme.text_muted);
                p.text(pos2(hr.left() + cw * 0.42, hr.center().y), Align2::LEFT_CENTER, "Artist", poppins_medium(11.2), theme.text_muted);
                p.text(pos2(hr.left() + cw * 0.64, hr.center().y), Align2::LEFT_CENTER, "Album", poppins_medium(11.2), theme.text_muted);
                p.text(pos2(hr.right() - 88.0, hr.center().y), Align2::RIGHT_CENTER, "Format", poppins_medium(11.2), theme.text_muted);
                p.text(pos2(hr.right() - 14.0, hr.center().y), Align2::RIGHT_CENTER, "Length", poppins_medium(11.2), theme.text_muted);
                p.line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0_f32, theme.divider));

                for item in &items {
                    draw_track_row(app, ui, item, current_id == Some(item.id), theme, &playlists, &mut play_id, &mut queue_item, &mut add_pl);
                }
            }
        }
        ui.add_space(16.0);
    });

    if let Some(id) = play_id { app.play_media_by_id(id); }
    if let Some(it) = queue_item { app.enqueue_item(it); }
    if let Some((pl_id, mid)) = add_pl { app.add_media_to_playlist(pl_id, mid); }
}

#[allow(clippy::too_many_arguments)]
fn draw_track_row(
    app: &mut WhallieApp,
    ui: &mut Ui,
    item: &MediaItem,
    is_current: bool,
    theme: &WhallieTheme,
    playlists: &[crate::models::Playlist],
    play_id: &mut Option<i64>,
    queue_item: &mut Option<MediaItem>,
    add_pl: &mut Option<(i64, i64)>,
) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
    if is_current {
        ui.painter().rect_filled(r, CornerRadius::same(4), theme.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(4), theme.glass_fill_hover);
    }

    let ar = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 16.0), vec2(32.0, 32.0));
    let tex = app.get_artwork_tex(item, ui.ctx());
    draw_artwork(ui.painter(), ar, 4.0, tex.as_ref(), None, false, theme);

    let title_color = if item.unavailable { theme.danger } else if is_current { theme.accent } else { theme.text_primary };
    let cy = r.center().y;

    let c1 = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + 56.0, r.top()), pos2(r.left() + w * 0.41, r.bottom())));
    c1.text(pos2(r.left() + 56.0, cy), Align2::LEFT_CENTER, item.display_title(), poppins_medium(12.4), title_color);

    let c2 = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + w * 0.42, r.top()), pos2(r.left() + w * 0.63, r.bottom())));
    c2.text(pos2(r.left() + w * 0.42, cy), Align2::LEFT_CENTER, item.display_artist(), poppins(12.0), theme.text_secondary);

    let c3 = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + w * 0.64, r.top()), pos2(r.right() - 150.0, r.bottom())));
    c3.text(pos2(r.left() + w * 0.64, cy), Align2::LEFT_CENTER, item.display_album(), poppins(12.0), theme.text_muted);

    ui.painter().text(pos2(r.right() - 88.0, cy), Align2::RIGHT_CENTER, format!("{} · {}", item.format, format_size(item.file_size)), poppins(11.0), theme.text_muted);
    ui.painter().text(pos2(r.right() - 14.0, cy), Align2::RIGHT_CENTER, format_time(item.duration_secs), poppins(11.8), theme.text_secondary);

    if resp.clicked() && !item.unavailable { *play_id = Some(item.id); }
    resp.context_menu(|ui| {
        if ui.button("Play Now").clicked() { *play_id = Some(item.id); ui.close_menu(); }
        if ui.button("Add to Queue").clicked() { *queue_item = Some(item.clone()); ui.close_menu(); }
        if !playlists.is_empty() {
            ui.menu_button("Add to Playlist", |ui| {
                for pl in playlists {
                    if ui.button(&pl.name).clicked() { *add_pl = Some((pl.id, item.id)); ui.close_menu(); }
                }
            });
        }
        if ui.button("Reveal in Explorer").clicked() {
            crate::win_integration::reveal_in_explorer(std::path::Path::new(&item.path));
            ui.close_menu();
        }
    });
}
