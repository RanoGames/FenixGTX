const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const dialogOpen = window.__TAURI__.dialog.open;
const shellOpen = window.__TAURI__.shell.open;
const $ = (id) => document.getElementById(id);

const DEFAULTS = {
  resolution: "1920x1080",
  frame_rate: "unlimited",
  upscaler: "fsr",
  upscaler_mode: "balanced",
  upscaler_sharpening: "0.2",
  upscaler_sharpener: "nis",
  mip_bias: "auto-soft",
  frame_generation: "off",
  frame_generator: "fsr",
  reflex: "off",
  texture_detail: "1 level down",
  texture_upgrades_a_frame: "40",
  nvapi_cvv: "default",
  draw_distance: "40%",
  crowd_density: "25%",
  traffic_density: "25%",
  motion_blur: "off",
  vignette: "off",
  depth_of_field: "off",
  color_filter: "oled",
  filter_strength: "100%",
  vibrance: "0%",
  contrast: "0%",
  post_sharpen: "0%",
  light_glow: "35%",
  reflection_estimate: "on",
  fog_cap: "0.5",
  gamma: "default",
  sync_interval: "default",
  first_person: "off",
  exposure: "default",
  hud_placement: "default",
  hud_scale: "default",
  language: "default",
};

const HELP_DB = {
  upscaler: {
    ru: { t: "Апскейлинг", d: "Алгоритм масштабирования кадра: Intel XeSS 3.0.2 (чистый AI-апскейл без артефактов), AMD FSR 4.1.2 / 3.1.6 или NVIDIA DLSS (только RTX).", imp: [["Влияние на FPS", "Сильное (+)"], ["VRAM", "Низкое"]] },
    en: { t: "Upscaling", d: "Super-resolution algorithm: Intel XeSS 3.0.2 (artifact-free AI upscaling), AMD FSR 4.1.2 / 3.1.6, or NVIDIA DLSS (RTX only).", imp: [["Boosts FPS", "A lot"], ["Uses VRAM", "Low"]] }
  },
  upscaler_mode: {
    ru: { t: "Режим апскейлинга", d: "Внутреннее разрешение рендера. Balanced (58% — 1112×624 при 1080p) — лучший баланс чёткости и стабильных 24–25 нативных FPS на GTX 1660.", imp: [["Влияние на FPS", "Высокое"], ["Чёткость", "Оптимальная"]] },
    en: { t: "Upscaling mode", d: "Internal render scale. Balanced (58% = 1112×624 at 1080p) delivers steady 24–25 native FPS on GTX 1660 with crisp detail.", imp: [["FPS impact", "High"], ["Sharpness", "Balanced"]] }
  },
  upscaler_sharpening: {
    ru: { t: "Резкость (RCAS / NIS)", d: "Уровень дополнительной резкости после XeSS/FSR/DLSS. Значение 0.2 убирает мыло без перешарпа.", imp: [["Влияние на FPS", "Минимальное"]] },
    en: { t: "Sharpness", d: "Post-upscale sharpening strength (RCAS/CAS/NIS for XeSS/DLSS, native RCAS for FSR). 0.2 is recommended.", imp: [["FPS impact", "Minimal"]] }
  },
  upscaler_sharpener: {
    ru: { t: "Фильтр резкости (NIS / RCAS / CAS)", d: "NIS (Despeckle) убирает одиночные тёмные/светлые точки апскейлера и ограничивает зернистость в тенях (как в Potato v5.0.10). RCAS — классический фильтр AMD.", imp: [["Влияние на FPS", "Нулевое"], ["Чистота картинки", "NIS = без зерна"]] },
    en: { t: "Sharpening filter (NIS / RCAS / CAS)", d: "NIS (Despeckle) removes lone upscaler dark/bright pixels and clamps crawling shadow grain (from Potato v5.0.10). RCAS/CAS are AMD sharpeners.", imp: [["FPS impact", "Zero"], ["Clarity", "NIS = clean edges"]] }
  },
  mip_bias: {
    ru: { t: "Чёткость текстур (Mip Bias)", d: "Компенсирует замыливание текстур асфальта и зданий при апскейлинге. Auto-Soft даёт резкие текстуры без мерцания и потери FPS.", imp: [["Влияние на FPS", "Нулевое"], ["Детализация", "Высокая"]] },
    en: { t: "Texture LOD bias (Mip Bias)", d: "Prevents blurry road and building textures under upscaling. Auto-Soft keeps textures crisp with zero shimmer or FPS cost.", imp: [["FPS impact", "Zero"], ["Crispness", "High"]] }
  },
  color_filter: {
    ru: { t: "Цветовой фильтр (OLED / Кино)", d: "Цветокоррекция сцены (интерфейс и HUD не затрагиваются!). OLED даёт глубокий чёрный, сочные цвета с защитой оттенков кожи и читаемые ночи.", imp: [["Влияние на FPS", "Нулевое (~0.02 мс)"], ["HUD / интерфейс", "Не искажается"]] },
    en: { t: "Color filter (OLED / Film)", d: "Scene-only color grading (HUD/UI stays untouched). OLED delivers deep blacks, rich skin-protected colors, and readable dark interiors.", imp: [["FPS impact", "Zero (~0.02 ms)"], ["HUD / UI", "Untouched"]] }
  },
  filter_strength: {
    ru: { t: "Сила фильтра", d: "Насколько сильно смешивается выбранный цветовой пресет с исходной картинкой (0%–100%). Меняется на лету в F1.", imp: [["Применение", "Мгновенно (F1)"]] },
    en: { t: "Filter strength", d: "Blend strength of the active color preset (0%–100%). Adjusts live in F1.", imp: [["Applies", "Live in F1"]] }
  },
  vibrance: {
    ru: { t: "Насыщенность (Vibrance)", d: "Усиливает приглушённые цвета с защитой оттенков кожи (-20%..+40%). Не затрагивает HUD.", imp: [["Влияние на FPS", "Нулевое"]] },
    en: { t: "Color vibrance", d: "Boosts muted colors while protecting skin tones (-20%..+40%). Scene only.", imp: [["FPS impact", "Zero"]] }
  },
  contrast: {
    ru: { t: "Киноконтраст (S-кривая)", d: "Мягкая S-кривая контраста для глубины теней и объёма света (-15%..+25%).", imp: [["Влияние на FPS", "Нулевое"]] },
    en: { t: "Filmic contrast", d: "Soft filmic S-curve contrast for deeper blacks and punchier highlights (-15%..+25%).", imp: [["FPS impact", "Zero"]] }
  },
  post_sharpen: {
    ru: { t: "Финальная резкость (CAS-lite)", d: "Лёгкий 5-tap фильтр резкости поверх финальной сцены (до наложения HUD). 0% — выкл.", imp: [["Влияние на FPS", "Минимальное"]] },
    en: { t: "Post sharpen (CAS-lite)", d: "Lightweight 5-tap edge-aware sharpening on the final scene before HUD composite. 0% = off.", imp: [["FPS impact", "Minimal"]] }
  },
  light_glow: {
    ru: { t: "Свечение ламп (Bloom)", d: "Убирает чрезмерный «молочный» засвет от фонарей, фар и клубов. 35% (как в Potato) делает свет чистым и выразительным; 100% — консольный сток.", imp: [["Влияние на FPS", "Нулевое"], ["Рекомендуется", "35%"]] },
    en: { t: "Light glow (Bloom)", d: "Tames overly bright console bloom and lamp glare. 35% (Potato default) keeps headlights and neon crisp instead of washed out; 100% = stock.", imp: [["FPS impact", "Zero"], ["Recommended", "35%"]] }
  },
  reflection_estimate: {
    ru: { t: "Отражения без RT", d: "Строит приближённые цветные отражения окружения на авто, лужах и стёклах на видеокартах без RT (GTX 1660 и др.).", imp: [["Картинка без RT", "Намного живее"], ["Влияние на FPS", "Низкое"]] },
    en: { t: "No-RT reflections", d: "Estimates colored environment reflections on cars, puddles, and glass when ray tracing is off (GTX cards).", imp: [["No-RT visuals", "Much richer"], ["FPS impact", "Low"]] }
  },
  fog_cap: {
    ru: { t: "Ограничение дымки (No-RT)", d: "Убирает белёсый «молочный» туман в помещениях и на улицах при отключённом RT. 0.5 — оптимальный баланс.", imp: [["Чёткость", "Убирает пелену"], ["Рекомендуется", "0.5"]] },
    en: { t: "Fog brightness cap (No-RT)", d: "Prevents washed-out milky indoor haze when ray tracing is off. 0.5 gives crisp interiors.", imp: [["Clarity", "Removes milky haze"], ["Recommended", "0.5"]] }
  },
  texture_upgrades_a_frame: {
    ru: { t: "Подгрузка текстур за кадр", d: "Сколько текстур движок успевает подгрузить за 1 кадр. 40–80 убирает «мыльные» дороги и вывески при быстрой езде (консольный сток — 5).", imp: [["Мыло в движении", "Убирает"], ["Рекомендуется", "40–80"]] },
    en: { t: "Texture upgrades per frame", d: "Max texture mip upgrades per frame. 40–80 eliminates blurry road and sign pop-in while driving fast (stock console = 5).", imp: [["Driving clarity", "Much sharper"], ["Recommended", "40–80"]] }
  },
  vignette: {
    ru: { t: "Виньетка", d: "Затемнение углов экрана. Off делает картинку чище и светлее на краях.", imp: [["Чёткость краёв", "Выше при Off"]] },
    en: { t: "Vignette", d: "Darkened screen corners. Off gives a cleaner, brighter frame.", imp: [["Edge clarity", "Cleaner Off"]] }
  },
  depth_of_field: {
    ru: { t: "Глубина резкости (DoF)", d: "Размытие заднего плана. Off оставляет весь город чётким и экономит GPU.", imp: [["Чёткость дали", "Выше при Off"]] },
    en: { t: "Depth of field", d: "Background camera blur. Off keeps distant city detail crisp and saves GPU time.", imp: [["Distance clarity", "Sharper Off"]] }
  },
  frame_generation: {
    ru: { t: "Генерация кадров (FG)", d: "Удваивает плавность (24–25 → ~48–50 FPS). Требует ~200–300 МБ доп. VRAM.", imp: [["Плавность", "2× (~48–50 FPS)"], ["VRAM", "+250 МБ"]] },
    en: { t: "Frame generation", d: "Inserts generated frames between rendered frames (2× = ~48–50 FPS on GTX 1660). Uses extra VRAM.", imp: [["Smoothness", "2× (~48–50 FPS)"], ["Uses VRAM", "Moderate"]] }
  },
  frame_generator: {
    ru: { t: "Тип генератора кадров", d: "Intel XeSS-FG + XeLL (2× AI-генерация кадров + снижение задержки) и AMD FSR 3.1.6 FG работают на любых SM 6.4+ картах (включая GTX 1660!). DLSS FG — только RTX 40/50.", imp: [["Совместимость", "XeSS-FG & FSR = все GPU"], ["Низкая задержка", "XeLL встроен в XeSS-FG"]] },
    en: { t: "Frame generation type", d: "Intel XeSS-FG + XeLL (2× AI frame generation + low latency) and AMD FSR 3.1.6 FG work on all SM 6.4+ GPUs (including GTX 1660!). DLSS FG requires RTX 40/50.", imp: [["Compatibility", "XeSS-FG & FSR = all GPUs"], ["Low Latency", "XeLL built into XeSS-FG"]] }
  },
  reflex: {
    ru: { t: "NVIDIA Reflex", d: "Снижает задержку ввода, но на GTX 1660 при 24–25 FPS рекомендуется Off для максимально ровного фреймтайма.", imp: [["Задержка ввода", "Снижает"], ["1% Low на GTX", "Лучше с Off"]] },
    en: { t: "NVIDIA Reflex", d: "Reduces input latency. On GTX 1660 SUPER, Off yields the smoothest native frame pacing.", imp: [["Input latency", "Lower"], ["GTX pacing", "Best Off"]] }
  },
  texture_detail: {
    ru: { t: "Качество текстур", d: "1 level down экономит ~1 ГБ VRAM без заметной потери деталей на 1080p — идеально для 6 ГБ видеокарт (остаётся ~1.5 ГБ запаса).", imp: [["Экономия VRAM", "Огромная (~1 ГБ)"], ["Влияние на FPS", "Убирает фризы"]] },
    en: { t: "Texture quality", d: "1 level down (Half) saves ~1 GB VRAM while keeping crisp close-up props — ideal for 6 GB GPUs (~1.5 GB headroom).", imp: [["VRAM saved", "~1.0 GB"], ["Stutter", "Eliminates paging"]] }
  },
  draw_distance: {
    ru: { t: "Дальность прорисовки", d: "Дистанция детализации объектов и травы. 40% даёт отличный вид города и разгружает CPU.", imp: [["Снижает FPS", "Сильно при >70%"]] },
    en: { t: "Draw distance", d: "How far objects and grass keep full detail. 40% keeps the city crisp while lifting CPU-bound lows.", imp: [["Lowers FPS", "A lot above 70%"]] }
  },
  crowd_density: {
    ru: { t: "Плотность пешеходов", d: "Количество NPC на улицах. Снижение разгружает CPU в центре города.", imp: [["Нагрузка CPU", "Средняя"]] },
    en: { t: "Pedestrian density", d: "Number of pedestrians in streets. Lowering eases CPU load in dense city areas.", imp: [["CPU load", "Moderate"]] }
  },
  traffic_density: {
    ru: { t: "Плотность трафика", d: "Количество автомобилей на дорогах. Снижение повышает 1% low в городе.", imp: [["Нагрузка CPU", "Средняя"]] },
    en: { t: "Traffic density", d: "Vehicle density on roads. Lowering improves 1% low stability.", imp: [["CPU load", "Moderate"]] }
  },
  motion_blur: {
    ru: { t: "Размытие в движении", d: "Кинематографическое размытие при повороте камеры. Рекомендуется Off для чёткой картинки.", imp: [["Чёткость", "Выше при Off"]] },
    en: { t: "Motion blur", d: "Camera motion blur. Off is cleaner with temporal upscalers like XeSS/FSR.", imp: [["Clarity", "Cleaner Off"]] }
  },
  resolution: {
    ru: { t: "Разрешение экрана", d: "Итоговое разрешение окна игры и вывода апскейлера.", imp: [["Влияние на FPS", "Высокое"], ["VRAM", "Среднее"]] },
    en: { t: "Resolution", d: "Output window & upscaler target resolution.", imp: [["Lowers FPS", "A lot"], ["Uses VRAM", "Moderate"]] }
  },
  frame_rate: {
    ru: { t: "Лимит FPS", d: "Ограничение частоты кадров. Unlimited снимает все внутренние капы движка.", imp: [["Задержка ввода", "Минимальная при Unlimited"]] },
    en: { t: "Frame rate limit", d: "Engine frame-rate target. Unlimited removes internal caps.", imp: [["Latency", "Lowest Unlimited"]] }
  },
  nvapi_cvv: {
    ru: { t: "NVAPI CPU-Visible VRAM (ReBAR)", d: "Включает прямой доступ CPU к видеопамяти на Turing/Ampere, если в BIOS включён Above 4G Decoding + Resizable BAR.", imp: [["Прирост 1% Low", "При включённом ReBAR"]] },
    en: { t: "NVAPI CPU-Visible VRAM", d: "Enables direct CPU-to-VRAM writes on NVIDIA GPUs when Resizable BAR is enabled in BIOS.", imp: [["1% Low boost", "If ReBAR is ON"]] }
  },
  xess_model: {
    ru: { t: "Нейросеть Intel XeSS", d: "Выбор модели XeSS (FENIX_XESS_MODEL). Auto выбирает оптимальную модель автоматически; Model 1 (KPSS) может быть чуть быстрее на DP4a (GTX 1660).", imp: [["Качество / скорость", "Auto = баланс"]] },
    en: { t: "Intel XeSS network model", d: "Selects XeSS network model (FENIX_XESS_MODEL). Default uses Intel's recommended model; Model 1 can be slightly faster on DP4a.", imp: [["Speed / Quality", "Default = balanced"]] }
  },
  xess_auto_exposure: {
    ru: { t: "Экспозиция Intel XeSS", d: "Автоматически определяет, использовать ли текстуру экспозиции движка или встроенную автоэкспозицию XeSS (убирает мерцание яркости).", imp: [["Стабильность", "Auto = без артефактов"]] },
    en: { t: "Intel XeSS exposure mode", d: "Automatically selects engine exposure texture or XeSS auto-exposure to prevent brightness flicker.", imp: [["Stability", "Auto = artifact-free"]] }
  },
  nv_profile: {
    ru: { t: "NVIDIA Driver Profile (2048 MiB)", d: "Настраивает профиль драйвера «Fenix GTX (shader heap)» на 2048 МБ и режим макс. производительности. Убирает вылеты 0x887A0005 Device Lost.", imp: [["Права", "Требуется UAC"]] },
    en: { t: "NVIDIA Driver Profile", d: "Sets «Fenix GTX (shader heap)» to 2048 MiB & Prefer Maximum Performance. Prevents Device Lost crashes.", imp: [["Requires", "UAC Administrator"]] }
  },
  console: {
    ru: { t: "Профиль консоли", d: "Series S — оптимальный профиль для карт с 6 ГБ VRAM (экономит ~1.2 ГБ памяти и даёт на 25%+ выше FPS). Series X — для 8–12+ ГБ VRAM.", imp: [["VRAM", "Series S = ~3.7 ГБ"]] },
    en: { t: "Console quality", d: "Series S is optimal for 6 GB VRAM GPUs (~3.7 GB used). Series X adds extra detail for 8–12+ GB GPUs.", imp: [["Uses VRAM", "Series S ~3.7 GB"]] }
  },
  addon_ultimate: {
    ru: { t: "Ultimate Edition", d: "Передаёт игре идентификатор дополнения Ultimate Edition (9PN4LLBR8RCH) через DARNER_OWNED при запуске.", imp: [["Store ID", "9PN4LLBR8RCH"], ["Применение", "При запуске игры"]] },
    en: { t: "Ultimate Edition", d: "Passes the Ultimate Edition add-on ID (9PN4LLBR8RCH) to the game via DARNER_OWNED on launch.", imp: [["Store ID", "9PN4LLBR8RCH"], ["Applies", "On game launch"]] }
  },
  addon_vice_city: {
    ru: { t: "Набор Vice City (Vice City Pack)", d: "Передаёт игре идентификатор дополнения Vice City Pack (9PLVSSH8849X) через DARNER_OWNED при запуске.", imp: [["Store ID", "9PLVSSH8849X"], ["Применение", "При запуске игры"]] },
    en: { t: "Vice City Pack", d: "Passes the Vice City Pack add-on ID (9PLVSSH8849X) to the game via DARNER_OWNED on launch.", imp: [["Store ID", "9PLVSSH8849X"], ["Applies", "On game launch"]] }
  },
  stream_budget_mb: {
    ru: { t: "Лимит стриминга (DARNER_STREAM_BUDGET_MB)", d: "Ограничивает объём потоковой памяти мира. 1500 МБ по умолчанию не даёт 6 ГБ видеокартам переполнять VRAM и сливать текстуры в ОЗУ по PCIe при длительной езде и в миссиях. Для карт 8–12+ ГБ можно выбрать 2000 МБ или Auto.", imp: [["Для 6 ГБ GPU", "1500 МБ (убирает просадки)"], ["Применение", "При запуске игры"]] },
    en: { t: "Stream memory budget (DARNER_STREAM_BUDGET_MB)", d: "Caps the game's streamed world memory. Default 1500 MB prevents 6 GB GPUs from overflowing VRAM into system RAM over PCIe during long sessions and missions. For 8–12+ GB GPUs you can pick 2000 MB or Auto.", imp: [["6 GB GPUs", "1500 MB (stops PCIe spill)"], ["Applies", "On game launch"]] }
  },
  pc_controls: {
    ru: { t: "Управление с клавиатуры (VODKA / TrueKeys)", d: "VODKA (по умолчанию): полное управление 1-в-1 как в VODKA (bindings.ini + живое переназначение в F1 → Controls): WASD, Shift/Ctrl бег/присед/наклон байка/тангаж авиации, A/D крен, Q/E рысканье, G шасси, ↑ телефон, ↓ радар, Enter/Backspace в меню, авто-центр камеры в авто. TrueKeys: альтернативный режим truekeys.ini (полёты также переведены на схему VODKA).", imp: [["По умолчанию", "VODKA (1-в-1 + F1)"], ["Авиация", "W/S газ · A/D крен · Q/E хвост · Shift/Ctrl нос · G шасси"]] },
    en: { t: "Keyboard & mouse controls (VODKA / TrueKeys)", d: "VODKA (default): exact 1-to-1 VODKA keyboard & mouse controls (bindings.ini + live F1 → Controls rebinding): WASD, Shift/Ctrl sprint/crouch/bike lean/aircraft pitch, A/D roll, Q/E yaw, G landing gear, Up phone, Down radar, Enter/Backspace menus, vehicle auto-center. TrueKeys: alternative truekeys.ini mode (also updated with VODKA flight bindings).", imp: [["Default", "VODKA (1-to-1 + F1)"], ["Aircraft", "W/S throttle · A/D roll · Q/E yaw · Shift/Ctrl pitch · G gear"]] }
  },
};

const I18N = {
  ru: {
    "top.home":"Главная", "top.settings": "НАСТРОЙКИ", "top.saves": "СОХРАНЕНИЯ", "top.mods": "МОДЫ", "top.system": "СИСТЕМА",
    "sub.graphics": "Графика", "sub.display": "Экран", "sub.controls": "Управление", "sub.game": "Игра",
    "sub.launcher": "Лаунчер", "sub.advanced": "Дополнительно",
    "sub.health": "Состояние", "sub.runtimes": "Рантаймы", "sub.updates": "Обновления", "sub.logs": "Логи",
    "sub.saves": "Файлы сохранений", "sub.mods": "Установленные моды",
    "set.console": "Профиль консоли", "grp.image": "Качество изображения", "grp.color": "Цвет и свет (OLED / Фильтры)", "grp.fg": "Генерация кадров",
    "grp.input": "Задержка ввода", "grp.detail": "Детализация", "grp.effects": "Эффекты",
    "grp.screen": "Экран", "grp.brightness": "Яркость и синхронизация", "grp.controls": "Клавиатура, мышь и TrueKeys",
    "grp.addons": "Дополнительный контент (DLC)", "grp.general": "Общие и камера", "grp.hud": "Интерфейс (HUD)", "grp.launcher": "Лаунчер и путь к игре",
    "grp.xessAdv": "Intel XeSS и рендер", "grp.memory": "Память и драйвер",
    "adv.hint": "Для тонкой настройки и отладки. Значения по умолчанию оптимальны для большинства игроков.",
    "set.gameExe": "Файл игры (game_scarlett_master.exe)", "set.clearOld": "Очистить устаревшие кэши шейдеров",
    "set.resetPipelines": "Сбросить pipelines.bin (drawn.bin сохранится)",
    "btn.browse": "Обзор", "btn.openFile": "Открыть", "btn.run": "Запустить", "btn.reset": "Сбросить",
    "btn.resetSection": "Сбросить раздел", "btn.reloadIni": "Перечитать INI",
    "saves.title": "Сохранения", "saves.backup": "Сделать бэкап (ZIP)", "saves.open": "Открыть папку",
    "mods.title": "Моды", "mods.open": "Открыть папку mods\\",
    "help.title": "Нужна помощь?", "help.desc": "Новости, сборки и помощь в Telegram @fenixgtx или на GitHub Issues.",
    "rt.title": "Рантаймы", "rt.sub": "Официальные библиотеки с проверкой SHA-256",
    "rt.recommended": "Рекомендуется для твоей видеокарты", "rt.optional": "Опционально",
    "upd.title": "Обновления GitHub Releases", "upd.installed": "Установлена версия", "upd.latest": "Последняя на GitHub", "upd.backups": "Откат версии (backups\\)",
    "upd.backupsSub": "Предыдущий fenix.exe сохраняется автоматически перед обновлением.",
    "logs.title": "Логи",
  },
  en: {
    "top.home":"Home", "top.settings": "SETTINGS", "top.saves": "SAVES", "top.mods": "MODS", "top.system": "SYSTEM",
    "sub.graphics": "Graphics", "sub.display": "Display", "sub.controls": "Controls", "sub.game": "Game",
    "sub.launcher": "Launcher", "sub.advanced": "Advanced",
    "sub.health": "Health", "sub.runtimes": "Runtimes", "sub.updates": "Updates", "sub.logs": "Logs",
    "sub.saves": "Save files", "sub.mods": "Installed mods",
    "set.console": "Console quality", "grp.image": "Image quality", "grp.color": "Color & Lighting (OLED / Filters)", "grp.fg": "Frame generation",
    "grp.input": "Input delay", "grp.detail": "Detail", "grp.effects": "Effects",
    "grp.screen": "Screen", "grp.brightness": "Brightness & Sync", "grp.controls": "Keyboard, Mouse & TrueKeys",
    "grp.addons": "Additional Content (DLC)", "grp.general": "General & Camera", "grp.hud": "HUD", "grp.launcher": "Launcher & Game Path",
    "grp.xessAdv": "Intel XeSS & Rendering", "grp.memory": "Memory & Overrides",
    "adv.hint": "For troubleshooting and testing. The defaults are best for most players.",
    "set.gameExe": "Game executable", "set.clearOld": "Clear obsolete shader caches",
    "set.resetPipelines": "Reset compiled pipelines (keeps drawn.bin)",
    "btn.browse": "Browse", "btn.openFile": "Open file", "btn.run": "Run", "btn.reset": "Reset",
    "btn.resetSection": "Reset section", "btn.reloadIni": "Reload INI",
    "saves.title": "Saves", "saves.backup": "Backup saves (ZIP)", "saves.open": "Open Saves Folder",
    "mods.title": "Mods", "mods.open": "Open Mods Folder",
    "help.title": "Need help?", "help.desc": "Updates and support in Telegram @fenixgtx or GitHub Issues. Personal paths are removed.",
    "rt.title": "Runtimes", "rt.sub": "Verified official binaries with SHA-256 checksums",
    "rt.recommended": "Recommended for your GPU", "rt.optional": "Optional",
    "upd.title": "GitHub Releases Updates", "upd.installed": "Installed version", "upd.latest": "Latest on GitHub", "upd.backups": "Version rollback (backups\\)",
    "upd.backupsSub": "Previous fenix.exe is backed up automatically before each update.",
    "logs.title": "Logs",
  }
};

// Settings Schema (builds exact vodka-style steppers, sliders, and toggles)
const SCHEMA = {
  "rows-graphics-image": [
    { key: "upscaler", type: "step", label: { ru: "Апскейлинг", en: "Upscaling" }, opts: [
      { v: "off", l: "Off" }, { v: "fsr", l: "FSR 4.1 / 3.1" }, { v: "xess", l: "XeSS" }, { v: "dlss", l: "DLSS" }
    ]},
    { key: "upscaler_mode", type: "step", label: { ru: "Режим апскейлинга", en: "Upscaling mode" }, opts: [
      { v: "native", l: "Native" }, { v: "ultra quality", l: "Ultra Quality" }, { v: "quality", l: "Quality" },
      { v: "balanced", l: "Balanced" }, { v: "performance", l: "Performance" }, { v: "ultra performance", l: "Ultra Perf" }
    ]},
    { key: "upscaler_sharpening", type: "slider", label: { ru: "Резкость", en: "Sharpness" },
      vals: ["off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"],
      fmt: (v) => v === "off" ? "Off" : v === "0.2" ? "Auto (0.2)" : v
    },
    { key: "upscaler_sharpener", type: "step", label: { ru: "Фильтр резкости", en: "Sharpening filter" }, opts: [
      { v: "nis", l: "NIS (Despeckle)" }, { v: "rcas", l: "AMD RCAS" }, { v: "cas", l: "AMD CAS" }
    ]},
    { key: "mip_bias", type: "step", label: { ru: "Чёткость текстур (Mip Bias)", en: "Texture LOD bias" }, opts: [
      { v: "off", l: "Off" }, { v: "auto-soft", l: "Auto-Soft" }, { v: "auto", l: "Auto" },
      { v: "-0.5", l: "-0.5" }, { v: "-1", l: "-1.0" }, { v: "-1.5", l: "-1.5" }
    ]},
  ],
  "rows-graphics-color": [
    { key: "color_filter", type: "step", label: { ru: "Цветовой фильтр", en: "Color filter" }, opts: [
      { v: "off", l: "Off" }, { v: "oled", l: "OLED" }, { v: "natural_optics", l: "Natural Optics" },
      { v: "vice_35mm", l: "Vice 35mm" }, { v: "golden_coast", l: "Golden Coast" },
      { v: "midnight_800t", l: "Midnight 800T" }, { v: "editorial_400", l: "Editorial 400" },
      { v: "silver_action", l: "Silver Action" }, { v: "noir", l: "Noir" }
    ]},
    { key: "filter_strength", type: "slider", label: { ru: "Сила фильтра", en: "Filter strength" },
      vals: ["0%", "10%", "20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%"] },
    { key: "light_glow", type: "slider", label: { ru: "Свечение ламп (Bloom)", en: "Light glow (bloom)" },
      vals: ["0%", "15%", "25%", "35%", "50%", "75%", "100%"],
      fmt: (v) => v === "35%" ? "35% (Balanced)" : v === "100%" ? "100% (Stock)" : v
    },
    { key: "vibrance", type: "slider", label: { ru: "Насыщенность (Vibrance)", en: "Vibrance" },
      vals: ["-20%", "-10%", "0%", "+5%", "+10%", "+15%", "+20%", "+25%", "+30%", "+40%"] },
    { key: "contrast", type: "slider", label: { ru: "Киноконтраст", en: "Filmic contrast" },
      vals: ["-15%", "-10%", "-5%", "0%", "+5%", "+10%", "+15%", "+20%", "+25%"] },
    { key: "post_sharpen", type: "slider", label: { ru: "Финальная резкость (CAS)", en: "Post sharpen (CAS)" },
      vals: ["0%", "10%", "15%", "20%", "25%", "30%", "40%", "50%"] },
    { key: "reflection_estimate", type: "step", label: { ru: "Отражения без RT", en: "No-RT reflections" }, opts: [
      { v: "off", l: "Off" }, { v: "on", l: "On" }
    ]},
    { key: "fog_cap", type: "step", label: { ru: "Ограничение дымки (No-RT)", en: "Fog brightness cap" }, opts: [
      { v: "0.5", l: "0.5 (Crisp)" }, { v: "0.6", l: "0.6" }, { v: "0.75", l: "0.75" },
      { v: "1", l: "1.0" }, { v: "1.5", l: "1.5" }, { v: "no cap", l: "No cap" }
    ]},
  ],
  "rows-graphics-fg": [
    { key: "frame_generation", type: "step", label: { ru: "Генерация кадров", en: "Frame generation" }, tag: "Heavy VRAM", opts: [
      { v: "off", l: "Off" }, { v: "2x", l: "2×" }, { v: "3x", l: "3×" }, { v: "4x", l: "4×" }
    ]},
    { key: "frame_generator", type: "step", label: { ru: "Тип генерации кадров", en: "Frame generation type" }, opts: [
      { v: "fsr", l: "FSR 3.1" }, { v: "xess", l: "XeSS-FG" }, { v: "dlss", l: "DLSS" }
    ]},
  ],
  "rows-graphics-input": [
    { key: "reflex", type: "step", label: { ru: "NVIDIA Reflex", en: "NVIDIA Reflex" }, opts: [
      { v: "off", l: "Off" }, { v: "on", l: "On" }, { v: "boost", l: "On + Boost" }
    ]},
  ],
  "rows-graphics-detail": [
    { key: "texture_detail", type: "step", label: { ru: "Качество текстур", en: "Texture quality" }, opts: [
      { v: "full", l: "Full" }, { v: "1 level down", l: "Half (6 GB)" }, { v: "2 levels down", l: "Quarter (4 GB)" }
    ]},
    { key: "texture_upgrades_a_frame", type: "step", label: { ru: "Подгрузка текстур/кадр", en: "Texture upgrades/frame" }, opts: [
      { v: "5", l: "5 (Stock)" }, { v: "10", l: "10" }, { v: "20", l: "20" }, { v: "40", l: "40" }, { v: "80", l: "80 (Fast)" }
    ]},
    { key: "draw_distance", type: "slider", label: { ru: "Дальность прорисовки", en: "Draw distance" },
      vals: ["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"] },
    { key: "crowd_density", type: "slider", label: { ru: "Плотность пешеходов", en: "Pedestrian density" },
      vals: ["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"] },
    { key: "traffic_density", type: "slider", label: { ru: "Плотность трафика", en: "Traffic density" },
      vals: ["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"] },
  ],
  "rows-graphics-effects": [
    { key: "motion_blur", type: "step", label: { ru: "Размытие в движении", en: "Motion blur" }, opts: [
      { v: "off", l: "Off" }, { v: "on", l: "On" }
    ]},
    { key: "vignette", type: "step", label: { ru: "Виньетка", en: "Vignette" }, opts: [
      { v: "off", l: "Off" }, { v: "on", l: "On" }
    ]},
    { key: "depth_of_field", type: "step", label: { ru: "Глубина резкости (DoF)", en: "Depth of field" }, opts: [
      { v: "off", l: "Off" }, { v: "on", l: "On" }
    ]},
  ],
  "rows-display-screen": [
    { key: "resolution", type: "step", label: { ru: "Разрешение", en: "Resolution" }, opts: [
      { v: "1280x720", l: "1280×720" }, { v: "1664x936", l: "1664×936" }, { v: "1920x1080", l: "1920×1080" },
      { v: "2560x1440", l: "2560×1440" }, { v: "3440x1440", l: "3440×1440" }, { v: "3840x2160", l: "3840×2160" }
    ]},
    { key: "frame_rate", type: "step", label: { ru: "Лимит FPS", en: "Frame rate limit" }, opts: [
      { v: "unlimited", l: "Unlimited" }, { v: "30", l: "30" }, { v: "40", l: "40" },
      { v: "60", l: "60" }, { v: "120", l: "120" }, { v: "144", l: "144" }
    ]},
  ],
  "rows-display-extra": [
    { key: "sync_interval", type: "step", label: { ru: "Вертикальная синхр. (Sync)", en: "Sync interval" }, opts: [
      { v: "default", l: "Auto" }, { v: "1", l: "1 (VSync)" }, { v: "2", l: "2 (Half)" }
    ]},
    { key: "gamma", type: "step", label: { ru: "Гамма", en: "Gamma" }, opts: [
      { v: "default", l: "Auto (2.40)" }, { v: "12", l: "12" }, { v: "15", l: "15" }, { v: "18", l: "18" }, { v: "20", l: "20" }
    ]},
  ],
  "rows-controls-mode": [
    { cfg: true, key: "pc_controls", type: "step", label: { ru: "Схема клавиатуры и мыши", en: "Keyboard & mouse layout" }, opts: [
      { v: "darner", l: "VODKA (как в VODKA + F1)" }, { v: "truekeys", l: "TrueKeys (truekeys.ini)" }
    ]},
  ],
  "rows-game-addons": [
    { cfg: true, key: "addon_ultimate", type: "toggle", label: { ru: "Ultimate Edition", en: "Ultimate Edition" } },
    { cfg: true, key: "addon_vice_city", type: "toggle", label: { ru: "Набор Vice City (Vice City Pack)", en: "Vice City Pack" } },
  ],
  "rows-game-general": [
    { key: "language", type: "step", label: { ru: "Язык игры", en: "Game language" }, opts: [
      { v: "default", l: "System Default" }, { v: "ru", l: "Русский" }, { v: "en", l: "English" },
      { v: "de", l: "Deutsch" }, { v: "es", l: "Español" }, { v: "fr", l: "Français" }
    ]},
    { key: "first_person", type: "toggle", label: { ru: "Вид от первого лица (F7)", en: "First-person view (F7)" } },
    { key: "exposure", type: "step", label: { ru: "Экспозиция (EV)", en: "Exposure (EV)" }, opts: [
      { v: "default", l: "Auto" }, { v: "-0.5", l: "-0.5 EV" }, { v: "-0.25", l: "-0.25 EV" },
      { v: "0.0", l: "0.0 EV" }, { v: "+0.25", l: "+0.25 EV" }, { v: "+0.5", l: "+0.5 EV" }
    ]},
  ],
  "rows-game-hud": [
    { key: "hud_placement", type: "step", label: { ru: "Позиция радара (UW)", en: "HUD placement" }, opts: [
      { v: "default", l: "Default" }, { v: "centered", l: "Centered" }, { v: "screen edges", l: "Screen edges" }
    ]},
    { key: "hud_scale", type: "step", label: { ru: "Масштаб радара", en: "HUD scale" }, opts: [
      { v: "default", l: "Default" }, { v: "75%", l: "75%" }, { v: "100%", l: "100%" }, { v: "125%", l: "125%" }
    ]},
  ],
  "rows-launcher-opts": [
    { cfg: true, key: "auto_check_updates", type: "toggle", label: { ru: "Проверять обновления при запуске", en: "Check for updates on startup" } },
  ],
  "rows-advanced-render": [
    { cfg: true, key: "xess_model", type: "step", label: { ru: "Нейросеть Intel XeSS", en: "Intel XeSS network model" }, opts: [
      { v: "default", l: "Auto (Default)" }, { v: "0", l: "Model 0 (KPSS)" }, { v: "1", l: "Model 1 (Fast)" }, { v: "2", l: "Model 2" }
    ]},
    { cfg: true, key: "xess_auto_exposure", type: "step", label: { ru: "Экспозиция Intel XeSS", en: "Intel XeSS exposure" }, opts: [
      { v: "auto", l: "Auto" }, { v: "tex", l: "Engine Tex" }, { v: "off", l: "Pre-exposure" }
    ]},
    { cfg: true, key: "keep_rt_hits", type: "toggle", label: { ru: "Не пропускать мёртвые ray-hit шейдеры (отладка)", en: "Keep dead ray-hit shaders (debug)" } },
  ],
  "rows-advanced-mem": [
    { cfg: true, key: "stream_budget_mb", type: "step", label: { ru: "Лимит стриминга (VRAM)", en: "Stream memory budget" }, opts: [
      { v: "1200", l: "1200 MB (4–6 GB)" }, { v: "1400", l: "1400 MB" }, { v: "1500", l: "1500 MB (6 GB)" },
      { v: "1800", l: "1800 MB" }, { v: "2000", l: "2000 MB (8 GB)" }, { v: "auto", l: "Auto (8–12+ GB)" }
    ]},
    { key: "nvapi_cvv", type: "step", label: { ru: "NVAPI CPU-Visible VRAM (ReBAR)", en: "NVAPI CPU-Visible VRAM (ReBAR)" }, opts: [
      { v: "default", l: "Auto" }, { v: "off", l: "Off" }, { v: "on", l: "On (ReBAR)" }
    ]},
  ],
};

let state = null;
let latestRelease = null;
let lang = "ru";
let showChangedOnly = false;
let searchQuery = "";
let activeHelpKey = "upscaler";
let busy = false;
let saveDebounce = null;

function toast(msg, kind = "ok") {
  const el = $("toast");
  el.textContent = msg;
  el.className = `toast ${kind}`;
  clearTimeout(toast._t);
  toast._t = setTimeout(() => el.classList.add("hidden"), 3800);
}

function getVal(item) {
  return item.cfg ? state.config[item.key] : state.game_settings[item.key];
}

function setVal(item, val) {
  if (item.cfg) {
    state.config[item.key] = val;
    invoke("cmd_save_config", { config: state.config })
      .then(() => {
        $("savedIndicator").textContent = lang === "ru" ? "Сохранено ✓" : "Saved ✓";
        setTimeout(() => ($("savedIndicator").textContent = ""), 1800);
      })
      .catch((e) => toast(String(e), "error"));
  } else {
    state.game_settings[item.key] = val;
    state.config.preset_name = "custom";
    clearTimeout(saveDebounce);
    saveDebounce = setTimeout(async () => {
      try {
        await invoke("cmd_save_game_settings", { gameSettings: state.game_settings });
        await invoke("cmd_save_config", { config: state.config });
        $("savedIndicator").textContent = lang === "ru" ? "Сохранено ✓" : "Saved ✓";
        setTimeout(() => ($("savedIndicator").textContent = ""), 1800);
      } catch (e) {
        toast(String(e), "error");
      }
    }, 180);
  }
  renderAll();
}

function isModified(item) {
  if (item.cfg) return false;
  return DEFAULTS[item.key] !== undefined && state.game_settings[item.key] !== DEFAULTS[item.key];
}

function countChanged() {
  if (!state) return 0;
  return Object.keys(DEFAULTS).filter((k) => state.game_settings[k] !== DEFAULTS[k]).length;
}

function updateHelp(key) {
  activeHelpKey = key;
  const entry = HELP_DB[key]?.[lang] || HELP_DB[key]?.en;
  if (!entry) return;
  $("helpTitle").textContent = entry.t;
  $("helpDesc").textContent = entry.d;
  $("helpImpacts").innerHTML = (entry.imp || [])
    .map(([k, v]) => `<div class="impact-row"><span>${k}</span><b>${v}</b></div>`)
    .join("");
  const resetBtn = $("btnResetOne");
  const hasDef = DEFAULTS[key] !== undefined && state?.game_settings?.[key] !== DEFAULTS[key];
  resetBtn.classList.toggle("hidden", !hasDef);
}

function estimateVram() {
  if (!state) return { low: 3.6, high: 4.0, budget: 5.2 };
  const gs = state.game_settings;
  const hw = state.hardware;
  const totalGb = Math.max(4.0, (hw.vram_mb || 6000) / 1024);
  const budget = Math.max(3.5, +(totalGb - 0.75).toFixed(1));
  let base = state.config.console === "series-x" ? 4.3 : 3.45;
  if (gs.texture_detail === "full") base += 0.95;
  else if (gs.texture_detail === "2 levels down") base -= 0.45;
  if (gs.resolution === "2560x1440") base += 0.45;
  else if (gs.resolution === "3840x2160") base += 1.05;
  if (gs.frame_generation !== "off") base += 0.25;
  if (gs.upscaler === "xess") base += 0.12;
  const low = Math.max(2.4, +(base - 0.15).toFixed(1));
  const high = +(base + 0.25).toFixed(1);
  return { low, high, budget };
}

function buildRow(item) {
  const val = getVal(item);
  const label = item.label[lang] || item.label.en;
  const mod = isModified(item);
  if (showChangedOnly && !mod) return "";
  if (searchQuery && !label.toLowerCase().includes(searchQuery) && !item.key.includes(searchQuery)) return "";

  const dot = mod ? `<span class="mod-dot"></span>` : "";
  const tag = item.tag ? `<span class="warn-tag">${item.tag}</span>` : "";
  let ctrl = "";

  if (item.type === "step") {
    const idx = Math.max(0, item.opts.findIndex((o) => o.v === val));
    const cur = item.opts[idx] || item.opts[0];
    const dashes = item.opts.map((_, i) => `<span class="step-dash ${i === idx ? "active" : ""}"></span>`).join("");
    ctrl = `
      <div class="stepper" data-key="${item.key}">
        <div class="stepper-top">
          <button class="step-arrow" data-dir="-1">‹</button>
          <span class="step-val">${cur.l}</span>
          <button class="step-arrow" data-dir="1">›</button>
        </div>
        <div class="step-dashes">${dashes}</div>
      </div>`;
  } else if (item.type === "slider") {
    const idx = Math.max(0, item.vals.indexOf(val));
    const disp = item.fmt ? item.fmt(item.vals[idx]) : item.vals[idx];
    ctrl = `
      <div class="slider-wrap" data-key="${item.key}">
        <input type="range" min="0" max="${item.vals.length - 1}" step="1" value="${idx}" />
        <span class="slider-val">${disp}</span>
      </div>`;
  } else if (item.type === "toggle") {
    const on = typeof val === "boolean" ? val : val === "on";
    ctrl = `<button class="toggle ${on ? "on" : ""}" data-key="${item.key}"></button>`;
  }

  return `
    <div class="setting-row ${activeHelpKey === item.key ? "focused" : ""}" data-help="${item.key}">
      <div class="row-left"><span class="row-name">${label}</span>${dot}${tag}</div>
      <div class="row-right">${ctrl}</div>
    </div>`;
}

function findSchemaItem(key) {
  for (const list of Object.values(SCHEMA)) {
    const found = list.find((x) => x.key === key);
    if (found) return found;
  }
  return null;
}

function applyLangUI() {
  const dict = I18N[lang];
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const k = el.getAttribute("data-i18n");
    if (dict[k]) el.textContent = dict[k];
  });
  $("langPillTitle").textContent = lang === "ru" ? "РУССКИЙ" : "ENGLISH";
  $("langPillSub").textContent = lang === "ru" ? "Switch to EN" : "Переключить на RU";
  $("settingSearch").placeholder = lang === "ru" ? "Поиск настройки" : "Find a setting";
}

function renderAll() {
  if (!state) return;
  const { config, game_settings: gs, hardware: hw, runtimes, cache_stats: cs, backups, saves, mods, logs } = state;

  applyLangUI();

  // Channel pill
  const isBeta = config.update_channel === "beta";
  $("channelPillTitle").textContent = isBeta ? "BETA" : "STABLE";
  $("channelPillSub").textContent = lang === "ru" ? "Канал обновлений" : "Update channel";
  $("updChannelNote").textContent = `Channel: ${config.update_channel}`;

  // Presets & console
  document.querySelectorAll(".preset-card").forEach((b) => b.classList.toggle("active", b.dataset.preset === config.preset_name));
  document.querySelectorAll(".console-btn").forEach((b) => b.classList.toggle("active", b.dataset.val === config.console));

  // Build dynamic setting rows
  for (const [containerId, items] of Object.entries(SCHEMA)) {
    const el = $(containerId);
    if (!el) continue;
    el.innerHTML = items.map(buildRow).join("");
  }

  // Wire row interactions
  document.querySelectorAll(".setting-row[data-help]").forEach((row) => {
    row.onmouseenter=() => updateHelp(row.dataset.help);
  });
  document.querySelectorAll(".stepper").forEach((st) => {
    const item = findSchemaItem(st.dataset.key);
    st.querySelectorAll(".step-arrow").forEach((btn) => {
      btn.addEventListener("click", () => {
        const cur = getVal(item);
        const idx = Math.max(0, item.opts.findIndex((o) => o.v === cur));
        const next = (idx + Number(btn.dataset.dir) + item.opts.length) % item.opts.length;
        setVal(item, item.opts[next].v);
      });
    });
  });
  document.querySelectorAll(".slider-wrap").forEach((sw) => {
    const item = findSchemaItem(sw.dataset.key);
    sw.querySelector("input").addEventListener("input", (e) => {
      const idx = Number(e.target.value);
      setVal(item, item.vals[idx]);
    });
  });
  document.querySelectorAll(".toggle[data-key]").forEach((tg) => {
    const item = findSchemaItem(tg.dataset.key);
    tg.addEventListener("click", () => {
      const cur = getVal(item);
      setVal(item, typeof cur === "boolean" ? !cur : cur === "on" ? "off" : "on");
    });
  });

  // VRAM Estimator
  const v = estimateVram();
  $("vramEstimateText").textContent = `${v.low}–${v.high} of ${v.budget} GB`;
  const pct = Math.min(100, (v.high / v.budget) * 100);
  $("vramFill").style.width = `${pct.toFixed(0)}%`;
  $("vramFill").style.background = v.high > v.budget ? "#f87171" : "#71e4ff";

  const changedN = countChanged();
  $("btnShowChanged").textContent = lang === "ru" ? `Изменённые (${changedN})` : `Show changed (${changedN})`;
  $("btnShowChanged").classList.toggle("active", showChangedOnly);
  $("inputGameExe").value = config.game_exe || "";
  updateHelp(activeHelpKey);

  // System Health
  const missingReq = runtimes.filter((r) => r.required && !r.installed);
  const gameOk = state.checks.missing.length===0;
  const alerts = missingReq.length + (gameOk ? 0 : 1) + (latestRelease && (latestRelease.core_update_available || latestRelease.launcher_update_available) ? 1 : 0);
  $("systemBadge").classList.toggle("hidden", alerts === 0);
  $("systemBadge").textContent = String(alerts);

  const ready = missingReq.length === 0 && gameOk;
  $("healthHeadline").textContent = ready ? (lang === "ru" ? "Готово к запуску" : "Ready to play") : (lang === "ru" ? "Требуется настройка" : "Setup needed");
  $("bottomReady").textContent = $("healthHeadline").textContent;

  const upLabel = gs.upscaler === "xess" ? "XeSS" : gs.upscaler === "fsr" ? "FSR" : gs.upscaler === "dlss" ? "DLSS" : "TAAU";
  const conLabel = config.console === "series-x" ? "Series X" : "Series S";
  const fgLabel = gs.frame_generation !== "off" ? `, FG ${gs.frame_generation}` : "";
  const preCap = config.preset_name.charAt(0).toUpperCase() + config.preset_name.slice(1).replace("_", " ");
  $("bottomSummary").textContent = `${preCap}, ${conLabel}, ${upLabel} ${gs.upscaler_mode}${fgLabel}, ${gs.resolution.replace("x", "×")}`;
  $("bottomVer").textContent = state.launcher_version;
  const coreVer = config.installed_core_version || "";
  $("verInstalled").textContent = coreVer && coreVer !== state.launcher_version
    ? `${state.launcher_version} (${lang === "ru" ? "ядро" : "core"} ${coreVer})`
    : state.launcher_version;

  // 5-col Hardware Strip (frame_11)
  $("hwStrip").innerHTML = [
    ["Graphics", hw.gpu_name],
    ["VRAM", `${Math.round((hw.vram_mb || 0) / 1024)} GB`],
    ["Driver", hw.driver_version],
    ["CPU", `${hw.cpu_threads} threads · ${hw.ram_gb} GB RAM`],
    ["OS", hw.os_version],
  ].map(([l, val]) => `<div class="hw-col"><small>${l}</small><strong>${esc(val)}</strong></div>`).join("");

  const reqDone = runtimes.filter((r) => r.required && r.installed).length;
  const reqTot = runtimes.filter((r) => r.required).length;
  $("healthRows").innerHTML = `
    <div class="check-row">
      <div class="check-left">
        <span class="check-ico ${cs.render_pack_mb > 0 ? "ok" : "warn"}">${cs.render_pack_mb > 0 ? "✓" : "◷"}</span>
        <div><b>${tr("Шейдеры","Shaders")}</b><div class="muted-val">${cs.render_pack_mb > 0 ? `render.pack ${cs.render_pack_mb} MB · pipelines ${cs.pipelines_bin_mb} MB · drawn ${cs.drawn_bin_kb} KB` : `drawn.bin ${cs.drawn_bin_kb} KB (render.pack builds on 1st start)`}</div></div>
      </div>
      <button class="flat-btn" id="btnPrepareHealth">Prepare shaders</button>
    </div>
    <div class="check-row">
      <div class="check-left">
        <span class="check-ico ${gameOk ? "ok" : "warn"}">${gameOk ? "✓" : "!"}</span>
        <div><b>${tr("Папка игры","Game folder")}</b><div class="muted-val">${esc(config.game_exe) || tr("Не выбран","Not set")}</div></div>
      </div>
      <button class="flat-btn" id="btnChangeGameHealth">Change</button>
    </div>
    <div class="check-row">
      <div class="check-left">
        <span class="check-ico ${missingReq.length === 0 ? "ok" : "warn"}">${missingReq.length === 0 ? "✓" : "!"}</span>
        <div><b>${tr("Рантаймы","Runtimes")}</b><div class="muted-val">${reqDone}/${reqTot} (Core, D3D12, SDL3, XeSS, FSR)</div></div>
      </div>
      <button class="flat-btn" id="btnShowRuntimesHealth">Show</button>
    </div>`;

  $("btnPrepareHealth").addEventListener("click", () => launchGame(false));
  $("btnChangeGameHealth").addEventListener("click", browseGameExe);
  $("btnShowRuntimesHealth").addEventListener("click", () => switchSystemSub("runtimes"));

  // Runtimes Lists (frame_12 & frame_13)
  const descriptions = {
    core:"Ядро Fenix GTX Native и список шейдеров drawn.bin.",
    sdl3:"Управление окном и поддержка геймпадов.",
    d3d12:"Библиотеки Microsoft DirectX 12.",
    xess:"Масштабирование, генерация кадров 2× и снижение задержки XeLL.",
    fsr:"FSR 4.1.2 для совместимых GPU, 3.1.6 для остальных.",
    dlss:"Масштабирование и генерация кадров для совместимых GeForce RTX."
  };
  const renderRt = (r) => `
    <div class="rt-row">
      <div class="rt-info">
        <h4>${esc(r.name)}</h4>
        <p>${esc(tr(descriptions[r.id]||r.detail,r.detail))}</p>
        ${r.missing_hint ? `<div class="rt-missing">${r.missing_hint}</div>` : ""}
      </div>
      <div class="rt-right">
        <span class="rt-status ${r.installed ? "ok" : "no"}">${r.installed ? tr("Установлено","Installed") : tr("Нет","Not installed")}</span>
        <button class="flat-btn rt-install-btn" data-id="${r.id}">↓ ${r.installed ? tr("Переустановить","Reinstall") : tr("Установить","Install")}</button>
      </div>
    </div>`;
  $("rtRequiredList").innerHTML = runtimes.filter((r) => r.required).map(renderRt).join("");
  $("rtOptionalList").innerHTML = runtimes.filter((r) => !r.required).map(renderRt).join("");
  document.querySelectorAll(".rt-install-btn").forEach((b) => b.addEventListener("click", () => installRuntime(b.dataset.id)));

  // Backups
  $("backupList").innerHTML = backups.length
    ? backups.map((b) => `<div class="list-item"><span>${esc(b)}</span><button class="flat-btn rb-btn" data-name="${esc(b)}">${tr("Откатить","Rollback")}</button></div>`).join("")
    : `<div class="muted-val">${tr("Пока нет копий","No backups yet")}</div>`;
  document.querySelectorAll(".rb-btn").forEach((b) => b.addEventListener("click", () => rollbackCore(b.dataset.name)));

  // Saves / Mods / Logs
  $("savesList").innerHTML = saves.length
    ? saves.map((f) => `<div class="list-item"><span>${f.is_dir ? "📁" : "📄"} ${esc(f.name)}</span><span class="muted-val">${f.size_kb} KB</span></div>`).join("")
    : `<div class="muted-val">${tr("Нет сохранений","No saves yet")}</div>`;
  $("modsList").innerHTML = mods.length
    ? mods.map((f) => `<div class="list-item"><span>${f.is_dir ? "📁" : "🧩"} ${esc(f.name)}</span><span class="muted-val">${f.size_kb} KB</span></div>`).join("")
    : `<div class="muted-val">${tr("Нет модов","No mods installed")}</div>`;
  $("logsList").innerHTML = logs.length
    ? logs.map((f) => `<div class="list-item log-pick" data-name="${esc(f.name)}"><span>${esc(f.name)}</span><span class="muted-val">${f.size_kb} KB</span></div>`).join("")
    : `<div class="muted-val">${tr("Журналы пока пусты","No logs yet")}</div>`;
  document.querySelectorAll(".log-pick").forEach((row) => {
    row.addEventListener("click", async () => {
      document.querySelectorAll(".log-pick").forEach((r) => r.classList.remove("active"));
      row.classList.add("active");
      $("logPreview").textContent = await invoke("cmd_read_log", { name: row.dataset.name });
    });
  });
  dashboard();
}

function switchMainTab(tab) {
  document.body.classList.toggle("home",tab==="home");
  document.querySelector(".main-body").scrollTop=0;
  document.querySelectorAll(".skew-tab").forEach((b) => b.classList.toggle("active", b.dataset.main === tab));
  document.querySelectorAll(".main-view").forEach((v) => v.classList.toggle("active", v.id === `view-${tab}`));
  ["settings", "system", "saves", "mods"].forEach((k) => {
    const sb = $(`subtabs-${k}`);
    if (sb) sb.classList.toggle("hidden", k !== tab);
  });
  $("settingsToolsBar").classList.toggle("hidden", tab !== "settings");
}

function switchSettingsSub(sub) {
  document.querySelectorAll("#subtabs-settings .subtab").forEach((b) => b.classList.toggle("active", b.dataset.sub === sub));
  document.querySelectorAll(".sub-view").forEach((v) => v.classList.toggle("active", v.id === `sub-${sub}`));
  $("presetStrip").classList.toggle("hidden", sub !== "graphics");
}

function switchSystemSub(sub) {
  switchMainTab("system");
  document.querySelectorAll("#subtabs-system .subtab").forEach((b) => b.classList.toggle("active", b.dataset.sub === sub));
  document.querySelectorAll(".sys-view").forEach((v) => v.classList.toggle("active", v.id === `sys-${sub}`));
}

async function refreshState() {
  state = await invoke("get_state");
  lang = state.config.language === "en" ? "en" : "ru";
  renderAll();
}

async function browseGameExe() {
  const selected = await dialogOpen({ multiple: false, filters: [{ name: "Game Executable", extensions: ["exe"] }] });
  if (selected && typeof selected === "string") {
    state.config.game_exe = selected;
    await invoke("cmd_save_config", { config: state.config });
    await refreshState();
    toast(lang === "ru" ? "Путь к игре сохранён" : "Game path saved", "ok");
  }
}

async function launchGame(skipOverride = null) {
  try {
    if (busy || running) return;
    if (state.checks.missing.length){switchSystemSub("health");return}
    if (state.runtimes.some(r=>r.id==="core"&&!r.installed)){switchSystemSub("runtimes");return}
    await new Promise(resolve=>setTimeout(resolve,200));
    const msg = await invoke("cmd_launch_game");
    toast(msg, "ok");
  } catch (err) {
    toast(String(err), "error");
  }
}

async function checkUpdates(silent = false) {
  try {
    const rel = await invoke("cmd_check_updates", { channel: state?.config?.update_channel || "stable" });
    latestRelease = rel;
    $("verRemote").textContent = rel.tag_name + (rel.prerelease ? " (beta)" : "");
    $("changelogBox").textContent = rel.body || rel.name;
    const hasUpd = rel.core_update_available || rel.launcher_update_available;
    $("updStatusLabel").textContent = hasUpd
      ? (lang === "ru" ? `Доступно обновление: ${rel.tag_name}` : `Update available: ${rel.tag_name}`)
      : (lang === "ru" ? `Актуальная версия (${rel.tag_name})` : `Up to date (${rel.tag_name})`);
    $("bottomUpdHint").textContent = hasUpd
      ? (lang === "ru" ? `Доступно ${rel.tag_name}!` : `Update ${rel.tag_name} available!`)
      : (lang === "ru" ? "Обновлений нет" : "Up to date");
    $("bottomUpdHint").classList.toggle("has-upd", hasUpd);
    const updBtn = $("btnUpdateAll");
    const canInstall = Boolean(rel.core_url || rel.launcher_url);
    updBtn.disabled = !hasUpd || !canInstall;
    updBtn.textContent = hasUpd
      ? (lang === "ru" ? `↓ Обновить до ${rel.tag_name}` : `↓ Update to ${rel.tag_name}`)
      : (lang === "ru" ? `✓ Установлена ${rel.tag_name}` : `✓ Up to date (${rel.tag_name})`);
    renderAll();
    if (!silent) toast(hasUpd ? (lang === "ru" ? `Доступно обновление ${rel.tag_name}` : `GitHub: ${rel.tag_name}`) : (lang === "ru" ? "Установлена последняя версия!" : "Up to date!"), "ok");
  } catch (err) {
    $("updStatusLabel").textContent = "Offline / Error";
    if (!silent) toast(String(err), "error");
  }
}

async function installRuntime(id) {
  if (busy) return;
  busy = true;
  $("dlStrip").classList.remove("hidden");
  $("dlLabel").textContent = `Downloading ${id}...`;
  try {
    const msg = await invoke("cmd_install_runtime", { id, channel: state.config.update_channel || "stable" });
    toast(msg, "ok");
    await refreshState();
  } catch (err) {
    toast(String(err), "error");
  } finally {
    $("dlStrip").classList.add("hidden");
    busy = false;
  }
}

async function installAllRecommended() {
  if (busy) return;
  busy = true;
  $("dlStrip").classList.remove("hidden");
  $("dlLabel").textContent = "Installing recommended runtimes...";
  try {
    const msg = await invoke("cmd_install_all_required", { channel: state.config.update_channel || "stable" });
    toast(msg, "ok");
    await refreshState();
  } catch (err) {
    toast(String(err), "error");
  } finally {
    $("dlStrip").classList.add("hidden");
    busy = false;
  }
}

async function rollbackCore(backupName) {
  try {
    const msg = await invoke("cmd_rollback_core", { backupName });
    toast(msg, "ok");
    await refreshState();
  } catch (err) {
    toast(String(err), "error");
  }
}

function wireEvents() {
  document.querySelectorAll(".skew-tab").forEach((b) => b.addEventListener("click", () => switchMainTab(b.dataset.main)));
  document.querySelectorAll("#subtabs-settings .subtab").forEach((b) => b.addEventListener("click", () => switchSettingsSub(b.dataset.sub)));
  document.querySelectorAll("#subtabs-system .subtab").forEach((b) => b.addEventListener("click", () => switchSystemSub(b.dataset.sub)));

  $("btnTelegram").addEventListener("click", () => shellOpen("https://t.me/fenixgtx"));
  $("btnTelegramHelp").addEventListener("click", () => shellOpen("https://t.me/fenixgtx"));
  $("btnGithub").addEventListener("click", () => shellOpen("https://github.com/Sagzhan6213/FenixGTX"));
  $("btnLangToggle").addEventListener("click", async () => {
    lang = lang === "ru" ? "en" : "ru";
    state.config.language = lang;
    await invoke("cmd_save_config", { config: state.config });
    await refreshState();
  });
  $("btnChannelToggle").addEventListener("click", async () => {
    state.config.update_channel = state.config.update_channel === "beta" ? "stable" : "beta";
    await invoke("cmd_save_config", { config: state.config });
    await refreshState();
    checkUpdates(false);
  });

  // Presets
  document.querySelectorAll(".preset-card").forEach((b) => {
    b.addEventListener("click", async () => {
      if (b.dataset.preset === "custom") return;
      const gs = await invoke("cmd_apply_preset", { preset: b.dataset.preset });
      state.game_settings = gs;
      state.config.preset_name = b.dataset.preset;
      renderAll();
      toast(`Preset "${b.textContent.trim()}" applied`, "ok");
    });
  });

  // Console picks
  document.querySelectorAll(".console-btn").forEach((b) => {
    b.addEventListener("click", async () => {
      state.config.console = b.dataset.val;
      await invoke("cmd_save_config", { config: state.config });
      renderAll();
    });
    b.addEventListener("mouseenter", () => updateHelp("console"));
  });

  $("settingSearch").addEventListener("input", (e) => {
    searchQuery = e.target.value.trim().toLowerCase();
    renderAll();
  });
  $("btnShowChanged").addEventListener("click", () => { showChangedOnly = !showChangedOnly; renderAll(); });
  $("btnResetSection").addEventListener("click", async () => {
    Object.assign(state.game_settings, DEFAULTS);
    await invoke("cmd_save_game_settings", { gameSettings: state.game_settings });
    renderAll();
    toast("Reset to defaults", "ok");
  });
  $("btnReloadIni").addEventListener("click", async () => { await refreshState(); toast("Reloaded settings.ini", "ok"); });
  $("btnResetOne").addEventListener("click", () => {
    const item = findSchemaItem(activeHelpKey);
    if (item && DEFAULTS[activeHelpKey] !== undefined) setVal(item, DEFAULTS[activeHelpKey]);
  });

  $("btnBrowseGame").addEventListener("click", browseGameExe);
  $("inputGameExe").addEventListener("change", async (e) => {
    state.config.game_exe = e.target.value.trim();
    await invoke("cmd_save_config", { config: state.config });
    await refreshState();
  });

  $("btnOpenControls").addEventListener("click", () => invoke("cmd_open_folder", { which: "controls" }));
  $("btnOpenSaves").addEventListener("click", () => invoke("cmd_open_folder", { which: "saves" }));
  $("btnOpenMods").addEventListener("click", () => invoke("cmd_open_folder", { which: "mods" }));
  $("btnOpenLogs").addEventListener("click", () => invoke("cmd_open_folder", { which: "logs" }));
  $("btnOpenLogsHealth").addEventListener("click", () => invoke("cmd_open_folder", { which: "logs" }));

  $("btnBackupSaves").addEventListener("click", async () => {
    try { await saveAction("backup"); } catch (e) { toast(String(e), "error"); }
  });
  $("btnNvProfile").addEventListener("click", async () => {
    try { toast(await invoke("cmd_run_nv_profile"), "ok"); } catch (e) { toast(String(e), "error"); }
  });
  $("btnClearShaders").addEventListener("click", async () => {
    try { toast(await invoke("cmd_run_tool", { tool: "clear-shaders" }), "ok"); await refreshState(); } catch (e) { toast(String(e), "error"); }
  });
  $("btnResetPipelines").addEventListener("click", async () => {
    if (!confirm("Reset pipelines.bin? (drawn.bin stays intact)")) return;
    try { toast(await invoke("cmd_run_tool", { tool: "reset-pipelines" }), "ok"); await refreshState(); } catch (e) { toast(String(e), "error"); }
  });
  const doZipLogs = async () => {
    try { toast(await invoke("create_report"), "ok"); await refreshState(); await invoke("cmd_open_folder",{which:"logs"}); } catch (e) { toast(String(e), "error"); }
  };
  $("btnZipLogs").addEventListener("click", doZipLogs);
  $("btnZipLogsHealth").addEventListener("click", doZipLogs);

  $("btnCopyDiag").addEventListener("click", async () => {
    const hw = state.hardware;
    const gs = state.game_settings;
    const txt = `Fenix GTX ${state.launcher_version} | Core ${state.config.installed_core_version}\nGPU: ${hw.gpu_name} (${Math.round(hw.vram_mb/1024)} GB, DXR 1.1: ${hw.dxr_1_1}, ReBAR: ${hw.rebar_gpu_upload})\nDriver: ${hw.driver_version} | CPU: ${hw.cpu_threads}T | RAM: ${hw.ram_gb} GB | OS: ${hw.os_version}\nSettings: ${state.config.console}, ${gs.resolution}, ${gs.upscaler} ${gs.upscaler_mode}, FG ${gs.frame_generation} (${gs.frame_generator}), Tex: ${gs.texture_detail}`;
    await navigator.clipboard.writeText(txt);
    toast(lang === "ru" ? "Диагностика скопирована в буфер!" : "Diagnostics copied!", "ok");
  });

  $("btnRecheckAll").addEventListener("click", refreshState);
  $("btnVerifyRuntimes").addEventListener("click", async () => { await refreshState(); toast("Runtimes verified", "ok"); });
  $("btnInstallAllRuntimes").addEventListener("click", installAllRecommended);

  $("btnCheckUpdates").addEventListener("click", () => checkUpdates(false));
  $("btnBottomUpdate").addEventListener("click", () => { switchSystemSub("updates"); checkUpdates(false); });
  $("btnOpenReleases").addEventListener("click", () => shellOpen(latestRelease?.html_url || "https://github.com/Sagzhan6213/FenixGTX/releases"));

  $("btnUpdateAll").addEventListener("click", async () => {
    if (busy) return;
    busy = true;
    $("dlStrip").classList.remove("hidden");
    $("dlLabel").textContent = lang === "ru" ? "Обновление Fenix GTX..." : "Updating Fenix GTX...";
    try {
      const msg = await invoke("cmd_install_full_update", { channel: state.config.update_channel || "stable", force: false });
      toast(msg, "ok");
      await refreshState();
      await checkUpdates(true);
    } catch (e) { toast(String(e), "error"); }
    finally { $("dlStrip").classList.add("hidden"); busy = false; }
  });

  // Play split button
  $("btnPlay").addEventListener("click", () => launchGame(null));
  $("btnPlayMenu").addEventListener("click", (e) => {
    e.stopPropagation();
    $("playPopover").classList.toggle("hidden");
  });
  document.addEventListener("click", () => $("playPopover").classList.add("hidden"));
  $("actPlayNormal").addEventListener("click", () => launchGame(false));
  $("actOpenRoot").addEventListener("click", () => invoke("cmd_open_folder", { which: "root" }));

  listen("download-progress", (ev) => {
    const p = ev.payload;
    $("dlStrip").classList.remove("hidden");
    $("dlLabel").textContent = p.label;
    const dlMb = (p.downloaded / (1024 * 1024)).toFixed(1);
    const totMb = p.total > 0 ? ` / ${(p.total / (1024 * 1024)).toFixed(1)} MB` : " MB";
    $("dlStats").textContent = `${p.percent.toFixed(0)}% · ${dlMb}${totMb} · ${p.speed_mbps.toFixed(1)} MB/s`;
    $("dlFill").style.width = `${Math.min(100, p.percent).toFixed(1)}%`;
  });
}

window.addEventListener("DOMContentLoaded", async () => {
  bindDashboard();
  wireEvents();
  await refreshState();
  loadSession();
  if (state?.config?.auto_check_updates) checkUpdates(true);
});
