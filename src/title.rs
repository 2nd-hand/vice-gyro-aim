//! Title image of Xbox build 1.0.2.1 (`b99f876b…`).

use std::sync::atomic::{AtomicUsize, Ordering};

pub const LOOK_PULL: usize = 0x00e4_e3d0;
pub const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
pub const ENGINE_TIME_MS: usize = 0x0abb_ef40;
pub const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
pub const USER_PAUSE: usize = 0x0abb_e2e0;
pub const MENU_PAUSE: usize = 0x0abb_e2e1;
pub const SYS_PAUSE: usize = 0x0744_6278;
pub const EXTRA_PAUSE: usize = 0x0745_3ed0;
pub const UI_HUD_MGR: usize = 0x0999_abd8;
pub const CAMERA_CLASS: usize = 0x098c_1590;
pub const CLASS_ON_FOOT: u32 = 0xa2e9_2989;
pub const CLASS_IN_VEHICLE: u32 = 0x1f13_c983;
pub const HUD_QUICK_SELECT: u32 = 0x2c79_0e9c;
pub const HUD_PAUSE_MENU: u32 = 0x01c4_6ad2;
pub const HUD_SHOP_MENU: u32 = 0x4ce0_2008;
pub const HUD_STD_STATE_VFN: usize = 0x04df_8430;

static BASE: AtomicUsize = AtomicUsize::new(0);

pub fn set_base(base: usize) {
    BASE.store(base, Ordering::Release);
}

pub fn base() -> usize {
    BASE.load(Ordering::Acquire)
}

pub fn ptr_ok(addr: u64) -> bool {
    (0x10000..0x0000_7FFF_FFFF_0000).contains(&addr)
}

pub fn look_bytes_match(base: usize) -> bool {
    if base == 0 {
        return false;
    }
    unsafe {
        let p = (base + LOOK_PULL) as *const u8;
        let bytes = std::slice::from_raw_parts(p, 8);
        bytes == LOOK_PULL_PROLOGUE || bytes[0] == 0xE9
    }
}

pub unsafe fn find_title_base() -> Option<usize> {
    if let Some(base) = find_mapped_title_module() {
        return Some(base);
    }
    use windows_sys::Win32::System::Memory::{
        VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
        PAGE_EXECUTE_WRITECOPY,
    };
    let mut addr = 0usize;
    let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    loop {
        let n = VirtualQuery(addr as _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>());
        if n == 0 {
            break;
        }
        let region = mbi.BaseAddress as usize;
        let end = region.saturating_add(mbi.RegionSize);
        if mbi.State == MEM_COMMIT
            && matches!(
                mbi.Protect,
                PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
            )
        {
            let alloc = mbi.AllocationBase as usize;
            if alloc != 0 && look_bytes_match(alloc) {
                return Some(alloc);
            }
        }
        if end <= addr {
            break;
        }
        addr = end;
    }
    None
}

unsafe fn find_mapped_title_module() -> Option<usize> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    const NAME: &[u16] = &[
        b'g' as u16, b'a' as u16, b'm' as u16, b'e' as u16, b'_' as u16, b's' as u16, b'c' as u16,
        b'a' as u16, b'r' as u16, b'l' as u16, b'e' as u16, b't' as u16, b't' as u16, b'_' as u16,
        b'm' as u16, b'a' as u16, b's' as u16, b't' as u16, b'e' as u16, b'r' as u16, b'.' as u16,
        b'e' as u16, b'x' as u16, b'e' as u16, 0,
    ];
    let h = GetModuleHandleW(NAME.as_ptr());
    if h.is_null() {
        return None;
    }
    let base = h as usize;
    look_bytes_match(base).then_some(base)
}

pub fn read_u8(base: usize, rva: usize) -> Option<u8> {
    if base == 0 {
        return None;
    }
    Some(unsafe { *((base + rva) as *const u8) })
}

pub fn paused_or_frontend(base: usize) -> bool {
    [UI_FRONTEND_ACTIVE, USER_PAUSE, MENU_PAUSE, SYS_PAUSE, EXTRA_PAUSE]
        .into_iter()
        .any(|rva| read_u8(base, rva).unwrap_or(1) != 0)
}

pub fn camera_on_foot(base: usize) -> bool {
    if base == 0 {
        return false;
    }
    let class = unsafe { ((base + CAMERA_CLASS) as *const u32).read_unaligned() };
    class == CLASS_ON_FOOT
}

pub fn camera_in_vehicle(base: usize) -> bool {
    if base == 0 {
        return false;
    }
    let class = unsafe { ((base + CAMERA_CLASS) as *const u32).read_unaligned() };
    class == CLASS_IN_VEHICLE
}
