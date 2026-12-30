#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boost;
mod checks;
mod elevate;
mod hardware;
mod logscan;
mod native;
mod optiscaler;
mod overlay;
mod pagefile;
mod redact;
mod report;
mod saves;
mod selfupdate;
mod settings;
mod updater;

use hardware::HardwareInfo;
use serde::Serialize;
use settings::{
    base_dir, load_launcher_config, read_game_settings, save_game_settings, save_launcher_config,
    GameSettings, LauncherConfig, LAUNCHER_VERSION, TITLE_ID,
};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, Manager};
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
struct FileEntry {
    name: String,
    size_kb: f64,
    modified_secs: u64,
    is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
struct AppStateSnapshot {
    launcher_version: String,
    github_repo: String,
    base_dir: String,
    config: LauncherConfig,
    game_settings: GameSettings,
    hardware: HardwareInfo,
    checks: checks::Checks,
    runtimes: Vec<RuntimeItem>,
    cache_stats: CacheStats,
    backups: Vec<String>,
    saves: Vec<FileEntry>,
    snapshots: Vec<String>,
    opti: Option<optiscaler::State>,
    mods: Vec<FileEntry>,
    logs: Vec<FileEntry>,
}

fn list_entries(dir: &Path, max: usize) -> Vec<FileEntry> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<FileEntry> = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let name = e.file_name().into_string().ok()?;
            let modified_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            Some(FileEntry {
                name,
                size_kb: ((meta.len() as f64 / 1024.0) * 10.0).round() / 10.0,
                modified_secs,
                is_dir: meta.is_dir(),
            })
        })
        .collect();
    items.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs));
    items.truncate(max);
    items
}

fn compute_cache_stats(root: &Path) -> CacheStats {
    let mb = |p: std::path::PathBuf| {
        fs::metadata(p)
            .map(|m| (m.len() as f64) / (1024.0 * 1024.0))
            .unwrap_or(0.0)
    };
    let kb = |p: std::path::PathBuf| {
        fs::metadata(p)
            .map(|m| (m.len() as f64) / 1024.0)
            .unwrap_or(0.0)
    };
    let logs_count = fs::read_dir(root.join("logs"))
        .map(|rd| rd.filter_map(Result::ok).count())
        .unwrap_or(0);

    CacheStats {
        render_pack_mb: (mb(root.join("native").join("render.pack")) * 10.0).round() / 10.0,
        render_pack_skip_ok: root.join("native").join("render.pack.skip").is_file(),
        pipelines_bin_mb: (mb(root
            .join("cache")
            .join("pipelines")
            .join("pc")
            .join("pipelines.bin"))
            * 10.0)
            .round()
            / 10.0,
        drawn_bin_kb: (kb(root
            .join("cache")
            .join("pipelines")
            .join("pc")
            .join("drawn.bin"))
            * 10.0)
            .round()
            / 10.0,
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
    let saves = list_entries(&root.join("data").join(TITLE_ID).join("saves"), 40);
    let mods = list_entries(&root.join("mods"), 50);
    let logs = list_entries(&root.join("logs"), 25);

    AppStateSnapshot {
        launcher_version: format!("v{LAUNCHER_VERSION}"),
        github_repo: GITHUB_REPO.to_string(),
        base_dir: root.to_string_lossy().to_string(),
        checks: checks::inspect(
            Path::new(&config.game_exe),
            &hardware.vendor,
            &hardware.driver_version,
        ),
        config,
        game_settings,
        hardware,
        runtimes,
        cache_stats,
        backups,
        saves,
        snapshots: saves::list(&root),
        opti: optiscaler::detect(&root),
        mods,
        logs,
    }
}

#[tauri::command]
fn cmd_save_config(config: LauncherConfig) -> Result<(), String> {
    save_launcher_config(&base_dir(), &config)
}

#[tauri::command]
fn cmd_save_game_settings(game_settings: GameSettings) -> Result<(), String> {
    let _lock = native::exclusive(&base_dir())?;
    save_game_settings(&base_dir(), &game_settings)
}

#[tauri::command]
fn cmd_apply_preset(preset: String) -> Result<GameSettings, String> {
    let _lock = native::exclusive(&base_dir())?;
    let root = base_dir();
    let s = match preset.as_str() {
        "max_fps" => GameSettings::max_fps_preset(),
        "performance" => GameSettings::performance_preset(),
        "balanced" => GameSettings::balanced_preset(),
        "quality" => GameSettings::quality_preset(),
        _ => return Err(format!("Unknown preset: {preset}")),
    };
    save_game_settings(&root, &s)?;
    let mut cfg = load_launcher_config(&root);
    cfg.preset_name = preset;
    let _ = save_launcher_config(&root, &cfg);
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
async fn cmd_install_full_update(
    app: AppHandle,
    channel: String,
    force: Option<bool>,
) -> Result<String, String> {
    let _lock = native::exclusive(&base_dir())?;
    let root = base_dir();
    let mut cfg = load_launcher_config(&root);
    let current_core = if root.join("fenix.exe").is_file() {
        cfg.installed_core_version.as_str()
    } else {
        ""
    };
    let rel = fetch_latest_release(&channel, current_core, LAUNCHER_VERSION).await?;
    let force_all = force.unwrap_or(false);
    let mut steps: Vec<String> = Vec::new();

    // 1. Update fenix.exe + drawn.bin (Core) first if newer or missing
    if rel.core_url.is_some()
        && (force_all || rel.core_update_available || !root.join("fenix.exe").is_file())
    {
        let msg = install_core_from_release(&app, &root, &rel, &cfg.installed_core_version).await?;
        cfg.installed_core_version = rel.tag_name.clone();
        save_launcher_config(&root, &cfg)?;
        steps.push(msg);
    }

    // 2. If user had partial XeSS folder (e.g. from v1.1.0 without XeSS-FG / XeLL DLLs), top it up automatically
    let xess_dir = root.join("xess");
    if xess_dir.join("libxess.dll").is_file()
        && (!xess_dir.join("libxess_fg.dll").is_file() || !xess_dir.join("libxell.dll").is_file())
    {
        if let Ok(msg) = install_runtime_by_id(
            &app,
            &root,
            "xess",
            &channel,
            &cfg.installed_core_version,
            LAUNCHER_VERSION,
        )
        .await
        {
            steps.push(msg);
        }
    }

    // 3. Self-update fenix-launcher.exe last (auto-restarts into the new version)
    if rel.launcher_url.is_some() && (force_all || rel.launcher_update_available) {
        return install_launcher_self_update(&app, &root, &rel).await;
    }

    if steps.is_empty() {
        Ok(format!("Fenix GTX {} is already up to date.", rel.tag_name))
    } else {
        Ok(steps.join("\n"))
    }
}

#[tauri::command]
async fn cmd_install_core(app: AppHandle, channel: String) -> Result<String, String> {
    let _lock = native::exclusive(&base_dir())?;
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
    let _lock = native::exclusive(&base_dir())?;
    let root = base_dir();
    let cfg = load_launcher_config(&root);
    let rel = fetch_latest_release(&channel, &cfg.installed_core_version, LAUNCHER_VERSION).await?;
    install_launcher_self_update(&app, &root, &rel).await
}

#[tauri::command]
async fn cmd_install_runtime(
    app: AppHandle,
    id: String,
    channel: String,
) -> Result<String, String> {
    let _lock = native::exclusive(&base_dir())?;
    let root = base_dir();
    let mut cfg = load_launcher_config(&root);
    let msg = install_runtime_by_id(
        &app,
        &root,
        &id,
        &channel,
        &cfg.installed_core_version,
        LAUNCHER_VERSION,
    )
    .await?;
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
    let _lock = native::exclusive(&base_dir())?;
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
        Ok("All recommended runtimes are already verified.".into())
    } else {
        Ok(installed.join("\n"))
    }
}

#[tauri::command]
fn cmd_rollback_core(backup_name: String) -> Result<String, String> {
    let _lock = native::exclusive(&base_dir())?;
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
async fn cmd_launch_game(app: AppHandle) -> Result<String, String> {
    let root = base_dir();
    let cfg = load_launcher_config(&root);
    let fenix = root.join("fenix.exe");
    if !fenix.is_file() {
        return Err("fenix.exe not found — install Fenix GTX Core in SYSTEM -> Runtimes.".into());
    }
    let game_path = Path::new(&cfg.game_exe);
    if cfg.game_exe.is_empty() || !game_path.is_file() {
        return Err("Game path (game_scarlett_master.exe) is not set.".into());
    }
    let checks = checks::inspect(game_path, "", "");
    if !checks.missing.is_empty() {
        return Err(format!(
            "Missing / Не найдены: {}",
            checks.missing.join(", ")
        ));
    }
    let game = fs::canonicalize(game_path).map_err(|e| e.to_string())?;
    let path = game.to_string_lossy();
    let game = path.strip_prefix(r"\\?\").unwrap_or(&path);
    let _ = fs::create_dir_all(root.join("data"));
    let _ = fs::create_dir_all(root.join("cache"));

    let mut cmd = Command::new(&fenix);
    cmd.current_dir(&root)
        .env("DARNER_PERF_OVERLAY", "off")
        .env("DARNER_PC_RENDER_PREPARE", "1")
        .env_remove("DARNER_OWNED")
        .env_remove("DARNER_STREAM_BUDGET_MB")
        .env_remove("DARNER_PC_CONTROLS")
        .env_remove("DARNER_MNK_BINDINGS")
        .args(["run", game, "--console", &cfg.console])
        .env("DARNER_HOME", &root)
        .env("DARNER_DATA_DIR", root.join("data"))
        .env("DARNER_CACHE_DIR", root.join("cache"))
        .env("DARNER_FSR_PATH", root.join("fsr"))
        .env("FENIX_XESS_PATH", root.join("xess"))
        .env("DARNER_XESS_PATH", root.join("xess"))
        .env("DARNER_SDL_PATH", &root);

    if cfg.keep_rt_hits {
        cmd.env("FENIX_RT_HITS_KEEP", "1");
        cmd.env("DARNER_RT_HITS_KEEP", "1");
    }
    // Mandatory 100% pre-play shader compilation: never pass DARNER_PC_RENDER_PREPARE=later
    // so every missing pipeline is compiled before entering the game (0 in-game shader freezes).
    if cfg.xess_model != "default" && !cfg.xess_model.is_empty() {
        cmd.env("FENIX_XESS_MODEL", &cfg.xess_model);
    }
    if cfg.xess_auto_exposure != "auto" && !cfg.xess_auto_exposure.is_empty() {
        cmd.env("FENIX_XESS_AUTOEXPOSURE", &cfg.xess_auto_exposure);
    }
    if let Ok(mb) = cfg.stream_budget_mb.trim().parse::<u64>() {
        if mb > 0 {
            cmd.env("DARNER_STREAM_BUDGET_MB", mb.to_string());
        }
    }

    let pc_controls = match cfg.pc_controls.trim().to_ascii_lowercase().as_str() {
        "truekeys" => "truekeys",
        _ => "darner",
    };
    cmd.env("DARNER_PC_CONTROLS", pc_controls);
    if pc_controls == "darner" {
        cmd.env("DARNER_MNK_BINDINGS", root.join("bindings.ini"));
    }

    let mut owned_addons: Vec<&str> = Vec::new();
    if cfg.addon_ultimate {
        owned_addons.push(settings::ADDON_ULTIMATE_ID);
    }
    if cfg.addon_vice_city {
        owned_addons.push(settings::ADDON_VICE_CITY_ID);
    }
    if !owned_addons.is_empty() {
        cmd.env("DARNER_OWNED", owned_addons.join(","));
    }

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    native::start(app, root, cmd)
}

#[tauri::command]
fn cmd_read_log(name: String) -> Result<String, String> {
    if name.contains(['\\', '/', ':']) {
        return Err("Invalid log filename".into());
    }
    let path = base_dir().join("logs").join(name);
    let mut f = File::open(&path).map_err(|e| e.to_string())?;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::new();
    if len > 120_000 {
        use std::io::Seek;
        let _ = f.seek(std::io::SeekFrom::End(-120_000));
    }
    f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

#[tauri::command]
async fn cmd_run_nv_profile() -> Result<String, String> {
    let code = elevate::run(&base_dir().join("fenix.exe"), "nv-profile --mb 2048")?;
    if code == 0 {
        Ok("NVIDIA · 2048 MiB ✓".into())
    } else {
        Err(format!("nv-profile: {code}"))
    }
}
#[tauri::command]
async fn fix_pagefile(shown: pagefile::PageFile) -> Result<pagefile::State, String> {
    pagefile::fix(shown)
}

#[tauri::command]
async fn cmd_set_tdr_delay(enable: bool) -> Result<u32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let flag = if enable {
        elevate::TDR_SET
    } else {
        elevate::TDR_RESET
    };
    let code = elevate::run(&exe, flag)?;
    if code == 0 {
        Ok(checks::read_tdr_delay())
    } else {
        Err(format!("TdrDelay update failed (code {code})"))
    }
}

#[tauri::command]
fn cmd_run_tool(tool: String) -> Result<String, String> {
    let _lock = native::exclusive(&base_dir())?;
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
            Ok("Compiled pipeline cache cleared (drawn.bin preserved).".into())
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
            let p = root.join("data").join(TITLE_ID).join("saves");
            let _ = fs::create_dir_all(&p);
            p
        }
        "mods" => {
            let p = root.join("mods");
            let _ = fs::create_dir_all(&p);
            p
        }
        "controls" => {
            let cfg = load_launcher_config(&root);
            if cfg.pc_controls.eq_ignore_ascii_case("truekeys") {
                let tk = root.join("truekeys.ini");
                if tk.is_file() { tk } else { root.join("controls.ini") }
            } else {
                let b = root.join("bindings.ini");
                if b.is_file() { b } else { root.join("controls.ini") }
            }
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
    match std::env::args_os().nth(1).as_deref().and_then(|s| s.to_str()) {
        Some(elevate::PAGE_FILE) => std::process::exit(pagefile::apply() as i32),
        Some(elevate::TDR_SET) => std::process::exit(checks::apply_tdr(true) as i32),
        Some(elevate::TDR_RESET) => std::process::exit(checks::apply_tdr(false) as i32),
        _ => {}
    }
    selfupdate::cleanup();
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            overlay::setup(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if native::RUNNING.load(std::sync::atomic::Ordering::Acquire) {
                        api.prevent_close();
                        let _ = window.minimize();
                    } else if let Some(w) = window.get_webview_window("hud") {
                        let _ = w.destroy();
                    }
                }
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            get_state,
            cmd_save_config,
            cmd_save_game_settings,
            cmd_apply_preset,
            cmd_check_updates,
            cmd_install_full_update,
            cmd_install_core,
            cmd_install_launcher_update,
            cmd_install_runtime,
            cmd_install_all_required,
            cmd_rollback_core,
            cmd_launch_game,
            overlay::hud_mode,
            saves::save_action,
            report::create_report,
            optiscaler::set_opti,
            logscan::last_session,
            cmd_read_log,
            cmd_run_nv_profile,
            fix_pagefile,
            cmd_set_tdr_delay,
            cmd_run_tool,
            cmd_open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fenix GTX Launcher");
}
