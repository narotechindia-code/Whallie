use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShortcutAction {
    PlayPause,
    Stop,
    SeekBackward10,
    SeekForward10,
    PreviousTrack,
    NextTrack,
    VolumeUp,
    VolumeDown,
    Mute,
    ZoomIn,
    ZoomOut,
    RotateVideo,
    Fullscreen,
    ToggleVisualizer,
    ToggleAmbience,
    OpenFile,
    OpenFolder,
    OpenStream,
    ToggleEqualizer,
    MediaInfo,
    Screenshot,
    Quit,
    EscapeOverlay,
    VideoPosLeft,
    VideoPosRight,
    VideoPosUp,
    VideoPosDown,
    VideoPosReset,
}

impl ShortcutAction {
    pub const ALL: &'static [ShortcutAction] = &[
        ShortcutAction::PlayPause,
        ShortcutAction::Stop,
        ShortcutAction::SeekBackward10,
        ShortcutAction::SeekForward10,
        ShortcutAction::PreviousTrack,
        ShortcutAction::NextTrack,
        ShortcutAction::VolumeUp,
        ShortcutAction::VolumeDown,
        ShortcutAction::Mute,
        ShortcutAction::ZoomIn,
        ShortcutAction::ZoomOut,
        ShortcutAction::RotateVideo,
        ShortcutAction::Fullscreen,
        ShortcutAction::ToggleVisualizer,
        ShortcutAction::ToggleAmbience,
        ShortcutAction::OpenFile,
        ShortcutAction::OpenFolder,
        ShortcutAction::OpenStream,
        ShortcutAction::ToggleEqualizer,
        ShortcutAction::MediaInfo,
        ShortcutAction::Screenshot,
        ShortcutAction::Quit,
        ShortcutAction::EscapeOverlay,
        ShortcutAction::VideoPosLeft,
        ShortcutAction::VideoPosRight,
        ShortcutAction::VideoPosUp,
        ShortcutAction::VideoPosDown,
        ShortcutAction::VideoPosReset,
    ];

    pub const NUMPAD_ASSIGNABLE: &'static [Option<ShortcutAction>] = &[
        None,
        Some(ShortcutAction::PlayPause),
        Some(ShortcutAction::NextTrack),
        Some(ShortcutAction::PreviousTrack),
        Some(ShortcutAction::SeekForward10),
        Some(ShortcutAction::SeekBackward10),
        Some(ShortcutAction::VolumeUp),
        Some(ShortcutAction::VolumeDown),
        Some(ShortcutAction::Mute),
        Some(ShortcutAction::Fullscreen),
        Some(ShortcutAction::ZoomIn),
        Some(ShortcutAction::ZoomOut),
        Some(ShortcutAction::RotateVideo),
        Some(ShortcutAction::ToggleVisualizer),
        Some(ShortcutAction::ToggleAmbience),
        Some(ShortcutAction::Stop),
        Some(ShortcutAction::Screenshot),
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::PlayPause => "Play / Pause",
            Self::Stop => "Stop Playback",
            Self::SeekBackward10 => "Seek Backward 10s",
            Self::SeekForward10 => "Seek Forward 10s",
            Self::PreviousTrack => "Previous Track / Video",
            Self::NextTrack => "Next Track / Video",
            Self::VolumeUp => "Volume Up",
            Self::VolumeDown => "Volume Down",
            Self::Mute => "Mute / Unmute",
            Self::ZoomIn => "Zoom In",
            Self::ZoomOut => "Zoom Out",
            Self::RotateVideo => "Rotate Video 90°",
            Self::Fullscreen => "Toggle Fullscreen",
            Self::ToggleVisualizer => "Toggle Aurora Visualizer",
            Self::ToggleAmbience => "Toggle Ambience Mode",
            Self::OpenFile => "Open File",
            Self::OpenFolder => "Open Folder",
            Self::OpenStream => "Open Network Stream",
            Self::ToggleEqualizer => "Equalizer",
            Self::MediaInfo => "Media Information",
            Self::Screenshot => "Capture Screenshot",
            Self::Quit => "Quit Whallie",
            Self::EscapeOverlay => "Exit Fullscreen / Close Overlay",
            Self::VideoPosLeft => "Video Pan Left",
            Self::VideoPosRight => "Video Pan Right",
            Self::VideoPosUp => "Video Pan Up",
            Self::VideoPosDown => "Video Pan Down",
            Self::VideoPosReset => "Reset Video Pan",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyCombo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String, // e.g. "Space", "ArrowLeft", "F", "Num0"
    pub enabled: bool,
}

impl KeyCombo {
    pub fn new(ctrl: bool, shift: bool, alt: bool, key: &str) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            key: key.to_string(),
            enabled: true,
        }
    }

    pub fn display(&self) -> String {
        if self.key.is_empty() {
            return "Unassigned".to_string();
        }
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(&self.key);
        parts.join(" + ")
    }

    pub fn matches_signature(&self, ctrl: bool, shift: bool, alt: bool, key_name: &str) -> bool {
        self.enabled
            && self.ctrl == ctrl
            && self.shift == shift
            && self.alt == alt
            && self.key.eq_ignore_ascii_case(key_name)
    }
}

pub const NUMPAD_KEYS: &[&str] = &[
    "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9", "NumAdd",
    "NumSubtract", "NumMultiply", "NumDivide", "NumDecimal", "NumEnter",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutConfig {
    pub bindings: HashMap<ShortcutAction, KeyCombo>,
    pub numpad: HashMap<String, Option<ShortcutAction>>,
    pub ctrl_arrow_pan_enabled: bool,
    pub num_lock_aware: bool,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        let mut b = HashMap::new();
        b.insert(ShortcutAction::PlayPause, KeyCombo::new(false, false, false, "Space"));
        b.insert(ShortcutAction::SeekBackward10, KeyCombo::new(false, false, false, "ArrowLeft"));
        b.insert(ShortcutAction::SeekForward10, KeyCombo::new(false, false, false, "ArrowRight"));
        b.insert(ShortcutAction::PreviousTrack, KeyCombo::new(false, true, false, "ArrowLeft"));
        b.insert(ShortcutAction::NextTrack, KeyCombo::new(false, true, false, "ArrowRight"));
        b.insert(ShortcutAction::VolumeUp, KeyCombo::new(false, false, false, "ArrowUp"));
        b.insert(ShortcutAction::VolumeDown, KeyCombo::new(false, false, false, "ArrowDown"));
        b.insert(ShortcutAction::ZoomIn, KeyCombo::new(false, true, false, "ArrowUp"));
        b.insert(ShortcutAction::ZoomOut, KeyCombo::new(false, true, false, "ArrowDown"));
        b.insert(ShortcutAction::RotateVideo, KeyCombo::new(false, false, false, "R"));
        b.insert(ShortcutAction::Fullscreen, KeyCombo::new(false, false, false, "F"));
        b.insert(ShortcutAction::Mute, KeyCombo::new(false, false, false, "M"));
        b.insert(ShortcutAction::ToggleVisualizer, KeyCombo::new(false, false, false, "V"));
        b.insert(ShortcutAction::ToggleAmbience, KeyCombo::new(false, false, false, "A"));
        b.insert(ShortcutAction::OpenFile, KeyCombo::new(true, false, false, "O"));
        b.insert(ShortcutAction::OpenFolder, KeyCombo::new(true, true, false, "O"));
        b.insert(ShortcutAction::OpenStream, KeyCombo::new(true, false, false, "L"));
        b.insert(ShortcutAction::ToggleEqualizer, KeyCombo::new(true, false, false, "E"));
        b.insert(ShortcutAction::MediaInfo, KeyCombo::new(true, false, false, "I"));
        b.insert(ShortcutAction::Screenshot, KeyCombo::new(true, false, false, "S"));
        b.insert(ShortcutAction::Quit, KeyCombo::new(true, false, false, "Q"));
        b.insert(ShortcutAction::EscapeOverlay, KeyCombo::new(false, false, false, "Escape"));
        b.insert(ShortcutAction::Stop, KeyCombo::new(false, true, false, "S"));
        b.insert(ShortcutAction::VideoPosLeft, KeyCombo::new(true, false, false, "ArrowLeft"));
        b.insert(ShortcutAction::VideoPosRight, KeyCombo::new(true, false, false, "ArrowRight"));
        b.insert(ShortcutAction::VideoPosUp, KeyCombo::new(true, false, false, "ArrowUp"));
        b.insert(ShortcutAction::VideoPosDown, KeyCombo::new(true, false, false, "ArrowDown"));
        b.insert(ShortcutAction::VideoPosReset, KeyCombo::new(true, false, false, "0"));

        let mut n = HashMap::new();
        for k in NUMPAD_KEYS {
            n.insert((*k).to_string(), None);
        }
        // Helpful sensible defaults for numpad keys
        n.insert("Num5".into(), Some(ShortcutAction::PlayPause));
        n.insert("Num4".into(), Some(ShortcutAction::SeekBackward10));
        n.insert("Num6".into(), Some(ShortcutAction::SeekForward10));
        n.insert("Num8".into(), Some(ShortcutAction::VolumeUp));
        n.insert("Num2".into(), Some(ShortcutAction::VolumeDown));
        n.insert("Num7".into(), Some(ShortcutAction::PreviousTrack));
        n.insert("Num9".into(), Some(ShortcutAction::NextTrack));
        n.insert("Num0".into(), Some(ShortcutAction::Mute));
        n.insert("Num1".into(), Some(ShortcutAction::ToggleVisualizer));
        n.insert("Num3".into(), Some(ShortcutAction::ToggleAmbience));
        n.insert("NumAdd".into(), Some(ShortcutAction::ZoomIn));
        n.insert("NumSubtract".into(), Some(ShortcutAction::ZoomOut));
        n.insert("NumMultiply".into(), Some(ShortcutAction::RotateVideo));
        n.insert("NumEnter".into(), Some(ShortcutAction::Fullscreen));

        Self {
            bindings: b,
            numpad: n,
            ctrl_arrow_pan_enabled: true,
            num_lock_aware: true,
        }
    }
}

impl ShortcutConfig {
    /// Detects duplicate enabled key combinations across actions.
    pub fn find_conflicts(&self) -> Vec<(String, Vec<ShortcutAction>)> {
        let mut map: HashMap<String, Vec<ShortcutAction>> = HashMap::new();
        for (&action, combo) in &self.bindings {
            if !combo.enabled || combo.key.is_empty() {
                continue;
            }
            if matches!(
                action,
                ShortcutAction::VideoPosLeft
                    | ShortcutAction::VideoPosRight
                    | ShortcutAction::VideoPosUp
                    | ShortcutAction::VideoPosDown
            ) && !self.ctrl_arrow_pan_enabled
            {
                continue;
            }
            map.entry(combo.display().to_ascii_lowercase())
                .or_default()
                .push(action);
        }
        map.into_iter()
            .filter(|(_, acts)| acts.len() > 1)
            .collect()
    }

    pub fn resolve_key(
        &self,
        ctrl: bool,
        shift: bool,
        alt: bool,
        key_name: &str,
    ) -> Option<ShortcutAction> {
        // Check explicit bindings
        for (&action, combo) in &self.bindings {
            if matches!(
                action,
                ShortcutAction::VideoPosLeft
                    | ShortcutAction::VideoPosRight
                    | ShortcutAction::VideoPosUp
                    | ShortcutAction::VideoPosDown
            ) && !self.ctrl_arrow_pan_enabled
            {
                continue;
            }
            if combo.matches_signature(ctrl, shift, alt, key_name) {
                return Some(action);
            }
        }
        None
    }

    pub fn resolve_numpad(&self, numpad_name: &str) -> Option<ShortcutAction> {
        self.numpad.get(numpad_name).copied().flatten()
    }
}

pub fn egui_key_to_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::Space => "Space",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::Escape => "Escape",
        Key::Enter => "Enter",
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::Plus => "NumAdd",
        Key::Minus => "NumSubtract",
        _ => return None,
    })
}
