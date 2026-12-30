use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const TITLE_ID: &str = "7952987A";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ADDON_ULTIMATE_ID: &str = "9PN4LLBR8RCH";
pub const ADDON_VICE_CITY_ID: &str = "9PLVSSH8849X";
pub const DEFAULT_STREAM_BUDGET_MB: &str = "1500";
pub const DEFAULT_PC_CONTROLS: &str = "darner";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub game_exe: String,
    pub console: String,
    pub language: String,
    pub update_channel: String,
    pub keep_rt_hits: bool,
    pub skip_preload: bool,
    pub xess_model: String,
    pub xess_auto_exposure: String,
    pub stream_budget_mb: String,
    pub pc_controls: String,
    pub installed_core_version: String,
    pub auto_check_updates: bool,
    pub preset_name: String,
    pub overlay: bool,
    pub expanded: bool,
    pub corner: String,
    pub opacity: u8,
    pub addon_ultimate: bool,
    pub addon_vice_city: bool,
    pub smart_boost: bool,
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
            xess_model: "default".to_string(),
            xess_auto_exposure: "auto".to_string(),
            stream_budget_mb: DEFAULT_STREAM_BUDGET_MB.to_string(),
            pc_controls: DEFAULT_PC_CONTROLS.to_string(),
            installed_core_version: String::new(),
            auto_check_updates: true,
            preset_name: "custom".to_string(),
            overlay: false,
            expanded: false,
            corner: "tl".into(),
            opacity: 56,
            addon_ultimate: false,
            addon_vice_city: false,
            smart_boost: false,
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
    pub upscaler_sharpener: String,
    pub mip_bias: String,
    pub frame_generation: String,
    pub frame_generator: String,
    pub reflex: String,
    pub texture_detail: String,
    pub texture_upgrades_a_frame: String,
    pub nvapi_cvv: String,
    pub draw_distance: String,
    pub crowd_density: String,
    pub traffic_density: String,
    pub motion_blur: String,
    pub vignette: String,
    pub depth_of_field: String,
    pub color_filter: String,
    pub filter_strength: String,
    pub vibrance: String,
    pub contrast: String,
    pub post_sharpen: String,
    pub light_glow: String,
    pub reflection_estimate: String,
    pub fog_cap: String,
    pub gamma: String,
    pub sync_interval: String,
    pub first_person: String,
    pub exposure: String,
    pub hud_placement: String,
    pub hud_scale: String,
    pub language: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self::balanced_preset()
    }
}

impl GameSettings {
    pub fn max_fps_preset() -> Self {
        Self {
            resolution: "1920x1080".into(),
            frame_rate: "unlimited".into(),
            upscaler: "fsr".into(),
            upscaler_mode: "performance".into(),
            upscaler_sharpening: "0.2".into(),
            upscaler_sharpener: "nis".into(),
            mip_bias: "auto-soft".into(),
            frame_generation: "2x".into(),
            frame_generator: "fsr".into(),
            reflex: "off".into(),
            texture_detail: "2 levels down".into(),
            texture_upgrades_a_frame: "20".into(),
            nvapi_cvv: "default".into(),
            draw_distance: "30%".into(),
            crowd_density: "10%".into(),
            traffic_density: "10%".into(),
            motion_blur: "off".into(),
            vignette: "off".into(),
            depth_of_field: "off".into(),
            color_filter: "oled".into(),
            filter_strength: "100%".into(),
            vibrance: "0%".into(),
            contrast: "0%".into(),
            post_sharpen: "0%".into(),
            light_glow: "35%".into(),
            reflection_estimate: "off".into(),
            fog_cap: "0.5".into(),
            gamma: "default".into(),
            sync_interval: "default".into(),
            first_person: "off".into(),
            exposure: "default".into(),
            hud_placement: "default".into(),
            hud_scale: "default".into(),
            language: "default".into(),
        }
    }

    pub fn performance_preset() -> Self {
        Self {
            resolution: "1920x1080".into(),
            frame_rate: "unlimited".into(),
            upscaler: "fsr".into(),
            upscaler_mode: "balanced".into(),
            upscaler_sharpening: "0.2".into(),
            upscaler_sharpener: "nis".into(),
            mip_bias: "auto-soft".into(),
            frame_generation: "2x".into(),
            frame_generator: "fsr".into(),
            reflex: "off".into(),
            texture_detail: "1 level down".into(),
            texture_upgrades_a_frame: "40".into(),
            nvapi_cvv: "default".into(),
            draw_distance: "40%".into(),
            crowd_density: "25%".into(),
            traffic_density: "25%".into(),
            motion_blur: "off".into(),
            vignette: "off".into(),
            depth_of_field: "off".into(),
            color_filter: "oled".into(),
            filter_strength: "100%".into(),
            vibrance: "0%".into(),
            contrast: "0%".into(),
            post_sharpen: "0%".into(),
            light_glow: "35%".into(),
            reflection_estimate: "on".into(),
            fog_cap: "0.5".into(),
            gamma: "default".into(),
            sync_interval: "default".into(),
            first_person: "off".into(),
            exposure: "default".into(),
            hud_placement: "default".into(),
            hud_scale: "default".into(),
            language: "default".into(),
        }
    }

    pub fn balanced_preset() -> Self {
        Self {
            resolution: "1920x1080".into(),
            frame_rate: "unlimited".into(),
            upscaler: "xess".into(),
            upscaler_mode: "balanced".into(),
            upscaler_sharpening: "0.2".into(),
            upscaler_sharpener: "nis".into(),
            mip_bias: "auto-soft".into(),
            frame_generation: "2x".into(),
            frame_generator: "xess".into(),
            reflex: "off".into(),
            texture_detail: "1 level down".into(),
            texture_upgrades_a_frame: "80".into(),
            nvapi_cvv: "default".into(),
            draw_distance: "50%".into(),
            crowd_density: "40%".into(),
            traffic_density: "40%".into(),
            motion_blur: "off".into(),
            vignette: "off".into(),
            depth_of_field: "off".into(),
            color_filter: "oled".into(),
            filter_strength: "100%".into(),
            vibrance: "0%".into(),
            contrast: "0%".into(),
            post_sharpen: "0%".into(),
            light_glow: "35%".into(),
            reflection_estimate: "on".into(),
            fog_cap: "0.5".into(),
            gamma: "default".into(),
            sync_interval: "default".into(),
            first_person: "off".into(),
            exposure: "default".into(),
            hud_placement: "default".into(),
            hud_scale: "default".into(),
            language: "default".into(),
        }
    }

    pub fn quality_preset() -> Self {
        Self {
            resolution: "1920x1080".into(),
            frame_rate: "unlimited".into(),
            upscaler: "xess".into(),
            upscaler_mode: "quality".into(),
            upscaler_sharpening: "0.2".into(),
            upscaler_sharpener: "nis".into(),
            mip_bias: "auto-soft".into(),
            frame_generation: "off".into(),
            frame_generator: "fsr".into(),
            reflex: "on".into(),
            texture_detail: "full".into(),
            texture_upgrades_a_frame: "80".into(),
            nvapi_cvv: "default".into(),
            draw_distance: "80%".into(),
            crowd_density: "75%".into(),
            traffic_density: "75%".into(),
            motion_blur: "off".into(),
            vignette: "off".into(),
            depth_of_field: "on".into(),
            color_filter: "oled".into(),
            filter_strength: "100%".into(),
            vibrance: "0%".into(),
            contrast: "0%".into(),
            post_sharpen: "0%".into(),
            light_glow: "35%".into(),
            reflection_estimate: "on".into(),
            fog_cap: "0.5".into(),
            gamma: "default".into(),
            sync_interval: "default".into(),
            first_person: "off".into(),
            exposure: "default".into(),
            hud_placement: "default".into(),
            hud_scale: "default".into(),
            language: "default".into(),
        }
    }

    pub fn to_kv_map(&self) -> Vec<(&'static str, &str)> {
        vec![
            ("language", &self.language),
            ("resolution", &self.resolution),
            ("frame_rate", &self.frame_rate),
            ("upscaler", &self.upscaler),
            ("upscaler_mode", &self.upscaler_mode),
            ("upscaler_sharpening", &self.upscaler_sharpening),
            ("upscaler_sharpener", &self.upscaler_sharpener),
            ("mip_bias", &self.mip_bias),
            ("frame_generation", &self.frame_generation),
            ("frame_generator", &self.frame_generator),
            ("reflex", &self.reflex),
            ("texture_detail", &self.texture_detail),
            ("texture_upgrades_a_frame", &self.texture_upgrades_a_frame),
            ("nvapi_cvv", &self.nvapi_cvv),
            ("first_person", &self.first_person),
            ("exposure", &self.exposure),
            ("color_filter", &self.color_filter),
            ("filter_strength", &self.filter_strength),
            ("vibrance", &self.vibrance),
            ("contrast", &self.contrast),
            ("post_sharpen", &self.post_sharpen),
            ("light_glow", &self.light_glow),
            ("reflection_estimate", &self.reflection_estimate),
            ("fog_cap", &self.fog_cap),
            ("hud_placement", &self.hud_placement),
            ("hud_scale", &self.hud_scale),
            ("crowd_density", &self.crowd_density),
            ("traffic_density", &self.traffic_density),
            ("draw_distance", &self.draw_distance),
            ("motion_blur", &self.motion_blur),
            ("vignette", &self.vignette),
            ("depth_of_field", &self.depth_of_field),
            ("gamma", &self.gamma),
            ("sync_interval", &self.sync_interval),
        ]
    }
}

pub fn base_dir() -> PathBuf {
    let raw = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    if let Ok(canon) = fs::canonicalize(&raw) {
        let s = canon.to_string_lossy();
        return s.strip_prefix(r"\\?\").map_or(canon.clone(), PathBuf::from);
    }
    raw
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
    if let Some(parent) = root.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            for entry in rd.flatten() {
                let candidate = entry.path().join("game_scarlett_master.exe");
                if candidate.is_file() {
                    if let Ok(canon) = fs::canonicalize(&candidate) {
                        let s = canon.to_string_lossy().to_string();
                        return Some(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
                    }
                    return Some(candidate.to_string_lossy().to_string());
                }
            }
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
        return GameSettings::performance_preset();
    };
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
            || line.starts_with('[')
        {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let mut out = GameSettings::performance_preset();
    let get = |k: &str| map.get(k).cloned();
    if let Some(v) = get("resolution") {
        out.resolution = v;
    }
    if let Some(v) = get("frame_rate") {
        out.frame_rate = v;
    }
    if let Some(v) = get("upscaler") {
        out.upscaler = v;
    }
    if let Some(v) = get("upscaler_mode") {
        out.upscaler_mode = v;
    }
    if let Some(v) = get("upscaler_sharpening") {
        out.upscaler_sharpening = v;
    }
    if let Some(v) = get("upscaler_sharpener") {
        out.upscaler_sharpener = v;
    }
    if let Some(v) = get("mip_bias") {
        out.mip_bias = v;
    }
    if let Some(v) = get("frame_generation") {
        out.frame_generation = v;
    }
    if let Some(v) = get("frame_generator") {
        out.frame_generator = v;
    }
    if let Some(v) = get("reflex") {
        out.reflex = v;
    }
    if let Some(v) = get("texture_detail") {
        out.texture_detail = v;
    }
    if let Some(v) = get("texture_upgrades_a_frame") {
        out.texture_upgrades_a_frame = v;
    }
    if let Some(v) = get("nvapi_cvv") {
        out.nvapi_cvv = v;
    }
    if let Some(v) = get("draw_distance") {
        out.draw_distance = v;
    }
    if let Some(v) = get("crowd_density") {
        out.crowd_density = v;
    }
    if let Some(v) = get("traffic_density") {
        out.traffic_density = v;
    }
    if let Some(v) = get("motion_blur") {
        out.motion_blur = v;
    }
    if let Some(v) = get("vignette") {
        out.vignette = v;
    }
    if let Some(v) = get("depth_of_field") {
        out.depth_of_field = v;
    }
    if let Some(v) = get("color_filter") {
        out.color_filter = v;
    }
    if let Some(v) = get("filter_strength") {
        out.filter_strength = v;
    }
    if let Some(v) = get("vibrance") {
        out.vibrance = v;
    }
    if let Some(v) = get("contrast") {
        out.contrast = v;
    }
    if let Some(v) = get("post_sharpen") {
        out.post_sharpen = v;
    }
    if let Some(v) = get("light_glow") {
        out.light_glow = v;
    }
    if let Some(v) = get("reflection_estimate") {
        out.reflection_estimate = v;
    }
    if let Some(v) = get("fog_cap") {
        out.fog_cap = v;
    }
    if let Some(v) = get("gamma") {
        out.gamma = v;
    }
    if let Some(v) = get("sync_interval") {
        out.sync_interval = v;
    }
    if let Some(v) = get("first_person") {
        out.first_person = v;
    }
    if let Some(v) = get("exposure") {
        out.exposure = v;
    }
    if let Some(v) = get("hud_placement") {
        out.hud_placement = v;
    }
    if let Some(v) = get("hud_scale") {
        out.hud_scale = v;
    }
    if let Some(v) = get("language") {
        out.language = v;
    }
    out
}

pub fn save_game_settings(root: &Path, settings: &GameSettings) -> Result<(), String> {
    let path = settings_ini_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let kv = settings.to_kv_map();
    let kv_map: HashMap<&str, &str> = kv.iter().copied().collect();

    if !path.is_file() {
        let mut out = String::from("; Fenix GTX settings for Shesterochka (managed by Fenix GTX Launcher)\r\n\r\n[picture]\r\n");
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_config_and_f1() {
        let root = tempfile::tempdir().unwrap();
        let p = settings_ini_path(root.path());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(
            &p,
            "[picture]\nupscaler = xess\n[menu]\nperf_overlay = mini\n",
        )
        .unwrap();
        let mut c: LauncherConfig = serde_json::from_str(r#"{"addon_ultimate":true}"#).unwrap();
        assert_eq!(c.opacity, 56);
        assert_eq!(c.stream_budget_mb, "1500");
        assert_eq!(c.pc_controls, "darner");
        assert!(!c.overlay && c.addon_ultimate);
        c.addon_vice_city = true;
        let before = fs::read(&p).unwrap();
        save_launcher_config(root.path(), &c).unwrap();
        assert_eq!(before, fs::read(&p).unwrap());
    }
    #[test]
    fn balanced() {
        let s = GameSettings::balanced_preset();
        assert_eq!(
            (
                s.upscaler.as_str(),
                s.upscaler_mode.as_str(),
                s.frame_generator.as_str(),
                s.frame_generation.as_str()
            ),
            ("xess", "balanced", "xess", "2x")
        );
        assert_eq!(
            (
                s.color_filter.as_str(),
                s.light_glow.as_str(),
                s.mip_bias.as_str(),
                s.fog_cap.as_str(),
                s.reflection_estimate.as_str(),
                s.upscaler_sharpener.as_str()
            ),
            ("oled", "35%", "auto-soft", "0.5", "on", "nis")
        );
    }
    #[test]
    fn graphics_visual_settings_roundtrip() {
        let root = tempfile::tempdir().unwrap();
        let mut s = GameSettings::quality_preset();
        s.color_filter = "vice_35mm".into();
        s.filter_strength = "80%".into();
        s.vibrance = "+15%".into();
        s.contrast = "+10%".into();
        s.post_sharpen = "20%".into();
        s.light_glow = "25%".into();
        save_game_settings(root.path(), &s).unwrap();
        let loaded = read_game_settings(root.path());
        assert_eq!(loaded.color_filter, "vice_35mm");
        assert_eq!(loaded.filter_strength, "80%");
        assert_eq!(loaded.vibrance, "+15%");
        assert_eq!(loaded.contrast, "+10%");
        assert_eq!(loaded.post_sharpen, "20%");
        assert_eq!(loaded.light_glow, "25%");
        assert_eq!(loaded.texture_upgrades_a_frame, "80");
        assert_eq!(loaded.fog_cap, "0.5");
        assert_eq!(loaded.reflection_estimate, "on");
    }
}
