//! Persistent first detection and acknowledgement, separate from installation dates.
use crate::scanner::InstalledApp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

fn family(package: &str) -> Option<String> {
    let mut parts = package.rsplitn(5, '_');
    let publisher = parts.next()?;
    let _resource = parts.next()?;
    let _arch = parts.next()?;
    let version = parts.next()?;
    let name = parts.next()?;
    if publisher.is_empty()
        || name.is_empty()
        || version.split('.').count() != 4
        || !version.split('.').all(|part| part.parse::<u16>().is_ok())
    {
        return None;
    }
    Some(format!("{name}_{publisher}").to_lowercase())
}

pub fn key(app: &InstalledApp) -> String {
    if app.is_uwp {
        return format!(
            "store:{}",
            family(&app.package_full_name).unwrap_or_else(|| app.id.to_lowercase())
        );
    }
    if app.source_badge == "[Portable]" {
        return format!("portable:{}", app.id.to_lowercase());
    }
    if !app.registry_path.is_empty() {
        return format!("registry:{}", app.registry_path.to_lowercase());
    }
    format!("app:{}", app.id.to_lowercase())
}

#[derive(Default, Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct History {
    // None = baseline or acknowledged. Some = first time observed, still unread.
    entries: BTreeMap<String, Option<String>>,
    store_initialized: bool,
}

impl History {
    pub fn detected(&self, app: &InstalledApp) -> Option<&str> {
        self.entries.get(&key(app))?.as_deref()
    }

    fn observe(
        &mut self,
        apps: &[InstalledApp],
        legacy: Option<&HashSet<String>>,
        now: &str,
    ) -> usize {
        let baseline = self.entries.is_empty() && legacy.is_none();
        let mut added = 0;
        let has_store = apps.iter().any(|a| a.is_uwp);
        for app in apps {
            let id = key(app);
            if self.entries.contains_key(&id) {
                continue;
            }
            let known = legacy.is_some_and(|set| {
                set.contains(&app.name.to_lowercase()) || set.contains(&app.id.to_lowercase())
            });
            let unread = !(baseline || known || (app.is_uwp && !self.store_initialized));
            if unread {
                added += 1
            }
            self.entries.insert(id, unread.then(|| now.to_owned()));
        }
        self.store_initialized |= has_store;
        added
    }

    fn apply(&self, apps: &mut [InstalledApp]) {
        for app in apps {
            app.is_new = self.detected(app).is_some();
        }
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        let result = (|| {
            serde_json::to_writer(&mut file, self)?;
            file.flush()?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }

    fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::read(path) {
            Ok(data) => Ok(Some(serde_json::from_slice(&data)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn sync_at(apps: &mut [InstalledApp], legacy_path: &Path) -> io::Result<(Self, usize)> {
        let path = legacy_path.with_file_name("known_apps.v2.json");
        let previous = Self::read(&path)?;
        let mut history = previous.clone().unwrap_or_default();
        let mut legacy = None;
        if previous.is_none() {
            match fs::read(legacy_path) {
                Ok(data) => {
                    let old: HashSet<String> = serde_json::from_slice(&data)?;
                    let old: HashSet<_> = old.into_iter().map(|s| s.to_lowercase()).collect();
                    if !old.is_empty() {
                        // Older versions often wrote a Win32-only snapshot on first launch.
                        let families: HashSet<_> = old.iter().filter_map(|v| family(v)).collect();
                        history.store_initialized = !families.is_empty();
                        let portable_known = old.iter().any(|v| v.starts_with("portable_"));
                        for app in apps.iter() {
                            if (app.source_badge == "[Portable]" && !portable_known)
                                || (app.is_uwp
                                    && family(&app.package_full_name)
                                        .is_some_and(|id| families.contains(&id)))
                            {
                                history.entries.insert(key(app), None);
                            }
                        }
                        legacy = Some(old);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let added = history.observe(apps, legacy.as_ref(), &now);
        if !apps.is_empty() && previous.as_ref() != Some(&history) {
            history.save(&path)?;
        }
        history.apply(apps);
        Ok((history, added))
    }

    pub fn sync(apps: &mut [InstalledApp]) -> io::Result<(Self, usize)> {
        Self::sync_at(apps, &crate::scanner::get_known_apps_path())
    }

    pub fn dismiss(&mut self, apps: &mut [InstalledApp], only: Option<&str>) -> io::Result<()> {
        self.dismiss_at(
            apps,
            only,
            &crate::scanner::get_known_apps_path().with_file_name("known_apps.v2.json"),
        )
    }

    fn dismiss_at(
        &mut self,
        apps: &mut [InstalledApp],
        only: Option<&str>,
        path: &Path,
    ) -> io::Result<()> {
        let mut next = Self::read(path)?.ok_or(io::ErrorKind::NotFound)?;
        for app in apps.iter().filter(|a| a.is_new) {
            let id = key(app);
            if only.is_none_or(|target| target == id) {
                next.entries.insert(id, None);
            }
        }
        next.save(path)?;
        next.apply(apps);
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::Fixture;

    fn sample(id: &str) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            name: id.into(),
            version: String::new(),
            publisher: String::new(),
            install_date: String::new(),
            size_bytes: 0,
            install_location: String::new(),
            uninstall_string: String::new(),
            registry_path: String::new(),
            is_64bit: true,
            is_system_component: false,
            is_uwp: false,
            package_full_name: String::new(),
            display_icon: String::new(),
            is_new: false,
            source_badge: String::new(),
        }
    }

    fn store(id: &str) -> InstalledApp {
        InstalledApp {
            is_uwp: true,
            package_full_name: id.into(),
            ..sample(id)
        }
    }

    fn portable(id: &str) -> InstalledApp {
        InstalledApp {
            source_badge: "[Portable]".into(),
            ..sample(id)
        }
    }

    #[test]
    fn baseline_includes_all_sources_and_recognizes_updates() {
        let dir = Fixture::new();
        let path = dir.0.join("known_apps.json");
        let mut apps = vec![
            sample("Editor"),
            store("Acme.App_1.2.3.4_x64__vendor"),
            portable("portable_d:/x.exe"),
        ];
        assert_eq!(History::sync_at(&mut apps, &path).unwrap().1, 0);
        apps.reverse();
        apps[1] = store("Acme.App_2.0.0.1_arm64__vendor");
        apps[2].id = "EDITOR".into();
        assert_eq!(History::sync_at(&mut apps, &path).unwrap().1, 0);
        assert!(apps.iter().all(|a| !a.is_new));
        apps.push(store("Acme.App_2.0.0.1_arm64__other"));
        apps.push(portable("portable_d:/y.exe"));
        assert_eq!(History::sync_at(&mut apps, &path).unwrap().1, 2);
    }

    #[test]
    fn partial_acknowledgement_survives_restart_and_missing_source() {
        let dir = Fixture::new();
        let path = dir.0.join("known_apps.json");
        let v2 = dir.0.join("known_apps.v2.json");
        let mut apps = vec![sample("existing")];
        History::sync_at(&mut apps, &path).unwrap();
        apps.push(sample("a"));
        apps.push(InstalledApp {
            name: "a".into(),
            ..sample("b")
        });
        let (mut h, added) = History::sync_at(&mut apps, &path).unwrap();
        assert_eq!(added, 2);
        let date = h.detected(&apps[2]).unwrap().to_string();
        let first = key(&apps[1]);
        h.dismiss_at(&mut apps, Some(&first), &v2).unwrap();
        assert!(!apps[1].is_new && apps[2].is_new);
        History::sync_at(&mut apps[..1], &path).unwrap();
        let (mut h, added) = History::sync_at(&mut apps, &path).unwrap();
        assert_eq!(added, 0);
        assert_eq!(h.detected(&apps[2]), Some(date.as_str()));
        assert!(!apps[1].is_new && apps[2].is_new);
        h.dismiss_at(&mut apps, None, &v2).unwrap();
        History::sync_at(&mut apps, &path).unwrap();
        assert!(!apps.iter().any(|a| a.is_new));
    }

    #[test]
    fn reviewed_steam_and_portable_stay_hidden_after_restart() {
        let dir = Fixture::new();
        let path = dir.0.join("known_apps.json");
        let v2 = dir.0.join("known_apps.v2.json");
        let mut apps = vec![sample("existing")];
        History::sync_at(&mut apps, &path).unwrap();
        let mut game = sample("Steam App 42");
        game.source_badge = "[Steam]".into();
        let mut tool = sample("portable_tool.exe");
        tool.source_badge = "[Portable]".into();
        apps.extend([game, tool]);
        let (mut h, added) = History::sync_at(&mut apps, &path).unwrap();
        assert_eq!(added, 2);
        h.dismiss_at(&mut apps, None, &v2).unwrap();

        apps.reverse();
        apps[0].id = apps[0].id.to_uppercase();
        apps[1].version = "2".into();
        apps.push(sample("later"));
        let (_, added) = History::sync_at(&mut apps, &path).unwrap();
        assert_eq!(added, 1);
        assert!(apps[3].is_new);
        assert!(apps[..3].iter().all(|a| !a.is_new));
    }

    #[test]
    fn legacy_snapshot_excludes_late_sources_from_first_notification() {
        let dir = Fixture::new();
        let path = dir.0.join("known_apps.json");
        fs::write(&path, br#"["Editor"]"#).unwrap();
        let mut apps = vec![
            sample("editor"),
            store("Store_1.2.3.4_x64__pub"),
            portable("portable_x"),
            sample("new"),
        ];
        assert_eq!(History::sync_at(&mut apps, &path).unwrap().1, 1);
        assert!(apps[3].is_new);
        assert_eq!(fs::read_to_string(path).unwrap(), r#"["Editor"]"#);
    }

    #[test]
    fn corrupt_state_cannot_silently_clear_marks() {
        let dir = Fixture::new();
        let path = dir.0.join("known_apps.json");
        let v2 = dir.0.join("known_apps.v2.json");
        let mut apps = vec![sample("old")];
        History::sync_at(&mut apps, &path).unwrap();
        apps.push(sample("new"));
        let (mut h, _) = History::sync_at(&mut apps, &path).unwrap();
        fs::write(&v2, b"broken").unwrap();
        assert!(h.dismiss_at(&mut apps, None, &v2).is_err());
        assert!(History::sync_at(&mut apps, &path).is_err());
        assert!(apps[1].is_new);
        assert_eq!(fs::read(v2).unwrap(), b"broken");
    }
}
