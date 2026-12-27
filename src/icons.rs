//! Crisp vector-drawn interface icons (zero emoji icons anywhere in Whallie).

use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Music,
    Video,
    Playlist,
    Settings,
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    SeekBack,
    SeekFwd,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    Mute,
    Fullscreen,
    ExitFullscreen,
    Sparkles,
    Wave,
    Equalizer,
    Queue,
    Search,
    Folder,
    FolderPlus,
    Plus,
    Close,
    ChevronRight,
    ArrowUp,
    ArrowDown,
    Grid,
    List,
    Sliders,
    Subtitles,
    Camera,
    Rotate,
    ZoomIn,
    ZoomOut,
    Info,
    Check,
    Trash,
    Refresh,
    Download,
    Upload,
    Globe,
    AudioTrack,
    FlipH,
    StepFwd,
    StepBack,
    Minimize,
    Maximize,
    Sun,
    Moon,
    Keyboard,
}

pub fn draw_icon(p: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let r = size * 0.42;
    let sw = (size * 0.095).clamp(1.25, 2.6);
    let st = Stroke::new(sw, color);
    let c = center;

    match icon {
        Icon::Play => {
            let pts = vec![
                pos2(c.x - r * 0.58, c.y - r * 0.85),
                pos2(c.x + r * 0.86, c.y),
                pos2(c.x - r * 0.58, c.y + r * 0.85),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let bw = r * 0.44;
            let gap = r * 0.24;
            p.rect_filled(Rect::from_min_max(pos2(c.x - gap - bw, c.y - r * 0.82), pos2(c.x - gap, c.y + r * 0.82)), bw * 0.45, color);
            p.rect_filled(Rect::from_min_max(pos2(c.x + gap, c.y - r * 0.82), pos2(c.x + gap + bw, c.y + r * 0.82)), bw * 0.45, color);
        }
        Icon::Stop => {
            let rect = Rect::from_center_size(c, vec2(r * 1.38, r * 1.38));
            p.rect_filled(rect, r * 0.28, color);
        }
        Icon::Next => {
            let pts = vec![
                pos2(c.x - r * 0.72, c.y - r * 0.72),
                pos2(c.x + r * 0.34, c.y),
                pos2(c.x - r * 0.72, c.y + r * 0.72),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(pos2(c.x + r * 0.46, c.y - r * 0.72), pos2(c.x + r * 0.78, c.y + r * 0.72)), 1.5, color);
        }
        Icon::Prev => {
            let pts = vec![
                pos2(c.x + r * 0.72, c.y - r * 0.72),
                pos2(c.x - r * 0.34, c.y),
                pos2(c.x + r * 0.72, c.y + r * 0.72),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(pos2(c.x - r * 0.78, c.y - r * 0.72), pos2(c.x - r * 0.46, c.y + r * 0.72)), 1.5, color);
        }
        Icon::SeekBack => {
            let t1 = vec![pos2(c.x - r * 0.1, c.y - r * 0.62), pos2(c.x - r * 0.85, c.y), pos2(c.x - r * 0.1, c.y + r * 0.62)];
            let t2 = vec![pos2(c.x + r * 0.72, c.y - r * 0.62), pos2(c.x - r * 0.04, c.y), pos2(c.x + r * 0.72, c.y + r * 0.62)];
            p.add(egui::Shape::convex_polygon(t1, color, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(t2, color, Stroke::NONE));
        }
        Icon::SeekFwd => {
            let t1 = vec![pos2(c.x - r * 0.72, c.y - r * 0.62), pos2(c.x + r * 0.04, c.y), pos2(c.x - r * 0.72, c.y + r * 0.62)];
            let t2 = vec![pos2(c.x + r * 0.1, c.y - r * 0.62), pos2(c.x + r * 0.85, c.y), pos2(c.x + r * 0.1, c.y + r * 0.62)];
            p.add(egui::Shape::convex_polygon(t1, color, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(t2, color, Stroke::NONE));
        }
        Icon::Home => {
            let roof = vec![pos2(c.x - r, c.y - r * 0.05), pos2(c.x, c.y - r * 0.92), pos2(c.x + r, c.y - r * 0.05)];
            p.line(roof, st);
            let body = vec![
                pos2(c.x - r * 0.70, c.y - r * 0.08),
                pos2(c.x - r * 0.70, c.y + r * 0.86),
                pos2(c.x + r * 0.70, c.y + r * 0.86),
                pos2(c.x + r * 0.70, c.y - r * 0.08),
            ];
            p.line(body, st);
        }
        Icon::Music => {
            p.circle_filled(pos2(c.x - r * 0.42, c.y + r * 0.56), r * 0.30, color);
            p.circle_filled(pos2(c.x + r * 0.54, c.y + r * 0.38), r * 0.30, color);
            p.line_segment([pos2(c.x - r * 0.16, c.y + r * 0.52), pos2(c.x - r * 0.16, c.y - r * 0.64)], st);
            p.line_segment([pos2(c.x + r * 0.80, c.y + r * 0.34), pos2(c.x + r * 0.80, c.y - r * 0.82)], st);
            p.line_segment([pos2(c.x - r * 0.16, c.y - r * 0.64), pos2(c.x + r * 0.80, c.y - r * 0.82)], Stroke::new(sw * 1.35, color));
        }
        Icon::Video => {
            let rect = Rect::from_center_size(c, vec2(r * 1.85, r * 1.35));
            p.rect_stroke(rect, r * 0.32, st, egui::StrokeKind::Inside);
            let tri = vec![pos2(c.x - r * 0.24, c.y - r * 0.34), pos2(c.x + r * 0.38, c.y), pos2(c.x - r * 0.24, c.y + r * 0.34)];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Playlist | Icon::Queue => {
            for i in -1..=1 {
                let y = c.y + i as f32 * r * 0.52;
                p.line_segment([pos2(c.x - r * 0.82, y), pos2(c.x + r * 0.82, y)], st);
            }
        }
        Icon::Settings => {
            p.circle_stroke(c, r * 0.38, st);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                p.line_segment(
                    [pos2(c.x + a.cos() * r * 0.56, c.y + a.sin() * r * 0.56), pos2(c.x + a.cos() * r * 0.88, c.y + a.sin() * r * 0.88)],
                    Stroke::new(sw * 1.2, color),
                );
            }
        }
        Icon::Volume => {
            let body = vec![
                pos2(c.x - r * 0.82, c.y - r * 0.32),
                pos2(c.x - r * 0.40, c.y - r * 0.32),
                pos2(c.x + r * 0.04, c.y - r * 0.74),
                pos2(c.x + r * 0.04, c.y + r * 0.74),
                pos2(c.x - r * 0.40, c.y + r * 0.32),
                pos2(c.x - r * 0.82, c.y + r * 0.32),
            ];
            p.add(egui::Shape::convex_polygon(body, color, Stroke::NONE));
            arc_stroke(p, pos2(c.x + r * 0.08, c.y), r * 0.42, -0.85, 0.85, st);
            arc_stroke(p, pos2(c.x + r * 0.08, c.y), r * 0.78, -0.85, 0.85, st);
        }
        Icon::Mute => {
            let body = vec![
                pos2(c.x - r * 0.82, c.y - r * 0.32),
                pos2(c.x - r * 0.40, c.y - r * 0.32),
                pos2(c.x + r * 0.04, c.y - r * 0.74),
                pos2(c.x + r * 0.04, c.y + r * 0.74),
                pos2(c.x - r * 0.40, c.y + r * 0.32),
                pos2(c.x - r * 0.82, c.y + r * 0.32),
            ];
            p.add(egui::Shape::convex_polygon(body, color, Stroke::NONE));
            p.line_segment([pos2(c.x + r * 0.30, c.y - r * 0.32), pos2(c.x + r * 0.86, c.y + r * 0.32)], st);
            p.line_segment([pos2(c.x + r * 0.86, c.y - r * 0.32), pos2(c.x + r * 0.30, c.y + r * 0.32)], st);
        }
        Icon::Shuffle => {
            p.line(vec![pos2(c.x - r * 0.82, c.y - r * 0.46), pos2(c.x - r * 0.25, c.y - r * 0.46), pos2(c.x + r * 0.25, c.y + r * 0.46), pos2(c.x + r * 0.80, c.y + r * 0.46)], st);
            p.line(vec![pos2(c.x - r * 0.82, c.y + r * 0.46), pos2(c.x - r * 0.25, c.y + r * 0.46), pos2(c.x + r * 0.25, c.y - r * 0.46), pos2(c.x + r * 0.80, c.y - r * 0.46)], st);
        }
        Icon::Repeat | Icon::RepeatOne => {
            let rect = Rect::from_center_size(c, vec2(r * 1.56, r * 1.06));
            p.rect_stroke(rect, r * 0.45, st, egui::StrokeKind::Inside);
            if icon == Icon::RepeatOne {
                p.circle_filled(c, r * 0.20, color);
            }
        }
        Icon::Fullscreen => {
            let d = r * 0.78;
            let l = r * 0.42;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = pos2(c.x + sx * d, c.y + sy * d);
                p.line_segment([corner, pos2(corner.x - sx * l, corner.y)], st);
                p.line_segment([corner, pos2(corner.x, corner.y - sy * l)], st);
            }
        }
        Icon::ExitFullscreen => {
            let d = r * 0.34;
            let l = r * 0.46;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = pos2(c.x + sx * d, c.y + sy * d);
                p.line_segment([corner, pos2(corner.x + sx * l, corner.y)], st);
                p.line_segment([corner, pos2(corner.x, corner.y + sy * l)], st);
            }
        }
        Icon::Sparkles => {
            let star = |ctr: Pos2, sz: f32| {
                let pts = vec![
                    pos2(ctr.x, ctr.y - sz),
                    pos2(ctr.x + sz * 0.28, ctr.y - sz * 0.28),
                    pos2(ctr.x + sz, ctr.y),
                    pos2(ctr.x + sz * 0.28, ctr.y + sz * 0.28),
                    pos2(ctr.x, ctr.y + sz),
                    pos2(ctr.x - sz * 0.28, ctr.y + sz * 0.28),
                    pos2(ctr.x - sz, ctr.y),
                    pos2(ctr.x - sz * 0.28, ctr.y - sz * 0.28),
                ];
                p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            };
            star(pos2(c.x - r * 0.14, c.y + r * 0.08), r * 0.72);
            star(pos2(c.x + r * 0.56, c.y - r * 0.52), r * 0.34);
        }
        Icon::Wave => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let x = c.x - r * 0.88 + t * r * 1.76;
                let y = c.y - (t * TAU * 1.25).sin() * r * 0.62;
                pts.push(pos2(x, y));
            }
            p.line(pts, st);
        }
        Icon::Equalizer => {
            let heights = [0.45, 0.88, 0.62, 0.94];
            for (i, h) in heights.iter().enumerate() {
                let x = c.x - r * 0.66 + i as f32 * r * 0.44;
                p.line_segment([pos2(x, c.y + r * 0.75), pos2(x, c.y + r * 0.75 - r * 1.50 * h)], Stroke::new(sw * 1.25, color));
            }
        }
        Icon::Search => {
            p.circle_stroke(pos2(c.x - r * 0.18, c.y - r * 0.18), r * 0.54, st);
            p.line_segment([pos2(c.x + r * 0.22, c.y + r * 0.22), pos2(c.x + r * 0.78, c.y + r * 0.78)], st);
        }
        Icon::Folder | Icon::FolderPlus => {
            let pts = vec![
                pos2(c.x - r * 0.82, c.y - r * 0.56),
                pos2(c.x - r * 0.20, c.y - r * 0.56),
                pos2(c.x, c.y - r * 0.28),
                pos2(c.x + r * 0.82, c.y - r * 0.28),
                pos2(c.x + r * 0.82, c.y + r * 0.62),
                pos2(c.x - r * 0.82, c.y + r * 0.62),
                pos2(c.x - r * 0.82, c.y - r * 0.56),
            ];
            p.line(pts, st);
            if icon == Icon::FolderPlus {
                p.line_segment([pos2(c.x, c.y - r * 0.06), pos2(c.x, c.y + r * 0.42)], st);
                p.line_segment([pos2(c.x - r * 0.24, c.y + r * 0.18), pos2(c.x + r * 0.24, c.y + r * 0.18)], st);
            }
        }
        Icon::Plus => {
            p.line_segment([pos2(c.x, c.y - r * 0.72), pos2(c.x, c.y + r * 0.72)], st);
            p.line_segment([pos2(c.x - r * 0.72, c.y), pos2(c.x + r * 0.72, c.y)], st);
        }
        Icon::Close => {
            p.line_segment([pos2(c.x - r * 0.62, c.y - r * 0.62), pos2(c.x + r * 0.62, c.y + r * 0.62)], st);
            p.line_segment([pos2(c.x + r * 0.62, c.y - r * 0.62), pos2(c.x - r * 0.62, c.y + r * 0.62)], st);
        }
        Icon::ChevronRight => {
            p.line(vec![pos2(c.x - r * 0.30, c.y - r * 0.60), pos2(c.x + r * 0.36, c.y), pos2(c.x - r * 0.30, c.y + r * 0.60)], st);
        }
        Icon::ArrowUp => {
            p.line(vec![pos2(c.x - r * 0.56, c.y + r * 0.24), pos2(c.x, c.y - r * 0.34), pos2(c.x + r * 0.56, c.y + r * 0.24)], st);
        }
        Icon::ArrowDown => {
            p.line(vec![pos2(c.x - r * 0.56, c.y - r * 0.24), pos2(c.x, c.y + r * 0.34), pos2(c.x + r * 0.56, c.y - r * 0.24)], st);
        }
        Icon::Grid => {
            let s = r * 0.66;
            let o = r * 0.46;
            for (dx, dy) in [(-o, -o), (o, -o), (-o, o), (o, o)] {
                p.rect_stroke(Rect::from_center_size(pos2(c.x + dx, c.y + dy), vec2(s, s)), r * 0.18, st, egui::StrokeKind::Inside);
            }
        }
        Icon::List => {
            for i in -1..=1 {
                let y = c.y + i as f32 * r * 0.56;
                p.circle_filled(pos2(c.x - r * 0.68, y), sw * 0.75, color);
                p.line_segment([pos2(c.x - r * 0.32, y), pos2(c.x + r * 0.80, y)], st);
            }
        }
        Icon::Sliders => {
            let ys = [-0.54, 0.0, 0.54];
            let ks = [-0.26, 0.36, -0.06];
            for (y_f, k_f) in ys.iter().zip(ks.iter()) {
                let y = c.y + y_f * r;
                p.line_segment([pos2(c.x - r * 0.82, y), pos2(c.x + r * 0.82, y)], st);
                p.circle_filled(pos2(c.x + k_f * r, y), r * 0.24, color);
            }
        }
        Icon::Subtitles => {
            let rect = Rect::from_center_size(c, vec2(r * 1.80, r * 1.28));
            p.rect_stroke(rect, r * 0.28, st, egui::StrokeKind::Inside);
            p.line_segment([pos2(c.x - r * 0.54, c.y + r * 0.18), pos2(c.x + r * 0.12, c.y + r * 0.18)], st);
            p.line_segment([pos2(c.x + r * 0.30, c.y + r * 0.18), pos2(c.x + r * 0.56, c.y + r * 0.18)], st);
        }
        Icon::Camera => {
            let rect = Rect::from_center_size(pos2(c.x, c.y + r * 0.08), vec2(r * 1.78, r * 1.20));
            p.rect_stroke(rect, r * 0.28, st, egui::StrokeKind::Inside);
            p.circle_stroke(pos2(c.x, c.y + r * 0.10), r * 0.34, st);
        }
        Icon::Rotate => {
            arc_stroke(p, c, r * 0.72, -FRAC_PI_2, PI * 1.15, st);
            p.line_segment([pos2(c.x, c.y - r * 0.72), pos2(c.x + r * 0.34, c.y - r * 0.94)], st);
            p.line_segment([pos2(c.x, c.y - r * 0.72), pos2(c.x + r * 0.30, c.y - r * 0.42)], st);
        }
        Icon::ZoomIn => {
            p.circle_stroke(pos2(c.x - r * 0.14, c.y - r * 0.14), r * 0.56, st);
            p.line_segment([pos2(c.x + r * 0.28, c.y + r * 0.28), pos2(c.x + r * 0.80, c.y + r * 0.80)], st);
            p.line_segment([pos2(c.x - r * 0.14, c.y - r * 0.38), pos2(c.x - r * 0.14, c.y + r * 0.10)], st);
            p.line_segment([pos2(c.x - r * 0.38, c.y - r * 0.14), pos2(c.x + r * 0.10, c.y - r * 0.14)], st);
        }
        Icon::ZoomOut => {
            p.circle_stroke(pos2(c.x - r * 0.14, c.y - r * 0.14), r * 0.56, st);
            p.line_segment([pos2(c.x + r * 0.28, c.y + r * 0.28), pos2(c.x + r * 0.80, c.y + r * 0.80)], st);
            p.line_segment([pos2(c.x - r * 0.38, c.y - r * 0.14), pos2(c.x + r * 0.10, c.y - r * 0.14)], st);
        }
        Icon::Info => {
            p.circle_stroke(c, r * 0.82, st);
            p.circle_filled(pos2(c.x, c.y - r * 0.34), sw * 0.72, color);
            p.line_segment([pos2(c.x, c.y - r * 0.04), pos2(c.x, c.y + r * 0.44)], st);
        }
        Icon::Check => {
            p.line(vec![pos2(c.x - r * 0.66, c.y + r * 0.02), pos2(c.x - r * 0.18, c.y + r * 0.52), pos2(c.x + r * 0.70, c.y - r * 0.46)], st);
        }
        Icon::Trash => {
            p.line_segment([pos2(c.x - r * 0.68, c.y - r * 0.48), pos2(c.x + r * 0.68, c.y - r * 0.48)], st);
            let rect = Rect::from_min_max(pos2(c.x - r * 0.52, c.y - r * 0.46), pos2(c.x + r * 0.52, c.y + r * 0.78));
            p.rect_stroke(rect, r * 0.18, st, egui::StrokeKind::Inside);
            p.line_segment([pos2(c.x - r * 0.26, c.y - r * 0.74), pos2(c.x + r * 0.26, c.y - r * 0.74)], st);
        }
        Icon::Refresh => {
            arc_stroke(p, c, r * 0.70, 0.4, TAU - 0.6, st);
            p.line_segment([pos2(c.x + r * 0.62, c.y - r * 0.42), pos2(c.x + r * 0.72, c.y - r * 0.02)], st);
            p.line_segment([pos2(c.x + r * 0.62, c.y - r * 0.42), pos2(c.x + r * 0.24, c.y - r * 0.34)], st);
        }
        Icon::Download => {
            p.line_segment([pos2(c.x, c.y - r * 0.76), pos2(c.x, c.y + r * 0.36)], st);
            p.line(vec![pos2(c.x - r * 0.42, c.y - r * 0.04), pos2(c.x, c.y + r * 0.40), pos2(c.x + r * 0.42, c.y - r * 0.04)], st);
            p.line_segment([pos2(c.x - r * 0.72, c.y + r * 0.74), pos2(c.x + r * 0.72, c.y + r * 0.74)], st);
        }
        Icon::Upload => {
            p.line_segment([pos2(c.x, c.y + r * 0.44), pos2(c.x, c.y - r * 0.68)], st);
            p.line(vec![pos2(c.x - r * 0.42, c.y - r * 0.28), pos2(c.x, c.y - r * 0.72), pos2(c.x + r * 0.42, c.y - r * 0.28)], st);
            p.line_segment([pos2(c.x - r * 0.72, c.y + r * 0.74), pos2(c.x + r * 0.72, c.y + r * 0.74)], st);
        }
        Icon::Globe => {
            p.circle_stroke(c, r * 0.80, st);
            p.line_segment([pos2(c.x - r * 0.80, c.y), pos2(c.x + r * 0.80, c.y)], st);
            p.line_segment([pos2(c.x, c.y - r * 0.80), pos2(c.x, c.y + r * 0.80)], st);
        }
        Icon::AudioTrack => {
            p.circle_stroke(c, r * 0.72, st);
            p.circle_filled(c, r * 0.22, color);
        }
        Icon::FlipH => {
            p.line_segment([pos2(c.x, c.y - r * 0.78), pos2(c.x, c.y + r * 0.78)], st);
            let l = vec![pos2(c.x - r * 0.22, c.y - r * 0.56), pos2(c.x - r * 0.80, c.y + r * 0.44), pos2(c.x - r * 0.22, c.y + r * 0.44)];
            let rr = vec![pos2(c.x + r * 0.22, c.y - r * 0.56), pos2(c.x + r * 0.80, c.y + r * 0.44), pos2(c.x + r * 0.22, c.y + r * 0.44)];
            p.add(egui::Shape::convex_polygon(l, color, Stroke::NONE));
            p.line(vec![rr[0], rr[1], rr[2], rr[0]], st);
        }
        Icon::StepFwd => {
            let tri = vec![pos2(c.x - r * 0.58, c.y - r * 0.58), pos2(c.x + r * 0.22, c.y), pos2(c.x - r * 0.58, c.y + r * 0.58)];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
            p.line_segment([pos2(c.x + r * 0.48, c.y - r * 0.58), pos2(c.x + r * 0.48, c.y + r * 0.58)], st);
        }
        Icon::StepBack => {
            let tri = vec![pos2(c.x + r * 0.58, c.y - r * 0.58), pos2(c.x - r * 0.22, c.y), pos2(c.x + r * 0.58, c.y + r * 0.58)];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
            p.line_segment([pos2(c.x - r * 0.48, c.y - r * 0.58), pos2(c.x - r * 0.48, c.y + r * 0.58)], st);
        }
        Icon::Minimize => {
            p.line_segment([pos2(c.x - r * 0.68, c.y), pos2(c.x + r * 0.68, c.y)], st);
        }
        Icon::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, vec2(r * 1.28, r * 1.28)), r * 0.22, st, egui::StrokeKind::Inside);
        }
        Icon::Sun => {
            p.circle_stroke(c, r * 0.40, st);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                p.line_segment(
                    [pos2(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62), pos2(c.x + a.cos() * r * 0.88, c.y + a.sin() * r * 0.88)],
                    st,
                );
            }
        }
        Icon::Moon => {
            arc_stroke(p, c, r * 0.68, 0.7, PI * 1.75, st);
        }
        Icon::Keyboard => {
            let rect = Rect::from_center_size(c, vec2(r * 1.84, r * 1.20));
            p.rect_stroke(rect, r * 0.24, st, egui::StrokeKind::Inside);
            p.line_segment([pos2(c.x - r * 0.48, c.y + r * 0.24), pos2(c.x + r * 0.48, c.y + r * 0.24)], st);
            for x in [-0.52, -0.18, 0.18, 0.52] {
                p.circle_filled(pos2(c.x + x * r, c.y - r * 0.18), sw * 0.65, color);
            }
        }
    }
}

fn arc_stroke(p: &Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 20;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + (end - start) * (i as f32 / steps as f32);
            pos2(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    p.line(pts, stroke);
}
