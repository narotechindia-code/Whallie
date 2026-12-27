use crate::diagnostics::Diagnostics;
use crate::models::{
    ActiveMediaProps, AspectRatioMode, HwAccelMode, PlaybackStatus, SubtitleConfig, TrackEntry,
    VideoAdjustments,
};
use crate::mpv_ffi::{
    MpvInstance, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_NONE,
    MPV_EVENT_PLAYBACK_RESTART, MPV_EVENT_SHUTDOWN, MPV_EVENT_VIDEO_RECONFIG,
};
use crate::win_integration::find_libmpv_dll;
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum VideoCmd {
    Load { path: String, start_pos: f64, paused: bool },
    Play,
    Pause,
    TogglePause,
    Stop,
    SeekAbs(f64),
    SeekRel(f64),
    SetVolume(f32), // 0..1.5
    SetMute(bool),
    SetSpeed(f32),
    SetAdjustments(VideoAdjustments),
    SetRotation(i32),
    SetAspectRatio(AspectRatioMode),
    SetZoom(f32),
    SetPan(f32, f32),
    SetFlip(bool, bool), // hflip, vflip
    SetHwAccel(HwAccelMode),
    SetSubtitleConfig(SubtitleConfig),
    SetSubTrack(Option<i64>),
    LoadExternalSub(String),
    SetAudioTrack(i64),
    SetAudioDevice(String),
    SetAudioFilter(String),
    FrameStep,
    FrameBackStep,
    Screenshot(String),
    SetViewport(u32, u32),
    Shutdown,
}

#[derive(Clone)]
pub struct VideoFrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub generation: u64,
}

#[derive(Clone, Default)]
pub struct VideoStateSnapshot {
    pub status: Option<PlaybackStatus>,
    pub position: f64,
    pub duration: f64,
    pub props: ActiveMediaProps,
    pub finished_eof: bool,
    pub error: Option<String>,
    pub available: bool,
    pub mpv_version: String,
    pub toast: Option<(u64, String)>,
}

pub struct VideoEngine {
    tx: Sender<VideoCmd>,
    pub frame: Arc<Mutex<Option<VideoFrameBuffer>>>,
    pub state: Arc<Mutex<VideoStateSnapshot>>,
    pub available: bool,
    pub mpv_version: String,
}

struct CallbackState {
    needs_render: AtomicBool,
}

unsafe extern "C" fn on_mpv_render_update(ctx: *mut c_void) {
    if !ctx.is_null() {
        let state = &*(ctx as *const CallbackState);
        state.needs_render.store(true, Ordering::Release);
    }
}

impl VideoEngine {
    pub fn spawn(exe_dir: PathBuf, hw_accel: HwAccelMode, diag: Diagnostics) -> Self {
        let (tx, rx): (Sender<VideoCmd>, Receiver<VideoCmd>) = unbounded();
        let frame: Arc<Mutex<Option<VideoFrameBuffer>>> = Arc::new(Mutex::new(None));
        let state: Arc<Mutex<VideoStateSnapshot>> = Arc::new(Mutex::new(VideoStateSnapshot {
            status: Some(PlaybackStatus::Stopped),
            ..Default::default()
        }));

        let dll_path = find_libmpv_dll(&exe_dir);
        let Some(dll) = dll_path else {
            diag.warn("video", "libmpv-2.dll not found — video playback unavailable");
            diag.set_mpv_status("Missing libmpv-2.dll");
            return Self {
                tx,
                frame,
                state,
                available: false,
                mpv_version: String::new(),
            };
        };

        let frame_clone = Arc::clone(&frame);
        let state_clone = Arc::clone(&state);
        let diag_clone = diag.clone();

        let (init_tx, init_rx) = crossbeam_channel::bounded::<Result<String, String>>(1);
        std::thread::Builder::new()
            .name("whallie-video".into())
            .spawn(move || {
                let mut mpv = match MpvInstance::new(&dll, hw_accel.mpv_value()) {
                    Ok(m) => m,
                    Err(e) => {
                        let _ = init_tx.send(Err(e));
                        return;
                    }
                };
                let ver = mpv.version_string();
                let cb_state = Box::new(CallbackState {
                    needs_render: AtomicBool::new(false),
                });
                let cb_ptr = Box::into_raw(cb_state);
                if let Err(e) = mpv.init_sw_render(Some(on_mpv_render_update), cb_ptr as *mut c_void) {
                    unsafe { drop(Box::from_raw(cb_ptr)); }
                    let _ = init_tx.send(Err(e));
                    return;
                }
                let _ = init_tx.send(Ok(ver.clone()));
                state_clone.lock().available = true;
                state_clone.lock().mpv_version = ver.clone();
                diag_clone.set_mpv_status(format!("libmpv API {}", ver));
                diag_clone.info("video", format!("Loaded {} (API {})", dll.display(), ver));

                let mut render_w: u32 = 1280;
                let mut render_h: u32 = 720;
                let mut sw_buf: Vec<u8> = vec![0u8; (render_w * render_h * 4) as usize];
                let mut generation: u64 = 0;
                let mut toast_seq: u64 = 0;
                let mut last_poll = Instant::now();
                let mut last_track_poll = Instant::now();
                let mut has_loaded_file = false;

                loop {
                    // Drain commands
                    let mut should_exit = false;
                    while let Ok(cmd) = rx.try_recv() {
                        match cmd {
                            VideoCmd::Shutdown => {
                                should_exit = true;
                                break;
                            }
                            VideoCmd::Load { path, start_pos, paused } => {
                                has_loaded_file = false;
                                state_clone.lock().status = Some(PlaybackStatus::Loading);
                                state_clone.lock().finished_eof = false;
                                state_clone.lock().error = None;
                                if start_pos > 1.0 {
                                    mpv.set_property_string("start", &format!("{:.2}", start_pos));
                                } else {
                                    mpv.set_property_string("start", "none");
                                }
                                mpv.set_property_flag("pause", paused);
                                let rc = mpv.command(&["loadfile", &path, "replace"]);
                                if rc < 0 {
                                    let msg = format!("Failed to open media (mpv error {})", rc);
                                    diag_clone.error("video", msg.clone());
                                    let mut st = state_clone.lock();
                                    st.status = Some(PlaybackStatus::Error);
                                    st.error = Some(msg);
                                }
                            }
                            VideoCmd::Play => {
                                mpv.set_property_flag("pause", false);
                                state_clone.lock().status = Some(PlaybackStatus::Playing);
                            }
                            VideoCmd::Pause => {
                                mpv.set_property_flag("pause", true);
                                state_clone.lock().status = Some(PlaybackStatus::Paused);
                            }
                            VideoCmd::TogglePause => {
                                let p = mpv.get_property_flag("pause").unwrap_or(false);
                                mpv.set_property_flag("pause", !p);
                                state_clone.lock().status = Some(if !p {
                                    PlaybackStatus::Paused
                                } else {
                                    PlaybackStatus::Playing
                                });
                            }
                            VideoCmd::Stop => {
                                mpv.command(&["stop"]);
                                has_loaded_file = false;
                                *frame_clone.lock() = None;
                                let mut st = state_clone.lock();
                                st.status = Some(PlaybackStatus::Stopped);
                                st.position = 0.0;
                                st.duration = 0.0;
                            }
                            VideoCmd::SeekAbs(pos) => {
                                mpv.command(&["seek", &format!("{:.3}", pos.max(0.0)), "absolute"]);
                            }
                            VideoCmd::SeekRel(delta) => {
                                mpv.command(&["seek", &format!("{:.3}", delta), "relative"]);
                            }
                            VideoCmd::SetVolume(vol) => {
                                mpv.set_property_double("volume", (vol.clamp(0.0, 1.5) * 100.0) as f64);
                            }
                            VideoCmd::SetMute(m) => {
                                mpv.set_property_flag("mute", m);
                            }
                            VideoCmd::SetSpeed(spd) => {
                                mpv.set_property_double("speed", spd.clamp(0.25, 4.0) as f64);
                            }
                            VideoCmd::SetAdjustments(adj) => {
                                if adj.enabled {
                                    mpv.set_property_int("brightness", adj.brightness.round() as i64);
                                    mpv.set_property_int("contrast", adj.contrast.round() as i64);
                                    mpv.set_property_int("saturation", adj.saturation.round() as i64);
                                    mpv.set_property_int("hue", adj.hue.round() as i64);
                                    mpv.set_property_int("gamma", adj.gamma.round() as i64);
                                } else {
                                    for p in ["brightness", "contrast", "saturation", "hue", "gamma"] {
                                        mpv.set_property_int(p, 0);
                                    }
                                }
                            }
                            VideoCmd::SetRotation(deg) => {
                                let norm = ((deg % 360) + 360) % 360;
                                mpv.set_property_int("video-rotate", norm as i64);
                            }
                            VideoCmd::SetAspectRatio(ar) => {
                                mpv.set_property_string("video-aspect-override", ar.mpv_value());
                            }
                            VideoCmd::SetZoom(z) => {
                                // mpv video-zoom is log2 scale factor
                                let logz = z.clamp(0.25, 4.0).log2();
                                mpv.set_property_double("video-zoom", logz as f64);
                            }
                            VideoCmd::SetPan(x, y) => {
                                mpv.set_property_double("video-pan-x", x.clamp(-1.0, 1.0) as f64);
                                mpv.set_property_double("video-pan-y", y.clamp(-1.0, 1.0) as f64);
                            }
                            VideoCmd::SetFlip(hf, vf) => {
                                let mut filters = Vec::new();
                                if hf { filters.push("hflip"); }
                                if vf { filters.push("vflip"); }
                                mpv.set_property_string("vf", &filters.join(","));
                            }
                            VideoCmd::SetHwAccel(mode) => {
                                mpv.set_property_string("hwdec", mode.mpv_value());
                            }
                            VideoCmd::SetSubtitleConfig(cfg) => {
                                mpv.set_property_flag("sub-visibility", cfg.enabled);
                                mpv.set_property_double("sub-delay", cfg.delay_secs);
                                mpv.set_property_int("sub-font-size", cfg.font_size.clamp(16, 120) as i64);
                                mpv.set_property_string("sub-font", &cfg.font_family);
                                mpv.set_property_string("sub-color", &cfg.color_hex);
                                mpv.set_property_int("sub-pos", cfg.position_percent.clamp(10, 100) as i64);
                                if !cfg.preferred_lang.trim().is_empty() {
                                    mpv.set_property_string("slang", &cfg.preferred_lang);
                                }
                            }
                            VideoCmd::SetSubTrack(id) => match id {
                                Some(i) => {
                                    mpv.set_property_string("sid", &i.to_string());
                                    mpv.set_property_flag("sub-visibility", true);
                                }
                                None => {
                                    mpv.set_property_string("sid", "no");
                                }
                            },
                            VideoCmd::LoadExternalSub(path) => {
                                let rc = mpv.command(&["sub-add", &path, "select"]);
                                toast_seq += 1;
                                if rc >= 0 {
                                    state_clone.lock().toast = Some((toast_seq, "Subtitle loaded".into()));
                                } else {
                                    state_clone.lock().toast = Some((toast_seq, "Could not load subtitle".into()));
                                }
                            }
                            VideoCmd::SetAudioTrack(id) => {
                                mpv.set_property_string("aid", &id.to_string());
                            }
                            VideoCmd::SetAudioDevice(dev) => {
                                if dev.trim().is_empty() {
                                    mpv.set_property_string("audio-device", "auto");
                                } else {
                                    mpv.set_property_string("audio-device", &dev);
                                }
                            }
                            VideoCmd::SetAudioFilter(af) => {
                                mpv.set_property_string("af", &af);
                            }
                            VideoCmd::FrameStep => {
                                mpv.command(&["frame-step"]);
                                state_clone.lock().status = Some(PlaybackStatus::Paused);
                            }
                            VideoCmd::FrameBackStep => {
                                mpv.command(&["frame-back-step"]);
                                state_clone.lock().status = Some(PlaybackStatus::Paused);
                            }
                            VideoCmd::Screenshot(dest) => {
                                let rc = mpv.command(&["screenshot-to-file", &dest, "video"]);
                                toast_seq += 1;
                                if rc >= 0 {
                                    diag_clone.info("video", format!("Screenshot saved: {}", dest));
                                    state_clone.lock().toast = Some((toast_seq, format!("Screenshot saved")));
                                } else {
                                    state_clone.lock().toast = Some((toast_seq, "Screenshot failed".into()));
                                }
                            }
                            VideoCmd::SetViewport(w, h) => {
                                let nw = w.clamp(160, 1920);
                                let nh = h.clamp(90, 1080);
                                if nw != render_w || nh != render_h {
                                    render_w = nw;
                                    render_h = nh;
                                    let need = (render_w as usize) * (render_h as usize) * 4;
                                    if sw_buf.len() < need {
                                        sw_buf.resize(need, 0);
                                    }
                                }
                            }
                        }
                    }
                    if should_exit {
                        break;
                    }

                    // Drain mpv events
                    loop {
                        let (eid, err) = mpv.poll_event();
                        if eid == MPV_EVENT_NONE {
                            break;
                        }
                        match eid {
                            MPV_EVENT_FILE_LOADED | MPV_EVENT_VIDEO_RECONFIG | MPV_EVENT_PLAYBACK_RESTART => {
                                has_loaded_file = true;
                                let paused = mpv.get_property_flag("pause").unwrap_or(false);
                                state_clone.lock().status = Some(if paused {
                                    PlaybackStatus::Paused
                                } else {
                                    PlaybackStatus::Playing
                                });
                                let props = read_media_props(&mpv);
                                diag_clone.set_hwdec_active(if props.hwdec_current.is_empty() {
                                    "Software".into()
                                } else {
                                    props.hwdec_current.clone()
                                });
                                state_clone.lock().props = props;
                            }
                            MPV_EVENT_END_FILE => {
                                if has_loaded_file {
                                    let mut st = state_clone.lock();
                                    st.status = Some(PlaybackStatus::Stopped);
                                    st.finished_eof = true;
                                    has_loaded_file = false;
                                } else if err < 0 {
                                    let msg = format!("Could not play media (error {})", err);
                                    diag_clone.error("video", msg.clone());
                                    let mut st = state_clone.lock();
                                    st.status = Some(PlaybackStatus::Error);
                                    st.error = Some(msg);
                                }
                            }
                            MPV_EVENT_SHUTDOWN => {
                                state_clone.lock().status = Some(PlaybackStatus::Stopped);
                            }
                            _ => {}
                        }
                    }

                    // Render frame when mpv signals a new frame
                    let signaled = unsafe { (*cb_ptr).needs_render.swap(false, Ordering::AcqRel) };
                    if (signaled || mpv.needs_render()) && has_loaded_file {
                        let need = (render_w as usize) * (render_h as usize) * 4;
                        if sw_buf.len() < need {
                            sw_buf.resize(need, 0);
                        }
                        if mpv.render_rgb0(render_w as i32, render_h as i32, &mut sw_buf[..need]).is_ok() {
                            // Ensure opaque alpha byte for egui/wgpu RGBA upload
                            for px in sw_buf[..need].chunks_exact_mut(4) {
                                px[3] = 255;
                            }
                            generation = generation.wrapping_add(1);
                            let mut f = frame_clone.lock();
                            *f = Some(VideoFrameBuffer {
                                width: render_w,
                                height: render_h,
                                pixels: sw_buf[..need].to_vec(),
                                generation,
                            });
                        }
                    }

                    // Poll position/duration ~10Hz
                    if has_loaded_file && last_poll.elapsed() >= Duration::from_millis(100) {
                        last_poll = Instant::now();
                        let pos = mpv.get_property_double("time-pos").unwrap_or(0.0);
                        let dur = mpv.get_property_double("duration").unwrap_or(0.0);
                        let paused = mpv.get_property_flag("pause").unwrap_or(false);
                        let mut st = state_clone.lock();
                        st.position = pos;
                        if dur > 0.0 {
                            st.duration = dur;
                        }
                        if !matches!(st.status, Some(PlaybackStatus::Loading)) {
                            st.status = Some(if paused {
                                PlaybackStatus::Paused
                            } else {
                                PlaybackStatus::Playing
                            });
                        }
                    }

                    // Refresh track list periodically
                    if has_loaded_file && last_track_poll.elapsed() >= Duration::from_secs(2) {
                        last_track_poll = Instant::now();
                        state_clone.lock().props = read_media_props(&mpv);
                    }

                    std::thread::sleep(Duration::from_millis(8));
                }

                drop(mpv);
                unsafe { drop(Box::from_raw(cb_ptr)); }
            })
            .ok();

        match init_rx.recv_timeout(Duration::from_secs(6)) {
            Ok(Ok(ver)) => Self {
                tx,
                frame,
                state,
                available: true,
                mpv_version: ver,
            },
            Ok(Err(e)) => {
                diag.error("video", format!("libmpv init error: {}", e));
                diag.set_mpv_status("Init failed");
                Self {
                    tx,
                    frame,
                    state,
                    available: false,
                    mpv_version: String::new(),
                }
            }
            Err(_) => {
                diag.error("video", "libmpv init timed out");
                diag.set_mpv_status("Init timeout");
                Self {
                    tx,
                    frame,
                    state,
                    available: false,
                    mpv_version: String::new(),
                }
            }
        }
    }

    pub fn send(&self, cmd: VideoCmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(VideoCmd::Shutdown);
    }
}

fn read_media_props(mpv: &MpvInstance) -> ActiveMediaProps {
    let mut props = ActiveMediaProps {
        width: mpv.get_property_int("width").unwrap_or(0).max(0) as u32,
        height: mpv.get_property_int("height").unwrap_or(0).max(0) as u32,
        video_codec: mpv.get_property_string("video-codec").unwrap_or_default(),
        audio_codec: mpv.get_property_string("audio-codec-name").unwrap_or_default(),
        sample_rate: mpv
            .get_property_int("audio-params/samplerate")
            .unwrap_or(0)
            .max(0) as u32,
        channels: mpv
            .get_property_int("audio-params/channel-count")
            .unwrap_or(0)
            .max(0) as u32,
        bitrate_kbps: (mpv.get_property_double("video-bitrate").unwrap_or(0.0) / 1000.0)
            .max(0.0) as u32,
        fps: mpv.get_property_double("estimated-vf-fps").unwrap_or(0.0),
        hwdec_current: mpv.get_property_string("hwdec-current").unwrap_or_default(),
        file_format: mpv.get_property_string("file-format").unwrap_or_default(),
        ..Default::default()
    };

    let count = mpv.get_property_int("track-list/count").unwrap_or(0).clamp(0, 64);
    for i in 0..count {
        let prefix = format!("track-list/{}", i);
        let ttype = mpv.get_property_string(&format!("{}/type", prefix)).unwrap_or_default();
        let id = mpv.get_property_int(&format!("{}/id", prefix)).unwrap_or(i + 1);
        let title = mpv.get_property_string(&format!("{}/title", prefix)).unwrap_or_default();
        let lang = mpv.get_property_string(&format!("{}/lang", prefix)).unwrap_or_default();
        let codec = mpv.get_property_string(&format!("{}/codec", prefix)).unwrap_or_default();
        let selected = mpv.get_property_flag(&format!("{}/selected", prefix)).unwrap_or(false);
        let is_external = mpv.get_property_flag(&format!("{}/external", prefix)).unwrap_or(false);

        let entry = TrackEntry {
            id,
            title,
            lang,
            codec,
            selected,
            is_external,
        };
        match ttype.as_str() {
            "audio" => props.audio_tracks.push(entry),
            "sub" => props.sub_tracks.push(entry),
            "video" => props.video_tracks.push(entry),
            _ => {}
        }
    }
    props
}
