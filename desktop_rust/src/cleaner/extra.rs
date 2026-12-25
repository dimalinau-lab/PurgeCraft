//! Additional Windows cleanup targets. Each group is optional.
use super::{valid_dir, Stats, SystemCleanItem};
use crate::cache;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn group(id: &str, name: &str) -> SystemCleanItem {
    SystemCleanItem {
        id: id.into(),
        name: name.into(),
        category: String::new(),
        description: String::new(),
        paths: Vec::new(),
        file_count: 0,
        size_bytes: 0,
        selected: false,
    }
}

fn add(item: &mut SystemCleanItem, path: PathBuf, count: usize, bytes: u64) {
    if count > 0 && !item.paths.contains(&path) {
        item.paths.push(path);
        item.file_count += count;
        item.size_bytes += bytes;
    }
}

fn subdirs(root: &Path) -> Vec<PathBuf> {
    if !valid_dir(root) {
        return vec![];
    }
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| valid_dir(p))
        .collect()
}

fn web_cache(item: &mut SystemCleanItem, profile: &Path) {
    for suffix in [r"Cache\Cache_Data", "Code Cache", "GPUCache"] {
        let path = profile.join(suffix);
        let (count, bytes) = cache::inspect(&path);
        add(item, path, count, bytes);
    }
}

fn diagnostic_size(id: &str, path: &Path) -> Option<u64> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let parent = path.parent()?;
    let folder = parent.file_name()?.to_str()?.to_ascii_lowercase();
    let allowed = match id {
        "archives" => match folder.as_str() {
            "cbs" => {
                name.starts_with("cbspersist_")
                    && (name.ends_with(".cab") || name.ends_with(".log"))
            }
            "dism" => name == "dism.log.bak",
            "windowsupdate" => name.starts_with("windowsupdate.") && name.ends_with(".etl"),
            _ => false,
        },
        "sih_logs" => folder == "sih" && name.starts_with("sih.") && name.ends_with(".etl"),
        "old_reports" => match folder.as_str() {
            "squirreltemp" => matches!(
                name.as_str(),
                "squirrel-install.log" | "squirrelsetup.log" | "squirreltelemetry.log"
            ),
            "reports" => {
                name.ends_with(".dmp")
                    && parent
                        .parent()?
                        .file_name()?
                        .eq_ignore_ascii_case("Crashpad")
            }
            _ => false,
        },
        "kernel_dumps" => {
            name == "memory.dmp"
                || name.ends_with(".dmp")
                    && parent.ancestors().take(2).any(|p| {
                        p.file_name()
                            .is_some_and(|s| s.eq_ignore_ascii_case("LiveKernelReports"))
                    })
        }
        _ => false,
    };
    if !allowed || !valid_dir(parent) {
        return None;
    }
    let meta = fs::symlink_metadata(path).ok()?;
    (meta.is_file()
        && cache::ordinary(&meta)
        && meta.modified().ok()?.elapsed().ok()? > Duration::from_secs(14 * 86400))
    .then_some(meta.len())
}

pub(super) fn remove_diagnostic(id: &str, path: &Path) -> Stats {
    if let Some(bytes) = diagnostic_size(id, path) {
        if fs::remove_file(path).is_ok() {
            return Stats {
                files: 1,
                bytes,
                skipped: 0,
            };
        }
    }
    Stats {
        skipped: 1,
        ..Stats::default()
    }
}

fn diagnostic_dir(item: &mut SystemCleanItem, dir: &Path) {
    if !valid_dir(dir) {
        return;
    }
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if let Some(bytes) = diagnostic_size(&item.id, &path) {
            add(item, path, 1, bytes);
        }
    }
}

pub(super) fn append(
    items: &mut Vec<SystemCleanItem>,
    local: &Path,
    roaming: &Path,
    windows: &Path,
) {
    let mut logs = group("archives", "CBS / DISM / Windows Update");
    for folder in ["CBS", "DISM", "WindowsUpdate"] {
        diagnostic_dir(&mut logs, &windows.join("Logs").join(folder));
    }
    let mut sih = group("sih_logs", "SIH");
    diagnostic_dir(&mut sih, &windows.join(r"Logs\SIH"));
    let mut reports = group("old_reports", "Crashpad / Squirrel");
    diagnostic_dir(&mut reports, &local.join("SquirrelTemp"));
    let mut dumps = group("kernel_dumps", "LiveKernelReports / MEMORY.DMP");
    let memory = windows.join("MEMORY.DMP");
    if let Some(bytes) = diagnostic_size(&dumps.id, &memory) {
        add(&mut dumps, memory, 1, bytes);
    }
    let kernel = windows.join("LiveKernelReports");
    diagnostic_dir(&mut dumps, &kernel);
    for dir in subdirs(&kernel) {
        diagnostic_dir(&mut dumps, &dir);
    }
    let mut wer = group("user_wer", "WER");
    let path = local.join(r"Microsoft\Windows\WER\ReportArchive");
    let (n, b) = cache::inspect(&path);
    add(&mut wer, path, n, b);
    let mut internet = group("internet", "INetCache");
    let path = local.join(r"Microsoft\Windows\INetCache\IE");
    let stats = cache::temp_files(&path, false);
    add(&mut internet, path, stats.files, stats.bytes);
    items.extend([logs, dumps, wer, internet, sih]);

    for (id, name, root) in [
        (
            "yandex",
            "Yandex Browser",
            r"Yandex\YandexBrowser\User Data",
        ),
        ("vivaldi", "Vivaldi", r"Vivaldi\User Data"),
        ("edge", "Microsoft Edge", r"Microsoft\Edge\User Data"),
        ("chrome", "Google Chrome", r"Google\Chrome\User Data"),
        ("brave", "Brave", r"BraveSoftware\Brave-Browser\User Data"),
    ] {
        let mut item = group(id, name);
        diagnostic_dir(&mut reports, &local.join(root).join(r"Crashpad\reports"));
        for profile in subdirs(&local.join(root)) {
            let Some(name) = profile.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name == "Default"
                || name
                    .strip_prefix("Profile ")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                web_cache(&mut item, &profile);
            }
        }
        items.push(item);
    }
    items.push(reports);
    let mut epic = group("epic_web", "Epic Games Launcher");
    for dir in subdirs(&local.join(r"EpicGamesLauncher\Saved")) {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "webcache"
            || name
                .strip_prefix("webcache_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            web_cache(&mut epic, &dir);
        }
    }
    let mut antigravity = group("antigravity", "Antigravity");
    for folder in ["antigravity", "Antigravity IDE"] {
        web_cache(&mut antigravity, &roaming.join(folder));
    }
    items.extend([epic, antigravity]);
    let mut firefox = group("firefox", "Mozilla Firefox");
    for dir in subdirs(&local.join(r"Mozilla\Firefox\Profiles")) {
        let path = dir.join(r"cache2\entries");
        let (count, bytes) = cache::inspect(&path);
        add(&mut firefox, path, count, bytes);
    }
    items.push(firefox);
    for (id, name, root) in [
        ("widgets", "Widgets", local.join(r"Packages\MicrosoftWindows.Client.WebExperience_cw5n1h2txyewy\LocalState\EBWebView\Default")),
        ("cursor", "Cursor", roaming.join("Cursor")),
        ("slack", "Slack", roaming.join("Slack")),
        ("discord", "Discord", roaming.join("discord")),
        ("vscode", "Visual Studio Code", roaming.join("Code")),
        (
            "steam_web",
            "Steam Web",
            local.join(r"Steam\htmlcache\Default"),
        ),
    ] {
        let mut item = group(id, name);
        web_cache(&mut item, &root);
        items.push(item);
    }

    let mut dx = group("gpu_dx", "DirectX");
    let mut other = group("gpu_other", "OpenGL / Vulkan");
    for loc in crate::scanner::shader_locations(local, roaming) {
        // D3DSCache has its own existing entry. ComputeCache is not a graphics cache.
        if matches!(loc.id.as_str(), "dx_d3d" | "nvidia_compute") {
            continue;
        }
        let item = if loc.is_directx() {
            &mut dx
        } else {
            &mut other
        };
        add(
            item,
            PathBuf::from(loc.path),
            loc.file_count,
            loc.size_bytes,
        );
    }
    items.extend([dx, other]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::Fixture;
    use crate::cleaner::clean_system_clean_items;
    use std::time::SystemTime;

    fn file(root: &Path, relative: &str, days: u64) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = fs::File::create(&path).unwrap();
        file.set_len(11).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(days * 86400))
            .unwrap();
        path
    }

    fn scan(root: &Path) -> Vec<SystemCleanItem> {
        let mut items = Vec::new();
        append(&mut items, root, root, root);
        items.retain(|i| i.file_count > 0);
        assert!(items.iter().all(|i| !i.selected));
        items
    }

    #[test]
    fn extended_groups_respect_scope_and_age() {
        let root = Fixture::new();
        let widget = file(
            &root.0,
            r"Packages\MicrosoftWindows.Client.WebExperience_cw5n1h2txyewy\LocalState\EBWebView\Default\GPUCache\data",
            1,
        );
        let sih = file(&root.0, r"Logs\SIH\SIH.123.etl", 16);
        let report = file(
            &root.0,
            r"Google\Chrome\User Data\Crashpad\reports\a.dmp",
            15,
        );
        let log = file(&root.0, r"SquirrelTemp\SquirrelSetup.log", 20);
        for name in [
            r"Yandex\YandexBrowser\User Data\Default\Cache\Cache_Data\x",
            r"EpicGamesLauncher\Saved\webcache_4430\Code Cache\a",
            r"antigravity\GPUCache\data",
            r"Antigravity IDE\Cache\Cache_Data\x",
            r"Slack\GPUCache\one",
            r"Cursor\GPUCache\img",
            r"Vivaldi\User Data\Default\GPUCache\file",
        ] {
            file(&root.0, name, 1);
        }
        let keep = [
            r"EpicGamesLauncher\Saved\webcache_backup\GPUCache\user",
            r"EpicGamesLauncher\Saved\webcache_4430\Cookies",
            r"Antigravity IDE\User\settings.json",
            r"Logs\SIH\other.etl",
            r"SquirrelTemp\setup.exe",
            r"Google\Chrome\User Data\Crashpad\reports\notes.txt",
        ];
        for name in keep {
            file(&root.0, name, 20);
        }
        let fresh = file(&root.0, r"Logs\SIH\SIH.recent.etl", 2);
        let mut items = scan(&root.0);
        for item in &mut items {
            item.selected = item.is_web_cache();
        }
        assert_eq!(clean_system_clean_items(&items).files, 7);
        for path in [&widget, &sih, &report, &log] {
            assert!(path.exists());
        }
        let mut remaining = scan(&root.0);
        for item in &mut remaining {
            item.selected = true;
        }
        assert_eq!(clean_system_clean_items(&remaining).files, 4);
        for name in keep {
            assert!(root.0.join(name).exists());
        }
        assert!(fresh.exists());
    }

    #[test]
    fn web_preset_leaves_personal_data_and_shaders() {
        let root = Fixture::new();
        let remove = [
            r"Google\Chrome\User Data\Default\Cache\Cache_Data\block",
            r"Google\Chrome\User Data\Profile 2\Code Cache\js\entry",
            r"Microsoft\Edge\User Data\Default\GPUCache\data",
            r"BraveSoftware\Brave-Browser\User Data\Default\GPUCache\data",
            r"Mozilla\Firefox\Profiles\abc.default\cache2\entries\tmp",
            r"discord\Cache\Cache_Data\one",
            r"Code\Code Cache\two",
            r"Steam\htmlcache\Default\GPUCache\three",
        ];
        let keep = [
            r"Google\Chrome\User Data\Default\Network\Cookies",
            r"Google\Chrome\User Data\Default\Login Data",
            r"Google\Chrome\User Data\Default\History",
            r"Google\Chrome\User Data\Default\Service Worker\CacheStorage\offline",
            r"Google\Chrome\User Data\Profile Backup\GPUCache\data",
            r"Code\User\settings.json",
            r"discord\Local Storage\data",
            r"Mozilla\Firefox\Profiles\abc.default\cookies.sqlite",
            r"NVIDIA\DXCache\keep",
            r"NVIDIA\GLCache\keep",
            r"NVIDIA\ComputeCache\keep",
            r"D3DSCache\keep",
            r"Documents\GPUCache\data",
        ];
        for name in remove.iter().chain(&keep) {
            file(&root.0, name, 1);
        }
        let mut items = scan(&root.0);
        assert_eq!(items.len(), 9);
        for item in &mut items {
            item.selected = item.is_web_cache();
        }
        let stats = clean_system_clean_items(&items);
        assert_eq!((stats.files, stats.bytes, stats.skipped), (8, 88, 0));
        for name in keep {
            assert!(root.0.join(name).exists(), "{name}");
        }
        for name in remove {
            assert!(!root.0.join(name).exists(), "{name}");
        }
    }

    #[test]
    fn diagnostics_recheck_age_and_protect_active_logs() {
        let root = Fixture::new();
        let remove = [
            r"Logs\CBS\CbsPersist_123.cab",
            r"Logs\DISM\dism.log.bak",
            r"Logs\WindowsUpdate\WindowsUpdate.123.etl",
            r"MEMORY.DMP",
            r"LiveKernelReports\WATCHDOG\hw.dmp",
        ];
        let keep = [
            r"Logs\CBS\CBS.log",
            r"Logs\DISM\dism.log",
            r"Logs\WindowsUpdate\other.etl",
            r"LiveKernelReports\notes.txt",
        ];
        for name in remove.iter().chain(&keep) {
            file(&root.0, name, 20);
        }
        let recent = file(&root.0, r"Logs\CBS\CbsPersist_456.log", 2);
        let mut items = scan(&root.0);
        assert_eq!(items.iter().map(|i| i.file_count).sum::<usize>(), 5);
        for item in &mut items {
            item.selected = true;
        }
        let changed = file(&root.0, remove[0], 0);
        let stats = clean_system_clean_items(&items);
        assert_eq!((stats.files, stats.skipped), (4, 1));
        assert!(changed.exists() && recent.exists());
        for name in keep {
            assert!(root.0.join(name).exists());
        }
    }

    #[test]
    fn internet_and_wer_exclude_office_and_queued_reports() {
        let root = Fixture::new();
        let win = root.0.join(r"Microsoft\Windows");
        file(&win, r"WER\ReportArchive\old\report.wer", 3);
        file(&win, r"INetCache\IE\folder\old", 3);
        let queue = file(&win, r"WER\ReportQueue\queued.wer", 3);
        let office = file(&win, r"INetCache\Content.Word\draft.docx", 3);
        let recent = file(&win, r"INetCache\IE\fresh", 0);
        let mut items = scan(&root.0);
        for item in &mut items {
            item.selected = true;
        }
        assert_eq!(clean_system_clean_items(&items).files, 2);
        assert!(queue.exists() && office.exists() && recent.exists());
    }
}
