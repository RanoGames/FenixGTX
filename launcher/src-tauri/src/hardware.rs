use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub gpu_name: String,
    pub vram_mb: u64,
    pub vendor: String,
    pub driver_version: String,
    pub os_version: String,
    pub dxr_1_1: bool,
    pub mesh_shaders: bool,
    pub rebar_gpu_upload: bool,
    pub recommended_mode: String,
    pub cpu_threads: usize,
    pub ram_gb: u64,
}

#[cfg(windows)]
fn read_os_and_driver() -> (String, String) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let os = Command::new("cmd")
        .args(["/C", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| {
            let s = String::from_utf8_lossy(&o.stdout);
            if let Some(a) = s.find('[') {
                if let Some(b) = s[a..].find(']') {
                    let inner = &s[a + 1..a + b];
                    let ver = inner.split_whitespace().last().unwrap_or(inner);
                    let build: u32 = ver.split('.').nth(2).and_then(|x| x.parse().ok()).unwrap_or(0);
                    let win = if build >= 22000 { "Windows 11" } else { "Windows 10" };
                    return format!("{win} · {ver}");
                }
            }
            "Windows 11".to_string()
        })
        .unwrap_or_else(|| "Windows 11".to_string());

    let driver = Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic|Remote|Virtual' } | Sort-Object AdapterRAM -Descending | Select-Object -First 1).DriverVersion",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "D3D12 Ready".to_string());

    (os, driver)
}

#[cfg(windows)]
pub fn detect_hardware() -> HardwareInfo {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    let ram_gb = unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            (mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)).round() as u64
        } else {
            0
        }
    };

    let mut gpu_name = "Unknown GPU".to_string();
    let mut vram_mb = 0u64;
    let mut vendor = "Unknown".to_string();
    let mut dxr_1_1 = false;
    let mut mesh_shaders = false;
    let mut rebar_gpu_upload = false;

    unsafe {
        if let Ok(factory) = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)) {
            let mut best_adapter: Option<IDXGIAdapter1> = None;
            let mut best_vram = 0u64;

            for idx in 0..16 {
                let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                    idx,
                    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                ) else {
                    break;
                };
                let Ok(desc) = adapter.GetDesc1() else {
                    continue;
                };
                if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                    continue;
                }
                let vram = desc.DedicatedVideoMemory as u64;
                if best_adapter.is_none() || vram > best_vram {
                    best_vram = vram;
                    best_adapter = Some(adapter);
                }
            }

            if let Some(adapter) = best_adapter {
                if let Ok(desc) = adapter.GetDesc1() {
                    let end = desc
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.Description.len());
                    gpu_name = String::from_utf16_lossy(&desc.Description[..end]);
                    vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
                    vendor = match desc.VendorId {
                        0x10DE => "NVIDIA".to_string(),
                        0x1002 => "AMD".to_string(),
                        0x8086 => "Intel".to_string(),
                        _ => format!("0x{:04X}", desc.VendorId),
                    };
                }

                let mut device: Option<ID3D12Device> = None;
                if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_ok() {
                    if let Some(dev) = device {
                        let mut opts5 = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
                        if dev
                            .CheckFeatureSupport(
                                D3D12_FEATURE_D3D12_OPTIONS5,
                                (&mut opts5 as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS5).cast(),
                                std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>() as u32,
                            )
                            .is_ok()
                        {
                            dxr_1_1 = opts5.RaytracingTier.0 >= D3D12_RAYTRACING_TIER_1_1.0;
                        }

                        let mut opts7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
                        if dev
                            .CheckFeatureSupport(
                                D3D12_FEATURE_D3D12_OPTIONS7,
                                (&mut opts7 as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS7).cast(),
                                std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS7>() as u32,
                            )
                            .is_ok()
                        {
                            mesh_shaders = opts7.MeshShaderTier.0 >= D3D12_MESH_SHADER_TIER_1.0;
                        }

                        let mut opts16 = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
                        if dev
                            .CheckFeatureSupport(
                                D3D12_FEATURE_D3D12_OPTIONS16,
                                (&mut opts16 as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS16).cast(),
                                std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS16>() as u32,
                            )
                            .is_ok()
                        {
                            rebar_gpu_upload = opts16.GPUUploadHeapSupported.as_bool();
                        }
                    }
                }
            }
        }
    }

    let (os_version, driver_version) = read_os_and_driver();
    let recommended_mode = if !dxr_1_1 && vram_mb <= 6500 {
        "GTX 6 GB NO-RT".to_string()
    } else if !dxr_1_1 {
        "NO-RT Optimized".to_string()
    } else if vram_mb <= 6500 {
        "RTX 6 GB Compact".to_string()
    } else {
        "RTX / DXR 1.1 Native".to_string()
    };

    HardwareInfo {
        gpu_name,
        vram_mb,
        vendor,
        driver_version,
        os_version,
        dxr_1_1,
        mesh_shaders,
        rebar_gpu_upload,
        recommended_mode,
        cpu_threads,
        ram_gb,
    }
}

#[cfg(not(windows))]
pub fn detect_hardware() -> HardwareInfo {
    HardwareInfo {
        gpu_name: "Unsupported OS".into(),
        vram_mb: 0,
        vendor: "Unknown".into(),
        driver_version: "-".into(),
        os_version: "-".into(),
        dxr_1_1: false,
        mesh_shaders: false,
        rebar_gpu_upload: false,
        recommended_mode: "Unknown".into(),
        cpu_threads: 4,
        ram_gb: 0,
    }
}
