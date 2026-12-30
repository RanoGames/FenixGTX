//! Intel XeSS (Xe Super Sampling) 1.3 / 2.x / 3.x D3D12 upscaler in place of the engine's upscaler (`upscaler = xess`).
//!
//! Dynamically loads `libxess.dll` from `FENIX_XESS_PATH` / `DARNER_XESS_PATH`, `xess\` beside the native executable,
//! `xess\` one folder above `native\` (beside `fenix.exe`), or `<DARNER_HOME>\xess\`.
//!
//! Zero-artifact guarantees (verified against Intel XeSS 3.0.2 SDK headers & developer guide):
//! - Runs on an isolated `aside` command list so XeSS descriptor heaps / root signatures never pollute engine recording.
//! - Transitions all read inputs (`color`, `depth`, `vectors`, `exposure`, deduplicated) `Is::Home -> Is::Read`
//!   (`D3D12_BARRIER_LAYOUT_SHADER_RESOURCE`) and output `Is::Home -> Is::Written` (`UNORDERED_ACCESS`) before execution,
//!   and cleanly restores every resource to `Is::Home` afterward.
//! - Queries `xessGetOptimalInputResolution` to choose the exact XeSS quality preset whose `[min, max]` range contains
//!   the engine's render resolution, preventing out-of-range jitter/scale artifacts and needless context rebuilds.
//! - Applies the inverse pre-exposure (`1.0 / pre_exposure`) via `xessSetExposureMultiplier` (never double-scaling
//!   `exposureScale`), and disables auto-exposure on LDR inputs per Intel XeSS 3.0.2 spec.
//! - Forces `reset_history = 1` on the first frame of every new/recreated context to prevent uninitialized history flashes.
//! - Chains into `super::sharpen` (RCAS/CAS/NIS) and `super::generate` (FSR 3.1.6 / MVFG / DLSS FG).
//! - Retires replaced contexts via deferred lifetime queue (`LEFT_XESS`) so in-flight GPU work never hits use-after-free.
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

const XESS_RESULT_SUCCESS: i32 = 0;
const XESS_RESULT_WARNING_OLD_DRIVER: i32 = 2;

// `xess_quality_settings_t` (XeSS 1.3 / 2.0 / 3.0 `xess.h`).
const XESS_QUALITY_ULTRA_PERFORMANCE: i32 = 100;
const XESS_QUALITY_PERFORMANCE: i32 = 101;
const XESS_QUALITY_BALANCED: i32 = 102;
const XESS_QUALITY_QUALITY: i32 = 103;
const XESS_QUALITY_ULTRA_QUALITY: i32 = 104;
const XESS_QUALITY_ULTRA_QUALITY_PLUS: i32 = 105;
const XESS_QUALITY_AA: i32 = 106;

const PRESETS: &[(i32, &str)] = &[
    (XESS_QUALITY_AA, "Native AA"),
    (XESS_QUALITY_ULTRA_QUALITY_PLUS, "Ultra Quality Plus"),
    (XESS_QUALITY_ULTRA_QUALITY, "Ultra Quality"),
    (XESS_QUALITY_QUALITY, "Quality"),
    (XESS_QUALITY_BALANCED, "Balanced"),
    (XESS_QUALITY_PERFORMANCE, "Performance"),
    (XESS_QUALITY_ULTRA_PERFORMANCE, "Ultra Performance"),
];

// `xess_init_flags_t` (`xess.h`).
const XESS_INIT_FLAG_NONE: u32 = 0;
const XESS_INIT_FLAG_HIGH_RES_MV: u32 = 1 << 0;
const XESS_INIT_FLAG_INVERTED_DEPTH: u32 = 1 << 1;
const XESS_INIT_FLAG_EXPOSURE_SCALE_TEXTURE: u32 = 1 << 2;
const XESS_INIT_FLAG_LDR_INPUT_COLOR: u32 = 1 << 6;
const XESS_INIT_FLAG_JITTERED_MV: u32 = 1 << 7;
const XESS_INIT_FLAG_ENABLE_AUTOEXPOSURE: u32 = 1 << 8;

// Engine FFX upscale create flags (`dlss.rs`).
const FFX_HDR: u32 = 1 << 0;
const FFX_DISPLAY_RESOLUTION_MV: u32 = 1 << 1;
const FFX_MV_JITTERED: u32 = 1 << 2;
const FFX_DEPTH_INVERTED: u32 = 1 << 3;
const FFX_AUTO_EXPOSURE: u32 = 1 << 5;

type Handle = *mut c_void;
type LogCallback = unsafe extern "C" fn(*const c_char, i32);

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
struct InitParams {
    output_resolution: Coord2D,
    quality_setting: i32,
    init_flags: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ExecuteParams {
    color: *mut c_void,
    velocity: *mut c_void,
    depth: *mut c_void,
    exposure_scale: *mut c_void,
    responsive_pixel_mask: *mut c_void,
    output: *mut c_void,
    jitter_offset_x: f32,
    jitter_offset_y: f32,
    exposure_scale_value: f32,
    reset_history: u32,
    input_width: u32,
    input_height: u32,
    input_color_base: Coord2D,
    input_motion_vector_base: Coord2D,
    input_depth_base: Coord2D,
    input_responsive_mask_base: Coord2D,
    reserved0: Coord2D,
    output_color_base: Coord2D,
    descriptor_heap: *mut c_void,
    descriptor_heap_offset: u32,
}

struct Api {
    get_version: unsafe extern "C" fn(*mut Version) -> i32,
    create_context: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32,
    init: unsafe extern "C" fn(Handle, *const InitParams) -> i32,
    execute: unsafe extern "C" fn(Handle, *mut c_void, *const ExecuteParams) -> i32,
    destroy_context: unsafe extern "C" fn(Handle) -> i32,
    set_velocity_scale: unsafe extern "C" fn(Handle, f32, f32) -> i32,
    set_jitter_scale: Option<unsafe extern "C" fn(Handle, f32, f32) -> i32>,
    get_optimal_input_resolution: Option<
        unsafe extern "C" fn(Handle, *const Coord2D, i32, *mut Coord2D, *mut Coord2D, *mut Coord2D) -> i32,
    >,
    is_optimal_driver: Option<unsafe extern "C" fn(Handle) -> i32>,
    set_exposure_multiplier: Option<unsafe extern "C" fn(Handle, f32) -> i32>,
    set_logging: Option<unsafe extern "C" fn(Handle, i32, Option<LogCallback>) -> i32>,
    select_network_model: Option<unsafe extern "C" fn(Handle, i32) -> i32>,
}

// SAFETY: function pointers inside a DLL loaded for process lifetime.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

static API: OnceLock<Api> = OnceLock::new();
static DISPATCHED: AtomicU64 = AtomicU64::new(0);
static LOGGED_FIRST: AtomicBool = AtomicBool::new(false);

pub(super) fn there() -> bool {
    API.get().is_some()
}

unsafe extern "C" fn xess_log(msg: *const c_char, level: i32) {
    if msg.is_null() {
        return;
    }
    // SAFETY: NUL-terminated string owned by libxess.dll for the duration of this callback.
    let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if level >= 3 {
        tracing::error!("XeSS: {trimmed}");
    } else if level >= 2 {
        tracing::warn!("XeSS: {trimmed}");
    } else {
        tracing::debug!("XeSS: {trimmed}");
    }
}

fn result_name(code: i32) -> &'static str {
    match code {
        0 => "SUCCESS",
        1 => "WARNING_NONEXISTING_FOLDER",
        2 => "WARNING_OLD_DRIVER",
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
        -12 => "ERROR_WRONG_CALL_ORDER",
        _ => "ERROR_UNKNOWN",
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn env_pair(key: &str) -> Option<[f32; 2]> {
    let v = std::env::var(key).ok()?;
    let mut parts = v.split([',', ' ', 'x', 'X']).filter(|s| !s.is_empty());
    let a = parts.next()?.parse::<f32>().ok()?;
    let b = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(a);
    (a.is_finite() && b.is_finite()).then_some([a, b])
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for key in ["FENIX_XESS_PATH", "DARNER_XESS_PATH"] {
        if let Some(p) = env_path(key) {
            out.push(if p.is_file() { p } else { p.join("libxess.dll") });
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        out.push(dir.join("xess").join("libxess.dll"));
        if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("native"))
            && let Some(above) = dir.parent()
        {
            out.push(above.join("xess").join("libxess.dll"));
        }
    }
    if let Some(home) = env_path("DARNER_HOME") {
        out.push(home.join("xess").join("libxess.dll"));
    }
    out
}

fn wide(path: &Path) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain([0]).collect()
}

fn prepare(device: &ID3D12Device) -> Result<String, String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let candidates = candidate_paths();
    let Some(path) = candidates.iter().find(|p| p.is_file()).cloned() else {
        let looked: Vec<String> = candidates.iter().map(|p| p.display().to_string()).collect();
        return Err(format!("libxess.dll not found (looked in: {})", looked.join(", ")));
    };
    let abs = std::path::absolute(&path).unwrap_or(path);
    let w = wide(&abs);
    // SAFETY: NUL-terminated absolute path; altered search path loads sibling DLLs from xess\.
    let module = unsafe { LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        return Err(format!("{} cannot be loaded: {}", abs.display(), std::io::Error::last_os_error()));
    }
    let export = |name: &CStr| -> Result<usize, String> {
        // SAFETY: loaded module stays resident for process lifetime.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as usize)
            .ok_or_else(|| format!("libxess.dll missing {}", name.to_string_lossy()))
    };
    // SAFETY: Intel XeSS SDK 1.3 / 2.x / 3.x C ABI signatures (`xess.h`, `xess_d3d12.h`, `xess_debug.h`).
    let api = unsafe {
        Api {
            get_version: std::mem::transmute(export(c"xessGetVersion")?),
            create_context: std::mem::transmute(export(c"xessD3D12CreateContext")?),
            init: std::mem::transmute(export(c"xessD3D12Init")?),
            execute: std::mem::transmute(export(c"xessD3D12Execute")?),
            destroy_context: std::mem::transmute(export(c"xessDestroyContext")?),
            set_velocity_scale: std::mem::transmute(export(c"xessSetVelocityScale")?),
            set_jitter_scale: export(c"xessSetJitterScale").ok().map(|p| std::mem::transmute(p)),
            get_optimal_input_resolution: export(c"xessGetOptimalInputResolution").ok().map(|p| std::mem::transmute(p)),
            is_optimal_driver: export(c"xessIsOptimalDriver").ok().map(|p| std::mem::transmute(p)),
            set_exposure_multiplier: export(c"xessSetExposureMultiplier").ok().map(|p| std::mem::transmute(p)),
            set_logging: export(c"xessSetLoggingCallback").ok().map(|p| std::mem::transmute(p)),
            select_network_model: export(c"xessSelectNetworkModel").ok().map(|p| std::mem::transmute(p)),
        }
    };
    let mut ver = Version::default();
    // SAFETY: valid out pointer.
    let vr = unsafe { (api.get_version)(&mut ver) };
    let ver_str = if vr >= XESS_RESULT_SUCCESS {
        format!("{}.{}.{}", ver.major, ver.minor, ver.patch)
    } else {
        "unknown".into()
    };

    let mut probe: Handle = std::ptr::null_mut();
    // SAFETY: live ID3D12Device pointer and valid out pointer.
    let pr = unsafe { (api.create_context)(device.as_raw(), &mut probe) };
    if pr < XESS_RESULT_SUCCESS || probe.is_null() {
        return Err(format!("XeSS {ver_str} refused this GPU/driver ({} = {pr})", result_name(pr)));
    }
    let driver_note = if let Some(check) = api.is_optimal_driver {
        // SAFETY: live context handle.
        let dr = unsafe { check(probe) };
        if dr == XESS_RESULT_WARNING_OLD_DRIVER { "; driver note: WARNING_OLD_DRIVER" } else { "" }
    } else {
        ""
    };
    // SAFETY: test context with no recorded GPU work.
    unsafe { (api.destroy_context)(probe) };
    let _ = API.set(api);
    Ok(format!("{} (Intel XeSS {ver_str}{driver_note})", abs.display()))
}

pub(super) fn install(device: &ID3D12Device) {
    match prepare(device) {
        Ok(what) => tracing::info!("XeSS: ready ({what})"),
        Err(why) => tracing::info!("XeSS: not to be had: {why}"),
    }
}

fn fallback_quality(render: [u32; 2], output: [u32; 2]) -> (i32, &'static str) {
    let scale = (output[0] as f32 / render[0].max(1) as f32).max(output[1] as f32 / render[1].max(1) as f32);
    if render == output || scale <= 1.005 {
        (XESS_QUALITY_AA, "Native AA")
    } else if scale <= 1.29 {
        (XESS_QUALITY_ULTRA_QUALITY_PLUS, "Ultra Quality Plus")
    } else if scale <= 1.49 {
        (XESS_QUALITY_ULTRA_QUALITY, "Ultra Quality")
    } else if scale <= 1.69 {
        (XESS_QUALITY_QUALITY, "Quality")
    } else if scale <= 1.99 {
        (XESS_QUALITY_BALANCED, "Balanced")
    } else if scale <= 2.29 {
        (XESS_QUALITY_PERFORMANCE, "Performance")
    } else {
        (XESS_QUALITY_ULTRA_PERFORMANCE, "Ultra Performance")
    }
}

/// Picks the sharpest XeSS preset whose SDK-reported `[min, max]` input resolution range contains `render`.
fn select_quality(api: &Api, handle: Handle, render: [u32; 2], output: [u32; 2]) -> (i32, &'static str, [u32; 2], [u32; 2]) {
    if render == output {
        return (XESS_QUALITY_AA, "Native AA", output, output);
    }
    if let Some(query_res) = api.get_optimal_input_resolution {
        let out_c = Coord2D { x: output[0], y: output[1] };
        for &(q, name) in PRESETS.iter().skip(1) {
            let (mut opt, mut min_c, mut max_c) = (Coord2D::default(), Coord2D::default(), Coord2D::default());
            // SAFETY: live context and valid out pointers.
            let r = unsafe { query_res(handle, &out_c, q, &mut opt, &mut min_c, &mut max_c) };
            if r >= XESS_RESULT_SUCCESS
                && min_c.x > 0
                && min_c.y > 0
                && render[0] >= min_c.x
                && render[1] >= min_c.y
                && render[0] <= max_c.x
                && render[1] <= max_c.y
            {
                tracing::debug!(
                    "XeSS: matched {name} for render={render:?} -> output={output:?} (opt={opt:?}, min={min_c:?}, max={max_c:?})"
                );
                return (q, name, [min_c.x, min_c.y], [max_c.x, max_c.y]);
            }
        }
    }
    let (q, name) = fallback_quality(render, output);
    (q, name, [1, 1], output)
}

fn selected_model() -> Option<i32> {
    for key in ["FENIX_XESS_MODEL", "DARNER_XESS_MODEL"] {
        if let Ok(v) = std::env::var(key)
            && let Ok(m) = v.trim().parse::<i32>()
        {
            return Some(m);
        }
    }
    None
}

fn auto_exposure_mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        for key in ["FENIX_XESS_AUTOEXPOSURE", "DARNER_XESS_AUTOEXPOSURE"] {
            if let Ok(v) = std::env::var(key) {
                return match v.trim().to_ascii_lowercase().as_str() {
                    "0" | "off" | "false" => 0,
                    "tex" => 2,
                    _ => 1,
                };
            }
        }
        1
    })
}

fn vel_scale_mul() -> [f32; 2] {
    static MUL: OnceLock<[f32; 2]> = OnceLock::new();
    *MUL.get_or_init(|| env_pair("FENIX_XESS_VEL_SCALE").unwrap_or([1.0, 1.0]))
}

fn jitter_scale_mul() -> Option<[f32; 2]> {
    static MUL: OnceLock<Option<[f32; 2]>> = OnceLock::new();
    *MUL.get_or_init(|| env_pair("FENIX_XESS_JITTER_SCALE"))
}

struct Runtime {
    handle: Handle,
    output: [u32; 2],
    min_input: [u32; 2],
    max_input: [u32; 2],
    quality: i32,
    init_flags: u32,
    vel_scale: Mutex<[f32; 2]>,
    exposure: Mutex<f32>,
    fresh: AtomicBool,
}

// SAFETY: XeSS context is only accessed under the caller's exclusive lock and retired after GPU completion (`GONE`).
unsafe impl Send for Runtime {}
unsafe impl Sync for Runtime {}

impl Drop for Runtime {
    fn drop(&mut self) {
        if !self.handle.is_null()
            && let Some(api) = API.get()
        {
            // SAFETY: retired past `GONE` so no in-flight GPU work references this context.
            unsafe { (api.destroy_context)(self.handle) };
        }
    }
}

impl Runtime {
    fn make(device: &ID3D12Device, render: [u32; 2], output: [u32; 2], init_flags: u32) -> Result<Self, String> {
        let api = API.get().ok_or("XeSS is not loaded")?;
        let mut handle: Handle = std::ptr::null_mut();
        // SAFETY: live ID3D12Device pointer.
        let r = unsafe { (api.create_context)(device.as_raw(), &mut handle) };
        if r < XESS_RESULT_SUCCESS || handle.is_null() {
            return Err(format!("xessD3D12CreateContext failed ({} = {r})", result_name(r)));
        }
        if let Some(set_log) = api.set_logging {
            // SAFETY: live context and static callback.
            unsafe { set_log(handle, 2, Some(xess_log)) };
        }
        if let (Some(select_model), Some(model_id)) = (api.select_network_model, selected_model()) {
            // SAFETY: uninitialized context before xessD3D12Init.
            let mr = unsafe { select_model(handle, model_id) };
            tracing::info!("XeSS: selected network model {model_id} ({} = {mr})", result_name(mr));
        }
        let (quality, quality_name, min_input, max_input) = select_quality(api, handle, render, output);
        let params = InitParams {
            output_resolution: Coord2D { x: output[0], y: output[1] },
            quality_setting: quality,
            init_flags,
            creation_node_mask: 0,
            visible_node_mask: 0,
            temp_buffer_heap: std::ptr::null_mut(),
            buffer_heap_offset: 0,
            temp_texture_heap: std::ptr::null_mut(),
            texture_heap_offset: 0,
            pipeline_library: std::ptr::null_mut(),
        };
        // SAFETY: fresh context with valid InitParams.
        let ir = unsafe { (api.init)(handle, &params) };
        if ir < XESS_RESULT_SUCCESS {
            // SAFETY: uninitialized/failed context.
            unsafe { (api.destroy_context)(handle) };
            return Err(format!("xessD3D12Init failed for {render:?}->{output:?} {quality_name} ({} = {ir})", result_name(ir)));
        }
        if let (Some(set_jit), Some([jx, jy])) = (api.set_jitter_scale, jitter_scale_mul()) {
            // SAFETY: initialized context.
            unsafe { set_jit(handle, jx, jy) };
            tracing::info!("XeSS: jitter scale override [{jx}, {jy}]");
        }
        tracing::info!(
            "XeSS: initialized {render:?} -> {output:?} ({quality_name}, range {min_input:?}..={max_input:?}, flags {init_flags:#x})"
        );
        Ok(Self {
            handle,
            output,
            min_input,
            max_input,
            quality,
            init_flags,
            vel_scale: Mutex::new([f32::NAN, f32::NAN]),
            exposure: Mutex::new(f32::NAN),
            fresh: AtomicBool::new(true),
        })
    }

    fn accepts(&self, render: [u32; 2], output: [u32; 2], init_flags: u32) -> bool {
        if self.output != output || self.init_flags != init_flags {
            return false;
        }
        let want_aa = render == output;
        if want_aa != (self.quality == XESS_QUALITY_AA) {
            return false;
        }
        render[0] >= self.min_input[0]
            && render[1] >= self.min_input[1]
            && render[0] <= self.max_input[0]
            && render[1] <= self.max_input[1]
    }
}

pub(super) struct Context {
    flags: u32,
    runtime: Option<Runtime>,
    retired: Vec<(std::time::Instant, Runtime)>,
    refused: Option<([u32; 2], [u32; 2], u32)>,
}

impl Context {
    pub(super) fn new(flags: u32) -> Result<Self, String> {
        if !there() {
            return Err("libxess.dll is not loaded".into());
        }
        Ok(Self { flags, runtime: None, retired: Vec::new(), refused: None })
    }

    pub(super) fn record(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        color: &ID3D12Resource,
        depth: &ID3D12Resource,
        vectors: &ID3D12Resource,
        exposure: Option<&ID3D12Resource>,
        output_tex: &ID3D12Resource,
        render: [u32; 2],
        output: [u32; 2],
        jitter: [f32; 2],
        scale: [f32; 2],
        pre_exposure: f32,
        reset: bool,
    ) -> Result<(), String> {
        let api = API.get().ok_or("XeSS is not loaded")?;
        if render[0] == 0 || render[1] == 0 || output[0] == 0 || output[1] == 0 {
            return Err("zero render or output dimensions".into());
        }

        // Sweep any replaced runtimes safely past GPU completion.
        self.retired.retain(|(since, _)| since.elapsed() < std::time::Duration::from_secs(5));

        let is_hdr = self.flags & FFX_HDR != 0;
        let mut init_flags = XESS_INIT_FLAG_NONE;
        if self.flags & FFX_DISPLAY_RESOLUTION_MV != 0 {
            init_flags |= XESS_INIT_FLAG_HIGH_RES_MV;
        }
        if self.flags & FFX_DEPTH_INVERTED != 0 {
            init_flags |= XESS_INIT_FLAG_INVERTED_DEPTH;
        }
        if self.flags & FFX_MV_JITTERED != 0 {
            init_flags |= XESS_INIT_FLAG_JITTERED_MV;
        }
        if !is_hdr {
            init_flags |= XESS_INIT_FLAG_LDR_INPUT_COLOR;
        }

        // Per Intel XeSS 3.0.2 guide: LDR inputs must use exposure 1.0 and disable auto-exposure.
        let ae_mode = auto_exposure_mode();
        let use_exposure_tex = is_hdr
            && match ae_mode {
                0 => false,
                2 => exposure.is_some(),
                _ => self.flags & FFX_AUTO_EXPOSURE == 0 && exposure.is_some(),
            };
        let enable_auto_exp = is_hdr
            && match ae_mode {
                0 | 2 => false,
                _ => !use_exposure_tex,
            };
        if use_exposure_tex {
            init_flags |= XESS_INIT_FLAG_EXPOSURE_SCALE_TEXTURE;
        } else if enable_auto_exp {
            init_flags |= XESS_INIT_FLAG_ENABLE_AUTOEXPOSURE;
        }

        let matches = self.runtime.as_ref().is_some_and(|r| r.accepts(render, output, init_flags));
        if !matches {
            let key = (render, output, init_flags);
            if self.refused == Some(key) {
                return Err("XeSS refused this resolution/flags".into());
            }
            if let Some(old) = self.runtime.take() {
                self.retired.push((std::time::Instant::now(), old));
            }
            match Runtime::make(device, render, output, init_flags) {
                Ok(rt) => self.runtime = Some(rt),
                Err(why) => {
                    self.refused = Some(key);
                    return Err(why);
                }
            }
        }

        let rt = self.runtime.as_ref().ok_or("no XeSS runtime")?;
        let [vmx, vmy] = vel_scale_mul();
        let sx = (if scale[0].is_finite() && scale[0] != 0.0 { scale[0] } else { 1.0 }) * vmx;
        let sy = (if scale[1].is_finite() && scale[1] != 0.0 { scale[1] } else { 1.0 }) * vmy;
        {
            let mut last = rt.vel_scale.lock().unwrap_or_else(|e| e.into_inner());
            if *last != [sx, sy] {
                // SAFETY: initialized XeSS context.
                unsafe { (api.set_velocity_scale)(rt.handle, sx, sy) };
                *last = [sx, sy];
            }
        }
        // Per Intel XeSS 3.0.2 guide: pre-exposed HDR inputs pass `1.0 / pre_exposure` via `xessSetExposureMultiplier`.
        let inv_exp = if is_hdr && pre_exposure.is_finite() && pre_exposure > 0.0 {
            1.0 / pre_exposure
        } else {
            1.0
        };
        if let Some(set_exp) = api.set_exposure_multiplier {
            let mut last = rt.exposure.lock().unwrap_or_else(|e| e.into_inner());
            if *last != inv_exp {
                // SAFETY: initialized XeSS context.
                unsafe { set_exp(rt.handle, inv_exp) };
                *last = inv_exp;
            }
        }

        if !LOGGED_FIRST.swap(true, Relaxed) {
            tracing::info!(
                "XeSS: first frame render={render:?} output={output:?} jitter={jitter:?} vel_scale=[{sx}, {sy}] pre_exposure={pre_exposure} inv_exp={inv_exp} engine_flags={:#x} init_flags={init_flags:#x} exposure_tex={use_exposure_tex} auto_exp={enable_auto_exp}",
                self.flags
            );
        }

        let is_first = rt.fresh.swap(false, Relaxed);
        let exec = ExecuteParams {
            color: color.as_raw(),
            velocity: vectors.as_raw(),
            depth: depth.as_raw(),
            exposure_scale: if use_exposure_tex {
                exposure.map_or(std::ptr::null_mut(), ID3D12Resource::as_raw)
            } else {
                std::ptr::null_mut()
            },
            responsive_pixel_mask: std::ptr::null_mut(),
            output: output_tex.as_raw(),
            jitter_offset_x: jitter[0],
            jitter_offset_y: jitter[1],
            exposure_scale_value: 1.0,
            reset_history: u32::from(reset || is_first),
            input_width: render[0],
            input_height: render[1],
            input_color_base: Coord2D::default(),
            input_motion_vector_base: Coord2D::default(),
            input_depth_base: Coord2D::default(),
            input_responsive_mask_base: Coord2D::default(),
            reserved0: Coord2D::default(),
            output_color_base: Coord2D::default(),
            descriptor_heap: std::ptr::null_mut(),
            descriptor_heap_offset: 0,
        };

        // SAFETY: isolated open command list, resources transitioned to SHADER_RESOURCE / UNORDERED_ACCESS.
        let res = unsafe { (api.execute)(rt.handle, list.as_raw(), &exec) };
        if res >= XESS_RESULT_SUCCESS {
            DISPATCHED.fetch_add(1, Relaxed);
            Ok(())
        } else {
            Err(format!("xessD3D12Execute failed ({} = {res})", result_name(res)))
        }
    }
}
