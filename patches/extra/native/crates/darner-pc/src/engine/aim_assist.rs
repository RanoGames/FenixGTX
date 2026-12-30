// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from potatogamersauce/potato-launcher (`engine/crates/larp-hle/src/aimassist.rs`, 2026-12-26)
// for Fenix GTX / Darner Native.
//! Automatically disables console aim assist while keyboard+mouse is used, and restores the
//! title's own setting when a gamepad is used.
//!
//! `FENIX_AIM_ASSIST`: `auto` (default), `on` (never changed), `off` (always free aim).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

/// Build 1.0.2.1 check: `mov ecx, [rip + disp32]; cmp ecx, -1` referencing `MODE`.
const ASKS: usize = 0x0095_4900;
const MODE: usize = 0x06D3_1898;
const FREE: u32 = 2;
const UNTOUCHED: u32 = u32::MAX - 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asked {
    Auto,
    On,
    Off,
}

fn asked(value: Option<&str>) -> Asked {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("on" | "1" | "keep") => Asked::On,
        Some("off" | "0" | "free") => Asked::Off,
        _ => Asked::Auto,
    }
}

static AT: AtomicUsize = AtomicUsize::new(0);
static ASKED: OnceLock<Asked> = OnceLock::new();
static OWN: AtomicU32 = AtomicU32::new(UNTOUCHED);

fn step(now: u32, own: u32, free: bool) -> Option<(u32, u32)> {
    if free {
        (now != FREE).then_some((FREE, now))
    } else {
        (own != UNTOUCHED).then_some((if now == FREE { own } else { now }, UNTOUCHED))
    }
}

/// Verifies the build's aim-mode global and arms per-frame switching.
///
/// # Safety
/// `base` is the mapped title image.
pub(super) unsafe fn install(base: usize) {
    let mode = *ASKED.get_or_init(|| {
        let v = std::env::var("FENIX_AIM_ASSIST")
            .or_else(|_| std::env::var("LARP_AIM_ASSIST"))
            .ok();
        asked(v.as_deref())
    });
    if mode == Asked::On {
        return;
    }
    // SAFETY: mapped title image verified by caller; check image size first.
    let size = unsafe {
        let pe = base + ((base + 0x3C) as *const u32).read_unaligned() as usize;
        ((pe + 0x50) as *const u32).read_unaligned() as usize
    };
    if size < MODE + 4 {
        tracing::warn!("aim assist: another build; left as it is");
        return;
    }
    // SAFETY: inside mapped title code.
    let code = unsafe { std::slice::from_raw_parts((base + ASKS) as *const u8, 9) };
    let to = i32::from_le_bytes([code[2], code[3], code[4], code[5]]);
    let named = (ASKS + 6).wrapping_add_signed(to as isize);
    if code[..2] != [0x8B, 0x0D] || code[6..] != [0x83, 0xF9, 0xFF] || named != MODE {
        tracing::warn!("aim assist: signature mismatch; left as it is");
        return;
    }
    AT.store(base + MODE, Relaxed);
    tracing::info!(?mode, "aim assist: auto free-aim on mouse/keyboard, game default on gamepad (FENIX_AIM_ASSIST)");
}

/// Called once per frame from `system::frame()`.
pub(crate) fn frame() {
    let at = AT.load(Relaxed);
    if at == 0 {
        return;
    }
    let free = match ASKED.get() {
        Some(Asked::Off) => true,
        _ => match darner_input::pad_in_hand() {
            Some(pad) => !pad,
            None => return,
        },
    };
    // SAFETY: verified aligned 4-byte global inside title's writable data section.
    let mode = unsafe { AtomicU32::from_ptr(at as *mut u32) };
    let now = mode.load(Relaxed);
    if let Some((write, own)) = step(now, OWN.load(Relaxed), free)
        && mode.compare_exchange(now, write, Relaxed, Relaxed).is_ok()
    {
        let before = OWN.swap(own, Relaxed);
        if (before == UNTOUCHED) != (own == UNTOUCHED) {
            tracing::info!(free, previous = now as i32, "aim assist: switched");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: u32 = u32::MAX;

    #[test]
    fn mouse_sets_free_aim_and_pad_restores() {
        assert_eq!(step(NONE, UNTOUCHED, false), None);
        assert_eq!(step(NONE, UNTOUCHED, true), Some((FREE, NONE)));
        assert_eq!(step(FREE, NONE, true), None);
        assert_eq!(step(FREE, NONE, false), Some((NONE, UNTOUCHED)));
        assert_eq!(step(FREE, 1, false), Some((1, UNTOUCHED)));
    }

    #[test]
    fn env_parsing() {
        assert_eq!(asked(None), Asked::Auto);
        assert_eq!(asked(Some("on")), Asked::On);
        assert_eq!(asked(Some("0")), Asked::Off);
        assert_eq!(asked(Some("auto")), Asked::Auto);
    }
}
