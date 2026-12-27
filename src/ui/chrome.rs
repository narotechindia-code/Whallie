//! Authentic Windows 11 Notepad menu bar, NavigationView sidebar, and
//! mathematically centered Windows 11 Media Player bottom transport bar.

use crate::app::{MenuAction, WhallieApp};
use crate::icons::{draw_icon, Icon};
use crate::models::{format_time, AppSection, PlaybackStatus, RepeatMode};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme};
use crate::ui::{draw_artwork, paint_icon_btn_at, paint_play_btn_at, scrub_bar_at};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};

pub fn draw_top_bar(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.bg_deep);
    ui.painter().line_segment(
        [pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)],
        Stroke::new(1.0_f32, theme.divider),
    );

    let mut action: Option<MenuAction> = None;

    ui.horizontal_centered(|ui| {
        ui.add_space(8.0);

        ui.scope(|ui| {
            let ws = ui.spacing_mut();
            ws.button_padding = vec2(10.0, 4.0);
            ws.item_spacing.x = 2.0;
            ws.interact_size.y = 26.0;
            let vis = ui.visuals_mut();
            vis.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            vis.widgets.inactive.bg_fill = Color32::TRANSPARENT;
            vis.widgets.inactive.bg_stroke = Stroke::NONE;
            vis.widgets.hovered.bg_fill = theme.glass_fill_hover;
            vis.widgets.hovered.weak_bg_fill = theme.glass_fill_hover;
            vis.widgets.hovered.bg_stroke = Stroke::NONE;
            vis.widgets.open.bg_fill = theme.glass_fill_hover;
            vis.widgets.open.bg_stroke = Stroke::NONE;

            let m = |label: &str| {
                egui::RichText::new(label).font(poppins(13.2)).color(theme.text_primary)
            };

            ui.menu_button(m("File"), |ui| {
                ui.set_min_width(220.0);
                if ui.button("Open File...   Ctrl+O").clicked() { action = Some(MenuAction::OpenFile); ui.close_menu(); }
                if ui.button("Open Multiple Files...").clicked() { action = Some(MenuAction::OpenMultipleFiles); ui.close_menu(); }
                if ui.button("Add Folder...   Ctrl+Shift+O").clicked() { action = Some(MenuAction::OpenFolder); ui.close_menu(); }
                if ui.button("Open Network Stream...   Ctrl+L").clicked() { action = Some(MenuAction::OpenStream); ui.close_menu(); }
                ui.separator();
                ui.menu_button("Recent Media", |ui| {
                    let recents = app.recent_media(8);
                    if recents.is_empty() {
                        ui.label("No recent media");
                    } else {
                        for item in recents {
                            if ui.button(item.display_title()).clicked() {
                                action = Some(MenuAction::PlayItem(item.id));
                                ui.close_menu();
                            }
                        }
                    }
                });
                ui.separator();
                if ui.button("Close Media").clicked() { action = Some(MenuAction::Stop); ui.close_menu(); }
                if ui.button("Exit   Ctrl+Q").clicked() { action = Some(MenuAction::Quit); ui.close_menu(); }
            });

            ui.menu_button(m("Playback"), |ui| {
                ui.set_min_width(208.0);
                if ui.button(if app.status == PlaybackStatus::Playing { "Pause   Space" } else { "Play   Space" }).clicked() {
                    action = Some(MenuAction::PlayPause); ui.close_menu();
                }
                if ui.button("Stop").clicked() { action = Some(MenuAction::Stop); ui.close_menu(); }
                if ui.button("Previous   Shift+Left").clicked() { action = Some(MenuAction::Prev); ui.close_menu(); }
                if ui.button("Next   Shift+Right").clicked() { action = Some(MenuAction::Next); ui.close_menu(); }
                ui.separator();
                if ui.button("Seek Backward 10s   Left").clicked() { action = Some(MenuAction::SeekRel(-10.0)); ui.close_menu(); }
                if ui.button("Seek Forward 10s   Right").clicked() { action = Some(MenuAction::SeekRel(10.0)); ui.close_menu(); }
                ui.separator();
                ui.menu_button("Playback Speed", |ui| {
                    for spd in [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
                        let lbl = if (app.settings.speed - spd).abs() < 0.01 { format!("• {:.2}×", spd) } else { format!("{:.2}×", spd) };
                        if ui.button(lbl).clicked() { action = Some(MenuAction::SetSpeed(spd)); ui.close_menu(); }
                    }
                });
                if ui.button(if app.settings.shuffle { "Shuffle: On" } else { "Shuffle: Off" }).clicked() {
                    action = Some(MenuAction::ToggleShuffle); ui.close_menu();
                }
                if ui.button(format!("Repeat: {}", app.settings.repeat.label())).clicked() {
                    action = Some(MenuAction::CycleRepeat); ui.close_menu();
                }
            });

            ui.menu_button(m("Audio"), |ui| {
                ui.set_min_width(214.0);
                if ui.button(if app.settings.muted { "Unmute   M" } else { "Mute   M" }).clicked() {
                    action = Some(MenuAction::ToggleMute); ui.close_menu();
                }
                if ui.button("Equalizer...   Ctrl+E").clicked() { action = Some(MenuAction::OpenEqualizer); ui.close_menu(); }
                if ui.button("Ambience Mode   A").clicked() { action = Some(MenuAction::ToggleAmbienceCombined); ui.close_menu(); }
                if ui.button("Ambience Stage...").clicked() { action = Some(MenuAction::ToggleAmbienceOverlay); ui.close_menu(); }
                ui.separator();
                ui.menu_button("Output Device", |ui| {
                    if ui.button(if app.settings.output_device.is_empty() { "• System Default" } else { "System Default" }).clicked() {
                        action = Some(MenuAction::SetOutputDevice(String::new())); ui.close_menu();
                    }
                    for dev in app.audio_devices.clone() {
                        let lbl = if app.settings.output_device == dev { format!("• {}", dev) } else { dev.clone() };
                        if ui.button(lbl).clicked() { action = Some(MenuAction::SetOutputDevice(dev)); ui.close_menu(); }
                    }
                });
                if !app.active_props.audio_tracks.is_empty() {
                    ui.menu_button("Audio Track", |ui| {
                        for t in app.active_props.audio_tracks.clone() {
                            let name = format!("{} {} {}", if t.selected { "•" } else { "" }, if t.title.is_empty() { format!("Track {}", t.id) } else { t.title }, t.lang);
                            if ui.button(name).clicked() { action = Some(MenuAction::SelectAudioTrack(t.id)); ui.close_menu(); }
                        }
                    });
                }
            });

            ui.menu_button(m("Video"), |ui| {
                ui.set_min_width(208.0);
                if ui.button("Toggle Fullscreen   F").clicked() { action = Some(MenuAction::ToggleFullscreen); ui.close_menu(); }
                if ui.button("Rotate 90°   R").clicked() { action = Some(MenuAction::RotateVideo); ui.close_menu(); }
                if ui.button("Flip Horizontal").clicked() { action = Some(MenuAction::ToggleFlipH); ui.close_menu(); }
                if ui.button("Zoom In   Shift+Up").clicked() { action = Some(MenuAction::ZoomDelta(0.15)); ui.close_menu(); }
                if ui.button("Zoom Out   Shift+Down").clicked() { action = Some(MenuAction::ZoomDelta(-0.15)); ui.close_menu(); }
                ui.separator();
                if ui.button("Frame Step Forward").clicked() { app.video.send(crate::video_engine::VideoCmd::FrameStep); ui.close_menu(); }
                if ui.button("Frame Step Back").clicked() { app.video.send(crate::video_engine::VideoCmd::FrameBackStep); ui.close_menu(); }
                ui.separator();
                if ui.button("Color Adjustments").clicked() { action = Some(MenuAction::ToggleVideoAdjustPanel); ui.close_menu(); }
                if ui.button("Capture Screenshot   Ctrl+S").clicked() { action = Some(MenuAction::Screenshot); ui.close_menu(); }
            });

            ui.menu_button(m("Subtitles"), |ui| {
                ui.set_min_width(210.0);
                if ui.button("Load Subtitle File...").clicked() { action = Some(MenuAction::LoadExternalSub); ui.close_menu(); }
                if ui.button("Subtitle Settings").clicked() { action = Some(MenuAction::ToggleSubPanel); ui.close_menu(); }
                ui.separator();
                if ui.button("Disable Subtitles").clicked() { action = Some(MenuAction::SelectSubTrack(None)); ui.close_menu(); }
                for t in app.active_props.sub_tracks.clone() {
                    let lbl = format!("{} {} {}", if t.selected { "•" } else { "" }, if t.title.is_empty() { format!("Subtitle {}", t.id) } else { t.title }, t.lang);
                    if ui.button(lbl).clicked() { action = Some(MenuAction::SelectSubTrack(Some(t.id))); ui.close_menu(); }
                }
            });

            ui.menu_button(m("View"), |ui| {
                ui.set_min_width(196.0);
                if ui.button("Aurora Visualizer   V").clicked() { action = Some(MenuAction::ToggleVisualizer); ui.close_menu(); }
                if ui.button("Wave Adjuster...").clicked() { action = Some(MenuAction::OpenWaveAdjuster); ui.close_menu(); }
                if ui.button("Ambience Stage...").clicked() { action = Some(MenuAction::ToggleAmbienceOverlay); ui.close_menu(); }
                ui.separator();
                if ui.button("Toggle Fullscreen   F").clicked() { action = Some(MenuAction::ToggleFullscreen); ui.close_menu(); }
            });

            ui.menu_button(m("Tools"), |ui| {
                ui.set_min_width(196.0);
                if ui.button("Media Information   Ctrl+I").clicked() { action = Some(MenuAction::OpenMediaInfo); ui.close_menu(); }
                if ui.button("Equalizer...   Ctrl+E").clicked() { action = Some(MenuAction::OpenEqualizer); ui.close_menu(); }
                if ui.button("Diagnostics...").clicked() { action = Some(MenuAction::OpenDiagnostics); ui.close_menu(); }
                ui.separator();
                if ui.button("Settings").clicked() { action = Some(MenuAction::Navigate(AppSection::Settings)); ui.close_menu(); }
            });

            ui.menu_button(m("Help"), |ui| {
                ui.set_min_width(190.0);
                if ui.button("Keyboard Shortcuts").clicked() { action = Some(MenuAction::OpenShortcuts); ui.close_menu(); }
                if ui.button("About Whallie").clicked() { action = Some(MenuAction::OpenAbout); ui.close_menu(); }
            });
        });

        if app.scanning {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new(format!("Scanning... {} files", app.scan_count)).font(poppins(11.5)).color(theme.text_muted));
            });
        }
    });

    if let Some(a) = action {
        app.dispatch_menu_action(a, ui.ctx());
    }
}

pub fn draw_sidebar(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.bg_deep);
    ui.painter().line_segment(
        [pos2(rect.right() - 0.5, rect.top()), pos2(rect.right() - 0.5, rect.bottom())],
        Stroke::new(1.0_f32, theme.divider),
    );

    let pad_x = 8.0;
    let item_w = rect.width() - pad_x * 2.0;
    let item_h = 40.0;
    let mut y = rect.top() + 10.0;

    let main_items = [
        (AppSection::Home, "Home", Icon::Home),
        (AppSection::Music, "Music", Icon::Music),
        (AppSection::Video, "Video", Icon::Video),
        (AppSection::Playlists, "Playlists", Icon::Playlist),
    ];

    for (sec, label, icon) in main_items {
        let r = Rect::from_min_size(pos2(rect.left() + pad_x, y), vec2(item_w, item_h));
        draw_nav_row(app, ui, r, sec, label, icon, theme);
        y += item_h + 2.0;
    }

    // Bottom hairline divider + pinned Settings (classic Windows 11 NavigationView)
    let settings_r = Rect::from_min_size(
        pos2(rect.left() + pad_x, rect.bottom() - item_h - 10.0),
        vec2(item_w, item_h),
    );
    ui.painter().line_segment(
        [pos2(rect.left() + 14.0, settings_r.top() - 7.0), pos2(rect.right() - 14.0, settings_r.top() - 7.0)],
        Stroke::new(1.0_f32, theme.divider),
    );
    draw_nav_row(app, ui, settings_r, AppSection::Settings, "Settings", Icon::Settings, theme);
}

fn draw_nav_row(
    app: &mut WhallieApp,
    ui: &mut Ui,
    r: Rect,
    sec: AppSection,
    label: &str,
    icon: Icon,
    theme: &WhallieTheme,
) {
    let active = app.section == sec;
    let resp = ui.interact(r, ui.make_persistent_id(format!("nav_{}", label)), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter();

    if active {
        p.rect_filled(r, CornerRadius::same(4), theme.glass_fill_hover);
        p.rect_filled(
            Rect::from_center_size(pos2(r.left() + 2.5, r.center().y), vec2(3.0, 16.0)),
            CornerRadius::same(2),
            theme.accent,
        );
    } else if hov {
        p.rect_filled(r, CornerRadius::same(4), theme.chip_fill);
    }

    let fg = if active || hov { theme.text_primary } else { theme.text_secondary };
    draw_icon(p, pos2(r.left() + 22.0, r.center().y), 16.0, icon, if active { theme.accent } else { fg });
    let g = p.layout_no_wrap(label.to_string(), if active { poppins_medium(13.0) } else { poppins(13.0) }, fg);
    p.galley(pos2(r.left() + 42.0, r.center().y - g.size().y * 0.5), g, fg);

    if resp.clicked() {
        app.section = sec;
    }
}

/// Pixel-perfect, mathematically centered 3-zone Windows 11 Media Player bottom bar.
pub fn draw_bottom_player_bar(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let bar = ui.max_rect();
    let p = ui.painter();
    p.rect_filled(bar, CornerRadius::ZERO, theme.glass_fill_strong);
    p.line_segment([pos2(bar.left(), bar.top() + 0.5), pos2(bar.right(), bar.top() + 0.5)], Stroke::new(1.0_f32, theme.divider));

    let cy = bar.center().y;
    let cx = bar.center().x;

    // ==== 1. LEFT ZONE: Artwork + Track Metadata ====
    let art_sz = 48.0;
    let art_r = Rect::from_min_size(pos2(bar.left() + 16.0, cy - art_sz * 0.5), vec2(art_sz, art_sz));
    let art_resp = ui.interact(art_r, egui::Id::new("bottom_art_btn"), Sense::click());
    let cur = app.current_media.clone();
    let tex = cur.as_ref().and_then(|m| app.get_artwork_tex(m, ui.ctx()));
    draw_artwork(
        ui.painter(),
        art_r,
        4.0,
        tex.as_ref(),
        None,
        cur.as_ref().map(|m| m.media_type == crate::models::MediaType::Video).unwrap_or(false),
        theme,
    );
    if art_resp.clicked() {
        if let Some(ref m) = cur {
            app.section = if m.media_type == crate::models::MediaType::Video {
                AppSection::Video
            } else {
                AppSection::Music
            };
        }
    }

    let text_left = art_r.right() + 12.0;
    let center_half_w = (bar.width() * 0.24).clamp(180.0, 270.0);
    let max_text_w = (cx - center_half_w - 20.0 - text_left).max(80.0);
    let title = cur.as_ref().map(|m| m.display_title().to_string()).unwrap_or_else(|| "Nothing Playing".into());
    let sub = cur.as_ref().map(|m| m.display_artist().to_string()).unwrap_or_default();

    let clip_p = ui.painter().with_clip_rect(Rect::from_min_max(pos2(text_left, bar.top()), pos2(text_left + max_text_w, bar.bottom())));
    if sub.is_empty() {
        let gt = clip_p.layout_no_wrap(title, poppins_semibold(12.8), theme.text_primary);
        clip_p.galley(pos2(text_left, cy - gt.size().y * 0.5), gt, theme.text_primary);
    } else {
        let gt = clip_p.layout_no_wrap(title, poppins_semibold(12.8), theme.text_primary);
        let gs = clip_p.layout_no_wrap(sub, poppins(11.2), theme.text_muted);
        let total_h = gt.size().y + 1.0 + gs.size().y;
        let top_y = cy - total_h * 0.5;
        clip_p.galley(pos2(text_left, top_y), gt, theme.text_primary);
        clip_p.galley(pos2(text_left, top_y + 19.0), gs, theme.text_muted);
    }

    // ==== 2. CENTER ZONE: DEAD CENTER at `bar.center().x` ====
    let row1_y = bar.top() + 30.0;
    let btn_sz = 36.0;
    let play_sz = 42.0;
    let gap = 8.0;

    let shuffle_r = Rect::from_center_size(pos2(cx - play_sz * 0.5 - gap - btn_sz - gap - btn_sz * 0.5, row1_y), vec2(btn_sz, btn_sz));
    let prev_r = Rect::from_center_size(pos2(cx - play_sz * 0.5 - gap - btn_sz * 0.5, row1_y), vec2(btn_sz, btn_sz));
    let play_r = Rect::from_center_size(pos2(cx, row1_y), vec2(play_sz, play_sz));
    let next_r = Rect::from_center_size(pos2(cx + play_sz * 0.5 + gap + btn_sz * 0.5, row1_y), vec2(btn_sz, btn_sz));
    let repeat_r = Rect::from_center_size(pos2(cx + play_sz * 0.5 + gap + btn_sz + gap + btn_sz * 0.5, row1_y), vec2(btn_sz, btn_sz));

    let sh_resp = ui.interact(shuffle_r, egui::Id::new("bt_shuf"), Sense::click());
    let pr_resp = ui.interact(prev_r, egui::Id::new("bt_prev"), Sense::click());
    let pl_resp = ui.interact(play_r, egui::Id::new("bt_play"), Sense::click());
    let nx_resp = ui.interact(next_r, egui::Id::new("bt_next"), Sense::click());
    let rp_resp = ui.interact(repeat_r, egui::Id::new("bt_rep"), Sense::click());

    paint_icon_btn_at(ui.painter(), shuffle_r, Icon::Shuffle, theme, sh_resp.hovered(), sh_resp.is_pointer_button_down_on(), app.settings.shuffle);
    paint_icon_btn_at(ui.painter(), prev_r, Icon::Prev, theme, pr_resp.hovered(), pr_resp.is_pointer_button_down_on(), false);
    paint_play_btn_at(ui.painter(), play_r, app.status == PlaybackStatus::Playing, theme, pl_resp.hovered(), pl_resp.is_pointer_button_down_on());
    paint_icon_btn_at(ui.painter(), next_r, Icon::Next, theme, nx_resp.hovered(), nx_resp.is_pointer_button_down_on(), false);
    let rep_ic = if app.settings.repeat == RepeatMode::One { Icon::RepeatOne } else { Icon::Repeat };
    paint_icon_btn_at(ui.painter(), repeat_r, rep_ic, theme, rp_resp.hovered(), rp_resp.is_pointer_button_down_on(), app.settings.repeat != RepeatMode::Off);

    if sh_resp.clicked() { app.toggle_shuffle(); }
    if pr_resp.clicked() { app.prev_track(); }
    if pl_resp.clicked() { app.toggle_play_pause(); }
    if nx_resp.clicked() { app.next_track(); }
    if rp_resp.clicked() { app.cycle_repeat(); }

    // Seek timeline row — mathematically centered directly beneath transport buttons
    let row2_y = bar.top() + 68.0;
    let seek_total_w = (bar.width() * 0.40).clamp(280.0, 500.0);
    let time_w = 40.0;
    let dur = app.duration_secs.max(0.0);
    let pos = app.position_secs.clamp(0.0, dur.max(app.position_secs));

    let pos_text_pos = pos2(cx - seek_total_w * 0.5 + time_w - 6.0, row2_y);
    let dur_text_pos = pos2(cx + seek_total_w * 0.5 - time_w + 6.0, row2_y);
    ui.painter().text(pos_text_pos, Align2::RIGHT_CENTER, format_time(pos), poppins(11.0), theme.text_muted);
    ui.painter().text(dur_text_pos, Align2::LEFT_CENTER, format_time(dur), poppins(11.0), theme.text_muted);

    let seek_r = Rect::from_center_size(pos2(cx, row2_y), vec2(seek_total_w - time_w * 2.0, 18.0));
    let frac = if dur > 0.01 { (pos / dur) as f32 } else { 0.0 };
    if let Some(f) = scrub_bar_at(ui, seek_r, egui::Id::new("bt_seek"), frac, theme) {
        app.seek_abs(f as f64 * dur);
    }

    // ==== 3. RIGHT ZONE: Queue + Mute + Volume (vertically centered at `cy`) ====
    let vol_w = 96.0;
    let vol_r = Rect::from_center_size(pos2(bar.right() - 18.0 - vol_w * 0.5, cy), vec2(vol_w, 18.0));
    if let Some(nv) = scrub_bar_at(ui, vol_r, egui::Id::new("bt_vol"), (app.settings.volume / 1.0).clamp(0.0, 1.0), theme) {
        app.set_volume(nv);
    }

    let mute_r = Rect::from_center_size(pos2(vol_r.left() - 24.0, cy), vec2(36.0, 36.0));
    let queue_r = Rect::from_center_size(pos2(mute_r.left() - 40.0, cy), vec2(36.0, 36.0));

    let mute_resp = ui.interact(mute_r, egui::Id::new("bt_mute"), Sense::click()).on_hover_text("Mute (M)");
    let queue_resp = ui.interact(queue_r, egui::Id::new("bt_queue"), Sense::click()).on_hover_text("Play Queue");

    let vol_ic = if app.settings.muted || app.settings.volume < 0.01 { Icon::Mute } else { Icon::Volume };
    paint_icon_btn_at(ui.painter(), mute_r, vol_ic, theme, mute_resp.hovered(), mute_resp.is_pointer_button_down_on(), app.settings.muted);
    paint_icon_btn_at(ui.painter(), queue_r, Icon::Queue, theme, queue_resp.hovered(), queue_resp.is_pointer_button_down_on(), app.section == AppSection::Playlists);

    if mute_resp.clicked() { app.toggle_mute(); }
    if queue_resp.clicked() { app.section = AppSection::Playlists; }
}
