//! Authentic Windows 11 Settings page using clean stacked SettingsCard rows.

use crate::app::WhallieApp;
use crate::config::{APP_DEVELOPER, APP_NAME, APP_VERSION};
use crate::icons::Icon;
use crate::models::{
    AccentChoice, AmbienceMode, AmbiencePresetKind, AspectRatioMode, AuroraPalette, FftTapPoint,
    HwAccelMode, RepeatMode, SettingsTab, ThemeMode, VideoFitMode, VisualizerStyle,
};
use crate::shortcuts::{ShortcutAction, ShortcutConfig, NUMPAD_KEYS};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme, CONTROL_H};
use crate::ui::{labeled_slider, pill_button, settings_card, toggle_switch};
use crate::video_engine::VideoCmd;
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Ui};

pub fn draw_settings(app: &mut WhallieApp, ui: &mut Ui, theme: &WhallieTheme) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let tab_w = 176.0;
    let gap = 20.0;
    let body_w = (total_w - tab_w - gap).max(280.0);

    // Unified Settings header
    let (hr, _) = ui.allocate_exact_size(vec2(total_w, CONTROL_H + 8.0), Sense::hover());
    let tg = ui.painter().layout_no_wrap("Settings".into(), poppins_semibold(24.0), theme.text_primary);
    ui.painter().galley(pos2(hr.left(), hr.center().y - tg.size().y * 0.5), tg, theme.text_primary);
    ui.add_space(12.0);

    let area_top = ui.cursor().min;
    let panel_h = (total_h - CONTROL_H - 24.0).max(220.0);
    let tab_rect = Rect::from_min_size(area_top, vec2(tab_w, panel_h));
    let body_rect = Rect::from_min_size(pos2(tab_rect.right() + gap, area_top.y), vec2(body_w, panel_h));

    // Left category rail
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(tab_rect), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for &tab in SettingsTab::ALL {
                let active = app.settings_tab == tab;
                let (tr, resp) = ui.allocate_exact_size(vec2(tab_w, 34.0), Sense::click());
                if active {
                    ui.painter().rect_filled(tr, CornerRadius::same(4), theme.glass_fill_hover);
                    ui.painter().rect_filled(
                        Rect::from_center_size(pos2(tr.left() + 2.5, tr.center().y), vec2(3.0, 14.0)),
                        CornerRadius::same(2),
                        theme.accent,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(tr, CornerRadius::same(4), theme.chip_fill);
                }
                let fg = if active || resp.hovered() { theme.text_primary } else { theme.text_secondary };
                ui.painter().text(
                    pos2(tr.left() + 14.0, tr.center().y),
                    Align2::LEFT_CENTER,
                    tab.label(),
                    if active { poppins_medium(12.8) } else { poppins(12.8) },
                    fg,
                );
                if resp.clicked() {
                    app.settings_tab = tab;
                }
            }
        });
    });

    // Right SettingsCard stack
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let mut dirty = false;
            match app.settings_tab {
                SettingsTab::Appearance => {
                    ui.label(egui::RichText::new("Appearance").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "App theme", Some("Select which theme Whallie displays (title bar syncs automatically)"), theme, |ui| {
                        // right_to_left renders last-added leftmost -> Light, Dark, System visually
                        for (m, lbl) in [(ThemeMode::System, "System"), (ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")] {
                            if pill_button(ui, lbl, None, theme, app.settings.theme_mode == m, false).clicked() {
                                app.settings.theme_mode = m;
                                dirty = true;
                            }
                        }
                    });
                    settings_card(ui, "Accent colour", Some("Highlight color for active controls, indicators, and progress"), theme, |ui| {
                        egui::ComboBox::from_id_salt("st_accent_cb")
                            .selected_text(app.settings.accent.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for &ac in AccentChoice::ALL {
                                    if ui.selectable_value(&mut app.settings.accent, ac, ac.label()).clicked() {
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "Typography", Some("Poppins (SIL OFL) embedded and applied uniformly across the entire app"), theme, |ui| {
                        ui.label(egui::RichText::new("Poppins").font(poppins_medium(12.5)).color(theme.text_secondary));
                    });
                }
                SettingsTab::Playback => {
                    ui.label(egui::RichText::new("Playback").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Default volume", None, theme, |ui| {
                        let mut v = app.settings.volume;
                        if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(true)).changed() {
                            app.set_volume(v);
                        }
                    });
                    settings_card(ui, "Playback speed", None, theme, |ui| {
                        let mut s = app.settings.speed;
                        if ui.add(egui::Slider::new(&mut s, 0.25..=2.5).suffix("×")).changed() {
                            app.set_speed(s);
                        }
                    });
                    settings_card(ui, "Resume playback position", Some("Continue tracks and videos where you left off"), theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.resume_playback, theme).changed();
                    });
                    settings_card(ui, "Autoplay next item", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.autoplay_next, theme).changed();
                    });
                    settings_card(ui, "Shuffle queue", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.shuffle, theme).changed();
                    });
                    settings_card(ui, "Restore last queue on startup", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.remember_queue, theme).changed();
                    });
                    settings_card(ui, "Repeat mode", None, theme, |ui| {
                        for m in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
                            if pill_button(ui, m.label(), None, theme, app.settings.repeat == m, false).clicked() {
                                app.settings.repeat = m;
                                dirty = true;
                            }
                        }
                    });
                }
                SettingsTab::Audio => {
                    ui.label(egui::RichText::new("Audio").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Output device", Some("Select active Windows WASAPI playback device"), theme, |ui| {
                        if pill_button(ui, "Refresh", Some(Icon::Refresh), theme, false, false).clicked() {
                            app.audio_devices = crate::audio_engine::list_output_devices();
                        }
                        let cur_lbl = if app.settings.output_device.is_empty() { "System Default".into() } else { app.settings.output_device.clone() };
                        egui::ComboBox::from_id_salt("settings_audio_dev")
                            .selected_text(cur_lbl)
                            .width(200.0)
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(app.settings.output_device.is_empty(), "System Default").clicked() {
                                    app.set_output_device(String::new());
                                }
                                for d in app.audio_devices.clone() {
                                    if ui.selectable_label(app.settings.output_device == d, &d).clicked() {
                                        app.set_output_device(d);
                                    }
                                }
                            });
                    });
                    settings_card(ui, "10-Band Equalizer", Some("Preamp, biquad peaking bands, built-in & custom presets"), theme, |ui| {
                        if pill_button(ui, "Open Equalizer", Some(Icon::Equalizer), theme, app.settings.equalizer.enabled, true).clicked() {
                            app.show_equalizer = true;
                        }
                    });
                }
                SettingsTab::Video => {
                    ui.label(egui::RichText::new("Video").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Hardware decoding", Some("Direct3D 11 GPU decoding with automatic software fallback"), theme, |ui| {
                        egui::ComboBox::from_id_salt("st_hwdec_cb")
                            .selected_text(app.settings.hw_accel.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for m in [HwAccelMode::AutoSafe, HwAccelMode::D3D11VA, HwAccelMode::Disabled] {
                                    if ui.selectable_value(&mut app.settings.hw_accel, m, m.label()).clicked() {
                                        app.video.send(VideoCmd::SetHwAccel(m));
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "Default fit mode", None, theme, |ui| {
                        for f in [VideoFitMode::Fill, VideoFitMode::Original, VideoFitMode::Fit] {
                            if pill_button(ui, f.label(), None, theme, app.settings.video_fit == f, false).clicked() {
                                app.settings.video_fit = f;
                                dirty = true;
                            }
                        }
                    });
                    settings_card(ui, "Aspect ratio override", None, theme, |ui| {
                        egui::ComboBox::from_id_salt("st_ar_cb")
                            .selected_text(app.settings.aspect_ratio.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for &ar in AspectRatioMode::ALL {
                                    if ui.selectable_value(&mut app.settings.aspect_ratio, ar, ar.label()).clicked() {
                                        app.video.send(VideoCmd::SetAspectRatio(ar));
                                        dirty = true;
                                    }
                                }
                            });
                    });
                }
                SettingsTab::Visualizer => {
                    ui.label(egui::RichText::new("Aurora Visualizer").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Enable visualizer", Some("Real-time 2048-point FFT reaction during music playback"), theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.visualizer.enabled, theme).changed();
                    });
                    settings_card(ui, "Style", None, theme, |ui| {
                        egui::ComboBox::from_id_salt("st_vis_style")
                            .selected_text(app.settings.visualizer.style.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for st in VisualizerStyle::ALL {
                                    if ui.selectable_value(&mut app.settings.visualizer.style, *st, st.label()).clicked() {
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "Colour palette", None, theme, |ui| {
                        egui::ComboBox::from_id_salt("st_vis_pal")
                            .selected_text(app.settings.visualizer.palette.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for pal in AuroraPalette::ALL {
                                    if ui.selectable_value(&mut app.settings.visualizer.palette, *pal, pal.label()).clicked() {
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "FFT analysis tap", Some("Analyze audio before or after EQ and Ambience DSP"), theme, |ui| {
                        if pill_button(ui, "Pre-DSP", None, theme, app.settings.visualizer.tap_point == FftTapPoint::PreDsp, false).clicked() {
                            app.settings.visualizer.tap_point = FftTapPoint::PreDsp;
                            app.sync_dsp_params();
                            dirty = true;
                        }
                        if pill_button(ui, "Post-DSP", None, theme, app.settings.visualizer.tap_point == FftTapPoint::PostDsp, false).clicked() {
                            app.settings.visualizer.tap_point = FftTapPoint::PostDsp;
                            app.sync_dsp_params();
                            dirty = true;
                        }
                    });
                    let _ = labeled_slider(ui, "Wave Intensity", &mut app.settings.visualizer.intensity, 0.2..=2.0, "", theme);
                    let _ = labeled_slider(ui, "Amplitude", &mut app.settings.visualizer.amplitude, 0.2..=2.5, "×", theme);
                    let _ = labeled_slider(ui, "Speed", &mut app.settings.visualizer.speed, 0.2..=2.5, "×", theme);
                    let _ = labeled_slider(ui, "Sensitivity", &mut app.settings.visualizer.sensitivity, 0.4..=2.8, "×", theme);
                }
                SettingsTab::Ambience => {
                    ui.label(egui::RichText::new("Ambience Mode").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Active mode", Some("Combined visual Aurora & real-time stereo audio DSP"), theme, |ui| {
                        egui::ComboBox::from_id_salt("st_amb_mode")
                            .selected_text(app.settings.ambience.mode.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for m in [AmbienceMode::Disabled, AmbienceMode::Both, AmbienceMode::VisualOnly, AmbienceMode::AudioOnly] {
                                    if ui.selectable_value(&mut app.settings.ambience.mode, m, m.label()).clicked() {
                                        app.sync_dsp_params();
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "Preset", None, theme, |ui| {
                        egui::ComboBox::from_id_salt("st_amb_preset")
                            .selected_text(app.settings.ambience.preset.label())
                            .height(CONTROL_H)
                            .show_ui(ui, |ui| {
                                for p in AmbiencePresetKind::ALL {
                                    if *p == AmbiencePresetKind::Custom { continue; }
                                    if ui.selectable_value(&mut app.settings.ambience.preset, *p, p.label()).clicked() {
                                        app.settings.ambience.apply_preset(*p);
                                        app.sync_dsp_params();
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    settings_card(ui, "Enable during video playback", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.enable_for_video, theme).changed();
                    });
                    settings_card(ui, "Ambience Stage", Some("Open immersive visual + DSP control overlay"), theme, |ui| {
                        if pill_button(ui, "Open Stage", Some(Icon::Sparkles), theme, false, true).clicked() {
                            app.show_ambience_overlay = true;
                        }
                    });
                }
                SettingsTab::Shortcuts => {
                    ui.label(egui::RichText::new("Keyboard & Numpad Shortcuts").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    let conflicts = app.settings.shortcuts.find_conflicts();
                    for (key, acts) in &conflicts {
                        let names: Vec<&str> = acts.iter().map(|a| a.label()).collect();
                        ui.label(egui::RichText::new(format!("Conflict on {}: {}", key, names.join(" & "))).font(poppins_medium(12.0)).color(theme.danger));
                    }
                    settings_card(ui, "Ctrl + Arrow video panning", Some("Move zoomed video frame with Ctrl + Arrow keys"), theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.shortcuts.ctrl_arrow_pan_enabled, theme).changed();
                    });
                    settings_card(ui, "Reset shortcuts", Some("Restore default keyboard and numpad assignments"), theme, |ui| {
                        if pill_button(ui, "Reset Defaults", Some(Icon::Refresh), theme, false, false).clicked() {
                            app.settings.shortcuts = ShortcutConfig::default();
                            dirty = true;
                        }
                    });
                    ui.add_space(6.0);
                    egui::Grid::new("sc_edit_grid").num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                        for &act in ShortcutAction::ALL {
                            if let Some(combo) = app.settings.shortcuts.bindings.get_mut(&act) {
                                ui.label(egui::RichText::new(act.label()).font(poppins(12.2)).color(theme.text_primary));
                                ui.label(egui::RichText::new(combo.display()).font(poppins_medium(12.0)).color(theme.accent));
                                if ui.checkbox(&mut combo.enabled, "Enabled").changed() { dirty = true; }
                                ui.end_row();
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Numpad Assignments").font(poppins_semibold(14.0)).color(theme.text_primary));
                    egui::Grid::new("np_edit_grid").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
                        for &nk in NUMPAD_KEYS {
                            ui.label(egui::RichText::new(nk).font(poppins_medium(12.0)).color(theme.text_primary));
                            let cur = app.settings.shortcuts.numpad.get(nk).copied().flatten();
                            let cur_lbl = cur.map(|a| a.label()).unwrap_or("Unassigned");
                            egui::ComboBox::from_id_salt(format!("np_{}", nk))
                                .selected_text(cur_lbl)
                                .height(28.0)
                                .show_ui(ui, |ui| {
                                    for &opt in ShortcutAction::NUMPAD_ASSIGNABLE {
                                        let lbl = opt.map(|a| a.label()).unwrap_or("Unassigned");
                                        if ui.selectable_label(cur == opt, lbl).clicked() {
                                            app.settings.shortcuts.numpad.insert(nk.to_string(), opt);
                                            dirty = true;
                                        }
                                    }
                                });
                            ui.end_row();
                        }
                    });
                }
                SettingsTab::Library => {
                    ui.label(egui::RichText::new("Library").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Manage folders", Some("Add music/video folders or trigger an incremental rescan"), theme, |ui| {
                        if pill_button(ui, "Add Folder", Some(Icon::FolderPlus), theme, false, true).clicked() {
                            app.add_library_folder_dialog();
                        }
                        if pill_button(ui, if app.scanning { "Cancel Scan" } else { "Rescan" }, Some(Icon::Refresh), theme, app.scanning, false).clicked() {
                            if app.scanning { app.cancel_scan(); } else { app.start_library_scan(); }
                        }
                    });
                    settings_card(ui, "Auto-scan on startup", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.auto_scan_on_startup, theme).changed();
                    });
                    for f in app.folders.clone() {
                        settings_card(ui, &f.path, Some(f.kind.label()), theme, |ui| {
                            if pill_button(ui, "Remove", None, theme, false, false).clicked() {
                                app.remove_library_folder(f.id, &f.path);
                            }
                            if pill_button(ui, "Open", None, theme, false, false).clicked() {
                                crate::win_integration::reveal_in_explorer(std::path::Path::new(&f.path));
                            }
                        });
                    }
                }
                SettingsTab::Subtitles => {
                    ui.label(egui::RichText::new("Subtitles").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Show subtitles by default", None, theme, |ui| {
                        dirty |= toggle_switch(ui, &mut app.settings.subtitles.enabled, theme).changed();
                    });
                    settings_card(ui, "Preferred language (ISO)", None, theme, |ui| {
                        dirty |= ui.add_sized(vec2(120.0, CONTROL_H), egui::TextEdit::singleline(&mut app.settings.subtitles.preferred_lang)).changed();
                    });
                    settings_card(ui, "Subtitle color (Hex)", None, theme, |ui| {
                        dirty |= ui.add_sized(vec2(120.0, CONTROL_H), egui::TextEdit::singleline(&mut app.settings.subtitles.color_hex)).changed();
                    });
                    let mut sz = app.settings.subtitles.font_size as f32;
                    if labeled_slider(ui, "Font Size", &mut sz, 18.0..=88.0, "px", theme) {
                        app.settings.subtitles.font_size = sz.round() as u32;
                        dirty = true;
                    }
                    let mut pos = app.settings.subtitles.position_percent as f32;
                    if labeled_slider(ui, "Vertical Position", &mut pos, 15.0..=100.0, "%", theme) {
                        app.settings.subtitles.position_percent = pos.round() as u32;
                        dirty = true;
                    }
                    let mut delay = app.settings.subtitles.delay_secs as f32;
                    if labeled_slider(ui, "Default Delay", &mut delay, -10.0..=10.0, "s", theme) {
                        app.settings.subtitles.delay_secs = delay as f64;
                        dirty = true;
                    }
                    if dirty {
                        app.video.send(VideoCmd::SetSubtitleConfig(app.settings.subtitles.clone()));
                    }
                }
                SettingsTab::Advanced => {
                    ui.label(egui::RichText::new("Advanced").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, "Write diagnostic log file", None, theme, |ui| {
                        if toggle_switch(ui, &mut app.settings.enable_file_logging, theme).changed() {
                            app.diag.set_file_logging(app.settings.enable_file_logging);
                            dirty = true;
                        }
                    });
                    settings_card(ui, "Diagnostics", Some("View engine status, active hardware decoder, and event logs"), theme, |ui| {
                        if pill_button(ui, "Open Diagnostics", Some(Icon::Info), theme, false, true).clicked() {
                            app.show_diagnostics = true;
                        }
                    });
                    settings_card(ui, "Database maintenance", Some("Compact SQLite index or prune missing file entries"), theme, |ui| {
                        if pill_button(ui, "Remove Missing", Some(Icon::Trash), theme, false, false).clicked() {
                            app.prune_missing_media();
                        }
                        if pill_button(ui, "Optimize", Some(Icon::Refresh), theme, false, false).clicked() {
                            app.optimize_database();
                        }
                    });
                }
                SettingsTab::About => {
                    ui.label(egui::RichText::new("About").font(poppins_semibold(17.0)).color(theme.text_primary));
                    ui.add_space(4.0);
                    settings_card(ui, APP_NAME, Some(&format!("Version {} · {}", APP_VERSION, APP_DEVELOPER)), theme, |ui| {
                        ui.label(egui::RichText::new(if app.paths.is_portable { "Portable Edition" } else { "Installed Edition" }).font(poppins_medium(12.2)).color(theme.accent));
                    });
                    settings_card(ui, "Data directory", Some(&app.paths.data_dir.to_string_lossy()), theme, |ui| {
                        if pill_button(ui, "Open Folder", Some(Icon::Folder), theme, false, false).clicked() {
                            crate::win_integration::reveal_in_explorer(&app.paths.data_dir);
                        }
                    });
                    settings_card(ui, "Third-party components", Some("Poppins (OFL-1.1), libmpv/FFmpeg, symphonia, cpal, rustfft, eframe/wgpu, rusqlite"), theme, |_| {});
                }
            }

            if dirty {
                app.save_settings_async();
            }
        });
    });
}
