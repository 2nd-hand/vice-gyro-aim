//! Pause-page state and gamepad/keyboard navigation.

use std::sync::OnceLock;
use std::time::Instant;

use crate::config::{self, Settings};
use crate::hid::{self, PAD_A, PAD_B, PAD_DOWN, PAD_LB, PAD_LEFT, PAD_RB, PAD_RIGHT, PAD_UP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Enabled = 0,
    Yaw = 1,
    Pitch = 2,
    Ads = 3,
    Deadzone = 4,
    Smoothing = 5,
    InvertX = 6,
    InvertY = 7,
    MenuKey = 8,
    Reset = 9,
}

impl Row {
    pub const COUNT: usize = 10;

    pub fn from_index(idx: usize) -> Self {
        match idx % Self::COUNT {
            0 => Self::Enabled,
            1 => Self::Yaw,
            2 => Self::Pitch,
            3 => Self::Ads,
            4 => Self::Deadzone,
            5 => Self::Smoothing,
            6 => Self::InvertX,
            7 => Self::InvertY,
            8 => Self::MenuKey,
            _ => Self::Reset,
        }
    }

    pub fn label(self) -> &'static str {
        let s = crate::locale::strings();
        match self {
            Self::Enabled => s.enabled,
            Self::Yaw => s.yaw,
            Self::Pitch => s.pitch,
            Self::Ads => s.ads,
            Self::Deadzone => s.deadzone,
            Self::Smoothing => s.smoothing,
            Self::InvertX => s.invert_x,
            Self::InvertY => s.invert_y,
            Self::MenuKey => s.menu_key,
            Self::Reset => s.reset,
        }
    }

    pub fn hint(self) -> &'static str {
        let s = crate::locale::strings();
        match self {
            Self::Enabled => s.hint_enabled,
            Self::Yaw => s.hint_yaw,
            Self::Pitch => s.hint_pitch,
            Self::Ads => s.hint_ads,
            Self::Deadzone => s.hint_deadzone,
            Self::Smoothing => s.hint_smoothing,
            Self::InvertX => s.hint_invert_x,
            Self::InvertY => s.hint_invert_y,
            Self::MenuKey => s.hint_menu_key,
            Self::Reset => s.hint_reset,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Up,
    Down,
    Left(u8),
    Right(u8),
    Accept,
    Back,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub open: bool,
    pub selected: usize,
    pub close_requested: bool,
    pub listening_bind: bool,
    pub suppress_back: bool,
    pub settings: Settings,
}

impl Page {
    pub fn open_with(&mut self, settings: Settings) {
        self.open = true;
        self.selected = 0;
        self.close_requested = false;
        self.listening_bind = false;
        self.suppress_back = false;
        self.settings = settings;
    }

    pub fn cancel_bind(&mut self) {
        if self.listening_bind {
            self.listening_bind = false;
            self.suppress_back = true;
        }
    }

    pub fn apply(&mut self, action: Action) {
        if self.listening_bind {
            if matches!(action, Action::Back) {
                self.cancel_bind();
            }
            return;
        }
        if self.suppress_back && matches!(action, Action::Back) {
            return;
        }
        match action {
            Action::Up => {
                self.selected = (self.selected + Row::COUNT - 1) % Row::COUNT;
            }
            Action::Down => {
                self.selected = (self.selected + 1) % Row::COUNT;
            }
            Action::Left(step) => self.nudge(-(step as i32)),
            Action::Right(step) => self.nudge(step as i32),
            Action::Accept => {
                match Row::from_index(self.selected) {
                    Row::Reset => {
                        self.settings = Settings::default();
                        config::apply(self.settings.clone());
                    }
                    Row::MenuKey => self.listening_bind = true,
                    _ => self.nudge(1),
                }
            }
            Action::Back => self.close_requested = true,
        }
    }

    pub fn bind_menu_key(&mut self, vk: u32) {
        if !self.listening_bind || vk == 0 {
            return;
        }
        self.settings.menu_hotkey = vk;
        self.listening_bind = false;
        config::apply(self.settings.clone());
    }

    fn nudge(&mut self, dir: i32) {
        let step = dir.signum();
        let big = dir.abs() >= 5;
        match Row::from_index(self.selected) {
            Row::Enabled => self.settings.enabled = !self.settings.enabled,
            Row::Yaw => {
                let d = if big { 10.0 } else { 1.0 } * step as f32;
                self.settings.yaw_sensitivity =
                    config::step_f32(self.settings.yaw_sensitivity, d, config::MIN_SPEED, config::MAX_SPEED)
                        .round();
            }
            Row::Pitch => {
                let d = if big { 10.0 } else { 1.0 } * step as f32;
                self.settings.pitch_sensitivity = config::step_f32(
                    self.settings.pitch_sensitivity,
                    d,
                    config::MIN_SPEED,
                    config::MAX_SPEED,
                )
                .round();
            }
            Row::Ads => {
                let d = if big { 0.10 } else { 0.05 } * step as f32;
                self.settings.ads_threshold = config::step_f32(self.settings.ads_threshold, d, 0.05, 0.95);
            }
            Row::Deadzone => {
                let d = if big { 0.04 } else { 0.01 } * step as f32;
                self.settings.deadzone = config::step_f32(self.settings.deadzone, d, 0.0, 2.0);
            }
            Row::Smoothing => {
                let d = if big { 0.10 } else { 0.05 } * step as f32;
                self.settings.smoothing = config::step_f32(self.settings.smoothing, d, 0.0, 0.95);
            }
            Row::InvertX => self.settings.invert_x = !self.settings.invert_x,
            Row::InvertY => self.settings.invert_y = !self.settings.invert_y,
            Row::MenuKey => self.listening_bind = true,
            Row::Reset => {
                if dir > 0 {
                    self.settings = Settings::default();
                }
            }
        }
        config::apply(self.settings.clone());
    }

    pub fn value_label(&self, row: Row) -> String {
        match row {
            Row::Enabled => on_off(self.settings.enabled),
            Row::Yaw => format!("{:.0}", self.settings.yaw_sensitivity),
            Row::Pitch => format!("{:.0}", self.settings.pitch_sensitivity),
            Row::Ads => format!("{:.0}%", self.settings.ads_threshold * 100.0),
            Row::Deadzone => format!("{:.2}", self.settings.deadzone),
            Row::Smoothing => format!("{:.0}%", self.settings.smoothing * 100.0),
            Row::InvertX => on_off(self.settings.invert_x),
            Row::InvertY => on_off(self.settings.invert_y),
            Row::MenuKey => {
                if self.listening_bind {
                    crate::locale::strings().press_key.into()
                } else if self.settings.menu_hotkey == 0 {
                    crate::locale::strings().unbound.into()
                } else {
                    config::vk_name(self.settings.menu_hotkey)
                }
            }
            Row::Reset => crate::locale::strings().confirm.into(),
        }
    }

    pub fn slider_fraction(&self, row: Row) -> Option<f32> {
        let frac = match row {
            Row::Yaw => self.settings.yaw_sensitivity / config::MAX_SPEED,
            Row::Pitch => self.settings.pitch_sensitivity / config::MAX_SPEED,
            Row::Ads => (self.settings.ads_threshold - 0.05) / 0.90,
            Row::Deadzone => self.settings.deadzone / 2.0,
            Row::Smoothing => self.settings.smoothing / 0.95,
            _ => return None,
        };
        Some(frac.clamp(0.0, 1.0))
    }
}

fn on_off(v: bool) -> String {
    let s = crate::locale::strings();
    if v { s.on.into() } else { s.off.into() }
}

pub fn action_from_vk(vk: u32) -> Option<Action> {
    match vk {
        0x26 | 0x57 => Some(Action::Up),
        0x28 | 0x53 => Some(Action::Down),
        0x25 | 0x41 => Some(Action::Left(1)),
        0x27 | 0x44 => Some(Action::Right(1)),
        0x0D | 0x20 => Some(Action::Accept),
        0x1B | 0x08 => Some(Action::Back),
        _ => None,
    }
}

pub struct GamepadPoller {
    prev: u16,
    repeat_dir: u16,
    next_repeat: Option<Instant>,
}

impl GamepadPoller {
    pub const fn new() -> Self {
        Self {
            prev: 0,
            repeat_dir: 0,
            next_repeat: None,
        }
    }

    pub fn reset_on_open(&mut self) {
        let (mask, _) = hid::buttons();
        self.prev = mask | PAD_A;
        self.repeat_dir = 0;
        self.next_repeat = None;
    }

    pub fn poll(&mut self) -> Option<Action> {
        let (mask, _) = hid::buttons();
        let pressed = mask & !self.prev;
        let released = self.prev & !mask;
        self.prev = mask;
        if released & PAD_B != 0 {
            return Some(Action::Back);
        }
        if pressed & PAD_A != 0 {
            return Some(Action::Accept);
        }
        if pressed & PAD_LB != 0 {
            return Some(Action::Left(5));
        }
        if pressed & PAD_RB != 0 {
            return Some(Action::Right(5));
        }
        let dir = mask & (PAD_UP | PAD_DOWN | PAD_LEFT | PAD_RIGHT);
        let dir_pressed = pressed & (PAD_UP | PAD_DOWN | PAD_LEFT | PAD_RIGHT);
        if dir_pressed != 0 {
            self.repeat_dir = dir_pressed;
            self.next_repeat = Some(Instant::now() + std::time::Duration::from_millis(320));
            return dir_action(dir_pressed);
        }
        if self.repeat_dir != 0 && dir & self.repeat_dir != 0 {
            if self.next_repeat.is_some_and(|t| Instant::now() >= t) {
                self.next_repeat = Some(Instant::now() + std::time::Duration::from_millis(65));
                return dir_action(self.repeat_dir);
            }
        } else {
            self.repeat_dir = 0;
            self.next_repeat = None;
        }
        None
    }
}

fn dir_action(dir: u16) -> Option<Action> {
    if dir & PAD_UP != 0 {
        Some(Action::Up)
    } else if dir & PAD_DOWN != 0 {
        Some(Action::Down)
    } else if dir & PAD_LEFT != 0 {
        Some(Action::Left(1))
    } else if dir & PAD_RIGHT != 0 {
        Some(Action::Right(1))
    } else {
        None
    }
}

pub struct KeyboardPoller {
    prev: u16,
}

const KEYS: &[u32; 12] = &[0x26, 0x57, 0x28, 0x53, 0x25, 0x41, 0x27, 0x44, 0x0D, 0x20, 0x1B, 0x08];

impl KeyboardPoller {
    pub const fn new() -> Self {
        Self { prev: 0 }
    }

    pub fn reset_on_open(&mut self) {
        self.prev = sample_keys();
    }

    pub fn poll(&mut self) -> Vec<Action> {
        let mask = sample_keys();
        let pressed = mask & !self.prev;
        let released = self.prev & !mask;
        self.prev = mask;
        let mut out = Vec::new();
        for (i, vk) in KEYS.iter().enumerate() {
            let edge = if matches!(*vk, 0x1B | 0x08) {
                released
            } else {
                pressed
            };
            if edge & (1 << i) != 0 {
                if let Some(a) = action_from_vk(*vk) {
                    out.push(a);
                }
            }
        }
        out
    }
}

fn sample_keys() -> u16 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let mut mask = 0u16;
    for (i, vk) in KEYS.iter().enumerate() {
        if unsafe { GetAsyncKeyState(*vk as i32) as u16 & 0x8000 } != 0 {
            mask |= 1 << i;
        }
    }
    mask
}

pub fn is_back_input_held() -> bool {
    if hid::buttons().0 & PAD_B != 0 {
        return true;
    }
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe {
        (GetAsyncKeyState(0x1B) as u16 & 0x8000) != 0 || (GetAsyncKeyState(0x08) as u16 & 0x8000) != 0
    }
}

#[allow(dead_code)]
static _EPOCH: OnceLock<Instant> = OnceLock::new();
