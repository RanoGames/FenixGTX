<p align="center">
  <img src="assets/fenix-logo.png" alt="Fenix GTX Logo" width="140" />
</p>

<h1 align="center">🔥 Fenix GTX Native & Launcher (v1.1.0)</h1>

<p align="center">
  <strong>Оптимизированный нативный PC-рендер (Intel XeSS 3.0.2 + AMD FSR 3.1.6 + защита от фризов VRAM/шейдеров) и автообновляемый лаунчер для GTA VI на видеокартах 6 ГБ VRAM / без DXR 1.1 (GTX 1660 / 1660 SUPER / 1660 Ti / GTX 10xx и выше) — без ухудшения графики.</strong><br/>
  <em>Optimized Native PC renderer (native Intel XeSS 3.0.2 + AMD FSR 3.1.6 + VRAM/shader anti-freeze stack) & self-updating desktop launcher for GTA VI on 6 GB VRAM / non-DXR 1.1 GPUs — with zero visual degradation.</em>
</p>

---

## 📊 Бенчмарки Vice City (`DARNER_SCENE`, GTX 1660 SUPER 6 ГБ + i5-10600KF, 1080p, Balanced `1112×624`, Series S)

| Конфигурация / Сцена | Нативный FPS | 1% Low (p99) | VRAM (из ~5.0–5.2 ГБ) | Макс. кадр / фризы |
|---|---:|---:|---:|---|
| Stock Classic Darner | 22.6 – 23.7 FPS | ~11 – 15 FPS | 5 043 МБ | Упор в VRAM, мерцания/пятна |
| Тестер до v1.1.0 (GTX 1660 SUPER, переполнение VRAM) | 8.3 – 18.0 FPS | < 10 FPS | 5 362 / 5 096 МБ | Фризы **800–1 414 мс** (`making textures 534 мс`) |
| **v1.1.0 — Spot 1: Intel XeSS 3.0.2 Balanced (FG OFF)** | **41.6 FPS** | **30.0 FPS** *(33.4 мс)* | **3 234 МБ** | **35.7 мс** макс., **0 артефактов** |
| **v1.1.0 — Spot 1 (тяжёлый ракурс A/B): Intel XeSS 3.0.2** | **32.5 FPS** | **28.6–29.4 FPS** *(34.0–35.0 мс)* | **3 417 МБ** | **35.2–39.5 мс** макс., чище FSR на сетках |
| **v1.1.0 — Spot 1 (A/B): AMD FSR 3.1.6 Balanced (FG OFF)** | **34.9 – 36.6 FPS** | **22.5–29.2 FPS** *(34.3–44.4 мс)* | **3 314–3 579 МБ** | **35.6–66.5 мс** макс. |
| **v1.1.0 — Spot 1: Intel XeSS 3.0.2 + FSR 3.1.6 FG 2x** | **58 – 67 FPS** *(база 29.1–31.3)* | **15.0–16.3 мс шаг** | **3 686–4 057 МБ** | **0% рваных/сдвоенных кадров** |
| **v1.1.0 — Spot 2 (центр, трафик): Intel XeSS 3.0.2 (FG OFF)** | **33.8 FPS** | **27.0 FPS** *(37.1 мс)* | **3 986 МБ** | Запас >1 ГБ VRAM, 0 артефактов |
| **v1.1.0 — Spot 3 (проспект, LOD): Intel XeSS 3.0.2 (FG OFF)** | **31.0 – 33.7 FPS** | **29.4 FPS** *(34.0 мс)* | **4 010 МБ** | Запас ~1 ГБ VRAM, 0 артефактов |

> **Замеры статтеров после 4 анти-фриз фиксов v1.1.0:**
> - `asleep until the card was so far` (WDDM paging): **800–1 414 мс → 2.5–5.9 мс**
> - `making textures`: **48–534 мс → 0.9–3.0 мс**
> - `handing lists over` (без ReBAR): **25–75 мс → 0.3–1.0 мс**

---

## ✨ Возможности v1.1.0

### `fenix.exe` (Native Wave 1 + Wave 2 + XeSS 3.0.2 + Anti-Freeze)
- **Нативный Intel XeSS 3.0.2 SDK без артефактов (`upscaler = xess`)**:
  - Динамическая загрузка официальной `xess\libxess.dll` (XeSS SDK 3.0.2, runtime `2.0.2`) без сторонних инжекторов (OptiScaler больше не нужен и может конфликтовать — удаляйте `dxgi.dll`!).
  - Изолированный командный список (`aside`), строгие барьеры `SHADER_RESOURCE` / `UNORDERED_ACCESS`, автовыбор пресета через `xessGetOptimalInputResolution`, корректная обратная экспозиция `1.0 / pre_exposure` через `xessSetExposureMultiplier`, связка с **RCAS/CAS** резкостью и **FSR 3.1.6 FG 2x**.
- **Анти-фриз стек для 6 ГБ видеокарт и ПК без Resizable BAR**:
  - **Авто-сброс текстурных куч в системную ОЗУ (`set_beside(true)`) на GPU ≤ 8 ГБ VRAM** (`FENIX_VRAM_SPILL=0|1`) + ускоренный откат стриминга в `aim.rs` (`ROOM = 384 MiB`, `4×` скорость снижения) — исключает WDDM-фризы по 1+ секунде.
  - **Неблокирующий `CreateHeap` вне мьютекса** в `files_card.rs` — устраняет замирания `making textures 534 мс` и `waiting for textures`.
  - **Ускоренная шина копирования `carry.rs`** для карт без ReBAR: повышенный приоритет потока `Carrier`, пул чанков увеличен до `24` (192 МиБ), сборка батчей `150 мкс`, освобождение буферов вне мьютекса.
  - **Расширенный кэш пайплайнов** (`5 120` для 16 ГБ ОЗУ) + встроенный `usual.bin` (**3 190** реальных пайплайнов Vice City) и `drawn.bin` (**3 336** пайплайнов в `fenix-core.zip`) — город прогревается первым на старте.
- **Пропуск 1 013 мёртвых RT-шейдеров на GPU без DXR 1.1** (`FENIX_RT_HITS_KEEP=1` для отката) + **4-lane mesh shader weaving** (`yotikz`) + **ускоренная гистограмма** (`recompdev/tequila`).

### `fenix-launcher.exe` v1.1.0 (Tauri 2 + WebView2, RU / EN)
- **Новый матовый тёмный интерфейс 1-в-1**: скошенные вкладки `SETTINGS / SAVES / MODS / SYSTEM`, 5 пресетов (`Max FPS`, `Performance`, `Balanced`, `Quality`, `Custom`), живая шкала **VRAM**, контекстные подсказки и нижняя панель `▶ PLAY`.
- **Менеджер рантаймов с проверкой SHA-256**: официальный **Intel XeSS 3.0.2 SDK** (`XeSS_SDK_3.0.2.zip`), **AMD FSR 3.1.6**, **DirectX 12 Agility SDK 1.620.2**, **SDL3 3.4.20** и опциональный **NVIDIA DLSS / Streamline**.
- **Автообновление с GitHub Releases** (`fenix-core.zip` и `fenix-launcher.exe`), переключение каналов **Stable / Beta**, авто-бэкап, UAC-кнопка **NVIDIA Driver Profile (2048 MiB)**, `clear-shaders` и `zip-logs`.

---

## 🚀 Быстрый старт / Quick Start

1. Скачай **`fenix-launcher.exe`** из [последнего релиза](https://github.com/Sagzhan6213/FenixGTX/releases/latest) и положи в чистую папку на SSD без кириллицы (например, `D:\Games\GTAVI\FenixGTX\`).  
   *(Если в папке раньше лежал OptiScaler `dxgi.dll` — удали его, иначе он перехватывает DXGI и вызывает фризы/артефакты!)*
2. Запусти **`fenix-launcher.exe`**.
3. На вкладке **SYSTEM / СИСТЕМА** нажми **«Установить всё»** — лаунчер скачает `fenix-core.zip` (`fenix.exe` + `drawn.bin`), **Intel XeSS 3.0.2**, **AMD FSR 3.1.6**, **D3D12 1.620.2** и **SDL3** с проверкой SHA-256.
4. Укажи путь к `game_scarlett_master.exe`.
5. **Обязательно для NVIDIA:** нажми один раз **«NVIDIA Driver Profile (2048 MiB)»** (с запросом UAC) — это увеличит кэш шейдеров драйвера с 256 МиБ до 2048 МиБ и уберёт фоновую перекомпиляцию драйвером!
6. На вкладке **SETTINGS / НАСТРОЙКИ** выбери **Upscaling → Intel XeSS** (или **FSR 3.1**), режим **Balanced** и при желании **Frame generation → 2× (FSR 3.1)** — и жми **`▶ PLAY`**!
7. При первом запуске в окне **Preparing graphics programs** дождись хотя бы **5–10%** (~2–4 мин — первыми компилируются все 3 336 пайплайнов Vice City из `drawn.bin`) или 100% один раз.

---

## 🔨 Сборка из исходников / Build from Source

- **Лаунчер:**
  ```powershell
  cd launcher\src-tauri
  cargo build --release
  ```
- **Ядро `fenix.exe`:** применить патч `patches/fenix-native.patch` и файлы из `patches/extra/` поверх `TrustNo1/Darner` (`b71ed85`), положить `assets/fenix.ico` в `apps/darner/darner.ico` и запустить `build-native.bat` с `DARNER_BUILD=v1.1.0`, `DARNER_BUILD_ID=v1.1.0`, `DARNER_NATIVE_LIST=...`, `DARNER_NATIVE_USUAL=...`.

## 📜 Лицензия / License

**GNU General Public License v3.0 or later (GPL-3.0-or-later)**. См. [LICENSE](LICENSE) и [CREDITS-FenixGTX.txt](CREDITS-FenixGTX.txt).  
Никакие файлы игры не распространяются в этом репозитории и релизах.
