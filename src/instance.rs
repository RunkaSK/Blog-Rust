use super::wide;
use crate::win32::*;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::ptr::null;

pub const OPEN_PENDING: u32 = WM_APP + 1;
const OPEN_FILES: usize = 0x4252_4F50;
const MAX_BYTES: usize = 128 * 1024;

pub struct StartupLock(Handle);

impl StartupLock {
    pub fn acquire() -> Option<Self> {
        let name = wide(r"Local\BlogRust.TabbedEditor.Startup");
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle == 0 {
            return None;
        }
        match unsafe { WaitForSingleObject(handle, 10_000) } {
            0 | 0x80 => Some(Self(handle)),
            _ => {
                unsafe { CloseHandle(handle) };
                None
            }
        }
    }
}

impl Drop for StartupLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

pub fn forward(window: Handle, paths: &[PathBuf]) -> bool {
    let units: Vec<u16> = paths
        .iter()
        .flat_map(|path| path.as_os_str().encode_wide().chain(Some(0)))
        .chain(Some(0))
        .collect();
    let size = units.len() * size_of::<u16>();
    if size > MAX_BYTES {
        return false;
    }
    let packet = CopyData {
        kind: OPEN_FILES,
        size: size as u32,
        data: units.as_ptr().cast(),
    };
    let mut result = 0;
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        if process != 0 {
            AllowSetForegroundWindow(process);
        }
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            0,
            &packet as *const CopyData as isize,
            0x0002 | 0x0020,
            5_000,
            &mut result,
        ) != 0
            && result == 1
    }
}

// WM_COPYDATA supplies a buffer owned by Windows for the duration of the callback.
pub unsafe fn receive(parameter: isize) -> Option<Vec<PathBuf>> {
    let packet = (parameter as *const CopyData).as_ref()?;
    let size = packet.size as usize;
    if packet.kind != OPEN_FILES
        || !(2..=MAX_BYTES).contains(&size)
        || size % 2 != 0
        || packet.data.is_null()
        || (packet.data as usize) % 2 != 0
    {
        return None;
    }
    let units = std::slice::from_raw_parts(packet.data.cast::<u16>(), size / 2);
    if units.last() != Some(&0) {
        return None;
    }
    let paths: Vec<_> = units
        .split(|&unit| unit == 0)
        .take_while(|part| !part.is_empty())
        .map(|part| PathBuf::from(OsString::from_wide(part)))
        .collect();
    paths.iter().all(|path| path.is_absolute()).then_some(paths)
}
