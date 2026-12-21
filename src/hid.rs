//! DualSense / DualSense Edge HID reader. Opens the pad shared so vodka keeps its own reports.

use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const PAD_UP: u16 = 0x0001;
pub const PAD_DOWN: u16 = 0x0002;
pub const PAD_LEFT: u16 = 0x0004;
pub const PAD_RIGHT: u16 = 0x0008;
pub const PAD_LB: u16 = 0x0100;
pub const PAD_RB: u16 = 0x0200;
pub const PAD_A: u16 = 0x1000;
pub const PAD_B: u16 = 0x2000;
pub const PAD_TRIANGLE: u16 = 0x4000;

/// DualSense gyro is 1024 LSB per degree/s (Linux hid-playstation).
pub const GYRO_LSB_PER_DPS: f32 = 1024.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub gyro_x: i16,
    pub gyro_y: i16,
    #[allow(dead_code)]
    pub gyro_z: i16,
    pub timestamp: u32,
    pub l2: u8,
    pub buttons: u16,
}

static LATEST: Mutex<Sample> = Mutex::new(Sample {
    gyro_x: 0,
    gyro_y: 0,
    gyro_z: 0,
    timestamp: 0,
    l2: 0,
    buttons: 0,
});
static CONNECTED: AtomicBool = AtomicBool::new(false);
static BUTTONS: AtomicU16 = AtomicU16::new(0);
static L2: AtomicU32 = AtomicU32::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn start() {
    let mut thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
    if thread.is_none() && !STOP.load(Ordering::Acquire) {
        *thread = std::thread::Builder::new()
            .name("gyroaim-hid".into())
            .spawn(reader::run)
            .ok();
    }
}

pub fn stop() {
    STOP.store(true, Ordering::Release);
}

pub fn connected() -> bool {
    CONNECTED.load(Ordering::Acquire)
}

pub fn buttons() -> (u16, bool) {
    (BUTTONS.load(Ordering::Acquire), connected())
}

pub fn latest() -> Sample {
    *LATEST.lock().unwrap_or_else(|e| e.into_inner())
}

fn publish(sample: Sample) {
    BUTTONS.store(sample.buttons, Ordering::Release);
    L2.store(u32::from(sample.l2), Ordering::Release);
    *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = sample;
}

/// Offsets of `(l2, buttons, gyro)` inside a DualSense input report, including the report id.
pub fn offsets(report_id: u8, bluetooth: bool) -> Option<(usize, usize, usize)> {
    match (report_id, bluetooth) {
        (0x01, false) => Some((5, 8, 16)),
        (0x31, true) => Some((6, 9, 17)),
        _ => None,
    }
}

pub fn parse(report: &[u8], bluetooth: bool) -> Option<Sample> {
    let report_id = *report.first()?;
    let (l2_at, buttons_at, gyro_at) = offsets(report_id, bluetooth)?;
    if report.len() < gyro_at + 12 || report.len() < buttons_at + 3 || report.len() <= l2_at {
        return None;
    }
    let b0 = report[buttons_at];
    let b1 = report[buttons_at + 1];
    let mut buttons = match b0 & 0x0F {
        0 => PAD_UP,
        1 => PAD_UP | PAD_RIGHT,
        2 => PAD_RIGHT,
        3 => PAD_RIGHT | PAD_DOWN,
        4 => PAD_DOWN,
        5 => PAD_DOWN | PAD_LEFT,
        6 => PAD_LEFT,
        7 => PAD_LEFT | PAD_UP,
        _ => 0,
    };
    if b0 & 0x20 != 0 {
        buttons |= PAD_A;
    }
    if b0 & 0x40 != 0 {
        buttons |= PAD_B;
    }
    if b0 & 0x80 != 0 {
        buttons |= PAD_TRIANGLE;
    }
    if b1 & 0x01 != 0 {
        buttons |= PAD_LB;
    }
    if b1 & 0x02 != 0 {
        buttons |= PAD_RB;
    }
    let gyro = |at: usize| i16::from_le_bytes([report[at], report[at + 1]]);
    let ts_at = gyro_at + 12;
    let timestamp = if report.len() >= ts_at + 4 {
        u32::from_le_bytes([
            report[ts_at],
            report[ts_at + 1],
            report[ts_at + 2],
            report[ts_at + 3],
        ])
    } else {
        0
    };
    Some(Sample {
        gyro_x: gyro(gyro_at),
        gyro_y: gyro(gyro_at + 2),
        gyro_z: gyro(gyro_at + 4),
        timestamp,
        l2: report[l2_at],
        buttons,
    })
}

pub fn chord_held(chord: &str, buttons: u16) -> bool {
    if chord.trim().is_empty() {
        return false;
    }
    let mut need = 0u16;
    for part in chord.split('+') {
        need |= match part.trim() {
            "dpad_up" | "up" => PAD_UP,
            "dpad_down" | "down" => PAD_DOWN,
            "dpad_left" | "left" => PAD_LEFT,
            "dpad_right" | "right" => PAD_RIGHT,
            "l1" => PAD_LB,
            "r1" => PAD_RB,
            "cross" | "a" => PAD_A,
            "circle" | "b" => PAD_B,
            "triangle" | "y" => PAD_TRIANGLE,
            _ => return false,
        };
    }
    need != 0 && buttons & need == need
}

mod reader {
    use super::*;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HidD_GetAttributes, HidD_GetHidGuid, HIDD_ATTRIBUTES,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

    const SCAN: Duration = Duration::from_secs(2);
    const BLUETOOTH_HID: &str = "00001124-0000-1000-8000-00805f9b34fb";

    struct Pad {
        bluetooth: bool,
        handle: HANDLE,
        overlapped: Box<OVERLAPPED>,
        buffer: Box<[u8; 128]>,
        pending: bool,
    }

    impl Pad {
        fn start(&mut self) -> bool {
            unsafe {
                ResetEvent(self.overlapped.hEvent);
            }
            let ok = unsafe {
                ReadFile(
                    self.handle,
                    self.buffer.as_mut_ptr(),
                    self.buffer.len() as u32,
                    std::ptr::null_mut(),
                    &mut *self.overlapped,
                )
            };
            if ok == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
                return false;
            }
            self.pending = true;
            true
        }

        fn drain(&mut self) -> bool {
            for _ in 0..64 {
                if !self.pending && !self.start() {
                    return false;
                }
                if unsafe { WaitForSingleObject(self.overlapped.hEvent, 0) } != WAIT_OBJECT_0 {
                    return true;
                }
                let mut read = 0u32;
                self.pending = false;
                if unsafe { GetOverlappedResult(self.handle, &*self.overlapped, &mut read, 0) } == 0 {
                    return false;
                }
                let report = &self.buffer[..(read as usize).min(self.buffer.len())];
                if let Some(sample) = parse(report, self.bluetooth) {
                    publish(sample);
                }
            }
            true
        }
    }

    impl Drop for Pad {
        fn drop(&mut self) {
            unsafe {
                if self.pending {
                    CancelIoEx(self.handle, &*self.overlapped);
                    let mut read = 0u32;
                    GetOverlappedResult(self.handle, &*self.overlapped, &mut read, 1);
                }
                CloseHandle(self.handle);
                CloseHandle(self.overlapped.hEvent);
            }
        }
    }

    pub fn run() {
        let mut pads: Vec<Pad> = Vec::new();
        let mut next_scan: Option<Instant> = None;
        let mut logged = false;
        while !STOP.load(Ordering::Acquire) {
            if pads.is_empty() && next_scan.is_none_or(|at| Instant::now() >= at) {
                pads = scan();
                next_scan = Some(Instant::now() + SCAN);
                if !pads.is_empty() && !logged {
                    logged = true;
                    let link = if pads[0].bluetooth { "Bluetooth" } else { "USB" };
                    crate::log::line(&format!("GyroAim: DualSense found over HID ({link})"));
                }
            }
            pads.retain_mut(Pad::drain);
            CONNECTED.store(!pads.is_empty(), Ordering::Release);
            if pads.is_empty() {
                BUTTONS.store(0, Ordering::Release);
                L2.store(0, Ordering::Release);
            }
            std::thread::sleep(Duration::from_millis(if pads.is_empty() { 50 } else { 2 }));
        }
    }

    fn scan() -> Vec<Pad> {
        let mut found = Vec::new();
        unsafe {
            let mut guid: GUID = std::mem::zeroed();
            HidD_GetHidGuid(&mut guid);
            let set = SetupDiGetClassDevsW(
                &guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if set == INVALID_HANDLE_VALUE as isize {
                return found;
            }
            let start = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
            for index in 0.. {
                let mut iface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                iface.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut iface) == 0 {
                    break;
                }
                let mut size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &iface,
                    std::ptr::null_mut(),
                    0,
                    &mut size,
                    std::ptr::null_mut(),
                );
                if (size as usize) <= start {
                    continue;
                }
                let mut storage = vec![0u64; (size as usize).div_ceil(8)];
                let detail = storage.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &iface,
                    detail,
                    size,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }
                let path_ptr = (*detail).DevicePath.as_ptr();
                let mut len = 0usize;
                while *path_ptr.add(len) != 0 {
                    len += 1;
                }
                let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
                let Some(bluetooth) = classify(&path) else {
                    continue;
                };
                if let Some(pad) = open_pad(&path, bluetooth) {
                    found.push(pad);
                    break;
                }
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        found
    }

    fn classify(path: &str) -> Option<bool> {
        let p = path.to_ascii_lowercase();
        let bluetooth = p.contains(BLUETOOTH_HID) || p.contains("vid&0002054c");
        let sony = p.contains("vid_054c") || p.contains("vid&0002054c");
        if !sony {
            return None;
        }
        if p.contains("pid_0ce6") || p.contains("pid&0ce6") || p.contains("pid_0df2") || p.contains("pid&0df2")
        {
            Some(bluetooth)
        } else {
            None
        }
    }

    fn open_pad(path: &str, bluetooth: bool) -> Option<Pad> {
        unsafe {
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let handle = CreateFileW(
                wide.as_ptr(),
                FILE_GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
            attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            if !HidD_GetAttributes(handle, &mut attr)
                || attr.VendorID != 0x054C
                || !matches!(attr.ProductID, 0x0CE6 | 0x0DF2)
            {
                CloseHandle(handle);
                return None;
            }
            let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if event.is_null() {
                CloseHandle(handle);
                return None;
            }
            let mut overlapped: Box<OVERLAPPED> = Box::new(std::mem::zeroed());
            overlapped.hEvent = event;
            Some(Pad {
                bluetooth,
                handle,
                overlapped,
                buffer: Box::new([0u8; 128]),
                pending: false,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb_report(l2: u8, buttons0: u8, gx: i16, gy: i16, gz: i16) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[5] = l2;
        r[8] = buttons0;
        r[16..18].copy_from_slice(&gx.to_le_bytes());
        r[18..20].copy_from_slice(&gy.to_le_bytes());
        r[20..22].copy_from_slice(&gz.to_le_bytes());
        r[28..32].copy_from_slice(&1234u32.to_le_bytes());
        r
    }

    #[test]
    fn usb_report_reads_gyro_and_l2() {
        let r = usb_report(200, 0x08 | 0x20, 10, -20, 30);
        let s = parse(&r, false).unwrap();
        assert_eq!(s.l2, 200);
        assert_eq!(s.gyro_x, 10);
        assert_eq!(s.gyro_y, -20);
        assert_eq!(s.gyro_z, 30);
        assert_eq!(s.timestamp, 1234);
        assert_eq!(s.buttons & PAD_A, PAD_A);
    }

    #[test]
    fn bt_full_report_is_shifted_by_one() {
        let mut r = vec![0u8; 78];
        r[0] = 0x31;
        r[6] = 90;
        r[9] = 0x40;
        r[17..19].copy_from_slice(&7i16.to_le_bytes());
        r[19..21].copy_from_slice(&8i16.to_le_bytes());
        r[21..23].copy_from_slice(&9i16.to_le_bytes());
        let s = parse(&r, true).unwrap();
        assert_eq!(s.l2, 90);
        assert_eq!(s.gyro_x, 7);
        assert_eq!(s.buttons & PAD_B, PAD_B);
    }

    #[test]
    fn short_bt_report_has_no_gyro() {
        let mut r = vec![0u8; 10];
        r[0] = 0x01;
        assert!(parse(&r, true).is_none());
    }

    #[test]
    fn chord_requires_all_buttons() {
        assert!(chord_held("dpad_up+triangle", PAD_UP | PAD_TRIANGLE));
        assert!(!chord_held("dpad_up+triangle", PAD_UP));
        assert!(!chord_held("", PAD_UP));
    }

    #[test]
    #[ignore]
    fn live_dualsense_reports_gyro() {
        start();
        let start = std::time::Instant::now();
        let mut saw = false;
        while start.elapsed() < std::time::Duration::from_secs(3) {
            if connected() {
                let s = latest();
                if s.timestamp != 0 || s.gyro_x != 0 || s.gyro_y != 0 || s.l2 != 0 {
                    saw = true;
                    eprintln!(
                        "live gyro x={} y={} z={} l2={} ts={}",
                        s.gyro_x, s.gyro_y, s.gyro_z, s.l2, s.timestamp
                    );
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        stop();
        assert!(connected() || saw, "DualSense was not opened over HID");
        assert!(saw, "opened DualSense but saw no gyro/L2/timestamp samples");
    }
}
