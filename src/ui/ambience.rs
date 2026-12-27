//! Fullscreen combined Visual & Audio Ambience Mode stage + real-time DSP control drawer.

use crate::app::WhallieApp;
use crate::icons::Icon;
use crate::models::{
    format_time, AmbienceMode, AmbiencePresetKind, AuroraPalette, PlaybackStatus, VisualizerStyle,
};
use crate::theme::{poppins, poppins_medium, poppins_semibold, WhallieTheme};
use crate::ui::aurora_shader::paint_visualizer;
use crate::ui::{
    circle_icon_btn, draw_artwork, gloss_scrub_bar, labeled_slider, paint_glass_card, pill_button,
    play_circle_btn, toggle_switch,
};
use egui::{pos2, vec2, Color32, Rect, Sense, Ui};

pub fn draw_ambience_overlay(app: &mut WhallieApp, ctx: &egui::Context, theme: &WhallieTheme) {
    let screen = ctx.screen_rect();
    let time = ctx.input(|i| i.time as f32);
    let snap = app.analysis.clone();

    egui::Area::new(egui::Id::new("ambience_stage_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());

            // Live Aurora environment background (reacts to actual decoded audio)
            let mut vis_cfg = app.settings.visualizer.clone();
            vis_cfg.enabled = app.settings.ambience.mode.visual_active() || app.settings.visualizer.enabled;
            vis_cfg.intensity = app.settings.ambience.visual_intensity;
            vis_cfg.speed = app.settings.ambience.visual_speed;
            vis_cfg.brightness = app.settings.ambience.visual_brightness;
            vis_cfg.background_opacity = 0.96;
            paint_visualizer(
                ui.painter(),
                rect,
                &vis_cfg,
                app.settings.ambience.visual_style,
                app.settings.ambience.visual_palette,
                &snap,
                time,
                0.0,
            );

            // Top bar inside Ambience Stage
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min + vec2(28.0, 22.0), vec2(rect.width() - 56.0, 48.0))), |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Ambience Stage").font(poppins_semibold(18.0)).color(Color32::WHITE));
                    ui.add_space(10.0);
                    for mode in [AmbienceMode::Both, AmbienceMode::VisualOnly, AmbienceMode::AudioOnly, AmbienceMode::Disabled] {
                        let active = app.settings.ambience.mode == mode;
                        if pill_button(ui, mode.label(), None, theme, active, active).clicked() {
                            app.settings.ambience.mode = mode;
                            app.sync_dsp_params();
                            app.save_settings_async();
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if circle_icon_btn(ui, Icon::Close, 34.0, theme, false, "Exit Ambience Stage (Esc)").clicked() {
                            app.show_ambience_overlay = false;
                        }
                        if pill_button(ui, "Reset DSP", Some(Icon::Refresh), theme, false, false).clicked() {
                            app.settings.ambience.apply_preset(AmbiencePresetKind::Aurora);
                            app.settings.ambience.bypass_all_dsp = false;
                            app.sync_dsp_params();
                            app.save_settings_async();
                        }
                    });
                });
            });

            // Center Artwork + Track Metadata + Minimal Transport
            let center_w = (rect.width() - 420.0).clamp(320.0, 620.0);
            let center_r = Rect::from_center_size(pos2(rect.left() + (rect.width() - 360.0) * 0.5, rect.center().y), vec2(center_w, 400.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(center_r), |ui| {
                ui.vertical_centered(|ui| {
                    let cur = app.current_media.clone();
                    if app.settings.ambience.artwork_integration {
                        let (ar, _) = ui.allocate_exact_size(vec2(188.0, 188.0), Sense::hover());
                        let tex = cur.as_ref().and_then(|m| app.get_artwork_tex(m, ui.ctx()));
                        draw_artwork(ui.painter(), ar, 24.0, tex.as_ref(), cur.as_ref().and_then(|m| m.accent_rgb), false, theme);
                        ui.add_space(16.0);
                    }
                    let title = cur.as_ref().map(|m| m.display_title().to_string()).unwrap_or_else(|| "Ambient Ready".into());
                    let sub = cur.as_ref().map(|m| m.display_artist().to_string()).unwrap_or_else(|| "Play music to experience real-time Aurora & DSP".into());
                    ui.label(egui::RichText::new(title).font(poppins_semibold(26.0)).color(Color32::WHITE));
                    ui.label(egui::RichText::new(sub).font(poppins(14.0)).color(Color32::from_rgba_unmultiplied(220, 228, 248, 200)));
                    ui.add_space(12.0);
                    let dur = app.duration_secs.max(0.0);
                    let pos = app.position_secs.clamp(0.0, dur.max(app.position_secs));
                    let sw = (center_w - 40.0).clamp(200.0, 420.0);
                    let frac = if dur > 0.01 { (pos / dur) as f32 } else { 0.0 };
                    let (_, ch) = gloss_scrub_bar(ui, frac, sw, 16.0, theme, None);
                    if let Some(f) = ch { app.seek_abs(f as f64 * dur); }
                    ui.label(egui::RichText::new(format!("{} / {}", format_time(pos), format_time(dur))).font(poppins(11.5)).color(Color32::from_rgba_unmultiplied(200, 212, 240, 185)));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let pad = ((center_w - 190.0) * 0.5).max(0.0);
                        ui.add_space(pad);
                        if circle_icon_btn(ui, Icon::Prev, 38.0, theme, false, "Previous").clicked() { app.prev_track(); }
                        if play_circle_btn(ui, app.status == PlaybackStatus::Playing, 52.0, theme).clicked() { app.toggle_play_pause(); }
                        if circle_icon_btn(ui, Icon::Next, 38.0, theme, false, "Next").clicked() { app.next_track(); }
                    });
                });
            });

            // Right Floating Glass DSP & Visual Ambience Control Drawer
            let drawer_r = Rect::from_min_size(pos2(rect.right() - 364.0, rect.top() + 82.0), vec2(336.0, rect.height() - 108.0));
            paint_glass_card(ui.painter(), drawer_r, 24.0, theme, true);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(drawer_r.shrink(18.0)), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(egui::RichText::new("PRESETS").font(poppins_semibold(10.5)).color(theme.text_muted));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for p in AmbiencePresetKind::ALL {
                            if *p == AmbiencePresetKind::Custom { continue; }
                            let active = app.settings.ambience.preset == *p;
                            if pill_button(ui, p.label(), None, theme, active, false).clicked() {
                                app.settings.ambience.apply_preset(*p);
                                app.sync_dsp_params();
                                app.save_settings_async();
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("STEREO AUDIO DSP").font(poppins_semibold(10.5)).color(theme.text_muted));
                    ui.label(egui::RichText::new("Stereo spatial processing enhances depth on headphones & stereo speakers — not discrete multichannel surround.").font(poppins(10.5)).color(theme.text_muted));
                    ui.add_space(6.0);

                    let mut dirty = false;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Bypass All DSP").font(poppins_medium(12.2)).color(theme.text_secondary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.bypass_all_dsp, theme).changed();
                    });
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Reverb").font(poppins_medium(12.5)).color(theme.text_primary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.reverb_enabled, theme).changed();
                    });
                    dirty |= labeled_slider(ui, "Mix", &mut app.settings.ambience.reverb_mix, 0.0..=0.70, "", theme);
                    dirty |= labeled_slider(ui, "Room Size", &mut app.settings.ambience.reverb_room_size, 0.0..=1.0, "", theme);
                    dirty |= labeled_slider(ui, "Damping", &mut app.settings.ambience.reverb_damping, 0.0..=1.0, "", theme);

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Spatial Ambience (Stereo)").font(poppins_medium(12.5)).color(theme.text_primary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.spatial_enabled, theme).changed();
                    });
                    dirty |= labeled_slider(ui, "Depth", &mut app.settings.ambience.spatial_amount, 0.0..=1.0, "", theme);

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Stereo Width").font(poppins_medium(12.5)).color(theme.text_primary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.stereo_width_enabled, theme).changed();
                    });
                    dirty |= labeled_slider(ui, "Width", &mut app.settings.ambience.stereo_width, 0.0..=2.0, "×", theme);

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Bass Enhancement").font(poppins_medium(12.5)).color(theme.text_primary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.bass_boost_enabled, theme).changed();
                    });
                    dirty |= labeled_slider(ui, "Boost", &mut app.settings.ambience.bass_boost_db, 0.0..=9.0, " dB", theme);

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Sound Enhancement").font(poppins_medium(12.5)).color(theme.text_primary));
                        dirty |= toggle_switch(ui, &mut app.settings.ambience.sound_enhance_enabled, theme).changed();
                    });
                    dirty |= labeled_slider(ui, "Air / Clarity", &mut app.settings.ambience.sound_enhance_amount, 0.0..=1.0, "", theme);

                    if dirty {
                        app.settings.ambience.preset = AmbiencePresetKind::Custom;
                        app.sync_dsp_params();
                        app.save_settings_async();
                    }

                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("VISUAL AMBIENCE").font(poppins_semibold(10.5)).color(theme.text_muted));
                    ui.add_space(4.0);
                    let mut vdirty = false;
                    ui.horizontal_wrapped(|ui| {
                        for st in VisualizerStyle::ALL {
                            if pill_button(ui, st.label(), None, theme, app.settings.ambience.visual_style == *st, false).clicked() {
                                app.settings.ambience.visual_style = *st;
                                vdirty = true;
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for pal in AuroraPalette::ALL {
                            if pill_button(ui, pal.label(), None, theme, app.settings.ambience.visual_palette == *pal, false).clicked() {
                                app.settings.ambience.visual_palette = *pal;
                                vdirty = true;
                            }
                        }
                    });
                    vdirty |= labeled_slider(ui, "Intensity", &mut app.settings.ambience.visual_intensity, 0.2..=2.0, "", theme);
                    vdirty |= labeled_slider(ui, "Brightness", &mut app.settings.ambience.visual_brightness, 0.3..=1.4, "", theme);
                    vdirty |= labeled_slider(ui, "Speed", &mut app.settings.ambience.visual_speed, 0.2..=2.5, "×", theme);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Show Album Artwork").font(poppins(12.0)).color(theme.text_secondary));
                        vdirty |= toggle_switch(ui, &mut app.settings.ambience.artwork_integration, theme).changed();
                    });
                    if vdirty {
                        app.save_settings_async();
                    }
                });
            });
        });
}
