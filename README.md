<div align="center">

<img src="desktop_rust/icon.png" alt="PurgeCraft Logo" width="96" height="96" />

# PurgeCraft

**Clean-Room Native Windows Uninstaller & System Maintenance Suite in Pure Rust**  
*Переосмысление культового деинсталлятора программ в нативном приложении на чистом Rust*

[![Rust](https://img.shields.io/badge/Language-Rust-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg?style=flat-square&logo=windows)](https://microsoft.com/windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg?style=flat-square)](LICENSE)
[![GUI](https://img.shields.io/badge/GUI-egui%200.30-purple.svg?style=flat-square)](https://github.com/emilk/egui)

[English Documentation](#english) • [Документация на русском](#русский)

</div>

---

<a name="english"></a>
## English

A ground-up, clean-room, open-source reimagining of classic Windows uninstallers, written entirely in native Rust.

4-step residual trace wizard with Recycle Bin and automatic `.reg` backups, batch and forced uninstallation, real-time install tracker with built-in XML viewer, multi-drive Steam and Epic Games discovery, disk Treemap, Windows Services manager, GPU shader cleaner, and PATH sanitizer — packed into a single offline-first binary with zero Electron bloat and zero telemetry.

### Why PurgeCraft?

Most modern system utilities are either bloated web wrappers (Electron) that consume gigabytes of RAM or closed-source shareware loaded with background telemetry, subscriptions, and trial limits.

PurgeCraft is engineered in pure Rust directly against Windows Win32 APIs, offering instant startup, sub-millisecond in-memory search, and full transparency.

### Core Features

- **Lightning-Fast Registry Cleaner & Safety Backups:** Powered by native Win32 `RegDeleteTreeW` (`< 1ms`), automatic `.reg` backups in `logs/backups/`, Windows Recycle Bin support (`SHFileOperationW`), and delayed removal on reboot (`MoveFileExW`).
- **Deep Gaming Library Discovery:** Native parser for multi-drive Steam libraries (`libraryfolders.vdf`, `appmanifest_<id>.acf`) and Epic Games manifests, excluding icon cache false positives.
- **Universal Software Management & Disk Treemap:** Unified catalog covering Win32 (64/32-bit), Windows Store (UWP / AppX), and Portable executables, with drive filtering, related-component detection, and a visual Bento disk space Treemap.
- **Startup Manager & Impact Benchmark:** Inspects Registry (`Run`/`RunOnce`), Start Menu, and Windows Task Scheduler with startup impact rating, one-click toggle, add dialog, and confirmed deletion.
- **Install Tracker & Built-in XML Viewer:** Captures pre/post installation snapshots, supports multi-entry or custom binding, manages `traced_apps.json`, and provides an in-app XML viewer with clipboard copy and export.
- **System Cleaners & Developer Tools:** Deep System Cleaner, Dev Caches Cleaner, GPU Shader Cache Cleaner (NVIDIA/AMD/DirectX/Vulkan), Environment PATH Sanitizer, Runtime Duplicate Analyzer (VC++/Java/.NET), Windows Services manager, and Winget CLI integration.
- **Verified Self-Updater & Bilingual UI:** Supports stable and beta GitHub Releases with FIPS 180-4 SHA-256 verification against `SHA256SUMS.txt`, detachable OS windows, RU/EN live language switching, and Dark/Light/System themes.

### Keyboard Shortcuts

| Shortcut | Description |
|---|---|
| `F5` | Refresh installed software, startup, and portable lists |
| `Ctrl + F` | Focus search bar |
| `Ctrl + 1` | Switch to Uninstaller list view |
| `Ctrl + 2` | Switch to Disk Treemap view |
| `Ctrl + 3` | Switch to Startup Manager tab |
| `Ctrl + 4` | Open Install Tracker |
| `Ctrl + ,` | Open Settings |
| `Delete` | Uninstall selected application |
| `Escape` | Close open modals or clear search query |

### Build from Source

#### Prerequisites
- Windows 10 / 11 (64-bit)
- Rust 1.80+ (`stable-x86_64-pc-windows-msvc`)

```bash
git clone https://github.com/dimalinau-lab/PurgeCraft.git
cd PurgeCraft
cargo build --release --bin purgecraft --manifest-path desktop_rust/Cargo.toml
```

The compiled standalone executable will be located at:  
`desktop_rust/target/release/purgecraft.exe`

---

<a name="русский"></a>
## Русский

Созданная с нуля в «чистой комнате» альтернатива классическим деинсталляторам Windows с открытым исходным кодом, написанная целиком на нативном Rust.

4-этапный мастер удаления остатков с поддержкой Корзины и автоматических `.reg`-бэкапов, пакетное и принудительное удаление, монитор установки (Install Tracker) со встроенным просмотрщиком XML, сканер игр Steam и Epic на всех дисках, Treemap диска, менеджер служб Windows, очистка шейдеров GPU и санитайзер PATH — в одном автономном бинарнике без Electron и телеметрии.

### Почему PurgeCraft?

Большинство современных утилит превратились либо в тяжёлые веб-оболочки на Electron, либо в платные комбайны с триалами, рекламой и фоновыми службами.

PurgeCraft написан на чистом Rust с прямым использованием Win32 API: мгновенный старт, фильтрация списка менее чем за миллисекунду и полная прозрачность исходного кода.

### Основные возможности

- **Молниеносная зачистка и защита от ошибок:** Win32 `RegDeleteTreeW` (`< 1 мс`), автоматический экспорт `.reg`-бэкапов в `logs/backups/`, перемещение файлов в Корзину (`SHFileOperationW`) и отложенное удаление заблокированных файлов при перезагрузке (`MoveFileExW`).
- **Парсер библиотек Steam и Epic Games:** Сканирование библиотек Steam на всех дисках (`libraryfolders.vdf`, `appmanifest_<id>.acf`) и манифестов Epic Games без ложных срабатываний на кэш иконок.
- **Полный учёт ПО и Treemap диска:** Единый список для Win32 (64/32-бит), Windows Store (UWP / AppX) и Portable-программ, фильтр по дискам, поиск связанных компонентов и визуальный Bento-анализ дискового пространства.
- **Менеджер автозагрузки:** Реестр (`Run`/`RunOnce`), Меню Пуск и Планировщик задач Windows с оценкой влияния на старт, переключением, добавлением и подтверждением удаления.
- **Монитор установки и просмотрщик XML:** Снимки системы до/после инсталляции, привязка нескольких или кастомных записей, менеджер базы `traced_apps.json` и встроенный просмотрщик XML с копированием в буфер и сохранением.
- **Системная очистка и инструменты:** Очистка системного мусора и кэшей разработки, очистка шейдеров GPU (NVIDIA/AMD/DirectX/Vulkan), санитайзер `PATH`, анализатор дубликатов VC++/Java/.NET, менеджер служб Windows и интеграция с Winget CLI.
- **Автообновление с SHA-256 и RU/EN интерфейс:** Проверка стабильных и бета-релизов GitHub со сверкой SHA-256 по `SHA256SUMS.txt`, выносимые окна, мгновенное переключение русского/английского языков и светлая/тёмная/системная темы.

### Горячие клавиши

| Хоткей | Действие |
|---|---|
| `F5` | Обновить список программ, автозагрузки и portable-приложений |
| `Ctrl + F` | Переместить фокус в поле поиска |
| `Ctrl + 1` | Переключиться на список программ |
| `Ctrl + 2` | Переключиться на Treemap диска |
| `Ctrl + 3` | Переключиться на вкладку автозагрузки |
| `Ctrl + 4` | Открыть монитор установки (Install Tracker) |
| `Ctrl + ,` | Открыть настройки |
| `Delete` | Деинсталлировать выбранную программу |
| `Escape` | Закрыть модальные окна или очистить строку поиска |

### Сборка из исходников

#### Требования
- Windows 10 / 11 (64-бит)
- Rust 1.80+ (`stable-x86_64-pc-windows-msvc`)

```bash
git clone https://github.com/dimalinau-lab/PurgeCraft.git
cd PurgeCraft
cargo build --release --bin purgecraft --manifest-path desktop_rust/Cargo.toml
```

Готовый автономный исполняемый файл будет доступен по пути:  
`desktop_rust/target/release/purgecraft.exe`

---

## License / Лицензия

Distributed under the **MIT License**. See [LICENSE](LICENSE) for more information.  
Распространяется под свободной лицензией **MIT**. Подробности в файле [LICENSE](LICENSE).
