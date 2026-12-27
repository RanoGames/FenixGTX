//! Intel XeSS Frame Generation (XeSS-FG 1.3+, `libxess_fg.dll`) + Intel Xe Low Latency (XeLL 1.3+, `libxell.dll`).
//!
//! Dynamically loads `libxell.dll` and `libxess_fg.dll` from the same `xess\` search paths as [`super::xess`]:
//! `FENIX_XESS_PATH` / `DARNER_XESS_PATH`, `<exe_dir>\xess\`, `<exe_dir>\..\xess\`, or `<DARNER_HOME>\xess\`.
//!
//! Zero-artifact architecture (verified against Intel XeSS SDK 3.0.2 `xefg_swapchain*.h`, `xell*.h`, and guides):
//! - Wraps the DXGI swap chain via `xefgSwapChainD3D12InitFromSwapChainDesc` + `xefgSwapChainD3D12GetSwapChainPtr`,
//!   usable live at runtime without restarting the game.
//! - Couples `libxell.dll` (`xellD3D12CreateContext` + `xellSetSleepMode` + `xefgSwapChainSetLatencyReduction`),
//!   automatically disabling NVIDIA Reflex while XeSS-FG is active (per Intel spec) and forwarding all 6 latency
//!   markers + `xellSleep` with the exact same `u32` frame ID passed to `xefgSwapChainSetPresentId`.
//! - Tags `DEPTH`, `MOTION_VECTOR`, and HUD-less `HUDLESS_COLOR` (`plain`) with `XEFG_SWAPCHAIN_RV_ONLY_NOW` and
//!   `D3D12_RESOURCE_STATE_COPY_SOURCE` on the active present command list right before submission, so XeSS-FG copies
//!   all inputs synchronously on the GPU queue with zero frame-N+1 overwrite races and clean `COMMON` barrier handoff.
//! - Uses `XEFG_SWAPCHAIN_UI_MODE_AUTO` with UI composition enabled by default (`FENIX_XESS_FG_UI=interp|auto|hudless`),
//!   preserving razor-sharp HUD, minimap, subtitles, and F1/FPS overlays without optical-flow warping.
//! - Strictly shuts down in SDK order (`targets.clear() -> drop(proxy_swapchain) -> xefgSwapChainDestroy -> xellDestroyContext`).
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{GUID, Interface};

use super::canvas::Canvas;
use super::generate::{self, Generator, Inputs, View, single};

const XEFG_RESULT_SUCCESS: i32 = 0;
const XELL_RESULT_SUCCESS: i32 = 0;

// `xefg_swapchain_resource_validity_t`
const XEFG_RV_ONLY_NOW: u32 = 1;

// `xefg_swapchain_init_flags_t`
const XEFG_INIT_FLAG_INVERTED_DEPTH: u32 = 1 << 0;
const XEFG_INIT_FLAG_JITTERED_MV: u32 = 1 << 4;

// `xefg_swapchain_resource_type_t`
const XEFG_RES_HUDLESS_COLOR: u32 = 0;
const XEFG_RES_DEPTH: u32 = 1;
const XEFG_RES_MOTION_VECTOR: u32 = 2;
const XEFG_RES_BACKBUFFER: u32 = 4;

// `xefg_swapchain_ui_mode_t`
const XEFG_UI_MODE_AUTO: u32 = 0;
const XEFG_UI_MODE_NONE: u32 = 1;
const XEFG_UI_MODE_BACKBUFFER_HUDLESS: u32 = 4;

// `xefg_swapchain_ui_composition_state_t`
const XEFG_UI_COMP_DISABLED: u32 = 0;
const XEFG_UI_COMP_ENABLED: u32 = 1;

/// Consecutive failed presents before XeSS-FG retires gracefully until restart.
const ENOUGH: u32 = 60;

type FgHandle = *mut c_void;
type XellHandle = *mut c_void;
type FgLogCallback = unsafe extern "C" fn(*const c_char, i32, *mut c_void);
type XellLogCallback = unsafe extern "C" fn(*const c_char, i32);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Version {
    major: u16,
    minor: u16,
    patch: u16,
    reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Coord2D {
    x: u32,
    y: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameConstants {
    view_matrix: [f32; 16],
    projection_matrix: [f32; 16],
    jitter_offset_x: f32,
    jitter_offset_y: f32,
    motion_vector_scale_x: f32,
    motion_vector_scale_y: f32,
    reset_history: u32,
    frame_render_time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Properties {
    required_descriptor_count: u32,
    temp_buffer_heap_size: u64,
    temp_texture_heap_size: u64,
    constant_buffer_size: u64,
    max_supported_interpolations: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PresentStatus {
    frames_presented: u32,
    frame_gen_result: i32,
    is_frame_gen_enabled: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct InitParams {
    application_swap_chain: *mut c_void,
    init_flags: u32,
    max_interpolated_frames: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
    ui_mode: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ResourceData {
    kind: u32,
    validity: u32,
    resource_base: Coord2D,
    resource_size: Coord2D,
    resource: *mut c_void,
    incoming_state: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XellSleepParams {
    minimum_interval_us: u32,
    /// Bit 0 = `bLowLatencyMode`, bit 1 = `bLowLatencyBoost`.
    flags: u32,
}

const _: () = {
    assert!(size_of::<Version>() == 8);
    assert!(size_of::<Coord2D>() == 8);
    assert!(size_of::<FrameConstants>() == 152);
    assert!(std::mem::offset_of!(FrameConstants, jitter_offset_x) == 128);
    assert!(std::mem::offset_of!(FrameConstants, reset_history) == 144);
    assert!(size_of::<Properties>() == 40);
    assert!(std::mem::offset_of!(Properties, temp_buffer_heap_size) == 8);
    assert!(std::mem::offset_of!(Properties, max_supported_interpolations) == 32);
    assert!(size_of::<PresentStatus>() == 12);
    assert!(size_of::<InitParams>() == 72);
    assert!(std::mem::offset_of!(InitParams, temp_buffer_heap) == 24);
    assert!(std::mem::offset_of!(InitParams, ui_mode) == 64);
    assert!(size_of::<ResourceData>() == 40);
    assert!(std::mem::offset_of!(ResourceData, resource) == 24);
    assert!(std::mem::offset_of!(ResourceData, incoming_state) == 32);
    assert!(size_of::<XellSleepParams>() == 8);
};

struct Api {
    // XeLL (`libxell.dll`)
    xell_get_version: unsafe extern "C" fn(*mut Version) -> i32,
    xell_create_context: unsafe extern "C" fn(*mut c_void, *mut XellHandle) -> i32,
    xell_destroy_context: unsafe extern "C" fn(XellHandle) -> i32,
    xell_set_sleep_mode: unsafe extern "C" fn(XellHandle, *const XellSleepParams) -> i32,
    xell_sleep: unsafe extern "C" fn(XellHandle, u32) -> i32,
    xell_add_marker: unsafe extern "C" fn(XellHandle, u32, u32) -> i32,
    xell_set_logging: Option<unsafe extern "C" fn(XellHandle, i32, Option<XellLogCallback>) -> i32>,

    // XeSS-FG (`libxess_fg.dll`)
    fg_get_version: unsafe extern "C" fn(*mut Version) -> i32,
    fg_create_context: unsafe extern "C" fn(*mut c_void, *mut FgHandle) -> i32,
    fg_destroy: unsafe extern "C" fn(FgHandle) -> i32,
    fg_get_properties: unsafe extern "C" fn(FgHandle, *mut Properties) -> i32,
    fg_set_latency_reduction: unsafe extern "C" fn(FgHandle, *mut c_void) -> i32,
    fg_init_from_desc: unsafe extern "C" fn(
        FgHandle,
        *mut c_void,
        *const DXGI_SWAP_CHAIN_DESC1,
        *const DXGI_SWAP_CHAIN_FULLSCREEN_DESC,
        *mut c_void,
        *mut c_void,
        *const InitParams,
    ) -> i32,
    fg_get_swap_chain_ptr: unsafe extern "C" fn(FgHandle, *const GUID, *mut *mut c_void) -> i32,
    fg_set_enabled: unsafe extern "C" fn(FgHandle, u32) -> i32,
    fg_set_num_interpolated: Option<unsafe extern "C" fn(FgHandle, u32) -> i32>,
    fg_set_ui_comp_state: Option<unsafe extern "C" fn(FgHandle, u32) -> i32>,
    fg_tag_constants: unsafe extern "C" fn(FgHandle, u32, *const FrameConstants) -> i32,
    fg_tag_resource: unsafe extern "C" fn(FgHandle, *mut c_void, u32, *const ResourceData) -> i32,
    fg_set_present_id: unsafe extern "C" fn(FgHandle, u32) -> i32,
    fg_get_last_present_status: unsafe extern "C" fn(FgHandle, *mut PresentStatus) -> i32,
    fg_set_logging: Option<unsafe extern "C" fn(FgHandle, i32, Option<FgLogCallback>, *mut c_void) -> i32>,
    fg_set_scene_change: Option<unsafe extern "C" fn(FgHandle, f32) -> i32>,
}

// SAFETY: function pointers inside DLLs loaded for process lifetime.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

static API: OnceLock<Api> = OnceLock::new();
static LIVE: AtomicBool = AtomicBool::new(false);
static ON: AtomicBool = AtomicBool::new(false);
static GENERATED: AtomicU32 = AtomicU32::new(0);
static RETIRED: AtomicBool = AtomicBool::new(false);

fn held<T>(lock: &'static Mutex<T>) -> MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn fg_result_name(code: i32) -> &'static str {
    match code {
        0 => "SUCCESS",
        2 => "WARNING_OLD_DRIVER",
        3 => "WARNING_TOO_FEW_FRAMES",
        4 => "WARNING_FRAMES_ID_MISMATCH",
        5 => "WARNING_MISSING_PRESENT_STATUS",
        6 => "WARNING_RESOURCE_SIZES_MISMATCH",
        -1 => "ERROR_UNSUPPORTED_DEVICE",
        -2 => "ERROR_UNSUPPORTED_DRIVER",
        -3 => "ERROR_UNINITIALIZED",
        -4 => "ERROR_INVALID_ARGUMENT",
        -5 => "ERROR_DEVICE_OUT_OF_MEMORY",
        -6 => "ERROR_DEVICE",
        -7 => "ERROR_NOT_IMPLEMENTED",
        -8 => "ERROR_INVALID_CONTEXT",
        -9 => "ERROR_OPERATION_IN_PROGRESS",
        -10 => "ERROR_UNSUPPORTED",
        -11 => "ERROR_CANT_LOAD_LIBRARY",
        -12 => "ERROR_MISMATCH_INPUT_RESOURCES",
        -13 => "ERROR_INCORRECT_OUTPUT_RESOURCES",
        -14 => "ERROR_INCORRECT_INPUT_RESOURCES",
        -15 => "ERROR_LATENCY_REDUCTION_UNSUPPORTED",
        -16 => "ERROR_LATENCY_REDUCTION_FUNCTION_MISSING",
        -17 => "ERROR_HRESULT_FAILURE",
        -18 => "ERROR_DXGI_INVALID_CALL",
        -19 => "ERROR_POINTER_STILL_IN_USE",
        -20 => "ERROR_INVALID_DESCRIPTOR_HEAP",
        -21 => "ERROR_WRONG_CALL_ORDER",
        _ => "ERROR_UNKNOWN",
    }
}

fn xell_result_name(code: i32) -> &'static str {
    match code {
        0 => "SUCCESS",
        -1 => "ERROR_UNSUPPORTED_DEVICE",
        -2 => "ERROR_UNSUPPORTED_DRIVER",
        -3 => "ERROR_UNINITIALIZED",
        -4 => "ERROR_INVALID_ARGUMENT",
        -6 => "ERROR_DEVICE",
        -7 => "ERROR_NOT_IMPLEMENTED",
        -8 => "ERROR_INVALID_CONTEXT",
        -10 => "ERROR_UNSUPPORTED",
        _ => "ERROR_UNKNOWN",
    }
}

unsafe extern "C" fn fg_log(msg: *const c_char, level: i32, _user: *mut c_void) {
    if msg.is_null() {
        return;
    }
    static SAID: AtomicU64 = AtomicU64::new(0);
    // SAFETY: NUL-terminated UTF-8 string valid for the callback duration.
    let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if level >= 3 {
        let n = SAID.fetch_add(1, Relaxed);
        if n < 80 || n.is_multiple_of(500) {
            tracing::error!("XeSS-FG: {trimmed}");
        }
    } else if level >= 2 {
        let n = SAID.fetch_add(1, Relaxed);
        if n < 80 || n.is_multiple_of(500) {
            tracing::warn!("XeSS-FG: {trimmed}");
        }
    } else {
        tracing::debug!("XeSS-FG: {trimmed}");
    }
}

unsafe extern "C" fn xell_log(msg: *const c_char, level: i32) {
    if msg.is_null() {
        return;
    }
    static SAID: AtomicU64 = AtomicU64::new(0);
    // SAFETY: NUL-terminated UTF-8 string valid for the callback duration.
    let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if level >= 3 {
        let n = SAID.fetch_add(1, Relaxed);
        if n < 40 || n.is_multiple_of(500) {
            tracing::error!("XeLL: {trimmed}");
        }
    } else if level >= 2 {
        let n = SAID.fetch_add(1, Relaxed);
        if n < 40 || n.is_multiple_of(500) {
            tracing::warn!("XeLL: {trimmed}");
        }
    } else {
        tracing::debug!("XeLL: {trimmed}");
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for key in ["FENIX_XESS_PATH", "DARNER_XESS_PATH"] {
        if let Some(p) = env_path(key) {
            let dir = if p.is_file() { p.parent().map_or_else(|| p.clone(), Path::to_path_buf) } else { p };
            out.push(dir);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        out.push(dir.join("xess"));
        if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("native"))
            && let Some(above) = dir.parent()
        {
            out.push(above.join("xess"));
        }
    }
    if let Some(home) = env_path("DARNER_HOME") {
        out.push(home.join("xess"));
    }
    out
}

fn wide(path: &Path) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain([0]).collect()
}

fn ui_setting() -> (u32, u32) {
    static MODE: OnceLock<(u32, u32)> = OnceLock::new();
    *MODE.get_or_init(|| {
        let val = std::env::var("FENIX_XESS_FG_UI").unwrap_or_default().trim().to_ascii_lowercase();
        match val.as_str() {
            "interp" | "off" | "none" => (XEFG_UI_MODE_NONE, XEFG_UI_COMP_DISABLED),
            "hudless" | "extract" => (XEFG_UI_MODE_BACKBUFFER_HUDLESS, XEFG_UI_COMP_ENABLED),
            // Default: AUTO with UI composition enabled — cleanly interpolates HUD-less color and
            // composites sharp HUD/minimap/overlays when `plain` is tagged, and safely falls back to
            // pure backbuffer interpolation on HUD-free frames without resource-mismatch errors.
            _ => (XEFG_UI_MODE_AUTO, XEFG_UI_COMP_ENABLED),
        }
    })
}

fn load_and_probe(device: &ID3D12Device) -> Result<(u32, String), String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let dirs = candidate_dirs();
    let Some(dir) = dirs.iter().find(|d| d.join("libxess_fg.dll").is_file() && d.join("libxell.dll").is_file()).cloned() else {
        let looked: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        return Err(format!("libxess_fg.dll / libxell.dll not found (looked in: {})", looked.join(", ")));
    };
    let xell_path = std::path::absolute(dir.join("libxell.dll")).unwrap_or_else(|_| dir.join("libxell.dll"));
    let fg_path = std::path::absolute(dir.join("libxess_fg.dll")).unwrap_or_else(|_| dir.join("libxess_fg.dll"));

    // Load libxell.dll first (libxess_fg.dll depends on XeLL).
    // SAFETY: NUL-terminated absolute paths; libraries stay loaded for process lifetime.
    let xell_mod = unsafe { LoadLibraryExW(wide(&xell_path).as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if xell_mod.is_null() {
        return Err(format!("{} cannot be loaded: {}", xell_path.display(), std::io::Error::last_os_error()));
    }
    let fg_mod = unsafe { LoadLibraryExW(wide(&fg_path).as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if fg_mod.is_null() {
        return Err(format!("{} cannot be loaded: {}", fg_path.display(), std::io::Error::last_os_error()));
    }

    let get_from = |module: *mut c_void, dll: &str, name: &CStr| -> Result<usize, String> {
        // SAFETY: loaded module stays resident for process lifetime.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as usize)
            .ok_or_else(|| format!("{dll} missing {}", name.to_string_lossy()))
    };

    // SAFETY: Intel XeSS SDK 3.0.2 C ABI signatures (`xell.h`, `xell_d3d12.h`, `xefg_swapchain.h`, `xefg_swapchain_d3d12.h`).
    let api = unsafe {
        Api {
            xell_get_version: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellGetVersion")?),
            xell_create_context: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellD3D12CreateContext")?),
            xell_destroy_context: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellDestroyContext")?),
            xell_set_sleep_mode: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellSetSleepMode")?),
            xell_sleep: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellSleep")?),
            xell_add_marker: std::mem::transmute(get_from(xell_mod, "libxell.dll", c"xellAddMarkerData")?),
            xell_set_logging: get_from(xell_mod, "libxell.dll", c"xellSetLoggingCallback").ok().map(|p| std::mem::transmute(p)),

            fg_get_version: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainGetVersion")?),
            fg_create_context: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainD3D12CreateContext")?),
            fg_destroy: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainDestroy")?),
            fg_get_properties: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainGetProperties")?),
            fg_set_latency_reduction: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetLatencyReduction")?),
            fg_init_from_desc: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainD3D12InitFromSwapChainDesc")?),
            fg_get_swap_chain_ptr: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainD3D12GetSwapChainPtr")?),
            fg_set_enabled: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetEnabled")?),
            fg_set_num_interpolated: get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetNumInterpolatedFrames")
                .ok()
                .map(|p| std::mem::transmute(p)),
            fg_set_ui_comp_state: get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetUiCompositionState")
                .ok()
                .map(|p| std::mem::transmute(p)),
            fg_tag_constants: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainTagFrameConstants")?),
            fg_tag_resource: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainD3D12TagFrameResource")?),
            fg_set_present_id: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetPresentId")?),
            fg_get_last_present_status: std::mem::transmute(get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainGetLastPresentStatus")?),
            fg_set_logging: get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetLoggingCallback")
                .ok()
                .map(|p| std::mem::transmute(p)),
            fg_set_scene_change: get_from(fg_mod, "libxess_fg.dll", c"xefgSwapChainSetSceneChangeThreshold")
                .ok()
                .map(|p| std::mem::transmute(p)),
        }
    };

    let (mut fg_ver, mut xell_ver) = (Version::default(), Version::default());
    // SAFETY: valid out pointers.
    unsafe {
        let _ = (api.fg_get_version)(&mut fg_ver);
        let _ = (api.xell_get_version)(&mut xell_ver);
    }

    // Probe device compatibility for XeLL + XeSS-FG and query max supported interpolations.
    let mut probe_xell: XellHandle = std::ptr::null_mut();
    // SAFETY: live device and valid out pointer.
    let xr = unsafe { (api.xell_create_context)(device.as_raw(), &mut probe_xell) };
    if xr < XELL_RESULT_SUCCESS || probe_xell.is_null() {
        return Err(format!("XeLL {}.{}.{} refused this GPU/driver ({} = {xr})", xell_ver.major, xell_ver.minor, xell_ver.patch, xell_result_name(xr)));
    }
    let mut probe_fg: FgHandle = std::ptr::null_mut();
    // SAFETY: live device and valid out pointer.
    let fr = unsafe { (api.fg_create_context)(device.as_raw(), &mut probe_fg) };
    if fr < XEFG_RESULT_SUCCESS || probe_fg.is_null() {
        // SAFETY: destroy XeLL probe on failure.
        unsafe { (api.xell_destroy_context)(probe_xell) };
        return Err(format!("XeSS-FG {}.{}.{} refused this GPU/driver ({} = {fr})", fg_ver.major, fg_ver.minor, fg_ver.patch, fg_result_name(fr)));
    }
    let mut props = Properties::default();
    // SAFETY: valid pre-init properties query.
    let pr = unsafe { (api.fg_get_properties)(probe_fg, &mut props) };
    // Strict SDK teardown order: XeSS-FG first, then XeLL.
    // SAFETY: fresh uninitialized contexts with no GPU work.
    unsafe {
        (api.fg_destroy)(probe_fg);
        (api.xell_destroy_context)(probe_xell);
    }
    let max_interp = if pr >= XEFG_RESULT_SUCCESS && props.max_supported_interpolations > 0 {
        props.max_supported_interpolations.clamp(1, generate::MOST)
    } else {
        1
    };
    let _ = API.set(api);
    let summary = format!(
        "{} (XeSS-FG {}.{}.{} + XeLL {}.{}.{}, up to {}x)",
        fg_path.display(),
        fg_ver.major,
        fg_ver.minor,
        fg_ver.patch,
        xell_ver.major,
        xell_ver.minor,
        xell_ver.patch,
        max_interp + 1
    );
    Ok((max_interp, summary))
}

/// Probes `libxess_fg.dll` + `libxell.dll` and reports XeSS-FG capability to [`super::generate`].
pub(super) fn install(device: &ID3D12Device) {
    match load_and_probe(device) {
        Ok((max_interp, summary)) => {
            tracing::info!("XeSS-FG: ready ({summary})");
            generate::offered(Generator::Xess, Ok(max_interp));
        }
        Err(why) => {
            tracing::info!("XeSS-FG: not to be had: {why}");
            generate::offered(Generator::Xess, Err(why));
        }
    }
}

// ---- Active proxy swapchain session -------------------------------------------------------------------------------------------------------

struct Session {
    fg: FgHandle,
    xell: XellHandle,
    init_flags: u32,
    max_interp: u32,
    current_interp: u32,
    enabled: bool,
    ui_comp_state: u32,
    last_frame_at: Option<Instant>,
    earlier_sizes: Option<([u32; 2], [u32; 2], [u32; 2])>,
    earlier_view: Option<View>,
    logged_first: bool,
    presents: u64,
    tagged: u64,
    shown_since_line: u64,
    troubles: u32,
    last_result: i32,
    last_err: String,
    /// Pending frame ID tagged for the next Present.
    tagged_id: Option<u32>,
}

// SAFETY: XeSS-FG and XeLL contexts are synchronized through the `SESSION` mutex (or read-only XeLL handle under lock).
unsafe impl Send for Session {}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Dedicated lightweight lock for `xellSleep` / `xellAddMarkerData` so tick/submit threads never block on present tagging.
/// Cleared BEFORE `xellDestroyContext` in `destroy_session`.
static XELL_LIVE: Mutex<Option<usize>> = Mutex::new(None);

pub(super) fn live() -> bool {
    LIVE.load(Acquire)
}

pub(super) fn on() -> bool {
    LIVE.load(Acquire) && ON.load(Acquire)
}

pub(super) fn generated() -> u32 {
    if on() { GENERATED.load(Relaxed) } else { 0 }
}

pub(super) fn is_over() -> bool {
    RETIRED.load(Acquire)
}

/// Whether the window should currently hold a XeSS-FG proxy swap chain.
pub(super) fn wanted_chain() -> bool {
    if RETIRED.load(Acquire) || API.get().is_none() || super::streamline::live() {
        return false;
    }
    let (asked, who, wanted) = generate::stands();
    who == Generator::Xess && asked > 0 && (wanted.is_ok() || matches!(wanted, Err(ref why) if why == generate::OWN_REASON))
}

/// How many generated frames XeSS-FG should produce right now (0 on menus, cutscenes, or when off).
pub(super) fn wants() -> u32 {
    if !live() {
        return 0;
    }
    let (_, who, wanted) = generate::stands();
    if who == Generator::Xess { wanted.unwrap_or(0) } else { 0 }
}

pub(super) fn status() -> Option<String> {
    live().then(|| {
        let g = GENERATED.load(Relaxed);
        if on() && g > 0 {
            format!("Frame generation: {}x by XeSS (XeLL active)", g + 1)
        } else {
            "Frame generation (XeSS) waits for a frame of the world".into()
        }
    })
}

/// Calls `xellSleep` on the active XeLL context (invoked from [`super::reflex`] at game tick start).
pub(super) fn xell_sleep(frame: u64) -> i32 {
    let Some(api) = API.get() else { return 0 };
    let handle = *held(&XELL_LIVE);
    let Some(ptr) = handle else { return 0 };
    // SAFETY: live XeLL context protected by `XELL_LIVE` lock during teardown.
    unsafe { (api.xell_sleep)(ptr as XellHandle, frame as u32) }
}

/// Emits a XeLL latency marker (`0..=5`, matching `reflex::Kind` values 1-to-1).
pub(super) fn xell_mark(frame: u64, kind: u32) -> i32 {
    let Some(api) = API.get() else { return 0 };
    let handle = *held(&XELL_LIVE);
    let Some(ptr) = handle else { return 0 };
    // SAFETY: live XeLL context protected by `XELL_LIVE` lock during teardown.
    unsafe { (api.xell_add_marker)(ptr as XellHandle, frame as u32, kind) }
}

fn retire(why: impl Into<String>) {
    let why = why.into();
    if !RETIRED.swap(true, AcqRel) {
        tracing::warn!("XeSS-FG: retired until restart: {why}");
        generate::give_up(Generator::Xess, why);
    }
}

/// Creates a XeSS-FG proxy `IDXGISwapChain3` coupled with XeLL low latency.
pub(super) fn create_swapchain(
    device: &ID3D12Device,
    factory: &IDXGIFactory5,
    queue: &ID3D12CommandQueue,
    window: usize,
    size: [u32; 2],
    format: DXGI_FORMAT,
    buffers: u32,
    tears: bool,
) -> Result<IDXGISwapChain3, String> {
    let api = API.get().ok_or("XeSS-FG is not loaded")?;
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
        return Err("XeSS-FG does not support FP16 scRGB HDR (use SDR or HDR10 R10G10B10A2)".into());
    }
    if held(&SESSION).is_some() {
        return Err("a XeSS-FG session is already active".into());
    }

    // 1. Create and enable XeLL context first (required by Intel XeSS-FG on all GPUs).
    let mut xell: XellHandle = std::ptr::null_mut();
    // SAFETY: live ID3D12Device.
    let xr = unsafe { (api.xell_create_context)(device.as_raw(), &mut xell) };
    if xr < XELL_RESULT_SUCCESS || xell.is_null() {
        return Err(format!("xellD3D12CreateContext failed ({} = {xr})", xell_result_name(xr)));
    }
    if let Some(set_log) = api.xell_set_logging {
        // SAFETY: live context and static callback.
        unsafe { set_log(xell, 2, Some(xell_log)) };
    }
    let sleep_params = XellSleepParams { minimum_interval_us: 0, flags: 1 };
    // SAFETY: valid params before GPU work.
    let sr = unsafe { (api.xell_set_sleep_mode)(xell, &sleep_params) };
    if sr < XELL_RESULT_SUCCESS {
        tracing::warn!("XeLL: xellSetSleepMode returned {} ({sr})", xell_result_name(sr));
    }

    // 2. Create XeSS-FG context and attach XeLL.
    let mut fg: FgHandle = std::ptr::null_mut();
    // SAFETY: live ID3D12Device.
    let fr = unsafe { (api.fg_create_context)(device.as_raw(), &mut fg) };
    if fr < XEFG_RESULT_SUCCESS || fg.is_null() {
        // SAFETY: tear down XeLL on failure.
        unsafe { (api.xell_destroy_context)(xell) };
        return Err(format!("xefgSwapChainD3D12CreateContext failed ({} = {fr})", fg_result_name(fr)));
    }
    if let Some(set_log) = api.fg_set_logging {
        // SAFETY: live context and static callback.
        unsafe { set_log(fg, 2, Some(fg_log), std::ptr::null_mut()) };
    }
    // SAFETY: live XeSS-FG + XeLL contexts.
    let lr = unsafe { (api.fg_set_latency_reduction)(fg, xell) };
    if lr < XEFG_RESULT_SUCCESS {
        unsafe {
            (api.fg_destroy)(fg);
            (api.xell_destroy_context)(xell);
        }
        return Err(format!("xefgSwapChainSetLatencyReduction failed ({} = {lr})", fg_result_name(lr)));
    }

    let mut props = Properties::default();
    // SAFETY: pre-init query.
    let pr = unsafe { (api.fg_get_properties)(fg, &mut props) };
    let max_interp = if pr >= XEFG_RESULT_SUCCESS && props.max_supported_interpolations > 0 {
        props.max_supported_interpolations.clamp(1, generate::MOST)
    } else {
        1
    };

    // GTA VI uses inverted depth and unjittered low-res pixel-space motion vectors (`engine_flags = 0x29`).
    let init_flags = XEFG_INIT_FLAG_INVERTED_DEPTH;
    let (ui_mode, ui_comp_state) = ui_setting();
    let init_params = InitParams {
        application_swap_chain: std::ptr::null_mut(),
        init_flags,
        max_interpolated_frames: max_interp,
        creation_node_mask: 0,
        visible_node_mask: 0,
        temp_buffer_heap: std::ptr::null_mut(),
        buffer_heap_offset: 0,
        temp_texture_heap: std::ptr::null_mut(),
        texture_heap_offset: 0,
        pipeline_library: std::ptr::null_mut(),
        ui_mode,
    };

    let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: size[0],
        Height: size[1],
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: buffers,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        Flags: if tears { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32 } else { 0 },
        ..Default::default()
    };
    let factory2: IDXGIFactory2 = factory.cast().map_err(|e| format!("IDXGIFactory2: {e}"))?;

    // SAFETY: live HWND, queue, factory2, and valid desc/init_params.
    let ir = unsafe {
        (api.fg_init_from_desc)(
            fg,
            HWND(window as *mut _).0,
            &swap_desc,
            std::ptr::null(),
            queue.as_raw(),
            factory2.as_raw(),
            &init_params,
        )
    };
    if ir < XEFG_RESULT_SUCCESS {
        unsafe {
            (api.fg_destroy)(fg);
            (api.xell_destroy_context)(xell);
        }
        return Err(format!("xefgSwapChainD3D12InitFromSwapChainDesc failed ({} = {ir})", fg_result_name(ir)));
    }

    let mut raw_swap: *mut c_void = std::ptr::null_mut();
    // SAFETY: initialized XeSS-FG context; returns AddRef'd IDXGISwapChain3 pointer.
    let gr = unsafe { (api.fg_get_swap_chain_ptr)(fg, &IDXGISwapChain3::IID, &mut raw_swap) };
    if gr < XEFG_RESULT_SUCCESS || raw_swap.is_null() {
        unsafe {
            (api.fg_destroy)(fg);
            (api.xell_destroy_context)(xell);
        }
        return Err(format!("xefgSwapChainD3D12GetSwapChainPtr failed ({} = {gr})", fg_result_name(gr)));
    }
    // SAFETY: COM pointer owned by us from `xefgSwapChainD3D12GetSwapChainPtr`.
    let swap = unsafe { IDXGISwapChain3::from_raw(raw_swap) };

    if let Some(set_ui) = api.fg_set_ui_comp_state {
        // SAFETY: initialized context.
        let ur = unsafe { set_ui(fg, ui_comp_state) };
        if ur < XEFG_RESULT_SUCCESS {
            tracing::warn!("XeSS-FG: xefgSwapChainSetUiCompositionState({ui_comp_state}) returned {} ({ur})", fg_result_name(ur));
        }
    }
    if let Some(set_sc) = api.fg_set_scene_change {
        // Default 0.7 per Intel SDK; slightly sensitive scene-cut detection prevents ghosting on cuts/teleports.
        // SAFETY: initialized context.
        let _ = unsafe { set_sc(fg, 0.7) };
    }

    let mut post_props = Properties::default();
    // SAFETY: initialized context.
    let _ = unsafe { (api.fg_get_properties)(fg, &mut post_props) };
    tracing::info!(
        "XeSS-FG: proxy swap chain initialized {}x{} format {} ({buffers} buffers, max {}x, ui_mode={ui_mode}, ui_comp={ui_comp_state}, flags={init_flags:#x}, temp_buf={} MiB, temp_tex={} MiB)",
        size[0],
        size[1],
        format.0,
        max_interp + 1,
        post_props.temp_buffer_heap_size >> 20,
        post_props.temp_texture_heap_size >> 20,
    );

    *held(&XELL_LIVE) = Some(xell as usize);
    *held(&SESSION) = Some(Session {
        fg,
        xell,
        init_flags,
        max_interp,
        current_interp: max_interp,
        enabled: false,
        ui_comp_state,
        last_frame_at: None,
        earlier_sizes: None,
        earlier_view: None,
        logged_first: false,
        presents: 0,
        tagged: 0,
        shown_since_line: 0,
        troubles: 0,
        last_result: XEFG_RESULT_SUCCESS,
        last_err: String::new(),
        tagged_id: None,
    });
    LIVE.store(true, Release);
    ON.store(false, Release);
    GENERATED.store(0, Release);
    // Reset XeLL monotonic frame sequence and switch `reflex.rs` over to `Way::Xell`
    // (turning OFF NVIDIA NVAPI Reflex while XeSS-FG runs).
    super::reflex::reset_xell_seq();
    super::reflex::anew();
    Ok(swap)
}

/// Destroys the active XeSS-FG + XeLL session.
///
/// MUST be called ONLY AFTER the GPU has settled AND all references to the proxy `IDXGISwapChain3`
/// and its back buffers have been released.
pub(super) fn destroy_session() {
    LIVE.store(false, Release);
    ON.store(false, Release);
    GENERATED.store(0, Release);
    super::reflex::reset_xell_seq();
    super::reflex::anew();

    // Wait for any in-flight `xellSleep`/`xellAddMarkerData` call to finish before freeing handles.
    let _ = held(&XELL_LIVE).take();
    let Some(session) = held(&SESSION).take() else { return };
    let Some(api) = API.get() else { return };

    // SAFETY: GPU is idle and proxy swap chain + backbuffer refs were dropped by caller.
    // Strict Intel SDK order: disable -> xefgSwapChainDestroy -> xellDestroyContext.
    unsafe {
        let _ = (api.fg_set_enabled)(session.fg, 0);
        let dr = (api.fg_destroy)(session.fg);
        if dr < XEFG_RESULT_SUCCESS {
            tracing::warn!("XeSS-FG: xefgSwapChainDestroy returned {} ({dr})", fg_result_name(dr));
        }
        let xr = (api.xell_destroy_context)(session.xell);
        if xr < XELL_RESULT_SUCCESS {
            tracing::warn!("XeLL: xellDestroyContext returned {} ({xr})", xell_result_name(xr));
        }
    }
    tracing::info!("XeSS-FG: proxy swap chain and XeLL context destroyed cleanly");
}

/// Disables interpolation right before `ResizeBuffers` so XeSS-FG resets history cleanly.
pub(super) fn disable_for_resize() {
    let Some(api) = API.get() else { return };
    let mut guard = held(&SESSION);
    let Some(s) = guard.as_mut() else { return };
    if s.enabled {
        // SAFETY: initialized XeSS-FG context.
        let _ = unsafe { (api.fg_set_enabled)(s.fg, 0) };
        s.enabled = false;
    }
    s.earlier_sizes = None;
    s.earlier_view = None;
    s.tagged_id = None;
    ON.store(false, Release);
    GENERATED.store(0, Release);
}

/// Legacy resource transition helper (`COMMON <-> COPY_SOURCE`), matching XeSS-FG's own D3D12 barrier model.
///
/// # Safety
/// `list` is open; all textures are in `from` and live until the list has executed.
unsafe fn legacy_barriers(
    list: &ID3D12GraphicsCommandList7,
    textures: &[&ID3D12Resource],
    from: D3D12_RESOURCE_STATES,
    to: D3D12_RESOURCE_STATES,
) {
    if textures.is_empty() {
        return;
    }
    let all: Vec<_> = textures
        .iter()
        .map(|t| D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: borrowed COM pointer not released by the barrier.
                    pResource: unsafe { std::mem::transmute_copy(*t) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: from,
                    StateAfter: to,
                }),
            },
        })
        .collect();
    // SAFETY: caller contract.
    unsafe { list.ResourceBarrier(&all) };
}

fn flatten_m4(m: [[f32; 4]; 4]) -> [f32; 16] {
    [
        m[0][0], m[0][1], m[0][2], m[0][3],
        m[1][0], m[1][1], m[1][2], m[1][3],
        m[2][0], m[2][1], m[2][2], m[2][3],
        m[3][0], m[3][1], m[3][2], m[3][3],
    ]
}

/// Records XeSS-FG input copies (`RV_ONLY_NOW`) into the open present command list and tags frame constants.
///
/// # Safety
/// `list` is open; `inputs.copies.{depth, vectors}` and `plain` (if `Some`) are in `D3D12_RESOURCE_STATE_COMMON`
/// and remain alive until `list` finishes executing.
pub(super) unsafe fn record_and_tag(
    list: &ID3D12GraphicsCommandList7,
    frame_id: u32,
    size: [u32; 2],
    inputs: Option<&Inputs>,
    plain: Option<&ID3D12Resource>,
    canvas: Canvas,
    wanted: u32,
) {
    let Some(api) = API.get() else { return };
    let mut guard = held(&SESSION);
    let Some(s) = guard.as_mut() else { return };

    let now = Instant::now();
    let frame_ms = s
        .last_frame_at
        .replace(now)
        .map_or(0.0, |prev| (now.saturating_duration_since(prev).as_secs_f32() * 1000.0).clamp(0.0, 250.0));

    let valid_input = inputs
        .filter(|_| wanted > 0 && frame_id != 0)
        .and_then(|i| i.view.map(|v| (i, v)))
        .filter(|(i, _)| {
            i.said.render[0] > 0
                && i.said.render[1] > 0
                && i.said.render == i.said.vectors_size
                && (i.said.inverted == (s.init_flags & XEFG_INIT_FLAG_INVERTED_DEPTH != 0))
                && (i.said.vectors_jittered == (s.init_flags & XEFG_INIT_FLAG_JITTERED_MV != 0))
        });

    let Some((inputs, view)) = valid_input else {
        if s.enabled {
            // SAFETY: initialized XeSS-FG context.
            let _ = unsafe { (api.fg_set_enabled)(s.fg, 0) };
            s.enabled = false;
            ON.store(false, Release);
            GENERATED.store(0, Release);
            tracing::debug!("XeSS-FG: paused for non-gameplay/menu/cutscene frame");
        }
        s.earlier_view = None;
        s.earlier_sizes = None;
        s.tagged_id = (frame_id != 0).then_some(frame_id);
        return;
    };

    let target_interp = wanted.clamp(1, s.max_interp);
    if target_interp != s.current_interp
        && let Some(set_num) = api.fg_set_num_interpolated
    {
        // SAFETY: initialized XeSS-FG context.
        let r = unsafe { set_num(s.fg, target_interp) };
        if r >= XEFG_RESULT_SUCCESS {
            s.current_interp = target_interp;
        }
    }

    let sizes = (inputs.said.render, inputs.said.vectors_size, size);
    let reset = inputs.said.reset || s.earlier_view.is_none() || s.earlier_sizes != Some(sizes);
    let or_one = |v: f32| if v.is_finite() && v != 0.0 { v } else { 1.0 };

    // Transition tagged textures COMMON -> COPY_SOURCE, let XeSS-FG record RV_ONLY_NOW copies into `list`,
    // then transition them cleanly back COPY_SOURCE -> COMMON.
    let mut textures: Vec<&ID3D12Resource> = vec![&inputs.copies.depth, &inputs.copies.vectors];
    if let Some(p) = plain {
        textures.push(p);
    }
    let copy_src = D3D12_RESOURCE_STATE_COPY_SOURCE;
    let common = D3D12_RESOURCE_STATE_COMMON;
    let cmd_raw: *mut c_void = list.as_raw();

    // SAFETY: caller contract — open list, textures in COMMON and kept with list flight.
    unsafe { legacy_barriers(list, &textures, common, copy_src) };

    let mut tag_err: Option<String> = None;
    let mut tag_one = |data: ResourceData, label: &str| {
        if tag_err.is_some() {
            return;
        }
        // SAFETY: open command list and valid resource data.
        let r = unsafe { (api.fg_tag_resource)(s.fg, cmd_raw, frame_id, &data) };
        if r < XEFG_RESULT_SUCCESS {
            tag_err = Some(format!("tag {label} failed ({} = {r})", fg_result_name(r)));
        }
    };

    tag_one(
        ResourceData {
            kind: XEFG_RES_MOTION_VECTOR,
            validity: XEFG_RV_ONLY_NOW,
            resource_base: Coord2D { x: 0, y: 0 },
            resource_size: Coord2D { x: inputs.said.vectors_size[0], y: inputs.said.vectors_size[1] },
            resource: inputs.copies.vectors.as_raw(),
            incoming_state: copy_src.0,
        },
        "motion_vectors",
    );
    tag_one(
        ResourceData {
            kind: XEFG_RES_DEPTH,
            validity: XEFG_RV_ONLY_NOW,
            resource_base: Coord2D { x: 0, y: 0 },
            resource_size: Coord2D { x: inputs.said.render[0], y: inputs.said.render[1] },
            resource: inputs.copies.depth.as_raw(),
            incoming_state: copy_src.0,
        },
        "depth",
    );
    if let Some(p) = plain {
        tag_one(
            ResourceData {
                kind: XEFG_RES_HUDLESS_COLOR,
                validity: XEFG_RV_ONLY_NOW,
                resource_base: Coord2D { x: canvas.at[0], y: canvas.at[1] },
                resource_size: Coord2D { x: canvas.picture[0], y: canvas.picture[1] },
                resource: p.as_raw(),
                incoming_state: copy_src.0,
            },
            "hudless_color",
        );
    }
    if !canvas.is_filled() {
        // Intel letterboxing spec: specify interpolation region inside backbuffer (pResource ignored).
        let rect = ResourceData {
            kind: XEFG_RES_BACKBUFFER,
            validity: 0,
            resource_base: Coord2D { x: canvas.at[0], y: canvas.at[1] },
            resource_size: Coord2D { x: canvas.picture[0], y: canvas.picture[1] },
            resource: std::ptr::null_mut(),
            incoming_state: common.0,
        };
        // SAFETY: initialized context and valid backbuffer rect metadata.
        let r = unsafe { (api.fg_tag_resource)(s.fg, std::ptr::null_mut(), frame_id, &rect) };
        if r < XEFG_RESULT_SUCCESS && tag_err.is_none() {
            tag_err = Some(format!("tag backbuffer_rect failed ({} = {r})", fg_result_name(r)));
        }
    }

    // SAFETY: restore all tagged textures back to COMMON.
    unsafe { legacy_barriers(list, &textures, copy_src, common) };

    if tag_err.is_none() {
        let constants = FrameConstants {
            view_matrix: flatten_m4(single(&view.from_world)),
            projection_matrix: flatten_m4(single(&view.to_clip)),
            jitter_offset_x: inputs.said.jitter[0],
            jitter_offset_y: inputs.said.jitter[1],
            motion_vector_scale_x: or_one(inputs.said.vectors_scale[0]),
            motion_vector_scale_y: or_one(inputs.said.vectors_scale[1]),
            reset_history: u32::from(reset),
            frame_render_time: frame_ms,
        };
        // SAFETY: valid frame constants pointer.
        let cr = unsafe { (api.fg_tag_constants)(s.fg, frame_id, &constants) };
        if cr < XEFG_RESULT_SUCCESS {
            tag_err = Some(format!("xefgSwapChainTagFrameConstants failed ({} = {cr})", fg_result_name(cr)));
        }
    }

    if let Some(why) = tag_err {
        s.troubles += 1;
        if s.last_err != why {
            tracing::warn!("XeSS-FG: {why}");
            s.last_err = why.clone();
        }
        if s.enabled {
            let _ = unsafe { (api.fg_set_enabled)(s.fg, 0) };
            s.enabled = false;
            ON.store(false, Release);
            GENERATED.store(0, Release);
        }
        s.tagged_id = Some(frame_id);
        let too_many = s.troubles >= ENOUGH;
        drop(guard);
        if too_many {
            retire(format!("{ENOUGH} consecutive tagging failures, last: {why}"));
        }
        return;
    }

    if !s.enabled {
        // SAFETY: XeLL was enabled at creation; now enable interpolation.
        let er = unsafe { (api.fg_set_enabled)(s.fg, 1) };
        if er >= XEFG_RESULT_SUCCESS {
            s.enabled = true;
            ON.store(true, Release);
            GENERATED.store(s.current_interp, Release);
            tracing::info!("XeSS-FG: frame generation enabled ({}x, ui_comp={})", s.current_interp + 1, s.ui_comp_state);
        } else {
            let why = format!("xefgSwapChainSetEnabled(1) failed ({} = {er})", fg_result_name(er));
            tracing::warn!("XeSS-FG: {why}");
            s.troubles += 1;
            let too_many = s.troubles >= ENOUGH;
            drop(guard);
            if too_many {
                retire(why);
            }
            return;
        }
    }

    if !s.logged_first {
        s.logged_first = true;
        tracing::info!(
            "XeSS-FG: first frame tagged id={frame_id} render={:?} mv={:?} window={:?} picture={:?}@{:?} hudless={} ui_comp={} jitter={:?} vel_scale=[{}, {}] inverted={} reset={reset}",
            inputs.said.render,
            inputs.said.vectors_size,
            size,
            canvas.picture,
            canvas.at,
            plain.is_some(),
            s.ui_comp_state,
            inputs.said.jitter,
            or_one(inputs.said.vectors_scale[0]),
            or_one(inputs.said.vectors_scale[1]),
            inputs.said.inverted,
        );
    }

    s.tagged += 1;
    s.earlier_view = Some(view);
    s.earlier_sizes = Some(sizes);
    s.tagged_id = Some(frame_id);
}

/// Calls `xefgSwapChainSetPresentId` immediately before `IDXGISwapChain::Present`.
pub(super) fn before_present(frame_id: u32) {
    let Some(api) = API.get() else { return };
    let mut guard = held(&SESSION);
    let Some(s) = guard.as_mut() else { return };
    let id = s.tagged_id.take().unwrap_or(frame_id);
    if id != 0 {
        // SAFETY: initialized XeSS-FG context.
        let r = unsafe { (api.fg_set_present_id)(s.fg, id) };
        if r < XEFG_RESULT_SUCCESS && s.troubles < 10 {
            tracing::warn!("XeSS-FG: xefgSwapChainSetPresentId({id}) returned {} ({r})", fg_result_name(r));
        }
    }
    s.presents += 1;
}

/// Queries `xefgSwapChainGetLastPresentStatus` after `Present` and returns how many extra generated frames were presented.
pub(super) fn after_present() -> u32 {
    let Some(api) = API.get() else { return 0 };
    let mut guard = held(&SESSION);
    let Some(s) = guard.as_mut() else { return 0 };
    let mut status = PresentStatus::default();
    // SAFETY: initialized XeSS-FG context.
    let r = unsafe { (api.fg_get_last_present_status)(s.fg, &mut status) };
    if r < XEFG_RESULT_SUCCESS {
        return 0;
    }
    s.last_result = status.frame_gen_result;
    s.shown_since_line += u64::from(status.frames_presented);
    if !s.enabled {
        return 0;
    }
    if status.frame_gen_result < XEFG_RESULT_SUCCESS {
        s.troubles += 1;
        let why = format!("present status {} ({})", fg_result_name(status.frame_gen_result), status.frame_gen_result);
        if s.last_err != why {
            tracing::warn!("XeSS-FG: {why}");
            s.last_err = why.clone();
        }
        let too_many = s.troubles >= ENOUGH;
        drop(guard);
        if too_many {
            retire(format!("{ENOUGH} failed presents in a row, last: {why}"));
        }
        return 0;
    }
    s.troubles = 0;
    status.frames_presented.saturating_sub(1)
}

/// Periodic diagnostic summary line for the renderer log.
pub(super) fn line() -> Option<String> {
    if !live() {
        return None;
    }
    let mut guard = held(&SESSION);
    let s = guard.as_mut()?;
    let shown = s.shown_since_line;
    s.shown_since_line = 0;
    Some(format!(
        "XeSS-FG: {} presents, {} tagged; {shown} frames presented since last line; enabled={}, {}x, last={} ({})",
        s.presents,
        s.tagged,
        s.enabled,
        if s.enabled { s.current_interp + 1 } else { 1 },
        fg_result_name(s.last_result),
        s.last_result,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_preserves_row_major_order() {
        let m = [
            [1.0, 2.0, 3.0, 4.0],
            [5.0, 6.0, 7.0, 8.0],
            [9.0, 10.0, 11.0, 12.0],
            [13.0, 14.0, 15.0, 16.0],
        ];
        assert_eq!(flatten_m4(m), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0]);
    }
}
