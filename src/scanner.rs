use crate::db::Database;
use crate::metadata::{extract_dominant_color, extract_metadata};
use crate::models::{classify_extension, FolderEntry, FolderKind, MediaType};
use crate::mpv_ffi::{MpvInstance, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_NONE};
use crate::win_integration::find_libmpv_dll;
use crossbeam_channel::{bounded, Receiver, Sender};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub enum ScanEvent {
    Progress { scanned: usize, added: usize, current_folder: String },
    ThumbnailReady,
    Finished { scanned: usize, added: usize, cancelled: bool },
}

pub struct ScannerHandle {
    cancel_flag: Arc<AtomicBool>,
    pub rx: Receiver<ScanEvent>,
}

impl ScannerHandle {
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

pub fn spawn_library_scan(
    db_path: PathBuf,
    artwork_dir: PathBuf,
    exe_dir: PathBuf,
    folders: Vec<FolderEntry>,
) -> ScannerHandle {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_clone = Arc::clone(&cancel_flag);
    let (tx, rx): (Sender<ScanEvent>, Receiver<ScanEvent>) = bounded(128);

    std::thread::Builder::new()
        .name("whallie-scanner".into())
        .spawn(move || {
            let db = match Database::open(&db_path) {
                Ok(d) => d,
                Err(_) => {
                    let _ = tx.send(ScanEvent::Finished {
                        scanned: 0,
                        added: 0,
                        cancelled: true,
                    });
                    return;
                }
            };

            let existing = db.existing_modified_map().unwrap_or_default();
            let mut seen_paths = std::collections::HashSet::new();
            let mut scanned = 0usize;
            let mut added = 0usize;

            for folder in &folders {
                if cancel_clone.load(Ordering::Relaxed) {
                    break;
                }
                let root = Path::new(&folder.path);
                if !root.exists() {
                    continue;
                }

                let folder_label = folder.path.clone();
                for entry in WalkDir::new(root)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    if cancel_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let path = entry.path();
                    let Some(mtype) = classify_extension(path) else {
                        continue;
                    };
                    match folder.kind {
                        FolderKind::Music if mtype != MediaType::Audio => continue,
                        FolderKind::Video if mtype != MediaType::Video => continue,
                        _ => {}
                    }

                    let path_str = path.to_string_lossy().to_string();
                    seen_paths.insert(path_str.clone());
                    scanned += 1;

                    let mod_ts = entry
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);

                    // Incremental skip if unchanged
                    if let Some(&prev_mod) = existing.get(&path_str) {
                        if prev_mod == mod_ts {
                            let _ = db.mark_unavailable(&path_str, false);
                            continue;
                        }
                    }

                    if let Some(item) = extract_metadata(path, &artwork_dir) {
                        if db.upsert_media(&item).is_ok() {
                            added += 1;
                        }
                    }

                    if scanned % 12 == 0 {
                        let _ = tx.try_send(ScanEvent::Progress {
                            scanned,
                            added,
                            current_folder: folder_label.clone(),
                        });
                    }
                }
                let _ = db.touch_folder_scanned(folder.id);
            }

            // Mark moved/deleted files as unavailable gracefully (only when scan wasn't cancelled)
            if !cancel_clone.load(Ordering::Relaxed) {
                for existing_path in existing.keys() {
                    if !seen_paths.contains(existing_path) && !Path::new(existing_path).exists() {
                        let _ = db.mark_unavailable(existing_path, true);
                    }
                }
            }

            // Extract real video frame thumbnails + duration + dimensions using bundled libmpv-2.dll
            if !cancel_clone.load(Ordering::Relaxed) {
                let pending = db.videos_missing_thumbnails().unwrap_or_default();
                if !pending.is_empty() {
                    if let Some(dll) = find_libmpv_dll(&exe_dir) {
                        extract_video_thumbnails(&db, &dll, &artwork_dir, &pending, &cancel_clone, &tx);
                    }
                }
            }

            let cancelled = cancel_clone.load(Ordering::Relaxed);
            let _ = tx.send(ScanEvent::Finished {
                scanned,
                added,
                cancelled,
            });
        })
        .ok();

    ScannerHandle { cancel_flag, rx }
}

/// Uses a single headless `MpvInstance` (`ao=null`, `hwdec=no`, SW render) to extract crisp
/// 16:9 JPEG frame thumbnails and real duration/resolution metadata for local videos.
fn extract_video_thumbnails(
    db: &Database,
    dll: &Path,
    artwork_dir: &Path,
    videos: &[(i64, String)],
    cancel: &AtomicBool,
    tx: &Sender<ScanEvent>,
) {
    let mut mpv = match MpvInstance::new(dll, "no") {
        Ok(m) => m,
        Err(_) => return,
    };
    mpv.set_property_string("ao", "null");
    mpv.set_property_string("mute", "yes");
    mpv.set_property_flag("pause", true);
    if mpv.init_sw_render(None, std::ptr::null_mut()).is_err() {
        return;
    }

    let thumb_w: i32 = 480;
    let thumb_h: i32 = 270;
    let mut buf = vec![0u8; (thumb_w * thumb_h * 4) as usize];

    for (id, path) in videos {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !Path::new(path).exists() {
            continue;
        }

        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        let hash = format!("v_{:016x}", hasher.finish());
        let dest = artwork_dir.join(format!("{}.jpg", hash));

        mpv.set_property_string("start", "none");
        mpv.set_property_flag("pause", true);
        if mpv.command(&["loadfile", path, "replace"]) < 0 {
            continue;
        }

        // Wait up to 4s for headers/first frame
        let t0 = Instant::now();
        let mut loaded = false;
        while t0.elapsed() < Duration::from_secs(4) {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let (eid, _) = mpv.poll_event();
            if eid == MPV_EVENT_FILE_LOADED {
                loaded = true;
                break;
            } else if eid == MPV_EVENT_END_FILE {
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        if !loaded {
            continue;
        }

        let dur = mpv.get_property_double("duration").unwrap_or(0.0);
        let w = mpv.get_property_int("width").unwrap_or(0).max(0) as u32;
        let h = mpv.get_property_int("height").unwrap_or(0).max(0) as u32;
        let codec = mpv.get_property_string("video-codec").unwrap_or_default();
        let _ = db.update_video_info(*id, w, h, dur, &codec);

        // Seek to ~15% (clamped 0.3s..18s) so we avoid black intro frames
        if dur > 1.2 {
            let seek_at = (dur * 0.15).clamp(0.3, 18.0_f64.min(dur * 0.5));
            mpv.command(&["seek", &format!("{:.2}", seek_at), "absolute+keyframes"]);
            let ts = Instant::now();
            while ts.elapsed() < Duration::from_millis(650) {
                let (eid, _) = mpv.poll_event();
                if eid == MPV_EVENT_NONE && mpv.needs_render() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        }

        // Render frame matching source aspect ratio inside max 480x270
        let (rw, rh) = if w > 0 && h > 0 {
            let ar = w as f32 / h as f32;
            if ar >= 16.0 / 9.0 {
                (thumb_w, ((thumb_w as f32 / ar).round() as i32).clamp(90, thumb_h))
            } else {
                (((thumb_h as f32 * ar).round() as i32).clamp(90, thumb_w), thumb_h)
            }
        } else {
            (thumb_w, thumb_h)
        };

        let need = (rw as usize) * (rh as usize) * 4;
        if buf.len() < need {
            buf.resize(need, 0);
        }
        if mpv.render_rgb0(rw, rh, &mut buf[..need]).is_ok() {
            // Convert rgb0 -> RGB24 and check it's not completely solid black
            let mut rgb = Vec::with_capacity((rw * rh * 3) as usize);
            let mut sum_luma = 0u64;
            for px in buf[..need].chunks_exact(4) {
                rgb.push(px[0]);
                rgb.push(px[1]);
                rgb.push(px[2]);
                sum_luma += px[0] as u64 + px[1] as u64 + px[2] as u64;
            }
            if sum_luma > (rw as u64 * rh as u64 * 2) || dur <= 1.2 {
                if let Some(img_buf) = image::RgbImage::from_raw(rw as u32, rh as u32, rgb) {
                    let dyn_img = image::DynamicImage::ImageRgb8(img_buf);
                    let accent = extract_dominant_color(&dyn_img);
                    if dyn_img.to_rgb8().save(&dest).is_ok() {
                        let _ = db.update_media_thumbnail(*id, &hash, Some(accent));
                        let _ = tx.try_send(ScanEvent::ThumbnailReady);
                    }
                }
            }
        }
    }
}

/// Import M3U / M3U8 / PLS playlist file into a list of filesystem paths.
pub fn parse_playlist_file(path: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut out = Vec::new();

    if ext == "pls" {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.to_ascii_lowercase().starts_with("file") {
                if let Some((_, val)) = trimmed.split_once('=') {
                    let p = PathBuf::from(val.trim());
                    out.push(if p.is_absolute() { p } else { base.join(p) });
                }
            }
        }
    } else {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let p = PathBuf::from(trimmed);
            out.push(if p.is_absolute() { p } else { base.join(p) });
        }
    }
    out
}

/// Export media paths to M3U8 format.
pub fn export_m3u8(path: &Path, items: &[crate::models::MediaItem]) -> std::io::Result<()> {
    let mut out = String::from("#EXTM3U\n");
    for item in items {
        let dur = item.duration_secs.round() as i64;
        out.push_str(&format!("#EXTINF:{},{} - {}\n{}\n", dur, item.display_artist(), item.display_title(), item.path));
    }
    std::fs::write(path, out)
}
