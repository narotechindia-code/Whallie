use crate::models::{classify_extension, MediaItem, MediaType};
use image::GenericImageView;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

pub fn extract_metadata(path: &Path, artwork_cache_dir: &Path) -> Option<MediaItem> {
    let media_type = classify_extension(path)?;
    let meta = std::fs::metadata(path).ok()?;
    let file_size = meta.len();
    let modified_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.clone());
    let format = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_uppercase())
        .unwrap_or_default();

    let mut item = MediaItem {
        id: 0,
        path: path.to_string_lossy().to_string(),
        file_name,
        media_type,
        title: stem,
        artist: String::new(),
        album: String::new(),
        album_artist: String::new(),
        genre: String::new(),
        year: None,
        track_no: None,
        duration_secs: 0.0,
        file_size,
        width: 0,
        height: 0,
        codec: format.clone(),
        bitrate: 0,
        format,
        modified_at,
        added_at: chrono::Utc::now().timestamp(),
        last_played_at: None,
        play_count: 0,
        resume_pos: 0.0,
        artwork_hash: None,
        accent_rgb: None,
        unavailable: false,
    };

    if media_type == MediaType::Audio {
        let opts = ParseOptions::new().read_properties(true).read_tags(true);
        if let Ok(probe) = Probe::open(path) {
            if let Ok(tagged) = probe.options(opts).read() {
                let props = tagged.properties();
                item.duration_secs = props.duration().as_secs_f64();
                item.bitrate = props.audio_bitrate().unwrap_or(0);
                if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                    if let Some(t) = tag.title() {
                        let s = t.trim().to_string();
                        if !s.is_empty() {
                            item.title = s;
                        }
                    }
                    if let Some(a) = tag.artist() {
                        item.artist = a.trim().to_string();
                    }
                    if let Some(al) = tag.album() {
                        item.album = al.trim().to_string();
                    }
                    if let Some(g) = tag.genre() {
                        item.genre = g.trim().to_string();
                    }
                    item.year = tag.year().map(|y| y as i32);
                    item.track_no = tag.track().map(|t| t as i32);

                    if let Some(pic) = tag.pictures().first() {
                        let bytes = pic.data();
                        if let Some((hash, accent)) = cache_artwork_bytes(bytes, artwork_cache_dir) {
                            item.artwork_hash = Some(hash);
                            item.accent_rgb = accent;
                        }
                    }
                }
            }
        }
        // Fallback: look for folder.jpg / cover.jpg beside audio file
        if item.artwork_hash.is_none() {
            if let Some(parent) = path.parent() {
                for cover_name in ["cover.jpg", "cover.png", "folder.jpg", "album.jpg", "front.jpg"] {
                    let cover = parent.join(cover_name);
                    if cover.exists() {
                        if let Ok(bytes) = std::fs::read(&cover) {
                            if let Some((hash, accent)) =
                                cache_artwork_bytes(&bytes, artwork_cache_dir)
                            {
                                item.artwork_hash = Some(hash);
                                item.accent_rgb = accent;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    Some(item)
}

fn cache_artwork_bytes(bytes: &[u8], cache_dir: &Path) -> Option<(String, Option<[u8; 3]>)> {
    if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let hash = format!("{:016x}", hasher.finish());
    let dest = cache_dir.join(format!("{}.jpg", hash));

    if dest.exists() {
        let accent = image::open(&dest).ok().map(|img| extract_dominant_color(&img));
        return Some((hash, accent));
    }

    let img = image::load_from_memory(bytes).ok()?;
    let accent = extract_dominant_color(&img);
    let thumb = img.thumbnail(480, 480);
    let _ = thumb.to_rgb8().save(&dest);
    Some((hash, Some(accent)))
}

/// Computes a vibrant, non-muddy dominant ambient color from artwork.
pub fn extract_dominant_color(img: &image::DynamicImage) -> [u8; 3] {
    let small = img.thumbnail(48, 48);
    let mut best_r = 45.0f32;
    let mut best_g = 132.0f32;
    let mut best_b = 255.0f32;
    let mut weight_sum = 0.0f32;
    let mut acc_r = 0.0f32;
    let mut acc_g = 0.0f32;
    let mut acc_b = 0.0f32;

    for (_, _, px) in small.pixels() {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let sat = if max > 0.01 { (max - min) / max } else { 0.0 };
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        if lum < 0.08 || lum > 0.92 {
            continue;
        }
        let w = (sat * 1.8 + 0.15) * (1.0 - (lum - 0.5).abs());
        acc_r += px[0] as f32 * w;
        acc_g += px[1] as f32 * w;
        acc_b += px[2] as f32 * w;
        weight_sum += w;
    }

    if weight_sum > 0.5 {
        best_r = acc_r / weight_sum;
        best_g = acc_g / weight_sum;
        best_b = acc_b / weight_sum;
    }
    [
        best_r.clamp(0.0, 255.0) as u8,
        best_g.clamp(0.0, 255.0) as u8,
        best_b.clamp(0.0, 255.0) as u8,
    ]
}
