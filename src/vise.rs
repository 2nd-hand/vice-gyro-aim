//! VISE ABI 1.x: tick, HUD pause page, and Gyro Aim pause-menu entry.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::camera;
use crate::config;
use crate::hook;
use crate::log;
use crate::pause::{self, GamepadPoller, KeyboardPoller, Page, Row};
use crate::title;

const VISE_ABI_MAJOR: u16 = 1;
const VISE_OK: i32 = 0;
const VISE_ERR_ABI_MISMATCH: i32 = 2;
const VISE_ERR_INVALID_ARG: i32 = 1;
const VISE_ERR_ALREADY_REGISTERED: i32 = 4;
const VISE_ERR_NOT_SUPPORTED: i32 = 3;
const VISE_LOG_INFO: i32 = 2;
const VISE_TEXT_ALIGN_LEFT: i32 = 0;
const VISE_TEXT_ALIGN_RIGHT: i32 = 2;
const VISE_FONT_REGULAR: i32 = 0;
const VISE_PAUSE_ICON_STOCK: u32 = 2;
const VISE_PAUSE_ICON_SETTINGS: u32 = 5;
const PAUSE_TICK_STALE_MS: u64 = 120;
const BACK_RELEASE_SETTLE_MS: u64 = 80;
const NATIVE_PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const NATIVE_IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const NATIVE_GET_CURRENT_LANGUAGE: u64 = 0x397C_A033_246E_825A;

#[repr(C)]
pub struct ViseStrView {
    data: *const u8,
    len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViseHandle {
    id: u32,
    generation: u32,
}

#[repr(C)]
struct ViseTargetImageInfo {
    size: u32,
    coff_timestamp: u32,
    base_address: u64,
    image_size: u64,
    build: ViseStrView,
}

#[repr(C)]
struct ViseNativeCtx {
    size: u32,
    arg_count: u32,
    return_count: u32,
    flags: u32,
    args: [u64; 32],
    returns: [u64; 4],
}

#[repr(C)]
struct ViseDrawApi {
    size: u32,
    reserved: u32,
    ctx: *mut c_void,
    viewport_width: f32,
    viewport_height: f32,
    draw_rect: unsafe extern "C" fn(*mut c_void, f32, f32, f32, f32, f32, f32, f32, f32, f32),
    draw_rect_outline:
        unsafe extern "C" fn(*mut c_void, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32),
    draw_line: unsafe extern "C" fn(*mut c_void, f32, f32, f32, f32, f32, f32, f32, f32, f32),
    draw_text: unsafe extern "C" fn(*mut c_void, f32, f32, ViseStrView, f32, f32, f32, f32, f32, i32),
    measure_text: unsafe extern "C" fn(*mut c_void, ViseStrView, f32, *mut f32, *mut f32),
    draw_text_px: Option<
        unsafe extern "C" fn(*mut c_void, f32, f32, ViseStrView, f32, i32, f32, f32, f32, f32, i32),
    >,
    measure_text_px:
        Option<unsafe extern "C" fn(*mut c_void, ViseStrView, f32, i32, *mut f32, *mut f32)>,
}

#[repr(C)]
pub struct ViseHostHeader {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    ctx: *mut c_void,
}

#[repr(C)]
pub struct VisePluginInfo {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub name: ViseStrView,
    pub version: ViseStrView,
    pub author: ViseStrView,
}

#[repr(C)]
struct VisePauseCommand {
    size: u32,
    kind: u32,
    event_rva: u64,
    router: *mut c_void,
    event: *mut c_void,
}

type ViseLogFn = unsafe extern "C" fn(*mut c_void, i32, ViseStrView);
type ViseTickFn = unsafe extern "C" fn(*mut c_void, f64);
type ViseHudFn = unsafe extern "C" fn(*mut c_void, *const ViseDrawApi);
type ViseKeyFn = unsafe extern "C" fn(*mut c_void, u32, i32, u32);
type ViseRegisterTickFn = unsafe extern "C" fn(*mut c_void, ViseTickFn, *mut c_void, *mut ViseHandle) -> i32;
type ViseUnregisterTickFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;
type ViseInvokeNativeFn = unsafe extern "C" fn(*mut c_void, u64, *mut ViseNativeCtx) -> i32;
type ViseTargetImageFn = unsafe extern "C" fn(*mut c_void, *mut ViseTargetImageInfo) -> i32;
type ViseRegisterHudFn = unsafe extern "C" fn(*mut c_void, ViseHudFn, *mut c_void, *mut ViseHandle) -> i32;
type ViseUnregisterHudFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;
type ViseRegisterKeyFn = unsafe extern "C" fn(*mut c_void, ViseKeyFn, *mut c_void, *mut ViseHandle) -> i32;
type ViseUnregisterKeyFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;
type VisePauseSelectFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;
type VisePauseCommandFn = unsafe extern "C" fn(*mut c_void, ViseHandle, *const VisePauseCommand) -> i32;
type ViseRegisterPauseEntryFn =
    unsafe extern "C" fn(*mut c_void, *const VisePauseEntryDesc, *mut ViseHandle) -> i32;
type ViseUnregisterPauseEntryFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;
type ViseSetPausePageActiveFn = unsafe extern "C" fn(*mut c_void, ViseHandle, i32) -> i32;
type ViseReturnToPauseEntryFn = unsafe extern "C" fn(*mut c_void, ViseHandle) -> i32;

#[repr(C)]
struct VisePauseEntryDesc {
    size: u32,
    flags: u32,
    label: ViseStrView,
    on_select: VisePauseSelectFn,
    on_command: Option<VisePauseCommandFn>,
    user: *mut c_void,
    icon_kind: u32,
    icon_index: u32,
    icon_key: u64,
}

struct HostSession {
    host: usize,
    invoke_native: Option<ViseInvokeNativeFn>,
    target_image: Option<ViseTargetImageFn>,
    set_pause_page_active: Option<ViseSetPausePageActiveFn>,
    return_to_pause_entry: Option<ViseReturnToPauseEntryFn>,
    tick: ViseHandle,
    hud: Option<ViseHandle>,
    key: Option<ViseHandle>,
    pause_entry: Option<ViseHandle>,
}

static SESSION: OnceLock<Mutex<Option<HostSession>>> = OnceLock::new();
static PAGE_OPEN: AtomicBool = AtomicBool::new(false);
static PAGE: Mutex<Page> = Mutex::new(Page {
    open: false,
    selected: 0,
    close_requested: false,
    listening_bind: false,
    suppress_back: false,
    settings: SettingsPlaceholder::VALUE,
});
static OPENED_IN_PAUSE: AtomicBool = AtomicBool::new(false);
static PREV_MENU_KEY: AtomicBool = AtomicBool::new(false);
static BIND_ARMED: AtomicBool = AtomicBool::new(false);
static PAUSE_LANG: AtomicU32 = AtomicU32::new(u32::MAX);
static CLOSE_SETTLE_AT: Mutex<Option<Instant>> = Mutex::new(None);
static SUPPRESS_BACK_CLEAR_AT: Mutex<Option<Instant>> = Mutex::new(None);
static PAD: Mutex<GamepadPoller> = Mutex::new(GamepadPoller::new());
static KEYS: Mutex<KeyboardPoller> = Mutex::new(KeyboardPoller::new());
static LAST_TICK_MS: AtomicU64 = AtomicU64::new(0);
static VIEWPORT_LOGGED: AtomicBool = AtomicBool::new(false);
static EPOCH: OnceLock<Instant> = OnceLock::new();

struct SettingsPlaceholder;
impl SettingsPlaceholder {
    const VALUE: crate::config::Settings = crate::config::Settings {
        enabled: true,
        yaw_sensitivity: 20.0,
        pitch_sensitivity: 10.0,
        ads_threshold: 0.25,
        deadzone: 0.04,
        smoothing: 0.35,
        invert_x: false,
        invert_y: false,
        pause_menu: true,
        toggle_hotkey: 0x73,
        menu_hotkey: 0,
        toggle_chord: String::new(),
        language: String::new(),
    };
}

fn monotonic_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn is_gameplay_paused() -> bool {
    let last = LAST_TICK_MS.load(Ordering::Relaxed);
    last != 0 && monotonic_ms().saturating_sub(last) >= PAUSE_TICK_STALE_MS
}

fn host_ptr<T>(host: *const ViseHostHeader, byte_off: usize) -> Option<T> {
    if host.is_null() {
        return None;
    }
    let size = unsafe { (*host).size } as usize;
    if size < byte_off + std::mem::size_of::<T>() {
        return None;
    }
    Some(unsafe { ((host as *const u8).add(byte_off) as *const T).read_unaligned() })
}

fn static_view(s: &'static str) -> ViseStrView {
    ViseStrView {
        data: s.as_ptr(),
        len: s.len(),
    }
}

fn view_of(s: &str) -> ViseStrView {
    ViseStrView {
        data: s.as_ptr(),
        len: s.len(),
    }
}

unsafe fn vise_log(host: *const ViseHostHeader, msg: &str) {
    if let Some(log_fn) = host_ptr::<ViseLogFn>(host, 16) {
        log_fn((*host).ctx, VISE_LOG_INFO, view_of(msg));
    }
    log::line(msg);
}

fn try_install(base: usize) {
    if base == 0 {
        return;
    }
    if title::look_bytes_match(base) {
        hook::try_install(base);
    }
}

fn poll_language() {
    if crate::locale::Lang::from_code(&config::language_setting()).is_some() {
        return;
    }
    let (host, invoke) = {
        let guard = SESSION.get().map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        let Some(session) = guard.as_ref().and_then(|g| g.as_ref()) else {
            return;
        };
        (session.host as *const ViseHostHeader, session.invoke_native)
    };
    let Some(invoke) = invoke else {
        return;
    };
    let mut ctx = ViseNativeCtx {
        size: std::mem::size_of::<ViseNativeCtx>() as u32,
        arg_count: 0,
        return_count: 0,
        flags: 0,
        args: [0; 32],
        returns: [0; 4],
    };
    if unsafe { invoke((*host).ctx, NATIVE_GET_CURRENT_LANGUAGE, &mut ctx) } == VISE_OK && ctx.return_count >= 1 {
        crate::locale::set_game_language_id(ctx.returns[0] as i32);
    }
}

fn update_vehicle() {
    let (host, invoke) = {
        let guard = SESSION.get().map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        let Some(session) = guard.as_ref().and_then(|g| g.as_ref()) else {
            return;
        };
        (session.host as *const ViseHostHeader, session.invoke_native)
    };
    let Some(invoke) = invoke else {
        return;
    };
    let mut ped_ctx = ViseNativeCtx {
        size: std::mem::size_of::<ViseNativeCtx>() as u32,
        arg_count: 0,
        return_count: 0,
        flags: 0,
        args: [0; 32],
        returns: [0; 4],
    };
    if unsafe { invoke((*host).ctx, NATIVE_PLAYER_PED_ID, &mut ped_ctx) } != VISE_OK || ped_ctx.return_count < 2
    {
        return;
    }
    if (ped_ctx.returns[0] | ped_ctx.returns[1]) == 0 {
        return;
    }
    let mut veh_ctx = ViseNativeCtx {
        size: std::mem::size_of::<ViseNativeCtx>() as u32,
        arg_count: 5,
        return_count: 0,
        flags: 0,
        args: [0; 32],
        returns: [0; 4],
    };
    veh_ctx.args[0] = ped_ctx.returns[0];
    veh_ctx.args[1] = ped_ctx.returns[1];
    if unsafe { invoke((*host).ctx, NATIVE_IS_PED_IN_ANY_VEHICLE, &mut veh_ctx) } == VISE_OK
        && veh_ctx.return_count >= 1
    {
        camera::set_in_vehicle((veh_ctx.returns[0] as u32) != 0);
    }
}

fn sync_pause_entry() {
    config::poll_if_due();
    let want = config::pause_menu_enabled();
    let Some(lock) = SESSION.get() else {
        return;
    };
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = guard.as_mut() else {
        return;
    };
    if !want {
        if let Some(entry) = session.pause_entry.take() {
            let host = session.host as *const ViseHostHeader;
            if let Some(unreg) = host_ptr::<ViseUnregisterPauseEntryFn>(host, 192) {
                let _ = unsafe { unreg((*host).ctx, entry) };
            }
        }
        PAUSE_LANG.store(u32::MAX, Ordering::Relaxed);
        return;
    }
    if session.hud.is_none() {
        return;
    }
    let lang = crate::locale::current();
    if let Some(entry) = session.pause_entry {
        if PAUSE_LANG.load(Ordering::Relaxed) == lang as u32 {
            return;
        }
        let host = session.host as *const ViseHostHeader;
        if let Some(unreg) = host_ptr::<ViseUnregisterPauseEntryFn>(host, 192) {
            let _ = unsafe { unreg((*host).ctx, entry) };
        }
        session.pause_entry = None;
    }
    let host = session.host as *const ViseHostHeader;
    let Some(register_pause) = host_ptr::<ViseRegisterPauseEntryFn>(host, 184) else {
        return;
    };
    let desc = VisePauseEntryDesc {
        size: std::mem::size_of::<VisePauseEntryDesc>() as u32,
        flags: 0,
        label: static_view(crate::locale::strings().title),
        on_select: on_pause_select,
        on_command: Some(on_pause_command),
        user: std::ptr::null_mut(),
        icon_kind: VISE_PAUSE_ICON_STOCK,
        icon_index: VISE_PAUSE_ICON_SETTINGS,
        icon_key: 0,
    };
    let mut handle = ViseHandle {
        id: 0,
        generation: 0,
    };
    if unsafe { register_pause((*host).ctx, &desc, &mut handle) } == VISE_OK && handle.id != 0 {
        session.pause_entry = Some(handle);
        PAUSE_LANG.store(lang as u32, Ordering::Relaxed);
        log::line("GyroAim: pause menu entry registered");
    }
}

unsafe extern "C" fn on_pause_select(_user: *mut c_void, entry: ViseHandle) -> i32 {
    if !is_gameplay_paused() {
        return 0;
    }
    open_page(Some(entry), true);
    1
}

fn open_page(entry: Option<ViseHandle>, in_pause: bool) {
    {
        let mut page = PAGE.lock().unwrap_or_else(|e| e.into_inner());
        page.open_with(config::snapshot());
    }
    PAD.lock().unwrap_or_else(|e| e.into_inner()).reset_on_open();
    KEYS.lock().unwrap_or_else(|e| e.into_inner()).reset_on_open();
    OPENED_IN_PAUSE.store(in_pause, Ordering::Release);
    BIND_ARMED.store(false, Ordering::Release);
    PAGE_OPEN.store(true, Ordering::Release);
    *CLOSE_SETTLE_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SUPPRESS_BACK_CLEAR_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    camera::set_pause_page_open(true);
    if in_pause {
        if let Some(lock) = SESSION.get() {
            let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(session) = guard.as_ref() {
                if let (Some(set_active), Some(entry)) =
                    (session.set_pause_page_active, entry.or(session.pause_entry))
                {
                    let host = session.host as *const ViseHostHeader;
                    let _ = unsafe { set_active((*host).ctx, entry, 1) };
                }
            }
        }
    }
}

fn poll_menu_hotkey() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let vk = config::menu_hotkey_vk();
    if vk == 0 {
        PREV_MENU_KEY.store(false, Ordering::Relaxed);
        return;
    }
    if PAGE.lock().unwrap_or_else(|e| e.into_inner()).listening_bind {
        return;
    }
    let down = unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 };
    let pressed = down && !PREV_MENU_KEY.swap(down, Ordering::Relaxed);
    if !pressed {
        return;
    }
    if PAGE_OPEN.load(Ordering::Acquire) {
        PAGE.lock().unwrap_or_else(|e| e.into_inner()).close_requested = true;
    } else {
        open_page(None, is_gameplay_paused());
    }
}

fn poll_bind_capture() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let listening = PAGE.lock().unwrap_or_else(|e| e.into_inner()).listening_bind;
    if !listening {
        BIND_ARMED.store(false, Ordering::Relaxed);
        return;
    }
    let any_down = config::bindable_vks().any(|vk| unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 })
        || unsafe { (GetAsyncKeyState(0x0D) as u16 & 0x8000) != 0 }
        || unsafe { (GetAsyncKeyState(0x1B) as u16 & 0x8000) != 0 };
    if !BIND_ARMED.load(Ordering::Acquire) {
        if !any_down {
            BIND_ARMED.store(true, Ordering::Release);
        }
        return;
    }
    if unsafe { (GetAsyncKeyState(0x1B) as u16 & 0x8000) != 0 } {
        PAGE.lock().unwrap_or_else(|e| e.into_inner()).cancel_bind();
        BIND_ARMED.store(false, Ordering::Release);
        return;
    }
    for vk in config::bindable_vks() {
        if unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 } {
            PAGE.lock().unwrap_or_else(|e| e.into_inner()).bind_menu_key(vk);
            BIND_ARMED.store(false, Ordering::Release);
            return;
        }
    }
}

unsafe extern "C" fn on_pause_command(
    _user: *mut c_void,
    _entry: ViseHandle,
    _cmd: *const VisePauseCommand,
) -> i32 {
    if PAGE_OPEN.load(Ordering::Acquire) {
        1
    } else {
        0
    }
}

unsafe extern "C" fn on_key(_user: *mut c_void, vk: u32, down: i32, _modifiers: u32) {
    if !PAGE_OPEN.load(Ordering::Acquire) {
        return;
    }
    let mut page = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if page.listening_bind {
        if down != 0 && vk == 0x1B {
            page.cancel_bind();
        } else if down != 0 && config::bindable_vks().any(|bind| bind == vk) {
            page.bind_menu_key(vk);
        }
        return;
    }
    drop(page);
    let back = matches!(vk, 0x1B | 0x08);
    if back {
        if down == 0 {
            PAGE.lock().unwrap_or_else(|e| e.into_inner()).apply(pause::Action::Back);
        }
        return;
    }
    if down == 0 {
        return;
    }
    if let Some(action) = pause::action_from_vk(vk) {
        PAGE.lock().unwrap_or_else(|e| e.into_inner()).apply(action);
    }
}

fn close_page() {
    PAGE_OPEN.store(false, Ordering::Release);
    OPENED_IN_PAUSE.store(false, Ordering::Release);
    BIND_ARMED.store(false, Ordering::Release);
    *CLOSE_SETTLE_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SUPPRESS_BACK_CLEAR_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    camera::set_pause_page_open(false);
    let mut page = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    page.open = false;
    page.listening_bind = false;
    page.suppress_back = false;
    drop(page);
    let close = SESSION.get().and_then(|lock| {
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().and_then(|s| {
            Some((
                s.host,
                s.pause_entry?,
                s.set_pause_page_active,
                s.return_to_pause_entry,
            ))
        })
    });
    if let Some((host, entry, set_active, ret)) = close {
        let host = host as *const ViseHostHeader;
        if let Some(f) = set_active {
            let _ = unsafe { f((*host).ctx, entry, 0) };
        }
        if let Some(f) = ret {
            let _ = unsafe { f((*host).ctx, entry) };
        }
    }
}

unsafe fn draw_page(d: &ViseDrawApi) {
    poll_bind_capture();
    if let Some(action) = PAD.lock().unwrap_or_else(|e| e.into_inner()).poll() {
        PAGE.lock().unwrap_or_else(|e| e.into_inner()).apply(action);
    }
    let listening = PAGE.lock().unwrap_or_else(|e| e.into_inner()).listening_bind;
    let key_actions = KEYS.lock().unwrap_or_else(|e| e.into_inner()).poll();
    if !listening {
        for action in key_actions {
            PAGE.lock().unwrap_or_else(|e| e.into_inner()).apply(action);
        }
    }
    if PAGE.lock().unwrap_or_else(|e| e.into_inner()).suppress_back {
        if pause::is_back_input_held() {
            *SUPPRESS_BACK_CLEAR_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        } else {
            let mut clear_at = SUPPRESS_BACK_CLEAR_AT.lock().unwrap_or_else(|e| e.into_inner());
            let started = *clear_at.get_or_insert_with(Instant::now);
            let ready = started.elapsed().as_millis() as u64 >= BACK_RELEASE_SETTLE_MS;
            drop(clear_at);
            if ready {
                PAGE.lock().unwrap_or_else(|e| e.into_inner()).suppress_back = false;
                *SUPPRESS_BACK_CLEAR_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
    }
    let page = PAGE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if page.close_requested {
        drop(page);
        finish_close_after_back_release();
        return;
    }
    let vw = d.viewport_width;
    let vh = d.viewport_height;
    if !VIEWPORT_LOGGED.swap(true, Ordering::Relaxed) {
        log::line(&format!("GyroAim: HUD viewport {vw:.0}x{vh:.0}"));
    }
    let layout = page_layout(vw, vh);
    (d.draw_rect)(d.ctx, 0.0, 0.0, vw, vh, 0.04, 0.03, 0.06, 0.94, 0.0);
    draw_text(
        d,
        layout.margin_x,
        layout.title_y,
        crate::locale::strings().title,
        layout.title_size,
        0.98,
        0.96,
        1.0,
        1.0,
        VISE_TEXT_ALIGN_LEFT,
    );
    draw_text(
        d,
        layout.margin_x,
        layout.subtitle_y,
        crate::locale::strings().subtitle,
        layout.subtitle_size,
        0.78,
        0.76,
        0.84,
        1.0,
        VISE_TEXT_ALIGN_LEFT,
    );
    for idx in 0..Row::COUNT {
        let row = Row::from_index(idx);
        let y = layout.list_top + idx as f32 * layout.row_h;
        let selected = page.selected == idx;
        if selected {
            (d.draw_rect)(
                d.ctx,
                layout.margin_x,
                y,
                layout.panel_w,
                layout.row_h - layout.row_gap,
                0.86,
                0.52,
                0.74,
                0.95,
                0.0,
            );
        } else {
            (d.draw_rect)(
                d.ctx,
                layout.margin_x,
                y + layout.row_h - 1.0,
                layout.panel_w,
                1.0,
                1.0,
                1.0,
                1.0,
                0.12,
                0.0,
            );
        }
        let (lr, lg, lb) = if selected {
            (0.10, 0.07, 0.14)
        } else {
            (0.95, 0.93, 0.98)
        };
        let text_y = y + (layout.row_h - layout.row_gap - layout.label_size) * 0.5;
        draw_text(
            d,
            layout.margin_x + layout.pad_x,
            text_y,
            row.label(),
            layout.label_size,
            lr,
            lg,
            lb,
            1.0,
            VISE_TEXT_ALIGN_LEFT,
        );
        let value = page.value_label(row);
        let value_x = layout.margin_x + layout.panel_w - layout.pad_x;
        draw_text(
            d,
            value_x,
            text_y,
            &value,
            layout.label_size,
            lr,
            lg,
            lb,
            1.0,
            VISE_TEXT_ALIGN_RIGHT,
        );
        if let Some(frac) = page.slider_fraction(row) {
            let value_w = text_width(d, &value, layout.label_size);
            let track_right = value_x - value_w - layout.pad_x;
            let track_left = layout.margin_x + layout.panel_w * 0.46;
            if track_right - track_left > layout.slider_h * 4.0 {
                draw_slider(
                    d,
                    track_left,
                    y + (layout.row_h - layout.row_gap - layout.slider_h) * 0.5,
                    track_right - track_left,
                    layout.slider_h,
                    frac,
                    selected,
                );
            }
        }
    }
    let selected = Row::from_index(page.selected);
    draw_text(
        d,
        layout.margin_x,
        layout.hint_y,
        selected.hint(),
        layout.hint_size,
        0.82,
        0.80,
        0.88,
        1.0,
        VISE_TEXT_ALIGN_LEFT,
    );
    draw_text(
        d,
        layout.margin_x,
        layout.footer_y,
        crate::locale::strings().footer,
        layout.footer_size,
        0.70,
        0.68,
        0.76,
        1.0,
        VISE_TEXT_ALIGN_LEFT,
    );
}

struct PageLayout {
    margin_x: f32,
    panel_w: f32,
    pad_x: f32,
    title_y: f32,
    title_size: f32,
    subtitle_y: f32,
    subtitle_size: f32,
    list_top: f32,
    row_h: f32,
    row_gap: f32,
    label_size: f32,
    slider_h: f32,
    hint_y: f32,
    hint_size: f32,
    footer_y: f32,
    footer_size: f32,
}

fn page_layout(vw: f32, vh: f32) -> PageLayout {
    let title_size = (vh * 0.038).clamp(28.0, 72.0);
    let subtitle_size = (vh * 0.020).clamp(16.0, 36.0);
    let label_size = (vh * 0.024).clamp(20.0, 42.0);
    let hint_size = (vh * 0.018).clamp(15.0, 32.0);
    let footer_size = (vh * 0.016).clamp(14.0, 28.0);
    let row_h = (vh * 0.058).clamp(48.0, 96.0);
    let list_top = vh * 0.155;
    let list_bottom = list_top + Row::COUNT as f32 * row_h;
    PageLayout {
        margin_x: vw * 0.05,
        panel_w: vw * 0.62,
        pad_x: vw * 0.014,
        title_y: vh * 0.045,
        title_size,
        subtitle_y: vh * 0.095,
        subtitle_size,
        list_top,
        row_h,
        row_gap: (vh * 0.006).clamp(4.0, 10.0),
        label_size,
        slider_h: (vh * 0.012).clamp(8.0, 18.0),
        hint_y: (list_bottom + vh * 0.028).min(vh * 0.86),
        hint_size,
        footer_y: vh * 0.92,
        footer_size,
    }
}

unsafe fn draw_slider(
    d: &ViseDrawApi,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    frac: f32,
    selected: bool,
) {
    let x = x.round();
    let y = y.round();
    let w = w.round().max(24.0);
    let h = h.round().max(6.0);
    let frac = frac.clamp(0.0, 1.0);
    let (tr, tg, tb, ta) = if selected {
        (0.18, 0.10, 0.16, 0.55)
    } else {
        (1.0, 1.0, 1.0, 0.18)
    };
    (d.draw_rect)(d.ctx, x, y, w, h, tr, tg, tb, ta, 0.0);
    let fill_w = (w * frac).round();
    if fill_w > 0.0 {
        let (fr, fg, fb) = if selected {
            (0.12, 0.07, 0.14)
        } else {
            (0.86, 0.52, 0.74)
        };
        (d.draw_rect)(d.ctx, x, y, fill_w, h, fr, fg, fb, 0.95, 0.0);
    }
    let thumb_w = (h * 0.55).max(4.0);
    let thumb_h = (h * 1.85).max(12.0);
    let thumb_x = (x + w * frac - thumb_w * 0.5).clamp(x, x + w - thumb_w);
    let thumb_y = y + (h - thumb_h) * 0.5;
    (d.draw_rect)(
        d.ctx,
        thumb_x.round(),
        thumb_y.round(),
        thumb_w.round(),
        thumb_h.round(),
        0.99,
        0.98,
        1.0,
        1.0,
        0.0,
    );
}

fn has_draw_text_px(d: &ViseDrawApi) -> bool {
    (d.size as usize) >= std::mem::offset_of!(ViseDrawApi, draw_text_px) + std::mem::size_of::<usize>()
        && d.draw_text_px.is_some()
}

fn has_measure_text_px(d: &ViseDrawApi) -> bool {
    (d.size as usize)
        >= std::mem::offset_of!(ViseDrawApi, measure_text_px) + std::mem::size_of::<usize>()
        && d.measure_text_px.is_some()
}

unsafe fn draw_text(
    d: &ViseDrawApi,
    x: f32,
    y: f32,
    text: &str,
    size: f32,
    r: f32,
    g: f32,
    b: f32,
    a: f32,
    align: i32,
) {
    let sx = x.round();
    let sy = y.round();
    let size = size.round().max(12.0);
    if has_draw_text_px(d) {
        if let Some(px) = d.draw_text_px {
            px(
                d.ctx,
                sx,
                sy,
                view_of(text),
                size,
                VISE_FONT_REGULAR,
                r,
                g,
                b,
                a,
                align,
            );
            return;
        }
    }
    let mut draw_x = sx;
    if align == VISE_TEXT_ALIGN_RIGHT {
        draw_x -= text_width(d, text, size);
    }
    (d.draw_text)(
        d.ctx,
        draw_x,
        sy,
        view_of(text),
        size / 18.0,
        r,
        g,
        b,
        a,
        VISE_TEXT_ALIGN_LEFT,
    );
}

unsafe fn text_width(d: &ViseDrawApi, text: &str, size: f32) -> f32 {
    if has_measure_text_px(d) {
        if let Some(measure) = d.measure_text_px {
            let mut w = 0.0;
            let mut h = 0.0;
            measure(d.ctx, view_of(text), size, VISE_FONT_REGULAR, &mut w, &mut h);
            if w > 0.0 {
                return w;
            }
        }
    }
    let mut w = 0.0;
    let mut h = 0.0;
    (d.measure_text)(d.ctx, view_of(text), size / 18.0, &mut w, &mut h);
    if w > 0.0 {
        w
    } else {
        text.len() as f32 * size * 0.52
    }
}

fn finish_close_after_back_release() {
    if pause::is_back_input_held() {
        *CLOSE_SETTLE_AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let mut settle = CLOSE_SETTLE_AT.lock().unwrap_or_else(|e| e.into_inner());
    let started = *settle.get_or_insert_with(Instant::now);
    drop(settle);
    if started.elapsed().as_millis() as u64 >= BACK_RELEASE_SETTLE_MS {
        close_page();
    }
}

unsafe extern "C" fn on_hud(_user: *mut c_void, draw: *const ViseDrawApi) {
    poll_menu_hotkey();
    if PAGE_OPEN.load(Ordering::Acquire)
        && PAGE.lock().unwrap_or_else(|e| e.into_inner()).close_requested
    {
        finish_close_after_back_release();
    }
    if draw.is_null() || !PAGE_OPEN.load(Ordering::Acquire) {
        return;
    }
    let d = &*draw;
    if (d.size as usize) < std::mem::offset_of!(ViseDrawApi, draw_text_px)
        || d.viewport_width <= 0.0
        || d.viewport_height <= 0.0
    {
        return;
    }
    draw_page(d);
}

unsafe extern "C" fn on_tick(_user: *mut c_void, _dt: f64) {
    LAST_TICK_MS.store(monotonic_ms(), Ordering::Relaxed);
    poll_menu_hotkey();
    if PAGE_OPEN.load(Ordering::Acquire) && OPENED_IN_PAUSE.load(Ordering::Acquire) {
        close_page();
    }
    crate::ensure_runtime_init();
    camera::poll_toggle();
    config::poll_if_due();
    hid_tick();
    poll_language();
    sync_pause_entry();
    update_vehicle();
    if hook::installed() {
        return;
    }
    let base = {
        let guard = SESSION.get().map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        let mut base = 0usize;
        if let Some(session) = guard.as_ref().and_then(|g| g.as_ref()) {
            if let Some(ti) = session.target_image {
                let host = session.host as *const ViseHostHeader;
                let mut info: ViseTargetImageInfo = std::mem::zeroed();
                info.size = std::mem::size_of::<ViseTargetImageInfo>() as u32;
                if ti((*host).ctx, &mut info) == VISE_OK {
                    base = info.base_address as usize;
                }
            }
        }
        base
    };
    let base = if base != 0 {
        base
    } else if let Some(b) = title::find_title_base() {
        b
    } else {
        return;
    };
    try_install(base);
}

fn hid_tick() {
    crate::hid::start();
}

#[no_mangle]
pub unsafe extern "C" fn vise_plugin_init(host: *const ViseHostHeader, info: *mut VisePluginInfo) -> i32 {
    if host.is_null() || info.is_null() {
        return VISE_ERR_INVALID_ARG;
    }
    if (*host).abi_major != VISE_ABI_MAJOR {
        return VISE_ERR_ABI_MISMATCH;
    }
    let Some(register_tick) = host_ptr::<ViseRegisterTickFn>(host, 24) else {
        return VISE_ERR_INVALID_ARG;
    };
    crate::ensure_runtime_init();
    let lock = SESSION.get_or_init(|| Mutex::new(None));
    if lock.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return VISE_ERR_ALREADY_REGISTERED;
    }
    let mut tick = ViseHandle {
        id: 0,
        generation: 0,
    };
    if register_tick((*host).ctx, on_tick, std::ptr::null_mut(), &mut tick) != VISE_OK {
        return VISE_ERR_NOT_SUPPORTED;
    }
    let invoke_native = host_ptr::<ViseInvokeNativeFn>(host, 64);
    let target_image = host_ptr::<ViseTargetImageFn>(host, 96);
    let set_pause_page_active = host_ptr::<ViseSetPausePageActiveFn>(host, 200);
    let return_to_pause_entry = host_ptr::<ViseReturnToPauseEntryFn>(host, 208);
    let mut hud = None;
    if let Some(register_hud) = host_ptr::<ViseRegisterHudFn>(host, 152) {
        let mut hud_handle = ViseHandle {
            id: 0,
            generation: 0,
        };
        if register_hud((*host).ctx, on_hud, std::ptr::null_mut(), &mut hud_handle) == VISE_OK
            && hud_handle.id != 0
        {
            hud = Some(hud_handle);
        }
    }
    let mut key = None;
    if let Some(register_key) = host_ptr::<ViseRegisterKeyFn>(host, 168) {
        let mut key_handle = ViseHandle {
            id: 0,
            generation: 0,
        };
        if register_key((*host).ctx, on_key, std::ptr::null_mut(), &mut key_handle) == VISE_OK
            && key_handle.id != 0
        {
            key = Some(key_handle);
        }
    }
    (*info).size = std::mem::size_of::<VisePluginInfo>() as u32;
    (*info).abi_major = 1;
    (*info).abi_minor = 0;
    (*info).name = static_view("GyroAim");
    (*info).version = static_view(env!("CARGO_PKG_VERSION"));
    (*info).author = static_view("GyroAim");
    vise_log(host, "GyroAim: vise_plugin_init OK");
    *lock.lock().unwrap_or_else(|e| e.into_inner()) = Some(HostSession {
        host: host as usize,
        invoke_native,
        target_image,
        set_pause_page_active,
        return_to_pause_entry,
        tick,
        hud,
        key,
        pause_entry: None,
    });
    crate::hid::start();
    VISE_OK
}

#[no_mangle]
pub unsafe extern "C" fn vise_plugin_shutdown(host: *const ViseHostHeader) {
    let Some(lock) = SESSION.get() else {
        return;
    };
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = guard.take() else {
        return;
    };
    if session.host != host as usize {
        *guard = Some(session);
        return;
    }
    crate::hid::stop();
    close_page();
    if let Some(entry) = session.pause_entry {
        if let Some(unreg) = host_ptr::<ViseUnregisterPauseEntryFn>(host, 192) {
            let _ = unreg((*host).ctx, entry);
        }
    }
    if let Some(key) = session.key {
        if let Some(unreg) = host_ptr::<ViseUnregisterKeyFn>(host, 176) {
            let _ = unreg((*host).ctx, key);
        }
    }
    if let Some(hud) = session.hud {
        if let Some(unreg) = host_ptr::<ViseUnregisterHudFn>(host, 160) {
            let _ = unreg((*host).ctx, hud);
        }
    }
    if let Some(unreg) = host_ptr::<ViseUnregisterTickFn>(host, 32) {
        let _ = unreg((*host).ctx, session.tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_layout_grows_with_viewport() {
        let hd = page_layout(1920.0, 1080.0);
        let qhd = page_layout(2560.0, 1440.0);
        let uhd = page_layout(3840.0, 2160.0);
        assert!(qhd.label_size > hd.label_size);
        assert!(qhd.row_h > hd.row_h);
        assert!(uhd.label_size >= qhd.label_size);
        assert!(uhd.panel_w > qhd.panel_w);
        assert!(hd.list_top + Row::COUNT as f32 * hd.row_h < hd.footer_y);
        assert!(qhd.list_top + Row::COUNT as f32 * qhd.row_h < qhd.footer_y);
        assert!(uhd.hint_y < uhd.footer_y);
    }
}
