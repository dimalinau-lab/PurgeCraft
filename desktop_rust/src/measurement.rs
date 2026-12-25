//! Background logical file sizes for distinct local installation roots.
use crate::{
    cache,
    scanner::{self, InstalledApp},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
};

fn normalized(path: &str) -> PathBuf {
    PathBuf::from(
        path.trim()
            .trim_matches('"')
            .replace('/', r"\")
            .to_lowercase(),
    )
}

fn targets(apps: &[InstalledApp]) -> Vec<(String, PathBuf)> {
    let roots: Vec<_> = apps
        .iter()
        .map(|app| normalized(&app.install_location))
        .collect();
    let mut shared = std::collections::HashSet::new();
    let mut seen = std::collections::HashSet::new();
    for root in &roots {
        if !seen.insert(root) {
            shared.insert(root);
        }
    }
    for root in &roots {
        for parent in root.ancestors().skip(1) {
            if let Some(other) = seen.get(&parent.to_path_buf()) {
                shared.insert(*other);
            }
        }
    }
    let blocked: Vec<_> = [
        "SystemRoot",
        "USERPROFILE",
        "ProgramData",
        "PUBLIC",
        "TEMP",
        "LOCALAPPDATA",
        "APPDATA",
    ]
    .iter()
    .filter_map(|name| std::env::var(name).ok())
    .map(|v| normalized(&v))
    .collect();
    let windows = std::env::var("SystemRoot").ok().map(|v| normalized(&v));
    apps.iter()
        .zip(&roots)
        .filter_map(|(app, root)| {
            if app.source_badge == "[Portable]"
                || !root.is_absolute()
                || root.to_string_lossy().starts_with(r"\\")
                || blocked.contains(root)
                || shared.contains(root)
                || windows.as_ref().is_some_and(|w| root.starts_with(w))
                || root.file_name().is_none_or(|name| {
                    matches!(
                        name.to_str(),
                        Some(
                            "steam"
                                | "windowsapps"
                                | "package cache"
                                | "installer"
                                | "programdata"
                                | "portableapps"
                                | "portable"
                                | "soft"
                        )
                    )
                })
            {
                return None;
            }
            Some((app.id.clone(), root.clone()))
        })
        .collect()
}

fn measure(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !cache::ordinary(&meta) {
        return None;
    }
    if meta.is_file() {
        return path
            .parent()
            .is_some_and(cache::valid_dir)
            .then_some(meta.len());
    }
    if !scanner::is_safe_app_dir(path)
        || path.join(".git").exists()
        || path.join("steamapps").is_dir()
    {
        return None;
    }
    let stats = cache::measure(path);
    (stats.skipped == 0 && stats.files > 0 && stats.bytes > 0).then_some(stats.bytes)
}

pub fn spawn_size_calculator(apps: &[InstalledApp], tx: Sender<(String, u64)>) {
    let targets = targets(apps);
    if targets.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .min(4)
            .min(targets.len());
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    while let Some((id, path)) = targets.get(next.fetch_add(1, Ordering::Relaxed)) {
                        // A refresh drops the old receiver. Stop before taking more work.
                        if tx.send((id.clone(), measure(path).unwrap_or(0))).is_err() {
                            break;
                        }
                    }
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::Fixture;
    #[test]
    #[ignore = "read-only measurement of installed programs"]
    fn inventory_coverage() {
        let baseline = scanner::scan_win32_apps();
        let mut apps = scanner::scan_installed_apps();
        let portable = scanner::scan_portable_apps(&[], &apps);
        let direct = apps.iter().filter(|a| a.size_bytes > 0).count();
        let games = apps
            .iter()
            .filter(|a| a.id.starts_with("steam_") || a.id.starts_with("epic_"))
            .count();
        let (tx, rx) = std::sync::mpsc::channel();
        spawn_size_calculator(&apps, tx);
        let mut measured = 0;
        for (id, bytes) in rx {
            if bytes > 0 {
                let app = apps.iter_mut().find(|a| a.id == id).unwrap();
                app.size_bytes = bytes;
                measured += 1;
            }
        }
        let known = apps.iter().filter(|a| a.size_bytes > 0).count();
        println!("COVERAGE registry={} library={} desktop_and_store={} portable={} initial_sizes={} measured={} final_sizes={}",
            baseline.len(),games,apps.len(),portable.len(),direct,measured,known);
        assert!(known >= direct);
    }

    #[test]
    fn file_is_not_parent_and_deep_files_count() {
        let tmp = Fixture::new();
        let file = tmp.0.join("program.exe");
        std::fs::write(&file, b"exe").unwrap();
        let deep = tmp.0.join("a/b/c/d/e/f/g/h/i/j/k/l");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("data"), b"12345").unwrap();
        assert_eq!(measure(&file), Some(3));
        assert_eq!(measure(&tmp.0), Some(8));
    }
}
