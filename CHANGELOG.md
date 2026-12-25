# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.3.1] - 2026-12-25

### Исправления
- После снятия последней отметки фильтр «Новое» исчезает. Если он был открыт, программа возвращается к списку «Все». После перезапуска фильтр остаётся скрытым до появления новых программ.
- В открытом фильтре «Новое» кнопка «Все просмотрены» теперь есть и рядом со счётчиком, если хватает места. На узком окне используйте кнопку внизу. Она снимает все отметки, включая скрытые поиском.

### Fixed
- Clearing the last unread mark hides the New filter and returns its view to All. The filter stays hidden after restart until new programs appear.
- In the New view, Mark all seen also appears next to the counter when space permits. The bottom button remains available in narrow windows. Both actions include programs hidden by search.

---

## [1.3.0] - 2026-12-25

### Что нового
- Поиск программ по нескольким словам, версии, издателю, пути и ID. Если ничего не найдено, PurgeCraft проверяет вторую раскладку RU/EN.
- Основной список учитывает библиотеки Steam и Epic Games, дополнительные записи реестра и перенесённые папки рабочего стола и загрузок. Размеры уточняются в фоне. Наведите указатель на размер, чтобы увидеть его источник.
- Фильтр «Новое» и обзор с датой обнаружения, источником и версией. Отметки сохраняются между запусками. При переносе программы сохраните файл `known_apps.v2.json` рядом с EXE.
- В очистке Windows появились дополнительные кэши браузеров и приложений, виджеты Windows, старые журналы и дампы. Можно проверить пути и выбрать только браузеры и приложения.
- В очистке шейдеров появился режим «Только DirectX». Закройте игры перед очисткой. При следующем запуске возможны задержки из-за повторной компиляции.
- Перед безвозвратным удалением проверьте список на экране подтверждения. Новые категории выключены по умолчанию. В Temp учитываются только файлы старше суток.

### Added
- Search across program names, publishers, versions, paths and IDs with an English/Russian keyboard layout fallback.
- Review newly detected programs, sort by detection date and mark entries as seen individually or together. Keep `known_apps.v2.json` beside the executable when moving the app.
- Review cleanup paths, select browser and app caches separately, or choose DirectX only in the GPU cleaner. Additional Windows diagnostics and cache groups are opt-in.

### Changed
- The main catalog includes Steam and Epic manifests, additional per-user registry entries and redirected Desktop and Downloads folders. Background measurements update the list and Treemap. Hover over a size for its source.
- System, developer and shader cleaners ask before permanent deletion, preserve selections on rescan and report skipped entries. Temp files must be older than 24 hours. Close games before clearing shaders, as recompilation can cause temporary stutter.

### Fixed
- Prevented false new-program alerts during initial scans and accidental dismissal of other unread entries.
- Fixed clipped Treemap actions, stale selections after filtering and false matches between different runtime builds.
- Added portable deletion confirmation and aligned cache preview and deletion rules for NTFS reparse points and nested folders.

---

## [1.2.0] - 2026-12-06

### Added
- **Update Integrity & Beta Channel**: Added pure-Rust FIPS 180-4 SHA-256 verification against `SHA256SUMS.txt` before applying self-updates and wired the `check_beta` prerelease update channel.
- **Safe Deletion Backups**: Added automatic `.reg` registry key export to `logs/backups/` (`backup_registry`) and Windows Recycle Bin deletion via `SHFileOperationW` (`use_recycle_bin`), with toggles in Settings and Removal Wizard.
- **Built-in XML Viewer & Traced Apps Manager**: Added modal XML Viewer (`S17`) with clipboard copy and file save, plus a Traced Programs Database manager for `traced_apps.json`.
- **Post-Tracker Binding & Related Packages**: Added `S15`/`S16` entry binding after installation tracking and `S18`/`S19` related/dependent package prompt on uninstall.
- **CLI Self-Uninstall (`--uninstall`)**: Wired `--uninstall` command-line handling for the Control Panel entry.

### Changed
- **Maximum Performance Optimization**:
  - Moved cold-start Win32/traced/known-app loading and icon extraction (`extract_app_icon`) to background worker threads so the window opens immediately with zero scroll stutter.
  - Parallelized Win32 registry hive scanning, Steam manifest pre-indexing, `scan_startup_items`, `scan_leftovers`, `scan_windows_services` (with static `shlwapi` linking), `spawn_size_calculator`, and lock-free `parallel_dir_stats` across system and dev cleaners.
  - Replaced `Get-AppxPackage` / `Get-ScheduledTask` with WinRT `PackageManager` and `Schedule.Service` COM, added zero-allocation ASCII case-insensitive search (`contains_ignore_case_fast`), and cached sorted Treemap lists.
- **HTML Audit Export**: Added native `rfd` Save File dialog, HTML escaping, full RU/EN localization, and Startup entries table to `export_html`.
- **Wired Existing Settings & Localization**: Connected `wizard_auto_start`, `popup_recent`, `show_recent_in_toolbar`, localized Explorer context menu labels, localized updater messages, and dynamic `CARGO_PKG_VERSION` in Control Panel registration.

### Fixed
- **XML Escaping & Batch Wizard State**: Added XML attribute/content escaping in `generate_traces_xml`, reset `wizard_phase` cleanly on batch leftover reviews, and ensured batch operations back up and remove Uninstall registry keys for all target apps.
- **Modal Keyboard Guards & Hotkeys**: Included all new modals in `any_modal_open` / `close_all_modals` (`Esc` and `Del` protection), wired `Ctrl+,` (Settings) and `Ctrl+4` (Install Tracker), added auto-advance process tracking to `Batch Uninstall Queue`, added confirmation dialog for deleting startup items, and localized Treemap tab and remaining status/busy messages.

---

## [1.1.1] - 2026-11-21

### Changed
- **Visual Polish & Clean Desktop Aesthetic**: Removed redundant emoji prefixes from toolbar actions, menus, context items, tab headers, and modal dialogs.
- **Subtitle Reflex Elimination**: Removed duplicate secondary subtitles across System Cleaner, Dev Cleaner, Services Manager, PATH Sanitizer, and GPU Shaders.
- **Engineering Terminology & De-hyping**:
  - Replaced informal wording in Services Manager with factual labels ("Services with missing binary", "Binary missing", "Remove entry").
  - Cleaned PATH Sanitizer status indicators to neutral sentence-case labels ("Missing", "Duplicate", "Exists").
  - Removed decorative icons and marketing badges from leftover traces and uninstallation wizard.
- **Search & Input Simplification**: Simplified search field placeholder and standardized clear/dock controls.
- **Layout Invariants**: Normalized margins and paddings to a 4/8px spatial grid and eliminated duplicate bold styling on headings.

---

## [1.1.0] - 2026-11-10

### Added
- **Movable & Resizable Windows**: All modal dialogs, confirmation prompts, and utility windows can now be dragged and manually resized.
- **Pop-Out OS Windows**: Working windows (Settings, Removal Wizard, Install Tracker, GPU Shaders, PATH Sanitizer, Portable Scanner, Runtime Analyzer, Winget Manager, System Cleaner, Dev Caches, Services Manager, and Updater) can be detached into standalone native Windows windows for multi-monitor use and docked back inside PurgeCraft.

### Changed
- **Toolbar & Settings**: Moved theme switching (`Dark`, `Light`, `System`) with live preview into `Settings -> Interface`, removed the toolbar logo/title block and top-bar theme button, and removed the descriptive text block from the `Help` menu.

### Fixed
- **Cross-App Leftovers & Process Detection**: Fixed leftover scanning and running-process checks affecting other still-installed programs with overlapping names.
- **Search Input & Hotkeys**: Fixed search field losing focus after the first character and prevented `Delete` from triggering uninstall while typing in text fields.
- **Program & Startup List Selection**: Fixed long program names blocking row clicks in the main and startup tables.
- **Install Tracker Scrolling & Baseline**: Fixed heavy scrolling lag on large installation logs and eliminated false logging of pre-existing files on startup.
- **Adaptive Windows & Text Overlap**: Fixed modal windows clipping outside smaller app windows, removed empty bottom padding across dialogs and Settings, and fixed text and badges overlapping action buttons in Winget Manager, Portable Scanner, Services Manager, GPU Shaders, Runtime Analyzer, System Cleaner, and Dev Caches.
- **UI & Stability**: Removed the missing-glyph square icon (`□`) in Settings, enforced symlink/junction safety during recursive folder cleanup, fixed icon/service metadata resource cleanup, and added stricter Windows service name validation.

---

## [1.0.4] - 2026-10-27

### Fixed
- **Chromium Keyboard Shortcuts Conflict**: Disabled `accesskit` in `eframe` to prevent unwanted Windows UI Automation (UIA) registration. Resolves an issue where running PurgeCraft in the background caused Chromium-based browsers (Chrome, Edge, Brave, Yandex Browser) to swallow/block all keyboard shortcuts (`Ctrl+T`, `Ctrl+W`, `Ctrl+C`, `Ctrl+V`, `Ctrl+1..9`, etc.).

### Changed
- **Binary Size & Performance Optimization**: Stripped over 1,000 lines of unused accessibility and UIA boilerplate dependencies, reducing the release binary size by over 400 KB and speeding up application cold start.

---

## [1.0.3] - 2026-10-21

### Added
- **Comprehensive RU/EN Localization**: Full bilingual support across the entire interface (Settings, Sidebar, Tools, System Cleaners, Developer Caches, Services Manager, Installation Tracker, Uninstallation Wizard, Dialogs, and Updater).
- **Live Reactive Language Preview**: Switching language in Settings immediately updates all labels, tabs, descriptions, and buttons without requiring an application restart.
- **Global Keyboard Shortcuts**: Standard desktop navigation shortcuts: F5 (refresh), Del (uninstall selected), Ctrl+F (focus search), Ctrl+1/2/3/4 (switch tabs), Ctrl+, (open settings), and Esc (clear search / close dialogs).
- **Localized Size Units & Metrics**: File sizes, item counts, and summaries dynamically format using language-specific units (B, KB, MB, GB vs B, KB, MB, GB).

### Changed
- **CI/CD Release Automation**: Updated GitHub Actions release workflow to use clean tag-based release titles.

### Fixed
- **Untranslated Utility Modals**: Resolved remaining hardcoded strings in GPU Shader cleaner, PATH sanitizer, Portable apps scanner, VC++/Java runtime duplicate detector, Winget manager, and reboot cleanup dialogs.

---

## [1.0.2] - 2026-10-21

### Added
- **Native Windows File & Folder Dialogs**: Integrated `rfd` for instant, non-blocking native Explorer dialogs in Add Startup Item, Install Tracker, and Portable Apps scanner.
- **Automated GitHub Release CI/CD**: Workflow `.github/workflows/release.yml` with automated builds and SHA-256 checksum generation on release tags.
- **Process Auto-Termination for Updates**: Winget updater automatically detects and gracefully stops active application processes before running in-place upgrades.

### Changed
- **Modular Frontend Architecture**: Refactored monolithic codebase into clean domain modules (`modals/`, `tabs/`, `cleaner.rs`, `types.rs`, `app.rs`).
- **Asynchronous Winget Manager**: Opening Winget Manager is now non-blocking with background thread scanning and UI spinner.
- **PATH Sanitizer UI Layout**: Expanded modal width to 780px and separated selection buttons from item counters to eliminate text overlaps.

### Fixed
- **Dead Package Removal (`0x800401f5 : Application not found`)**: Added cascading registry cleanup with UAC elevation support (`ShellExecuteExW` `runas`) when an uninstaller executable is missing from disk.
- **Winget Upgrade Error (Exit Code 1)**: Fixed Inno Setup silent update failures caused by active tray/background processes (e.g., ShareX).
- **Console Encoding**: Added `CP_OEMCP` (CP866) console decoding to eliminate garbled error messages from Winget/CLI tools on localized Windows installations.

---

## [1.0.1] - 2026-10-20

### Fixed
- Settings buttons alignment and layout responsiveness in windowed mode.
- System clean and dev cache deep scanning optimizations.

---

## [1.0.0] - 2026-10-20

### Added
- Initial public release of PurgeCraft uninstaller and Windows optimizer.
- Win32 and UWP app scanning, leftover deep scanner, services and zombie process manager.
