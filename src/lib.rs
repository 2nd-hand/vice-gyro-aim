//! VISE plugin: DualSense gyro aiming while holding L2 on foot.

#![allow(unsafe_op_in_unsafe_fn)]
#![allow(non_snake_case)]

mod camera;
mod config;
mod gyro;
mod hid;
mod hook;
mod locale;
mod log;
mod pause;
mod title;
mod vise;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;

static MODULE: AtomicUsize = AtomicUsize::new(0);

fn module_dir() -> Option<std::path::PathBuf> {
    let h = MODULE.load(Ordering::Relaxed);
    if h == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let len = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(
            h as _,
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    };
    if len == 0 {
        return None;
    }
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
    path.parent().map(std::path::Path::to_path_buf)
}

pub(crate) fn ensure_runtime_init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let h = MODULE.load(Ordering::Acquire);
        if h != 0 {
            log::init_beside_module(h);
        }
        log::line("GyroAim: runtime initialized");
        let dir = module_dir().unwrap_or_else(|| std::path::PathBuf::from("plugins"));
        config::init(dir.join("GyroAim.ini"));
        hid::start();
    });
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    module: *mut std::ffi::c_void,
    reason: u32,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    const DLL_PROCESS_ATTACH: u32 = 1;
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module as usize, Ordering::Release);
        windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls(module);
    }
    1
}
