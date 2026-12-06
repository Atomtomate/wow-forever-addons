//! The process list on Windows: a toolhelp snapshot, then the full image path of each process
//! that may be opened. No child process, no PowerShell.

use crate::gamefind::{ProcessFacts, ProcessSource};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

/// Lists the processes of the machine that this user may open.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsProcesses;

/// Closes a handle when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by a successful call and is closed once, here.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn image_path(pid: u32) -> Option<String> {
    // SAFETY: plain call with a process id; a null result means "cannot open".
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let h = Handle(h);
    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` holds `size` u16 and outlives the call; the handle is open.
    let ok = unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut size) };
    if ok == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

impl ProcessSource for WindowsProcesses {
    fn processes(&self) -> Vec<ProcessFacts> {
        // SAFETY: plain call; INVALID_HANDLE_VALUE is the failure value.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let snap = Handle(snap);
        // SAFETY: an all-zero PROCESSENTRY32W is a valid value to fill in.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut out = Vec::new();
        // SAFETY: `entry` is sized as the API requires and the snapshot is open.
        let mut more = unsafe { Process32FirstW(snap.0, &mut entry) } != 0;
        while more {
            if let Some(exe) = image_path(entry.th32ProcessID) {
                out.push(ProcessFacts {
                    exe,
                    ..Default::default()
                });
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snap.0, &mut entry) } != 0;
        }
        out
    }
}
