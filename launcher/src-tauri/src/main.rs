#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hardware;
mod settings;
mod updater;

use hardware::HardwareInfo;
use serde::Serialize;
use settings::{
    base_dir, load_launcher_config, read_game_settings, save_game_settings, save_launcher_config,
    GameSettings, LauncherConfig, LAUNCHER_VERSION,
};
use std::fs;
use std::path::Path;
use std::process::Command;
use tauri::AppHandle;
use updater::{
    fetch_latest_release, get_runtime_status, install_core_from_release,
    install_launcher_self_update, install_runtime_by_id, ReleaseInfo, RuntimeItem, GITHUB_REPO,
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
struct CacheStats {
    render_pack_mb: f64,
    render_pack_skip_ok: bool,
    pipelines_bin_mb: f64,
    drawn_bin_kb: f64,
    logs_count: usize,
}

#[derive(Debug, Clone, Serialize)]
struct AppStateSnapshot {
    launcher_version: String,
    github_repo: String,
    base_dir: String,
    config: LauncherConfig,
    game_settings: GameSettings,
    hardware: HardwareInfo,
    runtimes: Vec<RuntimeItem>,
    cache_stats: CacheStats,
    backups: Vec<String>,
}

fn compute_cache_stats(root: &Path) -> CacheStats {
    let mb = |p: std::path::PathBuf| {
        fs::metadata(p).map(|m| (m.len() as f64) / (1024.0 * 1024.0)).unwrap_or(0.0)
    };
    let kb = |p: std::path::PathBuf| {
        fs::metadata(p).map(|m| (m.len() as f64) / 1024.0).unwrap_or(0.0)
    };
    let logs_count = fs::read_dir(root.join("logs"))
        .map(|rd| rd.filter_map(Result::ok).count())
        .unwrap_or(0);

    CacheStats {
        render_pack_mb: (mb(root.join("native").join("render.pack")) * 10.0).round() / 10.0,
        render_pack_skip_ok: root.join("native").join("render.pack.skip").is_file(),
        pipelines_bin_mb: (mb(root.join("cache").join("pipelines").join("pc").join("pipelines.bin")) * 10.0).round() / 10.0,
        drawn_bin_kb: (kb(root.join("cache").join("pipelines").join("pc").join("drawn.bin")) * 10.0).round() / 10.0,
        logs_count,
    }
}

fn list_backups_in(root: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(root.join("backups")) else {
        return Vec::new();
    };
    let mut items: Vec<String> = rd
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".exe"))
        .collect();
    items.sort();
    items.reverse();
    items
}

#[tauri::command]
fn get_state() -> AppStateSnapshot {
    let root = base_dir();
    let config = load_launcher_config(&root);
    let game_settings = read_game_settings(&root);
    let hardware = hardware::detect_hardware();
    let runtimes = get_runtime_status(&root, &config.installed_core_version);
    let cache_stats = compute_cache_stats(&root);
    let backups = list_backups_in(&root);

    AppStateSnapshot {
        launcher_version: format!("v{LAUNCHER_VERSION}"),
        github_repo: GITHUB_REPO.to_string(),
        base_dir: root.to_string_lossy().to_string(),
        config,
        game_settings,
        hardware,
        runtimes,
        cache_stats,
        backups,
    }
}

#[tauri::command]
fn cmd_save_config(config: LauncherConfig) -> Result<(), String> {
    let root = base_dir();
    save_launcher_config(&root, &config)
}

#[tauri::command]
fn cmd_save_game_settings(game_settings: GameSettings) -> Result<(), String> {
    let root = base_dir();
    save_game_settings(&root, &game_settings)
}

#[tauri::command]
fn cmd_apply_preset(preset: String) -> Result<GameSettings, String> {
    let root = base_dir();
    let s = match preset.as_str() {
        "gtx6gb" => GameSettings::gtx_6gb_preset(),
        "high8gb" => GameSettings::high_8gb_preset(),
        "bench" => GameSettings::native_bench_preset(),
        _ => return Err(format!("Unknown preset: {preset}")),
    };
    save_game_settings(&root, &s)?;
    Ok(s)
}

#[tauri::command]
async fn cmd_check_updates(channel: String) -> Result<ReleaseInfo, String> {
    let root = base_dir();
    let cfg = load_launcher_config(&root);
    let current_core = if root.join("fenix.exe").is_file() {
        cfg.installed_core_version.as_str()
    } else {
        ""
    };
    fetch_latest_release(&channel, current_core, LAUNCHER_VERSION).await
}

#[tauri::command]
async fn cmd_install_core(app: AppHandle, channel: String) -> Result<String, String> {
    let root = base_dir();
    let mut cfg = load_launcher_config(&root);
    let rel = fetch_latest_release(&channel, &cfg.installed_core_version, LAUNCHER_VERSION).await?;
    let msg = install_core_from_release(&app, &root, &rel, &cfg.installed_core_version).await?;
    cfg.installed_core_version = rel.tag_name;
    save_launcher_config(&root, &cfg)?;
    Ok(msg)
}

#[tauri::command]
async fn cmd_install_launcher_update(app: AppHandle, channel: String) -> Result<String, String> {
    let root = base_dir();
    let cfg = load_launcher_config(&root);
    let rel = fetch_latest_release(&channel, &cfg.installed_core_version, LAUNCHER_VERSION).await?;
    install_launcher_self_update(&app, &root, &rel).await
}

#[tauri::command]
async fn cmd_install_runtime(app: AppHandle, id: String, channel: String) -> Result<String, String> {
    let root = base_dir();
    let mut cfg = load_launcher_config(&root);
    let msg = install_runtime_by_id(&app, &root, &id, &channel, &cfg.installed_core_version, LAUNCHER_VERSION).await?;
    if id == "core" {
        if let Ok(rel) = fetch_latest_release(&channel, "", LAUNCHER_VERSION).await {
            cfg.installed_core_version = rel.tag_name;
            let _ = save_launcher_config(&root, &cfg);
        }
    }
    Ok(msg)
}

#[tauri::command]
async fn cmd_install_all_required(app: AppHandle, channel: String) -> Result<String, String> {
    let root = base_dir();
    let mut cfg = load_launcher_config(&root);
    let items = get_runtime_status(&root, &cfg.installed_core_version);
    let mut installed = Vec::new();
    for item in items.into_iter().filter(|i| i.required && !i.installed) {
        let msg = install_runtime_by_id(
            &app,
            &root,
            &item.id,
            &channel,
            &cfg.installed_core_version,
            LAUNCHER_VERSION,
        )
        .await?;
        if item.id == "core" {
            if let Ok(rel) = fetch_latest_release(&channel, "", LAUNCHER_VERSION).await {
                cfg.installed_core_version = rel.tag_name;
                let _ = save_launcher_config(&root, &cfg);
            }
        }
        installed.push(msg);
    }
    if installed.is_empty() {
        Ok("All required components are already installed!".into())
    } else {
        Ok(installed.join("\n"))
    }
}

#[tauri::command]
fn cmd_rollback_core(backup_name: String) -> Result<String, String> {
    let root = base_dir();
    if backup_name.contains(['\\', '/', ':']) || !backup_name.ends_with(".exe") {
        return Err("Invalid backup filename".into());
    }
    let src = root.join("backups").join(&backup_name);
    if !src.is_file() {
        return Err(format!("Backup not found: {backup_name}"));
    }
    fs::copy(&src, root.join("fenix.exe")).map_err(|e| format!("Rollback failed: {e}"))?;
    let mut cfg = load_launcher_config(&root);
    let ver = backup_name
        .trim_start_matches("fenix-")
        .trim_end_matches(".exe")
        .to_string();
    cfg.installed_core_version = ver.clone();
    let _ = save_launcher_config(&root, &cfg);
    Ok(format!("Rolled back fenix.exe to {ver}"))
}

#[tauri::command]
fn cmd_launch_game() -> Result<String, String> {
    let root = base_dir();
    let cfg = load_launcher_config(&root);
    let fenix = root.join("fenix.exe");
    if !fenix.is_file() {
        return Err("fenix.exe not found — install Fenix Core in the Runtimes or Updates tab first.".into());
    }
    let game_path = Path::new(&cfg.game_exe);
    if cfg.game_exe.is_empty() || !game_path.is_file() {
        return Err("game_scarlett_master.exe path is not set or invalid.".into());
    }
    let _ = fs::create_dir_all(root.join("data"));
    let _ = fs::create_dir_all(root.join("cache"));

    let mut cmd = Command::new(&fenix);
    cmd.current_dir(&root)
        .args(["run", &cfg.game_exe, "--console", &cfg.console])
        .env("DARNER_HOME", &root)
        .env("DARNER_DATA_DIR", root.join("data"))
        .env("DARNER_CACHE_DIR", root.join("cache"))
        .env("DARNER_FSR_PATH", root.join("fsr"))
        .env("DARNER_SDL_PATH", &root);

    if cfg.keep_rt_hits {
        cmd.env("FENIX_RT_HITS_KEEP", "1");
        cmd.env("DARNER_RT_HITS_KEEP", "1");
    }
    if cfg.skip_preload {
        cmd.env("DARNER_PC_RENDER_PREPARE", "later: launcher");
    }

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn().map_err(|e| format!("Failed to start fenix.exe: {e}"))?;
    Ok(format!("Launched Fenix GTX ({})", cfg.console))
}

#[tauri::command]
fn cmd_run_nv_profile() -> Result<String, String> {
    let root = base_dir();
    let fenix = root.join("fenix.exe");
    if !fenix.is_file() {
        return Err("fenix.exe is not installed yet.".into());
    }
    #[cfg(windows)]
    {
        let script = format!(
            "Start-Process -FilePath '{}' -ArgumentList 'nv-profile --mb 2048' -Verb RunAs -Wait",
            fenix.display().to_string().replace('\'', "''")
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to elevate nv-profile: {e}"))?;
        if status.success() {
            Ok("NVIDIA Shader Heap (2048 MiB) & Prefer Maximum Performance profile applied!".into())
        } else {
            Err("UAC prompt cancelled or nv-profile failed.".into())
        }
    }
    #[cfg(not(windows))]
    Err("Windows only".into())
}

#[tauri::command]
fn cmd_run_tool(tool: String) -> Result<String, String> {
    let root = base_dir();
    let fenix = root.join("fenix.exe");
    match tool.as_str() {
        "clear-shaders" => {
            if !fenix.is_file() {
                return Err("fenix.exe not installed".into());
            }
            let mut cmd = Command::new(&fenix);
            cmd.current_dir(&root)
                .arg("clear-shaders")
                .env("DARNER_HOME", &root)
                .env("DARNER_CACHE_DIR", root.join("cache"));
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| e.to_string())?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            Ok(if text.trim().is_empty() {
                "Old unused shader caches cleared.".into()
            } else {
                text.trim().to_string()
            })
        }
        "zip-logs" => {
            if !fenix.is_file() {
                return Err("fenix.exe not installed".into());
            }
            let mut cmd = Command::new(&fenix);
            cmd.current_dir(&root)
                .arg("zip-logs")
                .env("DARNER_HOME", &root)
                .env("DARNER_DATA_DIR", root.join("data"))
                .env("DARNER_CACHE_DIR", root.join("cache"));
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| e.to_string())?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            Ok(if text.trim().is_empty() {
                "Logs archive created in Fenix folder.".into()
            } else {
                text.trim().to_string()
            })
        }
        "reset-pipelines" => {
            let pc = root.join("cache").join("pipelines").join("pc");
            for f in ["pipelines.bin", "pipelines.list"] {
                let _ = fs::remove_file(pc.join(f));
            }
            if let Ok(rd) = fs::read_dir(&pc) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("finished-") || n.starts_with("ready-") {
                        let _ = fs::remove_file(e.path());
                    }
                }
            }
            let _ = fs::remove_file(root.join("native").join("prepared.txt"));
            Ok("Compiled pipeline cache cleared (drawn.bin preserved for fast re-precompile).".into())
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

#[tauri::command]
fn cmd_open_folder(which: String) -> Result<(), String> {
    let root = base_dir();
    let target = match which.as_str() {
        "root" => root,
        "logs" => {
            let p = root.join("logs");
            let _ = fs::create_dir_all(&p);
            p
        }
        "saves" => {
            let p = root.join("data").join(settings::TITLE_ID).join("saves");
            let _ = fs::create_dir_all(&p);
            p
        }
        "cache" => {
            let p = root.join("cache");
            let _ = fs::create_dir_all(&p);
            p
        }
        _ => root,
    };
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            get_state,
            cmd_save_config,
            cmd_save_game_settings,
            cmd_apply_preset,
            cmd_check_updates,
            cmd_install_core,
            cmd_install_launcher_update,
            cmd_install_runtime,
            cmd_install_all_required,
            cmd_rollback_core,
            cmd_launch_game,
            cmd_run_nv_profile,
            cmd_run_tool,
            cmd_open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fenix GTX Launcher");
}
