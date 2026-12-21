//! Chain a detour on `look_pull` after vodka has already hooked it for mouse aim.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualProtect, VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_FREE,
    MEM_RESERVE, PAGE_EXECUTE_READWRITE,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::title::{self, LOOK_PULL, LOOK_PULL_PROLOGUE};

static INSTALLED: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);
static WAIT_STARTED: AtomicUsize = AtomicUsize::new(0);

pub fn installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

pub fn try_install(base: usize) {
    if INSTALLED.load(Ordering::Acquire) || FAILED.load(Ordering::Acquire) || base == 0 {
        return;
    }
    let entry = base + LOOK_PULL;
    let bytes = unsafe { std::slice::from_raw_parts(entry as *const u8, 8) };
    if bytes == LOOK_PULL_PROLOGUE {
        let start = WAIT_STARTED.load(Ordering::Relaxed);
        if start == 0 {
            WAIT_STARTED.store(now_ms() as usize, Ordering::Relaxed);
            crate::log::line("GyroAim: waiting for vodka mouse hook on look_pull");
            return;
        }
        if now_ms().saturating_sub(start as u64) < 2500 {
            return;
        }
        crate::log::line("GyroAim: look_pull still original, hooking it directly");
        match unsafe { install_chain(entry, true) } {
            Ok(()) => {
                title::set_base(base);
                INSTALLED.store(true, Ordering::Release);
                crate::log::line("GyroAim: look_pull hook installed on original prologue");
            }
            Err(e) => {
                FAILED.store(true, Ordering::Release);
                crate::log::line(&format!("GyroAim: look_pull hook failed: {e}"));
            }
        }
        return;
    }
    if bytes[0] != 0xE9 {
        FAILED.store(true, Ordering::Release);
        crate::log::line(&format!(
            "GyroAim: look_pull bytes {:02x?} are not the expected prologue or a host jump",
            bytes
        ));
        return;
    }
    match unsafe { install_chain(entry, false) } {
        Ok(()) => {
            title::set_base(base);
            INSTALLED.store(true, Ordering::Release);
            crate::log::line("GyroAim: chained onto vodka look_pull hook");
        }
        Err(e) => {
            FAILED.store(true, Ordering::Release);
            crate::log::line(&format!("GyroAim: chaining look_pull failed: {e}"));
        }
    }
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe fn install_chain(entry: usize, original: bool) -> Result<(), String> {
    let previous = if original {
        make_trampoline(entry)?
    } else {
        let rel = i32::from_le_bytes(std::slice::from_raw_parts((entry + 1) as *const u8, 4).try_into().unwrap());
        ((entry + 5) as i64 + i64::from(rel)) as usize
    };
    let stub = emit_stub(entry, previous)?;
    let mut jump = [0x90u8; 8];
    jump[0] = 0xE9;
    let rel = rel32(entry + 5, stub)?;
    jump[1..5].copy_from_slice(&rel);
    write_code(entry, &jump)?;
    Ok(())
}

unsafe fn make_trampoline(entry: usize) -> Result<usize, String> {
    let page = near_page(entry).ok_or("no nearby page for trampoline")?;
    let mut code = Vec::from(LOOK_PULL_PROLOGUE);
    code.extend([0xFF, 0x25, 0, 0, 0, 0]);
    code.extend(((entry + 8) as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
    Ok(page)
}

unsafe fn emit_stub(near: usize, previous: usize) -> Result<usize, String> {
    let page = near_page(near).ok_or("no nearby page for stub")?;
    let apply = crate::camera::apply_after_look as *const () as usize;
    // Windows x64: entered with rsp ≡ 8. Save rbx, keep 16-byte alignment for calls.
    let mut c: Vec<u8> = Vec::new();
    c.extend([0x53]); // push rbx
    c.extend([0x48, 0x83, 0xEC, 0x20]); // sub rsp, 0x20
    c.extend([0x48, 0x89, 0xCB]); // mov rbx, rcx
    c.extend([0x48, 0xB8]);
    c.extend((previous as u64).to_le_bytes());
    c.extend([0xFF, 0xD0]); // call rax  (vodka thunk or trampoline)
    c.extend([0x48, 0x89, 0xD9]); // mov rcx, rbx
    c.extend([0x48, 0xB8]);
    c.extend((apply as u64).to_le_bytes());
    c.extend([0xFF, 0xD0]); // call apply_after_look
    c.extend([0x48, 0x83, 0xC4, 0x20]); // add rsp, 0x20
    c.extend([0x5B]); // pop rbx
    c.extend([0xC3]); // ret
    if c.len() > 4096 {
        return Err("stub too large".into());
    }
    std::ptr::copy_nonoverlapping(c.as_ptr(), page as *mut u8, c.len());
    Ok(page)
}

fn rel32(from_end: usize, to: usize) -> Result<[u8; 4], String> {
    let rel = to as i64 - from_end as i64;
    i32::try_from(rel)
        .map(|r| r.to_le_bytes())
        .map_err(|_| "stub out of rel32 reach".into())
}

unsafe fn write_code(at: usize, bytes: &[u8]) -> Result<(), String> {
    let mut old = 0u32;
    if VirtualProtect(at as _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return Err("VirtualProtect failed".into());
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    VirtualProtect(at as _, bytes.len(), old, &mut old);
    FlushInstructionCache(GetCurrentProcess(), at as _, bytes.len());
    Ok(())
}

fn near_page(image: usize) -> Option<usize> {
    unsafe {
        let mut a = image;
        let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        while a < image.saturating_add(0x7000_0000) {
            if VirtualQuery(a as *const _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) == 0 {
                return None;
            }
            let b = mbi.BaseAddress as usize;
            if mbi.State == MEM_FREE && mbi.RegionSize >= 0x20000 {
                let want = (b + 0xffff) & !0xffff;
                let p = VirtualAlloc(
                    want as *const _,
                    0x1000,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE,
                );
                if !p.is_null() {
                    return Some(p as usize);
                }
            }
            a = b.saturating_add(mbi.RegionSize);
        }
        None
    }
}
