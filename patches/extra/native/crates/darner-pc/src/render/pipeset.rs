// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from potatogamersauce/potato-launcher (`engine/crates/larp-gpu/src/pipeset.rs`, 2026-12-26)
// for Fenix GTX / Darner Native.
//! Serializes NVIDIA's `SetPipelineState` and `Present`/`Present1` calls across recording threads.
//!
//! NVIDIA's D3D12 driver (`nvwgf2umx.dll`) maintains an internal list of shader variants that
//! `SetPipelineState` mutates across parallel recording threads while `Present` prunes unused
//! entries after 16 presents. Concurrent access without synchronization causes `0xC0000409` /
//! `0xC0000005` crashes inside `nvwgf2umx.dll`.
//!
//! Hooks `ID3D12GraphicsCommandList::SetPipelineState` and `IDXGISwapChain::Present`/`Present1`
//! vtables once on NVIDIA GPUs during gameplay (never during shader precompilation).
//! `FENIX_SET_IN_TURN=0` disables it; `=1` enables it on non-NVIDIA GPUs too.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12PipelineState};
use windows::core::{HRESULT, Interface};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

static TURN: Mutex<()> = Mutex::new(());

thread_local! {
    /// Whether this thread already holds the turn (re-entrant calls inside upscalers/FG).
    static MINE: Cell<bool> = const { Cell::new(false) };
}

struct Turn {
    _lock: MutexGuard<'static, ()>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        MINE.set(false);
    }
}

/// Telemetry counters: [calls, waited, wait_ns, max_wait_ns] for sets and presents.
static SETS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static PRESENTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn note(to: &[AtomicU64; 4], from: Instant) {
    let ns = from.elapsed().as_nanos() as u64;
    to[1].fetch_add(1, Ordering::Relaxed);
    to[2].fetch_add(ns, Ordering::Relaxed);
    to[3].fetch_max(ns, Ordering::Relaxed);
}

/// Short spin before blocking: setting a pipeline takes ~1 us, OS sleep/wake takes 40-60 us.
fn soon() -> Option<MutexGuard<'static, ()>> {
    for _ in 0..60 {
        for _ in 0..16 {
            std::hint::spin_loop();
        }
        if let Ok(lock) = TURN.try_lock() {
            return Some(lock);
        }
    }
    None
}

/// Acquires the global turn; `None` if this thread already holds it.
fn take() -> Option<Turn> {
    if MINE.get() {
        return None;
    }
    let lock = match TURN.try_lock() {
        Ok(lock) => lock,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {
            let from = Instant::now();
            let lock = soon().unwrap_or_else(|| TURN.lock().unwrap_or_else(PoisonError::into_inner));
            note(&SETS, from);
            lock
        }
    };
    MINE.set(true);
    Some(Turn { _lock: lock })
}

/// Whether turns are active by env override. Opt-in by default (`FENIX_SET_IN_TURN=1`) because
/// global `SetPipelineState`/`Present` mutex serialization stalls parallel recording threads by
/// ~2-3 ms/frame on GTX 16xx; enable if experiencing `nvwgf2umx.dll` `0xC0000409`/`0xC0000005`.
fn in_turn(asked: Option<&str>, _nvidia: bool) -> bool {
    match asked.map(str::trim) {
        Some("1" | "on" | "true") => true,
        _ => false,
    }
}

fn on() -> Option<bool> {
    static ON: OnceLock<bool> = OnceLock::new();
    if let Some(&on) = ON.get() {
        return Some(on);
    }
    if super::only_compiles().is_some() || crate::panels::on_wine() {
        return Some(*ON.get_or_init(|| false));
    }
    super::card::get()?;
    Some(*ON.get_or_init(|| {
        let asked = std::env::var("FENIX_SET_IN_TURN")
            .or_else(|_| std::env::var("DARNER_SET_IN_TURN"))
            .ok();
        in_turn(asked.as_deref(), super::card::is_nvidia())
    }))
}

/// Atomically replaces one vtable entry with `new`, returning the previous pointer.
fn swap_entry(slot: *const usize, new: usize) -> Option<usize> {
    let mut old_prot = 0u32;
    // SAFETY: `slot` points to a single COM vtable function pointer inside a loaded DLL.
    unsafe {
        if VirtualProtect(slot.cast(), size_of::<usize>(), PAGE_READWRITE, &mut old_prot) == 0 {
            return None;
        }
        let prev = AtomicUsize::from_ptr(slot.cast_mut()).swap(new, Ordering::AcqRel);
        let mut _ignored = 0u32;
        let _ = VirtualProtect(slot.cast(), size_of::<usize>(), old_prot, &mut _ignored);
        Some(prev)
    }
}

/// Calls `ID3D12GraphicsCommandList::SetPipelineState`, serialized on NVIDIA GPUs.
///
/// # Safety
/// `list` is open and exclusively recorded by this thread.
pub(super) unsafe fn set(list: &ID3D12GraphicsCommandList, pipeline: &ID3D12PipelineState) {
    let active = on();
    if active == Some(true) {
        catch_lists(list);
        SETS[0].fetch_add(1, Ordering::Relaxed);
    }
    let _turn = active.unwrap_or(false).then(take).flatten();
    // SAFETY: caller's contract.
    unsafe { list.SetPipelineState(pipeline) };
}

type SetPipelineFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type Present1Fn = unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> HRESULT;

static REAL_SET: AtomicUsize = AtomicUsize::new(0);
static REAL_PRESENT: AtomicUsize = AtomicUsize::new(0);
static REAL_PRESENT1: AtomicUsize = AtomicUsize::new(0);

/// Patches `ID3D12GraphicsCommandList::SetPipelineState` in D3D12's vtable once, so upscalers
/// and frame generators also participate in the turn lock.
fn catch_lists(list: &ID3D12GraphicsCommandList) {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        let entry = &list.vtable().SetPipelineState;
        REAL_SET.store(*entry as usize, Ordering::Release);
        let done = swap_entry(std::ptr::from_ref(entry).cast(), caught_set as *const () as usize);
        tracing::info!(
            caught = done.is_some(),
            "PC renderer: NVIDIA SetPipelineState serialized across threads & Present (FENIX_SET_IN_TURN)"
        );
        catch_presents();
    });
}

unsafe extern "system" fn caught_set(list: *mut c_void, pipeline: *mut c_void) {
    let _turn = take();
    // SAFETY: original vtable entry stored before patching; caller's arguments.
    unsafe { std::mem::transmute::<usize, SetPipelineFn>(REAL_SET.load(Ordering::Acquire))(list, pipeline) }
}

/// Patches DXGI's shared `Present`/`Present1` vtable entries via a tiny dummy composition swap chain.
fn catch_presents() {
    use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_QUEUE_DESC, ID3D12CommandQueue};
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_SWAP_CHAIN_DESC1,
        DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIFactory2,
    };
    static DONE: OnceLock<()> = OnceLock::new();
    let (Some(true), Some(card)) = (on(), super::card::get()) else { return };
    DONE.get_or_init(|| {
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: 8,
            Height: 8,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            ..Default::default()
        };
        // SAFETY: temporary composition swap chain solely to inspect DXGI's shared vtable.
        let made = unsafe {
            CreateDXGIFactory2::<IDXGIFactory2>(DXGI_CREATE_FACTORY_FLAGS(0)).and_then(|factory| {
                let queue: ID3D12CommandQueue = card.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
                factory.CreateSwapChainForComposition(&queue, &desc, None)
            })
        };
        match made {
            Ok(chain) => {
                let table = chain.vtable();
                REAL_PRESENT.store(table.base__.Present as usize, Ordering::Release);
                REAL_PRESENT1.store(table.Present1 as usize, Ordering::Release);
                let done = swap_entry(
                    std::ptr::from_ref(&table.base__.Present).cast(),
                    caught_present as *const () as usize,
                )
                .and(swap_entry(
                    std::ptr::from_ref(&table.Present1).cast(),
                    caught_present1 as *const () as usize,
                ));
                tracing::info!(caught = done.is_some(), "PC renderer: Present/Present1 guarded against SetPipelineState race");
            }
            Err(e) => tracing::warn!(error = %e, "PC renderer: Present vtable not hooked (FENIX_SET_IN_TURN)"),
        }
    });
}

unsafe extern "system" fn caught_present(chain: *mut c_void, interval: u32, flags: u32) -> HRESULT {
    let _turn = take();
    let from = Instant::now();
    // SAFETY: original DXGI Present pointer stored before patching.
    let done = unsafe {
        std::mem::transmute::<usize, PresentFn>(REAL_PRESENT.load(Ordering::Acquire))(chain, interval, flags)
    };
    note(&PRESENTS, from);
    done
}

unsafe extern "system" fn caught_present1(chain: *mut c_void, interval: u32, flags: u32, with: *const c_void) -> HRESULT {
    let _turn = take();
    let from = Instant::now();
    // SAFETY: original DXGI Present1 pointer stored before patching.
    let done = unsafe {
        std::mem::transmute::<usize, Present1Fn>(REAL_PRESENT1.load(Ordering::Acquire))(chain, interval, flags, with)
    };
    note(&PRESENTS, from);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_by_default_and_honors_env() {
        assert!(!in_turn(None, true));
        assert!(!in_turn(None, false));
        assert!(!in_turn(Some("0"), true));
        assert!(!in_turn(Some("off"), true));
        assert!(in_turn(Some(" 1 "), false));
        assert!(in_turn(Some("on"), true));
    }

    #[test]
    fn reentrant_thread_does_not_deadlock() {
        let turn = take();
        assert!(turn.is_some());
        assert!(take().is_none());
        drop(turn);
        assert!(take().is_some());
    }
}
