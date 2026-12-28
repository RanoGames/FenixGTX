<p align="center">
  <img src="assets/fenix-logo.png" alt="Fenix GTX Logo" width="140" />
</p>

<h1 align="center">🔥 Fenix GTX Native & Launcher (v1.2.2)</h1>

<p align="center">
  <a href="https://t.me/fenixgtx"><img src="https://img.shields.io/badge/Telegram-@fenixgtx-26A5E4?style=for-the-badge&logo=telegram&logoColor=white" alt="Telegram @fenixgtx" /></a>
  <a href="https://github.com/Sagzhan6213/FenixGTX/releases/latest"><img src="https://img.shields.io/github/v/release/Sagzhan6213/FenixGTX?style=for-the-badge&color=ff5c1a" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-green?style=for-the-badge" alt="GPL-3.0" />
</p>

<p align="center">
  <strong>Оптимизированный нативный PC-рендер (Intel XeSS-SR 3.0.2 + Intel XeSS-FG 1.3.1 + XeLL 1.3.2 + AMD FSR 3.1.6 + обязательная предкомпиляция шейдеров) и автообновляемый лаунчер для «Шестёрочки» на видеокартах 6 ГБ VRAM / без DXR 1.1 (GTX 1660 / 1660 SUPER / 1660 Ti / GTX 10xx и выше) — без ухудшения графики.</strong><br/>
  <em>Optimized Native PC renderer (native Intel XeSS-SR 3.0.2 + Intel XeSS-FG 1.3.1 + XeLL 1.3.2 + AMD FSR 3.1.6 + mandatory 100% pre-play shader compilation) & self-updating desktop launcher for Shesterochka on 6 GB VRAM / non-DXR 1.1 GPUs — with zero visual degradation.</em>
</p>

<p align="center">
  📢 <strong>Новости, тесты и обновления в Telegram:</strong> <a href="https://t.me/fenixgtx">https://t.me/fenixgtx</a>
</p>

---

## 📊 Бенчмарки «Шестёрочки» (`DARNER_SCENE`, GTX 1660 SUPER 6 ГБ + i5-10600KF, 1080p, Balanced `1112×624`, Series S)

| Конфигурация / Сцена | Нативный / Итоговый FPS | 1% Low (p99) | VRAM (из ~5.0 ГБ) | Стабильность / артефакты |
|---|---:|---:|---:|---|
| Stock Classic Darner | 15 – 20 FPS | ~10 – 13 FPS | 5 043 МБ | Упор в VRAM, мерцания/пятна |
| Тестер до v1.1.0 (GTX 1660 SUPER, переполнение VRAM) | 8.3 – 18.0 FPS | < 10 FPS | 5 362 / 5 096 МБ | Фризы **800–1 414 мс** (`making textures 534 мс`) |
| **Fenix GTX — Intel XeSS-SR 3.0.2 Balanced (FG OFF)** | **24 – 25 FPS** *(нативный)* | **22 – 24 FPS** *(41–45 мс)* | **3 234 – 3 986 МБ** | Стабильный фреймтайм, запас >1 ГБ VRAM, **0 артефактов** |
| **Fenix GTX — AMD FSR 3.1.6 Balanced (FG OFF)** | **24 – 25 FPS** *(нативный)* | **21 – 23 FPS** *(43–47 мс)* | **3 314 – 3 950 МБ** | Ровная картинка без фризов |
| **v1.2.x — Intel XeSS-SR + XeSS-FG 1.3.1 (2×) + XeLL 1.3.2** | **48 – 52 FPS** *(база 24–25)* | **40–48 мс** | **3 971 – 4 240 МБ** | **0 ошибок XeLL, 0 «Создание шейдеров», 0 артефактов** |
| **v1.2.x — Intel XeSS-SR + AMD FSR 3.1.6 FG (2×)** | **48 – 52 FPS** *(база 24–25)* | **40–48 мс** | **3 962 – 4 100 МБ** | Живое переключение `XeSS-FG ↔ FSR FG` без перезапуска |

> **Замеры статтеров и шейдеров (v1.2.1):**
> - **Нативный FPS на GTX 1660 SUPER (1080p, Balanced, Series S):** **24–25 FPS** без просадок (с генерацией 2× — **48–52 FPS**)
> - **Ошибки XeLL:** `0` (`frame_id` строго монотонный)
> - **Всплывающие окна «Создание шейдеров» в игре:** `0` (`0 written` за всю игровую сессию!)
> - **`asleep until the card was so far` (WDDM paging):** `800–1 414 мс → 2.5–5.9 мс`
> - **`making textures`:** `48–534 мс → 0.9–3.0 мс`

---

## ✨ Возможности v1.2.2

### `fenix.exe` (Native Intel XeSS-SR 3.0.2 + XeSS-FG 1.3.1 + XeLL 1.3.2 + Mandatory Precompile)
- **Нативный генератор кадров Intel XeSS-FG 1.3.1 (`libxess_fg.dll`) + XeLL 1.3.2 (`libxell.dll`) без артефактов (`frame_generator = xess`)**:
  - Работает на **любых GPU с Shader Model 6.4+**, включая **GTX 1660 / 1660 SUPER / 1660 Ti** (2× AI-генерация кадров из 24–25 в ~48–52 FPS + снижение задержки ввода XeLL).
  - Живое переключение `XeSS-FG ↔ FSR 3.1 FG ↔ Off` прямо во время игры без перезапуска.
  - Чистая композиция HUD (`XEFG_SWAPCHAIN_UI_MODE_AUTO + ENABLED`, синхронный `RV_ONLY_NOW` copy на командном списке Present) — радар, текст и F9-оверлей остаются идеально чёткими без смазывания и артефактов.
  - Строгий порядок завершения SDK + автоматическая пауза NVIDIA Reflex при активном XeLL и монотонный `frame_id` (`0` ошибок XeLL).
- **Обязательная 100% предкомпиляция шейдеров ДО входа в игру (0 фризов «Создание шейдеров»)**:
  - Убрана кнопка «Играть сейчас» и пропуски по Enter/Space в обоих окнах предкомпиляции (`preload_ui` и `waiting`) — игра запускается автоматически только после 100% готовности шейдеров (при закрытии окна прогресс сохраняется).
  - Исправлен критический баг Windows `D3DSCache` с регистром пути (`d:\...` против `D:\...`), из-за которого кэш шейдеров на 1.15 ГБ не подхватывался и в игре вылезало «Создание шейдеров» — пути в лаунчере и `fenix.exe` принудительно канонизируются.
  - Обнулён допуск `LITTLE` и включён `created.bin` в проверку готовности — любые новые пайплайны докомпилируются за пару секунд до входа в игру.
- **Нативный Intel XeSS-SR 3.0.2 (`upscaler = xess`)** + **анти-фриз стек для 6 ГБ VRAM и ПК без Resizable BAR** (`set_beside(true)`, неблокирующий `CreateHeap`, ускоренный `Carrier`, пропуск 1 013 мёртвых RT-шейдеров без DXR 1.1, встроенный `usual.bin` + `drawn.bin`).

### `fenix-launcher.exe` v1.2.2 (Tauri 2 + WebView2, RU / EN)
- **Переключатели DLC (`Настройки → Игра → Дополнительный контент (DLC)`):** тумблеры **Ultimate Edition** (`9PN4LLBR8RCH`) и **Набор Vice City / Vice City Pack** (`9PLVSSH8849X`), передаваемые в `fenix.exe` через `DARNER_OWNED` (как в VODKA, с сохранением настроек F1-меню).
- **Единое обновление в 1 клик (`↓ Обновить до vX.Y.Z`)**: одна кнопка сама обновляет и `fenix.exe` (+ `drawn.bin`), и недостающие DLL Intel XeSS 3.0.2, и сам `fenix-launcher.exe` с проверкой SHA-256 и автоперезапуском.
- **Выбор генератора кадров `XeSS-FG` (Intel XeSS-FG 1.3 + XeLL)** в пресете `Balanced` и настройках графики, автоматическая проверка всех 3 DLL (`libxess.dll`, `libxess_fg.dll`, `libxell.dll`).
- **Кнопка Telegram-канала [`@fenixgtx`](https://t.me/fenixgtx)** в верхней панели и разделе «Помощь».
- **Обязательная предкомпиляция без кнопки обхода** + канонизация пути запуска (защита кэша `D3DSCache`).
- **Менеджер рантаймов с проверкой SHA-256** (Intel XeSS 3.0.2 SDK, AMD FSR 3.1.6, D3D12 1.620.2, SDL3 3.4.20, DLSS) и автообновление с GitHub Releases.

---

## 🚀 Быстрый старт / Quick Start

1. Скачай **`fenix-launcher.exe`** из [последнего релиза](https://github.com/Sagzhan6213/FenixGTX/releases/latest) и положи в чистую папку на SSD без кириллицы (например, `D:\Games\FenixGTX\`).  
   *(Если в папке раньше лежал OptiScaler `dxgi.dll` — удали его, иначе он перехватывает DXGI и вызывает фризы/артефакты!)*
2. Запусти **`fenix-launcher.exe`** (подписывайся на [**Telegram @fenixgtx**](https://t.me/fenixgtx) за новостями и сборками!).
3. На вкладке **СИСТЕМА / SYSTEM** нажми **«Установить всё»** — лаунчер скачает `fenix-core.zip` (`fenix.exe` + `drawn.bin`), **Intel XeSS 3.0.2** (`libxess.dll`, `libxess_fg.dll`, `libxell.dll`), **AMD FSR 3.1.6**, **D3D12 1.620.2** и **SDL3** с проверкой SHA-256.
4. Укажи путь к `game_scarlett_master.exe`.
5. **Обязательно для NVIDIA:** нажми один раз **«NVIDIA Driver Profile (2048 MiB)»** (с запросом UAC) — это увеличит кэш шейдеров драйвера с 256 МиБ до 2048 МиБ и уберёт фоновую перекомпиляцию!
6. На вкладке **НАСТРОЙКИ / SETTINGS** выбери пресет **Balanced** (**Intel XeSS Balanced + XeSS-FG 2× + XeLL**) или настрой вручную — и жми **`▶ PLAY`**!
7. При первом запуске дождись **100%** в окне подготовки шейдеров — игра запустится автоматически, а во время игры не будет ни одного фриза «Создание шейдеров».

---

## 🔨 Сборка из исходников / Build from Source

- **Лаунчер:**
  ```powershell
  cd launcher\src-tauri
  cargo build --release
  ```
- **Ядро `fenix.exe`:** применить патч `patches/fenix-native.patch` и файлы из `patches/extra/` поверх `TrustNo1/Darner` (`b71ed85`), положить `assets/fenix.ico` в `apps/darner/darner.ico` и запустить `build-native.bat` с `DARNER_BUILD=v1.2.0`, `DARNER_BUILD_ID=v1.2.0`, `DARNER_NATIVE_LIST=...`, `DARNER_NATIVE_USUAL=...`.

## 📜 Лицензия / License

**GNU General Public License v3.0 or later (GPL-3.0-or-later)**. См. [LICENSE](LICENSE) и [CREDITS-FenixGTX.txt](CREDITS-FenixGTX.txt).  
Никакие файлы игры не распространяются в этом репозитории и релизах.
