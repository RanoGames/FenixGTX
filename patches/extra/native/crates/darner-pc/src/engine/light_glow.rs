// SPDX-License-Identifier: GPL-3.0-or-later
// Original work Copyright (C) larpcity/larp contributors & Potato Launcher (GNU GPL v3.0).
// Ported to Fenix GTX (darner-pc).
//! Tames the title's bloom and lens-flare glow around bright lights (`light_glow`).
//!
//! Once a frame the title builds its post-processing settings from its time-of-day
//! values table (`VALUES` at `+0x0ab4_8d40`). Stock GTA VI defaults `postfx_intensity_bloom`
//! (`VALUES[0x288]`) to `2.88` and full `postfx_lens_flares_intensity` (`VALUES[0x33c]`),
//! washing out clubs, streetlights, headlights, and bright windows into milky glare.
//!
//! We redirect `0x0162_dda4: call 0x0162_ddb0`, temporarily scaling those two entries by
//! `light_glow` (default `0.35`, matching Potato v5.0.10), and restore the exact original
//! values in the return stub so nothing else in the engine sees modified table state.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use darner_loader::callhook::{self, Regs};

/// `0x14162dda4: call 0x14162ddb0`, where the title builds its post-processing settings.
const BUILD_CALL_SITE: usize = 0x0162_dda4;
const BUILDER: usize = 0x0162_ddb0;
/// Frame time-of-day post-processing values (`f32` per variable index).
const VALUES: usize = 0x0ab4_8d40;
/// `postfx_intensity_bloom` (2.88 when unset by time-of-day).
const BLOOM: usize = 0x288;
/// `postfx_lens_flares_intensity`: rays and colored ghosts around bright lamps.
const FLARES: usize = 0x33c;

/// Default share of the title's glow around bright lights (`0.35` = 35%).
pub const DEFAULT_GLOW: f32 = 0.35;

static GLOW: AtomicU32 = AtomicU32::new(DEFAULT_GLOW.to_bits());
static BASE: AtomicUsize = AtomicUsize::new(0);
static RETURN_STUB: AtomicUsize = AtomicUsize::new(0);

/// Sets how much of the title's bright-light glow is kept (`0.0..=1.0`; `1.0` = stock).
pub fn set_glow(part: f32) {
    let clamped = if part.is_finite() { part.clamp(0.0, 1.0) } else { DEFAULT_GLOW };
    GLOW.store(clamped.to_bits(), Ordering::Release);
}

/// Current bright-light glow factor (`0.0..=1.0`).
pub fn glow() -> f32 {
    f32::from_bits(GLOW.load(Ordering::Acquire))
}

#[derive(Clone, Copy)]
struct Saved {
    back: u64,
    bloom: f32,
    flares: f32,
}

thread_local! {
    static UNDER_WAY: RefCell<Vec<Saved>> = const { RefCell::new(Vec::new()) };
}

/// Scales `BLOOM` and `FLARES` in `values` by `part`, returning their prior values.
///
/// # Safety
/// `values` must point to an array holding indices up to `FLARES`.
unsafe fn weaken_pair(values: *mut f32, part: f32) -> (f32, f32) {
    // SAFETY: caller guarantees `values` covers `BLOOM` and `FLARES`.
    unsafe {
        let was_bloom = values.add(BLOOM).read();
        let was_flares = values.add(FLARES).read();
        values.add(BLOOM).write(was_bloom * part);
        values.add(FLARES).write(was_flares * part);
        (was_bloom, was_flares)
    }
}

/// Restores `BLOOM` and `FLARES` in `values`.
///
/// # Safety
/// `values` must point to an array holding indices up to `FLARES`.
unsafe fn restore_pair(values: *mut f32, bloom: f32, flares: f32) {
    // SAFETY: caller guarantees `values` covers `BLOOM` and `FLARES`.
    unsafe {
        values.add(BLOOM).write(bloom);
        values.add(FLARES).write(flares);
    }
}

unsafe extern "C" fn building(regs: *mut Regs) {
    let part = glow();
    if part >= 0.9999 {
        return;
    }
    let base = BASE.load(Ordering::Acquire);
    let stub = RETURN_STUB.load(Ordering::Acquire);
    if base == 0 || stub == 0 {
        return;
    }
    let values = (base + VALUES) as *mut f32;
    UNDER_WAY.with_borrow_mut(|stack| {
        // SAFETY: title image verified by `redirect_call`; `regs` is callhook's saved frame.
        unsafe {
            let (bloom, flares) = weaken_pair(values, part);
            stack.push(Saved { back: (*regs).ret, bloom, flares });
            (*regs).ret = stub as u64;
        }
    });
}

unsafe extern "C" fn built(_rax: u64, back_to: *mut u64) {
    UNDER_WAY.with_borrow_mut(|stack| {
        let Some(saved) = stack.pop() else {
            return;
        };
        let base = BASE.load(Ordering::Acquire);
        // SAFETY: restoring the exact slots modified in `building` and writing the real return address.
        unsafe {
            if base != 0 {
                restore_pair((base + VALUES) as *mut f32, saved.bloom, saved.flares);
            }
            *back_to = saved.back;
        }
    });
}

/// Installs the bright-light glow hook if the call site bytes match build 1.0.2.1.
///
/// # Safety
/// `base` is the mapped title image and no title threads are running yet.
pub unsafe fn install(base: usize) {
    let stub = match callhook::after_stub(built) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "light glow: return stub unavailable, light_glow option skipped");
            return;
        }
    };
    BASE.store(base, Ordering::Release);
    RETURN_STUB.store(stub, Ordering::Release);
    // SAFETY: caller's promise; `redirect_call` verifies the 5 call bytes before patching.
    match unsafe { callhook::redirect_call(base + BUILD_CALL_SITE, base + BUILDER, building) } {
        Ok(()) => tracing::info!("light glow: hook installed (default {:.0}%)", glow() * 100.0),
        Err(e) => tracing::warn!(error = %e, "light glow: call site mismatch, skipped"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weakens_only_bloom_and_flares_and_restores_exact_values() {
        let before: Vec<f32> = (0..0x400).map(|i| i as f32 * 0.25 + 1.0).collect();
        let mut now = before.clone();
        // SAFETY: `now` covers both `BLOOM` and `FLARES`.
        let (was_bloom, was_flares) = unsafe { weaken_pair(now.as_mut_ptr(), 0.35) };
        let changed: Vec<usize> = (0..now.len()).filter(|&i| now[i] != before[i]).collect();
        assert_eq!(changed, vec![BLOOM, FLARES]);
        assert!((now[BLOOM] - before[BLOOM] * 0.35).abs() < 1e-5);
        assert!((now[FLARES] - before[FLARES] * 0.35).abs() < 1e-5);
        // SAFETY: as above.
        unsafe { restore_pair(now.as_mut_ptr(), was_bloom, was_flares) };
        assert_eq!(now, before);
    }

    #[test]
    fn glow_setter_clamps_bounds_and_handles_non_finite() {
        let prev = glow();
        set_glow(0.35);
        assert!((glow() - 0.35).abs() < 1e-6);
        set_glow(-2.0);
        assert_eq!(glow(), 0.0);
        set_glow(3.5);
        assert_eq!(glow(), 1.0);
        set_glow(f32::NAN);
        assert!((glow() - DEFAULT_GLOW).abs() < 1e-6);
        set_glow(prev);
    }
}
