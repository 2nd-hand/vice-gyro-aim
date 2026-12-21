//! GyroAim.ini beside the plugin, with live reload from disk.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::log;

pub const DEFAULT_YAW: f32 = 20.0;
pub const DEFAULT_PITCH: f32 = 10.0;
pub const MIN_SPEED: f32 = 0.0;
pub const MAX_SPEED: f32 = 100.0;
pub const DEFAULT_ADS: f32 = 0.25;
pub const DEFAULT_DEADZONE: f32 = 0.04;
pub const DEFAULT_SMOOTHING: f32 = 0.35;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub yaw_sensitivity: f32,
    pub pitch_sensitivity: f32,
    pub ads_threshold: f32,
    pub deadzone: f32,
    pub smoothing: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub pause_menu: bool,
    pub toggle_hotkey: u32,
    pub menu_hotkey: u32,
    pub toggle_chord: String,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            yaw_sensitivity: DEFAULT_YAW,
            pitch_sensitivity: DEFAULT_PITCH,
            ads_threshold: DEFAULT_ADS,
            deadzone: DEFAULT_DEADZONE,
            smoothing: DEFAULT_SMOOTHING,
            invert_x: false,
            invert_y: false,
            pause_menu: true,
            toggle_hotkey: 0x73, // F4
            menu_hotkey: 0,
            toggle_chord: String::new(),
            language: "auto".into(),
        }
    }
}

static PATH: OnceLock<PathBuf> = OnceLock::new();
static LIVE: Mutex<Settings> = Mutex::new(Settings {
    enabled: true,
    yaw_sensitivity: DEFAULT_YAW,
    pitch_sensitivity: DEFAULT_PITCH,
    ads_threshold: DEFAULT_ADS,
    deadzone: DEFAULT_DEADZONE,
    smoothing: DEFAULT_SMOOTHING,
    invert_x: false,
    invert_y: false,
    pause_menu: true,
    toggle_hotkey: 0x73,
    menu_hotkey: 0,
    toggle_chord: String::new(),
    language: String::new(),
});
static ENABLED: AtomicBool = AtomicBool::new(true);
static PAUSE_MENU: AtomicBool = AtomicBool::new(true);
static HOTKEY: AtomicU32 = AtomicU32::new(0x73);
static MENU_HOTKEY: AtomicU32 = AtomicU32::new(0);
static LAST_POLL: AtomicU64 = AtomicU64::new(0);
static MTIME: Mutex<Option<SystemTime>> = Mutex::new(None);
static EPOCH: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn init(path: PathBuf) {
    let _ = PATH.set(path.clone());
    if !path.exists() {
        let example = path.with_file_name("GyroAim.ini.example");
        if example.exists() {
            let _ = std::fs::copy(&example, &path);
        } else {
            let _ = std::fs::write(&path, default_ini_text());
        }
    }
    reload_from_disk(true);
}

pub fn snapshot() -> Settings {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn pause_menu_enabled() -> bool {
    PAUSE_MENU.load(Ordering::Relaxed)
}

pub fn hotkey_vk() -> u32 {
    HOTKEY.load(Ordering::Relaxed)
}

pub fn menu_hotkey_vk() -> u32 {
    MENU_HOTKEY.load(Ordering::Relaxed)
}

pub fn language_setting() -> String {
    let lang = LIVE.lock().unwrap_or_else(|e| e.into_inner()).language.clone();
    if lang.is_empty() {
        "auto".into()
    } else {
        lang
    }
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.enabled = on;
    }
    save();
}

pub fn toggle_enabled() {
    set_enabled(!enabled());
}

pub fn apply(settings: Settings) {
    store(settings);
    save();
}

pub fn poll_if_due() {
    let now = now_ms();
    let last = LAST_POLL.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 500 {
        return;
    }
    LAST_POLL.store(now, Ordering::Relaxed);
    reload_from_disk(false);
}

fn store(settings: Settings) {
    ENABLED.store(settings.enabled, Ordering::Relaxed);
    PAUSE_MENU.store(settings.pause_menu, Ordering::Relaxed);
    HOTKEY.store(settings.toggle_hotkey, Ordering::Relaxed);
    MENU_HOTKEY.store(settings.menu_hotkey, Ordering::Relaxed);
    *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = settings;
}

fn reload_from_disk(force: bool) {
    let Some(path) = PATH.get() else {
        return;
    };
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    {
        let mut last = MTIME.lock().unwrap_or_else(|e| e.into_inner());
        if !force && *last == mtime {
            return;
        }
        *last = mtime;
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return,
    };
    let (settings, warnings) = parse_ini(&text);
    for w in warnings {
        log::line(&format!("GyroAim: {w}"));
    }
    store(settings);
}

fn save() {
    let Some(path) = PATH.get() else {
        return;
    };
    let settings = snapshot();
    let text = format_ini(&settings);
    if std::fs::write(path, text).is_ok() {
        if let Ok(mtime) = std::fs::metadata(path).and_then(|m| m.modified()) {
            *MTIME.lock().unwrap_or_else(|e| e.into_inner()) = Some(mtime);
        }
    }
}

pub fn parse_ini(text: &str) -> (Settings, Vec<String>) {
    let mut s = Settings::default();
    let mut warnings = Vec::new();
    for raw in text.lines() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            warnings.push(format!("ignored line `{raw}`"));
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "enabled" => s.enabled = parse_bool(value, true, &mut warnings, "enabled"),
            "yaw_sensitivity" => {
                s.yaw_sensitivity = parse_speed(value, DEFAULT_YAW, &mut warnings, "yaw_sensitivity")
            }
            "pitch_sensitivity" => {
                s.pitch_sensitivity = parse_speed(value, DEFAULT_PITCH, &mut warnings, "pitch_sensitivity")
            }
            "ads_threshold" => {
                s.ads_threshold = parse_f32(value, DEFAULT_ADS, 0.05, 0.95, &mut warnings, "ads_threshold")
            }
            "deadzone" => s.deadzone = parse_f32(value, DEFAULT_DEADZONE, 0.0, 2.0, &mut warnings, "deadzone"),
            "smoothing" => {
                s.smoothing = parse_f32(value, DEFAULT_SMOOTHING, 0.0, 0.95, &mut warnings, "smoothing")
            }
            "invert_x" => s.invert_x = parse_bool(value, false, &mut warnings, "invert_x"),
            "invert_y" => s.invert_y = parse_bool(value, false, &mut warnings, "invert_y"),
            "pause_menu" => s.pause_menu = parse_bool(value, true, &mut warnings, "pause_menu"),
            "toggle_hotkey" => match parse_vk(value) {
                Some(vk) => s.toggle_hotkey = vk,
                None => warnings.push(format!("toggle_hotkey `{value}` is not a key, using F4")),
            },
            "menu_hotkey" => match parse_vk(value) {
                Some(vk) => s.menu_hotkey = vk,
                None => warnings.push(format!("menu_hotkey `{value}` is not a key, using None")),
            },
            "toggle_chord" => s.toggle_chord = value.to_ascii_lowercase(),
            "language" => {
                let code = value.trim().to_ascii_lowercase();
                if code == "auto" || crate::locale::Lang::from_code(&code).is_some() {
                    s.language = if code.is_empty() { "auto".into() } else { code };
                } else {
                    warnings.push(format!("language `{value}` is unknown, using auto"));
                    s.language = "auto".into();
                }
            }
            _ => warnings.push(format!("unknown key `{key}`")),
        }
    }
    (s, warnings)
}

fn parse_bool(value: &str, default: bool, warnings: &mut Vec<String>, key: &str) -> bool {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => true,
        "0" | "false" | "off" | "no" => false,
        _ => {
            warnings.push(format!("{key} `{value}` is not 0/1, using {default}"));
            default
        }
    }
}

fn parse_f32(value: &str, default: f32, min: f32, max: f32, warnings: &mut Vec<String>, key: &str) -> f32 {
    match value.parse::<f32>() {
        Ok(v) if v.is_finite() => v.clamp(min, max),
        _ => {
            warnings.push(format!("{key} `{value}` is invalid, using {default}"));
            default
        }
    }
}

fn parse_speed(value: &str, default: f32, warnings: &mut Vec<String>, key: &str) -> f32 {
    match value.parse::<f32>() {
        Ok(v) if v.is_finite() => v.round().clamp(MIN_SPEED, MAX_SPEED),
        _ => {
            warnings.push(format!("{key} `{value}` is invalid, using {default}"));
            default
        }
    }
}

pub fn parse_vk(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_uppercase();
    if n.is_empty() || n == "NONE" || n == "0" || n == "-" {
        return Some(0);
    }
    if let Some(rest) = n.strip_prefix('F') {
        if let Ok(num) = rest.parse::<u32>() {
            if (1..=24).contains(&num) {
                return Some(0x70 + num - 1);
            }
        }
    }
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_alphanumeric() {
            return Some(u32::from(c));
        }
    }
    None
}

pub fn format_ini(s: &Settings) -> String {
    format!(
        "; GyroAim settings. Live-reloaded.\n\
         enabled = {}\n\
         yaw_sensitivity = {:.0}\n\
         pitch_sensitivity = {:.0}\n\
         ads_threshold = {:.3}\n\
         deadzone = {:.3}\n\
         smoothing = {:.3}\n\
         invert_x = {}\n\
         invert_y = {}\n\
         pause_menu = {}\n\
         toggle_hotkey = {}\n\
         menu_hotkey = {}\n\
         toggle_chord = {}\n\
         language = {}\n",
        u8::from(s.enabled),
        s.yaw_sensitivity,
        s.pitch_sensitivity,
        s.ads_threshold,
        s.deadzone,
        s.smoothing,
        u8::from(s.invert_x),
        u8::from(s.invert_y),
        u8::from(s.pause_menu),
        vk_name(s.toggle_hotkey),
        vk_name(s.menu_hotkey),
        s.toggle_chord,
        if s.language.is_empty() { "auto" } else { s.language.as_str() }
    )
}

pub fn vk_name(vk: u32) -> String {
    if (0x70..=0x87).contains(&vk) {
        format!("F{}", vk - 0x70 + 1)
    } else if (0x30..=0x5A).contains(&vk) {
        char::from_u32(vk).unwrap_or('?').to_string()
    } else if vk == 0 {
        "None".into()
    } else {
        format!("VK{vk}")
    }
}

pub fn bindable_vks() -> impl Iterator<Item = u32> {
    (0x70..=0x7B)
        .chain(0x30..=0x39)
        .chain(0x41..=0x5A)
        .chain([0x2D, 0x2E, 0x24, 0x23, 0x21, 0x22, 0x14, 0x91, 0x13])
}

fn default_ini_text() -> String {
    format_ini(&Settings::default())
}

pub fn step_f32(value: f32, delta: f32, min: f32, max: f32) -> f32 {
    (value + delta).clamp(min, max)
}

#[allow(dead_code)]
pub fn poll_interval() -> Duration {
    Duration::from_millis(500)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_empty() {
        let (s, w) = parse_ini("");
        assert!(w.is_empty());
        assert_eq!(s, Settings::default());
        assert_eq!(s.menu_hotkey, 0);
    }

    #[test]
    fn menu_hotkey_none_is_unbound() {
        let (s, w) = parse_ini("menu_hotkey = None\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.menu_hotkey, 0);
        let (s, w) = parse_ini("menu_hotkey =\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.menu_hotkey, 0);
    }

    #[test]
    fn reads_all_keys() {
        let (s, w) = parse_ini(
            "enabled = 0\nyaw_sensitivity = 12\npitch_sensitivity = 7\nads_threshold = 0.4\n\
             deadzone = 0.1\nsmoothing = 0.2\ninvert_x = 1\ninvert_y = true\npause_menu = off\n\
             toggle_hotkey = F6\nmenu_hotkey = F7\ntoggle_chord = dpad_up+triangle\n\
             language = ru\n",
        );
        assert!(w.is_empty(), "{w:?}");
        assert!(!s.enabled);
        assert!((s.yaw_sensitivity - 12.0).abs() < 1e-5);
        assert!((s.pitch_sensitivity - 7.0).abs() < 1e-5);
        assert!((s.ads_threshold - 0.4).abs() < 1e-5);
        assert!(s.invert_x && s.invert_y);
        assert!(!s.pause_menu);
        assert_eq!(s.toggle_hotkey, 0x75);
        assert_eq!(s.menu_hotkey, 0x76);
        assert_eq!(s.toggle_chord, "dpad_up+triangle");
        assert_eq!(s.language, "ru");
    }

    #[test]
    fn clamps_and_recovers_bad_values() {
        let (s, w) = parse_ini("yaw_sensitivity = nope\nads_threshold = 9\nsmoothing = -1\n");
        assert!(!w.is_empty());
        assert!((s.yaw_sensitivity - DEFAULT_YAW).abs() < 1e-5);
        assert!((s.ads_threshold - 0.95).abs() < 1e-5);
        assert!((s.smoothing - 0.0).abs() < 1e-5);
    }

    #[test]
    fn speed_rounds_and_clamps_to_0_100() {
        let (s, w) = parse_ini("yaw_sensitivity = 2.6\npitch_sensitivity = 101\n");
        assert!(w.is_empty(), "{w:?}");
        assert!((s.yaw_sensitivity - 3.0).abs() < 1e-5);
        assert!((s.pitch_sensitivity - 100.0).abs() < 1e-5);
        let (s, _) = parse_ini("yaw_sensitivity = -4\n");
        assert!((s.yaw_sensitivity - 0.0).abs() < 1e-5);
    }
}
