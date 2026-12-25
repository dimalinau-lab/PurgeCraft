use std::path::{Path, PathBuf};
use std::process::Command;
use std::collections::HashSet;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use winreg::enums::*;
use winreg::RegKey;
use serde::Deserialize;

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub install_date: String,
    pub size_bytes: u64,
    pub install_location: String,
    pub uninstall_string: String,
    pub registry_path: String,
    pub is_64bit: bool,
    pub is_system_component: bool,
    pub is_uwp: bool,
    pub package_full_name: String,
    pub display_icon: String,
    pub is_new: bool,
    pub source_badge: String, // e.g. "[Steam]", "[Epic]", "[Store]", "[Winget]", ""
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RunningProcessInfo {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StartupImpact {
    High,    // ⚡ Высокое (> 1-2 сек или тяжелый launcher/browser)
    Medium,  // 🟡 Среднее (0.3 - 1 сек, background sync, updater)
    Low,     // 🟢 Низкое (< 0.3 сек, легкие tray applets, native runners)
    None,    // ⚪ Не измерено
}

impl StartupImpact {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            StartupImpact::High => "Высокое",
            StartupImpact::Medium => "Среднее",
            StartupImpact::Low => "Низкое",
            StartupImpact::None => "Не измерено",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: String,           // e.g. "Реестр (Все пользователи)", "Реестр (Текущий)", "Меню Пуск", "Планировщик"
    pub source_type: String,      // "hklm_run", "hkcu_run", "startmenu", "taskscheduler"
    pub status: String,           // "enabled", "disabled"
    pub is_enabled: bool,
    pub run_as_admin: bool,
    pub raw_target: String,       // Registry val_name, full shortcut path, or task name
    pub impact: StartupImpact,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ShaderCacheLocation {
    pub id: String,
    pub name: String,
    pub vendor: String, // "DirectX", "NVIDIA", "AMD"
    pub path: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PathEntry {
    pub path: String,
    pub is_system: bool,
    pub exists: bool,
    pub is_duplicate: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PortableApp {
    pub name: String,
    pub exe_path: String,
    pub folder_path: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub modified_date: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RuntimeItem {
    pub family: String,      // "Visual C++", "Java", ".NET Runtime"
    pub version: String,
    pub arch: String,        // "x64", "x86"
    pub display_name: String,
    pub app_id: String,
    pub is_deprecated: bool,
    pub uninstall_string: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RuntimeFamilyGroup {
    pub family_name: String,
    pub items: Vec<RuntimeItem>,
    pub duplicate_count: usize,
    pub has_deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WingetAppItem {
    pub name: String,
    pub id: String,
    pub installed_version: String,
    pub available_version: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LeftoverTrace {
    pub id: String,
    pub app_id: String,
    pub trace_type: String, // "registry_key", "folder", "file", "appx_package"
    pub path: String,
    pub size_bytes: u64,
    pub confidence: u32,
    pub selected: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TracedApp {
    pub id: String,
    pub name: String,
    pub install_date: String,
    pub installer_path: String,
    pub traces: Vec<LeftoverTrace>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SystemSnapshot {
    pub timestamp: u64,
    pub uninstall_keys_hklm: HashSet<String>,
    pub uninstall_keys_hkcu: HashSet<String>,
    pub run_keys_hklm: HashSet<String>,
    pub run_keys_hkcu: HashSet<String>,
    pub software_subkeys_hklm: HashSet<String>,
    pub software_subkeys_hkcu: HashSet<String>,
    pub program_files_dirs: HashSet<String>,
    pub appdata_local_dirs: HashSet<String>,
    pub appdata_roaming_dirs: HashSet<String>,
    pub temp_items: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct TrackerLiveMsg {
    pub time: String,
    pub action: String,
    pub path: String,
}

#[derive(Deserialize)]
struct RawAppx {
    #[serde(default, rename = "Name")]
    name: String,
    #[serde(default, rename = "Version")]
    version: String,
    #[serde(default, rename = "Publisher")]
    publisher: String,
    #[serde(default, rename = "PackageFullName")]
    package_full_name: String,
    #[serde(default, rename = "InstallLocation")]
    install_location: String,
}

fn get_string_value(key: &RegKey, name: &str) -> String {
    key.get_value::<String, _>(name).unwrap_or_default()
}

fn get_u64_value(key: &RegKey, name: &str) -> u64 {
    key.get_value::<u32, _>(name).map(u64::from)
        .or_else(|_| key.get_value::<u64, _>(name))
        .unwrap_or_else(|_| get_string_value(key, name).trim().parse().unwrap_or(0))
}

pub fn clean_uwp_package_name(raw_name: &str) -> String {
    let trimmed = raw_name.trim();
    if !trimmed.contains('.') {
        return trimmed.to_string();
    }

    let mut s = trimmed;
    // Strip numeric publisher ID prefix like "40459File-New-Project.EarTrumpet" or "21090PaddyXu.QuickLook"
    if let Some(dot_pos) = s.find('.') {
        let prefix = &s[..dot_pos];
        if prefix.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            s = &s[dot_pos + 1..];
        }
    }

    let parts: Vec<&str> = s.split('.').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return trimmed.to_string();
    }
    if parts.len() == 1 {
        return parts[0].to_string();
    }

    let last_is_numeric = parts.last().map(|p| p.chars().all(|c| c.is_ascii_digit())).unwrap_or(false);

    if parts[0].eq_ignore_ascii_case("Microsoft")
        || parts[0].eq_ignore_ascii_case("MicrosoftCorporationII")
        || last_is_numeric
    {
        parts.join(" ")
    } else if parts.len() >= 2 {
        let last = parts.last().copied().unwrap_or("");
        if last.len() >= 3 {
            last.to_string()
        } else {
            parts.join(" ")
        }
    } else {
        parts.join(" ")
    }
}

pub fn scan_uwp_apps() -> Vec<InstalledApp> {
    let mut uwp_apps = Vec::new();

    // Query non-framework, non-system UWP packages via WinRT PackageManager (much faster than Get-AppxPackage)
    // Folder sizes are computed asynchronously in parallel by `spawn_size_calculator`.
    let cmd = r#"$pm=[Windows.Management.Deployment.PackageManager,Windows.Management.Deployment,ContentType=WindowsRuntime]::new();$pm.FindPackagesForUser('')|Where-Object{-not $_.IsFramework -and $_.SignatureKind -ne 'System'}|ForEach-Object{$v=$_.Id.Version;[PSCustomObject]@{Name=$_.Id.Name;Version="$($v.Major).$($v.Minor).$($v.Build).$($v.Revision)";Publisher=$_.Id.Publisher;PackageFullName=$_.Id.FullName;InstallLocation=$(try{$_.InstalledLocation.Path}catch{''})}}|ConvertTo-Json -Compress"#;
    let mut command = Command::new("powershell");
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let output = command
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", cmd])
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            let json_str = String::from_utf8_lossy(&out.stdout);
            let trimmed = json_str.trim();
            if !trimmed.is_empty() {
                let list: Vec<RawAppx> = if trimmed.starts_with('[') {
                    serde_json::from_str(trimmed).unwrap_or_default()
                } else if trimmed.starts_with('{') {
                    serde_json::from_str::<RawAppx>(trimmed)
                        .map(|item| vec![item])
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };

                uwp_apps.reserve(list.len());
                for item in list {
                    if item.name.is_empty() || item.package_full_name.is_empty() {
                        continue;
                    }

                    // Clean human-friendly name
                    let clean_name = clean_uwp_package_name(&item.name);

                    // Clean publisher string: extract CN value if present
                    let clean_publisher = if item.publisher.contains("CN=") {
                        item.publisher
                            .split(',')
                            .find(|p| p.trim().starts_with("CN="))
                            .map(|p| p.trim().replace("CN=", ""))
                            .unwrap_or_else(|| item.publisher.clone())
                    } else {
                        item.publisher.clone()
                    };

                    uwp_apps.push(InstalledApp {
                        id: item.package_full_name.clone(),
                        name: clean_name,
                        version: item.version,
                        publisher: clean_publisher,
                        install_date: "Магазин Windows".to_string(),
                        size_bytes: 0,
                        install_location: item.install_location,
                        uninstall_string: format!(
                            "powershell -NoProfile -Command \"Remove-AppxPackage -Package '{}'\"",
                            item.package_full_name
                        ),
                        registry_path: format!("AppX\\{}", item.package_full_name),
                        is_64bit: true,
                        is_system_component: false,
                        is_uwp: true,
                        package_full_name: item.package_full_name,
                        display_icon: String::new(),
                        is_new: false,
                        source_badge: "[Store]".to_string(),
                    });
                }
            }
        }
    }

    uwp_apps
}

pub fn get_steam_install_path() -> Option<String> {
    // Check HKCU\Software\Valve\Steam:SteamPath
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Valve\Steam") {
        if let Ok(path) = key.get_value::<String, _>("SteamPath") {
            let p = path.replace('/', "\\");
            if Path::new(&p).exists() {
                return Some(p);
            }
        }
    }
    // Check HKLM\SOFTWARE\WOW6432Node\Valve\Steam:InstallPath
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey_with_flags(r"SOFTWARE\WOW6432Node\Valve\Steam", KEY_READ | KEY_WOW64_32KEY) {
        if let Ok(path) = key.get_value::<String, _>("InstallPath") {
            if Path::new(&path).exists() {
                return Some(path);
            }
        }
    }
    for cand in [r"C:\Program Files (x86)\Steam", r"C:\Steam", r"D:\Steam"] {
        if Path::new(cand).exists() {
            return Some(cand.to_string());
        }
    }
    None
}

#[derive(Clone, Debug)]
pub struct SteamGameDetails {
    pub install_location: String,
    pub size_bytes: u64,
    #[allow(dead_code)]
    pub acf_path: Option<PathBuf>,
}

pub fn get_all_steam_library_folders() -> Vec<PathBuf> {
    let steam_path = match get_steam_install_path() {
        Some(p) => p,
        None => return Vec::new(),
    };

    let mut library_dirs = Vec::new();
    let main_pb = PathBuf::from(&steam_path);
    library_dirs.push(main_pb);

    let vdf_path = Path::new(&steam_path).join("steamapps").join("libraryfolders.vdf");
    if vdf_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&vdf_path) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("\"path\"") {
                    let parts: Vec<&str> = trimmed.split('"').collect();
                    if parts.len() >= 4 {
                        let raw_p = parts[3].replace(r"\\", r"\");
                        let pb = PathBuf::from(&raw_p);
                        if pb.exists() && !library_dirs.contains(&pb) {
                            library_dirs.push(pb);
                        }
                    }
                }
            }
        }
    }
    library_dirs
}

pub fn find_steam_game_details(steam_id: &str) -> Option<SteamGameDetails> {
    let clean_id = steam_id.trim();
    if clean_id.is_empty() {
        return None;
    }
    let manifest_name = format!("appmanifest_{}.acf", clean_id);

    for lib_dir in get_all_steam_library_folders() {
        let steamapps = lib_dir.join("steamapps");
        let acf = steamapps.join(&manifest_name);
        if acf.is_file() {
            if let Ok(content) = std::fs::read_to_string(&acf) {
                let mut installdir = String::new();
                let mut size_on_disk = 0u64;

                for line in content.lines() {
                    let l = line.trim();
                    if l.starts_with("\"installdir\"") {
                        let parts: Vec<&str> = l.split('"').collect();
                        if parts.len() >= 4 {
                            installdir = parts[3].to_string();
                        }
                    } else if l.starts_with("\"SizeOnDisk\"") {
                        let parts: Vec<&str> = l.split('"').collect();
                        if parts.len() >= 4 {
                            size_on_disk = parts[3].trim().parse::<u64>().unwrap_or(0);
                        }
                    }
                }

                let Some(common_dir) = steam_game_dir(&steamapps, &installdir) else { continue };
                let final_location = common_dir.to_string_lossy().to_string();
                let final_size = if size_on_disk > 0 {
                    size_on_disk
                } else if common_dir.exists() {
                    get_folder_size(&common_dir)
                } else {
                    0
                };

                return Some(SteamGameDetails {
                    install_location: final_location,
                    size_bytes: final_size,
                    acf_path: Some(acf),
                });
            }
        }
    }
    None
}

/// Pre-indexes all Steam `appmanifest_<id>.acf` files in a single pass across all Steam libraries.
fn build_steam_manifest_map() -> std::collections::HashMap<String, SteamGameDetails> {
    let mut map = std::collections::HashMap::new();
    for lib_dir in get_all_steam_library_folders() {
        let steamapps = lib_dir.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name_str) = file_name.to_str() else {
                continue;
            };
            let Some(id_part) = name_str.strip_prefix("appmanifest_").and_then(|s| s.strip_suffix(".acf")) else {
                continue;
            };
            let acf = entry.path();
            if let Ok(content) = std::fs::read_to_string(&acf) {
                let mut installdir = String::new();
                let mut size_on_disk = 0u64;
                for line in content.lines() {
                    let l = line.trim();
                    if l.starts_with("\"installdir\"") {
                        if let Some(val) = l.split('"').nth(3) {
                            installdir = val.to_string();
                        }
                    } else if l.starts_with("\"SizeOnDisk\"") {
                        if let Some(val) = l.split('"').nth(3) {
                            size_on_disk = val.trim().parse::<u64>().unwrap_or(0);
                        }
                    }
                }
                let Some(common_dir) = steam_game_dir(&steamapps, &installdir) else { continue };
                let final_location = common_dir.to_string_lossy().to_string();
                map.insert(
                    id_part.trim().to_string(),
                    SteamGameDetails {
                        install_location: final_location,
                        size_bytes: size_on_disk,
                        acf_path: Some(acf),
                    },
                );
            }
        }
    }
    map
}

fn scan_win32_hive(
    root_hive: winreg::HKEY,
    sub_path: &str,
    flags: u32,
    is_64: bool,
    steam_map: &std::collections::HashMap<String, SteamGameDetails>,
) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let root = RegKey::predef(root_hive);
    let open_flags = KEY_READ | flags;
    let Ok(uninstall_key) = root.open_subkey_with_flags(sub_path, open_flags) else {
        return apps;
    };
    let hive_str = if root_hive == HKEY_LOCAL_MACHINE { "HKLM" } else { "HKCU" };
    let actual_sub_path = if flags == KEY_WOW64_32KEY && root_hive == HKEY_LOCAL_MACHINE {
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
    } else {
        sub_path
    };

    for subkey_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
        let Ok(app_key) = uninstall_key.open_subkey_with_flags(&subkey_name, open_flags) else {
            continue;
        };
        let name = get_string_value(&app_key, "DisplayName");
        if name.trim().is_empty() {
            continue;
        }

        let version = get_string_value(&app_key, "DisplayVersion");
        let publisher = get_string_value(&app_key, "Publisher");
        let install_date = get_string_value(&app_key, "InstallDate");
        let location = expand_env_vars(get_string_value(&app_key, "InstallLocation").trim().trim_matches('"'));
        let uninstall_str = get_string_value(&app_key, "UninstallString");
        let size_kb = get_u64_value(&app_key, "EstimatedSize");
        let sys_comp = get_u64_value(&app_key, "SystemComponent") == 1;

        let display_icon = expand_env_vars(&get_string_value(&app_key, "DisplayIcon"));
        let mut clean_icon = if !display_icon.is_empty() {
            display_icon.trim().to_string()
        } else if !location.is_empty() {
            let p = Path::new(&location);
            if p.is_file() {
                location.trim().to_string()
            } else if let Ok(entries) = std::fs::read_dir(p) {
                entries
                    .flatten()
                    .find(|e| {
                        e.path()
                            .extension()
                            .map(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("ico"))
                            .unwrap_or(false)
                    })
                    .map(|e| e.path().to_string_lossy().to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        if clean_icon.is_empty() && !uninstall_str.is_empty() {
            let trimmed = uninstall_str.trim().trim_matches('"');
            let exe_candidate = crate::types::slice_through_ascii_ignore_case(trimmed, ".exe").unwrap_or("");
            if !exe_candidate.is_empty() && Path::new(exe_candidate).exists() {
                clean_icon = exe_candidate.to_string();
            }
        }

        let is_steam = subkey_name.starts_with("Steam App ") || uninstall_str.contains("steam://");
        let steam_id = if let Some(stripped) = subkey_name.strip_prefix("Steam App ") {
            Some(stripped.trim().to_string())
        } else if let Some(pos) = uninstall_str.find("steam://uninstall/") {
            let id_part = &uninstall_str[pos + "steam://uninstall/".len()..];
            let clean_id: String = id_part.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !clean_id.is_empty() { Some(clean_id) } else { None }
        } else {
            None
        };

        let raw_loc = if !location.trim().is_empty() {
            let loc = location.trim().to_string();
            let loc_low = loc.to_lowercase();
            if loc_low.ends_with(r"\steam\games") || loc_low.ends_with(r"/steam/games") {
                String::new()
            } else {
                loc
            }
        } else if !clean_icon.is_empty() {
            let f = clean_icon.rsplit_once(',').filter(|(_, idx)| idx.trim().parse::<i32>().is_ok())
                .map_or(clean_icon.as_str(), |(path, _)| path).trim().trim_matches('"');
            let parent = Path::new(f).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let parent_low = parent.to_lowercase();
            if parent_low.ends_with(r"\steam\games")
                || parent_low.ends_with(r"/steam/games")
                || (parent_low.contains("steam") && parent_low.ends_with(r"\games"))
            {
                String::new()
            } else {
                parent
            }
        } else if !uninstall_str.trim().is_empty() && !is_steam {
            let exe_candidate = crate::types::extract_exe_prefix(&uninstall_str);
            Path::new(exe_candidate).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            String::new()
        };

        let mut resolved_location = if !raw_loc.is_empty() {
            let p = Path::new(&raw_loc);
            if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = file_name.to_lowercase();
                if lower == "bin" || lower == "cmd" || lower == "x64" || lower == "x86" || lower == "app" {
                    p.parent().map(|parent| parent.to_string_lossy().to_string()).unwrap_or(raw_loc)
                } else {
                    raw_loc
                }
            } else {
                raw_loc
            }
        } else {
            String::new()
        };

        let mut size_bytes = size_kb.checked_mul(1024).filter(|n| *n < (1 << 50)).unwrap_or(0);
        if let Some(ref sid) = steam_id {
            if let Some(details) = steam_map.get(sid.as_str()) {
                if resolved_location.is_empty()
                    || !Path::new(&resolved_location).exists()
                    || resolved_location.to_lowercase().contains(r"\steam\games")
                {
                    resolved_location = details.install_location.clone();
                }
                if details.size_bytes > 0 {
                    size_bytes = details.size_bytes;
                }
            }
        }

        let reg_path = format!("{}\\{}\\{}", hive_str, actual_sub_path, subkey_name);
        let is_epic = publisher.to_lowercase().contains("epic games")
            || uninstall_str.contains("com.epicgames.launcher")
            || reg_path.contains("EpicGames");
        let source_badge = if is_steam {
            "[Steam]".to_string()
        } else if is_epic {
            "[Epic]".to_string()
        } else {
            String::new()
        };

        apps.push(InstalledApp {
            id: subkey_name,
            name: name.trim().to_string(),
            version: version.trim().to_string(),
            publisher: publisher.trim().to_string(),
            install_date: install_date.trim().to_string(),
            size_bytes,
            install_location: resolved_location,
            uninstall_string: uninstall_str.trim().to_string(),
            registry_path: reg_path,
            is_64bit: is_64,
            is_system_component: sys_comp,
            is_uwp: false,
            package_full_name: String::new(),
            display_icon: clean_icon,
            is_new: false,
            source_badge,
        });
    }
    apps
}

pub fn scan_win32_apps() -> Vec<InstalledApp> {
    let steam_map = build_steam_manifest_map();
    let (apps_64, apps_32, apps_cu, apps_cu32) = std::thread::scope(|s| {
        let h64 = s.spawn(|| {
            scan_win32_hive(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_WOW64_64KEY,
                true,
                &steam_map,
            )
        });
        let h32 = s.spawn(|| {
            scan_win32_hive(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_WOW64_32KEY,
                false,
                &steam_map,
            )
        });
        let hcu = s.spawn(|| {
            scan_win32_hive(
                HKEY_CURRENT_USER,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                0,
                true,
                &steam_map,
            )
        });
        let hcu32 = s.spawn(|| scan_win32_hive(
            HKEY_CURRENT_USER,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            0, false, &steam_map,
        ));
        (
            h64.join().unwrap_or_default(),
            h32.join().unwrap_or_default(),
            hcu.join().unwrap_or_default(),
            hcu32.join().unwrap_or_default(),
        )
    });

    let mut apps: Vec<InstalledApp> = Vec::new();
    let mut ids = HashSet::new();
    for mut app in apps_64.into_iter().chain(apps_32).chain(apps_cu).chain(apps_cu32) {
        if !ids.insert(app.id.to_lowercase()) {
            if apps.iter().any(|a| a.id.eq_ignore_ascii_case(&app.id)
                && a.name == app.name && a.version == app.version
                && a.install_location.eq_ignore_ascii_case(&app.install_location)
                && a.uninstall_string.eq_ignore_ascii_case(&app.uninstall_string)) {
                continue;
            }
            app.id = app.registry_path.clone();
            if !ids.insert(app.id.to_lowercase()) { continue; }
        }
        apps.push(app);
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

fn steam_game_dir(steamapps: &Path, install_dir: &str) -> Option<PathBuf> {
    let mut parts = Path::new(install_dir).components();
    let Some(std::path::Component::Normal(name)) = parts.next() else { return None };
    if parts.next().is_some() { return None; }
    let dir = steamapps.join("common").join(name);
    crate::cache::valid_dir(&dir).then_some(dir)
}

pub fn scan_desktop_apps() -> Vec<InstalledApp> {
    let mut apps = scan_win32_apps();
    let steam = scan_steam_library_games(&apps);
    apps.extend(steam);
    let epic = scan_epic_games(&apps);
    apps.extend(epic);
    apps
}

pub fn scan_steam_library_games(existing_apps: &[InstalledApp]) -> Vec<InstalledApp> {
    let mut new_steam_apps = Vec::new();
    let existing_names: HashSet<String> = existing_apps.iter().map(|a| a.name.to_lowercase()).collect();
    let mut existing_ids: HashSet<String> = existing_apps.iter().map(|a| a.id.to_lowercase()).collect();
    let mut locations: HashSet<String> = existing_apps.iter()
        .map(|a| a.install_location.trim_end_matches(['/', '\\']).to_lowercase()).collect();

    let steam_path = get_steam_install_path().unwrap_or_default();
    let library_dirs = get_all_steam_library_folders();
    if library_dirs.is_empty() {
        return new_steam_apps;
    }

    for lib_dir in library_dirs {
        let steamapps = lib_dir.join("steamapps");
        if !steamapps.exists() {
            continue;
        }

        if let Ok(entries) = std::fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
                    if file_name.starts_with("appmanifest_") && file_name.ends_with(".acf") {
                        if let Ok(acf_content) = std::fs::read_to_string(&p) {
                            let mut appid = String::new();
                            let mut name = String::new();
                            let mut installdir = String::new();
                            let mut size_bytes = 0u64;

                            for line in acf_content.lines() {
                                let l = line.trim();
                                if l.starts_with("\"appid\"") {
                                    let parts: Vec<&str> = l.split('"').collect();
                                    if parts.len() >= 4 { appid = parts[3].to_string(); }
                                } else if l.starts_with("\"name\"") {
                                    let parts: Vec<&str> = l.split('"').collect();
                                    if parts.len() >= 4 { name = parts[3].to_string(); }
                                } else if l.starts_with("\"installdir\"") {
                                    let parts: Vec<&str> = l.split('"').collect();
                                    if parts.len() >= 4 { installdir = parts[3].to_string(); }
                                } else if l.starts_with("\"SizeOnDisk\"") {
                                    let parts: Vec<&str> = l.split('"').collect();
                                    if parts.len() >= 4 {
                                        size_bytes = parts[3].trim().parse::<u64>().unwrap_or(0);
                                    }
                                }
                            }

                            if name.is_empty() || appid.is_empty() {
                                continue;
                            }

                            // Skip common steam redistributables
                            if appid == "228980" && name.contains("Steamworks") {
                                continue;
                            }

                            let app_id_str = format!("Steam App {}", appid);
                            if existing_ids.contains(&app_id_str.to_lowercase()) 
                                || existing_ids.contains(&format!("steam_{}", appid).to_lowercase())
                                || existing_names.contains(&name.to_lowercase()) 
                            {
                                continue;
                            }

                            if !appid.bytes().all(|b| b.is_ascii_digit()) { continue; }
                            let Some(common_dir) = steam_game_dir(&steamapps, &installdir) else { continue };
                            let location_str = common_dir.to_string_lossy().to_string();
                            if !locations.insert(location_str.to_lowercase()) || !existing_ids.insert(format!("steam_{appid}")) {
                                continue;
                            }

                            let icon = if common_dir.exists() {
                                if let Ok(dir_entries) = std::fs::read_dir(&common_dir) {
                                    dir_entries.flatten()
                                        .find(|e| e.path().extension().map(|ext| ext.eq_ignore_ascii_case("exe")).unwrap_or(false))
                                        .map(|e| e.path().to_string_lossy().to_string())
                                        .unwrap_or_else(|| format!(r"{}\steam.exe", steam_path))
                                } else {
                                    format!(r"{}\steam.exe", steam_path)
                                }
                            } else {
                                format!(r"{}\steam.exe", steam_path)
                            };

                            new_steam_apps.push(InstalledApp {
                                id: format!("steam_{}", appid),
                                name,
                                version: String::new(),
                                publisher: "Valve / Steam".to_string(),
                                install_date: "Steam".to_string(),
                                size_bytes,
                                install_location: location_str,
                                uninstall_string: format!("steam://uninstall/{}", appid),
                                registry_path: format!("Steam\\{}", appid),
                                is_64bit: true,
                                is_system_component: false,
                                is_uwp: false,
                                package_full_name: String::new(),
                                display_icon: icon,
                                is_new: false,
                                source_badge: "[Steam]".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    new_steam_apps
}

pub fn scan_epic_games(existing_apps: &[InstalledApp]) -> Vec<InstalledApp> {
    let mut epic_apps = Vec::new();
    let existing_names: HashSet<String> = existing_apps.iter().map(|a| a.name.to_lowercase()).collect();
    let mut seen = HashSet::new();
    let mut locations: HashSet<String> = existing_apps.iter()
        .map(|a| a.install_location.trim_end_matches(['/', '\\']).to_lowercase()).collect();
    let manifests_dir = std::env::var_os("ProgramData").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData")).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    if !manifests_dir.exists() {
        return epic_apps;
    }

    if let Ok(entries) = std::fs::read_dir(manifests_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().map(|e| e.eq_ignore_ascii_case("item")).unwrap_or(false) {
                if let Ok(content) = std::fs::read_to_string(&p) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                        let name = val["DisplayName"].as_str().unwrap_or_default().to_string();
                        let loc = val["InstallLocation"].as_str().unwrap_or_default().to_string();
                        let size = val["InstallSize"].as_u64().unwrap_or(0);
                        let app_name = val["AppName"].as_str().unwrap_or_default().to_string();

                        if !name.is_empty() && !app_name.is_empty() && !existing_names.contains(&name.to_lowercase())
                            && !val["bIsIncompleteInstall"].as_bool().unwrap_or(false)
                            && crate::cache::valid_dir(Path::new(&loc)) && is_safe_app_dir(Path::new(&loc))
                            && locations.insert(loc.trim_end_matches(['/', '\\']).to_lowercase())
                            && seen.insert(app_name.to_lowercase()) {
                            epic_apps.push(InstalledApp {
                                id: format!("epic_{}", app_name),
                                name,
                                version: val["AppVersionString"].as_str().unwrap_or_default().to_string(),
                                publisher: "Epic Games".to_string(),
                                install_date: "Epic Games".to_string(),
                                size_bytes: size,
                                install_location: loc.clone(),
                                uninstall_string: format!("com.epicgames.launcher://apps/{}?action=uninstall", app_name),
                                registry_path: format!("Epic\\{}", app_name),
                                is_64bit: true,
                                is_system_component: false,
                                is_uwp: false,
                                package_full_name: String::new(),
                                display_icon: String::new(),
                                is_new: false,
                                source_badge: "[Epic]".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    epic_apps
}

#[allow(dead_code)]
pub fn scan_installed_apps() -> Vec<InstalledApp> {
    let mut apps = scan_desktop_apps();
    apps.extend(scan_uwp_apps());
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

#[derive(Deserialize)]
struct RawTask {
    #[serde(default, rename = "TaskName")]
    task_name: String,
    #[serde(default, rename = "TaskPath")]
    task_path: String,
    #[serde(default, rename = "State")]
    state: i32,
    #[serde(default, rename = "Command")]
    command: String,
}

fn is_registry_run_disabled(root_hive: isize, val_name: &str) -> bool {
    let root = RegKey::predef(root_hive);
    let app_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    if let Ok(key) = root.open_subkey_with_flags(app_path, KEY_READ) {
        if let Ok(raw) = key.get_raw_value(val_name) {
            if !raw.bytes.is_empty() && raw.bytes[0] == 0x03 {
                return true;
            }
        }
    }
    false
}

pub fn calculate_startup_impact(name: &str, command: &str) -> StartupImpact {
    let lower_name = name.to_lowercase();
    let lower_cmd = command.to_lowercase();

    // High impact launchers, browsers, communication platforms, heavy developer tooling
    if lower_name.contains("steam") || lower_cmd.contains("steam")
        || lower_name.contains("discord") || lower_cmd.contains("discord")
        || lower_name.contains("epic") || lower_cmd.contains("epicgames")
        || lower_name.contains("chrome") || lower_cmd.contains("chrome")
        || lower_name.contains("edge") || lower_cmd.contains("msedge")
        || lower_name.contains("browser") || lower_cmd.contains("browser")
        || lower_name.contains("spotify") || lower_cmd.contains("spotify")
        || lower_name.contains("telegram") || lower_cmd.contains("telegram")
        || lower_name.contains("onedrive") || lower_cmd.contains("onedrive")
        || lower_name.contains("docker") || lower_cmd.contains("docker")
        || lower_name.contains("jetbrains") || lower_cmd.contains("rider")
        || lower_name.contains("electron") || lower_cmd.contains("teams")
        || lower_name.contains("slack") || lower_cmd.contains("battlenet")
        || lower_name.contains("wallpaper") || lower_cmd.contains("wallpaper")
    {
        return StartupImpact::High;
    }

    // Low impact native drivers, hotkeys, small helpers (checked before generic 'service' keyword)
    if lower_name.contains("realtek") || lower_cmd.contains("rtk")
        || lower_name.contains("audio") || lower_name.contains("sound")
        || lower_name.contains("nvidia") || lower_cmd.contains("nv")
        || lower_name.contains("intel") || lower_name.contains("amd")
        || lower_name.contains("hotkey") || lower_name.contains("touchpad")
    {
        return StartupImpact::Low;
    }

    // Medium impact updaters and sync agents
    if lower_name.contains("update") || lower_cmd.contains("update")
        || lower_name.contains("helper") || lower_cmd.contains("helper")
        || lower_name.contains("sync") || lower_cmd.contains("sync")
        || lower_name.contains("service") || lower_cmd.contains("service")
        || lower_name.contains("client") || lower_cmd.contains("client")
        || lower_name.contains("tray") || lower_cmd.contains("agent")
    {
        return StartupImpact::Medium;
    }

    // Executable file size heuristic if path exists
    let exe_path = crate::types::extract_exe_prefix(command);
    if let Ok(metadata) = std::fs::metadata(exe_path) {
        let size_mb = metadata.len() / (1024 * 1024);
        if size_mb >= 30 {
            return StartupImpact::High;
        } else if size_mb >= 5 {
            return StartupImpact::Medium;
        } else {
            return StartupImpact::Low;
        }
    }

    StartupImpact::Low
}

fn scan_startup_registry() -> Vec<StartupItem> {
    let mut items = Vec::new();
    let mut seen_ids = HashSet::new();
    let targets = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", "hklm_run", "Реестр (Все пользователи)", true),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", "hklm_run", "Реестр (Все пользователи, 32-бит)", true),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", "hkcu_run", "Реестр (Текущий пользователь)", false),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce", "hklm_runonce", "Реестр RunOnce", true),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce", "hkcu_runonce", "Реестр RunOnce", false),
    ];

    for (root_hive, sub_path, source_type, source_label, is_admin) in targets {
        let root = RegKey::predef(root_hive);
        if let Ok(key) = root.open_subkey_with_flags(sub_path, KEY_READ) {
            for (val_name, val_data) in key.enum_values().filter_map(|v| v.ok()) {
                let id = format!("{}_{}", source_type, val_name);
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                let disabled = is_registry_run_disabled(root_hive, &val_name);
                let cmd_str = val_data.to_string();
                let impact = calculate_startup_impact(&val_name, &cmd_str);
                items.push(StartupItem {
                    id,
                    name: val_name.clone(),
                    command: cmd_str,
                    source: source_label.to_string(),
                    source_type: source_type.to_string(),
                    status: if disabled { "disabled".to_string() } else { "enabled".to_string() },
                    is_enabled: !disabled,
                    run_as_admin: is_admin,
                    raw_target: val_name,
                    impact,
                });
            }
        }
    }
    items
}

fn scan_startup_folders() -> Vec<StartupItem> {
    let mut items = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut startup_dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        startup_dirs.push((format!(r"{}\Microsoft\Windows\Start Menu\Programs\Startup", appdata), "Меню Пуск (Пользователь)"));
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        startup_dirs.push((format!(r"{}\Microsoft\Windows\Start Menu\Programs\Startup", progdata), "Меню Пуск (Все пользователи)"));
    }

    for (dir_path, label) in startup_dirs {
        let p = Path::new(&dir_path);
        if let Ok(entries) = std::fs::read_dir(p) {
            for entry in entries.flatten() {
                let file_path = entry.path();
                if let Some(file_name) = file_path.file_name().and_then(|n| n.to_str()) {
                    if file_name.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    let is_disabled = file_name.ends_with(".disabled");
                    let clean_name = if is_disabled {
                        file_name.trim_end_matches(".disabled").to_string()
                    } else if let Some(ext_idx) = file_name.rfind('.') {
                        file_name[..ext_idx].to_string()
                    } else {
                        file_name.to_string()
                    };

                    let full_p = file_path.to_string_lossy().to_string();
                    let id = format!("startmenu_{}", clean_name);
                    if !seen_ids.insert(id.clone()) {
                        continue;
                    }
                    let impact = calculate_startup_impact(&clean_name, &full_p);
                    items.push(StartupItem {
                        id,
                        name: clean_name,
                        command: full_p.clone(),
                        source: label.to_string(),
                        source_type: "startmenu".to_string(),
                        status: if is_disabled { "disabled".to_string() } else { "enabled".to_string() },
                        is_enabled: !is_disabled,
                        run_as_admin: false,
                        raw_target: full_p,
                        impact,
                    });
                }
            }
        }
    }
    items
}

fn scan_startup_scheduled_tasks() -> Vec<StartupItem> {
    let mut items = Vec::new();
    let mut seen_ids = HashSet::new();

    // Lightweight Schedule.Service COM enumeration (avoids loading heavy ScheduledTasks CIM module)
    let ps_cmd = r#"$s=New-Object -ComObject Schedule.Service;$s.Connect();$out=New-Object System.Collections.Generic.List[object];function Walk($f){foreach($t in $f.GetTasks(0)){$p=$t.Path;if($p -notmatch '^\\Microsoft\\Windows\\'){ $act=($t.Definition.Actions|ForEach-Object{"$($_.Path) $($_.Arguments)".Trim()}) -join '; ';$dir=if($p -match '^(.*\\)[^\\]+$'){$matches[1]}else{'\'};$out.Add([PSCustomObject]@{TaskName=$t.Name;TaskPath=$dir;State=$(if($t.Enabled){3}else{1});Command=$act})}};foreach($sub in $f.GetFolders(0)){if($sub.Path -notmatch '^\\Microsoft\\Windows($|\\)'){Walk $sub}}};Walk $s.GetFolder('\');$out|ConvertTo-Json -Compress"#;
    let mut command = Command::new("powershell");
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    if let Ok(out) = command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", ps_cmd]).output() {
        if out.status.success() {
            let json_str = String::from_utf8_lossy(&out.stdout);
            let trimmed = json_str.trim();
            if !trimmed.is_empty() {
                let task_list: Vec<RawTask> = if trimmed.starts_with('[') {
                    serde_json::from_str(trimmed).unwrap_or_default()
                } else if trimmed.starts_with('{') {
                    serde_json::from_str::<RawTask>(trimmed).map(|t| vec![t]).unwrap_or_default()
                } else {
                    Vec::new()
                };

                for t in task_list {
                    if t.task_name.is_empty() {
                        continue;
                    }
                    let full_task_name = format!("{}{}", t.task_path, t.task_name);
                    let id = format!("task_{}", full_task_name);
                    if !seen_ids.insert(id.clone()) {
                        continue;
                    }
                    let is_enabled = t.state != 1;
                    let cmd_str = if t.command.is_empty() { t.task_name.clone() } else { t.command };
                    let impact = calculate_startup_impact(&t.task_name, &cmd_str);
                    items.push(StartupItem {
                        id,
                        name: t.task_name,
                        command: cmd_str,
                        source: "Планировщик заданий".to_string(),
                        source_type: "taskscheduler".to_string(),
                        status: if is_enabled { "enabled".to_string() } else { "disabled".to_string() },
                        is_enabled,
                        run_as_admin: true,
                        raw_target: full_task_name,
                        impact,
                    });
                }
            }
        }
    }
    items
}

pub fn scan_startup_items() -> Vec<StartupItem> {
    let (reg_items, folder_items, task_items) = std::thread::scope(|s| {
        let h1 = s.spawn(scan_startup_registry);
        let h2 = s.spawn(scan_startup_folders);
        let h3 = s.spawn(scan_startup_scheduled_tasks);
        (
            h1.join().unwrap_or_default(),
            h2.join().unwrap_or_default(),
            h3.join().unwrap_or_default(),
        )
    });

    let mut items = Vec::with_capacity(reg_items.len() + folder_items.len() + task_items.len());
    let mut seen_ids = HashSet::new();
    for batch in [reg_items, folder_items, task_items] {
        for item in batch {
            if seen_ids.insert(item.id.clone()) {
                items.push(item);
            }
        }
    }

    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

pub fn toggle_startup_item(item: &mut StartupItem) -> bool {
    let new_enabled = !item.is_enabled;
    match item.source_type.as_str() {
        "hklm_run" | "hkcu_run" => {
            let root_hive = if item.source_type == "hklm_run" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
            let root = RegKey::predef(root_hive);
            let app_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
            if let Ok((key, _)) = root.create_subkey(app_path) {
                let first_byte = if new_enabled { 0x02 } else { 0x03 };
                let data = vec![first_byte, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
                let reg_val = winreg::RegValue {
                    vtype: winreg::enums::REG_BINARY,
                    bytes: data,
                };
                if key.set_raw_value(&item.raw_target, &reg_val).is_ok() {
                    item.is_enabled = new_enabled;
                    item.status = if new_enabled { "enabled".to_string() } else { "disabled".to_string() };
                    return true;
                }
            }
        }
        "startmenu" => {
            let p = Path::new(&item.raw_target);
            if new_enabled {
                if item.raw_target.ends_with(".disabled") {
                    let new_path = item.raw_target.trim_end_matches(".disabled");
                    if std::fs::rename(p, new_path).is_ok() {
                        item.raw_target = new_path.to_string();
                        item.command = item.raw_target.clone();
                        item.is_enabled = true;
                        item.status = "enabled".to_string();
                        return true;
                    }
                }
            } else if !item.raw_target.ends_with(".disabled") {
                let new_path = format!("{}.disabled", item.raw_target);
                if std::fs::rename(p, &new_path).is_ok() {
                    item.raw_target = new_path.clone();
                    item.command = new_path;
                    item.is_enabled = false;
                    item.status = "disabled".to_string();
                    return true;
                }
            }
        }
        "taskscheduler" => {
            let action = if new_enabled { "/enable" } else { "/disable" };
            let mut cmd = Command::new("schtasks");
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Ok(out) = cmd.args(["/change", "/tn", &item.raw_target, action]).output() {
                if out.status.success() {
                    item.is_enabled = new_enabled;
                    item.status = if new_enabled { "enabled".to_string() } else { "disabled".to_string() };
                    return true;
                }
            }
        }
        _ => {}
    }
    false
}

pub fn delete_startup_item(item: &StartupItem) -> bool {
    match item.source_type.as_str() {
        "hklm_run" | "hkcu_run" | "hklm_runonce" | "hkcu_runonce" => {
            let sub_hive = if item.source_type.starts_with("hklm") { "HKLM" } else { "HKCU" };
            let key_name = if item.source_type.contains("runonce") { "RunOnce" } else { "Run" };
            let reg_path = format!(r"{}\SOFTWARE\Microsoft\Windows\CurrentVersion\{}", sub_hive, key_name);
            let mut cmd = Command::new("reg");
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.args(["delete", &reg_path, "/v", &item.raw_target, "/f"]).output().map(|o| o.status.success()).unwrap_or(false)
        }
        "startmenu" => {
            std::fs::remove_file(&item.raw_target).is_ok()
        }
        "taskscheduler" => {
            let mut cmd = Command::new("schtasks");
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.args(["/delete", "/tn", &item.raw_target, "/f"]).output().map(|o| o.status.success()).unwrap_or(false)
        }
        _ => false,
    }
}

pub fn add_startup_item(name: &str, path: &str, args: &str, hive_hklm: bool) -> bool {
    if name.trim().is_empty() || path.trim().is_empty() {
        return false;
    }
    let root_hive = if hive_hklm { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let root = RegKey::predef(root_hive);
    let run_path = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    if let Ok((key, _)) = root.create_subkey(run_path) {
        let cmd = if args.trim().is_empty() {
            format!("\"{}\"", path.trim().trim_matches('"'))
        } else {
            format!("\"{}\" {}", path.trim().trim_matches('"'), args.trim())
        };
        return key.set_value(name.trim(), &cmd).is_ok();
    }
    false
}

pub fn pick_file_dialog(filter_desc: &str, filter_ext: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new();
    let exts: Vec<&str> = filter_ext
        .split(';')
        .map(|s| s.trim().trim_start_matches('*').trim_start_matches('.'))
        .filter(|s| !s.is_empty())
        .collect();
    if !exts.is_empty() {
        dialog = dialog.add_filter(filter_desc, &exts);
    }
    let file = dialog.pick_file()?;
    Some(file.to_string_lossy().to_string())
}

pub fn pick_folder_dialog() -> Option<String> {
    let folder = rfd::FileDialog::new().pick_folder()?;
    Some(folder.to_string_lossy().to_string())
}


pub fn matches_app_token(candidate: &str, token: &str) -> bool {
    let c = candidate.trim().to_lowercase();
    let t = token.trim().to_lowercase();
    if c.is_empty() || t.is_empty() {
        return false;
    }
    // 1. Exact match
    if c == t {
        return true;
    }
    // 2. Strict word-boundary matching (starts/ends with delimiter or enclosed by delimiters)
    let seps = [' ', '-', '_', '.'];
    for &sep in &seps {
        let prefix = format!("{}{}", t, sep);
        if c.starts_with(&prefix) {
            return true;
        }
        let suffix = format!("{}{}", sep, t);
        if c.ends_with(&suffix) {
            return true;
        }
        let infix = format!("{}{}{}", sep, t, sep);
        if c.contains(&infix) {
            return true;
        }
    }
    false
}

pub fn get_app_tokens(app: &InstalledApp) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut add_token = |t: &str| {
        let clean = t.trim().trim_matches('"').trim_matches('\'');
        if clean.len() >= 3 && !tokens.iter().any(|existing: &String| existing.eq_ignore_ascii_case(clean)) {
            tokens.push(clean.to_string());
        }
    };

    add_token(&app.id);
    add_token(&app.name);

    let safe_name: String = app.name.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
    add_token(&safe_name);
    let safe_id: String = app.id.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
    add_token(&safe_id);

    let stop_words = [
        // Generic application/installer words
        "application", "app", "setup", "installer", "software", "suite", "version",
        "x64", "x86", "64-bit", "32-bit", "microsoft", "windows", "test", "demo",
        "free", "trial", "tool", "tools", "update", "client", "edition", "system", "package",
        // Categories, roles & common terms
        "studio", "code", "player", "game", "games", "gaming", "launcher", "desktop",
        "server", "service", "services", "center", "centre", "manager", "management",
        "utility", "helper", "engine", "platform", "network", "internet", "driver", "drivers",
        "visual", "runtime", "redistributable", "common", "shared", "support", "security",
        "protection", "antivirus", "editor", "viewer", "reader", "browser", "media", "audio",
        "video", "sound", "music", "controller", "config", "configuration", "assistant", "connect",
        "plus", "professional", "enterprise", "premium", "ultimate", "community",
        // Major vendors & ecosystems that should never be single-word tokens
        "adobe", "google", "valve", "steam", "epic", "jetbrains", "oracle", "nvidia",
        "intel", "amd", "electronic", "arts", "ubisoft", "blizzard", "sony", "apple",
        "asus", "gigabyte", "msi", "lenovo", "dell", "acer", "logitech", "corsair", "razer"
    ];
    for word in app.name.split_whitespace() {
        let clean_word: String = word.chars().filter(|c| c.is_alphanumeric()).collect();
        if clean_word.len() >= 4
            && !clean_word.chars().all(|c| c.is_ascii_digit())
            && !stop_words.contains(&clean_word.to_lowercase().as_str())
        {
            add_token(&clean_word);
        }
    }

    if !app.install_location.is_empty() {
        if let Some(leaf) = Path::new(&app.install_location).file_name().and_then(|n| n.to_str()) {
            let leaf_clean: String = leaf.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
            if leaf_clean.len() >= 4 && !stop_words.contains(&leaf_clean.to_lowercase().as_str()) {
                add_token(&leaf_clean);
            }
        }
    }

    tokens
}

pub fn build_app_leftover_targets(app: &InstalledApp, traced_apps: &[TracedApp]) -> Vec<(String, String)> {
    let mut targets: Vec<(String, String)> = Vec::new();
    let tokens = get_app_tokens(app);
    let safe_pub: String = app.publisher.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();

    // 1. UWP Packages
    if app.is_uwp && !app.package_full_name.is_empty() {
        targets.push(("appx_package".to_string(), app.package_full_name.clone()));
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let pkg_dir = format!("{}\\Packages", local_appdata);
            targets.push(("folder".to_string(), pkg_dir));
        }
    }

    // 2. Registry inspection paths
    let reg_hives = [
        (HKEY_CURRENT_USER, "HKEY_CURRENT_USER", "Software"),
        (HKEY_LOCAL_MACHINE, "HKEY_LOCAL_MACHINE", "SOFTWARE"),
        (HKEY_LOCAL_MACHINE, "HKEY_LOCAL_MACHINE", "SOFTWARE\\WOW6432Node"),
    ];

    for (_, hive_name, base) in &reg_hives {
        for tok in &tokens {
            targets.push(("registry_key".to_string(), format!("{}\\{}\\{}", hive_name, base, tok)));
            if !app.publisher.is_empty() && !app.publisher.eq_ignore_ascii_case("microsoft") {
                targets.push(("registry_key".to_string(), format!("{}\\{}\\{}\\{}", hive_name, base, app.publisher, tok)));
            }
            if !safe_pub.is_empty() && !safe_pub.eq_ignore_ascii_case("microsoft") && safe_pub != app.publisher {
                targets.push(("registry_key".to_string(), format!("{}\\{}\\{}\\{}", hive_name, base, safe_pub, tok)));
            }
        }
    }

    // Search subkeys of HKCU\Software and HKLM\SOFTWARE matching tokens with strict boundary
    for (hive_val, hive_name) in [(HKEY_CURRENT_USER, "HKEY_CURRENT_USER"), (HKEY_LOCAL_MACHINE, "HKEY_LOCAL_MACHINE")] {
        if let Ok(key) = RegKey::predef(hive_val).open_subkey("Software") {
            for sub in key.enum_keys().flatten() {
                let sub_clean = sub.trim();
                if tokens.iter().any(|tok| tok.len() >= 4 && matches_app_token(sub_clean, tok)) {
                    targets.push(("registry_key".to_string(), format!("{}\\{}\\{}", hive_name, "Software", sub)));
                }
            }
        }
    }

    // Uninstall keys in registry
    for tok in &tokens {
        targets.push(("registry_key".to_string(), format!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", tok)));
        targets.push(("registry_key".to_string(), format!("HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", tok)));
        targets.push(("registry_key".to_string(), format!("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", tok)));
    }
    if !app.registry_path.is_empty() {
        let full_reg = if app.registry_path.starts_with("HKLM\\") {
            format!("HKEY_LOCAL_MACHINE\\{}", &app.registry_path[5..])
        } else if app.registry_path.starts_with("HKCU\\") {
            format!("HKEY_CURRENT_USER\\{}", &app.registry_path[5..])
        } else {
            app.registry_path.clone()
        };
        targets.push(("registry_key".to_string(), full_reg));
    }

    // Run keys in registry with strict boundary matching
    for (hive_val, hive_name) in [(HKEY_CURRENT_USER, "HKEY_CURRENT_USER"), (HKEY_LOCAL_MACHINE, "HKEY_LOCAL_MACHINE")] {
        if let Ok(key) = RegKey::predef(hive_val).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
            for (val_name, _) in key.enum_values().flatten() {
                if tokens.iter().any(|tok| matches_app_token(&val_name, tok)) {
                    targets.push(("registry_key".to_string(), format!(r"{}\Software\Microsoft\Windows\CurrentVersion\Run -> {}", hive_name, val_name)));
                }
            }
        }
    }

    // 3. Filesystem inspection paths
    let appdata = std::env::var("APPDATA").ok();
    let localappdata = std::env::var("LOCALAPPDATA").ok();
    let userprofile = std::env::var("USERPROFILE").ok();
    let locallow = userprofile.as_ref().map(|p| format!(r"{}\AppData\LocalLow", p));
    let progdata = std::env::var("ProgramData").ok();
    let progfiles = std::env::var("ProgramFiles").ok();
    let progfiles_x86 = std::env::var("ProgramFiles(x86)").ok();
    let temp_dir = std::env::var("TEMP").ok();
    let win_temp = Some(r"C:\Windows\Temp".to_string());

    let base_dirs = [appdata, localappdata, locallow, progdata, progfiles, progfiles_x86, temp_dir, win_temp];
    for base_dir in base_dirs.into_iter().flatten() {
        for tok in &tokens {
            targets.push(("folder".to_string(), format!("{}\\{}", base_dir, tok)));
            if !app.publisher.is_empty() && !app.publisher.eq_ignore_ascii_case("microsoft") {
                targets.push(("folder".to_string(), format!("{}\\{}\\{}", base_dir, app.publisher, tok)));
            }
            if !safe_pub.is_empty() && !safe_pub.eq_ignore_ascii_case("microsoft") && safe_pub != app.publisher {
                targets.push(("folder".to_string(), format!("{}\\{}\\{}", base_dir, safe_pub, tok)));
            }
        }

        // Subdirectories in base_dir using strict boundary matching (prevents false matches like Barcode -> Code)
        if let Ok(entries) = std::fs::read_dir(&base_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if tokens.iter().any(|tok| tok.len() >= 4 && matches_app_token(&name, tok)) {
                    let is_dir = entry.metadata().map(|m| m.is_dir()).unwrap_or(false);
                    targets.push((if is_dir { "folder".to_string() } else { "file".to_string() }, p.to_string_lossy().to_string()));
                }
            }
        }
    }

    // Shortcuts: Desktop & Start Menu using strict boundary matching
    fn scan_shortcut_dir(dir: &Path, tokens: &[String], targets: &mut Vec<(String, String)>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.clone());
                if tokens.iter().any(|tok| tok.len() >= 3 && (matches_app_token(&stem, tok) || matches_app_token(&name, tok))) {
                    let is_dir = entry.metadata().map(|m| m.is_dir()).unwrap_or(false);
                    targets.push((if is_dir { "folder".to_string() } else { "file".to_string() }, p.to_string_lossy().to_string()));
                }
            }
        }
    }

    if let Some(ref user_prof) = userprofile {
        let desktop = Path::new(user_prof).join("Desktop");
        scan_shortcut_dir(&desktop, &tokens, &mut targets);
        for tok in &tokens {
            let dot_folder = Path::new(user_prof).join(format!(".{}", tok));
            if dot_folder.exists() {
                targets.push(("folder".to_string(), dot_folder.to_string_lossy().to_string()));
            }
        }
    }
    if let Ok(public_dir) = std::env::var("PUBLIC") {
        let pub_desktop = Path::new(&public_dir).join("Desktop");
        scan_shortcut_dir(&pub_desktop, &tokens, &mut targets);
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        let start_programs = Path::new(&ad).join(r"Microsoft\Windows\Start Menu\Programs");
        scan_shortcut_dir(&start_programs, &tokens, &mut targets);
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        let start_programs = Path::new(&pd).join(r"Microsoft\Windows\Start Menu\Programs");
        scan_shortcut_dir(&start_programs, &tokens, &mut targets);
    }

    // Install location
    if !app.install_location.is_empty() {
        targets.push(("folder".to_string(), app.install_location.clone()));
    }

    // Traced app tracks
    if let Some(traced) = traced_apps.iter().find(|t| t.name.eq_ignore_ascii_case(&app.name) || t.id == app.id) {
        for t in &traced.traces {
            targets.push((t.trace_type.clone(), t.path.clone()));
        }
    }

    // Steam game appmanifest_<appid>.acf file
    if app.id.starts_with("Steam App ") || app.source_badge == "[Steam]" {
        let steam_id = if app.id.starts_with("Steam App ") {
            app.id.trim_start_matches("Steam App ").trim()
        } else {
            ""
        };
        if !steam_id.is_empty() {
            for lib_dir in get_all_steam_library_folders() {
                let m = lib_dir.join("steamapps").join(format!("appmanifest_{}.acf", steam_id));
                if m.exists() {
                    targets.push(("file".to_string(), m.to_string_lossy().to_string()));
                }
            }

            if !app.install_location.is_empty() {
                let p = Path::new(&app.install_location);
                if let Some(common_dir) = p.parent() {
                    if common_dir.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("common")).unwrap_or(false) {
                        if let Some(steamapps) = common_dir.parent() {
                            let m = steamapps.join(format!("appmanifest_{}.acf", steam_id));
                            if m.exists() {
                                targets.push(("file".to_string(), m.to_string_lossy().to_string()));
                            }
                        }
                    }
                }
            }
        }
    }

    // Deduplicate targets
    let mut seen = HashSet::new();
    targets.retain(|(_, p)| seen.insert(p.to_lowercase()));
    targets
}

fn check_target_exists(
    t_type: &str,
    p_str: &str,
    app: &InstalledApp,
    out: &mut Vec<LeftoverTrace>,
) -> Option<LeftoverTrace> {
    if t_type == "folder" || t_type == "file" {
        let p = Path::new(p_str);
        if p.exists() {
            let is_dir = p.is_dir();
            // Critical safeguard: never delete protected/system/shared root directories!
            if is_dir && !is_safe_app_dir(p) {
                return None;
            }
            let norm = p_str.to_lowercase().replace('/', "\\");
            if !norm.ends_with("program files") && !norm.ends_with("windows") && !norm.ends_with("users") {
                let sz = if is_dir { get_folder_size(p) } else { p.metadata().map(|m| m.len()).unwrap_or(0) };
                
                let leaf = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                let app_id_lower = app.id.to_lowercase();
                let app_name_lower = app.name.to_lowercase();
                let is_exact = leaf == app_id_lower || leaf == app_name_lower 
                    || (!app.install_location.is_empty() && norm == app.install_location.to_lowercase().replace('/', "\\"));
                
                let confidence = if is_exact { 98 } else { 75 };
                let selected = is_exact || confidence >= 85;

                let trace = LeftoverTrace {
                    id: format!("fs_{}", p_str),
                    app_id: app.id.clone(),
                    trace_type: if is_dir { "folder".to_string() } else { "file".to_string() },
                    path: p_str.to_string(),
                    size_bytes: if sz > 0 { sz } else { app.size_bytes },
                    confidence,
                    selected,
                };
                out.push(trace.clone());
                return Some(trace);
            }
        }
    } else if t_type == "registry_key" {
        let last_part = p_str.rsplit('\\').next().unwrap_or("").to_lowercase();
        let app_id_lower = app.id.to_lowercase();
        let app_name_lower = app.name.to_lowercase();
        let is_exact = last_part == app_id_lower || last_part == app_name_lower
            || (!app.registry_path.is_empty() && p_str.eq_ignore_ascii_case(&app.registry_path));
        let confidence = if is_exact { 98 } else { 75 };
        let selected = is_exact || confidence >= 85;

        if p_str.contains(" -> ") {
            let parts: Vec<&str> = p_str.split(" -> ").collect();
            if parts.len() == 2 {
                if let Some((hive_predef, subkey)) = parse_reg_hive_and_sub(parts[0].trim()) {
                    let root = RegKey::predef(hive_predef);
                    if let Ok(key) = root.open_subkey_with_flags(&subkey, KEY_READ) {
                        if key.get_raw_value(parts[1].trim()).is_ok() {
                            let trace = LeftoverTrace {
                                id: format!("reg_{}", p_str),
                                app_id: app.id.clone(),
                                trace_type: "registry_key".to_string(),
                                path: p_str.to_string(),
                                size_bytes: 0,
                                confidence,
                                selected,
                            };
                            out.push(trace.clone());
                            return Some(trace);
                        }
                    }
                }
            }
        } else if let Some((hive_predef, subkey)) = parse_reg_hive_and_sub(p_str) {
            let root = RegKey::predef(hive_predef);
            if root.open_subkey_with_flags(&subkey, KEY_READ).is_ok() {
                let trace = LeftoverTrace {
                    id: format!("reg_{}", p_str),
                    app_id: app.id.clone(),
                    trace_type: "registry_key".to_string(),
                    path: p_str.to_string(),
                    size_bytes: 0,
                    confidence,
                    selected,
                };
                out.push(trace.clone());
                return Some(trace);
            }
        }
    } else if t_type == "appx_package" {
        let trace = LeftoverTrace {
            id: format!("uwp_pkg_{}", p_str),
            app_id: app.id.clone(),
            trace_type: "appx_package".to_string(),
            path: p_str.to_string(),
            size_bytes: app.size_bytes,
            confidence: 100,
            selected: true,
        };
        out.push(trace.clone());
        return Some(trace);
    }
    None
}

struct AppIdentity {
    id_lower: String,
    name_lower: String,
    reg_path_lower: String,
    install_dir_lower: String,
    names: Vec<String>,
}

const IDENTITY_GENERIC_STEMS: &[&str] = &[
    "uninstall", "unins000", "setup", "install", "installer", "updater", "update",
    "launcher", "helper", "application", "bin", "app", "client", "server", "service",
    "programs", "program files", "program files (x86)", "common files", "users",
    "appdata", "roaming", "local", "programdata", "start menu", "temp", "windows",
    "system32", "microsoft", "msiexec", "rundll32", "cmd", "powershell", "pwsh",
    "wscript", "cscript", "explorer", "common", "shared", "tools", "games",
];

fn normalize_fs_path_lower(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_lowercase()
}

fn push_unique_identity_name(names: &mut Vec<String>, candidate: &str) {
    let trimmed = candidate.trim().to_lowercase();
    if trimmed.len() >= 3
        && !IDENTITY_GENERIC_STEMS.contains(&trimmed.as_str())
        && !names.iter().any(|n| n == &trimmed)
    {
        names.push(trimmed);
    }
}

/// Normalizes an app display name by stripping trailing scope/arch parentheticals
/// (e.g., `(User)`, `(64-bit)`) and trailing dotted version tokens (`2.24.0`, `v1.2`).
fn normalize_app_base_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        let trimmed = s.trim_end();
        if let Some(open) = trimmed.rfind('(') {
            if trimmed.ends_with(')') && open > 0 {
                let prefix = trimmed[..open].trim_end();
                if prefix.chars().count() >= 2 {
                    s = prefix.to_string();
                    continue;
                }
            }
        }
        break;
    }

    let mut words: Vec<&str> = s.split_whitespace().collect();
    while words.len() > 1 {
        let last = words[words.len() - 1];
        let v_digits = last.strip_prefix(['v', 'V']).unwrap_or(last);
        let is_dotted_ver = v_digits.contains('.')
            && v_digits.chars().next().is_some_and(|c| c.is_ascii_digit())
            && v_digits
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c == '_');
        if is_dotted_ver {
            words.pop();
        } else {
            break;
        }
    }
    words.join(" ").to_lowercase()
}

fn resolve_effective_install_dir_lower(app: &InstalledApp) -> String {
    if !app.install_location.is_empty() {
        let norm = normalize_fs_path_lower(&app.install_location);
        if !norm.is_empty() && is_safe_app_dir(Path::new(&norm)) {
            return norm;
        }
    }
    for raw in [&app.display_icon, &app.uninstall_string] {
        let cleaned = raw.split(',').next().unwrap_or(raw).trim();
        if cleaned.is_empty() {
            continue;
        }
        let exe = crate::types::extract_exe_prefix(cleaned);
        if !exe.is_empty() {
            let exe_lower = exe.to_lowercase();
            if exe_lower.contains("\\package cache\\") {
                continue;
            }
            let p = Path::new(exe);
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ["msiexec", "rundll32", "cmd", "powershell", "pwsh", "wscript", "cscript"]
                .contains(&stem.as_str())
            {
                continue;
            }
            if let Some(parent) = p.parent() {
                if is_safe_app_dir(parent) {
                    return normalize_fs_path_lower(&parent.to_string_lossy());
                }
            }
        }
    }
    String::new()
}

fn build_app_identity(app: &InstalledApp) -> AppIdentity {
    let mut names = Vec::new();
    push_unique_identity_name(&mut names, &app.name);
    let base = normalize_app_base_name(&app.name);
    push_unique_identity_name(&mut names, &base);
    if let Some(open) = app.name.rfind('(') {
        if app.name.trim_end().ends_with(')') && open > 0 {
            push_unique_identity_name(&mut names, app.name[..open].trim());
        }
    }

    let install_dir_lower = resolve_effective_install_dir_lower(app);
    if !install_dir_lower.is_empty() {
        if let Some(leaf) = Path::new(&install_dir_lower).file_name().and_then(|n| n.to_str()) {
            push_unique_identity_name(&mut names, leaf);
        }
    }

    let icon_cleaned = app.display_icon.split(',').next().unwrap_or(&app.display_icon).trim();
    if !icon_cleaned.is_empty() {
        let exe = crate::types::extract_exe_prefix(icon_cleaned);
        if let Some(stem) = Path::new(exe).file_stem().and_then(|n| n.to_str()) {
            push_unique_identity_name(&mut names, stem);
        }
    }

    AppIdentity {
        id_lower: app.id.trim().to_lowercase(),
        name_lower: app.name.trim().to_lowercase(),
        reg_path_lower: app.registry_path.trim().to_lowercase(),
        install_dir_lower,
        names,
    }
}

fn build_other_app_identities(target: &AppIdentity, other_apps: &[InstalledApp]) -> Vec<AppIdentity> {
    other_apps
        .iter()
        .filter(|o| {
            let oid = o.id.trim().to_lowercase();
            let oname = o.name.trim().to_lowercase();
            oid != target.id_lower && oname != target.name_lower
        })
        .map(build_app_identity)
        .collect()
}

/// Scores how specifically a lowercase candidate segment matches an app identity:
/// `(2, len)` exact match, `(1, len)` separator-delimited token match, `(0, 0)` none.
fn best_identity_match_score(candidate_lower: &str, names: &[String]) -> (u8, usize) {
    let mut best = (0u8, 0usize);
    for name in names {
        if candidate_lower == name {
            best = best.max((2, name.len()));
        } else if matches_app_token(candidate_lower, name) {
            best = best.max((1, name.len()));
        }
    }
    best
}

fn is_candidate_claimed_by_other(
    candidate_lower: &str,
    target: &AppIdentity,
    other: &AppIdentity,
) -> bool {
    if candidate_lower.is_empty() || IDENTITY_GENERIC_STEMS.contains(&candidate_lower) {
        return false;
    }
    let target_score = best_identity_match_score(candidate_lower, &target.names);
    let other_score = best_identity_match_score(candidate_lower, &other.names);
    other_score > target_score
}

fn belongs_to_other_installed_app(
    trace: &LeftoverTrace,
    target: &AppIdentity,
    others: &[AppIdentity],
) -> bool {
    if others.is_empty() {
        return false;
    }

    if trace.trace_type == "registry_key" {
        let key_part = trace
            .path
            .split(" -> ")
            .next()
            .unwrap_or(&trace.path)
            .trim()
            .to_lowercase();
        let leaf = key_part.rsplit('\\').next().unwrap_or("");
        for other in others {
            if !other.reg_path_lower.is_empty()
                && other.reg_path_lower != target.reg_path_lower
                && (key_part == other.reg_path_lower
                    || key_part.starts_with(&format!("{}\\", other.reg_path_lower)))
            {
                return true;
            }
            if !other.id_lower.is_empty()
                && other.id_lower != target.id_lower
                && leaf == other.id_lower
            {
                return true;
            }
            if leaf != target.id_lower && is_candidate_claimed_by_other(leaf, target, other) {
                return true;
            }
        }
        return false;
    }

    if trace.trace_type != "folder" && trace.trace_type != "file" {
        return false;
    }

    let norm_path = normalize_fs_path_lower(&trace.path);
    let cand_path = Path::new(&norm_path);
    let raw_leaf = cand_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let stripped_leaf = if trace.trace_type == "file" {
        cand_path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or(&raw_leaf)
            .to_lowercase()
    } else {
        raw_leaf.clone()
    };

    for other in others {
        if !other.install_dir_lower.is_empty() && other.install_dir_lower != target.install_dir_lower {
            let other_path = Path::new(&other.install_dir_lower);
            if cand_path.starts_with(other_path) || other_path.starts_with(cand_path) {
                return true;
            }
        }
        if is_candidate_claimed_by_other(&stripped_leaf, target, other)
            || (raw_leaf != stripped_leaf && is_candidate_claimed_by_other(&raw_leaf, target, other))
        {
            return true;
        }
        // Also guard nested paths under another app's folder (e.g. `Start Menu\Programs\Antigravity IDE\foo.lnk`).
        if let Some(parent) = cand_path.parent() {
            if is_safe_app_dir(parent) {
                let parent_leaf = parent
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if is_candidate_claimed_by_other(&parent_leaf, target, other) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn scan_leftovers(app: &InstalledApp, other_apps: &[InstalledApp]) -> Vec<LeftoverTrace> {
    let targets = build_app_leftover_targets(app, &[]);
    let target_id = build_app_identity(app);
    let other_ids = build_other_app_identities(&target_id, other_apps);

    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(2, 8)
        .min(targets.len().max(1));

    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let chunks: Vec<Vec<LeftoverTrace>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..worker_count)
            .map(|_| {
                s.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let idx = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if idx >= targets.len() {
                            break;
                        }
                        let (ref t_type, ref p_str) = targets[idx];
                        let before_len = local.len();
                        if let Some(trace) = check_target_exists(t_type, p_str, app, &mut local) {
                            if belongs_to_other_installed_app(&trace, &target_id, &other_ids) {
                                local.truncate(before_len);
                            }
                        }
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });

    let mut traces = Vec::new();
    for mut chunk in chunks {
        traces.append(&mut chunk);
    }
    let mut seen = HashSet::new();
    traces.retain(|t| seen.insert(t.path.to_lowercase()));
    traces
}

pub fn get_folder_size_seq(path: &Path) -> u64 {
    get_folder_stats_seq(path, 0, 10).1
}

/// Fast sequential directory traversal returning `(file_count, total_bytes)`.
pub fn get_folder_stats_seq(path: &Path, depth: usize, max_depth: usize) -> (usize, u64) {
    if depth > max_depth {
        return (0, 0);
    }
    let mut files = 0usize;
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                let (c, s) = get_folder_stats_seq(&entry.path(), depth + 1, max_depth);
                files += c;
                total += s;
            } else if let Ok(meta) = entry.metadata() {
                files += 1;
                total += meta.len();
            }
        }
    }
    (files, total)
}

/// Lock-free parallel directory traversal using a shallow work-queue expansion + atomic worker pool.
pub fn parallel_dir_stats(roots: &[&Path], max_depth: usize) -> (usize, u64) {
    let mut files = 0usize;
    let mut total = 0u64;
    let mut subdirs: Vec<(std::path::PathBuf, usize)> = Vec::new();

    // Expand root level(s) to populate a parallel worklist
    for &root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    if max_depth >= 1 {
                        subdirs.push((entry.path(), 1));
                    }
                } else if let Ok(meta) = entry.metadata() {
                    files += 1;
                    total += meta.len();
                }
            }
        }
    }

    // If few top-level subdirs, expand one more level to improve parallelism on wide trees
    if subdirs.len() < 8 && max_depth >= 2 {
        let prev = std::mem::take(&mut subdirs);
        for (dir, d) in prev {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let Ok(ft) = entry.file_type() else {
                        continue;
                    };
                    if ft.is_symlink() {
                        continue;
                    }
                    if ft.is_dir() {
                        subdirs.push((entry.path(), d + 1));
                    } else if let Ok(meta) = entry.metadata() {
                        files += 1;
                        total += meta.len();
                    }
                }
            }
        }
    }

    if subdirs.is_empty() {
        return (files, total);
    }
    if subdirs.len() == 1 {
        let (ref p, d) = subdirs[0];
        let (c, s) = get_folder_stats_seq(p, d, max_depth);
        return (files + c, total + s);
    }

    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(2, 8)
        .min(subdirs.len());
    let next_idx = std::sync::atomic::AtomicUsize::new(0);

    let (sub_files, sub_bytes) = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut lf = 0usize;
                    let mut lb = 0u64;
                    loop {
                        let idx = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if idx >= subdirs.len() {
                            break;
                        }
                        let (ref p, d) = subdirs[idx];
                        let (c, sz) = get_folder_stats_seq(p, d, max_depth);
                        lf += c;
                        lb += sz;
                    }
                    (lf, lb)
                })
            })
            .collect();
        let mut af = 0usize;
        let mut ab = 0u64;
        for h in handles {
            if let Ok((lf, lb)) = h.join() {
                af += lf;
                ab += lb;
            }
        }
        (af, ab)
    });

    (files + sub_files, total + sub_bytes)
}

pub fn get_folder_size(path: &Path) -> u64 {
    parallel_dir_stats(&[path], 10).1
}

pub fn get_app_drive_letter(app: &InstalledApp) -> char {
    let loc = if !app.install_location.is_empty() {
        &app.install_location
    } else if !app.display_icon.is_empty() {
        app.display_icon.split(',').next().unwrap_or(&app.display_icon).trim().trim_matches('"')
    } else if !app.uninstall_string.is_empty() {
        app.uninstall_string.trim().trim_matches('"')
    } else {
        ""
    };

    let trimmed = loc.trim().trim_start_matches('"');
    let mut chars = trimmed.chars();
    if let (Some(c), Some(':')) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return c.to_ascii_uppercase();
        }
    }
    'C'
}

// --- GPU & DirectX Shader Cache Management ---

pub fn count_dir_files_and_size(dir: &Path) -> (usize, u64) {
    crate::cache::inspect(dir)
}

impl ShaderCacheLocation {
    pub fn is_directx(&self) -> bool {
        matches!(self.id.as_str(), "dx_d3d" | "dx_directx" | "nvidia_dxcache" | "amd_dxcache" | "amd_dxc")
    }
}

pub fn scan_shader_caches() -> Vec<ShaderCacheLocation> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    shader_locations(&local, &roaming)
}

pub(crate) fn shader_locations(local: &Path, roaming: &Path) -> Vec<ShaderCacheLocation> {
    let targets = [
        ("nvidia_dxcache", "NVIDIA DirectX Shader Cache (DXCache)", "NVIDIA", local.join(r"NVIDIA\DXCache")),
        ("nvidia_glcache", "NVIDIA OpenGL Cache (GLCache)", "NVIDIA", local.join(r"NVIDIA\GLCache")),
        ("nvidia_compute", "NVIDIA Compute Cache", "NVIDIA", roaming.join(r"NVIDIA\ComputeCache")),
        ("dx_d3d", "DirectX D3D Shader Cache", "DirectX", local.join("D3DSCache")),
        ("dx_directx", "DirectX Shader Cache", "DirectX", local.join("DirectXShaderCache")),
        ("amd_dxcache", "AMD Radeon DirectX Cache", "AMD", local.join(r"AMD\DxCache")),
        ("amd_dxc", "AMD Radeon DirectX (DxcCache)", "AMD", local.join(r"AMD\DxcCache")),
        ("amd_vk", "AMD Radeon Vulkan Cache", "AMD", local.join(r"AMD\VkCache")),
        ("amd_glcache", "AMD Radeon OpenGL Cache", "AMD", local.join(r"AMD\GLCache")),
    ];
    targets.into_iter().filter_map(|(id, name, vendor, path)| {
        let path = path.to_str()?;
        let (file_count, size_bytes) = crate::cache::inspect(Path::new(path));
        (file_count > 0).then(|| ShaderCacheLocation {
            id: id.into(), name: name.into(), vendor: vendor.into(),
            path: path.into(), file_count, size_bytes, selected: id != "nvidia_compute",
        })
    }).collect()
}

pub fn delete_dir_contents_safe(dir: &Path, deleted_files: &mut usize, deleted_bytes: &mut u64) {
    let stats = crate::cache::clean(dir);
    *deleted_files += stats.files;
    *deleted_bytes += stats.bytes;
}

pub struct ShaderResult {
    pub locations: Vec<ShaderCacheLocation>,
    pub cleaned: Option<crate::cache::Stats>,
}

pub fn clear_shader_cache_targets(targets: &[ShaderCacheLocation]) -> crate::cache::Stats {
    let mut total = crate::cache::Stats::default();
    for loc in targets.iter().filter(|loc| loc.selected) {
        total.add(crate::cache::clean(Path::new(&loc.path)));
    }
    total
}

pub fn refresh_shaders(previous: &[ShaderCacheLocation], clean: bool) -> ShaderResult {
    let cleaned = clean.then(|| clear_shader_cache_targets(previous));
    let mut locations = scan_shader_caches();
    preserve_shader_selection(previous, &mut locations);
    ShaderResult { locations, cleaned }
}

fn preserve_shader_selection(previous: &[ShaderCacheLocation], locations: &mut [ShaderCacheLocation]) {
    if !previous.is_empty() {
        for loc in locations {
            loc.selected = previous.iter().any(|old| old.selected && old.path == loc.path);
        }
    }
}

// ============================================================================
// 1. Environment Variable PATH Sanitizer
// ============================================================================

#[cfg(windows)]
pub fn broadcast_environment_change() {
    use std::os::windows::ffi::OsStrExt;
    use win32_api::*;
    let env_str: Vec<u16> = std::ffi::OsStr::new("Environment")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut result: usize = 0;
    // SAFETY: `env_str` is valid null-terminated UTF-16 alive for the duration of `SendMessageTimeoutW`.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            env_str.as_ptr(),
            SMTO_ABORTIFHUNG,
            1000,
            &mut result,
        );
    }
}
#[cfg(not(windows))]
pub fn broadcast_environment_change() {}

fn expand_env_vars(raw: &str) -> String {
    let mut result = raw.to_string();
    let vars = [
        "USERPROFILE", "SystemRoot", "WINDIR", "LOCALAPPDATA",
        "APPDATA", "ProgramFiles", "ProgramFiles(x86)", "CommonProgramFiles", "PUBLIC"
    ];
    for v in vars {
        let pattern = format!("%{}%", v);
        if result.contains(&pattern) {
            if let Ok(val) = std::env::var(v) {
                result = result.replace(&pattern, &val);
            }
        }
    }
    result
}

pub fn scan_path_entries() -> Vec<PathEntry> {
    let mut entries = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    // 1. User PATH (HKCU\Environment)
    let user_path = if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment") {
        key.get_value::<String, _>("Path").unwrap_or_default()
    } else {
        String::new()
    };

    // 2. System PATH (HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment)
    let sys_path = if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment") {
        key.get_value::<String, _>("Path").unwrap_or_default()
    } else {
        String::new()
    };

    let mut parse_chunk = |raw_chunk: &str, is_sys: bool| {
        for part in raw_chunk.split(';') {
            let p_trimmed = part.trim().trim_matches('"').trim();
            if p_trimmed.is_empty() {
                continue;
            }
            let norm = p_trimmed.to_lowercase();
            let is_dup = seen_paths.contains(&norm);
            seen_paths.insert(norm);

            let expanded = expand_env_vars(p_trimmed);
            let exists = Path::new(&expanded).exists();
            let selected = !exists || is_dup;

            entries.push(PathEntry {
                path: p_trimmed.to_string(),
                is_system: is_sys,
                exists,
                is_duplicate: is_dup,
                selected,
            });
        }
    };

    parse_chunk(&user_path, false);
    parse_chunk(&sys_path, true);

    entries
}

pub fn clean_path_entries(current_entries: &[PathEntry]) -> Result<(usize, usize), String> {
    let mut user_survivors = Vec::new();
    let mut sys_survivors = Vec::new();
    let mut user_removed = 0;
    let mut sys_removed = 0;

    for entry in current_entries {
        if entry.selected {
            if entry.is_system {
                sys_removed += 1;
            } else {
                user_removed += 1;
            }
        } else {
            if entry.is_system {
                sys_survivors.push(entry.path.as_str());
            } else {
                user_survivors.push(entry.path.as_str());
            }
        }
    }

    // Write back user PATH
    if let Ok((user_key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey("Environment") {
        let new_user_path = user_survivors.join(";");
        let _ = user_key.set_value("Path", &new_user_path);
    }

    // Write back system PATH if changes exist
    if sys_removed > 0 {
        match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            KEY_SET_VALUE,
        ) {
            Ok(sys_key) => {
                let new_sys_path = sys_survivors.join(";");
                let _ = sys_key.set_value("Path", &new_sys_path);
            }
            Err(_) => {
                broadcast_environment_change();
                return Err(format!("Пользовательский PATH очищен (удалено {} записей), но для очистки системного PATH ({} записей) запустите PurgeCraft от имени Администратора.", user_removed, sys_removed));
            }
        }
    }

    broadcast_environment_change();
    Ok((user_removed, sys_removed))
}

// ============================================================================
// 2. Portable Applications Scanner
// ============================================================================

pub fn scan_portable_apps(custom_folders: &[String], installed_apps: &[InstalledApp]) -> Vec<PortableApp> {
    let mut known_dirs: HashSet<String> = HashSet::new();
    for app in installed_apps {
        if !app.install_location.is_empty() {
            known_dirs.insert(app.install_location.to_lowercase());
        }
        if !app.uninstall_string.is_empty() {
            if let Some(parent) = Path::new(&app.uninstall_string).parent() {
                known_dirs.insert(parent.to_string_lossy().to_lowercase());
            }
        }
    }

    let mut search_dirs: Vec<PathBuf> = Vec::new();

    // User Desktop
    if let Ok(desktop) = std::env::var("USERPROFILE").map(|u| PathBuf::from(u).join("Desktop")) {
        if desktop.is_dir() {
            search_dirs.push(desktop);
        }
    }
    // User Downloads
    if let Ok(downloads) = std::env::var("USERPROFILE").map(|u| PathBuf::from(u).join("Downloads")) {
        if downloads.is_dir() {
            search_dirs.push(downloads);
        }
    }
    // Redirected user folders may differ from USERPROFILE (for example OneDrive).
    if let Ok(shell) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders") {
        for value in ["Desktop", "{374DE290-123F-4565-9164-39C4925E467B}"] {
            let path = PathBuf::from(expand_env_vars(&get_string_value(&shell, value)));
            if path.is_absolute() && !search_dirs.contains(&path) {search_dirs.push(path);}
        }
    }
    // Standard Portable locations
    for cand in [r"C:\Portable", r"C:\PortableApps", r"D:\Portable", r"D:\PortableApps", r"D:\Soft"] {
        let p = PathBuf::from(cand);
        if p.is_dir() {
            search_dirs.push(p);
        }
    }
    // Custom folders
    for custom in custom_folders {
        let p = PathBuf::from(custom);
        if p.is_dir() && !search_dirs.contains(&p) {
            search_dirs.push(p);
        }
    }

    let excluded_names = [
        "setup.exe", "installer.exe", "install.exe", "unins000.exe", "uninstall.exe",
        "update.exe", "updater.exe", "crashpad_handler.exe", "elevation_service.exe",
        "chrome_proxy.exe", "vc_redist.x64.exe", "vc_redist.x86.exe"
    ];

    let mut found = Vec::new();
    let mut seen_exes: HashSet<String> = HashSet::new();

    for base in search_dirs {
        scan_portable_dir(&base, 0, &known_dirs, &excluded_names, &mut seen_exes, &mut found);
    }

    found
}

fn scan_portable_dir(
    dir: &Path,
    depth: usize,
    known_dirs: &HashSet<String>,
    excluded_names: &[&str],
    seen_exes: &mut HashSet<String>,
    found: &mut Vec<PortableApp>,
) {
    if depth > 3 || !crate::cache::valid_dir(dir) {
        return;
    }
    let dir_lower = dir.to_string_lossy().to_lowercase();
    if known_dirs.contains(&dir_lower) {
        return;
    }

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !entry.metadata().is_ok_and(|m| crate::cache::ordinary(&m)) {continue;}
            if p.is_dir() {
                if known_dirs.contains(&p.to_string_lossy().to_lowercase()) {continue;}
                let mut folder_exes = Vec::new();
                if let Ok(sub_entries) = std::fs::read_dir(&p) {
                    for sub in sub_entries.flatten() {
                        let sub_p = sub.path();
                        if sub.metadata().is_ok_and(|m| m.is_file() && crate::cache::ordinary(&m)) {
                            if let Some(ext) = sub_p.extension() {
                                if ext.eq_ignore_ascii_case("exe") {
                                    let fname = sub_p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                                    if !excluded_names.contains(&fname.as_str()) {
                                        folder_exes.push(sub_p);
                                    }
                                }
                            }
                        }
                    }
                }

                if !folder_exes.is_empty() {
                    folder_exes.sort_by_cached_key(|exe| {
                        let same = exe.file_stem().zip(p.file_name()).is_some_and(|(a,b)| a.eq_ignore_ascii_case(b));
                        (!same, exe.to_string_lossy().to_lowercase())
                    });
                    let primary_exe = folder_exes[0].clone();
                    let exe_str = primary_exe.to_string_lossy().to_string();
                    let exe_lower = exe_str.to_lowercase();

                    if !seen_exes.contains(&exe_lower) {
                        seen_exes.insert(exe_lower);
                        let (count, size) = count_dir_files_and_size(&p);
                        let mod_date = entry.metadata()
                            .and_then(|m| m.modified())
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| {
                                let secs = d.as_secs() as i64;
                                chrono::DateTime::from_timestamp(secs, 0)
                                    .map(|dt| dt.format("%Y-%m-%d").to_string())
                                    .unwrap_or_else(|| "Неизвестно".to_string())
                            })
                            .unwrap_or_else(|| "Неизвестно".to_string());

                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();

                        found.push(PortableApp {
                            name,
                            exe_path: exe_str,
                            folder_path: p.to_string_lossy().to_string(),
                            size_bytes: size,
                            file_count: count,
                            modified_date: mod_date,
                            selected: false,
                        });
                    }
                } else {
                    scan_portable_dir(&p, depth + 1, known_dirs, excluded_names, seen_exes, found);
                }
            } else if p.is_file() && depth == 0 {
                if let Some(ext) = p.extension() {
                    if ext.eq_ignore_ascii_case("exe") {
                        let fname = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                        if !excluded_names.contains(&fname.as_str()) {
                            let exe_str = p.to_string_lossy().to_string();
                            let exe_lower = exe_str.to_lowercase();
                            if !seen_exes.contains(&exe_lower) {
                                seen_exes.insert(exe_lower);
                                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                                if size > 1_000_000 {
                                    let mod_date = entry.metadata()
                                        .and_then(|m| m.modified())
                                        .ok()
                                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                        .map(|d| {
                                            let secs = d.as_secs() as i64;
                                            chrono::DateTime::from_timestamp(secs, 0)
                                                .map(|dt| dt.format("%Y-%m-%d").to_string())
                                                .unwrap_or_else(|| "Неизвестно".to_string())
                                        })
                                        .unwrap_or_else(|| "Неизвестно".to_string());

                                    let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                                    found.push(PortableApp {
                                        name,
                                        exe_path: exe_str.clone(),
                                        folder_path: exe_str,
                                        size_bytes: size,
                                        file_count: 1,
                                        modified_date: mod_date,
                                        selected: false,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn delete_portable_app(app: &PortableApp) -> Result<u64, String> {
    let p = Path::new(&app.folder_path);
    let exe = Path::new(&app.exe_path);
    if !exe.parent().is_some_and(crate::cache::valid_dir)
        || !std::fs::symlink_metadata(exe).is_ok_and(|m| m.is_file() && crate::cache::ordinary(&m))
    {
        return Err("Путь к программе изменился или недоступен".into());
    }
    if p == exe {
        let size = exe.metadata().map_err(|e| e.to_string())?.len();
        std::fs::remove_file(exe).map_err(|e| e.to_string())?;
        return Ok(size);
    }
    if exe.parent() != Some(p) || !crate::cache::valid_dir(p) {
        return Err("Недопустимый каталог программы".into());
    }
    let stats = crate::cache::clean(p);
    std::fs::remove_dir(p).map_err(|e| e.to_string())?;
    Ok(stats.bytes)
}

// ============================================================================
// 3. Duplicate Runtime Detector (Visual C++, Java, .NET)
// ============================================================================

pub fn detect_runtime_duplicates(installed_apps: &[InstalledApp]) -> Vec<RuntimeFamilyGroup> {
    let mut vc_items = Vec::new();
    let mut java_items = Vec::new();
    let mut dotnet_items = Vec::new();

    for app in installed_apps {
        let name_lower = app.name.to_lowercase();

        // 1. Visual C++
        if name_lower.contains("visual c++") || name_lower.contains("vcredist") {
            let arch = if name_lower.contains("x64") || name_lower.contains("64-bit") {
                "x64"
            } else if name_lower.contains("x86") || name_lower.contains("32-bit") {
                "x86"
            } else if app.is_64bit {
                "x64"
            } else {
                "x86"
            };

            let version = if name_lower.contains("2005") {
                "2005"
            } else if name_lower.contains("2008") {
                "2008"
            } else if name_lower.contains("2010") {
                "2010"
            } else if name_lower.contains("2012") {
                "2012"
            } else if name_lower.contains("2013") {
                "2013"
            } else if name_lower.contains("2015-2022") || name_lower.contains("2015+") || name_lower.contains("v14") {
                "2015-2022"
            } else {
                "Другая"
            };

            let is_dep = version == "2005" || version == "2008";

            vc_items.push(RuntimeItem {
                family: "Microsoft Visual C++".to_string(),
                version: app.version.clone(),
                arch: arch.to_string(),
                display_name: app.name.clone(),
                app_id: app.id.clone(),
                is_deprecated: is_dep,
                uninstall_string: app.uninstall_string.clone(),
                size_bytes: app.size_bytes,
            });
        }
        // 2. Java
        else if (name_lower.contains("java") || name_lower.contains("jdk") || name_lower.contains("jre"))
            && !name_lower.contains("javascript")
        {
            let arch = if name_lower.contains("64-bit") || app.is_64bit { "x64" } else { "x86" };
            let is_dep = name_lower.contains("java 6") || name_lower.contains("java 7") || name_lower.contains("jre 6") || name_lower.contains("jre 7");

            java_items.push(RuntimeItem {
                family: "Java Runtime / JDK".to_string(),
                version: if app.version.is_empty() { "Не указана".to_string() } else { app.version.clone() },
                arch: arch.to_string(),
                display_name: app.name.clone(),
                app_id: app.id.clone(),
                is_deprecated: is_dep,
                uninstall_string: app.uninstall_string.clone(),
                size_bytes: app.size_bytes,
            });
        }
        // 3. .NET
        else if name_lower.contains(".net") || name_lower.contains("dotnet") || name_lower.contains("desktop runtime") {
            let arch = if name_lower.contains("x64") || app.is_64bit { "x64" } else { "x86" };
            let is_dep = name_lower.contains("3.1") || name_lower.contains("5.0") || name_lower.contains("7.0");

            dotnet_items.push(RuntimeItem {
                family: "Microsoft .NET Runtime".to_string(),
                version: if app.version.is_empty() { "Не указана".to_string() } else { app.version.clone() },
                arch: arch.to_string(),
                display_name: app.name.clone(),
                app_id: app.id.clone(),
                is_deprecated: is_dep,
                uninstall_string: app.uninstall_string.clone(),
                size_bytes: app.size_bytes,
            });
        }
    }

    let mut groups = Vec::new();

    let build_group = |name: &str, items: Vec<RuntimeItem>| -> Option<RuntimeFamilyGroup> {
        if items.is_empty() {
            return None;
        }
        let mut key_counts = std::collections::HashMap::new();
        for it in &items {
            if it.version.trim().is_empty() || it.version == "Не указана" {
                continue;
            }
            let key = (it.display_name.trim().to_lowercase(), it.version.trim(), &it.arch);
            *key_counts.entry(key).or_insert(0usize) += 1;
        }
        let dup_count = key_counts.values().filter(|&&c| c > 1).sum::<usize>();
        let has_dep = items.iter().any(|i| i.is_deprecated);

        Some(RuntimeFamilyGroup {
            family_name: name.to_string(),
            items,
            duplicate_count: dup_count,
            has_deprecated: has_dep,
        })
    };

    if let Some(g) = build_group("Microsoft Visual C++ Redistributable", vc_items) {
        groups.push(g);
    }
    if let Some(g) = build_group("Java Development Kit / Runtime", java_items) {
        groups.push(g);
    }
    if let Some(g) = build_group("Microsoft .NET & Windows App Runtimes", dotnet_items) {
        groups.push(g);
    }

    groups
}

// ============================================================================
// 4. Winget CLI Integration
// ============================================================================

#[allow(dead_code)]
pub fn is_winget_available() -> bool {
    let mut cmd = Command::new("winget");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn parse_winget_list_output(text: &str) -> Vec<WingetAppItem> {
    let mut results = Vec::new();
    let mut past_header = false;
    let mut id_col = 0;
    let mut ver_col = 0;
    let mut avail_col = 0;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if !past_header {
            if line.contains("---") {
                past_header = true;
                continue;
            }
            // Detect column positions in characters from header row
            let lower_chars: Vec<char> = line.to_lowercase().chars().collect();
            if let Some(pos) = lower_chars.windows(2).position(|w| w == ['и', 'д'] || w == ['i', 'd']) {
                id_col = pos;
            }
            if let Some(pos) = lower_chars.windows(6).position(|w| w == ['в', 'е', 'р', 'с', 'и', 'я'])
                .or_else(|| lower_chars.windows(7).position(|w| w == ['v', 'e', 'r', 's', 'i', 'o', 'n'])) {
                ver_col = pos;
            }
            if let Some(pos) = lower_chars.windows(8).position(|w| w == ['д', 'о', 'с', 'т', 'у', 'п', 'н', 'о'])
                .or_else(|| lower_chars.windows(9).position(|w| w == ['a', 'v', 'a', 'i', 'l', 'a', 'b', 'l', 'e'])) {
                avail_col = pos;
            }
            continue;
        }

        if id_col == 0 {
            id_col = 60;
            ver_col = 96;
            avail_col = 113;
        }

        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= id_col {
            continue;
        }

        let name: String = chars[..id_col.min(chars.len())].iter().collect();
        let name = name.trim().to_string();

        let id: String = if chars.len() > id_col {
            let end = if ver_col > id_col { ver_col.min(chars.len()) } else { chars.len() };
            chars[id_col..end].iter().collect()
        } else {
            String::new()
        };
        let id = id.trim().to_string();
        if id.is_empty() {
            continue;
        }

        let version: String = if ver_col > 0 && chars.len() > ver_col {
            let end = if avail_col > ver_col { avail_col.min(chars.len()) } else { chars.len() };
            chars[ver_col..end].iter().collect()
        } else {
            String::new()
        };
        let version = version.trim().to_string();

        let available: String = if avail_col > 0 && chars.len() > avail_col {
            chars[avail_col..].iter().collect()
        } else {
            String::new()
        };
        let available = available.trim();
        let available_opt = if !available.is_empty() && available != "<" && !available.starts_with('<') {
            Some(available.to_string())
        } else {
            None
        };

        results.push(WingetAppItem {
            name: if name.is_empty() { id.clone() } else { name },
            id,
            installed_version: version,
            available_version: available_opt,
        });
    }
    results
}

pub fn scan_winget_packages() -> Vec<WingetAppItem> {
    let mut cmd = Command::new("winget");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd.args(["list", "--source", "winget"]).output();

    if let Ok(out) = output {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return parse_winget_list_output(&text);
        }
    }
    Vec::new()
}

pub fn cleanup_dead_winget_registry(package_id: &str) -> bool {
    let hives = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKLM", KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKLM", KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKCU", 0),
    ];

    let clean_target = package_id.to_lowercase();
    let clean_target_no_dots = clean_target.replace('.', "");
    let parts: Vec<&str> = package_id.split('.').collect();
    let last_part = parts.last().copied().unwrap_or(package_id).to_lowercase();

    let mut deleted_any = false;

    for (root_hive, sub_path, hive_prefix, flags) in hives {
        let root = RegKey::predef(root_hive);
        if let Ok(uninstall_key) = root.open_subkey_with_flags(sub_path, KEY_READ | flags) {
            let subkeys: Vec<String> = uninstall_key.enum_keys().filter_map(|k| k.ok()).collect();
            for subkey_name in subkeys {
                let mut is_match = subkey_name.eq_ignore_ascii_case(package_id);

                if !is_match {
                    if let Ok(app_key) = uninstall_key.open_subkey_with_flags(&subkey_name, KEY_READ | flags) {
                        let disp = get_string_value(&app_key, "DisplayName").to_lowercase();
                        let disp_compact: String = disp.chars().filter(|c| c.is_alphanumeric()).collect();
                        if !disp.is_empty()
                            && (disp == clean_target
                                || disp_compact == clean_target_no_dots
                                || disp_compact == last_part
                                || disp.contains(&last_part)
                                || (!last_part.is_empty() && last_part.contains(&disp_compact)))
                        {
                            is_match = true;
                        }
                    }
                }

                if is_match {
                    // 1. Попытка стандартного удаления через winreg
                    if let Ok(write_key) = root.open_subkey_with_flags(sub_path, KEY_READ | KEY_WRITE | flags) {
                        if write_key.delete_subkey_all(&subkey_name).is_ok() {
                            deleted_any = true;
                            continue;
                        }
                    }

                    // 2. Попытка через reg delete
                    let full_reg_path = format!(r"{}\{}\{}", hive_prefix, sub_path, subkey_name);
                    let mut reg_cmd = Command::new("reg");
                    #[cfg(windows)]
                    reg_cmd.creation_flags(CREATE_NO_WINDOW);
                    let ok = reg_cmd.args(["delete", &full_reg_path, "/f"]).output().map(|o| o.status.success()).unwrap_or(false);
                    if ok {
                        deleted_any = true;
                        continue;
                    }

                    // 3. Повышенное удаление через UAC ShellExecuteExW
                    let elev_cmd = format!(r#"reg delete "{}" /f"#, full_reg_path);
                    if crate::cleaner::run_elevated_cmd(&elev_cmd).is_ok() {
                        deleted_any = true;
                    }
                }
            }
        }
    }

    deleted_any
}

#[cfg(windows)]
pub fn is_any_process_running_hint(hint: &str) -> bool {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use win32_api::*;

    let hint_clean = hint.to_lowercase();
    if hint_clean.len() < 3 {
        return false;
    }

    // SAFETY: Iterates Win32 toolhelp process snapshot using correctly sized `PROCESSENTRY32W` and closes `snap`.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end_idx = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe_name = OsString::from_wide(&entry.szExeFile[..end_idx]).to_string_lossy().to_string().to_lowercase();
                if exe_name.contains(&hint_clean) || hint_clean.contains(exe_name.trim_end_matches(".exe")) {
                    CloseHandle(snap);
                    return true;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    false
}
#[cfg(not(windows))]
pub fn is_any_process_running_hint(_hint: &str) -> bool {
    false
}

#[cfg(windows)]
pub fn kill_processes_by_hint(hint: &str) -> bool {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use win32_api::*;

    let hint_clean = hint.to_lowercase();
    if hint_clean.len() < 3 {
        return false;
    }

    let mut killed_any = false;
    // SAFETY: Iterates Win32 process snapshot, terminates non-self matching PIDs via `OpenProcess`, and closes all handles.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end_idx = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe_name = OsString::from_wide(&entry.szExeFile[..end_idx]).to_string_lossy().to_string().to_lowercase();
                if exe_name.contains(&hint_clean) || hint_clean.contains(exe_name.trim_end_matches(".exe")) {
                    let pid = entry.th32ProcessID;
                    if pid != 0 && pid != std::process::id() {
                        let h_proc = OpenProcess(PROCESS_TERMINATE, 0, pid);
                        if !h_proc.is_null() && h_proc != INVALID_HANDLE_VALUE {
                            if TerminateProcess(h_proc, 1) != 0 {
                                killed_any = true;
                            }
                            CloseHandle(h_proc);
                        }
                    }
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    killed_any
}
#[cfg(not(windows))]
pub fn kill_processes_by_hint(_hint: &str) -> bool {
    false
}

pub fn uninstall_winget_package(package_id: &str) -> Result<String, String> {
    let mut cmd = Command::new("winget");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd.args([
        "uninstall",
        "--id", package_id,
        "-e",
        "--silent",
        "--accept-source-agreements"
    ])
    .output()
    .map_err(|e| e.to_string())?;

    let stdout_decoded = crate::cleaner::decode_console_output(&output.stdout);
    let stderr_decoded = crate::cleaner::decode_console_output(&output.stderr);
    let combined = if stderr_decoded.is_empty() {
        stdout_decoded
    } else {
        format!("{}\n{}", stdout_decoded, stderr_decoded)
    };

    if output.status.success() {
        Ok(format!("Пакет {} успешно удален через Winget.", package_id))
    } else {
        if (combined.contains("0x800401f5") || combined.contains("Application not found") || combined.contains("не найдено"))
            && cleanup_dead_winget_registry(package_id)
        {
            return Ok(format!(
                "Файлы деинсталлятора не найдены на диске (0x800401f5). Мертвая запись «{}» успешно удалена из реестра Windows.",
                package_id
            ));
        }

        Err(if combined.trim().is_empty() {
            format!("Команда winget uninstall завершилась с кодом {}", output.status.code().unwrap_or(-1))
        } else {
            combined
        })
    }
}

pub fn upgrade_winget_package(package_id: &str) -> Result<String, String> {
    let parts: Vec<&str> = package_id.split('.').collect();
    let proc_hint = parts.last().copied().unwrap_or(package_id).to_lowercase();

    // Перед запуском обновления завершаем активный процесс приложения, если оно запущено (например, в трее)
    if is_any_process_running_hint(&proc_hint) {
        kill_processes_by_hint(&proc_hint);
        std::thread::sleep(std::time::Duration::from_millis(600));
    }

    let mut cmd = Command::new("winget");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd.args([
        "upgrade",
        "--id", package_id,
        "-e",
        "--include-unknown",
        "--accept-source-agreements",
        "--accept-package-agreements",
        "--disable-interactivity"
    ])
    .output()
    .map_err(|e| e.to_string())?;

    let stdout_decoded = crate::cleaner::decode_console_output(&output.stdout);
    let stderr_decoded = crate::cleaner::decode_console_output(&output.stderr);

    if output.status.success() {
        Ok(format!("Пакет {} успешно обновлен через Winget.", package_id))
    } else {
        let mut err = if !stderr_decoded.is_empty() {
            stderr_decoded
        } else if !stdout_decoded.is_empty() {
            stdout_decoded
        } else {
            format!("Команда winget завершилась с кодом {}", output.status.code().unwrap_or(-1))
        };

        let exit_code = output.status.code().unwrap_or(-1);
        if (exit_code == 1 || err.contains("код выхода: 1") || err.contains("exit code: 1"))
            && is_any_process_running_hint(&proc_hint)
        {
            err = format!(
                "Сбой обновления (код выхода: 1): Приложение «{}» все еще активно в системном трее или фоне. Закройте приложение перед обновлением.",
                proc_hint
            );
        }

        Err(err)
    }
}

#[cfg(windows)]
pub mod win32_api {
    use std::ffi::c_void;

    pub type HANDLE = *mut c_void;
    pub type BOOL = i32;
    pub type DWORD = u32;
    pub type WCHAR = u16;

    pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
    pub const TH32CS_SNAPPROCESS: DWORD = 0x00000002;
    pub const PROCESS_TERMINATE: DWORD = 0x0001;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
    pub const MOVEFILE_DELAY_UNTIL_REBOOT: DWORD = 0x00000004;

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct PROCESSENTRY32W {
        pub dwSize: DWORD,
        pub cntUsage: DWORD,
        pub th32ProcessID: DWORD,
        pub th32DefaultHeapID: usize,
        pub th32ModuleID: DWORD,
        pub cntThreads: DWORD,
        pub th32ParentProcessID: DWORD,
        pub pcPriClassBase: i32,
        pub dwFlags: DWORD,
        pub szExeFile: [WCHAR; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
        pub fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        pub fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        pub fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
        pub fn TerminateProcess(hProcess: HANDLE, uExitCode: u32) -> BOOL;
        pub fn CloseHandle(hObject: HANDLE) -> BOOL;
        pub fn QueryFullProcessImageNameW(hProcess: HANDLE, dwFlags: DWORD, lpExeName: *mut WCHAR, lpdwSize: *mut DWORD) -> BOOL;
        pub fn MoveFileExW(lpExistingFileName: *const WCHAR, lpNewFileName: *const WCHAR, dwFlags: DWORD) -> BOOL;
    }

    pub const HWND_BROADCAST: HANDLE = 0xffff as HANDLE;
    pub const WM_SETTINGCHANGE: u32 = 0x001A;
    pub const SMTO_ABORTIFHUNG: u32 = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        pub fn SendMessageTimeoutW(
            hWnd: HANDLE,
            Msg: u32,
            wParam: usize,
            lParam: *const u16,
            fuFlags: u32,
            uTimeout: u32,
            lpdwResult: *mut usize,
        ) -> isize;
    }

    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegDeleteTreeW(hKey: HANDLE, lpSubKey: *const WCHAR) -> i32;
        pub fn RegDeleteKeyExW(hKey: HANDLE, lpSubKey: *const WCHAR, samDesired: DWORD, Reserved: DWORD) -> i32;
        pub fn RegDeleteKeyW(hKey: HANDLE, lpSubKey: *const WCHAR) -> i32;
        pub fn RegOpenKeyExW(hKey: HANDLE, lpSubKey: *const WCHAR, ulOptions: DWORD, samDesired: DWORD, phkResult: *mut HANDLE) -> i32;
        pub fn RegCloseKey(hKey: HANDLE) -> i32;
        #[allow(dead_code)]
        pub fn RegDeleteValueW(hKey: HANDLE, lpValueName: *const WCHAR) -> i32;
    }

    pub const FO_DELETE: u32 = 3;
    pub const FOF_SILENT: u16 = 0x0004;
    pub const FOF_NOCONFIRMATION: u16 = 0x0010;
    pub const FOF_ALLOWUNDO: u16 = 0x0040;
    pub const FOF_NOERRORUI: u16 = 0x0400;

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct SHFILEOPSTRUCTW {
        pub hwnd: HANDLE,
        pub wFunc: u32,
        pub pFrom: *const WCHAR,
        pub pTo: *const WCHAR,
        pub fFlags: u16,
        pub fAnyOperationsAborted: BOOL,
        pub hNameMappings: *mut c_void,
        pub lpszProgressTitle: *const WCHAR,
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn SHFileOperationW(lpFileOp: *mut SHFILEOPSTRUCTW) -> i32;
    }
}

#[cfg(windows)]
pub fn native_delete_reg_tree(hive: winreg::HKEY, subkey: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use win32_api::*;

    let wide_subkey: Vec<u16> = std::ffi::OsStr::new(subkey).encode_wide().chain(std::iter::once(0)).collect();

    // SAFETY: `hive` is a valid predefined Win32 HKEY and `wide_subkey` is null-terminated UTF-16.
    unsafe {
        let hive_h = hive as HANDLE;
        // 1. RegDeleteTreeW recursively deletes all subkeys & values
        let _ = RegDeleteTreeW(hive_h, wide_subkey.as_ptr());

        // 2. Ensure root subkey itself is gone (both 64-bit and 32-bit views)
        let _ = RegDeleteKeyExW(hive_h, wide_subkey.as_ptr(), KEY_WOW64_64KEY, 0);
        let _ = RegDeleteKeyExW(hive_h, wide_subkey.as_ptr(), KEY_WOW64_32KEY, 0);
        let _ = RegDeleteKeyW(hive_h, wide_subkey.as_ptr());

        // 3. Check if key is now gone
        let mut h_res: HANDLE = std::ptr::null_mut();
        let open_res = RegOpenKeyExW(hive_h, wide_subkey.as_ptr(), 0, KEY_READ, &mut h_res);
        if open_res == 0 {
            let _ = RegCloseKey(h_res);
            false
        } else {
            true
        }
    }
}
#[cfg(not(windows))]
pub fn native_delete_reg_tree(_hive: winreg::HKEY, _subkey: &str) -> bool {
    false
}

pub fn clear_readonly_recursive(p: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(p) {
        if meta.permissions().readonly() {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(p, perms);
        }
        if meta.is_dir() && !meta.file_type().is_symlink() {
            if let Ok(entries) = std::fs::read_dir(p) {
                for entry in entries.flatten() {
                    clear_readonly_recursive(&entry.path());
                }
            }
        }
    }
}

pub fn fast_delete_folder(p: &Path, original_path: &str) -> (bool, bool) {
    if !p.exists() {
        return (true, false);
    }

    // Step 1: Standard remove_dir_all
    if std::fs::remove_dir_all(p).is_ok() {
        return (true, false);
    }

    // Step 2: Clear read-only flags recursively and retry
    clear_readonly_recursive(p);
    if std::fs::remove_dir_all(p).is_ok() {
        return (true, false);
    }

    // Step 3: Windows shell fast directory removal (cmd /C rd /s /q)
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "rd", "/s", "/q", original_path]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(status) = cmd.status() {
            if status.success() && !p.exists() {
                return (true, false);
            }
        }
    }

    // Step 4: If stubborn locked files remain, schedule delayed removal on reboot
    let mut any_scheduled = false;
    if let Ok(entries) = std::fs::read_dir(p) {
        for entry in entries.flatten() {
            let child_p = entry.path();
            if child_p.exists() {
                let p_str = child_p.to_string_lossy();
                if schedule_delayed_removal_on_reboot(&p_str) {
                    any_scheduled = true;
                }
            }
        }
    }
    let folder_scheduled = schedule_delayed_removal_on_reboot(original_path);
    (any_scheduled || folder_scheduled, any_scheduled || folder_scheduled)
}

#[cfg(windows)]
pub fn schedule_delayed_removal_on_reboot(path: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use win32_api::*;

    let wide_path: Vec<u16> = std::ffi::OsStr::new(path).encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: `wide_path` is valid null-terminated UTF-16 alive for the `MoveFileExW` call.
    unsafe {
        MoveFileExW(wide_path.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0
    }
}
#[cfg(not(windows))]
pub fn schedule_delayed_removal_on_reboot(_path: &str) -> bool {
    false
}

#[cfg(windows)]
pub fn terminate_process_by_pid(pid: u32) -> bool {
    use win32_api::*;
    // SAFETY: Opens target PID with `PROCESS_TERMINATE` and closes handle if valid.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return false;
        }
        let ok = TerminateProcess(handle, 1) != 0;
        CloseHandle(handle);
        ok
    }
}
#[cfg(not(windows))]
pub fn terminate_process_by_pid(_pid: u32) -> bool {
    false
}

pub fn does_process_match_app(
    install_loc: &str,
    target_names: &[String],
    app_name_token: &str,
    exe_name_lower: &str,
    full_path_lower: &str,
) -> bool {
    let has_safe_install_loc = !install_loc.is_empty() && is_safe_app_dir(Path::new(install_loc));

    // 1. Path-component check (never raw string starts_with! Prevents `...\antigravity` from matching `...\antigravity ide\...`)
    if has_safe_install_loc
        && !full_path_lower.is_empty()
        && Path::new(full_path_lower).starts_with(Path::new(install_loc))
    {
        return true;
    }

    // 2. Exact target executable filename match (from DisplayIcon / UninstallString)
    if target_names.iter().any(|target| exe_name_lower == *target) {
        return true;
    }

    // If process path is known and resides in a different directory outside `install_loc`, do not fuzzily match by app name
    if has_safe_install_loc && !full_path_lower.is_empty() {
        return false;
    }

    // 3. Fallback when install_location or process full_path is unavailable: exact stem equality
    if app_name_token.len() >= 6 {
        let exe_stem = exe_name_lower.strip_suffix(".exe").unwrap_or(exe_name_lower);
        let proc_token: String = exe_stem.chars().filter(|c| c.is_alphanumeric()).collect();
        if proc_token == app_name_token {
            return true;
        }
    }

    false
}

#[cfg(windows)]
pub fn find_running_processes_for_app(app: &InstalledApp) -> Vec<RunningProcessInfo> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use win32_api::*;

    let mut result = Vec::new();

    let system_critical = [
        "system", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe",
        "svchost.exe", "fontdrvhost.exe", "dwm.exe", "explorer.exe", "taskhostw.exe",
        "sihost.exe", "ctfmon.exe", "conhost.exe", "purgecraft.exe", "cmd.exe", "powershell.exe", "cargo.exe"
    ];

    let current_pid = std::process::id();

    let mut target_names: Vec<String> = Vec::new();
    let mut install_loc = app.install_location.trim().trim_matches('"').to_lowercase();
    if install_loc.ends_with('\\') {
        install_loc.pop();
    }

    if !app.uninstall_string.is_empty() {
        let uninst_clean = app.uninstall_string.trim_matches('"');
        if let Some(sub) = crate::types::slice_through_ascii_ignore_case(uninst_clean, ".exe") {
            if let Some(name) = Path::new(sub).file_name().and_then(|n| n.to_str()) {
                target_names.push(name.to_lowercase());
            }
        }
    }

    if !app.display_icon.is_empty() {
        let icon_clean = app.display_icon.split(',').next().unwrap_or("").trim_matches('"');
        if let Some(name) = Path::new(icon_clean).file_name().and_then(|n| n.to_str()) {
            if name.to_lowercase().ends_with(".exe") {
                target_names.push(name.to_lowercase());
            }
        }
    }

    let app_id_clean = app.id.to_lowercase();
    if app_id_clean.ends_with(".exe") {
        target_names.push(app_id_clean);
    }
    let app_name_token: String = app.name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();

    // SAFETY: Iterates Win32 toolhelp process snapshot, queries full image name into fixed UTF-16 buffer, and closes all handles.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return result;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let pid = entry.th32ProcessID;
                if pid != 0 && pid != current_pid {
                    let end_idx = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                    let exe_name = OsString::from_wide(&entry.szExeFile[..end_idx]).to_string_lossy().to_string();
                    let exe_name_lower = exe_name.to_lowercase();

                    if !system_critical.contains(&exe_name_lower.as_str()) {
                        let mut full_path = String::new();
                        let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                        if !h_proc.is_null() && h_proc != INVALID_HANDLE_VALUE {
                            let mut path_buf = [0u16; 1024];
                            let mut path_len = path_buf.len() as u32;
                            if QueryFullProcessImageNameW(h_proc, 0, path_buf.as_mut_ptr(), &mut path_len) != 0 {
                                full_path = OsString::from_wide(&path_buf[..path_len as usize]).to_string_lossy().to_string();
                            }
                            CloseHandle(h_proc);
                        }

                        let full_path_lower = full_path.to_lowercase();
                        let matched = does_process_match_app(
                            &install_loc,
                            &target_names,
                            &app_name_token,
                            &exe_name_lower,
                            &full_path_lower,
                        );

                        if matched {
                            result.push(RunningProcessInfo {
                                pid,
                                name: exe_name,
                                exe_path: if full_path.is_empty() { exe_name_lower } else { full_path },
                            });
                        }
                    }
                }

                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snap);
    }

    result
}

#[cfg(not(windows))]
pub fn find_running_processes_for_app(_app: &InstalledApp) -> Vec<RunningProcessInfo> {
    Vec::new()
}

/// Moves a file or directory to the Windows Recycle Bin safely.
/// Symlinks/junctions return `false` so callers unlink them directly without touching targets.
#[cfg(windows)]
pub fn move_path_to_recycle_bin(path: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use win32_api::*;

    let normalized = path.trim().replace('/', "\\");
    let clean = normalized.trim_end_matches('\\');
    if clean.is_empty() {
        return false;
    }
    let p = Path::new(clean);
    let meta = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return true, // Already gone
    };
    if meta.file_type().is_symlink() {
        return false;
    }

    let mut wide_from: Vec<u16> = std::ffi::OsStr::new(clean).encode_wide().collect();
    wide_from.push(0);
    wide_from.push(0); // Double null-terminator required by SHFileOperationW

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: wide_from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: FOF_SILENT | FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_NOERRORUI,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    // SAFETY: `wide_from` is double-null-terminated UTF-16 alive across `SHFileOperationW`.
    let res = unsafe { SHFileOperationW(&mut op) };
    res == 0 && op.fAnyOperationsAborted == 0 && !p.exists()
}

#[cfg(not(windows))]
pub fn move_path_to_recycle_bin(_path: &str) -> bool {
    false
}

/// Normalizes a registry path (including `key -> value` forms) for `reg export`.
pub fn normalize_reg_key_for_export(raw: &str) -> Option<String> {
    let key_part = raw.split(" -> ").next().unwrap_or(raw).trim().trim_end_matches('\\');
    if key_part.is_empty() {
        return None;
    }
    if let Some(rest) = key_part.strip_prefix("HKCU\\") {
        Some(format!("HKEY_CURRENT_USER\\{}", rest))
    } else if let Some(rest) = key_part.strip_prefix("HKLM\\") {
        Some(format!("HKEY_LOCAL_MACHINE\\{}", rest))
    } else if let Some(rest) = key_part.strip_prefix("HKCR\\") {
        Some(format!("HKEY_CLASSES_ROOT\\{}", rest))
    } else if let Some(rest) = key_part.strip_prefix("HKU\\") {
        Some(format!("HKEY_USERS\\{}", rest))
    } else if key_part.starts_with("HKEY_") {
        Some(key_part.to_string())
    } else {
        None
    }
}

/// Exports registry keys about to be deleted into `logs/backups/<app>_<timestamp>/*.reg`.
pub fn backup_registry_traces(
    app_name: &str,
    traces: &[LeftoverTrace],
    extra_reg_paths: &[String],
) -> Option<std::path::PathBuf> {
    let mut keys: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for t in traces.iter().filter(|t| t.trace_type == "registry_key") {
        if let Some(full) = normalize_reg_key_for_export(&t.path) {
            if seen.insert(full.to_ascii_lowercase()) {
                keys.push(full);
            }
        }
    }
    for extra in extra_reg_paths {
        if let Some(full) = normalize_reg_key_for_export(extra) {
            if seen.insert(full.to_ascii_lowercase()) {
                keys.push(full);
            }
        }
    }

    if keys.is_empty() {
        return None;
    }

    let base_dir = if let Ok(mut base) = std::env::current_exe() {
        base.pop();
        base.join("logs").join("backups")
    } else {
        std::path::PathBuf::from("logs").join("backups")
    };
    let safe_title: String = app_name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let folder_name = format!(
        "{}_{}",
        if safe_title.is_empty() { "app" } else { &safe_title },
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let backup_dir = base_dir.join(folder_name);
    if std::fs::create_dir_all(&backup_dir).is_err() {
        return None;
    }

    let mut index_lines = Vec::new();
    let mut exported = 0usize;
    for (idx, reg_key) in keys.iter().enumerate() {
        let file_name = format!("{:03}.reg", idx + 1);
        let out_path = backup_dir.join(&file_name);
        let mut cmd = Command::new("reg");
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let ok = cmd
            .args(["export", reg_key, &out_path.to_string_lossy(), "/y"])
            .output()
            .map(|o| o.status.success() && out_path.exists())
            .unwrap_or(false);
        if ok {
            exported += 1;
            index_lines.push(format!("{} -> {}", file_name, reg_key));
        }
    }

    if exported == 0 {
        let _ = std::fs::remove_dir(&backup_dir);
        return None;
    }
    let _ = std::fs::write(backup_dir.join("index.txt"), index_lines.join("\r\n"));
    Some(backup_dir)
}

/// Deletes a leftover trace item.
/// Returns (success_or_scheduled: bool, scheduled_for_reboot: bool).
pub fn delete_trace(trace: &LeftoverTrace) -> (bool, bool) {
    delete_trace_with_options(trace, false)
}

/// Deletes a leftover trace item, optionally moving files/folders to the Windows Recycle Bin first.
pub fn delete_trace_with_options(trace: &LeftoverTrace, use_recycle_bin: bool) -> (bool, bool) {
    if trace.trace_type == "folder" {
        let p = Path::new(&trace.path);
        if use_recycle_bin && move_path_to_recycle_bin(&trace.path) {
            return (true, false);
        }
        fast_delete_folder(p, &trace.path)
    } else if trace.trace_type == "file" {
        let p = Path::new(&trace.path);
        if !p.exists() {
            return (true, false);
        }
        if use_recycle_bin && move_path_to_recycle_bin(&trace.path) {
            return (true, false);
        }
        if std::fs::remove_file(p).is_ok() {
            return (true, false);
        }
        // If file removal failed (e.g. read-only attribute), clear read-only and retry
        if let Ok(meta) = p.metadata() {
            if meta.permissions().readonly() {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(p, perms);
            }
        }
        if std::fs::remove_file(p).is_ok() {
            (true, false)
        } else {
            let scheduled = schedule_delayed_removal_on_reboot(&trace.path);
            (scheduled, scheduled)
        }
    } else if trace.trace_type == "registry_key" {
        if trace.path.contains(" -> ") {
            let parts: Vec<&str> = trace.path.split(" -> ").collect();
            if parts.len() == 2 {
                let key_path = parts[0].trim();
                let val_name = parts[1].trim();
                if let Some((hive, subkey)) = parse_reg_hive_and_sub(key_path) {
                    let root = RegKey::predef(hive);
                    match root.open_subkey_with_flags(&subkey, KEY_SET_VALUE) {
                        Ok(key) => {
                            let _ = key.delete_value(val_name);
                            return (true, false);
                        }
                        Err(_) => {
                            // Parent key doesn't even exist, so value is already deleted!
                            return (true, false);
                        }
                    }
                }
                let mut reg_cmd = Command::new("reg");
                #[cfg(windows)]
                reg_cmd.creation_flags(CREATE_NO_WINDOW);
                let ok = reg_cmd
                    .args(["delete", key_path, "/v", val_name, "/f"])
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                return (ok, false);
            }
        }

        if let Some((hive, subkey)) = parse_reg_hive_and_sub(&trace.path) {
            let root = RegKey::predef(hive);
            // 1. If the key is already gone, return success immediately
            if root.open_subkey_with_flags(&subkey, KEY_READ).is_err() {
                return (true, false);
            }
            // 2. Fast native Win32 deletion (RegDeleteTreeW recursively removes all subkeys & values in <1ms)
            #[cfg(windows)]
            {
                if native_delete_reg_tree(hive, &subkey) {
                    return (true, false);
                }
            }
            // 3. Fallback to winreg delete_subkey_all
            if root.delete_subkey_all(&subkey).is_ok() {
                return (true, false);
            }
            // 4. Verify if it's gone
            if root.open_subkey_with_flags(&subkey, KEY_READ).is_err() {
                return (true, false);
            }
        }

        let mut reg_cmd = Command::new("reg");
        #[cfg(windows)]
        reg_cmd.creation_flags(CREATE_NO_WINDOW);
        let ok = reg_cmd
            .args(["delete", &trace.path, "/f"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        (ok, false)
    } else if trace.trace_type == "appx_package" {
        let mut ps_cmd = Command::new("powershell");
        #[cfg(windows)]
        ps_cmd.creation_flags(CREATE_NO_WINDOW);
        let ok = ps_cmd
            .args(["-NoProfile", "-NonInteractive", "-Command", &format!("Remove-AppxPackage -Package '{}'", trace.path)])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        (ok, false)
    } else {
        (false, false)
    }
}

pub fn is_safe_app_dir(path: &Path) -> bool {
    if path.exists() && !path.is_dir() {
        return false;
    }
    if path.components().count() < 2 {
        return false;
    }
    let p_str = path.to_string_lossy().to_lowercase().replace('/', "\\");
    if p_str.ends_with(r"\steam\games") || p_str.ends_with(r"\steam\steam\games") {
        return false;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    let dangerous_names = [
        "windows", "system32", "syswow64", "program files", "program files (x86)",
        "appdata", "local", "locallow", "roaming", "temp", "users", "common files", "microsoft",
        // Critical protections for shared hubs and collections:
        "games", "steamapps", "common", "tools", "bin", "programs", "applications", "shared",
        "desktop", "downloads", "documents", "music", "pictures", "videos", "steamlibrary"
    ];
    if dangerous_names.contains(&file_name.as_str()) {
        return false;
    }
    if p_str.len() <= 3 && p_str.contains(':') {
        return false;
    }
    if p_str.ends_with(r"\steamapps\common") || p_str.ends_with(r"\steamapps") || p_str.ends_with(r"\steamlibrary") {
        return false;
    }
    true
}

pub fn take_system_snapshot() -> SystemSnapshot {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut snapshot = SystemSnapshot {
        timestamp,
        ..Default::default()
    };

    // 1. Uninstall keys
    let uninstall_paths = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ | KEY_WOW64_64KEY, true),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ | KEY_WOW64_32KEY, true),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ, false),
    ];
    for (hive, path, flags, is_hklm) in uninstall_paths {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey_with_flags(path, flags) {
            for sub in key.enum_keys().flatten() {
                if is_hklm {
                    snapshot.uninstall_keys_hklm.insert(sub);
                } else {
                    snapshot.uninstall_keys_hkcu.insert(sub);
                }
            }
        }
    }

    // 2. Run keys
    let run_paths = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", true),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run", false),
    ];
    for (hive, path, is_hklm) in run_paths {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey(path) {
            for (val_name, _) in key.enum_values().flatten() {
                if is_hklm {
                    snapshot.run_keys_hklm.insert(val_name);
                } else {
                    snapshot.run_keys_hkcu.insert(val_name);
                }
            }
        }
    }

    // 3. Software subkeys
    if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE") {
        for sub in key.enum_keys().flatten() {
            snapshot.software_subkeys_hklm.insert(sub);
        }
    }
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software") {
        for sub in key.enum_keys().flatten() {
            snapshot.software_subkeys_hkcu.insert(sub);
        }
    }

    // 4. Directory children
    let scan_dir = |dir_path: &str, set: &mut HashSet<String>| {
        if let Ok(entries) = std::fs::read_dir(dir_path) {
            for entry in entries.flatten() {
                set.insert(entry.path().to_string_lossy().to_string());
            }
        }
    };

    if let Ok(pf) = std::env::var("ProgramFiles") {
        scan_dir(&pf, &mut snapshot.program_files_dirs);
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        scan_dir(&pf86, &mut snapshot.program_files_dirs);
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        scan_dir(&pd, &mut snapshot.program_files_dirs);
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        scan_dir(&la, &mut snapshot.appdata_local_dirs);
    }
    if let Ok(ap) = std::env::var("APPDATA") {
        scan_dir(&ap, &mut snapshot.appdata_roaming_dirs);
    }
    if let Ok(temp) = std::env::var("TEMP") {
        scan_dir(&temp, &mut snapshot.temp_items);
    }
    scan_dir(r"C:\Windows\Temp", &mut snapshot.temp_items);

    snapshot
}

#[allow(dead_code)]
fn collect_all_files_in_dir(dir: &Path, app_name: &str, out: &mut Vec<LeftoverTrace>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    collect_all_files_in_dir(&p, app_name, out);
                } else {
                    out.push(LeftoverTrace {
                        id: format!("snap_file_{}", p.to_string_lossy()),
                        app_id: app_name.to_string(),
                        trace_type: "file".to_string(),
                        path: p.to_string_lossy().to_string(),
                        size_bytes: meta.len(),
                        confidence: 96,
                        selected: true,
                    });
                }
            }
        }
    }
}

pub fn diff_system_snapshot(before: &SystemSnapshot, app_name: &str) -> Vec<LeftoverTrace> {
    let current = take_system_snapshot();
    let mut traces = Vec::new();

    // Newly added Uninstall keys
    for key in current.uninstall_keys_hklm.difference(&before.uninstall_keys_hklm) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hklm_uninst_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}", key),
            size_bytes: 0,
            confidence: 100,
            selected: true,
        });
    }
    for key in current.uninstall_keys_hkcu.difference(&before.uninstall_keys_hkcu) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hkcu_uninst_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", key),
            size_bytes: 0,
            confidence: 100,
            selected: true,
        });
    }

    // Newly added Run keys
    for key in current.run_keys_hklm.difference(&before.run_keys_hklm) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hklm_run_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run -> {}", key),
            size_bytes: 0,
            confidence: 95,
            selected: true,
        });
    }
    for key in current.run_keys_hkcu.difference(&before.run_keys_hkcu) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hkcu_run_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run -> {}", key),
            size_bytes: 0,
            confidence: 95,
            selected: true,
        });
    }

    // Newly added software vendor keys
    for key in current.software_subkeys_hklm.difference(&before.software_subkeys_hklm) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hklm_soft_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKLM\SOFTWARE\{}", key),
            size_bytes: 0,
            confidence: 98,
            selected: true,
        });
    }
    for key in current.software_subkeys_hkcu.difference(&before.software_subkeys_hkcu) {
        traces.push(LeftoverTrace {
            id: format!("snap_reg_hkcu_soft_{}", key),
            app_id: app_name.to_string(),
            trace_type: "registry_key".to_string(),
            path: format!(r"HKCU\Software\{}", key),
            size_bytes: 0,
            confidence: 98,
            selected: true,
        });
    }

    // Newly added folders (and recursively enumerate files inside)
    let diff_folders = |curr_set: &HashSet<String>, prev_set: &HashSet<String>, traces_vec: &mut Vec<LeftoverTrace>, prefix: &str| {
        for folder in curr_set.difference(prev_set) {
            let p = Path::new(folder);
            if p.exists() {
                let is_dir = p.is_dir();
                let sz = if is_dir { get_folder_size(p) } else { p.metadata().map(|m| m.len()).unwrap_or(0) };
                traces_vec.push(LeftoverTrace {
                    id: format!("snap_fs_{}_{}", prefix, folder),
                    app_id: app_name.to_string(),
                    trace_type: if is_dir { "folder".to_string() } else { "file".to_string() },
                    path: folder.clone(),
                    size_bytes: sz,
                    confidence: 98,
                    selected: true,
                });
            }
        }
    };

    diff_folders(&current.program_files_dirs, &before.program_files_dirs, &mut traces, "pf");
    diff_folders(&current.appdata_local_dirs, &before.appdata_local_dirs, &mut traces, "local");
    diff_folders(&current.appdata_roaming_dirs, &before.appdata_roaming_dirs, &mut traces, "roam");
    diff_folders(&current.temp_items, &before.temp_items, &mut traces, "temp");

    traces
}

fn collect_tracker_watch_roots() -> Vec<(std::path::PathBuf, usize)> {
    let mut roots = Vec::new();
    let specs: &[(&str, usize)] = &[
        ("TEMP", 3),
        ("LOCALAPPDATA", 3),
        ("APPDATA", 3),
        ("ProgramFiles", 2),
        ("ProgramFiles(x86)", 2),
        ("ProgramData", 2),
    ];
    roots.push((std::path::PathBuf::from(r"C:\Windows\Temp"), 2));
    for (env_var, max_depth) in specs {
        if let Ok(val) = std::env::var(env_var) {
            if !val.trim().is_empty() {
                roots.push((std::path::PathBuf::from(val), *max_depth));
            }
        }
    }
    roots
}

fn scan_and_emit_fs(
    dir: &Path,
    seen_paths: &mut HashSet<String>,
    tx: &std::sync::mpsc::Sender<TrackerLiveMsg>,
    tick_time: &str,
    depth: usize,
    max_depth: usize,
) {
    if depth > max_depth {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let is_dir = ft.is_dir();
            let p = entry.path();
            let p_str = p.to_string_lossy().into_owned();
            let p_lower = p_str.to_lowercase();
            if seen_paths.insert(p_lower) {
                let action = if is_dir {
                    "Создана папка".to_string()
                } else {
                    "Создан файл".to_string()
                };
                let _ = tx.send(TrackerLiveMsg {
                    time: tick_time.to_string(),
                    action,
                    path: p_str,
                });
            }
            if is_dir {
                scan_and_emit_fs(&p, seen_paths, tx, tick_time, depth + 1, max_depth);
            }
        }
    }
}

fn record_existing_fs(dir: &Path, seen_paths: &mut HashSet<String>, depth: usize, max_depth: usize) {
    if depth > max_depth {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            seen_paths.insert(p.to_string_lossy().to_lowercase());
            if ft.is_dir() {
                record_existing_fs(&p, seen_paths, depth + 1, max_depth);
            }
        }
    }
}

pub fn spawn_install_tracker(
    installer_path: String,
) -> Result<(std::sync::mpsc::Receiver<TrackerLiveMsg>, std::sync::mpsc::Sender<()>, std::process::Child), String> {
    let mut cmd = Command::new(&installer_path);
    let child = cmd.spawn().map_err(|e| format!("Не удалось запустить инсталлятор: {}", e))?;

    let (tx, rx) = std::sync::mpsc::channel();
    let (stop_tx, stop_rx) = std::sync::mpsc::channel();

    let exe_name = Path::new(&installer_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| installer_path.clone());

    std::thread::spawn(move || {
        let now = || chrono::Local::now().format("%H:%M:%S").to_string();

        let _ = tx.send(TrackerLiveMsg {
            time: now(),
            action: String::new(),
            path: "Запускается сервис Монитора Установки...".to_string(),
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = tx.send(TrackerLiveMsg {
            time: now(),
            action: String::new(),
            path: "Версия сервиса: 0x105".to_string(),
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = tx.send(TrackerLiveMsg {
            time: now(),
            action: String::new(),
            path: format!("Запускаем '{}'...", exe_name),
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = tx.send(TrackerLiveMsg {
            time: now(),
            action: String::new(),
            path: "Монитор установки запущен".to_string(),
        });

        let mut seen_paths = HashSet::new();
        let mut seen_reg_keys = HashSet::new();
        let watch_roots = collect_tracker_watch_roots();

        for (root, max_depth) in &watch_roots {
            record_existing_fs(root, &mut seen_paths, 0, *max_depth);
        }

        // Snapshot existing registry
        for (hive, name) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
            if let Ok(key) = RegKey::predef(hive).open_subkey("Software") {
                for sub in key.enum_keys().flatten() {
                    seen_reg_keys.insert(format!(r"{}\Software\{}", name, sub).to_lowercase());
                }
            }
            if let Ok(key) = RegKey::predef(hive).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall") {
                for sub in key.enum_keys().flatten() {
                    seen_reg_keys.insert(format!(r"{}\Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", name, sub).to_lowercase());
                }
            }
            if let Ok(key) = RegKey::predef(hive).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
                for (val, _) in key.enum_values().flatten() {
                    seen_reg_keys.insert(format!(r"{}\Software\Microsoft\Windows\CurrentVersion\Run -> {}", name, val).to_lowercase());
                }
            }
        }

        while matches!(
            stop_rx.recv_timeout(std::time::Duration::from_millis(450)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ) {
            let tick_time = now();

            // 1. Filesystem scan (matches baseline watch_roots depths 1:1)
            for (root, max_depth) in &watch_roots {
                scan_and_emit_fs(root, &mut seen_paths, &tx, &tick_time, 0, *max_depth);
            }

            // 2. Registry scan
            for (hive, name) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
                if let Ok(key) = RegKey::predef(hive).open_subkey("Software") {
                    for sub in key.enum_keys().flatten() {
                        let full = format!(r"{}\Software\{}", name, sub);
                        let full_lower = full.to_lowercase();
                        if seen_reg_keys.insert(full_lower) {
                            let _ = tx.send(TrackerLiveMsg {
                                time: tick_time.clone(),
                                action: "Создан ключ реестра".to_string(),
                                path: full,
                            });
                        }
                    }
                }
                if let Ok(key) = RegKey::predef(hive).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall") {
                    for sub in key.enum_keys().flatten() {
                        let full = format!(r"{}\Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", name, sub);
                        let full_lower = full.to_lowercase();
                        if seen_reg_keys.insert(full_lower) {
                            let _ = tx.send(TrackerLiveMsg {
                                time: tick_time.clone(),
                                action: "Создан ключ реестра".to_string(),
                                path: full,
                            });
                        }
                    }
                }
                if let Ok(key) = RegKey::predef(hive).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
                    for (val, _) in key.enum_values().flatten() {
                        let full = format!(r"{}\Software\Microsoft\Windows\CurrentVersion\Run -> {}", name, val);
                        let full_lower = full.to_lowercase();
                        if seen_reg_keys.insert(full_lower) {
                            let _ = tx.send(TrackerLiveMsg {
                                time: tick_time.clone(),
                                action: "Запись реестра".to_string(),
                                path: full,
                            });
                        }
                    }
                }
            }
        }
    });

    Ok((rx, stop_tx, child))
}

pub fn get_traced_apps_path() -> std::path::PathBuf {
    if let Ok(mut base) = std::env::current_exe() {
        base.pop();
        return base.join("traced_apps.json");
    }
    std::path::PathBuf::from("traced_apps.json")
}

pub fn load_traced_apps() -> Vec<TracedApp> {
    let p = get_traced_apps_path();
    if let Ok(content) = std::fs::read_to_string(&p) {
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    }
}

pub fn save_traced_apps(apps: &[TracedApp]) {
    let p = get_traced_apps_path();
    if let Ok(content) = serde_json::to_string_pretty(apps) {
        let _ = std::fs::write(&p, content);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_uwp_package_name() {
        assert_eq!(clean_uwp_package_name("40459File-New-Project.EarTrumpet"), "EarTrumpet");
        assert_eq!(clean_uwp_package_name("21090PaddyXu.QuickLook"), "QuickLook");
        assert_eq!(clean_uwp_package_name("Microsoft.WindowsAppRuntime.2"), "Microsoft WindowsAppRuntime 2");
        assert_eq!(clean_uwp_package_name("Microsoft.UI.Xaml.2.8"), "Microsoft UI Xaml 2 8");
        assert_eq!(clean_uwp_package_name("AppUp.IntelGraphicsExperience"), "IntelGraphicsExperience");
        assert_eq!(clean_uwp_package_name("NVIDIACorp.NVIDIAControlPanel"), "NVIDIAControlPanel");
        assert_eq!(clean_uwp_package_name("RealtekSemiconductorCorp.RealtekAudioControl"), "RealtekAudioControl");
        assert_eq!(clean_uwp_package_name("DevHome"), "DevHome");
    }

    #[test]
    fn test_parse_winget_list_output() {
        let sample = "\
Имя                                                          ИД                                  Версия           Доступно
-------------------------------------------------------------------------------------------------------------------------------
7-Zip 26.03 (x64)                                            7zip.7zip                           26.03            26.04
Antares 0.7.35                                               Fabio286.antares                    0.7.35           
Antigravity 2.19.1                                           Google.Antigravity                  2.19.1           2.24.0
";
        let parsed = parse_winget_list_output(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].name, "7-Zip 26.03 (x64)");
        assert_eq!(parsed[0].id, "7zip.7zip");
        assert_eq!(parsed[0].installed_version, "26.03");
        assert_eq!(parsed[0].available_version, Some("26.04".to_string()));

        assert_eq!(parsed[1].name, "Antares 0.7.35");
        assert_eq!(parsed[1].id, "Fabio286.antares");
        assert_eq!(parsed[1].installed_version, "0.7.35");
        assert_eq!(parsed[1].available_version, None);

        assert_eq!(parsed[2].name, "Antigravity 2.19.1");
        assert_eq!(parsed[2].id, "Google.Antigravity");
        assert_eq!(parsed[2].available_version, Some("2.24.0".to_string()));
    }

    #[test]
    fn test_scan_startup_items() {
        let items = scan_startup_items();
        println!("Found {} startup items", items.len());
        for it in &items {
            println!("Startup item: [{}] {} (Source: {}, Enabled: {})", it.source_type, it.name, it.source, it.is_enabled);
        }
        assert!(!items.is_empty(), "Should discover startup items on Windows");
        let has_reg = items.iter().any(|i| i.source_type.contains("run"));
        println!("Has registry autorun items: {}", has_reg);
    }

    #[test]
    fn test_system_snapshot() {
        let snap = take_system_snapshot();
        println!("HKLM Uninstall keys: {}", snap.uninstall_keys_hklm.len());
        println!("HKCU Uninstall keys: {}", snap.uninstall_keys_hkcu.len());
        println!("Program Files dirs: {}", snap.program_files_dirs.len());
        assert!(!snap.uninstall_keys_hklm.is_empty(), "HKLM uninstall keys must not be empty");
        assert!(!snap.program_files_dirs.is_empty(), "Program Files dirs must not be empty");

        let diff = diff_system_snapshot(&snap, "TestApp");
        println!("Immediate diff against self: {} traces", diff.len());
    }

    #[test]
    fn test_traced_apps_persistence() {
        let test_app = TracedApp {
            id: "test_traced_1".to_string(),
            name: "Test Traced Program".to_string(),
            install_date: "2026-10-20".to_string(),
            installer_path: "C:\\test\\setup.exe".to_string(),
            traces: vec![
                LeftoverTrace {
                    id: "trace_1".to_string(),
                    app_id: "test_traced_1".to_string(),
                    trace_type: "folder".to_string(),
                    path: "C:\\Program Files\\TestApp".to_string(),
                    size_bytes: 1024,
                    confidence: 100,
                    selected: true,
                }
            ],
        };
        let mut apps = load_traced_apps();
        apps.retain(|a| a.id != "test_traced_1");
        apps.push(test_app);
        save_traced_apps(&apps);

        let reloaded = load_traced_apps();
        assert!(reloaded.iter().any(|a| a.id == "test_traced_1"));

        // Clean up test app
        let cleaned: Vec<_> = reloaded.into_iter().filter(|a| a.id != "test_traced_1").collect();
        save_traced_apps(&cleaned);
    }

    #[test]
    fn test_scan_leftovers_test_app() {
        let apps = scan_win32_apps();
        if let Some(test_app) = apps.iter().find(|a| a.id == "PurgeCraftTestApp" || a.name.contains("PurgeCraft Test")) {
            let traces = scan_leftovers(test_app, &[]);
            println!("Found {} leftover traces for PurgeCraft Test App", traces.len());
            for t in &traces {
                println!("Trace: [{}] {}", t.trace_type, t.path);
            }
            assert!(traces.iter().any(|t| t.path.contains("PurgeCraftTestApp")), "Must find PurgeCraftTestApp leftovers");
        }
    }

    #[test]
    fn test_leftover_filter_excludes_other_installed_apps() {
        let make_app = |id: &str, name: &str, loc: &str, icon: &str, reg: &str| InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            version: "".to_string(),
            publisher: "".to_string(),
            install_date: "".to_string(),
            size_bytes: 0,
            install_location: loc.to_string(),
            uninstall_string: "".to_string(),
            registry_path: reg.to_string(),
            is_64bit: true,
            is_system_component: false,
            is_uwp: false,
            package_full_name: "".to_string(),
            display_icon: icon.to_string(),
            is_new: false,
            source_badge: "".to_string(),
        };
        let make_trace = |t_type: &str, path: &str| LeftoverTrace {
            id: format!("t_{path}"),
            app_id: "121a0be4".to_string(),
            trace_type: t_type.to_string(),
            path: path.to_string(),
            size_bytes: 100,
            confidence: 75,
            selected: false,
        };

        let target = make_app(
            "121a0be4-63bd-531e-acf8-fc3924c7e984",
            "Antigravity 2.24.0",
            "",
            r"C:\Users\dimal\AppData\Local\Programs\antigravity\Antigravity.exe,0",
            r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\121a0be4-63bd-531e-acf8-fc3924c7e984",
        );
        let other = make_app(
            "{99999999-0000-0000-0000-000000000001}_is1",
            "Antigravity IDE (User)",
            r"C:\Users\dimal\AppData\Local\Programs\Antigravity IDE\",
            r"C:\Users\dimal\AppData\Local\Programs\Antigravity IDE\Antigravity IDE.exe",
            r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\{99999999-0000-0000-0000-000000000001}_is1",
        );

        let tid = build_app_identity(&target);
        let others = build_other_app_identities(&tid, std::slice::from_ref(&other));

        // Must exclude traces belonging to Antigravity IDE (User)
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Roaming\Antigravity IDE"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Antigravity IDE"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("file", r"C:\Users\dimal\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Antigravity IDE\Antigravity IDE.lnk"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Programs\Antigravity IDE"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Programs"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("registry_key", r"HKEY_CURRENT_USER\Software\Antigravity IDE"), &tid, &others));
        assert!(belongs_to_other_installed_app(&make_trace("registry_key", r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\{99999999-0000-0000-0000-000000000001}_is1"), &tid, &others));

        // Must keep target Antigravity 2.24.0's own traces
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Roaming\Antigravity"), &tid, &others));
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\antigravity-updater"), &tid, &others));
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Temp\antigravity-stable-user-x64"), &tid, &others));
        assert!(!belongs_to_other_installed_app(&make_trace("file", r"C:\Users\dimal\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Antigravity.lnk"), &tid, &others));
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Programs\antigravity"), &tid, &others));
        assert!(!belongs_to_other_installed_app(&make_trace("registry_key", r"HKEY_CURRENT_USER\Software\121a0be4-63bd-531e-acf8-fc3924c7e984"), &tid, &others));

        // Reverse check: uninstalling Antigravity IDE must exclude Antigravity 2.24.0's traces
        let reverse_tid = build_app_identity(&other);
        let reverse_others = build_other_app_identities(&reverse_tid, std::slice::from_ref(&target));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Roaming\Antigravity"), &reverse_tid, &reverse_others));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Programs\antigravity"), &reverse_tid, &reverse_others));
        assert!(belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\antigravity-updater"), &reverse_tid, &reverse_others));
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Roaming\Antigravity IDE"), &reverse_tid, &reverse_others));

        // Duplicate entry pointing to identical install dir must not block target's own folder
        let dup_other = make_app(
            "dup_antigravity_x86",
            "Antigravity Legacy",
            r"C:\Users\dimal\AppData\Local\Programs\antigravity",
            "",
            "",
        );
        let dup_others = build_other_app_identities(&tid, &[dup_other]);
        assert!(!belongs_to_other_installed_app(&make_trace("folder", r"C:\Users\dimal\AppData\Local\Programs\antigravity"), &tid, &dup_others));
    }

    #[test]
    fn test_tracker_fs_baseline_prevents_existing_flood() {
        let base = std::env::temp_dir().join("purgecraft_tracker_test_root");
        let _ = std::fs::remove_dir_all(&base);
        let pre_nested = base.join("a").join("b");
        std::fs::create_dir_all(&pre_nested).unwrap();
        std::fs::write(pre_nested.join("existing.txt"), b"ok").unwrap();

        let mut seen = HashSet::new();
        record_existing_fs(&base, &mut seen, 0, 2);

        let (tx, rx) = std::sync::mpsc::channel();
        scan_and_emit_fs(&base, &mut seen, &tx, "22:10:00", 0, 2);
        assert!(rx.try_recv().is_err(), "Pre-existing files must not flood live log");

        let new_file = pre_nested.join("new_install.dll");
        std::fs::write(&new_file, b"dll").unwrap();
        scan_and_emit_fs(&base, &mut seen, &tx, "22:10:01", 0, 2);
        let msg = rx.try_recv().expect("Newly created file must be emitted");
        assert!(msg.path.ends_with("new_install.dll"));
        assert!(rx.try_recv().is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_running_processes_scan() {
        let dummy = InstalledApp {
            id: "explorer".to_string(),
            name: "Windows Explorer".to_string(),
            version: "1.0".to_string(),
            publisher: "Microsoft".to_string(),
            install_date: "20261020".to_string(),
            size_bytes: 1000,
            install_location: r"C:\NonExistentTestFolder123".to_string(),
            uninstall_string: "".to_string(),
            registry_path: "".to_string(),
            is_64bit: true,
            is_system_component: false,
            is_uwp: false,
            package_full_name: "".to_string(),
            display_icon: "".to_string(),
            is_new: false,
            source_badge: String::new(),
        };
        // Explorer is system critical so it should be excluded by safety check
        let procs = find_running_processes_for_app(&dummy);
        assert!(procs.is_empty(), "System-critical processes must not be targeted");
    }

    #[test]
    fn test_delayed_removal_reboot() {
        // Test that MoveFileExW can be called without panic
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join("purgecraft_test_locked.tmp");
        let _ = std::fs::write(&test_file, b"test delayed lock");
        let scheduled = schedule_delayed_removal_on_reboot(&test_file.to_string_lossy());
        println!("MoveFileExW scheduled: {}", scheduled);
        let _ = std::fs::remove_file(&test_file);
    }

    #[test]
    fn test_get_app_drive_letter() {
        let app_d = InstalledApp {
            id: "witcher3".to_string(),
            name: "The Witcher 3".to_string(),
            version: "1.32".to_string(),
            publisher: "CD PROJEKT RED".to_string(),
            install_date: "20261020".to_string(),
            size_bytes: 70_000_000_000,
            install_location: r#"D:\Games\The Witcher 3"#.to_string(),
            uninstall_string: r#""D:\Games\The Witcher 3\uninstall.exe""#.to_string(),
            registry_path: "".to_string(),
            is_64bit: true,
            is_system_component: false,
            is_uwp: false,
            package_full_name: "".to_string(),
            display_icon: r#"D:\Games\The Witcher 3\bin\x64\witcher3.exe,0"#.to_string(),
            is_new: false,
            source_badge: "[Steam]".to_string(),
        };
        assert_eq!(get_app_drive_letter(&app_d), 'D');

        let app_c = InstalledApp {
            id: "office".to_string(),
            name: "Microsoft Office".to_string(),
            version: "16.0".to_string(),
            publisher: "Microsoft".to_string(),
            install_date: "20261020".to_string(),
            size_bytes: 5_000_000_000,
            install_location: r#"C:\Program Files\Microsoft Office"#.to_string(),
            uninstall_string: "".to_string(),
            registry_path: "".to_string(),
            is_64bit: true,
            is_system_component: false,
            is_uwp: false,
            package_full_name: "".to_string(),
            display_icon: "".to_string(),
            is_new: false,
            source_badge: String::new(),
        };
        assert_eq!(get_app_drive_letter(&app_c), 'C');
    }

    #[test]
    fn shader_cleanup_respects_selection_and_refresh() {
        let root = crate::cache::tests::Fixture::new();
        for name in [r"AMD\VkCache", r"AMD\DxcCache", "D3DSCache", "unrelated"] {
            let dir = root.0.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("data"), b"abc").unwrap();
        }
        let scan = || shader_locations(&root.0, Path::new(""));
        let mut before = scan();
        assert_eq!(before.len(), 3);
        assert_eq!(before.iter().filter(|loc| loc.is_directx()).count(), 2);
        assert!(!before.iter().find(|loc| loc.id == "amd_vk").unwrap().is_directx());
        for loc in &mut before {
            loc.selected = loc.id == "dx_d3d";
        }
        let stats = clear_shader_cache_targets(&before);
        assert_eq!((stats.files, stats.bytes, stats.skipped), (1, 3, 0));
        let mut after = scan();
        preserve_shader_selection(&before, &mut after);
        assert_eq!(after.len(), 2);
        assert!(after.iter().all(|loc| !loc.selected));
        assert!(root.0.join("unrelated/data").exists());
    }

    #[test]
    fn test_scan_shader_caches() {
        let caches = scan_shader_caches();
        println!("Found {} shader cache locations", caches.len());
        for c in &caches {
            println!("Cache [{}]: {} ({} files, {:.2} MB) at {}", c.vendor, c.name, c.file_count, c.size_bytes as f64 / (1024.0 * 1024.0), c.path);
        }
    }

    #[test]
    fn library_manifest_requires_an_existing_game_subdirectory() {
        let root = crate::cache::tests::Fixture::new();
        let game = root.0.join("common").join("Example Game");
        std::fs::create_dir_all(&game).unwrap();
        assert_eq!(steam_game_dir(&root.0,"Example Game"),Some(game));
        for invalid in ["", "..", r"..\other", "Missing", r"C:\Windows"] {
            assert!(steam_game_dir(&root.0,invalid).is_none());
        }
    }

    #[test]
    fn test_steam_games_scan() {
        let steam_apps = scan_steam_library_games(&[]);
        println!("Discovered {} Steam games across library folders", steam_apps.len());
        for g in &steam_apps {
            println!("Steam Game: {} (Drive {}, Size {:.2} GB, Location: {})", g.name, get_app_drive_letter(g), g.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0), g.install_location);
            assert!(!g.install_location.to_lowercase().contains(r"steam\games"), "Steam game install location should never be icon cache folder");
        }
    }

    #[test]
    fn test_startup_impact() {
        assert_eq!(calculate_startup_impact("Steam Client Bootstrapper", "C:\\Steam\\steam.exe"), StartupImpact::High);
        assert_eq!(calculate_startup_impact("Discord", "C:\\Users\\user\\AppData\\Local\\Discord\\app.exe"), StartupImpact::High);
        assert_eq!(calculate_startup_impact("Realtek Audio Service", "C:\\Program Files\\Realtek\\RtkAud.exe"), StartupImpact::Low);
    }

    #[test]
    fn test_path_entries_scan() {
        let entries = scan_path_entries();
        println!("Scanned {} PATH entries across User and System", entries.len());
        assert!(!entries.is_empty(), "PATH entries should not be empty on Windows");
        let broken: Vec<_> = entries.iter().filter(|e| !e.exists).collect();
        println!("Found {} broken/dead PATH entries:", broken.len());
        for b in &broken {
            println!("  [DEAD PATH] (Sys: {}) {}", b.is_system, b.path);
        }
    }

    #[test]
    fn test_detect_runtime_duplicates() {
        let mock_apps = vec![
            InstalledApp {
                id: "vc2010_1".to_string(),
                name: "Microsoft Visual C++ 2010  x64 Redistributable - 10.0.40219".to_string(),
                version: "10.0.40219".to_string(),
                publisher: "Microsoft".to_string(),
                install_date: "20261020".to_string(),
                size_bytes: 20_000_000,
                install_location: "".to_string(),
                uninstall_string: "".to_string(),
                registry_path: "".to_string(),
                is_64bit: true,
                is_system_component: false,
                is_uwp: false,
                package_full_name: "".to_string(),
                display_icon: "".to_string(),
                is_new: false,
                source_badge: "".to_string(),
            },
            InstalledApp {
                id: "vc2010_2".to_string(),
                name: "Microsoft Visual C++ 2010  x64 Redistributable - 10.0.30319".to_string(),
                version: "10.0.30319".to_string(),
                publisher: "Microsoft".to_string(),
                install_date: "20261020".to_string(),
                size_bytes: 19_000_000,
                install_location: "".to_string(),
                uninstall_string: "".to_string(),
                registry_path: "".to_string(),
                is_64bit: true,
                is_system_component: false,
                is_uwp: false,
                package_full_name: "".to_string(),
                display_icon: "".to_string(),
                is_new: false,
                source_badge: "".to_string(),
            },
            InstalledApp {
                id: "vc2005".to_string(),
                name: "Microsoft Visual C++ 2005 Redistributable".to_string(),
                version: "8.0".to_string(),
                publisher: "Microsoft".to_string(),
                install_date: "20261020".to_string(),
                size_bytes: 10_000_000,
                install_location: "".to_string(),
                uninstall_string: "".to_string(),
                registry_path: "".to_string(),
                is_64bit: false,
                is_system_component: false,
                is_uwp: false,
                package_full_name: "".to_string(),
                display_icon: "".to_string(),
                is_new: false,
                source_badge: "".to_string(),
            },
        ];

        let groups = detect_runtime_duplicates(&mock_apps);
        assert!(!groups.is_empty(), "Should group runtimes");
        let vc_group = groups.iter().find(|g| g.family_name.contains("Visual C++")).expect("Must find VC++ group");
        assert_eq!(vc_group.items.len(), 3);
        assert_eq!(vc_group.duplicate_count, 0, "Different builds can coexist");
        let mut same = mock_apps[0].clone();
        same.id = "another_record".into();
        let mut component = same.clone();
        component.name.push_str(" Additional Runtime");
        let groups = detect_runtime_duplicates(&[mock_apps[0].clone(), same, component]);
        assert_eq!(groups[0].duplicate_count, 2);
        assert!(vc_group.has_deprecated, "Must flag VC++ 2005 as deprecated/EOL");
    }

    #[test]
    fn portable_file_does_not_remove_siblings_or_replacement_directory() {
        let root = crate::cache::tests::Fixture::new();
        let exe = root.0.join("tool.exe");
        let keep = root.0.join("keep.txt");
        std::fs::write(&exe, b"exe").unwrap();
        std::fs::write(&keep, b"keep").unwrap();
        let app = PortableApp {
            name: "tool".into(), exe_path: exe.to_string_lossy().into(),
            folder_path: exe.to_string_lossy().into(), size_bytes: 3,
            file_count: 1, modified_date: String::new(), selected: true,
        };
        assert_eq!(delete_portable_app(&app).unwrap(), 3);
        assert!(keep.exists());
        std::fs::create_dir(&exe).unwrap();
        assert!(delete_portable_app(&app).is_err());
        assert!(exe.exists());
    }

    #[test]
    fn test_portable_apps_scan() {
        let portables = scan_portable_apps(&[], &[]);
        println!("Discovered {} portable apps in default directories", portables.len());
        for p in &portables {
            println!("  [Portable] {} ({} files, {:.2} MB) -> {}", p.name, p.file_count, p.size_bytes as f64 / (1024.0 * 1024.0), p.exe_path);
        }
    }

    #[test]
    fn test_print_apps() {
        let mut win32 = scan_win32_apps();
        let uwp = scan_uwp_apps();
        println!("=== WIN32 APPS ({}) ===", win32.len());
        for (i, a) in win32.iter().take(15).enumerate() {
            println!("  Win32 [{}]: id='{}', name='{}', badge='{}'", i, a.id, a.name, a.source_badge);
        }
        println!("=== UWP APPS ({}) ===", uwp.len());
        for (i, a) in uwp.iter().take(15).enumerate() {
            println!("  UWP [{}]: id='{}', name='{}', badge='{}'", i, a.id, a.name, a.source_badge);
        }
        win32.extend(uwp);
        println!("=== SORTED COMBINED (take 20) ===");
        win32.sort_by_key(|a| a.name.to_lowercase());
        for (i, a) in win32.iter().take(20).enumerate() {
            println!("  [{}] name='{}' (len={}), badge='{}'", i, a.name, a.name.len(), a.source_badge);
        }
    }

    #[test]
    fn test_matches_app_token_and_safe_dir() {
        assert!(matches_app_token("PurgeCraft", "PurgeCraft"));
        assert!(matches_app_token("PurgeCraft_Data", "PurgeCraft"));
        assert!(matches_app_token("PurgeCraft-Temp", "PurgeCraft"));
        assert!(matches_app_token("My PurgeCraft App", "PurgeCraft"));
        assert!(!matches_app_token("BarcodeGenerator", "Code"));
        assert!(!matches_app_token("UncodeApp", "Code"));
        assert!(!matches_app_token("MyGameStudio", "Game"));

        assert!(!is_safe_app_dir(Path::new(r"C:\Windows")));
        assert!(!is_safe_app_dir(Path::new(r"C:\Program Files")));
        assert!(!is_safe_app_dir(Path::new(r"D:\Games")));
        assert!(!is_safe_app_dir(Path::new(r"D:\SteamLibrary\steamapps\common")));
        assert!(!is_safe_app_dir(Path::new(r"C:\")));
        assert!(!is_safe_app_dir(Path::new(r"D:\")));

        assert!(is_safe_app_dir(Path::new(r"D:\Games\MyCustomGame")));
        assert!(is_safe_app_dir(Path::new(r"D:\SteamLibrary\steamapps\common\Unturned")));
    }

    #[test]
    fn test_parse_reg_hive_and_sub_edge_cases() {
        assert_eq!(
            parse_reg_hive_and_sub(r"HKLM\SOFTWARE\TestApp"),
            Some((HKEY_LOCAL_MACHINE, r"SOFTWARE\TestApp".to_string()))
        );
        assert_eq!(
            parse_reg_hive_and_sub(r"  HKEY_CURRENT_USER\Software\MyApp  "),
            Some((HKEY_CURRENT_USER, r"Software\MyApp".to_string()))
        );
        assert_eq!(
            parse_reg_hive_and_sub(r"HKCC\System\CurrentControlSet"),
            Some((HKEY_CURRENT_CONFIG, r"System\CurrentControlSet".to_string()))
        );
        assert_eq!(parse_reg_hive_and_sub("INVALID\\Path"), None);
    }

    #[test]
    fn test_clean_uwp_package_name_edge_cases() {
        assert_eq!(clean_uwp_package_name("Microsoft.WindowsCalculator"), "Microsoft WindowsCalculator");
        assert_eq!(clean_uwp_package_name("22450.AppName.123"), "AppName 123");
        assert_eq!(clean_uwp_package_name("SingleWord"), "SingleWord");
    }

    #[test]
    fn test_normalize_reg_key_for_export_and_xml_escape() {
        assert_eq!(
            normalize_reg_key_for_export(r"HKCU\Software\TestApp -> RunValue"),
            Some(r"HKEY_CURRENT_USER\Software\TestApp".to_string())
        );
        assert_eq!(
            normalize_reg_key_for_export(r"HKLM\SOFTWARE\Vendor\"),
            Some(r"HKEY_LOCAL_MACHINE\SOFTWARE\Vendor".to_string())
        );
        assert_eq!(normalize_reg_key_for_export("   "), None);

        let traces = vec![
            LeftoverTrace {
                id: "1".to_string(),
                app_id: "a".to_string(),
                trace_type: "file".to_string(),
                path: r#"C:\Test & <Demo>\app.cfg"#.to_string(),
                size_bytes: 42,
                confidence: 100,
                selected: true,
            },
            LeftoverTrace {
                id: "2".to_string(),
                app_id: "a".to_string(),
                trace_type: "registry_key".to_string(),
                path: r#"HKCU\Software\"Demo" & Co"#.to_string(),
                size_bytes: 0,
                confidence: 100,
                selected: true,
            },
        ];
        let xml = generate_traces_xml(r#"App & "1""#, &traces);
        assert!(xml.contains(r#"application="App &amp; &quot;1&quot;""#));
        assert!(xml.contains(r#"C:\Test &amp; &lt;Demo&gt;\app.cfg"#));
        assert!(xml.contains(r#"HKCU\Software\&quot;Demo&quot; &amp; Co"#));
    }

    #[test]
    fn test_delete_dir_contents_safe_preserves_target_and_cleans_dir() {
        let base = std::env::temp_dir().join(format!("purgecraft_safe_del_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sub = base.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(base.join("a.tmp"), b"12345").unwrap();
        std::fs::write(sub.join("b.tmp"), b"67890").unwrap();

        let mut files = 0;
        let mut bytes = 0;
        delete_dir_contents_safe(&base, &mut files, &mut bytes);
        assert_eq!(files, 2);
        assert_eq!(bytes, 10);
        assert!(!base.join("a.tmp").exists());
        assert!(!sub.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_folder_prefix_matching_safety() {
        let deleted_folders = [r"c:\program files\app\".to_string()];
        let is_handled = |path: &str| {
            let norm = path.to_lowercase().replace('/', "\\");
            let norm_trimmed = norm.trim_end_matches('\\');
            deleted_folders
                .iter()
                .any(|f| norm_trimmed == f.trim_end_matches('\\') || norm.starts_with(f))
        };
        assert!(is_handled(r"C:\Program Files\App"));
        assert!(is_handled(r"C:\Program Files\App\"));
        assert!(is_handled(r"C:\Program Files\App\data.bin"));
        // Sibling folder starting with "App" must NOT be flagged as already handled
        assert!(!is_handled(r"C:\Program Files\App2\data.bin"));
        assert!(!is_handled(r"C:\Program Files\App_Extra"));
    }

    #[test]
    fn test_process_match_isolates_sibling_install_dirs() {
        let install_loc = r"c:\users\dimal\appdata\local\programs\antigravity";
        let target_names = vec!["antigravity.exe".to_string(), "uninstall antigravity.exe".to_string()];
        let app_token = "antigravity";

        // Own executable inside `antigravity` directory MUST match
        assert!(does_process_match_app(
            install_loc,
            &target_names,
            app_token,
            "antigravity.exe",
            r"c:\users\dimal\appdata\local\programs\antigravity\antigravity.exe",
        ));

        // Sibling `Antigravity IDE.exe` inside `Antigravity IDE` directory MUST NOT match!
        assert!(!does_process_match_app(
            install_loc,
            &target_names,
            app_token,
            "antigravity ide.exe",
            r"c:\users\dimal\appdata\local\programs\antigravity ide\antigravity ide.exe",
        ));
    }
}

// --- Known Apps Cache for Highlighting Newly Installed Programs ---

pub fn get_known_apps_path() -> std::path::PathBuf {
    if let Ok(mut base) = std::env::current_exe() {
        base.pop();
        return base.join("known_apps.json");
    }
    std::path::PathBuf::from("known_apps.json")
}

// --- Realtime Streaming Leftovers Scanner & Cleaner ---

#[derive(Clone, Debug)]
pub enum ScanProgressMsg {
    Path { path: String, progress: f32 },
    TraceFound(LeftoverTrace),
    Done(Vec<LeftoverTrace>),
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum DeleteProgressMsg {
    ItemDeleted {
        path: String,
        success: bool,
        log_line: String,
        progress: f32,
    },
    Done {
        deleted_count: usize,
        bytes_freed: u64,
        log_path: std::path::PathBuf,
        log_content: String,
        scheduled_reboot_items: Vec<String>,
        backup_dir: Option<std::path::PathBuf>,
    },
}

pub fn parse_reg_hive_and_sub(full: &str) -> Option<(winreg::HKEY, String)> {
    let trimmed = full.trim();
    if let Some(rest) = trimmed.strip_prefix("HKEY_CURRENT_USER\\").or_else(|| trimmed.strip_prefix("HKCU\\")) {
        Some((HKEY_CURRENT_USER, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix("HKEY_LOCAL_MACHINE\\").or_else(|| trimmed.strip_prefix("HKLM\\")) {
        Some((HKEY_LOCAL_MACHINE, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix("HKEY_CLASSES_ROOT\\").or_else(|| trimmed.strip_prefix("HKCR\\")) {
        Some((HKEY_CLASSES_ROOT, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix("HKEY_USERS\\").or_else(|| trimmed.strip_prefix("HKU\\")) {
        Some((HKEY_USERS, rest.to_string()))
    } else {
        trimmed
            .strip_prefix("HKEY_CURRENT_CONFIG\\")
            .or_else(|| trimmed.strip_prefix("HKCC\\"))
            .map(|rest| (HKEY_CURRENT_CONFIG, rest.to_string()))
    }
}

pub fn delete_registry_key_by_path(path: &str) -> bool {
    if let Some((hive, subkey)) = parse_reg_hive_and_sub(path) {
        let root = RegKey::predef(hive);
        // 1. If key is already gone, return true immediately!
        if root.open_subkey_with_flags(&subkey, KEY_READ).is_err() {
            return true;
        }
        // 2. Fast native Win32 deletion (<1ms)
        #[cfg(windows)]
        {
            if native_delete_reg_tree(hive, &subkey) {
                return true;
            }
        }
        // 3. Fallback to winreg delete_subkey_all
        if root.delete_subkey_all(&subkey).is_ok() {
            return true;
        }
        // 4. Verify if it's gone
        if root.open_subkey_with_flags(&subkey, KEY_READ).is_err() {
            return true;
        }
    }
    let mut cmd = Command::new("reg");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args(["delete", path, "/f"]).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn spawn_scan_leftovers_stream(
    app: InstalledApp,
    traced_apps: Vec<TracedApp>,
    other_apps: Vec<InstalledApp>,
) -> std::sync::mpsc::Receiver<ScanProgressMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let targets = build_app_leftover_targets(&app, &traced_apps);
        let target_id = build_app_identity(&app);
        let other_ids = build_other_app_identities(&target_id, &other_apps);
        let mut found_traces = Vec::new();
        let total = targets.len().max(1);
        let mut last_ui_update = std::time::Instant::now();

        for (idx, (t_type, p_str)) in targets.iter().enumerate() {
            let progress = (idx as f32) / (total as f32);
            let now = std::time::Instant::now();
            if now.duration_since(last_ui_update) >= std::time::Duration::from_millis(16) || idx == total - 1 {
                let _ = tx.send(ScanProgressMsg::Path {
                    path: p_str.clone(),
                    progress,
                });
                last_ui_update = now;
            }
            if let Some(trace) = check_target_exists(t_type, p_str, &app, &mut found_traces) {
                if belongs_to_other_installed_app(&trace, &target_id, &other_ids) {
                    found_traces.pop();
                } else {
                    let _ = tx.send(ScanProgressMsg::TraceFound(trace));
                }
            }
        }
        let mut seen = HashSet::new();
        found_traces.retain(|t| seen.insert(t.path.to_lowercase()));

        let _ = tx.send(ScanProgressMsg::Path {
            path: "Сканирование завершено".to_string(),
            progress: 1.0,
        });
        let _ = tx.send(ScanProgressMsg::Done(found_traces));
    });
    rx
}

pub fn spawn_delete_leftovers_stream(
    app_name: String,
    traces: Vec<LeftoverTrace>,
    uninstall_reg_paths: Vec<String>,
    use_recycle_bin: bool,
    backup_registry: bool,
) -> std::sync::mpsc::Receiver<DeleteProgressMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut log_lines = Vec::new();
        let mut deleted_count = 0;
        let mut bytes_freed = 0;
        let mut scheduled_reboot_items = Vec::new();

        let backup_dir = if backup_registry {
            backup_registry_traces(&app_name, &traces, &uninstall_reg_paths)
        } else {
            None
        };
        if let Some(ref bdir) = backup_dir {
            let time_str = chrono::Local::now().format("%Y-%m-%d - %H:%M:%S").to_string();
            log_lines.push(format!("{} [BACKUP] Registry exported to {}", time_str, bdir.display()));
        }

        // Track already removed folders and registry keys to skip thousands of child entries instantly
        let mut deleted_folders: Vec<String> = Vec::new();
        let mut deleted_reg_prefixes: Vec<String> = Vec::new();

        // Sort traces parent-first:
        // 1. Folders first (by shortest path length so parent folders delete before child folders)
        // 2. Registry keys (without ->) next (by shortest path length)
        // 3. Registry values (with ->) next
        // 4. Files next
        // 5. Appx packages last
        let mut sorted_traces = traces;
        sorted_traces.sort_by(|a, b| {
            let type_rank = |t: &LeftoverTrace| match t.trace_type.as_str() {
                "folder" => 0,
                "registry_key" if !t.path.contains(" -> ") => 1,
                "registry_key" => 2,
                "file" => 3,
                _ => 4,
            };
            let r_a = type_rank(a);
            let r_b = type_rank(b);
            if r_a != r_b {
                r_a.cmp(&r_b)
            } else {
                a.path.len().cmp(&b.path.len())
            }
        });

        let total = sorted_traces.len().max(1);
        let mut last_ui_update = std::time::Instant::now();

        for (i, trace) in sorted_traces.iter().enumerate() {
            let progress = (i as f32) / (total as f32);
            let norm = trace.path.to_lowercase().replace('/', "\\");
            let norm_trimmed = norm.trim_end_matches('\\');

            let already_handled = if trace.trace_type == "file" || trace.trace_type == "folder" {
                deleted_folders.iter().any(|f| norm_trimmed == f.trim_end_matches('\\') || norm.starts_with(f))
            } else if trace.trace_type == "registry_key" {
                let key_part = if let Some(idx) = norm.find(" -> ") {
                    norm[..idx].trim()
                } else {
                    norm.as_str()
                };
                deleted_reg_prefixes.iter().any(|r| key_part == r || key_part.starts_with(&format!("{}\\", r)))
            } else {
                false
            };

            let (success, scheduled_reboot) = if already_handled {
                (true, false)
            } else {
                let res = delete_trace_with_options(trace, use_recycle_bin);
                if res.0 && !res.1 {
                    if trace.trace_type == "folder" {
                        let mut f = norm.clone();
                        if !f.ends_with('\\') {
                            f.push('\\');
                        }
                        deleted_folders.push(f);
                    } else if trace.trace_type == "registry_key" && !trace.path.contains(" -> ") {
                        let r = norm.trim_end_matches('\\').to_string();
                        deleted_reg_prefixes.push(r);
                    }
                }
                res
            };

            let time_str = chrono::Local::now().format("%Y-%m-%d - %H:%M:%S").to_string();
            let log_line = if scheduled_reboot {
                format!("{} [ОТЛОЖЕНО] Запланировано удаление при перезагрузке (MoveFileEx): {}", time_str, trace.path)
            } else {
                format!("{} Removing {}", time_str, trace.path)
            };
            log_lines.push(log_line.clone());

            if success {
                deleted_count += 1;
                bytes_freed += trace.size_bytes;
            }
            if scheduled_reboot {
                scheduled_reboot_items.push(trace.path.clone());
            }

            let now = std::time::Instant::now();
            if now.duration_since(last_ui_update) >= std::time::Duration::from_millis(30) || i == total - 1 {
                let _ = tx.send(DeleteProgressMsg::ItemDeleted {
                    path: trace.path.clone(),
                    success,
                    log_line,
                    progress,
                });
                last_ui_update = now;
            }
        }

        // Clean registry uninstall keys if specified (supports both single and batch targets)
        for reg_p in &uninstall_reg_paths {
            if !reg_p.is_empty() {
                let time_str = chrono::Local::now().format("%Y-%m-%d - %H:%M:%S").to_string();
                let _ = delete_registry_key_by_path(reg_p);
                log_lines.push(format!("{} Removing Uninstall registry key {}", time_str, reg_p));
            }
        }

        // Save log file in logs/ directory
        let log_dir = if let Ok(mut base) = std::env::current_exe() {
            base.pop();
            let d = base.join("logs");
            let _ = std::fs::create_dir_all(&d);
            d
        } else {
            let _ = std::fs::create_dir_all("logs");
            std::path::PathBuf::from("logs")
        };

        let safe_title: String = app_name.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        let log_filename = format!("uninstall_{}_{}.log", safe_title, chrono::Local::now().format("%Y%m%d_%H%M%S"));
        let log_path = log_dir.join(&log_filename);
        let log_content = log_lines.join("\r\n");
        let _ = std::fs::write(&log_path, &log_content);

        let _ = tx.send(DeleteProgressMsg::Done {
            deleted_count,
            bytes_freed,
            log_path,
            log_content,
            scheduled_reboot_items,
            backup_dir,
        });
    });
    rx
}

pub fn generate_traces_xml(app_name: &str, traces: &[LeftoverTrace]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str(&format!(
        "<UninstallToolLog application=\"{}\" date=\"{}\">\n",
        crate::types::xml_escape(app_name),
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    ));
    xml.push_str("  <FileSystem>\n");
    for t in traces.iter().filter(|t| t.trace_type != "registry_key") {
        xml.push_str(&format!(
            "    <Item path=\"{}\" type=\"{}\" size_bytes=\"{}\" />\n",
            crate::types::xml_escape(&t.path),
            crate::types::xml_escape(&t.trace_type),
            t.size_bytes
        ));
    }
    xml.push_str("  </FileSystem>\n");
    xml.push_str("  <Registry>\n");
    for t in traces.iter().filter(|t| t.trace_type == "registry_key") {
        xml.push_str(&format!(
            "    <Item path=\"{}\" />\n",
            crate::types::xml_escape(&t.path)
        ));
    }
    xml.push_str("  </Registry>\n");
    xml.push_str("</UninstallToolLog>\n");
    xml
}

pub fn export_traces_to_xml(app_name: &str, traces: &[LeftoverTrace]) -> Result<std::path::PathBuf, String> {
    let xml = generate_traces_xml(app_name, traces);

    let export_dir = if let Ok(mut base) = std::env::current_exe() {
        base.pop();
        let d = base.join("exports");
        let _ = std::fs::create_dir_all(&d);
        d
    } else {
        let _ = std::fs::create_dir_all("exports");
        std::path::PathBuf::from("exports")
    };

    let safe_title: String = app_name.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
    let export_path = export_dir.join(format!("{}_leftovers_{}.xml", safe_title, chrono::Local::now().format("%Y%m%d_%H%M%S")));
    std::fs::write(&export_path, xml).map_err(|e| e.to_string())?;
    Ok(export_path)
}



