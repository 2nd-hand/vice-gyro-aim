//! Apply gyro look to the title's LookInputBlock after `look_pull`.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use crate::config;
use crate::gyro::{self, Filter};
use crate::hid;
use crate::title::{self, HUD_PAUSE_MENU, HUD_QUICK_SELECT, HUD_SHOP_MENU, UI_HUD_MGR};

static FILTER: Mutex<Filter> = Mutex::new(Filter {
    bias_x: 0.0,
    bias_y: 0.0,
    smooth_yaw: 0.0,
    smooth_pitch: 0.0,
    last_ts: 0,
    primed: false,
});
static LAST_BLOCK: AtomicUsize = AtomicUsize::new(0);
static LAST_MS: AtomicU32 = AtomicU32::new(0);
static LAST_DH: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
static IN_VEHICLE_NATIVE: AtomicU32 = AtomicU32::new(0); // 0 unknown, 1 foot, 2 vehicle
static PAGE_OPEN: AtomicBool = AtomicBool::new(false);
static LAST_LOG: Mutex<Option<Instant>> = Mutex::new(None);

pub fn set_pause_page_open(open: bool) {
    PAGE_OPEN.store(open, Ordering::Release);
}

pub fn set_in_vehicle(in_vehicle: bool) {
    IN_VEHICLE_NATIVE.store(if in_vehicle { 2 } else { 1 }, Ordering::Relaxed);
}

pub fn apply_after_look(block: u64) {
    let _ = std::panic::catch_unwind(|| apply_inner(block));
}

fn apply_inner(block: u64) {
    config::poll_if_due();
    let settings = config::snapshot();
    let sample = hid::latest();
    let mut filter = FILTER.lock().unwrap_or_else(|e| e.into_inner());

    if !settings.enabled || PAGE_OPEN.load(Ordering::Acquire) {
        filter.observe_idle(sample);
        return;
    }
    if !title::ptr_ok(block) {
        return;
    }
    let base = title::base();
    if base == 0 || title::paused_or_frontend(base) {
        filter.observe_idle(sample);
        return;
    }
    if in_vehicle(base) || wheel_or_menu(base) {
        filter.observe_idle(sample);
        return;
    }
    if !on_foot(base) {
        filter.observe_idle(sample);
        return;
    }

    let ads = f32::from(sample.l2) / 255.0;
    if ads < settings.ads_threshold {
        filter.observe_idle(sample);
        return;
    }
    if block_locked(block) {
        return;
    }

    let engine_ms = unsafe { ((base + title::ENGINE_TIME_MS) as *const u32).read_unaligned() };
    let last_ms = LAST_MS.load(Ordering::Relaxed);
    let last_block = LAST_BLOCK.load(Ordering::Relaxed) as u64;
    if last_ms == engine_ms && last_block == block {
        return;
    }
    if last_ms == engine_ms && last_block != 0 && last_block != block {
        let (dh, dp) = *LAST_DH.lock().unwrap_or_else(|e| e.into_inner());
        write_look(block, dh, dp, engine_ms);
        LAST_BLOCK.store(block as usize, Ordering::Relaxed);
        return;
    }

    let (yaw, pitch, dt) = filter.step(
        sample,
        settings.deadzone,
        settings.smoothing,
        settings.invert_x,
        settings.invert_y,
    );
    let (sx, sy) = zoom(block);
    let (mut dh, mut dp) = gyro::to_look_delta(
        yaw,
        pitch,
        dt,
        settings.yaw_sensitivity,
        settings.pitch_sensitivity,
    );
    dh *= sx;
    dp *= sy;
    write_look(block, dh, dp, engine_ms);
    LAST_MS.store(engine_ms, Ordering::Relaxed);
    LAST_BLOCK.store(block as usize, Ordering::Relaxed);
    *LAST_DH.lock().unwrap_or_else(|e| e.into_inner()) = (dh, dp);
}

fn in_vehicle(base: usize) -> bool {
    match IN_VEHICLE_NATIVE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => title::camera_in_vehicle(base),
    }
}

fn on_foot(base: usize) -> bool {
    match IN_VEHICLE_NATIVE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => title::camera_on_foot(base) || !title::camera_in_vehicle(base),
    }
}

fn zoom(block: u64) -> (f32, f32) {
    unsafe {
        let z = |at: usize| {
            let v = ((block as *const u8).add(at) as *const f32).read_unaligned();
            if v.is_finite() && (0.02..=2.0).contains(&v) {
                v
            } else {
                1.0
            }
        };
        (z(0x30), z(0x34))
    }
}

fn block_locked(block: u64) -> bool {
    unsafe {
        let count = ((block as *const u8).add(0x34c) as *const u32).read_unaligned();
        let s20 = ((block as *const u8).add(0x20) as *const f32).read_unaligned();
        let s24 = ((block as *const u8).add(0x24) as *const f32).read_unaligned();
        let s30 = ((block as *const u8).add(0x30) as *const f32).read_unaligned();
        let s34 = ((block as *const u8).add(0x34) as *const f32).read_unaligned();
        count == 0 || (s20 == 0.0 && s24 == 0.0) || (s30 == 0.0 && s34 == 0.0)
    }
}

fn write_look(block: u64, dh: f32, dp: f32, now_ms: u32) {
    if dh == 0.0 && dp == 0.0 {
        return;
    }
    unsafe {
        let heading = (block as *mut u8).cast::<f32>();
        let pitch = (block as *mut u8).add(0x04).cast::<f32>();
        let (h, p) = (heading.read_unaligned(), pitch.read_unaligned());
        heading.write_unaligned(if h.is_finite() { h + dh } else { dh });
        pitch.write_unaligned(if p.is_finite() { p + dp } else { dp });
        (block as *mut u8).add(0x8c).cast::<f32>().write_unaligned(1.0);
        (block as *mut u8).add(0x90).cast::<u32>().write_unaligned(now_ms);
        (block as *mut u8).add(0x94).write(1);
    }
    maybe_log(dh, dp);
}

fn wheel_or_menu(base: usize) -> bool {
    unsafe {
        let mgr = ((base + UI_HUD_MGR) as *const u64).read_unaligned();
        if !title::ptr_ok(mgr) {
            return false;
        }
        let entries = ((mgr + 0x20) as *const u64).read_unaligned();
        let count = ((mgr + 0x28) as *const u16).read_unaligned() as usize;
        if !(1..=4096).contains(&count) || !title::ptr_ok(entries) {
            return false;
        }
        let visible = |hash| hud_visible(base, entries, count, hash);
        visible(HUD_PAUSE_MENU) || visible(HUD_SHOP_MENU) || visible(HUD_QUICK_SELECT)
    }
}

unsafe fn hud_visible(base: usize, entries: u64, count: usize, hash: u32) -> bool {
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = entries + (mid * 16) as u64;
        let entry_hash = (entry as *const u32).read_unaligned();
        match entry_hash.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let comp = ((entry + 8) as *const u64).read_unaligned();
                if !title::ptr_ok(comp) {
                    return false;
                }
                let vtbl = (comp as *const u64).read_unaligned();
                if !title::ptr_ok(vtbl)
                    || ((vtbl + 0x28) as *const u64).read_unaligned()
                        != (base + title::HUD_STD_STATE_VFN) as u64
                {
                    return false;
                }
                if ((comp + 0x3a) as *const u8).read() != 2
                    || ((comp + 0x38) as *const u16).read_unaligned() != 0
                {
                    return false;
                }
                let vis = ((comp + 0x34) as *const u32).read_unaligned();
                return (vis & 2) != 0 || (vis & 1) == 0;
            }
        }
    }
    false
}

fn maybe_log(dh: f32, dp: f32) {
    let mut last = LAST_LOG.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed().as_secs() < 5) {
        return;
    }
    *last = Some(Instant::now());
    crate::log::line(&format!("GyroAim: look delta heading={dh:.5} pitch={dp:.5}"));
}

pub fn poll_toggle() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    static PREV_KEY: AtomicBool = AtomicBool::new(false);
    static PREV_CHORD: AtomicBool = AtomicBool::new(false);
    let vk = config::hotkey_vk();
    let menu_vk = config::menu_hotkey_vk();
    let key = vk != 0
        && vk != menu_vk
        && unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 };
    let settings = config::snapshot();
    let chord = hid::chord_held(&settings.toggle_chord, hid::buttons().0);
    if key && !PREV_KEY.swap(key, Ordering::Relaxed) {
        config::toggle_enabled();
        crate::log::line(&format!(
            "GyroAim: {}",
            if config::enabled() { "enabled" } else { "disabled" }
        ));
    } else {
        PREV_KEY.store(key, Ordering::Relaxed);
    }
    if chord && !PREV_CHORD.swap(chord, Ordering::Relaxed) {
        config::toggle_enabled();
    } else {
        PREV_CHORD.store(chord, Ordering::Relaxed);
    }
}
