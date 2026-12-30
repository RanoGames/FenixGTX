// SPDX-License-Identifier: GPL-3.0-or-later
//! Adapted from DKSus17/Suspect (larp-more-better). Native UAC with exit status.
use std::mem::size_of;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const PAGE_FILE: &str = "--fix-pagefile";
pub const TDR_SET: &str = "--set-tdr-10";
pub const TDR_RESET: &str = "--reset-tdr";
const WAIT_MS: u32 = 120_000;

/// A Windows handle of ours, closed at the end.
pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle is ours and is not used after this.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// COM for the shell call, on a thread that may have it already in another mode.
struct Apartment(bool);
impl Apartment {
    fn new() -> Apartment {
        // SAFETY: undone on the same thread when it is ours to undo.
        Apartment(
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                .is_ok(),
        )
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: the pair of the successful call above.
            unsafe { CoUninitialize() }
        }
    }
}

pub fn run(exe: &std::path::Path, args: &str) -> Result<u32, String> {
    let (file, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    let _com = Apartment::new();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the strings live through the call; the process handle is ours and closed by its guard.
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
                "cancelled".into()
            } else {
                format!("elevate_failed:{}", e.message())
            });
        }
        if info.hProcess.is_invalid() {
            return Err("elevate_failed".into());
        }
        let process = Handle(info.hProcess);
        if WaitForSingleObject(process.0, WAIT_MS) != WAIT_OBJECT_0 {
            return Err("elevate_slow".into());
        }
        let mut code = 1;
        GetExitCodeProcess(process.0, &mut code).map_err(|e| e.to_string())?;
        Ok(code)
    }
}
