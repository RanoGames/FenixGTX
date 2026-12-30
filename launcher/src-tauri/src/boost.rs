// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted conceptually from potatogamersauce/potato-launcher v5.0.10 Smart Boost (GPL-3.0-or-later)
// for Fenix GTX Launcher.
//! Optional Smart Boost while the game runs: lowers CPU priority and trims idle working-set RAM
//! of common background apps (Discord, Spotify, browsers, game stores), then restores original
//! priorities automatically when the game exits. Nothing is ever force-closed.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::{
    GetPriorityClass, OpenProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
    NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS, PROCESS_QUERY_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
};

const TARGETS: &[&str] = &[
    "discord.exe",
    "spotify.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
    "vivaldi.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "telegram.exe",
];

fn is_target(name: &str) -> bool {
    TARGETS.iter().any(|t| name.eq_ignore_ascii_case(t))
}

/// RAII guard: restores original priority classes of lowered background processes on drop.
pub struct Guard {
    saved: Vec<(u32, u32)>,
}

impl Guard {
    pub fn engage(enabled: bool) -> Option<Self> {
        if !enabled {
            return None;
        }
        let mut saved = Vec::new();
        // SAFETY: Win32 process snapshot and priority/working-set calls on matched background PIDs;
        // every handle is closed before returning.
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return None;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snap, &mut entry);
            while more.is_ok() {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if is_target(&name) {
                    let access =
                        PROCESS_QUERY_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA;
                    if let Ok(h) = OpenProcess(access, false, entry.th32ProcessID) {
                        let prev = GetPriorityClass(h);
                        if prev == NORMAL_PRIORITY_CLASS.0
                            && SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS).is_ok()
                        {
                            saved.push((entry.th32ProcessID, prev));
                        }
                        let _ = K32EmptyWorkingSet(h);
                        let _ = CloseHandle(h);
                    }
                }
                more = Process32NextW(snap, &mut entry);
            }
            let _ = CloseHandle(snap);
        }
        Some(Self { saved })
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        for &(pid, prev) in &self.saved {
            // SAFETY: best-effort restore of previously recorded process priority.
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                    let _ = SetPriorityClass(h, PROCESS_CREATION_FLAGS(prev));
                    let _ = CloseHandle(h);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_background_apps_case_insensitively() {
        assert!(is_target("Discord.exe"));
        assert!(is_target("CHROME.EXE"));
        assert!(is_target("steamwebhelper.exe"));
        assert!(!is_target("fenix.exe"));
        assert!(!is_target("game_scarlett_master.exe"));
    }
}
