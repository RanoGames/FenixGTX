// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{hardware, logscan, settings};
use libloading::Library;
use std::{ffi::c_void, path::Path, time::SystemTime};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};
use windows::{
    core::Interface,
    Win32::{Foundation::FILETIME, Graphics::Dxgi::*, System::Threading::GetSystemTimes},
};

fn cycle(visible: bool, expanded: bool) -> (bool, bool) {
    match (visible, expanded) {
        (false, _) => (true, false),
        (true, false) => (true, true),
        (true, true) => (false, false),
    }
}
#[test]
fn modes() {
    assert_eq!(cycle(false, false), (true, false));
    assert_eq!(cycle(true, false), (true, true));
    assert_eq!(cycle(true, true), (false, false));
}
pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("hud") {
        let _ = w.hide();
    }
}
pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    let hud = WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("overlay.html".into()))
        .title("Fenix GTX · FPS")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .focusable(false)
        .shadow(false)
        .resizable(false)
        .inner_size(306., 158.)
        .build()?;
    hud.set_ignore_cursor_events(true)?;
    Ok(())
}
use std::sync::atomic::{AtomicU8, Ordering};
static MODE: AtomicU8 = AtomicU8::new(0);

pub fn foreground(pid: Option<u32>) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let Some(pid) = pid else { return false };
    let mut active = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut active));
    }
    active == pid
}
pub fn set_mode(visible: bool, expanded: bool) {
    MODE.store(
        if !visible {
            0
        } else if expanded {
            2
        } else {
            1
        },
        Ordering::Release,
    );
}
pub fn mode() -> u8 {
    MODE.load(Ordering::Acquire)
}
// Register only while the renderer has focus. Windows routes F9 here instead of
// the legacy WM_KEYDOWN panel. The launcher's other windows do not own F9.
pub fn shortcut(app: &AppHandle, active: bool) -> bool {
    let key = Shortcut::new(None, Code::F9);
    if !active {
        let _ = app.global_shortcut().unregister(key);
        hide(app);
        return false;
    }
    let registered = app.global_shortcut().on_shortcut(key, |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            let old = mode();
            let (visible, big) = cycle(old != 0, old == 2);
            set_mode(visible, big);
            let _ = app.emit_to("main", "hud-switch", (visible, big));
        }
    });
    if registered.is_err() {
        let _ = app.emit_to("main", "key-busy", ());
    }
    registered.is_ok()
}
#[tauri::command]
pub fn hud_mode(visible: bool, expanded: bool) {
    set_mode(visible, expanded)
}
fn cpu(last: &mut Option<(u64, u64)>) -> Option<u64> {
    let mut i = FILETIME::default();
    let mut k = i;
    let mut u = i;
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.ok()?;
    let time = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    let (idle, all) = (time(i), time(k) + time(u));
    let (old, total) = last.replace((idle, all))?;
    let elapsed = all.checked_sub(total)?;
    (100 * elapsed.saturating_sub(idle.saturating_sub(old))).checked_div(elapsed)
}
// On systems without NVML, aggregate the busiest Windows GPU engine on this adapter.
use windows::Win32::System::Performance::*;
struct Engines {
    query: isize,
    counter: isize,
    luid: String,
}
impl Drop for Engines {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Engines {
    fn new(desc: DXGI_ADAPTER_DESC1) -> Option<Self> {
        let mut query = 0;
        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut e = Self {
                query,
                counter: 0,
                luid: format!(
                    "luid_0x{:08x}_0x{:08x}_",
                    desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart
                ),
            };
            if PdhAddEnglishCounterW(
                query,
                windows::core::w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut e.counter,
            ) != 0
            {
                return None;
            }
            PdhCollectQueryData(query);
            Some(e)
        }
    }
    fn load(&self) -> Option<u32> {
        let (mut bytes, mut count) = (0, 0);
        // PDH stores both the records and their names in this aligned buffer.
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            );
            if bytes == 0 || bytes > 8 << 20 {
                return None;
            }
            let mut buf = vec![
                PDH_FMT_COUNTERVALUE_ITEM_W::default();
                (bytes as usize)
                    .div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
            ];
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(buf.as_mut_ptr()),
            ) != 0
            {
                return None;
            }
            let mut totals = std::collections::HashMap::new();
            for item in &buf[..count as usize] {
                if item.FmtValue.CStatus > 1 || item.szName.is_null() {
                    continue;
                }
                let Ok(name) = item.szName.to_string() else {
                    continue;
                };
                if let Some((_, engine)) = name.to_ascii_lowercase().split_once(&self.luid) {
                    *totals.entry(engine.to_owned()).or_insert(0.0f64) +=
                        item.FmtValue.Anonymous.doubleValue;
                }
            }
            totals
                .into_values()
                .max_by(f64::total_cmp)
                .map(|n| n.round().clamp(0., 100.) as u32)
        }
    }
}
type Device = *mut c_void;
struct Nv {
    lib: Library,
    dev: Device,
}
impl Drop for Nv {
    fn drop(&mut self) {
        unsafe {
            if let Ok(end) = self
                .lib
                .get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown")
            {
                end();
            }
        }
    }
}
impl Nv {
    fn new(desc: DXGI_ADAPTER_DESC1) -> Option<Self> {
        if desc.VendorId != 0x10de {
            return None;
        }
        // Only load the driver's System32 installation. Match the selected DXGI adapter by LUID.
        unsafe {
            let mut buf = [0u16; 260];
            let n = windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buf))
                as usize;
            if n == 0 || n >= buf.len() {
                return None;
            }
            let lib =
                Library::new(Path::new(&String::from_utf16_lossy(&buf[..n])).join("nvml.dll"))
                    .ok()?;
            if lib
                .get::<unsafe extern "C" fn() -> i32>(b"nvmlInit_v2")
                .ok()?()
                != 0
            {
                return None;
            }
            let mut nv = Self {
                lib,
                dev: std::ptr::null_mut(),
            };
            let mut by_name = Vec::new();
            let name = String::from_utf16_lossy(&desc.Description);
            for index in 0..16 {
                let mut dev = std::ptr::null_mut();
                if nv
                    .lib
                    .get::<unsafe extern "C" fn(u32, *mut Device) -> i32>(
                        b"nvmlDeviceGetHandleByIndex_v2",
                    )
                    .ok()?(index, &mut dev)
                    != 0
                {
                    break;
                }
                let mut luid = 0u64;
                let mut mask = 0u32;
                if let Ok(get_luid) = nv
                    .lib
                    .get::<unsafe extern "C" fn(Device, *mut u64, *mut u32) -> i32>(
                        b"nvmlDeviceGetLuid",
                    )
                {
                    if get_luid(dev, &mut luid, &mut mask) == 0 {
                        if luid
                            == ((desc.AdapterLuid.HighPart as u64) << 32
                                | desc.AdapterLuid.LowPart as u64)
                        {
                            nv.dev = dev;
                            return Some(nv);
                        }
                        continue;
                    }
                }
                // Some Windows drivers don't export GetLuid. Only use an unambiguous exact model match.
                let mut model = [0u8; 128];
                if nv
                    .lib
                    .get::<unsafe extern "C" fn(Device, *mut u8, u32) -> i32>(b"nvmlDeviceGetName")
                    .ok()?(dev, model.as_mut_ptr(), 128)
                    == 0
                    && String::from_utf8_lossy(&model).trim_end_matches('\0')
                        == name.trim_end_matches('\0')
                {
                    by_name.push(dev)
                }
            }
            if let [dev] = by_name.as_slice() {
                nv.dev = *dev;
                Some(nv)
            } else {
                None
            }
        }
    }
    fn utilization(&self) -> Option<u32> {
        let mut rates = [0u32; 2];
        unsafe {
            (self
                .lib
                .get::<unsafe extern "C" fn(Device, *mut u32) -> i32>(
                    b"nvmlDeviceGetUtilizationRates",
                )
                .ok()?(self.dev, rates.as_mut_ptr())
                == 0)
                .then_some(rates[0])
        }
    }
    fn temp(&self) -> Option<u32> {
        let mut t = 0;
        unsafe {
            (self
                .lib
                .get::<unsafe extern "C" fn(Device, u32, *mut u32) -> i32>(
                    b"nvmlDeviceGetTemperature",
                )
                .ok()?(self.dev, 0, &mut t)
                == 0)
                .then_some(t)
        }
    }
}
pub struct Hud {
    since: SystemTime,
    tail: logscan::Tail,
    last: Option<(u64, u64)>,
    nv: Option<Nv>,
    engines: Option<Engines>,
    adapter: Option<IDXGIAdapter3>,
}
impl Hud {
    pub fn new(since: SystemTime) -> Self {
        let adapter = hardware::adapter().and_then(|a| a.cast::<IDXGIAdapter3>().ok());
        let nv = adapter
            .as_ref()
            .and_then(|a| unsafe { a.GetDesc1() }.ok())
            .and_then(Nv::new);
        let engines = adapter
            .as_ref()
            .and_then(|a| unsafe { a.GetDesc1() }.ok())
            .and_then(Engines::new);
        Self {
            since,
            engines,
            tail: Default::default(),
            last: None,
            nv,
            adapter,
        }
    }
    pub fn tick(&mut self, app: &AppHandle, root: &Path) {
        let cfg = settings::load_launcher_config(root);
        let Some(w) = app.get_webview_window("hud") else {
            return;
        };
        let expanded = mode() == 2;
        if mode() == 0 {
            if w.is_visible().unwrap_or(false) {
                hide(app)
            }
            return;
        }
        let _ = self.tail.update(root, self.since, true);
        let scan = &self.tail.scan;
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        // CurrentUsage is per process: never report the launcher's usage as the game's.
        let budget = self
            .adapter
            .as_ref()
            .and_then(|a| {
                unsafe { a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }
                    .ok()
            })
            .map(|_| info.Budget >> 20);
        let data = serde_json::json!({"expanded":expanded,"peak":scan.peak,"points":&scan.points[scan.points.len().saturating_sub(48)..],"spill":scan.spill,"budget":budget,
 "cpu":cpu(&mut self.last),"gpu":self.nv.as_ref().and_then(Nv::utilization).or_else(||self.engines.as_ref().and_then(Engines::load)),"temp":self.nv.as_ref().and_then(Nv::temp),"opacity":cfg.opacity.clamp(45,65),"lang":cfg.language});
        let logical = if expanded {
            tauri::LogicalSize::new(424., 316.)
        } else {
            tauri::LogicalSize::new(306., 158.)
        };
        if let Ok(scale) = w.scale_factor() {
            if w.inner_size().ok() != Some(logical.to_physical(scale)) {
                let _ = w.set_size(logical);
            }
        }
        if let (Ok(Some(m)), Ok(size)) = (w.primary_monitor(), w.outer_size()) {
            let p = m.position();
            let area = m.size();
            let x = if cfg.corner.ends_with('r') {
                area.width.saturating_sub(size.width + 18)
            } else {
                18
            };
            let y = if cfg.corner.starts_with('b') {
                area.height.saturating_sub(size.height + 18)
            } else {
                18
            };
            let pos = PhysicalPosition::new(p.x + x as i32, p.y + y as i32);
            if w.outer_position().ok() != Some(pos) {
                let _ = w.set_position(pos);
            }
        }
        let _ = w.emit_to("hud", "metrics", data);
        if !w.is_visible().unwrap_or(false) {
            let _ = w.show();
        }
    }
}
#[test]
fn sensors_if_available() {
    let mut h = Hud::new(SystemTime::now());
    let _ = cpu(&mut h.last);
    std::thread::sleep(std::time::Duration::from_millis(180));
    let load = cpu(&mut h.last);
    let gpu = h.nv.as_ref().and_then(Nv::utilization);
    let temp = h.nv.as_ref().and_then(Nv::temp);
    let pdh = h.engines.as_ref().and_then(Engines::load);
    println!("Sensors CPU {load:?} GPU {gpu:?} temperature {temp:?} PDH {pdh:?}");
    assert!(gpu.is_none_or(|n| n <= 100) && load.is_none_or(|n| n <= 100))
}
