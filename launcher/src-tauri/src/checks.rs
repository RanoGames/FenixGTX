// SPDX-License-Identifier: GPL-3.0-or-later
//! Native preflight. Intel desktop models and file requirements adapted from Suspect / Coroq.
use std::path::Path;
use windows::{
    core::HSTRING,
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
};
pub const TTPF_BYTES: u64 = 34_411_776;
/// Beside the game's program: the libraries it imports that neither Windows nor the engine has, and
/// the manifest with its id. Without them it closes a few seconds after the start (0x80000003).
pub const GAME_FILES: [&str; 5] = [
    "Bink2Scarlett.dll",
    "libHttpClient.GDK.dll",
    "XboxBvhBuilder.dll",
    "amd_fidelityfx_loader_xbox.dll",
    "MicrosoftGame.Config",
];

fn microcode_of(value: &[u8]) -> u32 {
    match value.len() {
        4 | 8 => value.last_chunk().map_or(0, |b| u32::from_le_bytes(*b)),
        _ => 0,
    }
}

/// The processor's microcode as Windows keeps it in the registry, 0 when it cannot be read.
fn microcode() -> u32 {
    let (sub, value) = (
        HSTRING::from(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
        HSTRING::from("Update Revision"),
    );
    let mut buf = [0u8; 16];
    let mut size = buf.len() as u32;
    // SAFETY: the buffer and its size in bytes are ours and live through the call.
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &sub,
            &value,
            RRF_RT_REG_BINARY,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if r == ERROR_SUCCESS {
        microcode_of(&buf[..(size as usize).min(buf.len())])
    } else {
        0
    }
}

/// The microcode in which Intel corrected the instability of the Core desktop processors of [`unstable_intel`].
pub const MICROCODE_FIXED: u32 = 0x12B;

/// Whether `cpu` is one of the 24 Core desktop models of the 13th and 14th generations that Intel lists as unstable
/// until their microcode is [`MICROCODE_FIXED`]. The laptop ones (HX, H) and the smaller ones (T, i5-13600) are not.
fn unstable_intel(cpu: &str) -> bool {
    cpu.contains("Intel")
        && cpu
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .any(|word| {
                let Some((family, model)) = word.split_once('-') else {
                    return false;
                };
                let Some(rest) = model
                    .strip_prefix("13")
                    .or_else(|| model.strip_prefix("14"))
                else {
                    return false;
                };
                match family {
                    "i9" => matches!(rest, "900" | "900F" | "900K" | "900KF" | "900KS"),
                    "i7" => matches!(rest, "700" | "700F" | "700K" | "700KF" | "790F"),
                    "i5" => matches!(rest, "600K" | "600KF"),
                    _ => false,
                }
            })
}

/// Windows `TdrDelay` (seconds before WDDM resets a busy GPU driver; default 2 s when unset).
pub const TDR_RECOMMENDED: u32 = 10;

pub fn read_tdr_delay() -> u32 {
    let mut val = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: stack u32 buffer and exact byte length.
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers"),
            windows::core::w!("TdrDelay"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if r == ERROR_SUCCESS && val > 0 {
        val
    } else {
        2
    }
}

/// Elevated helper: sets `TdrDelay = 10` (or deletes it to restore Windows' 2 s default).
pub fn apply_tdr(enable_10s: bool) -> u32 {
    let mut key = HKEY::default();
    // SAFETY: standard HKLM registry write executed only in elevated subprocess.
    unsafe {
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers"),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != ERROR_SUCCESS
        {
            return 5;
        }
        let res = if enable_10s {
            let bytes = TDR_RECOMMENDED.to_le_bytes();
            RegSetValueExW(
                key,
                windows::core::w!("TdrDelay"),
                0,
                REG_DWORD,
                Some(&bytes),
            )
        } else {
            let del = RegDeleteValueW(key, windows::core::w!("TdrDelay"));
            if del == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
                ERROR_SUCCESS
            } else {
                del
            }
        };
        let _ = RegCloseKey(key);
        res.0
    }
}

/// Converts DXGI NVIDIA driver string (e.g. `32.0.16.2147`) to marketing version (`(621, 47)`).
fn nvidia_marketing_version(driver: &str) -> Option<(u32, u32)> {
    let mut parts = driver.trim().split('.');
    let _a: u32 = parts.next()?.parse().ok()?;
    let _b: u32 = parts.next()?.parse().ok()?;
    let c: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if d >= 10_000 {
        return None;
    }
    Some(((c % 10) * 100 + d / 100, d % 100))
}

fn nvidia_621_warning(vendor: &str, driver: &str) -> Option<String> {
    if !vendor.eq_ignore_ascii_case("NVIDIA") {
        return None;
    }
    let (major, minor) = nvidia_marketing_version(driver)?;
    (major == 621).then(|| format!("{major}.{minor:02}"))
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct Checks {
    pub missing: Vec<String>,
    pub graphics_bytes: Option<u64>,
    pub graphics_ok: bool,
    pub intel_warning: Option<String>,
    pub nvidia_621_warning: Option<String>,
    pub tdr_delay_secs: u32,
    pub memory: crate::pagefile::State,
}
fn files(exe: &Path) -> (Vec<String>, Option<u64>) {
    let dir = exe.parent().unwrap_or(Path::new(""));
    let mut missing = Vec::new();
    if !exe.is_file()
        || !exe
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("game_scarlett_master.exe"))
    {
        missing.push("game_scarlett_master.exe".into())
    }
    for name in GAME_FILES {
        if !dir.join(name).is_file() {
            missing.push(name.into())
        }
    }
    (
        missing,
        dir.join("data/ttdb/graphics/ttdb_graphics.ttpf")
            .metadata()
            .ok()
            .map(|m| m.len()),
    )
}
pub fn inspect(exe: &Path, vendor: &str, driver_version: &str) -> Checks {
    let (missing, graphics_bytes) = files(exe);
    let mut buf = [0u16; 256];
    let mut len = 512u32;
    unsafe {
        let _ = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            windows::core::w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        );
    }
    let rev = microcode();
    let intel_warning = (unstable_intel(&String::from_utf16_lossy(&buf))
        && (1..MICROCODE_FIXED).contains(&rev))
    .then(|| format!("0x{rev:X}"));
    Checks {
        missing,
        graphics_bytes,
        graphics_ok: graphics_bytes == Some(TTPF_BYTES),
        intel_warning,
        nvidia_621_warning: nvidia_621_warning(vendor, driver_version),
        tdr_delay_secs: read_tdr_delay(),
        memory: crate::pagefile::state(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_files() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("game_scarlett_master.exe");
        std::fs::write(&p, []).unwrap();
        assert_eq!(files(&p).0.len(), 5);
        for n in GAME_FILES {
            std::fs::write(d.path().join(n), []).unwrap()
        }
        assert!(files(&p).0.is_empty());
    }
    #[test]
    fn desktop_only() {
        assert!(unstable_intel("Intel Core i7-14700KF"));
        assert!(!unstable_intel("Intel i9-13900HX"));
        assert_eq!(microcode_of(&[0, 0, 0, 0, 43, 1, 0, 0]), 0x12b);
    }
    #[test]
    fn detects_nvidia_621_driver() {
        assert_eq!(nvidia_marketing_version("32.0.16.2147"), Some((621, 47)));
        assert_eq!(nvidia_marketing_version("32.0.16.1742"), Some((617, 42)));
        assert_eq!(nvidia_marketing_version("32.0.15.6636"), Some((566, 36)));
        assert_eq!(nvidia_621_warning("NVIDIA", "32.0.16.2147").as_deref(), Some("621.47"));
        assert_eq!(nvidia_621_warning("NVIDIA", "32.0.16.1742"), None);
        assert_eq!(nvidia_621_warning("AMD", "32.0.16.2147"), None);
    }
}
