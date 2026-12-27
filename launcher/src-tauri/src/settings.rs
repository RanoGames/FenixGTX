use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const TITLE_ID: &str = "7952987A";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub game_exe: String,
    pub console: String,
    pub language: String,
    pub update_channel: String,
    pub keep_rt_hits: bool,
    pub skip_preload: bool,
    pub installed_core_version: String,
    pub auto_check_updates: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            game_exe: String::new(),
            console: "series-s".to_string(),
            language: "ru".to_string(),
            update_channel: "stable".to_string(),
            keep_rt_hits: false,
            skip_preload: false,
            installed_core_version: String::new(),
            auto_check_updates: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameSettings {
    pub resolution: String,
    pub frame_rate: String,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub upscaler_sharpening: String,
    pub frame_generation: String,
    pub frame_generator: String,
    pub reflex: String,
    pub texture_detail: String,
    pub nvapi_cvv: String,
    pub draw_distance: String,
    pub crowd_density: String,
    pub traffic_density: String,
    pub motion_blur: String,
    pub language: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self::gtx_6gb_preset()
    }
}

impl GameSettings {
    pub fn gtx_6gb_preset() -> Self {
        Self {
            resolution: "1920x1080".to_string(),
            frame_rate: "unlimited".to_string(),
            upscaler: "fsr".to_string(),
            upscaler_mode: "balanced".to_string(),
            upscaler_sharpening: "0.2".to_string(),
            frame_generation: "2x".to_string(),
            frame_generator: "fsr".to_string(),
            reflex: "off".to_string(),
            texture_detail: "1 level down".to_string(),
            nvapi_cvv: "default".to_string(),
            draw_distance: "40%".to_string(),
            crowd_density: "25%".to_string(),
            traffic_density: "25%".to_string(),
            motion_blur: "off".to_string(),
            language: "ru".to_string(),
        }
    }

    pub fn high_8gb_preset() -> Self {
        Self {
            resolution: "1920x1080".to_string(),
            frame_rate: "unlimited".to_string(),
            upscaler: "fsr".to_string(),
            upscaler_mode: "quality".to_string(),
            upscaler_sharpening: "0.2".to_string(),
            frame_generation: "2x".to_string(),
            frame_generator: "fsr".to_string(),
            reflex: "on".to_string(),
            texture_detail: "full".to_string(),
            nvapi_cvv: "default".to_string(),
            draw_distance: "80%".to_string(),
            crowd_density: "75%".to_string(),
            traffic_density: "75%".to_string(),
            motion_blur: "off".to_string(),
            language: "ru".to_string(),
        }
    }

    pub fn native_bench_preset() -> Self {
        let mut s = Self::gtx_6gb_preset();
        s.frame_generation = "off".to_string();
        s
    }

    pub fn to_kv_map(&self) -> Vec<(&'static str, &str)> {
        vec![
            ("language", &self.language),
            ("resolution", &self.resolution),
            ("frame_rate", &self.frame_rate),
            ("upscaler", &self.upscaler),
            ("upscaler_mode", &self.upscaler_mode),
            ("upscaler_sharpening", &self.upscaler_sharpening),
            ("frame_generation", &self.frame_generation),
            ("frame_generator", &self.frame_generator),
            ("reflex", &self.reflex),
            ("texture_detail", &self.texture_detail),
            ("nvapi_cvv", &self.nvapi_cvv),
            ("crowd_density", &self.crowd_density),
            ("traffic_density", &self.traffic_density),
            ("draw_distance", &self.draw_distance),
            ("motion_blur", &self.motion_blur),
        ]
    }
}

pub fn base_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path(root: &Path) -> PathBuf {
    root.join("fenix-launcher.json")
}

pub fn settings_ini_path(root: &Path) -> PathBuf {
    root.join("data").join(TITLE_ID).join("settings.ini")
}

pub fn detect_game_exe(root: &Path) -> Option<String> {
    let txt = root.join("game_path.txt");
    if let Ok(content) = fs::read_to_string(&txt) {
        let trimmed = content.trim().trim_matches('"');
        if !trimmed.is_empty() && Path::new(trimmed).is_file() {
            return Some(trimmed.to_string());
        }
    }
    let candidates = [
        root.join("..").join("Grand Theft Auto VI").join("game_scarlett_master.exe"),
        PathBuf::from(r"D:\Games\GTAVI\Grand Theft Auto VI\game_scarlett_master.exe"),
        PathBuf::from(r"C:\Games\GTAVI\Grand Theft Auto VI\game_scarlett_master.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            if let Ok(canon) = fs::canonicalize(&c) {
                let s = canon.to_string_lossy().to_string();
                return Some(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
            }
            return Some(c.to_string_lossy().to_string());
        }
    }
    None
}

pub fn load_launcher_config(root: &Path) -> LauncherConfig {
    let mut cfg: LauncherConfig = fs::read_to_string(config_path(root))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if cfg.game_exe.is_empty() || !Path::new(&cfg.game_exe).is_file() {
        if let Some(found) = detect_game_exe(root) {
            cfg.game_exe = found;
        }
    }
    if cfg.installed_core_version.is_empty() && root.join("fenix.exe").is_file() {
        cfg.installed_core_version = format!("v{}", LAUNCHER_VERSION);
    }
    cfg
}

pub fn save_launcher_config(root: &Path, cfg: &LauncherConfig) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(root), json).map_err(|e| e.to_string())?;
    if !cfg.game_exe.is_empty() {
        let _ = fs::write(root.join("game_path.txt"), format!("{}\r\n", cfg.game_exe));
    }
    Ok(())
}

pub fn read_game_settings(root: &Path) -> GameSettings {
    let path = settings_ini_path(root);
    let Ok(content) = fs::read_to_string(&path) else {
        return GameSettings::gtx_6gb_preset();
    };
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let mut out = GameSettings::gtx_6gb_preset();
    if let Some(v) = map.get("resolution") { out.resolution = v.clone(); }
    if let Some(v) = map.get("frame_rate") { out.frame_rate = v.clone(); }
    if let Some(v) = map.get("upscaler") {
        out.upscaler = if v.eq_ignore_ascii_case("xess") { "fsr".to_string() } else { v.clone() };
    }
    if let Some(v) = map.get("upscaler_mode") { out.upscaler_mode = v.clone(); }
    if let Some(v) = map.get("upscaler_sharpening") { out.upscaler_sharpening = v.clone(); }
    if let Some(v) = map.get("frame_generation") { out.frame_generation = v.clone(); }
    if let Some(v) = map.get("frame_generator") { out.frame_generator = v.clone(); }
    if let Some(v) = map.get("reflex") { out.reflex = v.clone(); }
    if let Some(v) = map.get("texture_detail") { out.texture_detail = v.clone(); }
    if let Some(v) = map.get("nvapi_cvv") { out.nvapi_cvv = v.clone(); }
    if let Some(v) = map.get("draw_distance") { out.draw_distance = v.clone(); }
    if let Some(v) = map.get("crowd_density") { out.crowd_density = v.clone(); }
    if let Some(v) = map.get("traffic_density") { out.traffic_density = v.clone(); }
    if let Some(v) = map.get("motion_blur") { out.motion_blur = v.clone(); }
    if let Some(v) = map.get("language") { out.language = v.clone(); }
    out
}

/// Updates settings.ini in place, preserving comments, sections, and unknown keys.
pub fn save_game_settings(root: &Path, settings: &GameSettings) -> Result<(), String> {
    let path = settings_ini_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let kv = settings.to_kv_map();
    let kv_map: HashMap<&str, &str> = kv.iter().copied().collect();

    if !path.is_file() {
        let mut out = String::from("; Fenix GTX settings for GTA VI (managed by Fenix GTX Launcher)\r\n\r\n[picture]\r\n");
        for (k, v) in &kv {
            out.push_str(&format!("{k} = {v}\r\n"));
        }
        return fs::write(&path, out).map_err(|e| e.to_string());
    }

    let existing = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut written = HashMap::<String, bool>::new();
    let mut lines: Vec<String> = Vec::new();
    let mut in_picture = false;
    let mut insert_idx: Option<usize> = None;

    for raw in existing.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_picture {
                insert_idx = Some(lines.len());
            }
            in_picture = trimmed.eq_ignore_ascii_case("[picture]");
            lines.push(raw.to_string());
            continue;
        }
        if !trimmed.is_empty() && !trimmed.starts_with(';') && !trimmed.starts_with('#') {
            if let Some((k, _)) = trimmed.split_once('=') {
                let key_l = k.trim().to_ascii_lowercase();
                if let Some(&new_val) = kv_map.get(key_l.as_str()) {
                    lines.push(format!("{key_l} = {new_val}"));
                    written.insert(key_l, true);
                    continue;
                }
            }
        }
        lines.push(raw.to_string());
    }

    let missing: Vec<String> = kv
        .iter()
        .filter(|(k, _)| !written.contains_key(*k))
        .map(|(k, v)| format!("{k} = {v}"))
        .collect();

    if !missing.is_empty() {
        if let Some(idx) = insert_idx {
            for (offset, line) in missing.into_iter().enumerate() {
                lines.insert(idx + offset, line);
            }
        } else {
            if !in_picture && !existing.to_ascii_lowercase().contains("[picture]") {
                lines.push(String::new());
                lines.push("[picture]".to_string());
            }
            lines.extend(missing);
        }
    }

    let mut final_text = lines.join("\r\n");
    final_text.push_str("\r\n");
    fs::write(&path, final_text).map_err(|e| e.to_string())
}
