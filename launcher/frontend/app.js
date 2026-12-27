const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const dialogOpen = window.__TAURI__.dialog.open;
const shellOpen = window.__TAURI__.shell.open;

const I18N = {
  ru: {
    "nav.play": "Главная",
    "nav.settings": "Настройки",
    "nav.runtimes": "Рантаймы",
    "nav.updates": "Обновления",
    "nav.tools": "Инструменты",
    "play.eyebrow": "NATIVE WAVE 2 · NO-RT OPTIMIZED ENGINE",
    "play.desc": "Нативный PC-рендер с пропуском 1 013 мёртвых RT-шейдеров, 4-lane mesh weaving, оптимизацией под 6 ГБ VRAM и AMD FSR 3.1.6 Frame Generation без ухудшения графики.",
    "play.console": "Профиль консоли",
    "play.launch": "ЗАПУСТИТЬ ИГРУ",
    "play.installMissing": "Установить Fenix Core и рантаймы",
    "play.gamePath": "Путь к игре (game_scarlett_master.exe)",
    "play.browse": "Обзор",
    "play.skipPreload": "Пропускать окно предкомпиляции шейдеров при старте",
    "play.keepRtHits": "Отладка: не пропускать мёртвые ray-hit шейдеры (FENIX_RT_HITS_KEEP=1)",
    "play.readiness": "Готовность компонентов",
    "play.telemetry": "Диагностика системы и кэша",
    "common.refresh": "Обновить",
    "common.save": "Сохранить",
    "settings.title": "Настройки графики и рендера",
    "settings.sub": "Редактирует data\\7952987A\\settings.ini с сохранением всех комментариев",
    "settings.presetGtx": "🔥 Пресет GTX 6 ГБ",
    "settings.presetBench": "📊 Натив (FG OFF)",
    "settings.presetHigh": "⚡ Высокие (8+ ГБ)",
    "settings.displayGroup": "Экран и апскейлинг",
    "settings.fgVramGroup": "Генерация кадров, VRAM и мир",
    "settings.resolution": "Разрешение",
    "settings.fpsCap": "Лимит FPS",
    "settings.upscaler": "Апскейлер",
    "settings.upscalerMode": "Качество апскейлинга",
    "settings.sharpening": "Резкость FSR/NIS",
    "settings.motionBlur": "Размытие в движении",
    "settings.fg": "Frame Generation",
    "settings.fgBackend": "Генератор кадров",
    "settings.textureDetail": "Детализация текстур (VRAM)",
    "settings.drawDistance": "Дальность прорисовки",
    "settings.crowd": "Плотность пешеходов",
    "settings.traffic": "Плотность трафика",
    "settings.reflex": "NVIDIA Reflex",
    "settings.cvv": "NVAPI CPU-Visible VRAM (ReBAR)",
    "runtimes.title": "Менеджер рантаймов и ядра",
    "runtimes.sub": "Автоматическая загрузка с официальных источников с проверкой SHA-256",
    "runtimes.installAll": "Установить все обязательные",
    "updates.title": "Система обновлений GitHub Releases",
    "updates.check": "Проверить обновления",
    "updates.latestRelease": "Последний релиз на GitHub",
    "updates.installedCore": "Установленное ядро",
    "updates.installedLauncher": "Версия лаунчера",
    "updates.remoteTag": "На GitHub",
    "updates.updateCore": "Скачать / Обновить Fenix Core",
    "updates.updateLauncher": "Обновить fenix-launcher.exe",
    "updates.rollback": "Откат версии (бэкапы)",
    "updates.rollbackHint": "Перед каждым обновлением предыдущий fenix.exe сохраняется автоматически.",
    "updates.changelog": "Список изменений (Changelog)",
    "updates.openGithub": "Открыть на GitHub ↗",
    "tools.title": "Инструменты и диагностика",
    "tools.sub": "Настройка драйвера NVIDIA, обслуживание кэша шейдеров и сбор логов",
    "tools.nvProfileDesc": "Выставляет профиль «Fenix GTX (shader heap)» на 2048 МБ и режим максимальной производительности. Защищает от вылетов 0x887A0005 Device Lost. Потребуются права администратора (UAC).",
    "tools.nvProfileBtn": "Применить nv-profile (2048 МБ)",
    "tools.logsTitle": "Логи и папки",
    "tools.logsDesc": "Быстрый сбор логов и настроек в ZIP-архив для отправки разработчикам или в баг-репорт на GitHub.",
    "tools.zipLogs": "Собрать логи в ZIP",
    "tools.openLogs": "Папка logs\\",
    "tools.openSaves": "Сохранения",
    "tools.openRoot": "Папка Fenix",
    "tools.cacheTitle": "Обслуживание кэша шейдеров",
    "tools.cacheDesc": "Очистка устаревших шейдеров после обновлений (безопасно) или сброс скомпилированных пайплайнов (drawn.bin сохранится).",
    "tools.clearOld": "Очистить старые (clear-shaders)",
    "tools.resetPipelines": "Сбросить pipelines.bin",
    "tools.consoleTitle": "Журнал действий лаунчера",
  },
  en: {
    "nav.play": "Play",
    "nav.settings": "Settings",
    "nav.runtimes": "Runtimes",
    "nav.updates": "Updates",
    "nav.tools": "Tools",
    "play.eyebrow": "NATIVE WAVE 2 · NO-RT OPTIMIZED ENGINE",
    "play.desc": "Native PC renderer with 1,013 dead RT shaders skipped, 4-lane mesh weaving, 6 GB VRAM optimization and AMD FSR 3.1.6 Frame Generation with zero visual downgrade.",
    "play.console": "Console Profile",
    "play.launch": "LAUNCH GAME",
    "play.installMissing": "Install Fenix Core & Runtimes",
    "play.gamePath": "Game Executable (game_scarlett_master.exe)",
    "play.browse": "Browse",
    "play.skipPreload": "Skip shader precompilation window at startup",
    "play.keepRtHits": "Debug: keep dead ray-hit shaders (FENIX_RT_HITS_KEEP=1)",
    "play.readiness": "Component Readiness",
    "play.telemetry": "System & Cache Diagnostics",
    "common.refresh": "Refresh",
    "common.save": "Save",
    "settings.title": "Graphics & Renderer Settings",
    "settings.sub": "Edits data\\7952987A\\settings.ini in place while preserving comments",
    "settings.presetGtx": "🔥 GTX 6 GB Preset",
    "settings.presetBench": "📊 Native (FG OFF)",
    "settings.presetHigh": "⚡ High (8+ GB)",
    "settings.displayGroup": "Display & Upscaling",
    "settings.fgVramGroup": "Frame Gen, VRAM & World",
    "settings.resolution": "Resolution",
    "settings.fpsCap": "FPS Cap",
    "settings.upscaler": "Upscaler",
    "settings.upscalerMode": "Upscaling Quality",
    "settings.sharpening": "FSR/NIS Sharpening",
    "settings.motionBlur": "Motion Blur",
    "settings.fg": "Frame Generation",
    "settings.fgBackend": "Frame Generator",
    "settings.textureDetail": "Texture Detail (VRAM)",
    "settings.drawDistance": "Draw Distance",
    "settings.crowd": "Crowd Density",
    "settings.traffic": "Traffic Density",
    "settings.reflex": "NVIDIA Reflex",
    "settings.cvv": "NVAPI CPU-Visible VRAM (ReBAR)",
    "runtimes.title": "Core & Runtime Manager",
    "runtimes.sub": "Downloads directly from official sources with SHA-256 verification",
    "runtimes.installAll": "Install All Required",
    "updates.title": "GitHub Releases Auto-Updater",
    "updates.check": "Check for Updates",
    "updates.latestRelease": "Latest GitHub Release",
    "updates.installedCore": "Installed Core",
    "updates.installedLauncher": "Launcher Version",
    "updates.remoteTag": "On GitHub",
    "updates.updateCore": "Download / Update Fenix Core",
    "updates.updateLauncher": "Update fenix-launcher.exe",
    "updates.rollback": "Version Rollback (Backups)",
    "updates.rollbackHint": "Previous fenix.exe is backed up automatically before each update.",
    "updates.changelog": "Release Changelog",
    "updates.openGithub": "Open on GitHub ↗",
    "tools.title": "Tools & Diagnostics",
    "tools.sub": "NVIDIA driver profile setup, shader cache maintenance & log bundler",
    "tools.nvProfileDesc": "Sets «Fenix GTX (shader heap)» to 2048 MiB & Prefer Maximum Performance. Prevents 0x887A0005 Device Lost crashes. Requires UAC admin approval.",
    "tools.nvProfileBtn": "Apply nv-profile (2048 MiB)",
    "tools.logsTitle": "Logs & Folders",
    "tools.logsDesc": "Bundle latest logs and settings into a ZIP archive for testers and GitHub bug reports.",
    "tools.zipLogs": "Bundle Logs ZIP",
    "tools.openLogs": "Open logs\\",
    "tools.openSaves": "Saves Folder",
    "tools.openRoot": "Fenix Folder",
    "tools.cacheTitle": "Shader Cache Maintenance",
    "tools.cacheDesc": "Clear obsolete shaders from older versions (safe) or reset compiled pipelines (preserves drawn.bin).",
    "tools.clearOld": "Clear Old Shaders",
    "tools.resetPipelines": "Reset pipelines.bin",
    "tools.consoleTitle": "Launcher Activity Log",
  }
};

let state = null;
let latestRelease = null;
let lang = "ru";
let busy = false;

const $ = (id) => document.getElementById(id);

function logLine(msg) {
  const box = $("consoleBox");
  const ts = new Date().toLocaleTimeString();
  box.textContent += `\n[${ts}] ${msg}`;
  box.scrollTop = box.scrollHeight;
}

let toastTimer = null;
function toast(msg, kind = "ok") {
  const el = $("toast");
  el.textContent = msg;
  el.className = `toast ${kind}`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 4200);
}

function applyLang(l) {
  lang = l === "en" ? "en" : "ru";
  $("langRu").classList.toggle("active", lang === "ru");
  $("langEn").classList.toggle("active", lang === "en");
  const dict = I18N[lang];
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (dict[key]) el.textContent = dict[key];
  });
}

function showProgress(visible, label = "", percent = 0, meta = "") {
  const b = $("progressBanner");
  b.classList.toggle("hidden", !visible);
  if (visible) {
    $("progressLabel").textContent = label;
    $("progressMeta").textContent = meta;
    $("progressFill").style.width = `${Math.min(100, Math.max(0, percent)).toFixed(1)}%`;
  }
}

function renderState() {
  if (!state) return;
  const { config, game_settings: gs, hardware: hw, runtimes, cache_stats: cs, backups } = state;

  $("sidebarVersion").textContent = `${state.launcher_version} · ${config.installed_core_version || "Core —"}`;
  $("verLauncherInstalled").textContent = state.launcher_version;
  $("verCoreInstalled").textContent = config.installed_core_version || (lang === "ru" ? "Не установлено" : "Not installed");
  $("baseDirLabel").textContent = state.base_dir;

  // Game path
  $("inputGameExe").value = config.game_exe || "";
  const pathOk = Boolean(config.game_exe && config.game_exe.toLowerCase().endsWith(".exe"));
  const pill = $("gamePathStatus");
  pill.textContent = pathOk ? (lang === "ru" ? "Найден" : "Ready") : (lang === "ru" ? "Укажите путь" : "Not set");
  pill.className = `status-pill ${pathOk ? "ok" : "warn"}`;

  // Console toggle
  document.querySelectorAll("#consoleToggle button").forEach((b) => {
    b.classList.toggle("active", b.dataset.val === config.console);
  });
  document.querySelectorAll("#channelToggle button").forEach((b) => {
    b.classList.toggle("active", b.dataset.val === config.update_channel);
  });

  $("chkSkipPreload").checked = !!config.skip_preload;
  $("chkKeepRtHits").checked = !!config.keep_rt_hits;

  // Hardware Pills
  const pills = [
    { text: `${hw.gpu_name}`, cls: "fire" },
    { text: `${(hw.vram_mb / 1024).toFixed(1)} GB VRAM`, cls: hw.vram_mb <= 6500 ? "warn" : "good" },
    { text: hw.dxr_1_1 ? "DXR 1.1: ON" : "NO-RT Mode (1013 skipped)", cls: hw.dxr_1_1 ? "good" : "fire" },
    { text: hw.rebar_gpu_upload ? "ReBAR: ON" : "ReBAR: OFF (carry.rs)", cls: hw.rebar_gpu_upload ? "good" : "warn" },
  ];
  $("hwPills").innerHTML = pills.map((p) => `<span class="pill ${p.cls}">${p.text}</span>`).join("");

  // Readiness
  const missingReq = runtimes.filter((r) => r.required && !r.installed);
  $("runtimesBadge").classList.toggle("hidden", missingReq.length === 0);
  $("runtimesBadge").textContent = String(missingReq.length);
  $("btnQuickInstall").classList.toggle("hidden", missingReq.length === 0);

  $("readinessList").innerHTML = runtimes
    .filter((r) => r.required)
    .map(
      (r) => `
      <div class="readiness-row">
        <span>${r.name}</span>
        <span class="status-pill ${r.installed ? "ok" : "bad"}">${
          r.installed ? (lang === "ru" ? "OK" : "OK") : (lang === "ru" ? "Нет" : "Missing")
        }</span>
      </div>`
    )
    .join("");

  // Telemetry grid
  const tItems = [
    { l: "CPU / RAM", v: `${hw.cpu_threads}T · ${hw.ram_gb} GB` },
    { l: "render.pack (v5)", v: cs.render_pack_mb > 0 ? `${cs.render_pack_mb} MB` : "—" },
    { l: "render.pack.skip", v: cs.render_pack_skip_ok ? "1000 RT-hits ✓" : "Auto on 1st run" },
    { l: "pipelines.bin / drawn", v: `${cs.pipelines_bin_mb} MB / ${cs.drawn_bin_kb} KB` },
  ];
  $("telemetryGrid").innerHTML = tItems
    .map((x) => `<div class="stat-box"><span class="label">${x.l}</span><span class="val">${x.v}</span></div>`)
    .join("");

  // Runtimes tab cards
  $("runtimeCards").innerHTML = runtimes
    .map(
      (r) => `
      <div class="runtime-row glass">
        <div class="runtime-info">
          <h4>${r.name} <span class="muted">(${r.version})</span></h4>
          <p>${r.detail}</p>
        </div>
        <div class="runtime-actions">
          <span class="status-pill ${r.installed ? "ok" : r.required ? "bad" : "warn"}">
            ${r.installed ? (lang === "ru" ? "Установлено" : "Installed") : r.required ? (lang === "ru" ? "Требуется" : "Required") : (lang === "ru" ? "Опционально" : "Optional")}
          </span>
          <button class="btn-secondary runtime-btn" data-id="${r.id}">
            ${r.installed ? (lang === "ru" ? "Переустановить" : "Reinstall") : (lang === "ru" ? "Скачать" : "Download")}
          </button>
        </div>
      </div>`
    )
    .join("");

  document.querySelectorAll(".runtime-btn").forEach((btn) => {
    btn.addEventListener("click", () => installRuntime(btn.dataset.id));
  });

  // Settings selects
  const fields = [
    "resolution", "frame_rate", "upscaler", "upscaler_mode", "upscaler_sharpening",
    "frame_generation", "frame_generator", "reflex", "texture_detail", "nvapi_cvv",
    "draw_distance", "crowd_density", "traffic_density", "motion_blur"
  ];
  fields.forEach((f) => {
    const el = $(`s_${f}`);
    if (el && gs[f] !== undefined) el.value = gs[f];
  });

  // Backups
  const bl = $("backupList");
  if (!backups.length) {
    bl.innerHTML = `<div class="muted">${lang === "ru" ? "Бэкапов пока нет" : "No backups yet"}</div>`;
  } else {
    bl.innerHTML = backups
      .map(
        (b) => `
        <div class="backup-row">
          <span>${b}</span>
          <button class="btn-tiny rollback-btn" data-name="${b}">${lang === "ru" ? "Откатить" : "Rollback"}</button>
        </div>`
      )
      .join("");
    document.querySelectorAll(".rollback-btn").forEach((btn) => {
      btn.addEventListener("click", () => rollbackCore(btn.dataset.name));
    });
  }
}

async function refreshState() {
  state = await invoke("get_state");
  applyLang(state.config.language || "ru");
  renderState();
}

async function saveConfigPartial(patch) {
  state.config = { ...state.config, ...patch };
  await invoke("cmd_save_config", { config: state.config });
  renderState();
}

async function checkUpdates(silent = false) {
  try {
    const channel = state?.config?.update_channel || "stable";
    if (!silent) logLine(`Checking GitHub releases (${channel})...`);
    const rel = await invoke("cmd_check_updates", { channel });
    latestRelease = rel;
    $("verRemoteTag").textContent = rel.tag_name + (rel.prerelease ? " (beta)" : "");
    $("changelogBox").textContent = rel.body || `${rel.name} (${rel.tag_name})`;

    const hasUpdate = rel.core_update_available || rel.launcher_update_available;
    $("updatesBadge").classList.toggle("hidden", !hasUpdate);
    const pill = $("updateStatusPill");
    if (hasUpdate) {
      pill.textContent = lang === "ru" ? "Доступно обновление!" : "Update available!";
      pill.className = "status-pill warn";
    } else {
      pill.textContent = lang === "ru" ? "Актуально" : "Up to date";
      pill.className = "status-pill ok";
    }
    $("btnUpdateCore").disabled = !rel.core_url;
    $("btnUpdateLauncher").disabled = !rel.launcher_url;
    if (!silent) {
      toast(hasUpdate ? `GitHub: ${rel.tag_name}` : (lang === "ru" ? "Установлена последняя версия" : "Already up to date"), "ok");
      logLine(`Latest GitHub release: ${rel.tag_name}`);
    }
  } catch (err) {
    $("updateStatusPill").textContent = "Offline / Error";
    $("updateStatusPill").className = "status-pill bad";
    if (!silent) {
      toast(String(err), "error");
      logLine(`Update check error: ${err}`);
    }
  }
}

async function installRuntime(id) {
  if (busy) return;
  busy = true;
  try {
    showProgress(true, `Downloading ${id}...`, 2, "...");
    logLine(`Installing runtime: ${id}`);
    const msg = await invoke("cmd_install_runtime", {
      id,
      channel: state.config.update_channel || "stable",
    });
    logLine(msg);
    toast(msg, "ok");
    await refreshState();
  } catch (err) {
    logLine(`Error (${id}): ${err}`);
    toast(String(err), "error");
  } finally {
    showProgress(false);
    busy = false;
  }
}

async function installAllRequired() {
  if (busy) return;
  busy = true;
  try {
    showProgress(true, "Installing required components...", 3, "...");
    logLine("Installing all missing required components...");
    const msg = await invoke("cmd_install_all_required", {
      channel: state.config.update_channel || "stable",
    });
    logLine(msg);
    toast(lang === "ru" ? "Все обязательные компоненты установлены!" : "All required components installed!", "ok");
    await refreshState();
  } catch (err) {
    logLine(`Install error: ${err}`);
    toast(String(err), "error");
  } finally {
    showProgress(false);
    busy = false;
  }
}

async function rollbackCore(backupName) {
  try {
    const msg = await invoke("cmd_rollback_core", { backupName });
    logLine(msg);
    toast(msg, "ok");
    await refreshState();
  } catch (err) {
    toast(String(err), "error");
  }
}

function wireEvents() {
  // Tabs
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".nav-item").forEach((b) => b.classList.remove("active"));
      document.querySelectorAll(".tab-panel").forEach((p) => p.classList.remove("active"));
      btn.classList.add("active");
      $(`tab-${btn.dataset.tab}`).classList.add("active");
    });
  });

  // Language
  $("langRu").addEventListener("click", () => { applyLang("ru"); saveConfigPartial({ language: "ru" }); });
  $("langEn").addEventListener("click", () => { applyLang("en"); saveConfigPartial({ language: "en" }); });
  $("btnGithub").addEventListener("click", () => shellOpen("https://github.com/Sagzhan6213/FenixGTX"));

  // Console & Channel toggles
  document.querySelectorAll("#consoleToggle button").forEach((b) => {
    b.addEventListener("click", () => saveConfigPartial({ console: b.dataset.val }));
  });
  document.querySelectorAll("#channelToggle button").forEach((b) => {
    b.addEventListener("click", async () => {
      await saveConfigPartial({ update_channel: b.dataset.val });
      checkUpdates(false);
    });
  });

  $("chkSkipPreload").addEventListener("change", (e) => saveConfigPartial({ skip_preload: e.target.checked }));
  $("chkKeepRtHits").addEventListener("change", (e) => saveConfigPartial({ keep_rt_hits: e.target.checked }));
  $("inputGameExe").addEventListener("change", (e) => saveConfigPartial({ game_exe: e.target.value.trim() }));

  $("btnBrowseGame").addEventListener("click", async () => {
    const selected = await dialogOpen({
      multiple: false,
      filters: [{ name: "GTA VI Executable", extensions: ["exe"] }],
    });
    if (selected && typeof selected === "string") {
      await saveConfigPartial({ game_exe: selected });
      toast(lang === "ru" ? "Путь к игре сохранён" : "Game path saved", "ok");
    }
  });

  $("btnRefreshState").addEventListener("click", refreshState);
  $("btnQuickInstall").addEventListener("click", installAllRequired);
  $("btnInstallAllRuntimes").addEventListener("click", installAllRequired);

  $("btnLaunch").addEventListener("click", async () => {
    try {
      const msg = await invoke("cmd_launch_game");
      logLine(msg);
      toast(msg, "ok");
    } catch (err) {
      logLine(`Launch failed: ${err}`);
      toast(String(err), "error");
    }
  });

  // Settings
  document.querySelectorAll(".btn-preset").forEach((b) => {
    b.addEventListener("click", async () => {
      try {
        const gs = await invoke("cmd_apply_preset", { preset: b.dataset.preset });
        state.game_settings = gs;
        renderState();
        toast(lang === "ru" ? "Пресет применён и сохранён!" : "Preset applied & saved!", "ok");
      } catch (err) {
        toast(String(err), "error");
      }
    });
  });

  $("btnSaveSettings").addEventListener("click", async () => {
    try {
      const gs = {
        ...state.game_settings,
        resolution: $("s_resolution").value,
        frame_rate: $("s_frame_rate").value,
        upscaler: $("s_upscaler").value,
        upscaler_mode: $("s_upscaler_mode").value,
        upscaler_sharpening: $("s_upscaler_sharpening").value,
        frame_generation: $("s_frame_generation").value,
        frame_generator: $("s_frame_generator").value,
        reflex: $("s_reflex").value,
        texture_detail: $("s_texture_detail").value,
        nvapi_cvv: $("s_nvapi_cvv").value,
        draw_distance: $("s_draw_distance").value,
        crowd_density: $("s_crowd_density").value,
        traffic_density: $("s_traffic_density").value,
        motion_blur: $("s_motion_blur").value,
        language: lang,
      };
      await invoke("cmd_save_game_settings", { gameSettings: gs });
      state.game_settings = gs;
      toast(lang === "ru" ? "Настройки settings.ini сохранены!" : "settings.ini saved!", "ok");
      logLine("Saved data\\7952987A\\settings.ini");
    } catch (err) {
      toast(String(err), "error");
    }
  });

  // Updates
  $("btnCheckUpdates").addEventListener("click", () => checkUpdates(false));
  $("btnOpenReleasePage").addEventListener("click", () => {
    shellOpen(latestRelease?.html_url || "https://github.com/Sagzhan6213/FenixGTX/releases");
  });

  $("btnUpdateCore").addEventListener("click", async () => {
    if (busy) return;
    busy = true;
    try {
      showProgress(true, "Updating Fenix Core...", 2, "...");
      const msg = await invoke("cmd_install_core", { channel: state.config.update_channel || "stable" });
      logLine(msg);
      toast(msg, "ok");
      await refreshState();
      await checkUpdates(true);
    } catch (err) {
      logLine(`Core update error: ${err}`);
      toast(String(err), "error");
    } finally {
      showProgress(false);
      busy = false;
    }
  });

  $("btnUpdateLauncher").addEventListener("click", async () => {
    if (busy) return;
    busy = true;
    try {
      showProgress(true, "Updating fenix-launcher.exe...", 2, "...");
      const msg = await invoke("cmd_install_launcher_update", { channel: state.config.update_channel || "stable" });
      logLine(msg);
      toast(msg, "ok");
    } catch (err) {
      logLine(`Launcher update error: ${err}`);
      toast(String(err), "error");
    } finally {
      showProgress(false);
      busy = false;
    }
  });

  // Tools
  $("btnNvProfile").addEventListener("click", async () => {
    try {
      logLine("Requesting UAC elevation for fenix.exe nv-profile --mb 2048...");
      const msg = await invoke("cmd_run_nv_profile");
      logLine(msg);
      toast(msg, "ok");
    } catch (err) {
      logLine(`nv-profile: ${err}`);
      toast(String(err), "error");
    }
  });

  $("btnZipLogs").addEventListener("click", async () => {
    try {
      const msg = await invoke("cmd_run_tool", { tool: "zip-logs" });
      logLine(msg);
      toast(msg, "ok");
    } catch (err) {
      toast(String(err), "error");
    }
  });

  $("btnClearShaders").addEventListener("click", async () => {
    try {
      const msg = await invoke("cmd_run_tool", { tool: "clear-shaders" });
      logLine(msg);
      toast(msg, "ok");
      await refreshState();
    } catch (err) {
      toast(String(err), "error");
    }
  });

  $("btnResetPipelines").addEventListener("click", async () => {
    const ok = confirm(
      lang === "ru"
        ? "Сбросить pipelines.bin? (drawn.bin сохранится, на следующем запуске шейдеры перекомпилируются)"
        : "Reset pipelines.bin? (drawn.bin is preserved; shaders will recompile on next launch)"
    );
    if (!ok) return;
    try {
      const msg = await invoke("cmd_run_tool", { tool: "reset-pipelines" });
      logLine(msg);
      toast(msg, "ok");
      await refreshState();
    } catch (err) {
      toast(String(err), "error");
    }
  });

  $("btnOpenLogs").addEventListener("click", () => invoke("cmd_open_folder", { which: "logs" }));
  $("btnOpenSaves").addEventListener("click", () => invoke("cmd_open_folder", { which: "saves" }));
  $("btnOpenRoot").addEventListener("click", () => invoke("cmd_open_folder", { which: "root" }));

  // Live download progress listener
  listen("download-progress", (ev) => {
    const p = ev.payload;
    const dlMb = (p.downloaded / (1024 * 1024)).toFixed(1);
    const totMb = p.total > 0 ? ` / ${(p.total / (1024 * 1024)).toFixed(1)} MB` : " MB";
    const meta = `${p.percent.toFixed(0)}% · ${dlMb}${totMb} · ${p.speed_mbps.toFixed(1)} MB/s`;
    showProgress(true, p.label, p.percent, meta);
  });
}

window.addEventListener("DOMContentLoaded", async () => {
  wireEvents();
  await refreshState();
  if (state?.config?.auto_check_updates) {
    checkUpdates(true);
  }
});
