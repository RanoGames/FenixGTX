<p align="center">
  <img src="assets/fenix-logo.png" alt="Fenix GTX Logo" width="140" />
</p>

<h1 align="center">🔥 Fenix GTX Native & Launcher</h1>

<p align="center">
  <strong>Оптимизированный нативный PC-рендер и автообновляемый лаунчер для GTA VI на видеокартах 6 ГБ VRAM / без DXR 1.1 (GTX 1660 / 1660 SUPER / 1660 Ti / GTX 10xx и выше) — без ухудшения графики.</strong><br/>
  <em>Optimized Native PC renderer & self-updating desktop launcher for GTA VI on 6 GB VRAM / non-DXR 1.1 GPUs — with zero visual degradation.</em>
</p>

---

## 📊 Бенчмарки (GTX 1660 SUPER 6 ГБ + i5-10600KF, 1080p, Balanced 1112×624)

| Конфигурация | Нативный FPS (FG OFF) | 1% Low (99-й перц.) | VRAM (из ~5.2 ГБ) | Примечание |
|---|---:|---:|---:|---|
| Stock Classic Darner | 22.6 – 23.7 FPS | ~11 – 15 FPS | 5 043 МБ | Упор в VRAM, мерцания/пятна |
| Classic Optimized v13 | 23.6 – 25.4 FPS | 18.9 FPS | 4 186 МБ | −857 МБ VRAM |
| Fenix Native Wave 1 | 35.1 – 35.6 FPS | 28.9 – 31.2 FPS | 3 630 МБ | Пропуск 1 013 мёртвых RT-шейдеров + `carry.rs` |
| **Fenix Native Wave 2 (FG OFF)** | **35.7 – 39.1 FPS** | **30.0 – 32.8 FPS** | **3 669 – 3 753 МБ** | **+4-lane mesh weaving + `.tabled` гистограмма, запас ~1.5 ГБ VRAM** |
| **Fenix Native Wave 2 + FSR 3.1.6 FG 2x** | **60 – 62 FPS** *(база 30–31)* | **16.1 мс шаг** | **3 675 – 3 749 МБ** | **0% рваных/сдвоенных кадров** |

---

## ✨ Возможности

### `fenix.exe` (Native Wave 1 + Wave 2)
- **Пропуск 1 013 мёртвых RT-шейдеров на GPU без DXR 1.1** (`render.pack.skip` генерируется автоматически): 1 000 per-material ray-hit шейдеров + 13 доказанных all-miss RT compute-проходов не компилируются и не выполняются (−6…7 мс GPU, −1 000 тяжёлых компиляций; откат: `FENIX_RT_HITS_KEEP=1`).
- **4-lane mesh shader weaving** (`yotikz`) и **ускоренная гистограмма без bank-конфликтов** (`recompdev/tequila`, 143 LDS-барьера → 1) — работает на **всех NVIDIA GPU (и GTX, и RTX)**.
- **Оптимизация шины для карт без Resizable BAR** (`carry.rs`): 16 чанков, аллокация вне мьютекса, склейка смежных `CopyBufferRegion`.
- **Без бесконечных фризов компиляции на первом запуске**: встроен канонический `render.pipelines` (**87 571** пайплайнов) + в `fenix-core.zip` лежит приоритетный `drawn.bin` (**2 277** реально рисуемых пайплайнов, компилируются первыми за 2–4 минуты).
- **Полный ребрендинг**: иконка огненного феникса, меню `FENIX GTX` (F1/F10), профиль драйвера `Fenix GTX (shader heap)`, проверка обновлений на `Sagzhan6213/FenixGTX`.

### `fenix-launcher.exe` (Tauri 2 + WebView2, RU / EN)
- **Автообновление с GitHub Releases** (`fenix-core.zip` и сам `fenix-launcher.exe`) с проверкой **SHA-256** (`SHA256SUMS.txt`), прогресс-баром, переключением каналов **Stable / Beta** и автоматическим бэкапом для отката в 1 клик.
- **Менеджер рантаймов** — сам скачивает официальные **AMD FSR 3.1.6**, **DirectX 12 Agility SDK 1.620.2**, **SDL3 3.4.20** и опциональный **NVIDIA DLSS / Streamline** с проверкой контрольных сумм.
- **Редактор настроек `settings.ini`** с пресетом **«🔥 GTX 6 ГБ»** в 1 клик (сохраняет все комментарии файла).
- **Аппаратная диагностика DXGI/D3D12** — показывает GPU, VRAM, DXR 1.1, Resizable BAR, CPU/RAM и статус кэша.
- **Инструменты** — кнопка `nv-profile --mb 2048` (с UAC), `clear-shaders`, `zip-logs`, быстрый доступ к папкам.

---

## 🚀 Быстрый старт / Quick Start

1. Скачай **`fenix-launcher.exe`** из [последнего релиза](https://github.com/Sagzhan6213/FenixGTX/releases/latest) и положи в пустую папку на SSD (путь без кириллицы, например `D:\Games\GTAVI\FenixGTX\`).
2. Запусти **`fenix-launcher.exe`**.
3. Нажми **«Установить Fenix Core и рантаймы»** (или на вкладке *Рантаймы* → *Установить все обязательные*) — лаунчер сам скачает `fenix-core.zip` (с `fenix.exe` + `drawn.bin`), FSR 3.1.6, D3D12 1.620.2 и SDL3, проверив SHA-256.
4. Укажи путь к `game_scarlett_master.exe`.
5. На вкладке **Инструменты** один раз нажми **«Применить nv-profile (2048 МБ)»** (для NVIDIA).
6. На вкладке **Настройки** выбери пресет **«🔥 Пресет GTX 6 ГБ»** (или настрой под свою карту) и жми **«ЗАПУСТИТЬ ИГРУ»**!
7. При первом запуске в окне **Preparing graphics programs** дождись хотя бы **5–10%** (~2–4 мин, вначале компилируются все 2 277 основных шейдеров мира из `drawn.bin`) или 100% один раз — и играй без фризов!

---

## 🔨 Сборка из исходников / Build from Source

- **Лаунчер:**
  ```powershell
  cd launcher\src-tauri
  cargo build --release
  ```
- **Ядро `fenix.exe`:** применить патч `patches/fenix-native.patch` и файлы из `patches/extra/` поверх `TrustNo1/Darner` (`b71ed85`), положить `assets/fenix.ico` в `apps/darner/darner.ico` и собрать с `DARNER_BUILD=v1.0.0`, `DARNER_BUILD_ID=v1.0.0`, `DARNER_NATIVE_LIST=...`.

## 📜 Лицензия / License

**GNU General Public License v3.0 or later (GPL-3.0-or-later)**. См. [LICENSE](LICENSE) и [CREDITS-FenixGTX.txt](CREDITS-FenixGTX.txt).  
Никакие файлы игры не распространяются в этом репозитории и релизах.
