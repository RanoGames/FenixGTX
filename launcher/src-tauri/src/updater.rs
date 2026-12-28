use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

pub const GITHUB_REPO: &str = "Sagzhan6213/FenixGTX";
const USER_AGENT: &str = concat!("FenixGTX-Launcher/", env!("CARGO_PKG_VERSION"));

const D3D12_NUPKG_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";
const SDL3_ZIP_URL: &str =
    "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip";

const XESS_SDK_URL: &str =
    "https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip";
const XESS_SDK_SHA256: &str = "88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990";

// AMD FSR SDK v2.4.0. Its signed DX12 upscaler exposes both 4.1.2 and 3.1.6.
const AMD_FSR_BASE: &str =
    "https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX";
const AMD_FSR_FILES: &[(&str, &str, &str)] = &[
    (
        "signedbin/amd_fidelityfx_loader_dx12.dll",
        "amd_fidelityfx_loader_dx12.dll",
        "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
    ),
    (
        "signedbin/amd_fidelityfx_upscaler_dx12.dll",
        "amd_fidelityfx_upscaler_dx12.dll",
        "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    ),
    (
        "signedbin/amd_fidelityfx_framegeneration_dx12.dll",
        "amd_fidelityfx_framegeneration_dx12.dll",
        "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
    ),
    (
        "docs/license.md",
        "LICENSE.md",
        "32357259b965d6a8001e9e508ba60eda6034027c5923a7d226ffbaff813c2bfb",
    ),
];

const NV_STREAMLINE_URL: &str =
    "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
const NV_STREAMLINE_SHA256: &str =
    "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b";
const NV_STREAMLINE_ENTRIES: &[(&str, &str)] = &[
    ("bin/x64/sl.interposer.dll", "sl.interposer.dll"),
    ("bin/x64/sl.common.dll", "sl.common.dll"),
    ("bin/x64/sl.dlss.dll", "sl.dlss.dll"),
    ("bin/x64/sl.dlss_g.dll", "sl.dlss_g.dll"),
    ("bin/x64/sl.reflex.dll", "sl.reflex.dll"),
    ("bin/x64/sl.pcl.dll", "sl.pcl.dll"),
    ("bin/x64/nvngx_dlss.dll", "nvngx_dlss.dll"),
    ("bin/x64/nvngx_dlssg.dll", "nvngx_dlssg.dll"),
    ("bin/x64/nvngx_dlssd.dll", "nvngx_dlssd.dll"),
    ("license.txt", "license.txt"),
];

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub task: String,
    pub label: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
    pub speed_mbps: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    prerelease: bool,
    draft: bool,
    published_at: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub prerelease: bool,
    pub published_at: String,
    pub html_url: String,
    pub core_url: Option<String>,
    pub core_size: u64,
    pub launcher_url: Option<String>,
    pub launcher_size: u64,
    pub checksums_url: Option<String>,
    pub core_update_available: bool,
    pub launcher_update_available: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub required: bool,
    pub installed: bool,
    pub detail: String,
    pub missing_hint: String,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn parse_semver(tag: &str) -> Vec<u64> {
    let cleaned = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let base = cleaned.split('-').next().unwrap_or(cleaned);
    base.split('.')
        .filter_map(|p| p.parse::<u64>().ok())
        .collect()
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    if current.trim().is_empty() {
        return true;
    }
    let a = parse_semver(current);
    let b = parse_semver(latest);
    if !a.is_empty() && !b.is_empty() {
        return b > a;
    }
    current.trim().trim_start_matches('v') != latest.trim().trim_start_matches('v')
}

pub async fn fetch_latest_release(
    channel: &str,
    installed_core: &str,
    launcher_ver: &str,
) -> Result<ReleaseInfo, String> {
    let c = client()?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases?per_page=15");
    let resp = c
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub API request failed: {e}"))?;

    if !resp.status().is_success() {
        let code = resp.status();
        return Err(format!("GitHub API returned HTTP {code}"));
    }

    let releases: Vec<GhRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub JSON: {e}"))?;

    let include_beta = channel.eq_ignore_ascii_case("beta");
    let chosen = releases
        .into_iter()
        .find(|r| !r.draft && (include_beta || !r.prerelease))
        .ok_or_else(|| "No published releases found on GitHub yet".to_string())?;

    let find_asset = |pred: &dyn Fn(&str) -> bool| -> (Option<String>, u64) {
        chosen
            .assets
            .iter()
            .find(|a| pred(&a.name.to_ascii_lowercase()))
            .map(|a| (Some(a.browser_download_url.clone()), a.size))
            .unwrap_or((None, 0))
    };

    let (core_url, core_size) = find_asset(&|n| n == "fenix-core.zip");
    let (launcher_url, launcher_size) = find_asset(&|n| n == "fenix-launcher.exe");
    let (checksums_url, _) = find_asset(&|n| n == "sha256sums.txt");

    let core_update_available = is_newer(installed_core, &chosen.tag_name);
    let launcher_update_available = is_newer(launcher_ver, &chosen.tag_name);

    Ok(ReleaseInfo {
        name: chosen.name.unwrap_or_else(|| chosen.tag_name.clone()),
        tag_name: chosen.tag_name,
        body: chosen.body.unwrap_or_default(),
        prerelease: chosen.prerelease,
        published_at: chosen.published_at.unwrap_or_default(),
        html_url: chosen.html_url,
        core_url,
        core_size,
        launcher_url,
        launcher_size,
        checksums_url,
        core_update_available,
        launcher_update_available,
    })
}

async fn download_with_progress(
    app: &AppHandle,
    task: &str,
    label: &str,
    url: &str,
    dest: &Path,
) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let c = client()?;
    let resp = c
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download error ({label}): {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} downloading {label}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut stream = resp.bytes_stream();
    let mut file =
        File::create(dest).map_err(|e| format!("Cannot create {}: {e}", dest.display()))?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let start = std::time::Instant::now();
    let mut last_emit = std::time::Instant::now();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Stream error ({label}): {e}"))?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        hasher.update(&bytes);
        downloaded += bytes.len() as u64;

        if last_emit.elapsed().as_millis() >= 80 || (total > 0 && downloaded >= total) {
            let secs = start.elapsed().as_secs_f64().max(0.05);
            let speed_mbps = (downloaded as f64 / (1024.0 * 1024.0)) / secs;
            let percent = if total > 0 {
                (downloaded as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            let _ = app.emit(
                "download-progress",
                DownloadProgress {
                    task: task.to_string(),
                    label: label.to_string(),
                    downloaded,
                    total,
                    percent,
                    speed_mbps,
                },
            );
            last_emit = std::time::Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(hex::encode(hasher.finalize()))
}

async fn fetch_checksums(url: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(c) = client() else { return map };
    let Ok(resp) = c.get(url).send().await else {
        return map;
    };
    let Ok(text) = resp.text().await else {
        return map;
    };
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[0].len() == 64 {
            let fname = parts[1].trim_start_matches('*').to_ascii_lowercase();
            map.insert(fname, parts[0].to_ascii_lowercase());
        }
    }
    map
}

fn verify_sha256(actual: &str, expected: Option<&String>, filename: &str) -> Result<(), String> {
    {
        let exp = expected.ok_or_else(|| format!("Missing SHA-256 for {filename}"))?;
        if exp.len() != 64 || !actual.eq_ignore_ascii_case(exp) {
            return Err(format!(
                "SHA-256 mismatch for {filename}! Expected {exp}, got {actual}"
            ));
        }
    }
    Ok(())
}

pub async fn install_core_from_release(
    app: &AppHandle,
    root: &Path,
    release: &ReleaseInfo,
    old_version: &str,
) -> Result<String, String> {
    let core_url = release
        .core_url
        .as_deref()
        .ok_or_else(|| "Release does not contain fenix-core.zip".to_string())?;

    let checksums = match &release.checksums_url {
        Some(u) => fetch_checksums(u).await,
        None => HashMap::new(),
    };

    let tmp_dir = root.join(".fenix-tmp");
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let zip_path = tmp_dir.join("fenix-core.zip");

    let actual_sha =
        download_with_progress(app, "core", "fenix-core.zip", core_url, &zip_path).await?;
    verify_sha256(
        &actual_sha,
        checksums.get("fenix-core.zip"),
        "fenix-core.zip",
    )?;

    let current_exe = root.join("fenix.exe");
    if current_exe.is_file() {
        let backups = root.join("backups");
        let _ = fs::create_dir_all(&backups);
        let safe_ver = if old_version.is_empty() {
            "prev"
        } else {
            old_version
        }
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect::<String>();
        let backup_file = backups.join(format!("fenix-{safe_ver}.exe"));
        fs::copy(&current_exe, &backup_file).map_err(|e| format!("Core backup: {e}"))?;
    }

    let file = File::open(&zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(PathBuf::from) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let target = root.join(&rel);
        if rel
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with("cache/pipelines/pc/drawn.bin")
        {
            if let Ok(meta) = fs::metadata(&target) {
                if meta.len() >= entry.size() {
                    continue;
                }
            }
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let part = target.with_extension("fenix_part");
        {
            let mut out = File::create(&part).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
        crate::selfupdate::retry(|| fs::rename(&part, &target))
            .map_err(|e| format!("Cannot update {}: {e}", target.display()))?;
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    Ok(format!(
        "Installed Fenix Core {} (SHA-256 verified)",
        release.tag_name
    ))
}

pub async fn install_launcher_self_update(
    app: &AppHandle,
    root: &Path,
    release: &ReleaseInfo,
) -> Result<String, String> {
    let launcher_url = release
        .launcher_url
        .as_deref()
        .ok_or_else(|| "Release does not contain fenix-launcher.exe".to_string())?;

    let checksums = match &release.checksums_url {
        Some(u) => fetch_checksums(u).await,
        None => HashMap::new(),
    };

    let new_exe = root.join("fenix-launcher.new.exe");
    let actual_sha = download_with_progress(
        app,
        "launcher",
        "fenix-launcher.exe",
        launcher_url,
        &new_exe,
    )
    .await?;
    verify_sha256(
        &actual_sha,
        checksums.get("fenix-launcher.exe"),
        "fenix-launcher.exe",
    )?;

    crate::selfupdate::install(&new_exe)?;
    app.exit(0);
    Ok("Restarting launcher...".to_string())
}

pub fn get_runtime_status(root: &Path, installed_core_ver: &str) -> Vec<RuntimeItem> {
    let fenix_ok = root.join("fenix.exe").is_file();
    let d3d12_ok = root.join("D3D12").join("D3D12Core.dll").is_file();
    let sdl3_ok = root.join("SDL3.dll").is_file();
    let xess_ok = root.join("xess").join("libxess.dll").is_file()
        && root.join("xess").join("libxess_fg.dll").is_file()
        && root.join("xess").join("libxell.dll").is_file();
    let fsr_ok = root
        .join("fsr")
        .join("amd_fidelityfx_loader_dx12.dll")
        .is_file()
        && root
            .join("fsr")
            .join("amd_fidelityfx_upscaler_dx12.dll")
            .is_file()
        && root
            .join("fsr")
            .join("amd_fidelityfx_framegeneration_dx12.dll")
            .is_file();
    let dlss_ok = root.join("dlss").join("nvngx_dlss.dll").is_file()
        || root.join("nvidia-sdk").join("nvngx_dlss.dll").is_file();

    vec![
        RuntimeItem {
            id: "core".into(),
            name: "Fenix GTX Native Core".into(),
            version: if fenix_ok {
                if installed_core_ver.is_empty() { "v1.2.0".into() } else { installed_core_ver.into() }
            } else {
                "v1.2.0".into()
            },
            required: true,
            installed: fenix_ok,
            detail: "fenix.exe (Wave 1+2, native XeSS-SR + XeSS-FG + XeLL, anti-freeze) + drawn.bin.".into(),
            missing_hint: if fenix_ok { String::new() } else { "Missing: fenix.exe".into() },
        },
        RuntimeItem {
            id: "d3d12".into(),
            name: "Direct3D 12 Agility SDK 1.620.2".into(),
            version: "1.620.2".into(),
            required: true,
            installed: d3d12_ok,
            detail: "Microsoft's Direct3D 12 runtime.".into(),
            missing_hint: if d3d12_ok { String::new() } else { "Missing: D3D12/D3D12Core.dll".into() },
        },
        RuntimeItem {
            id: "sdl3".into(),
            name: "SDL3 3.4.20".into(),
            version: "3.4.20".into(),
            required: true,
            installed: sdl3_ok,
            detail: "Window and controller support.".into(),
            missing_hint: if sdl3_ok { String::new() } else { "Missing: SDL3.dll".into() },
        },
        RuntimeItem {
            id: "xess".into(),
            name: "Intel XeSS 3.0.2 (SR + FG + XeLL)".into(),
            version: "3.0.2".into(),
            required: true,
            installed: xess_ok,
            detail: "Artifact-free AI upscaling, XeSS-FG 2x frame generation & XeLL low latency for GTX / AMD / Intel / RTX.".into(),
            missing_hint: if xess_ok { String::new() } else { "Missing: xess/libxess.dll, libxess_fg.dll, libxell.dll".into() },
        },
        RuntimeItem {
            id: "fsr".into(),
            name: "AMD FidelityFX 2.4.0 (FSR 4.1.2 / 3.1.6)".into(),
            version: "4.1.2 / 3.1.6".into(),
            required: true,
            installed: fsr_ok,
            detail: "FSR 4.1.2 on supported GPUs, 3.1.6 fallback.".into(),
            missing_hint: if fsr_ok { String::new() } else { "Missing: fsr/amd_fidelityfx_*.dll".into() },
        },
        RuntimeItem {
            id: "dlss".into(),
            name: "NVIDIA DLSS & Streamline 2.14.16".into(),
            version: "2.14.16".into(),
            required: false,
            installed: dlss_ok,
            detail: "DLSS upscaling, Ray Reconstruction and Frame Gen for GeForce RTX.".into(),
            missing_hint: if dlss_ok { String::new() } else { "Missing: dlss/nvngx_dlss.dll".into() },
        },
    ]
}

pub async fn install_runtime_by_id(
    app: &AppHandle,
    root: &Path,
    id: &str,
    channel: &str,
    installed_core: &str,
    launcher_ver: &str,
) -> Result<String, String> {
    let tmp_dir = root.join(".fenix-tmp");
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

    let result = match id {
        "core" => {
            let rel = fetch_latest_release(channel, installed_core, launcher_ver).await?;
            install_core_from_release(app, root, &rel, installed_core).await
        }
        "xess" => {
            let zip_file = tmp_dir.join("xess_sdk.zip");
            let sha =
                download_with_progress(app, "xess", "Intel XeSS 3.0.2", XESS_SDK_URL, &zip_file)
                    .await?;
            if !sha.eq_ignore_ascii_case(XESS_SDK_SHA256) {
                return Err("SHA-256 mismatch for Intel XeSS 3.0.2 SDK".into());
            }
            let xess_dir = root.join("xess");
            fs::create_dir_all(&xess_dir).map_err(|e| e.to_string())?;
            let mut archive =
                zip::ZipArchive::new(File::open(&zip_file).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let mut found = std::collections::HashSet::new();
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                if entry.is_dir() {
                    continue;
                }
                let lower = entry.name().replace('\\', "/").to_ascii_lowercase();
                let fname = Path::new(&lower)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                if matches!(
                    fname,
                    "libxess.dll" | "libxell.dll" | "libxess_fg.dll" | "license.txt"
                ) && (lower.starts_with("bin/")
                    || lower.contains("/bin/")
                    || fname == "license.txt")
                {
                    let out_name = if fname == "license.txt" {
                        "LICENSE.txt"
                    } else {
                        fname
                    };
                    let mut out =
                        File::create(xess_dir.join(out_name)).map_err(|e| e.to_string())?;
                    io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                    if fname.ends_with(".dll") {
                        found.insert(fname.to_owned());
                    }
                }
            }
            if found.len() != 3 {
                return Err("XeSS DLLs missing inside XeSS_SDK_3.0.2.zip".into());
            }
            Ok("Intel XeSS 3.0.2 installed & verified (SHA-256)".into())
        }
        "fsr" => {
            let fsr_dir = root.join("fsr");
            fs::create_dir_all(&fsr_dir).map_err(|e| e.to_string())?;
            for (rel_url, out_name, expected_sha) in AMD_FSR_FILES {
                let url = format!("{AMD_FSR_BASE}/{rel_url}");
                let dest = tmp_dir.join(out_name);
                let sha = download_with_progress(app, "fsr", out_name, &url, &dest).await?;
                if !sha.eq_ignore_ascii_case(expected_sha) {
                    let _ = fs::remove_file(&dest);
                    return Err(format!("SHA-256 mismatch for {out_name}"));
                }
            }
            for (_, name, _) in AMD_FSR_FILES {
                crate::selfupdate::retry(|| fs::rename(tmp_dir.join(name), fsr_dir.join(name)))
                    .map_err(|e| e.to_string())?;
            }
            Ok("AMD FSR 4.1.2 / 3.1.6 installed & verified (SHA-256)".into())
        }
        "d3d12" => {
            let nupkg = tmp_dir.join("d3d12.nupkg");
            if download_with_progress(
                app,
                "d3d12",
                "D3D12 Agility SDK 1.620.2",
                D3D12_NUPKG_URL,
                &nupkg,
            )
            .await?
                != "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc"
            {
                return Err("SHA-256 mismatch: D3D12".into());
            }
            let d3d_dir = root.join("D3D12");
            fs::create_dir_all(&d3d_dir).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(File::open(&nupkg).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let mut extracted = false;
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                let name = entry.name().replace('\\', "/");
                if name.ends_with("bin/x64/D3D12Core.dll") {
                    let mut out =
                        File::create(d3d_dir.join("D3D12Core.dll")).map_err(|e| e.to_string())?;
                    io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                    extracted = true;
                } else if name.eq_ignore_ascii_case("LICENSE.txt")
                    || name.eq_ignore_ascii_case("LICENSE-CODE.txt")
                {
                    let fname = Path::new(&name).file_name().unwrap();
                    let mut out = File::create(d3d_dir.join(fname)).map_err(|e| e.to_string())?;
                    let _ = io::copy(&mut entry, &mut out);
                }
            }
            if !extracted {
                return Err("D3D12Core.dll not found inside NuGet package".into());
            }
            Ok("Direct3D 12 Agility SDK 1.620.2 installed".into())
        }
        "sdl3" => {
            let zip_file = tmp_dir.join("sdl3.zip");
            if download_with_progress(app, "sdl3", "SDL3 3.4.20", SDL3_ZIP_URL, &zip_file).await?
                != "368bed8b24e44ad9ea372990814f2343fcfb9e468abb7f8f4a3bc146c7304752"
            {
                return Err("SHA-256 mismatch: SDL3".into());
            }
            let mut archive =
                zip::ZipArchive::new(File::open(&zip_file).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let mut extracted = false;
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                if entry.name().ends_with("SDL3.dll") {
                    let mut out = File::create(root.join("SDL3.dll")).map_err(|e| e.to_string())?;
                    io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                    extracted = true;
                    break;
                }
            }
            if !extracted {
                return Err("SDL3.dll not found inside archive".into());
            }
            Ok("SDL3 3.4.20 installed".into())
        }
        "dlss" => {
            let zip_file = tmp_dir.join("streamline.zip");
            let sha = download_with_progress(
                app,
                "dlss",
                "NVIDIA Streamline & DLSS",
                NV_STREAMLINE_URL,
                &zip_file,
            )
            .await?;
            if !sha.eq_ignore_ascii_case(NV_STREAMLINE_SHA256) {
                return Err("SHA-256 mismatch for NVIDIA Streamline SDK".into());
            }
            let dlss_dir = root.join("dlss");
            fs::create_dir_all(&dlss_dir).map_err(|e| e.to_string())?;
            let mut archive =
                zip::ZipArchive::new(File::open(&zip_file).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            for (src_name, dst_name) in NV_STREAMLINE_ENTRIES {
                {
                    let mut entry = archive
                        .by_name(src_name)
                        .map_err(|e| format!("{src_name}: {e}"))?;
                    let mut out =
                        File::create(dlss_dir.join(dst_name)).map_err(|e| e.to_string())?;
                    io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                }
            }
            Ok("NVIDIA DLSS & Streamline 2.14.16 installed & verified".into())
        }
        other => Err(format!("Unknown runtime id: {other}")),
    };

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_launchers_can_upgrade() {
        for tag in ["v1.2.1", "v1.2.2"] {
            assert!(is_newer(tag, env!("CARGO_PKG_VERSION")))
        }
    }
    #[test]
    fn reject_missing_or_wrong_hash() {
        assert!(verify_sha256("abc", None, "core").is_err());
        assert!(verify_sha256("abc", Some(&"def".to_owned()), "core").is_err());
    }
}
