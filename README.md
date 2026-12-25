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
- **System Cleaners & Developer Tools:** Deep System Cleaner, Dev Caches Cleaner, GPU Shader Cache Cleaner (NVIDIA/AMD/DirectX/Vulkan), Environment PATH Sanitizer, Runtime Analyzer (matches by name, version and architecture), Windows Services manager, and Winget CLI integration.
  - GPU shader scans and cleanup run in the background. Supported caches include DirectX D3DSCache, AMD DxcCache and VkCache. Use **DirectX only** to leave OpenGL, Vulkan and compute caches untouched. Close games first. Shader recompilation may cause stutter on the next launch.
  - System cleanup uses the standard user folder `%LOCALAPPDATA%\Temp` and only targets `thumbcache_*.db` and `iconcache_*.db` in the Explorer cache. System, developer and GPU cleaners skip NTFS reparse points and report skipped entries during deletion. The size shown is the sum of deleted file sizes. Review the selection before permanent deletion. Selected directories are read again at cleanup time. User and Windows Temp files must have been last modified over 24 hours ago. Windows Update, Delivery Optimization and crash dumps are opt-in.
  - Windows System Clean sorts nonempty groups by size. Expand **Paths** before confirming. **Browsers and apps only** selects the web caches of Chrome, Edge, Brave, Firefox, Yandex Browser, Vivaldi, Discord, VS Code, Steam, Epic Games Launcher, Antigravity, Cursor and Slack. Close those apps first. Driver shader caches also appear in GPU Shaders, so don't add the two totals together.
  - Additional optional groups include user WER archives, Windows internet cache files older than 24 hours, and selected servicing logs and kernel dumps older than 14 days. Keep diagnostic files when investigating crashes or update issues.
- **Verified Self-Updater & Bilingual UI:** Supports stable and beta GitHub Releases with FIPS 180-4 SHA-256 verification against `SHA256SUMS.txt`, detachable OS windows, RU/EN live language switching, and Dark/Light/System themes.

### Finding programs and checking sizes

Search combines words across the name, publisher, version, source, paths and identifiers. For example, `7zip` matches `7-Zip`. If no direct results match, PurgeCraft also tries the other English or Russian keyboard layout without changing your input. The catalog also checks Steam and Epic manifests, the 32-bit user uninstall key and redirected Desktop and Downloads folders.

Hover over a size for its source. PurgeCraft measures files in accessible, distinct installation folders after scanning. If the folder is shared, inaccessible or only partly readable, the original estimate is retained when available. A dash means unknown. Totals estimate logical file sizes and may differ from the disk space recovered by uninstalling.

Windows Widgets cache, Windows Update SIH traces and browser or installer reports are optional cleanup groups. SIH traces, Crashpad dumps and selected Squirrel logs must be older than 14 days.

### Reviewing new programs

**New** shows programs first detected since the initial scan and still awaiting review. It clears the search and drive filter when opened. The **Detected** column sorts by first detection time. Hover over the date to see the time. **Review new** shows the source and version. Mark one program as seen there, in the sidebar or from the context menu. **Mark all seen** applies to all currently listed programs, including those outside the active filter. After the last mark is cleared, the New filter disappears and its view returns to All. Closing the review keeps unread marks. Automatic popups appear only on fresh detections and can be disabled in settings.

The first scan waits for Win32, Microsoft Store and portable results. The local history file `known_apps.v2.json` lives beside the executable and imports the previous `known_apps.json` without changing it. Keep the new file when moving the executable. A detection time is when PurgeCraft first saw an entry. Reinstalling with the same identity keeps the existing review status.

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
- **Системная очистка и инструменты:** Очистка системного мусора и кэшей разработки, очистка шейдеров GPU (NVIDIA/AMD/DirectX/Vulkan), санитайзер `PATH`, сравнение компонентов VC++/Java/.NET по названию, версии и архитектуре, менеджер служб Windows и интеграция с Winget CLI.
  - В окне «Шейдеры GPU» сканирование и очистка идут в фоне. Поддерживаются в том числе DirectX D3DSCache, AMD DxcCache и VkCache. Кнопка «Только DirectX» снимает отметки с OpenGL, Vulkan и вычислительного кэша. Закройте игры перед очисткой. При следующем запуске возможны задержки из-за повторной компиляции шейдеров.
  - Системная очистка использует стандартный каталог пользователя `%LOCALAPPDATA%\Temp` и только файлы `thumbcache_*.db` и `iconcache_*.db` в кэше Проводника. Очистители системы, средств разработки и GPU пропускают точки повторной обработки NTFS и показывают число пропусков при удалении. Размер означает сумму размеров удалённых файлов. Перед безвозвратным удалением проверьте список на экране подтверждения. Содержимое выбранных каталогов считывается повторно при очистке. В обеих папках Temp учитываются только файлы, изменённые более 24 часов назад. Загрузки Windows Update, кэш оптимизации доставки и дампы выбираются вручную.
  - В окне «Очистка системы Windows» самые крупные категории показаны первыми. Разверните «Пути» для проверки. Кнопка «Только браузеры и приложения» выбирает веб-кэши Chrome, Edge, Brave, Firefox, Яндекс Браузера, Vivaldi, Discord, VS Code, Steam, Epic Games Launcher, Antigravity, Cursor и Slack. Перед удалением закройте эти программы. Кэши драйверов также видны в «Шейдерах GPU», поэтому объёмы двух окон нельзя складывать.
  - Отдельно можно выбрать архивы пользовательских отчётов WER, временные интернет-файлы Windows старше суток, некоторые журналы обслуживания и дампы ядра старше 14 дней. Сохраните диагностические файлы, если разбираетесь со сбоями или проблемами обновления.
- **Автообновление с SHA-256 и RU/EN интерфейс:** Проверка стабильных и бета-релизов GitHub со сверкой SHA-256 по `SHA256SUMS.txt`, выносимые окна, мгновенное переключение русского/английского языков и светлая/тёмная/системная темы.

### Поиск программ и проверка размера

Слова запроса могут совпадать с разными полями одной программы. Поиск учитывает название, издателя, версию, источник, пути и идентификаторы. Запрос `7zip` находит `7-Zip`. Если совпадений нет, программа проверяет другую раскладку RU/EN. Например, `7яшз` тоже находит `7-Zip`. Сам запрос не меняется. В основной список включаются игры из манифестов Steam и Epic, записи из 32-битной ветки пользователя и portable-программы с перенесённого рабочего стола и из перенесённых загрузок.

Наведите указатель на размер, чтобы увидеть его источник. После сканирования PurgeCraft считает файлы в отдельных доступных папках установки. Если каталог общий, недоступен или прочитан частично, сохраняется исходная оценка при её наличии. Прочерк означает неизвестный размер. Сумма размеров файлов может отличаться от места, которое освободится при удалении.

Кэш виджетов Windows, журналы SIH и отчёты браузеров и установщиков выбираются отдельно. Для SIH, дампов Crashpad и отдельных журналов Squirrel действует порог в 14 дней.

### Как работает «Новое»

Фильтр **«Новое»** показывает программы, которые PurgeCraft впервые обнаружил после начальной проверки и которые вы ещё не отметили просмотренными. При входе сбрасываются поиск и фильтр диска. Нажмите «Найдено» для сортировки по времени обнаружения. Наведите указатель на дату, чтобы увидеть время. Дата установки остаётся в карточке программы.

Внизу окна нажмите **«Обзор новых»**, чтобы увидеть источник и версию. Снять одну отметку можно в обзоре, в боковой панели или через правую кнопку мыши. «Все просмотрены» снимает отметки со всего текущего списка, включая скрытые фильтром записи. В открытом фильтре «Новое» кнопка «Все просмотрены» также доступна рядом со счётчиком, если хватает места. После снятия последней отметки фильтр исчезает, а из «Нового» программа возвращается к списку «Все». Если просто закрыть обзор, отметки сохранятся. Автоматический обзор появляется только при новых обнаружениях. Его можно отключить в настройках деинсталлятора.

Первый запуск учитывает Win32, Microsoft Store и portable-программы. История хранится рядом с EXE в `known_apps.v2.json`. Старый `known_apps.json` используется для переноса данных и остаётся без изменений. При переносе программы скопируйте и новый файл истории. Повторная установка с тем же идентификатором сохраняет прежний статус.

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
