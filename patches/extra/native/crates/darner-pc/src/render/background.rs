// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from potatogamersauce/potato-launcher (`engine/crates/larp-gpu/src/background.rs`, 2026-12-24..26)
// for Fenix GTX / Darner Native.
//! Keeps NVIDIA's D3D12 background shader recompilation threads out of gameplay.
//!
//! After pipelines are created/loaded, NVIDIA's driver spawns `D3D Background Thread` workers
//! that recompile shaders in the background and swap compiled variants while live command lists
//! execute (`0xC0000409` in `nvwgf2umx.dll`, plus 100-170 ms CPU hitches on laptops/6-core CPUs).
//!
//! During gameplay (never during precompilation `only_compiles()`), this module:
//! - Hooks `D3D12Core.dll`'s IAT (`SleepConditionVariableSRW` and `AcquireSRWLockExclusive`) so
//!   `D3D Background Thread`s rest strictly between jobs (verified via `RtlCaptureStackBackTrace`).
//! - Falls back to pinning those threads to the last core(s) if the queue lock offset is unseen.
//! - Ensures Windows Application Event Log crash recording stays enabled (`!SEM_NOGPFAULTERRORBOX`).
//!
//! Env controls:
//! - `FENIX_BACKGROUND_LIMIT=0` disables all background thread control.
//! - `FENIX_BACKGROUND_REST=play` lets background compilation run until gameplay begins (default: from device creation).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};
use std::time::Duration;

/// Processors in `all` reserved for background shader threads when affinity-limited: last sixth, min 2 (1 if <=4).
fn few(all: usize) -> usize {
    let n = all.count_ones() as usize;
    let keep = if n <= 4 { 1 } else { (n / 6).max(2) };
    let (mut mask, mut left) = (0, keep.min(n));
    for bit in (0..usize::BITS).rev().map(|b| 1usize << b) {
        if left == 0 {
            break;
        }
        if all & bit != 0 {
            mask |= bit;
            left -= 1;
        }
    }
    mask
}

/// Whether background thread resting starts immediately at device creation (vs waiting until world play).
fn from_the_start(asked: Option<&str>) -> bool {
    asked.is_none_or(|v| v.trim() != "play")
}

fn disabled() -> bool {
    std::env::var("FENIX_BACKGROUND_LIMIT")
        .or_else(|_| std::env::var("DARNER_BACKGROUND_LIMIT"))
        .is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false"))
}

static FROM_START: AtomicBool = AtomicBool::new(false);

/// Called right after the D3D12 device is created, before pipelines are built.
/// Skipped during shader precompilation (`only_compiles().is_some()`) so Windows `D3DSCache` still builds fully.
pub(super) fn device_made(nvidia: bool) {
    if super::only_compiles().is_some() || disabled() || crate::panels::on_wine() {
        return;
    }
    if nvidia {
        let rest_mode = std::env::var("FENIX_BACKGROUND_REST")
            .or_else(|_| std::env::var("DARNER_BACKGROUND_REST"))
            .ok();
        if rest::hook() && from_the_start(rest_mode.as_deref()) {
            FROM_START.store(true, Ordering::Release);
            rest::set(true);
            tracing::info!("PC renderer: NVIDIA D3D background shader recompilation paused during play (FENIX_BACKGROUND_REST)");
        }
    }
}

/// Starts the lightweight monitor thread (once per gameplay session; never during precompilation).
pub(super) fn start() {
    static STARTED: Once = Once::new();
    if super::only_compiles().is_some() || disabled() || crate::panels::on_wine() {
        return;
    }
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("pc-bg-guard".into()).spawn(run);
    });
}

/// Keeps Windows Application Event Log crash records enabled (some third-party DLLs suppress them).
fn crashes_recorded() {
    use windows_sys::Win32::System::Diagnostics::Debug::{GetErrorMode, SEM_NOGPFAULTERRORBOX, SetErrorMode};
    // SAFETY: plain process error-mode query/update.
    unsafe {
        let mode = GetErrorMode();
        if mode & SEM_NOGPFAULTERRORBOX != 0 {
            SetErrorMode(mode & !SEM_NOGPFAULTERRORBOX);
            tracing::info!(mode, "PC renderer: re-enabled Windows crash event recording (cleared SEM_NOGPFAULTERRORBOX)");
        }
    }
}

/// Name of the calling thread via `GetThreadDescription` (empty if unnamed).
fn current_thread_name() -> String {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadDescription};
    let mut ptr = std::ptr::null_mut();
    // SAFETY: current thread pseudo-handle; Windows allocates `ptr` with LocalAlloc when S_OK.
    unsafe {
        if GetThreadDescription(GetCurrentThread(), &mut ptr) < 0 || ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        LocalFree(ptr.cast());
        name
    }
}

fn run() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessAffinityMask, OpenThread, SetThreadAffinityMask, SetThreadPriority,
        THREAD_PRIORITY_NORMAL, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_INFORMATION,
    };
    let (mut all, mut system) = (0usize, 0usize);
    // SAFETY: process pseudo-handle and output pointers.
    if unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut all, &mut system) } == 0 || all.count_ones() < 2 {
        return;
    }
    let few_mask = few(all);
    let rests = super::card::is_nvidia() && rest::hook();
    let mut known: HashMap<u32, (usize, usize)> = HashMap::new();
    let mut told = false;
    let mut said_affinity = false;

    for tick in 0u64.. {
        std::thread::sleep(Duration::from_secs(1));
        let in_world = super::frames::world_drawn();
        let active_rest = if rests {
            let on = in_world || FROM_START.load(Ordering::Acquire);
            rest::set(on);
            if on && !std::mem::replace(&mut told, true) {
                tracing::info!(
                    queue_known = rest::knows_queue(),
                    "PC renderer: NVIDIA D3D Background Threads held between jobs (FENIX_BACKGROUND_LIMIT)"
                );
            }
            on
        } else {
            false
        };

        if tick.is_multiple_of(5) {
            crashes_recorded();
            for t in darner_loader::Thread::others() {
                if known.contains_key(&t.id()) || !t.name().starts_with("D3D Background") {
                    continue;
                }
                // SAFETY: thread belongs to this process.
                let handle = unsafe { OpenThread(THREAD_SET_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION, 0, t.id()) };
                if !handle.is_null() {
                    if rests {
                        // SAFETY: valid thread handle just opened; let any already-started job finish quickly.
                        unsafe { SetThreadPriority(handle, THREAD_PRIORITY_NORMAL) };
                    }
                    known.insert(t.id(), (handle as usize, 0));
                }
            }
        }

        let limit = (in_world || active_rest) && !(rests && rest::knows_queue());
        let mask = if limit { few_mask } else { all };
        let mut moved = 0usize;
        for (handle, had) in known.values_mut() {
            if *had == mask || (*had == 0 && !limit) {
                continue;
            }
            // SAFETY: valid thread handle and subset of process affinity mask.
            if unsafe { SetThreadAffinityMask(*handle as *mut _, mask) } != 0 {
                *had = mask;
                moved += 1;
            }
        }
        if moved > 0 && mask != all && !std::mem::replace(&mut said_affinity, true) {
            tracing::info!(
                threads = moved,
                processors = few_mask.count_ones(),
                of = all.count_ones(),
                "PC renderer: D3D Background Threads restricted to background core(s) during play"
            );
        }
    }
}

/// Hooks `D3D12Core.dll`'s IAT so `D3D Background Thread`s stay idle strictly between jobs.
mod rest {
    use std::cell::Cell;
    use std::ffi::{CStr, c_void};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

    type AcquireFn = unsafe extern "system" fn(*mut c_void);
    type SleepFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32) -> i32;

    static REAL_SLEEP: AtomicUsize = AtomicUsize::new(0);
    static REAL_ACQUIRE: AtomicUsize = AtomicUsize::new(0);
    static REST: AtomicBool = AtomicBool::new(false);
    /// Address of D3D12Core's background job queue SRWLock (discovered dynamically when condition var lies +0x48 away).
    static QUEUE: AtomicUsize = AtomicUsize::new(0);
    const BESIDE: usize = 0x48;
    const LOOK_MS: u32 = 100;

    pub(super) fn set(on: bool) {
        REST.store(on, Ordering::Release);
    }

    pub(super) fn knows_queue() -> bool {
        QUEUE.load(Ordering::Relaxed) != 0
    }

    thread_local!(static IS_BG: Cell<Option<bool>> = const { Cell::new(None) });

    fn background() -> bool {
        IS_BG.get().unwrap_or_else(|| {
            let is = super::current_thread_name().starts_with("D3D Background");
            IS_BG.set(Some(is));
            is
        })
    }

    unsafe extern "system" fn sleep(variable: *mut c_void, lock: *mut c_void, ms: u32, flags: u32) -> i32 {
        // SAFETY: original IAT pointer stored before patching.
        let real: SleepFn = unsafe { std::mem::transmute(REAL_SLEEP.load(Ordering::Acquire)) };
        if QUEUE.load(Ordering::Relaxed) == 0
            && (variable as usize).wrapping_sub(lock as usize) == BESIDE
            && background()
        {
            QUEUE.store(lock as usize, Ordering::Release);
        }
        let between = background() && between_jobs();
        // SAFETY: caller's arguments.
        let woken = unsafe { real(variable, lock, ms, flags) };
        if !REST.load(Ordering::Acquire) || !between {
            return woken;
        }
        while REST.load(Ordering::Acquire) {
            // SAFETY: keeps SRW lock semantics intact across timed waits.
            unsafe { real(variable, lock, LOOK_MS, flags) };
        }
        1
    }

    unsafe extern "system" fn acquire(lock: *mut c_void) {
        if REST.load(Ordering::Acquire) && lock as usize == QUEUE.load(Ordering::Acquire) && background() && between_jobs() {
            while REST.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(u64::from(LOOK_MS)));
            }
        }
        // SAFETY: original IAT pointer stored before patching.
        unsafe { std::mem::transmute::<usize, AcquireFn>(REAL_ACQUIRE.load(Ordering::Acquire))(lock) }
    }

    static MODULES: OnceLock<[(usize, usize); 2]> = OnceLock::new();

    /// True only when the call stack is strictly `[our hook -> D3D12Core.dll -> kernel32.dll]`,
    /// guaranteeing no driver compilation lock is held.
    fn between_jobs() -> bool {
        use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
        let Some(&[core, start]) = MODULES.get() else { return false };
        let mut calls = [std::ptr::null_mut::<c_void>(); 16];
        // SAFETY: valid buffer of 16 pointers.
        let n = unsafe { RtlCaptureStackBackTrace(0, calls.len() as u32, calls.as_mut_ptr(), std::ptr::null_mut()) };
        let addrs: [usize; 16] = std::array::from_fn(|i| calls[i] as usize);
        alone(&addrs[..usize::from(n)], core, start)
    }

    pub(super) fn alone(calls: &[usize], core: (usize, usize), start: (usize, usize)) -> bool {
        let within = |(first, last): (usize, usize), at: usize| at >= first && at < last;
        let mut iter = calls.iter().skip_while(|&&c| !within(core, c)).skip_while(|&&c| within(core, c));
        iter.next().is_some_and(|&c| within(start, c))
    }

    unsafe fn extent(base: usize) -> (usize, usize) {
        // SAFETY: `base` is a loaded 64-bit PE module.
        unsafe {
            let headers = base + ((base + 0x3C) as *const u32).read_unaligned() as usize;
            (base, base + ((headers + 24 + 56) as *const u32).read_unaligned() as usize)
        }
    }

    pub(super) fn hook() -> bool {
        static DONE: OnceLock<bool> = OnceLock::new();
        *DONE.get_or_init(|| {
            let name: Vec<u16> = "D3D12Core.dll\0".encode_utf16().collect();
            // SAFETY: null-terminated module names; no reference acquired.
            let base = unsafe { GetModuleHandleW(name.as_ptr()) } as usize;
            let start = unsafe { GetModuleHandleW(windows_sys::w!("kernel32.dll")) } as usize;
            if base == 0 || start == 0 {
                return false;
            }
            // SAFETY: loaded 64-bit modules and matching Win32 function signatures.
            unsafe {
                let _ = MODULES.set([extent(base), extent(start)]);
                put(base, c"SleepConditionVariableSRW", &REAL_SLEEP, sleep as *const () as usize)
                    && put(base, c"AcquireSRWLockExclusive", &REAL_ACQUIRE, acquire as *const () as usize)
            }
        })
    }

    unsafe fn put(base: usize, wanted: &CStr, real: &AtomicUsize, new: usize) -> bool {
        // SAFETY: loaded PE module.
        let Some(place) = (unsafe { import(base, wanted) }) else { return false };
        let mut old = 0u32;
        // SAFETY: single IAT slot protected temporarily as RW.
        unsafe {
            if VirtualProtect(place.cast(), size_of::<usize>(), PAGE_READWRITE, &mut old) == 0 {
                return false;
            }
            let entry = AtomicUsize::from_ptr(place);
            real.store(entry.load(Ordering::Acquire), Ordering::Release);
            entry.store(new, Ordering::Release);
            let mut _ignored = 0u32;
            VirtualProtect(place.cast(), size_of::<usize>(), old, &mut _ignored);
        }
        true
    }

    pub(super) unsafe fn import(base: usize, wanted: &CStr) -> Option<*mut usize> {
        if base == 0 {
            return None;
        }
        // SAFETY: valid 64-bit PE headers inside loaded module.
        unsafe {
            let u32_at = |at: usize| ((base + at) as *const u32).read_unaligned() as usize;
            let optional = u32_at(0x3C) + 24;
            let mut library = u32_at(optional + 112 + 8);
            if library == 0 {
                return None;
            }
            while u32_at(library + 12) != 0 {
                let (names, places) = (u32_at(library), u32_at(library + 16));
                for i in (0..).map(|i| i * size_of::<usize>()) {
                    let entry = ((base + names + i) as *const usize).read_unaligned();
                    if names == 0 || entry == 0 {
                        break;
                    }
                    if entry >> 63 == 0 && CStr::from_ptr((base + entry + 2) as *const _) == wanted {
                        return Some((base + places + i) as *mut usize);
                    }
                }
                library += 20;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_from_start_unless_play_requested() {
        assert!(from_the_start(None));
        assert!(from_the_start(Some("start")));
        assert!(!from_the_start(Some("play")));
    }

    #[test]
    fn affinity_mask_picks_last_core() {
        assert_eq!(few(0xFFF), 0xC00);
        assert_eq!(few(0xFF), 0xC0);
        assert_eq!(few(0xF), 0x8);
        assert_eq!(few(0xFF_FFFF), 0xF0_0000);
    }

    #[test]
    fn held_only_between_jobs() {
        let (core, start) = ((0x1000, 0x2000), (0x8000, 0x9000));
        assert!(rest::alone(&[0x50, 0x1100, 0x1200, 0x8100, 0x9900], core, start));
        // Driver (0x5000) active on stack -> never pause.
        assert!(!rest::alone(&[0x50, 0x1100, 0x5100, 0x1200, 0x8100], core, start));
        assert!(!rest::alone(&[0x50, 0x1100], core, start));
    }

    #[test]
    fn iat_import_lookup_works() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        // SAFETY: current executable module.
        unsafe {
            let own = GetModuleHandleW(std::ptr::null()) as usize;
            let place = rest::import(own, c"GetModuleHandleW").expect("GetModuleHandleW imported");
            assert_eq!(*place, GetModuleHandleW as *const () as usize);
            assert!(rest::import(own, c"NoSuchFunctionAnywhere").is_none());
        }
    }
}
