//! Glossy floating utility dialogs: Equalizer, Wave Adjuster, Open Stream,
//! Media Info, Shortcuts Reference, Diagnostics, and About.

use crate::app::WhallieApp;
use crate::config::{APP_DEVELOPER, APP_NAME, APP_VERSION};
use crate::icons::Icon;
use crate::models::{
    format_size, format_time, is_stream_url, AuroraPalette, FftTapPoint, VisualizerStyle, EQ_LABELS,
};
use crate::shortcuts::ShortcutAction;
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme};
use crate::ui::{circle_icon_btn, labeled_slider, paint_glass_card, pill_button, toggle_switch};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense};

pub fn draw_dialogs(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    if app.show_equalizer {
        draw_equalizer_window(app, ctx, theme);
    }
    if app.show_wave_adjuster {
        draw_wave_adjuster(app, ctx, theme);
    }
    if app.show_open_stream {
        draw_open_stream(app, ctx, theme);
    }
    if app.show_media_info {
        draw_media_info(app, ctx, theme);
    }
    if app.show_shortcuts_modal {
        draw_shortcuts_modal(app, ctx, theme);
    }
    if app.show_diagnostics {
        draw_diagnostics(app, ctx, theme);
    }
    if app.show_about {
        draw_about(app, ctx, theme);
    }
}

fn draw_equalizer_window(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Audio Equalizer")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(580.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .frame(crate::ui::glass_frame(theme, 8.0, 18.0, true))
        .show(ctx, |ui| {
            ui.set_width(544.0);
            let mut dirty = false;

            // Top row: Enable toggle + Preset ComboBox + Reset
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Enable 10-Band EQ").font(poppins_medium(12.8)).color(theme.text_primary));
                dirty |= toggle_switch(ui, &mut app.settings.equalizer.enabled, theme).changed();
                ui.add_space(12.0);
                let presets = app.eq_presets.clone();
                egui::ComboBox::from_id_salt("eq_preset_dd")
                    .selected_text(&app.settings.equalizer.preset_name)
                    .height(crate::theme::CONTROL_H)
                    .show_ui(ui, |ui| {
                        for p in &presets {
                            if ui.selectable_label(app.settings.equalizer.preset_name == p.name, &p.name).clicked() {
                                app.settings.equalizer.preset_name = p.name.clone();
                                app.settings.equalizer.preamp_db = p.preamp_db;
                                app.settings.equalizer.bands_db = p.bands_db;
                                app.settings.equalizer.enabled = true;
                                dirty = true;
                            }
                        }
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, "Reset", Some(Icon::Refresh), theme, false, false).clicked() {
                        app.settings.equalizer.preset_name = "Flat".into();
                        app.settings.equalizer.preamp_db = 0.0;
                        app.settings.equalizer.bands_db = [0.0; 10];
                        dirty = true;
                    }
                });
            });

            ui.add_space(10.0);
            dirty |= labeled_slider(ui, "Preamp", &mut app.settings.equalizer.preamp_db, -12.0..=12.0, " dB", theme);
            ui.add_space(12.0);

            // Pixel-perfect 10-column vertical EQ sliders (zero stair-stepping!)
            let (eq_rect, _) = ui.allocate_exact_size(vec2(544.0, 178.0), Sense::hover());
            let col_w = eq_rect.width() / 10.0;
            let track_top = eq_rect.top() + 24.0;
            let track_bot = eq_rect.bottom() - 26.0;
            let track_h = track_bot - track_top;

            // Subtle -12 / 0 / +12 guide lines
            for frac in [0.0_f32, 0.5_f32, 1.0_f32] {
                let y = track_top + track_h * frac;
                ui.painter().line_segment(
                    [pos2(eq_rect.left() + 8.0, y), pos2(eq_rect.right() - 8.0, y)],
                    egui::Stroke::new(1.0_f32, theme.divider),
                );
            }

            for i in 0..10 {
                let cx = eq_rect.left() + (i as f32 + 0.5) * col_w;
                let val = app.settings.equalizer.bands_db[i].clamp(-12.0, 12.0);
                let norm = (val + 12.0) / 24.0; // 0 bottom .. 1 top
                let knob_y = track_bot - norm * track_h;

                // Top dB readout
                ui.painter().text(
                    pos2(cx, eq_rect.top() + 8.0),
                    Align2::CENTER_CENTER,
                    format!("{:+.1}", val),
                    poppins(10.2),
                    theme.text_muted,
                );

                // Interactive hit box for slider column
                let hit_r = Rect::from_min_max(pos2(cx - col_w * 0.44, track_top - 6.0), pos2(cx + col_w * 0.44, track_bot + 6.0));
                let resp = ui.interact(hit_r, egui::Id::new(("eq_band", i)), Sense::click_and_drag());
                if (resp.clicked() || resp.dragged()) && track_h > 1.0 {
                    if let Some(pt) = resp.interact_pointer_pos() {
                        let new_norm = ((track_bot - pt.y) / track_h).clamp(0.0, 1.0);
                        app.settings.equalizer.bands_db[i] = (new_norm * 24.0 - 12.0).clamp(-12.0, 12.0);
                        app.settings.equalizer.preset_name = "Custom".into();
                        dirty = true;
                    }
                }

                // Track background + active center-to-value bar
                let zero_y = track_top + track_h * 0.5;
                ui.painter().rect_filled(
                    Rect::from_center_size(pos2(cx, zero_y), vec2(4.0, track_h)),
                    egui::CornerRadius::same(2),
                    theme.track_bg,
                );
                let seg_top = knob_y.min(zero_y);
                let seg_bot = knob_y.max(zero_y);
                if seg_bot - seg_top > 1.0 {
                    ui.painter().rect_filled(
                        Rect::from_min_max(pos2(cx - 2.0, seg_top), pos2(cx + 2.0, seg_bot)),
                        egui::CornerRadius::same(2),
                        theme.accent,
                    );
                }

                // WinUI 3 slider thumb
                let r_outer = if resp.hovered() || resp.dragged() { 8.5 } else { 7.0 };
                ui.painter().circle_filled(pos2(cx, knob_y), r_outer, theme.glass_fill);
                ui.painter().circle_stroke(pos2(cx, knob_y), r_outer, egui::Stroke::new(1.0_f32, theme.control_bevel));
                ui.painter().circle_filled(pos2(cx, knob_y), if resp.hovered() { 4.8 } else { 3.5 }, theme.accent);

                // Bottom frequency label
                ui.painter().text(
                    pos2(cx, eq_rect.bottom() - 8.0),
                    Align2::CENTER_CENTER,
                    EQ_LABELS[i],
                    poppins_medium(11.0),
                    theme.text_secondary,
                );
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    vec2(230.0, crate::theme::CONTROL_H),
                    egui::TextEdit::singleline(&mut app.custom_eq_name)
                        .hint_text("Custom preset name...")
                        .vertical_align(egui::Align::Center),
                );
                if pill_button(ui, "Save Preset", Some(Icon::Check), theme, false, true).clicked() {
                    app.save_custom_eq_preset();
                }
                if app.settings.equalizer.preset_name != "Flat"
                    && app.eq_presets.iter().any(|p| !p.is_builtin && p.name == app.settings.equalizer.preset_name)
                {
                    if circle_icon_btn(ui, Icon::Trash, crate::theme::CONTROL_H, theme, false, "Delete Custom Preset").clicked() {
                        let name = app.settings.equalizer.preset_name.clone();
                        app.delete_custom_eq_preset(&name);
                    }
                }
            });

            if dirty {
                app.sync_dsp_params();
                app.save_settings_async();
            }
        });
    if !open {
        app.show_equalizer = false;
    }
}

fn draw_wave_adjuster(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Wave Adjuster — Aurora Visualizer")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .frame(crate::ui::glass_frame(theme, 20.0, 18.0, true))
        .show(ctx, |ui| {
            let mut dirty = false;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Enable Visualizer").font(poppins_medium(12.5)).color(theme.text_primary));
                dirty |= toggle_switch(ui, &mut app.settings.visualizer.enabled, theme).changed();
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new("STYLE").font(poppins_semibold(10.5)).color(theme.text_muted));
            ui.horizontal_wrapped(|ui| {
                for st in VisualizerStyle::ALL {
                    if pill_button(ui, st.label(), None, theme, app.settings.visualizer.style == *st, false).clicked() {
                        app.settings.visualizer.style = *st;
                        dirty = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new("PALETTE").font(poppins_semibold(10.5)).color(theme.text_muted));
            ui.horizontal_wrapped(|ui| {
                for pal in AuroraPalette::ALL {
                    if pill_button(ui, pal.label(), None, theme, app.settings.visualizer.palette == *pal, false).clicked() {
                        app.settings.visualizer.palette = *pal;
                        dirty = true;
                    }
                }
            });
            ui.add_space(6.0);
            dirty |= labeled_slider(ui, "Wave Intensity", &mut app.settings.visualizer.intensity, 0.2..=2.0, "", theme);
            dirty |= labeled_slider(ui, "Amplitude", &mut app.settings.visualizer.amplitude, 0.2..=2.5, "×", theme);
            dirty |= labeled_slider(ui, "Animation Speed", &mut app.settings.visualizer.speed, 0.2..=2.5, "×", theme);
            dirty |= labeled_slider(ui, "Frequency Sensitivity", &mut app.settings.visualizer.sensitivity, 0.4..=2.8, "×", theme);
            dirty |= labeled_slider(ui, "Brightness", &mut app.settings.visualizer.brightness, 0.3..=1.5, "", theme);
            let mut elems = app.settings.visualizer.element_count as f32;
            if labeled_slider(ui, "Element Count", &mut elems, 16.0..=64.0, "", theme) {
                app.settings.visualizer.element_count = elems.round() as u32;
                dirty = true;
            }
            dirty |= labeled_slider(ui, "Background Opacity", &mut app.settings.visualizer.background_opacity, 0.0..=1.0, "", theme);
            dirty |= labeled_slider(ui, "Smoothing", &mut app.settings.visualizer.smoothing, 0.15..=0.95, "", theme);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("FFT Analysis Tap").font(poppins(12.0)).color(theme.text_secondary));
                if pill_button(ui, "Post-DSP", None, theme, app.settings.visualizer.tap_point == FftTapPoint::PostDsp, false).clicked() {
                    app.settings.visualizer.tap_point = FftTapPoint::PostDsp;
                    dirty = true;
                }
                if pill_button(ui, "Pre-DSP", None, theme, app.settings.visualizer.tap_point == FftTapPoint::PreDsp, false).clicked() {
                    app.settings.visualizer.tap_point = FftTapPoint::PreDsp;
                    dirty = true;
                }
            });

            if dirty {
                app.sync_dsp_params();
                app.save_settings_async();
            }
        });
    if !open {
        app.show_wave_adjuster = false;
    }
}

fn draw_open_stream(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Open Network Stream")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .frame(crate::ui::glass_frame(theme, 20.0, 18.0, true))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Enter an HTTP, HTTPS, RTSP, RTMP, MMS, or UDP media URL:").font(poppins(12.5)).color(theme.text_secondary));
            ui.add_space(6.0);
            ui.add(egui::TextEdit::singleline(&mut app.stream_url_input).hint_text("https://example.com/stream.m3u8").desired_width(400.0));
            ui.add_space(10.0);
            let valid = is_stream_url(&app.stream_url_input);
            if !app.stream_url_input.trim().is_empty() && !valid {
                ui.label(egui::RichText::new("URL must start with http://, https://, rtsp://, rtmp://, mms://, or udp://").font(poppins(11.0)).color(theme.danger));
            }
            ui.horizontal(|ui| {
                if pill_button(ui, "Play Stream", Some(Icon::Play), theme, false, true).clicked() && valid {
                    let url = app.stream_url_input.trim().to_string();
                    app.open_stream_url(&url);
                    app.show_open_stream = false;
                }
                if pill_button(ui, "Cancel", None, theme, false, false).clicked() {
                    app.show_open_stream = false;
                }
            });
        });
    if !open {
        app.show_open_stream = false;
    }
}

fn draw_media_info(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Media Information")
        .open(&mut open)
        .collapsible(false)
        .default_width(460.0)
        .frame(crate::ui::glass_frame(theme, 20.0, 18.0, true))
        .show(ctx, |ui| {
            if let Some(ref m) = app.current_media {
                let p = &app.active_props;
                egui::Grid::new("media_info_grid").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                    let mut row = |k: &str, v: String| {
                        ui.label(egui::RichText::new(k).font(poppins_medium(12.0)).color(theme.text_muted));
                        ui.label(egui::RichText::new(v).font(poppins(12.0)).color(theme.text_primary));
                        ui.end_row();
                    };
                    row("Title", m.display_title().to_string());
                    row("Artist", m.display_artist().to_string());
                    row("Album", m.display_album().to_string());
                    row("Type", m.media_type.label().to_string());
                    row("Format", m.format.clone());
                    row("Duration", format_time(app.duration_secs.max(m.duration_secs)));
                    row("File Size", format_size(m.file_size));
                    if p.width > 0 && p.height > 0 {
                        row("Resolution", format!("{} × {} ({:.2} fps)", p.width, p.height, p.fps));
                    }
                    if !p.video_codec.is_empty() {
                        row("Video Codec", p.video_codec.clone());
                    }
                    if !p.audio_codec.is_empty() {
                        row("Audio Codec", p.audio_codec.clone());
                    }
                    if p.sample_rate > 0 {
                        row("Sample Rate", format!("{} Hz · {} ch", p.sample_rate, p.channels));
                    }
                    if !p.hwdec_current.is_empty() {
                        row("Hardware Decoder", p.hwdec_current.clone());
                    }
                    row("Path", m.path.clone());
                });
            } else {
                ui.label(egui::RichText::new("No media is currently loaded.").font(poppins(13.0)).color(theme.text_muted));
            }
        });
    if !open {
        app.show_media_info = false;
    }
}

fn draw_shortcuts_modal(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Keyboard & Numpad Shortcuts")
        .open(&mut open)
        .collapsible(false)
        .default_width(500.0)
        .frame(crate::ui::glass_frame(theme, 20.0, 18.0, true))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("These shortcuts operate while Whallie is focused (application-scoped, not global OS hooks).").font(poppins(11.5)).color(theme.text_muted));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                egui::Grid::new("sc_modal_grid").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                    for &act in ShortcutAction::ALL {
                        let key = app
                            .settings
                            .shortcuts
                            .bindings
                            .get(&act)
                            .map(|k| k.display())
                            .unwrap_or_else(|| "Unassigned".into());
                        ui.label(egui::RichText::new(act.label()).font(poppins(12.2)).color(theme.text_primary));
                        ui.label(egui::RichText::new(key).font(poppins_medium(12.0)).color(theme.accent));
                        ui.end_row();
                    }
                });
            });
            ui.add_space(8.0);
            if pill_button(ui, "Configure in Settings", Some(Icon::Settings), theme, false, true).clicked() {
                app.show_shortcuts_modal = false;
                app.section = crate::models::AppSection::Settings;
                app.settings_tab = crate::models::SettingsTab::Shortcuts;
            }
        });
    if !open {
        app.show_shortcuts_modal = false;
    }
}

fn draw_diagnostics(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("Diagnostics & Engine Log")
        .open(&mut open)
        .collapsible(false)
        .default_width(600.0)
        .frame(crate::ui::glass_frame(theme, 20.0, 18.0, true))
        .show(ctx, |ui| {
            let (mpv_st, audio_st, hwdec, last_err) = app.diag.summary();
            let (aud_n, vid_n, pl_n, hist_n) = app.db_stats;
            egui::Grid::new("diag_grid").num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
                ui.label("Edition"); ui.label(if app.paths.is_portable { "Portable" } else { "Installed" }); ui.end_row();
                ui.label("Data Dir"); ui.label(app.paths.data_dir.to_string_lossy().to_string()); ui.end_row();
                ui.label("Video Engine"); ui.label(mpv_st); ui.end_row();
                ui.label("Active HW Decode"); ui.label(hwdec); ui.end_row();
                ui.label("Audio Engine"); ui.label(audio_st); ui.end_row();
                ui.label("Library Index"); ui.label(format!("{} music · {} videos · {} playlists · {} plays", aud_n, vid_n, pl_n, hist_n)); ui.end_row();
                if let Some(e) = last_err {
                    ui.label("Last Error");
                    ui.label(egui::RichText::new(e).color(theme.danger));
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if pill_button(ui, "Clear Log", Some(Icon::Trash), theme, false, false).clicked() {
                    app.diag.clear();
                }
                if pill_button(ui, "Refresh Stats", Some(Icon::Refresh), theme, false, false).clicked() {
                    app.refresh_db_stats();
                }
                if pill_button(ui, "Open Data Folder", Some(Icon::Folder), theme, false, false).clicked() {
                    crate::win_integration::reveal_in_explorer(&app.paths.data_dir);
                }
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for entry in app.diag.entries().iter().rev() {
                    let c = match entry.level {
                        "ERROR" => theme.danger,
                        "WARN" => Color32::from_rgb(245, 185, 68),
                        _ => theme.text_secondary,
                    };
                    ui.label(
                        egui::RichText::new(format!("[{}] [{}] {}", entry.timestamp, entry.source, entry.message))
                            .font(poppins(11.0))
                            .color(c),
                    );
                }
            });
        });
    if !open {
        app.show_diagnostics = false;
    }
}

fn draw_about(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let mut open = true;
    egui::Window::new("About Whallie")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .frame(crate::ui::glass_frame(theme, 22.0, 22.0, true))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(ref tex) = app.icon_tex {
                    let (ir, _) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::hover());
                    ui.painter().image(tex.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(APP_NAME).font(poppins_semibold(26.0)).color(theme.text_primary));
                ui.label(egui::RichText::new(format!("Version {} · {}", APP_VERSION, APP_DEVELOPER)).font(poppins_medium(12.5)).color(theme.accent));
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Premium Windows 11 Music & Video Player\nBuilt natively in Rust with real-time Aurora visuals, stereo Ambience DSP, and dynamic libmpv / FFmpeg playback.").font(poppins(12.0)).color(theme.text_secondary));
                ui.add_space(10.0);
                let (card_r, _) = ui.allocate_exact_size(vec2(370.0, 110.0), Sense::hover());
                paint_glass_card(ui.painter(), card_r, 14.0, theme, false);
                ui.painter().text(pos2(card_r.left() + 14.0, card_r.top() + 18.0), Align2::LEFT_CENTER, "KEY THIRD-PARTY COMPONENTS", poppins_semibold(10.2), theme.text_muted);
                ui.painter().text(pos2(card_r.left() + 14.0, card_r.top() + 40.0), Align2::LEFT_CENTER, "• Typography: Poppins (SIL Open Font License 1.1)", poppins(11.2), theme.text_secondary);
                ui.painter().text(pos2(card_r.left() + 14.0, card_r.top() + 60.0), Align2::LEFT_CENTER, "• Video Engine: libmpv / FFmpeg (LGPL/GPL dynamically loaded)", poppins(11.2), theme.text_secondary);
                ui.painter().text(pos2(card_r.left() + 14.0, card_r.top() + 80.0), Align2::LEFT_CENTER, "• Audio/UI: eframe, egui, wgpu, symphonia, cpal, rustfft, rusqlite", poppins(11.2), theme.text_secondary);
            });
        });
    if !open {
        app.show_about = false;
    }
}
