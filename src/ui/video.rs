//! Clean Windows 11 Video Library + Cinema Player with pixel-aligned controls.

use crate::app::WhallieApp;
use crate::icons::{draw_icon, Icon};
use crate::models::{
    format_size, format_time, AspectRatioMode, MediaType, PlaybackStatus, SortBy, VideoFitMode,
    ViewMode,
};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use crate::ui::{
    circle_icon_btn, draw_artwork, empty_state, labeled_slider, paint_glass_card, paint_icon_btn_at,
    paint_play_btn_at, pill_button, scrub_bar_at, toggle_switch,
};
use crate::video_engine::VideoCmd;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};

pub fn draw_video(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme, fullscreen: bool) {
    let cur_video = app.current_media.clone().filter(|m| m.media_type == MediaType::Video);
    let show_stage = fullscreen || cur_video.is_some();

    if show_stage {
        let stage_h = if fullscreen {
            ui.available_height()
        } else {
            (ui.available_height() * 0.62).clamp(280.0, 560.0)
        };
        let stage_w = ui.available_width();
        let (stage_r, stage_resp) = ui.allocate_exact_size(vec2(stage_w, stage_h), Sense::click());

        let ppp = ui.ctx().pixels_per_point();
        let target_w = ((stage_r.width() * ppp) as u32).clamp(320, 1920);
        let target_h = ((stage_r.height() * ppp) as u32).clamp(180, 1080);
        if (target_w as i32 - app.last_video_vp.0 as i32).abs() > 24
            || (target_h as i32 - app.last_video_vp.1 as i32).abs() > 24
        {
            app.last_video_vp = (target_w, target_h);
            app.video.send(VideoCmd::SetViewport(target_w, target_h));
        }

        let cr = if fullscreen { CornerRadius::ZERO } else { CornerRadius::same(6) };
        ui.painter().rect_filled(stage_r, cr, Color32::from_rgb(10, 10, 12));

        if let Some(ref tex) = app.video_tex {
            let tex_sz = tex.size_vec2();
            let vid_rect = match app.settings.video_fit {
                VideoFitMode::Fit => fit_rect(stage_r, tex_sz.x, tex_sz.y),
                VideoFitMode::Fill => stage_r,
                VideoFitMode::Original => Rect::from_center_size(stage_r.center(), tex_sz),
            };
            ui.painter().with_clip_rect(stage_r).image(
                tex.id(),
                vid_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else if !app.video.available {
            ui.painter().text(
                stage_r.center(),
                Align2::CENTER_CENTER,
                "libmpv-2.dll not found — place libmpv-2.dll next to Whallie.exe",
                poppins_medium(13.5),
                theme.text_secondary,
            );
        } else if let Some(ref err) = app.last_error {
            ui.painter().text(stage_r.center(), Align2::CENTER_CENTER, err, poppins_medium(13.5), theme.danger);
        } else {
            ui.painter().text(
                stage_r.center(),
                Align2::CENTER_CENTER,
                if app.status == PlaybackStatus::Loading { "Loading video..." } else { "Ready for playback" },
                poppins_medium(13.5),
                Color32::from_rgb(180, 180, 180),
            );
        }

        if stage_resp.double_clicked() {
            app.toggle_fullscreen(ui.ctx());
        } else if stage_resp.clicked() {
            app.toggle_play_pause();
        }

        let mouse_moved = ui.input(|i| i.pointer.delta().length_sq() > 0.5 || i.pointer.any_click());
        let now = ui.input(|i| i.time);
        if mouse_moved || !fullscreen || app.show_video_adjust || app.show_sub_panel {
            app.last_pointer_time = now;
        }
        let show_controls = !fullscreen || (now - app.last_pointer_time) < 2.8 || app.status != PlaybackStatus::Playing;

        if show_controls {
            // Crisp Win11 floating bottom control strip (dead-centered buttons!)
            let bar_w = (stage_r.width() - 32.0).clamp(360.0, 820.0);
            let bar_r = Rect::from_center_size(pos2(stage_r.center().x, stage_r.bottom() - 48.0), vec2(bar_w, 72.0));
            ui.painter().rect_filled(bar_r, CornerRadius::same(8), Color32::from_rgba_unmultiplied(32, 32, 32, 232));
            ui.painter().rect_stroke(bar_r, CornerRadius::same(8), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)), egui::StrokeKind::Inside);

            // Row 1: Timeline
            let t_y = bar_r.top() + 20.0;
            let dur = app.duration_secs.max(0.0);
            let pos = app.position_secs.clamp(0.0, dur.max(app.position_secs));
            ui.painter().text(pos2(bar_r.left() + 52.0, t_y), Align2::RIGHT_CENTER, format_time(pos), poppins(11.0), Color32::from_rgb(235, 235, 235));
            ui.painter().text(pos2(bar_r.right() - 52.0, t_y), Align2::LEFT_CENTER, format_time(dur), poppins(11.0), Color32::from_rgb(200, 200, 200));
            let seek_r = Rect::from_min_max(pos2(bar_r.left() + 62.0, t_y - 9.0), pos2(bar_r.right() - 62.0, t_y + 9.0));
            let frac = if dur > 0.01 { (pos / dur) as f32 } else { 0.0 };
            if let Some(f) = scrub_bar_at(ui, seek_r, egui::Id::new("vid_seek"), frac, theme) {
                app.seek_abs(f as f64 * dur);
            }

            // Row 2: Dead-centered transport + right-aligned tools
            let c_y = bar_r.top() + 50.0;
            let cx = bar_r.center().x;
            let back_r = Rect::from_center_size(pos2(cx - 46.0, c_y), vec2(30.0, 30.0));
            let play_r = Rect::from_center_size(pos2(cx, c_y), vec2(32.0, 32.0));
            let fwd_r = Rect::from_center_size(pos2(cx + 46.0, c_y), vec2(30.0, 30.0));
            let stop_r = Rect::from_center_size(pos2(cx + 84.0, c_y), vec2(30.0, 30.0));

            let back_resp = ui.interact(back_r, egui::Id::new("vb_back"), Sense::click()).on_hover_text("Back 10s (Left)");
            let play_resp = ui.interact(play_r, egui::Id::new("vb_play"), Sense::click());
            let fwd_resp = ui.interact(fwd_r, egui::Id::new("vb_fwd"), Sense::click()).on_hover_text("Forward 10s (Right)");
            let stop_resp = ui.interact(stop_r, egui::Id::new("vb_stop"), Sense::click()).on_hover_text("Stop");

            paint_icon_btn_at(ui.painter(), back_r, Icon::SeekBack, theme, back_resp.hovered(), back_resp.is_pointer_button_down_on(), false);
            paint_play_btn_at(ui.painter(), play_r, app.status == PlaybackStatus::Playing, theme, play_resp.hovered(), play_resp.is_pointer_button_down_on());
            paint_icon_btn_at(ui.painter(), fwd_r, Icon::SeekFwd, theme, fwd_resp.hovered(), fwd_resp.is_pointer_button_down_on(), false);
            paint_icon_btn_at(ui.painter(), stop_r, Icon::Stop, theme, stop_resp.hovered(), stop_resp.is_pointer_button_down_on(), false);

            if back_resp.clicked() { app.seek_rel(-10.0); }
            if play_resp.clicked() { app.toggle_play_pause(); }
            if fwd_resp.clicked() { app.seek_rel(10.0); }
            if stop_resp.clicked() { app.stop(); }

            let fs_r = Rect::from_center_size(pos2(bar_r.right() - 28.0, c_y), vec2(30.0, 30.0));
            let sub_r = Rect::from_center_size(pos2(bar_r.right() - 64.0, c_y), vec2(30.0, 30.0));
            let adj_r = Rect::from_center_size(pos2(bar_r.right() - 100.0, c_y), vec2(30.0, 30.0));

            let fs_resp = ui.interact(fs_r, egui::Id::new("vb_fs"), Sense::click()).on_hover_text("Fullscreen (F)");
            let sub_resp = ui.interact(sub_r, egui::Id::new("vb_sub"), Sense::click()).on_hover_text("Subtitles & Audio Tracks");
            let adj_resp = ui.interact(adj_r, egui::Id::new("vb_adj"), Sense::click()).on_hover_text("Color Adjustments");

            paint_icon_btn_at(ui.painter(), fs_r, if fullscreen { Icon::ExitFullscreen } else { Icon::Fullscreen }, theme, fs_resp.hovered(), fs_resp.is_pointer_button_down_on(), fullscreen);
            paint_icon_btn_at(ui.painter(), sub_r, Icon::Subtitles, theme, sub_resp.hovered(), sub_resp.is_pointer_button_down_on(), app.show_sub_panel);
            paint_icon_btn_at(ui.painter(), adj_r, Icon::Sliders, theme, adj_resp.hovered(), adj_resp.is_pointer_button_down_on(), app.show_video_adjust);

            if fs_resp.clicked() { app.toggle_fullscreen(ui.ctx()); }
            if sub_resp.clicked() { app.show_sub_panel = !app.show_sub_panel; if app.show_sub_panel { app.show_video_adjust = false; } }
            if adj_resp.clicked() { app.show_video_adjust = !app.show_video_adjust; if app.show_video_adjust { app.show_sub_panel = false; } }

            // Left-aligned aspect ratio dropdown (exact same vertical center `c_y` as transport!)
            let ar_rect = Rect::from_center_size(pos2(bar_r.left() + 56.0, c_y), vec2(78.0, CONTROL_H));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ar_rect), |ui| {
                egui::ComboBox::from_id_salt("vid_ar_cb")
                    .selected_text(app.settings.aspect_ratio.label())
                    .width(74.0)
                    .height(CONTROL_H)
                    .show_ui(ui, |ui| {
                        for ar in AspectRatioMode::ALL {
                            if ui.selectable_value(&mut app.settings.aspect_ratio, *ar, ar.label()).clicked() {
                                app.video.send(VideoCmd::SetAspectRatio(*ar));
                                app.save_settings_async();
                            }
                        }
                    });
            });

            // Floating Color Adjustments Drawer
            if app.show_video_adjust {
                let pr = Rect::from_min_size(pos2(stage_r.right() - 288.0, stage_r.top() + 16.0), vec2(272.0, 336.0));
                paint_glass_card(ui.painter(), pr, 8.0, theme, false);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(pr.shrink(16.0)), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Color Adjustments").font(poppins_semibold(14.0)).color(theme.text_primary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if circle_icon_btn(ui, Icon::Close, 26.0, theme, false, "Close").clicked() {
                                app.show_video_adjust = false;
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Enable").font(poppins(12.2)).color(theme.text_secondary));
                        if toggle_switch(ui, &mut app.settings.video_adjustments.enabled, theme).changed() {
                            app.video.send(VideoCmd::SetAdjustments(app.settings.video_adjustments.clone()));
                            app.save_settings_async();
                        }
                    });
                    let mut dirty = false;
                    dirty |= labeled_slider(ui, "Brightness", &mut app.settings.video_adjustments.brightness, -100.0..=100.0, "", theme);
                    dirty |= labeled_slider(ui, "Contrast", &mut app.settings.video_adjustments.contrast, -100.0..=100.0, "", theme);
                    dirty |= labeled_slider(ui, "Saturation", &mut app.settings.video_adjustments.saturation, -100.0..=100.0, "", theme);
                    dirty |= labeled_slider(ui, "Hue", &mut app.settings.video_adjustments.hue, -100.0..=100.0, "", theme);
                    dirty |= labeled_slider(ui, "Gamma", &mut app.settings.video_adjustments.gamma, -100.0..=100.0, "", theme);
                    if dirty {
                        app.video.send(VideoCmd::SetAdjustments(app.settings.video_adjustments.clone()));
                        app.save_settings_async();
                    }
                    ui.add_space(4.0);
                    if pill_button(ui, "Reset", Some(Icon::Refresh), theme, false, false).clicked() {
                        app.settings.video_adjustments.reset();
                        app.video.send(VideoCmd::SetAdjustments(app.settings.video_adjustments.clone()));
                        app.save_settings_async();
                    }
                });
            }

            // Floating Subtitles & Audio Tracks Drawer
            if app.show_sub_panel {
                let pr = Rect::from_min_size(pos2(stage_r.right() - 306.0, stage_r.top() + 16.0), vec2(290.0, 356.0));
                paint_glass_card(ui.painter(), pr, 8.0, theme, false);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(pr.shrink(16.0)), |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Subtitles & Audio").font(poppins_semibold(14.0)).color(theme.text_primary));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if circle_icon_btn(ui, Icon::Close, 26.0, theme, false, "Close").clicked() {
                                    app.show_sub_panel = false;
                                }
                            });
                        });
                        if pill_button(ui, "Load SRT / ASS / VTT", Some(Icon::Upload), theme, false, true).clicked() {
                            app.load_external_subtitle_dialog();
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Show Subtitles").font(poppins(12.2)).color(theme.text_secondary));
                            if toggle_switch(ui, &mut app.settings.subtitles.enabled, theme).changed() {
                                app.video.send(VideoCmd::SetSubtitleConfig(app.settings.subtitles.clone()));
                                app.save_settings_async();
                            }
                        });
                        let mut delay = app.settings.subtitles.delay_secs as f32;
                        if labeled_slider(ui, "Subtitle Delay", &mut delay, -10.0..=10.0, "s", theme) {
                            app.settings.subtitles.delay_secs = delay as f64;
                            app.video.send(VideoCmd::SetSubtitleConfig(app.settings.subtitles.clone()));
                            app.save_settings_async();
                        }
                        let mut sz = app.settings.subtitles.font_size as f32;
                        if labeled_slider(ui, "Font Size", &mut sz, 20.0..=84.0, "px", theme) {
                            app.settings.subtitles.font_size = sz.round() as u32;
                            app.video.send(VideoCmd::SetSubtitleConfig(app.settings.subtitles.clone()));
                            app.save_settings_async();
                        }
                        let mut pos_p = app.settings.subtitles.position_percent as f32;
                        if labeled_slider(ui, "Vertical Position", &mut pos_p, 15.0..=100.0, "%", theme) {
                            app.settings.subtitles.position_percent = pos_p.round() as u32;
                            app.video.send(VideoCmd::SetSubtitleConfig(app.settings.subtitles.clone()));
                            app.save_settings_async();
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("SUBTITLE TRACKS").font(poppins_semibold(10.5)).color(theme.text_muted));
                        if ui.button("Disable Subtitles").clicked() { app.video.send(VideoCmd::SetSubTrack(None)); }
                        for t in app.active_props.sub_tracks.clone() {
                            let lbl = format!("{} {} ({})", if t.selected { "•" } else { " " }, if t.title.is_empty() { format!("Track {}", t.id) } else { t.title }, t.lang);
                            if ui.button(lbl).clicked() { app.video.send(VideoCmd::SetSubTrack(Some(t.id))); }
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("AUDIO TRACKS").font(poppins_semibold(10.5)).color(theme.text_muted));
                        for t in app.active_props.audio_tracks.clone() {
                            let lbl = format!("{} {} ({} {})", if t.selected { "•" } else { " " }, if t.title.is_empty() { format!("Audio {}", t.id) } else { t.title }, t.lang, t.codec);
                            if ui.button(lbl).clicked() { app.video.send(VideoCmd::SetAudioTrack(t.id)); }
                        }
                    });
                });
            }
        }

        if fullscreen {
            return;
        }
        ui.add_space(16.0);
    }

    // Unified Video Library Header & Toolbar (exact CONTROL_H alignment!)
    let hw = ui.available_width();
    let (hr, _) = ui.allocate_exact_size(vec2(hw, CONTROL_H + 8.0), Sense::hover());
    let tg = ui.painter().layout_no_wrap("Video".into(), poppins_semibold(24.0), theme.text_primary);
    ui.painter().galley(pos2(hr.left(), hr.center().y - tg.size().y * 0.5), tg, theme.text_primary);

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(pos2(hr.left() + 140.0, hr.top()), hr.max))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if circle_icon_btn(ui, Icon::List, CONTROL_H, theme, app.settings.video_view_mode == ViewMode::List, "Details View").clicked() {
                app.settings.video_view_mode = ViewMode::List;
                app.save_settings_async();
            }
            if circle_icon_btn(ui, Icon::Grid, CONTROL_H, theme, app.settings.video_view_mode == ViewMode::Grid, "Grid View").clicked() {
                app.settings.video_view_mode = ViewMode::Grid;
                app.save_settings_async();
            }
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("video_sort")
                .selected_text(app.settings.sort_by.label())
                .height(CONTROL_H)
                .show_ui(ui, |ui| {
                    for s in [SortBy::Name, SortBy::DateAdded, SortBy::ModifiedDate, SortBy::Duration, SortBy::FileType] {
                        if ui.selectable_value(&mut app.settings.sort_by, s, s.label()).clicked() {
                            app.save_settings_async();
                        }
                    }
                });
            ui.add_sized(
                vec2(200.0, CONTROL_H),
                egui::TextEdit::singleline(&mut app.search_query)
                    .hint_text("Search videos...")
                    .vertical_align(egui::Align::Center),
            );
        },
    );

    ui.add_space(12.0);

    let items = app.filtered_media(MediaType::Video);
    if items.is_empty() {
        empty_state(
            ui,
            Icon::Video,
            "No videos yet",
            "Use File > Add Folder or Open File to add MP4, MKV, AVI, MOV, WMV, WebM, FLV, or TS files.",
            theme,
        );
        return;
    }

    let mut play_id: Option<i64> = None;
    let cur_id = cur_video.as_ref().map(|m| m.id);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.settings.video_view_mode == ViewMode::Grid {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                for item in &items {
                    let w = 224.0;
                    let thumb_h = 126.0;
                    let h = thumb_h + 56.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    let is_cur = Some(item.id) == cur_id;
                    paint_glass_card(ui.painter(), r, 6.0, theme, resp.hovered() || is_cur);
                    let tr = Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 8.0), vec2(w - 16.0, thumb_h));
                    let tex = app.get_artwork_tex(item, ui.ctx());
                    draw_artwork(ui.painter(), tr, 4.0, tex.as_ref(), item.accent_rgb, true, theme);
                    if resp.hovered() {
                        ui.painter().circle_filled(tr.center(), 20.0, theme.accent);
                        draw_icon(ui.painter(), pos2(tr.center().x + 2.0, tr.center().y), 18.0, Icon::Play, theme.accent_text);
                    }
                    if item.duration_secs > 0.0 {
                        let badge = format_time(item.duration_secs);
                        let bg_g = ui.painter().layout_no_wrap(badge, poppins_medium(10.0), Color32::WHITE);
                        let br = Rect::from_min_size(pos2(tr.right() - bg_g.size().x - 14.0, tr.bottom() - 22.0), vec2(bg_g.size().x + 10.0, 17.0));
                        ui.painter().rect_filled(br, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 0, 0, 185));
                        ui.painter().galley(pos2(br.center().x - bg_g.size().x * 0.5, br.center().y - bg_g.size().y * 0.5), bg_g, Color32::WHITE);
                    }
                    if item.duration_secs > 5.0 && item.resume_pos > 1.0 {
                        let frac = (item.resume_pos / item.duration_secs).clamp(0.0, 1.0) as f32;
                        let bg = Rect::from_min_max(pos2(tr.left(), tr.bottom() - 3.5), pos2(tr.right(), tr.bottom()));
                        ui.painter().rect_filled(bg, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
                        ui.painter().rect_filled(Rect::from_min_size(bg.min, vec2(bg.width() * frac, 3.5)), CornerRadius::ZERO, theme.accent);
                    }
                    let mc = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + 10.0, tr.bottom() + 2.0), pos2(r.right() - 10.0, r.bottom() - 4.0)));
                    let tg = mc.layout_no_wrap(item.display_title().to_string(), poppins_medium(12.2), if is_cur { theme.accent } else { theme.text_primary });
                    let meta = format!("{} · {}", item.format, format_size(item.file_size));
                    let mg = mc.layout_no_wrap(meta, poppins(10.8), theme.text_muted);
                    mc.galley(pos2(r.left() + 10.0, tr.bottom() + 8.0), tg, if is_cur { theme.accent } else { theme.text_primary });
                    mc.galley(pos2(r.left() + 10.0, tr.bottom() + 26.0), mg, theme.text_muted);
                    if resp.clicked() { play_id = Some(item.id); }
                }
            });
        } else {
            // Explorer-style Details view
            let cw = ui.available_width();
            let (hr, _) = ui.allocate_exact_size(vec2(cw, 28.0), Sense::hover());
            let p = ui.painter();
            p.text(pos2(hr.left() + 80.0, hr.center().y), Align2::LEFT_CENTER, "Name", poppins_medium(11.2), theme.text_muted);
            p.text(pos2(hr.right() - 160.0, hr.center().y), Align2::RIGHT_CENTER, "Format", poppins_medium(11.2), theme.text_muted);
            p.text(pos2(hr.right() - 88.0, hr.center().y), Align2::RIGHT_CENTER, "Size", poppins_medium(11.2), theme.text_muted);
            p.text(pos2(hr.right() - 14.0, hr.center().y), Align2::RIGHT_CENTER, "Length", poppins_medium(11.2), theme.text_muted);
            p.line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0_f32, theme.divider));

            for item in &items {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, 48.0), Sense::click());
                if Some(item.id) == cur_id {
                    ui.painter().rect_filled(r, CornerRadius::same(4), theme.accent_soft);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(4), theme.glass_fill_hover);
                }
                let tr = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 18.0), vec2(60.0, 36.0));
                let tex = app.get_artwork_tex(item, ui.ctx());
                draw_artwork(ui.painter(), tr, 4.0, tex.as_ref(), item.accent_rgb, true, theme);
                let cy = r.center().y;
                let mc = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left() + 80.0, r.top()), pos2(r.right() - 210.0, r.bottom())));
                mc.text(pos2(r.left() + 80.0, cy), Align2::LEFT_CENTER, item.display_title(), poppins_medium(12.4), theme.text_primary);
                ui.painter().text(pos2(r.right() - 160.0, cy), Align2::RIGHT_CENTER, &item.format, poppins(11.5), theme.text_muted);
                ui.painter().text(pos2(r.right() - 88.0, cy), Align2::RIGHT_CENTER, format_size(item.file_size), poppins(11.5), theme.text_muted);
                ui.painter().text(pos2(r.right() - 14.0, cy), Align2::RIGHT_CENTER, format_time(item.duration_secs), poppins(11.8), theme.text_secondary);
                if resp.clicked() { play_id = Some(item.id); }
            }
        }
    });
    if let Some(id) = play_id {
        app.play_media_by_id(id);
    }
}

fn fit_rect(container: Rect, src_w: f32, src_h: f32) -> Rect {
    if src_w <= 0.0 || src_h <= 0.0 {
        return container;
    }
    let sr = src_w / src_h;
    let cr = container.width() / container.height().max(1.0);
    let (w, h) = if sr > cr {
        (container.width(), container.width() / sr)
    } else {
        (container.height() * sr, container.height())
    };
    Rect::from_center_size(container.center(), vec2(w, h))
}
