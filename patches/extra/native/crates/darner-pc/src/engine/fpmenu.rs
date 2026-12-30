// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from potatogamersauce/potato-launcher (`engine/crates/larp-hle/src/fpmenu.rs`, 2026-12-29),
// originally from 0xAuro/NativeFirstPerson 0.7.0 (GPL-3.0-or-later).
//! Exposes the hidden First Person prompt inside the game's native camera wheel
//! (hold Z / D-pad Down), toggling `first_person` identically to F7.
//!
//! `FENIX_FP_MENU=0` disables this hook.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use darner_loader::callhook::{self, Regs};

const REGISTER_CALL: usize = 0x0422_426F;
const REGISTER: usize = 0x0041_7E80;
const TOGGLE_CALL: usize = 0x0422_42BA;
const TOGGLE: usize = 0x020B_9640;
/// `mov eax, 198h` -> `mov eax, 1`: allows the native camera menu prompt to display.
const ALLOW: usize = 0x036C_A407;
const ALLOW_OLD: [u8; 5] = [0xB8, 0x98, 0x01, 0, 0];
const ALLOW_NEW: [u8; 5] = [0xB8, 0x01, 0, 0, 0];

const MANAGER: usize = 0x0A9B_3E18;
const PRESSED_COUNT: usize = 0xE94;
const PRESSED_LIST: usize = 0xE98;
const PRESSED: usize = 0x0014_C9A0;
const PROMPT: u32 = 0x5596_A781;

const DOMINANT_DIRECTOR: usize = 0x098C_14E8;
const GAMEPLAY_DIRECTOR: usize = 0x099F_ECE8;
/// Debounce window so one button press toggles once.
const AGAIN_US: u64 = 300_000;

static BASE: AtomicUsize = AtomicUsize::new(0);
static LAST_US: AtomicU64 = AtomicU64::new(0);

fn now_us() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64 + 1
}

fn pointer(p: u64) -> bool {
    p > 0x1_0000 && p < 0x7FFF_FFFF_0000 && p % 4 == 0
}

unsafe extern "C" fn before_register(regs: *mut Regs) {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: saved register block from callhook thunk, live for this call.
    let r = unsafe { &*regs };
    if base == 0 || !pointer(r.rcx) || !pointer(r.r8) || r.rdx as u32 == PROMPT {
        return;
    }
    // SAFETY: verified target function `REGISTER` with caller's manager (`rcx`) and context (`r8`).
    unsafe {
        std::mem::transmute::<usize, extern "C" fn(u64, u32, u64) -> u64>(base + REGISTER)(r.rcx, PROMPT, r.r8);
    }
}

unsafe extern "C" fn before_toggle(_: *mut Regs) {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return;
    }
    // SAFETY: verified globals inside build 1.0.2.1 on the game's camera/menu thread.
    let pressed = unsafe {
        let word = |at: usize| ((base + at) as *const u64).read_unaligned();
        let manager = word(MANAGER);
        if !pointer(manager)
            || !pointer(word(GAMEPLAY_DIRECTOR))
            || word(GAMEPLAY_DIRECTOR) != word(DOMINANT_DIRECTOR)
        {
            return;
        }
        let count = ((manager as usize + PRESSED_COUNT) as *const u32).read_unaligned();
        let list = ((manager as usize + PRESSED_LIST) as *const u64).read_unaligned();
        count != 0
            && pointer(list)
            && std::mem::transmute::<usize, extern "C" fn(u32, u64, u32) -> u8>(base + PRESSED)(count, list, PROMPT) != 0
    };
    if pressed {
        let now = now_us();
        if now.saturating_sub(LAST_US.swap(now, Ordering::Relaxed)) >= AGAIN_US {
            super::first_person::ask_from_prompt();
        }
    }
}

/// Installs the native camera-wheel First Person prompt hooks if the build matches.
/// Non-fatal on mismatch or when disabled via `FENIX_FP_MENU=0`.
///
/// # Safety
/// `base` is the mapped title image before any title code runs.
pub(super) unsafe fn install(base: usize) {
    if std::env::var("FENIX_FP_MENU").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false")) {
        return;
    }
    // SAFETY: PE headers at image base (`SizeOfImage` at +0x50 of optional header).
    let size = unsafe {
        let pe = base + ((base + 0x3C) as *const u32).read_unaligned() as usize;
        ((pe + 0x50) as *const u32).read_unaligned() as usize
    };
    if size < MANAGER + 8 {
        tracing::warn!("first-person menu: another build; skipped");
        return;
    }
    // SAFETY: bounds verified against `SizeOfImage`.
    let code = |at: usize| unsafe { std::slice::from_raw_parts((base + at) as *const u8, 5) };
    for (call, target) in [(REGISTER_CALL, REGISTER), (TOGGLE_CALL, TOGGLE)] {
        if !callhook::is_call_to(code(call), base + call, base + target) {
            tracing::warn!("first-person menu: title+{call:#x} is other code; skipped");
            return;
        }
    }
    if code(ALLOW) != ALLOW_OLD {
        tracing::warn!("first-person menu: title+{ALLOW:#x} is other code; skipped");
        return;
    }
    BASE.store(base, Ordering::Release);
    // SAFETY: verified call sites and bytes before title execution.
    let res = unsafe {
        callhook::redirect_call(base + TOGGLE_CALL, base + TOGGLE, before_toggle)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                callhook::redirect_call(base + REGISTER_CALL, base + REGISTER, before_register)
                    .map_err(|e| e.to_string())
            })
            .and_then(|()| darner_loader::patch(base + ALLOW, &ALLOW_OLD, &ALLOW_NEW).map_err(|e| e.to_string()))
    };
    match res {
        Ok(()) => tracing::info!("first-person menu: native camera wheel prompt unlocked (FENIX_FP_MENU)"),
        Err(why) => tracing::warn!("first-person menu: not installed: {why}"),
    }
}
