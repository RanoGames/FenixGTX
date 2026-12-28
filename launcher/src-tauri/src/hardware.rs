use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub gpu_name: String,
    pub vram_mb: u64,
    pub vendor: String,
    pub driver_version: String,
    pub os_version: String,
    pub fl12: bool,
    pub sm66: bool,
    pub binding: u32,
    pub tiled: u32,
    pub barriers: bool,
    pub dxr_1_1: bool,
    pub mesh_shaders: bool,
    pub rebar_gpu_upload: bool,
    pub recommended_mode: String,
    pub cpu_threads: usize,
    pub ram_gb: u64,
}

fn os_version() -> String {
    use windows::{core::w, Win32::System::Registry::*};
    let mut buf = [0u16; 64];
    let mut size = 128;
    unsafe {
        let _ = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        );
    }
    let build = String::from_utf16_lossy(&buf)
        .trim_matches('\0')
        .parse::<u32>()
        .unwrap_or_default();
    format!(
        "Windows {} · {build}",
        if build >= 22000 { "11" } else { "10" }
    )
}
pub fn adapter() -> Option<windows::Win32::Graphics::Dxgi::IDXGIAdapter1> {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
        (0..16)
            .map_while(|i| {
                factory
                    .EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                        i,
                        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                    )
                    .ok()
            })
            .filter_map(|a| {
                let d = a.GetDesc1().ok()?;
                (d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 | DXGI_ADAPTER_FLAG_REMOTE.0) as u32 == 0)
                    .then_some((a, d.DedicatedVideoMemory))
            })
            .max_by_key(|(_, vram)| *vram)
            .map(|(a, _)| a)
    }
}
#[cfg(windows)]
pub fn detect_hardware() -> HardwareInfo {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::*;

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

    let (mut fl12, mut sm66, mut binding, mut tiled, mut barriers) = (false, false, 0, 0, false);
    let mut driver_version = "—".to_string();
    unsafe {
        if let Some(adapter) = adapter() {
            use windows::core::Interface;
            if let Ok(v) =
                adapter.CheckInterfaceSupport(&windows::Win32::Graphics::Dxgi::IDXGIDevice::IID)
            {
                driver_version = format!(
                    "{}.{}.{}.{}",
                    v >> 48,
                    (v >> 32) & 65535,
                    (v >> 16) & 65535,
                    v & 65535
                );
            }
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
                    fl12 = true;
                    macro_rules! supports {
                        ($kind:expr,$data:ident,$t:ty) => {
                            dev.CheckFeatureSupport(
                                $kind,
                                (&mut $data as *mut $t).cast(),
                                std::mem::size_of::<$t>() as u32,
                            )
                            .is_ok()
                        };
                    }
                    let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL {
                        HighestShaderModel: D3D_SHADER_MODEL_6_6,
                    };
                    sm66 = supports!(
                        D3D12_FEATURE_SHADER_MODEL,
                        sm,
                        D3D12_FEATURE_DATA_SHADER_MODEL
                    ) && sm.HighestShaderModel.0 >= D3D_SHADER_MODEL_6_6.0;
                    let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS::default();
                    if supports!(
                        D3D12_FEATURE_D3D12_OPTIONS,
                        o,
                        D3D12_FEATURE_DATA_D3D12_OPTIONS
                    ) {
                        binding = o.ResourceBindingTier.0 as u32;
                        tiled = o.TiledResourcesTier.0 as u32;
                    }
                    let mut b = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
                    barriers = supports!(
                        D3D12_FEATURE_D3D12_OPTIONS12,
                        b,
                        D3D12_FEATURE_DATA_D3D12_OPTIONS12
                    ) && b.EnhancedBarriersSupported.as_bool();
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
    let os_version = os_version();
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
        fl12,
        sm66,
        binding,
        tiled,
        barriers,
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
        fl12: false,
        sm66: false,
        binding: 0,
        tiled: 0,
        barriers: false,
        dxr_1_1: false,
        mesh_shaders: false,
        rebar_gpu_upload: false,
        recommended_mode: "Unknown".into(),
        cpu_threads: 4,
        ram_gb: 0,
    }
}
