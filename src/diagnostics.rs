use parking_lot::Mutex;
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: &'static str,
    pub source: &'static str,
    pub message: String,
}

#[derive(Clone)]
pub struct Diagnostics {
    inner: Arc<Mutex<DiagnosticsInner>>,
}

struct DiagnosticsInner {
    entries: VecDeque<LogEntry>,
    log_file: Option<PathBuf>,
    file_enabled: bool,
    pub last_error: Option<String>,
    pub mpv_status: String,
    pub audio_backend: String,
    pub hwdec_active: String,
}

impl Diagnostics {
    pub fn new(logs_dir: Option<PathBuf>, file_enabled: bool) -> Self {
        let log_file = logs_dir.map(|d| d.join("whallie.log"));
        Self {
            inner: Arc::new(Mutex::new(DiagnosticsInner {
                entries: VecDeque::with_capacity(400),
                log_file,
                file_enabled,
                last_error: None,
                mpv_status: "Checking...".into(),
                audio_backend: "WASAPI (cpal)".into(),
                hwdec_active: "Auto".into(),
            })),
        }
    }

    pub fn set_file_logging(&self, enabled: bool) {
        self.inner.lock().file_enabled = enabled;
    }

    pub fn set_mpv_status(&self, s: impl Into<String>) {
        self.inner.lock().mpv_status = s.into();
    }

    pub fn set_hwdec_active(&self, s: impl Into<String>) {
        self.inner.lock().hwdec_active = s.into();
    }

    pub fn info(&self, source: &'static str, msg: impl Into<String>) {
        self.push("INFO", source, msg.into());
    }

    pub fn warn(&self, source: &'static str, msg: impl Into<String>) {
        self.push("WARN", source, msg.into());
    }

    pub fn error(&self, source: &'static str, msg: impl Into<String>) {
        let m = msg.into();
        self.inner.lock().last_error = Some(m.clone());
        self.push("ERROR", source, m);
    }

    fn push(&self, level: &'static str, source: &'static str, message: String) {
        let ts = chrono::Local::now().format("%H:%M:%S%.3f").to_string();
        let line = format!("[{}] [{}] [{}] {}\n", ts, level, source, message);
        let mut inner = self.inner.lock();
        if inner.entries.len() >= 400 {
            inner.entries.pop_front();
        }
        inner.entries.push_back(LogEntry {
            timestamp: ts,
            level,
            source,
            message,
        });
        if inner.file_enabled {
            if let Some(ref path) = inner.log_file {
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = f.write_all(line.as_bytes());
                }
            }
        }
    }

    pub fn entries(&self) -> Vec<LogEntry> {
        self.inner.lock().entries.iter().cloned().collect()
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock();
        inner.entries.clear();
        inner.last_error = None;
    }

    pub fn summary(&self) -> (String, String, String, Option<String>) {
        let inner = self.inner.lock();
        (
            inner.mpv_status.clone(),
            inner.audio_backend.clone(),
            inner.hwdec_active.clone(),
            inner.last_error.clone(),
        )
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        self.inner.lock().log_file.clone()
    }
}
