//! Real-time audio-reactive Aurora Visualizer renderer.
//! Supports: Aurora Wave, Spectrum Bars, Circular Visualizer, Sound Wave.
//! Reacts strictly to actual FFT spectrum & waveform buffers from `AudioAnalyzer`.

use crate::models::{AuroraPalette, VisualizerConfig, VisualizerStyle};
use crate::visualizer::AudioAnalysisSnapshot;
use egui::{pos2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::TAU;

/// Clean solid Windows 11 window backdrop (no neon blobs or glowing circles).
pub fn paint_ambient_backdrop(
    p: &Painter,
    rect: Rect,
    is_dark: bool,
    _artwork_tint: Option<Color32>,
    _accent: Color32,
    _energy: f32,
    _time: f32,
) {
    let base = if is_dark {
        Color32::from_rgb(32, 32, 32)
    } else {
        Color32::from_rgb(243, 243, 243)
    };
    p.rect_filled(rect, CornerRadius::ZERO, base);
}

fn paint_radial_glow(p: &Painter, center: Pos2, radius: f32, color: Color32, peak_alpha: u8) {
    if peak_alpha == 0 || radius <= 1.0 {
        return;
    }
    // Smooth GPU vertex-colored radial gradient fan (zero banding!)
    let segs = 48usize;
    let rings = 6usize;
    let mut mesh = egui::Mesh::default();

    let center_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), peak_alpha);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: center_col,
    });

    for r_idx in 1..=rings {
        let t = r_idx as f32 / rings as f32;
        let rad = radius * t;
        // Smooth Gaussian-like cubic falloff
        let falloff = (1.0 - t).powf(2.1);
        let a = (peak_alpha as f32 * falloff) as u8;
        let col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
        for s in 0..segs {
            let ang = (s as f32 / segs as f32) * TAU;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pos2(center.x + ang.cos() * rad, center.y + ang.sin() * rad),
                uv: egui::epaint::WHITE_UV,
                color: col,
            });
        }
    }

    // Center fan triangles
    for s in 0..segs {
        let a = 1 + s as u32;
        let b = 1 + ((s + 1) % segs) as u32;
        mesh.indices.extend_from_slice(&[0, a, b]);
    }
    // Outer concentric quad rings
    for r_idx in 1..rings {
        let inner_start = 1 + (r_idx - 1) * segs;
        let outer_start = 1 + r_idx * segs;
        for s in 0..segs {
            let sn = (s + 1) % segs;
            let i0 = (inner_start + s) as u32;
            let i1 = (inner_start + sn) as u32;
            let o0 = (outer_start + s) as u32;
            let o1 = (outer_start + sn) as u32;
            mesh.indices.extend_from_slice(&[i0, o0, o1, i0, o1, i1]);
        }
    }
    p.add(Shape::mesh(mesh));
}

pub fn paint_smooth_glow(p: &Painter, center: Pos2, radius: f32, color: Color32, peak_alpha: u8) {
    paint_radial_glow(p, center, radius, color, peak_alpha);
}

fn palette_c(palette: AuroraPalette, idx: usize, alpha: u8, brightness: f32) -> Color32 {
    let cols = palette.colors();
    let c = cols[idx % cols.len()];
    let b = brightness.clamp(0.2, 1.5);
    Color32::from_rgba_unmultiplied(
        (c[0] * 255.0 * b).clamp(0.0, 255.0) as u8,
        (c[1] * 255.0 * b).clamp(0.0, 255.0) as u8,
        (c[2] * 255.0 * b).clamp(0.0, 255.0) as u8,
        alpha,
    )
}

/// Main visualizer entry point rendering into `rect` with rounded clipping.
pub fn paint_visualizer(
    p: &Painter,
    rect: Rect,
    cfg: &VisualizerConfig,
    style: VisualizerStyle,
    palette: AuroraPalette,
    snap: &AudioAnalysisSnapshot,
    time: f32,
    radius: f32,
) {
    let bg_alpha = (cfg.background_opacity.clamp(0.0, 1.0) * 238.0) as u8;
    p.rect_filled(
        rect,
        CornerRadius::same(radius as u8),
        Color32::from_rgba_unmultiplied(6, 9, 18, bg_alpha),
    );

    if !cfg.enabled {
        return;
    }

    let clipped = p.with_clip_rect(rect);
    let t = time * cfg.speed.clamp(0.1, 3.0);
    let intensity = cfg.intensity.clamp(0.1, 2.0);
    let amp = cfg.amplitude.clamp(0.1, 2.5);
    let bright = cfg.brightness.clamp(0.2, 1.5);

    match style {
        VisualizerStyle::AuroraWave => {
            draw_aurora_wave(&clipped, rect, palette, snap, t, intensity, amp, bright, cfg.element_count);
        }
        VisualizerStyle::SpectrumBars => {
            draw_spectrum_bars(&clipped, rect, palette, snap, intensity, amp, bright, cfg.element_count);
        }
        VisualizerStyle::Circular => {
            draw_circular(&clipped, rect, palette, snap, t, intensity, amp, bright, cfg.element_count);
        }
        VisualizerStyle::SoundWave => {
            draw_sound_wave(&clipped, rect, palette, snap, t, intensity, amp, bright);
        }
    }

    // Glossy inner edge sheen
    p.rect_stroke(
        rect,
        CornerRadius::same(radius as u8),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 32)),
        egui::StrokeKind::Inside,
    );
}

fn draw_aurora_wave(
    p: &Painter,
    rect: Rect,
    palette: AuroraPalette,
    snap: &AudioAnalysisSnapshot,
    t: f32,
    intensity: f32,
    amp: f32,
    bright: f32,
    elements: u32,
) {
    let w = rect.width();
    let h = rect.height();
    let layers = (elements / 12).clamp(3, 6) as usize;
    let steps = 72usize;

    // Soft atmospheric backing glow reacting to bass & mid
    let glow_alpha = ((24.0 + snap.bass * 72.0) * intensity).clamp(0.0, 140.0) as u8;
    paint_radial_glow(
        p,
        pos2(rect.center().x + (t * 0.45).sin() * w * 0.18, rect.bottom() - h * 0.25),
        w.max(h) * 0.48,
        palette_c(palette, 0, 255, bright),
        glow_alpha,
    );
    paint_radial_glow(
        p,
        pos2(rect.center().x - (t * 0.38).cos() * w * 0.20, rect.top() + h * 0.38),
        w.max(h) * 0.40,
        palette_c(palette, 1, 255, bright),
        ((20.0 + snap.mid * 64.0) * intensity).clamp(0.0, 120.0) as u8,
    );

    // Multi-layered flowing Aurora curtains
    for layer in 0..layers {
        let lf = layer as f32;
        let phase = lf * 1.15 + t * (0.55 + lf * 0.12);
        let base_y = rect.top() + h * (0.34 + lf * 0.085);
        let mut ridge = Vec::with_capacity(steps + 1);
        let mut mesh_pts = Vec::with_capacity(steps + 3);

        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let bin_idx = ((u * (snap.spectrum.len() - 1) as f32) as usize).min(snap.spectrum.len() - 1);
            let spec = snap.spectrum[bin_idx];
            let env = (u * std::f32::consts::PI).sin().powf(0.55);
            let wave = (u * TAU * (1.2 + lf * 0.28) + phase).sin() * (h * 0.055)
                + (u * TAU * 2.6 - phase * 0.7).cos() * (h * 0.025);
            let audio_lift = (spec * 0.72 + snap.bass * 0.22 + snap.energy * 0.16)
                * h
                * 0.26
                * amp
                * env
                * (1.0 - lf * 0.09);
            let x = rect.left() + u * w;
            let y = base_y + wave * (0.55 + snap.energy * 1.4) - audio_lift;
            ridge.push(pos2(x, y));
            mesh_pts.push(pos2(x, y));
        }

        // Translucent aurora ribbon skirt downward
        let fill_alpha = ((28.0 + (snap.energy * 58.0)) * intensity * (1.0 - lf * 0.12)).clamp(10.0, 96.0) as u8;
        let col_fill = palette_c(palette, layer, fill_alpha, bright);
        let col_line = palette_c(
            palette,
            layer,
            ((115.0 + snap.energy * 125.0) * intensity).clamp(40.0, 235.0) as u8,
            bright * 1.15,
        );

        let mut band_poly = mesh_pts.clone();
        band_poly.push(pos2(rect.right(), rect.bottom()));
        band_poly.push(pos2(rect.left(), rect.bottom()));
        // Build vertical strip mesh for soft fade
        let mut mesh = egui::Mesh::default();
        let fade_bottom = palette_c(palette, layer, 0, bright);
        for i in 0..steps {
            let p0 = ridge[i];
            let p1 = ridge[i + 1];
            let b0 = pos2(p0.x, (p0.y + h * 0.42).min(rect.bottom()));
            let b1 = pos2(p1.x, (p1.y + h * 0.42).min(rect.bottom()));
            let idx = mesh.vertices.len() as u32;
            mesh.vertices.push(egui::epaint::Vertex { pos: p0, uv: egui::epaint::WHITE_UV, color: col_fill });
            mesh.vertices.push(egui::epaint::Vertex { pos: p1, uv: egui::epaint::WHITE_UV, color: col_fill });
            mesh.vertices.push(egui::epaint::Vertex { pos: b1, uv: egui::epaint::WHITE_UV, color: fade_bottom });
            mesh.vertices.push(egui::epaint::Vertex { pos: b0, uv: egui::epaint::WHITE_UV, color: fade_bottom });
            mesh.indices.extend_from_slice(&[idx, idx + 1, idx + 2, idx, idx + 2, idx + 3]);
        }
        p.add(Shape::mesh(mesh));
        p.line(ridge, Stroke::new(2.2 + snap.bass * 1.8, col_line));
    }

    // Subtle treble shimmer dots along upper aurora band
    if snap.treble > 0.08 {
        let count = 18usize;
        for i in 0..count {
            let u = (i as f32 + 0.5) / count as f32;
            let sx = rect.left() + u * w;
            let sy = rect.top() + h * (0.20 + ((u * 7.3 + t * 0.4).sin() * 0.5 + 0.5) * 0.34);
            let r = 1.4 + snap.treble * 2.8 * (0.5 + (t * 2.1 + i as f32).sin().abs() * 0.5);
            let a = (snap.treble * 165.0 * intensity).clamp(0.0, 210.0) as u8;
            p.circle_filled(pos2(sx, sy), r, palette_c(palette, i, a, bright * 1.2));
        }
    }
}

fn draw_spectrum_bars(
    p: &Painter,
    rect: Rect,
    palette: AuroraPalette,
    snap: &AudioAnalysisSnapshot,
    intensity: f32,
    amp: f32,
    bright: f32,
    elements: u32,
) {
    let count = (elements as usize).clamp(16, 64);
    let pad_x = 24.0;
    let usable_w = (rect.width() - pad_x * 2.0).max(40.0);
    let slot_w = usable_w / count as f32;
    let bar_w = (slot_w * 0.62).clamp(3.0, 18.0);
    let baseline = rect.center().y + rect.height() * 0.14;
    let max_h = rect.height() * 0.58;

    for i in 0..count {
        let bin = ((i as f32 / count as f32) * (snap.spectrum.len() - 1) as f32) as usize;
        let v = (snap.spectrum[bin] * amp * intensity).clamp(0.02, 1.0);
        let bh = (v * max_h).max(4.0);
        let cx = rect.left() + pad_x + (i as f32 + 0.5) * slot_w;
        let bar = Rect::from_min_max(pos2(cx - bar_w * 0.5, baseline - bh), pos2(cx + bar_w * 0.5, baseline));
        let col = palette_c(palette, (i * 4) / count, 230, bright);
        let glow = palette_c(palette, (i * 4) / count, 55, bright);
        p.rect_filled(bar.expand(2.5), CornerRadius::same((bar_w * 0.6) as u8), glow);
        p.rect_filled(bar, CornerRadius::same((bar_w * 0.5) as u8), col);

        // Mirror reflection below baseline
        let refl_h = (bh * 0.34).min(rect.bottom() - baseline - 4.0).max(0.0);
        if refl_h > 2.0 {
            let refl = Rect::from_min_max(pos2(cx - bar_w * 0.5, baseline + 3.0), pos2(cx + bar_w * 0.5, baseline + 3.0 + refl_h));
            p.rect_filled(refl, CornerRadius::same((bar_w * 0.5) as u8), palette_c(palette, (i * 4) / count, 56, bright));
        }
    }
}

fn draw_circular(
    p: &Painter,
    rect: Rect,
    palette: AuroraPalette,
    snap: &AudioAnalysisSnapshot,
    t: f32,
    intensity: f32,
    amp: f32,
    bright: f32,
    elements: u32,
) {
    let c = rect.center();
    let base_r = rect.width().min(rect.height()) * 0.24;
    let count = (elements as usize).clamp(32, 96);

    paint_radial_glow(
        p,
        c,
        base_r * (1.8 + snap.bass * 0.8),
        palette_c(palette, 0, 255, bright),
        ((34.0 + snap.energy * 90.0) * intensity).clamp(0.0, 150.0) as u8,
    );

    // Outer smooth audio-reactive ribbon
    let mut ring_pts = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let u = (i % count) as f32 / count as f32;
        let angle = u * TAU - std::f32::consts::FRAC_PI_2 + t * 0.18;
        let sym = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
        let bin = ((sym * (snap.spectrum.len() - 1) as f32) as usize).min(snap.spectrum.len() - 1);
        let mag = snap.spectrum[bin] * amp * intensity;
        let r = base_r + mag * base_r * 0.85 + snap.bass * 12.0;
        ring_pts.push(pos2(c.x + angle.cos() * r, c.y + angle.sin() * r));
    }
    p.line(ring_pts, Stroke::new(3.0_f32, palette_c(palette, 1, 225, bright * 1.1)));

    // Radial glow ticks
    for i in 0..count {
        let u = i as f32 / count as f32;
        let angle = u * TAU - std::f32::consts::FRAC_PI_2 + t * 0.18;
        let sym = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
        let bin = ((sym * (snap.spectrum.len() - 1) as f32) as usize).min(snap.spectrum.len() - 1);
        let mag = (snap.spectrum[bin] * amp * intensity).clamp(0.02, 1.0);
        let r0 = base_r * 0.92;
        let r1 = base_r + mag * base_r * 0.72;
        let p0 = pos2(c.x + angle.cos() * r0, c.y + angle.sin() * r0);
        let p1 = pos2(c.x + angle.cos() * r1, c.y + angle.sin() * r1);
        p.line_segment([p0, p1], Stroke::new(2.2_f32, palette_c(palette, i / 8, 190, bright)));
    }

    p.circle_stroke(
        c,
        base_r * (0.86 + snap.bass * 0.08),
        Stroke::new(1.5_f32, palette_c(palette, 2, 180, bright)),
    );
}

fn draw_sound_wave(
    p: &Painter,
    rect: Rect,
    palette: AuroraPalette,
    snap: &AudioAnalysisSnapshot,
    t: f32,
    intensity: f32,
    amp: f32,
    bright: f32,
) {
    let w = rect.width();
    let h = rect.height();
    let cy = rect.center().y;
    let n = snap.waveform.len();

    for layer in 0..3 {
        let lf = layer as f32;
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let u = i as f32 / (n - 1).max(1) as f32;
            let env = (u * std::f32::consts::PI).sin().powf(0.45);
            let sample = snap.waveform[(i + layer * 4) % n];
            let breathe = (u * TAU * (2.0 + lf) + t * (1.2 + lf * 0.35)).sin() * snap.energy * 18.0;
            let y = cy + (sample * h * 0.42 * amp * intensity + breathe * 0.35) * env * (1.0 - lf * 0.22);
            pts.push(pos2(rect.left() + u * w, y));
        }
        let col = palette_c(palette, layer, (220.0 - lf * 55.0).max(80.0) as u8, bright);
        let glow = palette_c(palette, layer, 55, bright);
        p.line(pts.clone(), Stroke::new(6.0 - lf * 1.4, glow));
        p.line(pts, Stroke::new(2.4 - lf * 0.4, col));
    }
}
