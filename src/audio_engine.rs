//! Native Rust audio playback engine using `symphonia` (decoding) + `cpal` (WASAPI output)
//! + custom real-time DSP pipeline + FFT analyzer tap.

use crate::diagnostics::Diagnostics;
use crate::dsp::DspProcessor;
use crate::models::{
    ActiveMediaProps, AmbienceConfig, EqualizerConfig, FftTapPoint, PlaybackStatus,
};
use crate::visualizer::AudioAnalyzer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub enum AudioCmd {
    Load { path: String, start_pos: f64, paused: bool },
    Play,
    Pause,
    TogglePause,
    Stop,
    SeekAbs(f64),
    SetSpeed(f32),
    SetDevice(String),
    Shutdown,
}

#[derive(Clone)]
pub struct AudioSharedParams {
    pub volume: Arc<AtomicU32>, // f32 bits
    pub muted: Arc<AtomicBool>,
    pub speed: Arc<AtomicU32>, // f32 bits
    pub eq: Arc<Mutex<EqualizerConfig>>,
    pub ambience: Arc<Mutex<AmbienceConfig>>,
    pub tap_point: Arc<Mutex<FftTapPoint>>,
}

impl AudioSharedParams {
    pub fn new(eq: EqualizerConfig, ambience: AmbienceConfig, tap_point: FftTapPoint) -> Self {
        Self {
            volume: Arc::new(AtomicU32::new(0.85f32.to_bits())),
            muted: Arc::new(AtomicBool::new(false)),
            speed: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            eq: Arc::new(Mutex::new(eq)),
            ambience: Arc::new(Mutex::new(ambience)),
            tap_point: Arc::new(Mutex::new(tap_point)),
        }
    }
    pub fn set_volume(&self, v: f32) {
        self.volume.store(v.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    }
    pub fn set_muted(&self, m: bool) {
        self.muted.store(m, Ordering::Relaxed);
    }
    pub fn set_speed(&self, s: f32) {
        self.speed.store(s.clamp(0.25, 4.0).to_bits(), Ordering::Relaxed);
    }
}

#[derive(Clone, Default)]
pub struct AudioStateSnapshot {
    pub status: Option<PlaybackStatus>,
    pub position: f64,
    pub duration: f64,
    pub props: ActiveMediaProps,
    pub finished_eof: bool,
    pub error: Option<String>,
    pub fallback_needed: Option<String>,
}

struct PcmQueue {
    data: VecDeque<f32>, // interleaved stereo f32 at device sample rate
    frames_played: u64,
    seek_base_secs: f64,
    decoder_eof: bool,
}

pub struct AudioEngine {
    tx: Sender<AudioCmd>,
    pub state: Arc<Mutex<AudioStateSnapshot>>,
    pub params: AudioSharedParams,
}

impl AudioEngine {
    pub fn spawn(
        analyzer: AudioAnalyzer,
        eq: EqualizerConfig,
        ambience: AmbienceConfig,
        tap_point: FftTapPoint,
        device_name: String,
        diag: Diagnostics,
    ) -> Self {
        let (tx, rx): (Sender<AudioCmd>, Receiver<AudioCmd>) = unbounded();
        let state = Arc::new(Mutex::new(AudioStateSnapshot {
            status: Some(PlaybackStatus::Stopped),
            ..Default::default()
        }));
        let params = AudioSharedParams::new(eq, ambience, tap_point);

        let st_clone = Arc::clone(&state);
        let params_clone = params.clone();

        std::thread::Builder::new()
            .name("whallie-audio".into())
            .spawn(move || {
                audio_thread_main(rx, st_clone, params_clone, analyzer, device_name, diag);
            })
            .ok();

        Self { tx, state, params }
    }

    pub fn send(&self, cmd: AudioCmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(AudioCmd::Shutdown);
    }
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                if !name.trim().is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

fn open_output_stream(
    preferred_name: &str,
    queue: Arc<Mutex<PcmQueue>>,
    params: AudioSharedParams,
    analyzer: AudioAnalyzer,
    is_playing: Arc<AtomicBool>,
    diag: &Diagnostics,
) -> Option<(Stream, u32, String)> {
    let host = cpal::default_host();
    let device = if !preferred_name.trim().is_empty() {
        host.output_devices()
            .ok()
            .and_then(|mut it| {
                it.find(|d| d.name().map(|n| n == preferred_name).unwrap_or(false))
            })
            .or_else(|| host.default_output_device())
    } else {
        host.default_output_device()
    }?;

    let dev_name = device.name().unwrap_or_else(|_| "Default Output".into());
    let supported = device.default_output_config().ok()?;
    let sample_format = supported.sample_format();
    let cfg: StreamConfig = supported.into();
    let out_sr = cfg.sample_rate.0;
    let out_ch = cfg.channels as usize;
    analyzer.set_sample_rate(out_sr);

    let mut dsp = DspProcessor::new(out_sr);
    let mut stereo_scratch: Vec<f32> = Vec::with_capacity(4096);

    let err_diag = diag.clone();
    let err_fn = move |err| {
        err_diag.warn("audio", format!("Output stream error: {}", err));
    };

    macro_rules! build_stream {
        ($sample_ty:ty, $convert:expr) => {{
            let stream = device.build_output_stream(
                &cfg,
                move |out: &mut [$sample_ty], _| {
                    let frames = out.len() / out_ch.max(1);
                    let needed = frames * 2;
                    stereo_scratch.clear();
                    stereo_scratch.resize(needed, 0.0);

                    let playing = is_playing.load(Ordering::Relaxed);
                    if playing {
                        let mut q = queue.lock();
                        let avail = q.data.len();
                        let take = avail.min(needed);
                        for i in 0..take {
                            stereo_scratch[i] = q.data.pop_front().unwrap_or(0.0);
                        }
                        if take > 0 {
                            q.frames_played += (take / 2) as u64;
                        }
                    }

                    let eq = params.eq.lock().clone();
                    let amb = params.ambience.lock().clone();
                    let tap = *params.tap_point.lock();
                    let vol = if params.muted.load(Ordering::Relaxed) {
                        0.0
                    } else {
                        f32::from_bits(params.volume.load(Ordering::Relaxed))
                    };

                    if playing {
                        dsp.process_block(
                            &mut stereo_scratch,
                            &eq,
                            &amb,
                            vol,
                            |s| {
                                if tap == FftTapPoint::PreDsp {
                                    analyzer.push_mono(s);
                                }
                            },
                            |s| {
                                if tap == FftTapPoint::PostDsp {
                                    analyzer.push_mono(s);
                                }
                            },
                        );
                    }

                    for f in 0..frames {
                        let l = stereo_scratch[f * 2];
                        let r = stereo_scratch[f * 2 + 1];
                        let base = f * out_ch;
                        if out_ch == 1 {
                            out[base] = ($convert)(0.5 * (l + r));
                        } else {
                            out[base] = ($convert)(l);
                            out[base + 1] = ($convert)(r);
                            for c in 2..out_ch {
                                out[base + c] = ($convert)(0.0);
                            }
                        }
                    }
                },
                err_fn,
                None,
            );
            stream.ok()
        }};
    }

    let stream = match sample_format {
        SampleFormat::F32 => build_stream!(f32, |x: f32| x),
        SampleFormat::I16 => build_stream!(i16, |x: f32| (x.clamp(-1.0, 1.0) * 32767.0) as i16),
        SampleFormat::U16 => {
            build_stream!(u16, |x: f32| ((x.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0) as u16)
        }
        _ => return None,
    }?;
    let _ = stream.play();
    diag.info("audio", format!("WASAPI output: {} ({} Hz, {} ch)", dev_name, out_sr, out_ch));
    Some((stream, out_sr, dev_name))
}

struct ActiveDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    src_sr: u32,
    src_ch: usize,
    duration_secs: f64,
    codec_name: String,
    resample_phase: f64,
    last_frame: (f32, f32),
    sample_buf: Option<SampleBuffer<f32>>,
}

impl ActiveDecoder {
    fn open(path: &str) -> Result<Self, String> {
        let p = Path::new(path);
        let file = File::open(p).map_err(|e| format!("Cannot open file: {}", e))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
            .map_err(|e| format!("Unsupported format: {}", e))?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "No decodable audio track found".to_string())?;

        let track_id = track.id;
        let cp = track.codec_params.clone();
        let src_sr = cp.sample_rate.unwrap_or(44100);
        let src_ch = cp.channels.map(|c| c.count()).unwrap_or(2);
        let duration_secs = cp
            .n_frames
            .zip(cp.time_base)
            .map(|(n, tb)| {
                let t = tb.calc_time(n);
                t.seconds as f64 + t.frac
            })
            .or_else(|| cp.n_frames.map(|n| n as f64 / src_sr.max(1) as f64))
            .unwrap_or(0.0);

        let codec_name = symphonia::default::get_codecs()
            .get_codec(cp.codec)
            .map(|c| c.short_name.to_uppercase())
            .unwrap_or_else(|| "PCM".into());

        let decoder = symphonia::default::get_codecs()
            .make(&cp, &DecoderOptions::default())
            .map_err(|e| format!("Decoder init failed: {}", e))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            src_sr,
            src_ch,
            duration_secs,
            codec_name,
            resample_phase: 0.0,
            last_frame: (0.0, 0.0),
            sample_buf: None,
        })
    }

    fn seek(&mut self, secs: f64) -> Result<f64, String> {
        let clamped = secs.max(0.0);
        let time = Time::new(clamped.floor() as u64, clamped.fract());
        let res = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(self.track_id),
            },
        );
        self.decoder.reset();
        self.resample_phase = 0.0;
        match res {
            Ok(s) => Ok(s.actual_ts as f64 / self.src_sr.max(1) as f64),
            Err(e) => Err(format!("Seek failed: {}", e)),
        }
    }

    /// Decodes one packet, linearly resamples to `(out_sr, speed)`, returns interleaved stereo f32.
    /// Returns `Ok(None)` on EOF.
    fn decode_next(&mut self, out_sr: u32, speed: f32) -> Result<Option<Vec<f32>>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => return Err(format!("Read error: {}", e)),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                Err(SymError::DecodeError(_)) => continue,
                Err(SymError::IoError(_)) => return Ok(None),
                Err(e) => return Err(format!("Decode error: {}", e)),
            };

            let spec = *decoded.spec();
            let capacity = decoded.capacity() as u64;
            let buf = self
                .sample_buf
                .get_or_insert_with(|| SampleBuffer::<f32>::new(capacity, spec));
            buf.copy_interleaved_ref(decoded);
            let samples = buf.samples();
            let ch = spec.channels.count().max(1);
            let src_frames = samples.len() / ch;
            if src_frames == 0 {
                continue;
            }

            let step = (self.src_sr as f64 / out_sr.max(1) as f64) * speed.clamp(0.25, 4.0) as f64;
            let mut out = Vec::with_capacity(((src_frames as f64 / step) as usize + 4) * 2);

            let read_stereo = |idx: usize| -> (f32, f32) {
                let base = idx * ch;
                let l = samples[base];
                let r = if ch >= 2 { samples[base + 1] } else { l };
                (l, r)
            };

            let mut phase = self.resample_phase;
            while phase < src_frames as f64 {
                let i0 = phase.floor() as usize;
                let frac = (phase - i0 as f64) as f32;
                let (l0, r0) = if i0 == 0 && self.resample_phase < 0.0 {
                    self.last_frame
                } else {
                    read_stereo(i0.min(src_frames - 1))
                };
                let (l1, r1) = read_stereo((i0 + 1).min(src_frames - 1));
                out.push(l0 + (l1 - l0) * frac);
                out.push(r0 + (r1 - r0) * frac);
                phase += step;
            }
            self.resample_phase = phase - src_frames as f64;
            self.last_frame = read_stereo(src_frames - 1);
            return Ok(Some(out));
        }
    }
}

fn audio_thread_main(
    rx: Receiver<AudioCmd>,
    state: Arc<Mutex<AudioStateSnapshot>>,
    params: AudioSharedParams,
    analyzer: AudioAnalyzer,
    initial_device: String,
    diag: Diagnostics,
) {
    let queue = Arc::new(Mutex::new(PcmQueue {
        data: VecDeque::with_capacity(48000 * 4),
        frames_played: 0,
        seek_base_secs: 0.0,
        decoder_eof: false,
    }));
    let is_playing = Arc::new(AtomicBool::new(false));
    let mut current_device = initial_device;
    let mut stream_holder = open_output_stream(
        &current_device,
        Arc::clone(&queue),
        params.clone(),
        analyzer.clone(),
        Arc::clone(&is_playing),
        &diag,
    );
    let mut out_sr = stream_holder.as_ref().map(|s| s.1).unwrap_or(48000);
    let mut decoder: Option<ActiveDecoder> = None;
    let mut last_ui_sync = std::time::Instant::now();

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                AudioCmd::Shutdown => {
                    is_playing.store(false, Ordering::Relaxed);
                    drop(stream_holder);
                    return;
                }
                AudioCmd::Load { path, start_pos, paused } => {
                    is_playing.store(false, Ordering::Relaxed);
                    {
                        let mut q = queue.lock();
                        q.data.clear();
                        q.frames_played = 0;
                        q.seek_base_secs = start_pos.max(0.0);
                        q.decoder_eof = false;
                    }
                    analyzer.set_active(false);
                    match ActiveDecoder::open(&path) {
                        Ok(mut dec) => {
                            if start_pos > 0.5 {
                                let _ = dec.seek(start_pos);
                            }
                            let props = ActiveMediaProps {
                                audio_codec: dec.codec_name.clone(),
                                sample_rate: dec.src_sr,
                                channels: dec.src_ch as u32,
                                ..Default::default()
                            };
                            let dur = dec.duration_secs;
                            decoder = Some(dec);
                            let mut st = state.lock();
                            st.duration = dur;
                            st.position = start_pos.max(0.0);
                            st.props = props;
                            st.finished_eof = false;
                            st.error = None;
                            st.fallback_needed = None;
                            st.status = Some(if paused {
                                PlaybackStatus::Paused
                            } else {
                                PlaybackStatus::Playing
                            });
                            is_playing.store(!paused, Ordering::Relaxed);
                        }
                        Err(err) => {
                            // Signal UI to seamlessly fall back to libmpv for unsupported codecs (e.g. Opus/WMA/AC3)
                            diag.info("audio", format!("Symphonia fallback to libmpv for {}: {}", path, err));
                            decoder = None;
                            let mut st = state.lock();
                            st.fallback_needed = Some(path);
                            st.status = Some(PlaybackStatus::Stopped);
                        }
                    }
                }
                AudioCmd::Play => {
                    if decoder.is_some() {
                        is_playing.store(true, Ordering::Relaxed);
                        state.lock().status = Some(PlaybackStatus::Playing);
                    }
                }
                AudioCmd::Pause => {
                    is_playing.store(false, Ordering::Relaxed);
                    if decoder.is_some() {
                        state.lock().status = Some(PlaybackStatus::Paused);
                    }
                }
                AudioCmd::TogglePause => {
                    if decoder.is_some() {
                        let next = !is_playing.load(Ordering::Relaxed);
                        is_playing.store(next, Ordering::Relaxed);
                        state.lock().status = Some(if next {
                            PlaybackStatus::Playing
                        } else {
                            PlaybackStatus::Paused
                        });
                    }
                }
                AudioCmd::Stop => {
                    is_playing.store(false, Ordering::Relaxed);
                    decoder = None;
                    {
                        let mut q = queue.lock();
                        q.data.clear();
                        q.frames_played = 0;
                        q.seek_base_secs = 0.0;
                        q.decoder_eof = false;
                    }
                    analyzer.set_active(false);
                    let mut st = state.lock();
                    st.status = Some(PlaybackStatus::Stopped);
                    st.position = 0.0;
                    st.duration = 0.0;
                    st.finished_eof = false;
                }
                AudioCmd::SeekAbs(pos) => {
                    if let Some(ref mut dec) = decoder {
                        let target = pos.clamp(0.0, dec.duration_secs.max(pos));
                        if dec.seek(target).is_ok() {
                            let mut q = queue.lock();
                            q.data.clear();
                            q.frames_played = 0;
                            q.seek_base_secs = target;
                            q.decoder_eof = false;
                            state.lock().position = target;
                        }
                    }
                }
                AudioCmd::SetSpeed(spd) => {
                    params.set_speed(spd);
                }
                AudioCmd::SetDevice(dev) => {
                    if dev != current_device {
                        current_device = dev;
                        let was_playing = is_playing.load(Ordering::Relaxed);
                        is_playing.store(false, Ordering::Relaxed);
                        stream_holder = open_output_stream(
                            &current_device,
                            Arc::clone(&queue),
                            params.clone(),
                            analyzer.clone(),
                            Arc::clone(&is_playing),
                            &diag,
                        );
                        if let Some(ref sh) = stream_holder {
                            out_sr = sh.1;
                        }
                        is_playing.store(was_playing && decoder.is_some(), Ordering::Relaxed);
                    }
                }
            }
        }

        // Fill PCM buffer ahead of audio callback (~0.6s target buffer)
        let q_len = queue.lock().data.len();
        let target_buf = (out_sr as usize) * 2; // 1.0 sec stereo buffer
        if let Some(ref mut dec) = decoder {
            if !queue.lock().decoder_eof && q_len < target_buf {
                let speed = f32::from_bits(params.speed.load(Ordering::Relaxed));
                match dec.decode_next(out_sr, speed) {
                    Ok(Some(chunk)) => {
                        queue.lock().data.extend(chunk);
                    }
                    Ok(None) => {
                        queue.lock().decoder_eof = true;
                    }
                    Err(e) => {
                        diag.error("audio", e.clone());
                        queue.lock().decoder_eof = true;
                    }
                }
            }
        }

        // Sync position & EOF
        if last_ui_sync.elapsed() >= std::time::Duration::from_millis(60) {
            last_ui_sync = std::time::Instant::now();
            let (frames_played, base, eof, rem) = {
                let q = queue.lock();
                (q.frames_played, q.seek_base_secs, q.decoder_eof, q.data.len())
            };
            let speed = f32::from_bits(params.speed.load(Ordering::Relaxed)) as f64;
            let pos = base + (frames_played as f64 / out_sr.max(1) as f64) * speed;

            let mut st = state.lock();
            if decoder.is_some() {
                st.position = if st.duration > 0.0 { pos.min(st.duration) } else { pos };
                if eof && rem == 0 && is_playing.load(Ordering::Relaxed) {
                    is_playing.store(false, Ordering::Relaxed);
                    st.finished_eof = true;
                    st.status = Some(PlaybackStatus::Stopped);
                    decoder = None;
                }
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}
