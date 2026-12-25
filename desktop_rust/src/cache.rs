//! Shared filesystem rules for cache previews and cleanup.
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

const MAX_DEPTH: usize = 64;

pub(crate) fn ordinary(meta: &fs::Metadata) -> bool {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
}

pub fn valid_dir(path: &Path) -> bool {
    path.is_absolute()
        && path.parent().is_some()
        && !path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        && path
            .ancestors()
            .all(|part| fs::symlink_metadata(part).is_ok_and(|m| m.is_dir() && ordinary(&m)))
}

pub fn explorer_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    (name.starts_with("thumbcache_") || name.starts_with("iconcache_"))
        && name.ends_with(".db")
        && fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && ordinary(&m))
}

#[derive(Debug, Default)]
pub struct Stats {
    pub files: usize,
    pub bytes: u64,
    pub skipped: usize,
}

pub fn inspect(dir: &Path) -> (usize, u64) {
    let stats = measure(dir);
    (stats.files, stats.bytes)
}

pub fn measure(dir: &Path) -> Stats {
    visit(dir, false, None)
}

pub fn clean(dir: &Path) -> Stats {
    visit(dir, true, None)
}

pub fn temp_files(dir: &Path, delete: bool) -> Stats {
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(86400);
    visit(dir, delete, Some(cutoff))
}

fn visit(dir: &Path, delete: bool, cutoff: Option<std::time::SystemTime>) -> Stats {
    let mut stats = Stats::default();
    if valid_dir(dir) {
        walk(dir, delete, 0, cutoff, &mut stats);
    } else {
        stats.skipped += 1;
    }
    stats
}

fn walk(
    dir: &Path,
    delete: bool,
    depth: usize,
    cutoff: Option<std::time::SystemTime>,
    stats: &mut Stats,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        stats.skipped += 1;
        return;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            stats.skipped += 1;
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            stats.skipped += 1;
            continue;
        };
        if !ordinary(&meta) {
            stats.skipped += 1;
            continue;
        }
        if meta.is_dir() {
            if depth >= MAX_DEPTH {
                stats.skipped += 1;
                continue;
            }
            let child = entry.path();
            walk(&child, delete, depth + 1, cutoff, stats);
            if delete && cutoff.is_none() {
                let _ = fs::remove_dir(child);
            }
        } else if meta.is_file() {
            if let Some(limit) = cutoff {
                if !meta.modified().is_ok_and(|time| time < limit) {
                    continue;
                }
            }
            if delete && fs::remove_file(entry.path()).is_err() {
                stats.skipped += 1;
                continue;
            }
            stats.files += 1;
            stats.bytes += meta.len();
        }
    }
}

impl Stats {
    pub fn add(&mut self, other: Self) {
        self.files += other.files;
        self.bytes += other.bytes;
        self.skipped += other.skipped;
    }

    pub fn summary(&self, lang: crate::i18n::Language) -> String {
        format!(
            "{} {} ({}). {} {}.",
            crate::i18n::t(lang, "Удалено файлов:", "Files deleted:"),
            self.files,
            crate::types::format_size_lang(self.bytes, lang),
            crate::i18n::t(lang, "Пропущено объектов:", "Entries skipped:"),
            self.skipped
        )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;

    pub struct Fixture(pub PathBuf);
    impl Fixture {
        pub fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "purge-{}-{}-{}",
                NEXT.fetch_add(1, Ordering::Relaxed),
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn temp_preserves_recent_files_and_directories() {
        let root = Fixture::new();
        let dir = root.0.join("active");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("new"), b"keep").unwrap();
        let old = dir.join("old");
        fs::write(&old, b"old").unwrap();
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(90000))
            .unwrap();
        for delete in [false, true] {
            let stats = temp_files(&root.0, delete);
            assert_eq!((stats.files, stats.bytes), (1, 3));
        }
        assert!(!old.exists());
        assert!(dir.join("new").exists());
    }

    #[test]
    fn rejects_relative_parent_and_volume_roots() {
        assert!(!valid_dir(Path::new(".")));
        assert!(!valid_dir(Path::new(r"C:\")));
        assert!(!valid_dir(&std::env::temp_dir().join("..")));
    }

    #[test]
    fn preview_matches_cleanup_at_depth_limit() {
        let root = Fixture::new();
        let mut dir = root.0.clone();
        for _ in 0..MAX_DEPTH {
            dir.push("d");
        }
        fs::create_dir_all(dir.join("extra")).unwrap();
        fs::write(dir.join("ok"), b"abc").unwrap();
        let beyond = dir.join("extra/keep");
        fs::write(&beyond, b"keep").unwrap();
        assert_eq!(inspect(&root.0), (1, 3));
        let result = clean(&root.0);
        assert_eq!((result.files, result.bytes, result.skipped), (1, 3, 1));
        assert!(beyond.exists());
    }

    #[test]
    fn locked_file_is_skipped_and_empty_file_counts() {
        let root = Fixture::new();
        let locked = root.0.join("locked");
        fs::write(&locked, b"abc").unwrap();
        fs::write(root.0.join("empty"), b"").unwrap();
        let _handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&locked)
            .unwrap();
        let result = clean(&root.0);
        assert_eq!((result.files, result.bytes, result.skipped), (1, 0, 1));
        assert!(locked.exists());
    }

    #[test]
    fn junction_is_skipped_as_root_ancestor_and_child() {
        let root = Fixture::new();
        let external = Fixture::new();
        let link = root.0.join("junction");
        fs::create_dir(external.0.join("nested")).unwrap();
        let keep = external.0.join("nested/keep");
        fs::write(&keep, b"outside").unwrap();
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:TEST_LINK -Target $env:TEST_TARGET | Out-Null"])
            .env("TEST_LINK",&link).env("TEST_TARGET",&external.0).status().unwrap();
        assert!(status.success());
        for path in [&root.0, &link, &link.join("nested")] {
            assert_eq!(inspect(path), (0, 0));
            assert_eq!(clean(path).skipped, 1);
        }
        assert_eq!(fs::read(keep).unwrap(), b"outside");
        fs::remove_dir(link).unwrap();
    }

    #[test]
    fn explorer_only_accepts_cache_databases() {
        let root = Fixture::new();
        for name in ["ICONCACHE_32.DB", "thumbcache_1.txt", "other.db"] {
            let path = root.0.join(name);
            fs::write(&path, b"").unwrap();
            assert_eq!(explorer_file(&path), name == "ICONCACHE_32.DB");
        }
        let folder = root.0.join("thumbcache_folder.db");
        fs::create_dir(&folder).unwrap();
        assert!(!explorer_file(&folder));
    }
}
