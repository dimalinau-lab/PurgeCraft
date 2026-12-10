use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;
use serde::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    // 1. Основные
    pub skip_uac_task: bool,
    pub explorer_context_menu: bool,
    pub check_updates: bool,
    pub check_beta: bool,
    #[serde(default = "default_github_repo")]
    pub github_repo: String,
    pub show_in_control_panel: bool,
    pub use_total_commander: bool,
    pub language: String,

    // 2. Интерфейс
    pub show_toolbar_labels: bool,
    pub compact_list: bool,
    pub mark_32bit: bool,
    pub theme_mode: String, // "system", "dark", "light"
    #[serde(default = "default_text_scale")]
    pub text_scale: f32,

    // 3. Деинсталлятор
    pub tree_updates_mode: String, // "collapsed", "expanded", "hidden"
    pub highlight_recent: bool,
    pub popup_recent: bool,
    pub show_recent_in_toolbar: bool,
    pub wizard_auto_start: String, // "auto", "ask", "never"
    #[serde(default = "default_true")]
    pub use_recycle_bin: bool,
    #[serde(default = "default_true")]
    pub backup_registry: bool,
}

fn default_true() -> bool {
    true
}

fn default_text_scale() -> f32 {
    1.15
}

fn default_github_repo() -> String {
    "dimalinau-lab/PurgeCraft".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            skip_uac_task: true,
            explorer_context_menu: false,
            check_updates: true,
            check_beta: false,
            github_repo: default_github_repo(),
            show_in_control_panel: true,
            use_total_commander: false,
            language: crate::i18n::Language::detect_system().label().to_string(),

            show_toolbar_labels: true,
            compact_list: false,
            mark_32bit: true,
            theme_mode: "dark".to_string(),
            text_scale: 1.15,

            tree_updates_mode: "collapsed".to_string(),
            highlight_recent: true,
            popup_recent: true,
            show_recent_in_toolbar: true,
            wizard_auto_start: "auto".to_string(),
            use_recycle_bin: true,
            backup_registry: true,
        }
    }
}

pub fn get_settings_path() -> PathBuf {
    if let Ok(mut base) = std::env::current_exe() {
        base.pop();
        return base.join("settings.json");
    }
    PathBuf::from("settings.json")
}

pub fn load_settings() -> AppSettings {
    let p = get_settings_path();
    if let Ok(content) = std::fs::read_to_string(&p) {
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        AppSettings::default()
    }
}

pub fn save_settings(settings: &AppSettings) {
    let p = get_settings_path();
    if let Ok(content) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(&p, content);
    }
    apply_explorer_context_menu(settings.explorer_context_menu, &settings.language);
    apply_skip_uac_task(settings.skip_uac_task);
    apply_control_panel_icon(settings.show_in_control_panel);
}

pub fn apply_skip_uac_task(enable: bool) {
    let exe_path = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return,
    };
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;

    if enable {
        let mut cmd = std::process::Command::new("schtasks");
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let _ = cmd.args([
            "/create", "/tn", "PurgeCraftSkipUAC",
            "/tr", &format!("\"{}\"", exe_path),
            "/sc", "onlogon",
            "/rl", "highest",
            "/f"
        ]).output();
    } else {
        let mut cmd = std::process::Command::new("schtasks");
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let _ = cmd.args(["/delete", "/tn", "PurgeCraftSkipUAC", "/f"]).output();
    }
}

pub fn apply_control_panel_icon(enable: bool) {
    let exe_path = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return,
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PurgeCraft";
    if enable {
        if let Ok((key, _)) = hkcu.create_subkey(path) {
            let _ = key.set_value("DisplayName", &"PurgeCraft");
            let _ = key.set_value("DisplayIcon", &format!("\"{}\",0", exe_path));
            let _ = key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"));
            let _ = key.set_value("Publisher", &"PurgeCraft");
            let _ = key.set_value("UninstallString", &format!("\"{}\" --uninstall", exe_path));
        }
    } else {
        let parent = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
        if let Ok(uninst) = hkcu.open_subkey_with_flags(parent, KEY_ALL_ACCESS) {
            let _ = uninst.delete_subkey_all("PurgeCraft");
        }
    }
}

pub fn apply_explorer_context_menu(enable: bool, language: &str) {
    let exe_path = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return,
    };
    let lang = crate::i18n::Language::from_label(language);
    let (track_label, clean_label) = match lang {
        crate::i18n::Language::Chinese => (
            "使用 PurgeCraft 安装并监控",
            "使用 PurgeCraft 查找残留",
        ),
        crate::i18n::Language::French => (
            "Installer et suivre (PurgeCraft)",
            "Rechercher les résidus (PurgeCraft)",
        ),
        crate::i18n::Language::Spanish => (
            "Instalar y rastrear (PurgeCraft)",
            "Buscar restos con PurgeCraft",
        ),
        crate::i18n::Language::Japanese => (
            "PurgeCraft でインストール＆追跡",
            "PurgeCraft で残存項目を検索",
        ),
        crate::i18n::Language::English => (
            "Install and Trace (PurgeCraft)",
            "Find Leftovers with PurgeCraft",
        ),
        crate::i18n::Language::Russian => (
            "Установить и следить (PurgeCraft)",
            "Найти остатки через PurgeCraft",
        ),
    };

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let track_targets = [
        r"Software\Classes\exefile\shell",
        r"Software\Classes\Msi.Package\shell",
    ];

    for parent in track_targets {
        if let Ok((shell_key, _)) = hkcu.create_subkey(parent) {
            if enable {
                if let Ok((track_key, _)) = shell_key.create_subkey("PurgeCraftTrack") {
                    let _ = track_key.set_value("", &track_label);
                    let _ = track_key.set_value("Icon", &format!("\"{}\",0", exe_path));
                    if let Ok((cmd_key, _)) = track_key.create_subkey("command") {
                        let _ = cmd_key.set_value("", &format!("\"{}\" --track \"%1\"", exe_path));
                    }
                }
            } else {
                let _ = shell_key.delete_subkey_all("PurgeCraftTrack");
            }
        }
    }

    let clean_targets = [
        r"Software\Classes\Directory\shell",
        r"Software\Classes\lnkfile\shell",
    ];

    for parent in clean_targets {
        if let Ok((shell_key, _)) = hkcu.create_subkey(parent) {
            if enable {
                if let Ok((clean_key, _)) = shell_key.create_subkey("PurgeCraftClean") {
                    let _ = clean_key.set_value("", &clean_label);
                    let _ = clean_key.set_value("Icon", &format!("\"{}\",0", exe_path));
                    if let Ok((cmd_key, _)) = clean_key.create_subkey("command") {
                        let _ = cmd_key.set_value("", &format!("\"{}\" --clean-path \"%1\"", exe_path));
                    }
                }
            } else {
                let _ = shell_key.delete_subkey_all("PurgeCraftClean");
            }
        }
    }
}

pub fn is_windows_dark_mode() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") {
        if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
            return val == 0;
        }
    }
    true
}

pub fn resolve_dark_mode(theme_mode: &str) -> bool {
    match theme_mode {
        "light" => false,
        "system" => is_windows_dark_mode(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_defaults_and_serde_roundtrip() {
        let def = AppSettings::default();
        assert_eq!(def.theme_mode, "dark");
        assert!(resolve_dark_mode("dark"));
        assert!(!resolve_dark_mode("light"));
        assert!((def.text_scale - 1.15).abs() < f32::EPSILON);

        let json = serde_json::to_string(&def).unwrap();
        let parsed: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.github_repo, def.github_repo);
        assert_eq!(parsed.wizard_auto_start, "auto");
    }

    #[test]
    fn test_settings_partial_json_falls_back_to_default() {
        // Missing required fields should gracefully fall back rather than panicking
        let broken = r#"{"language": "English"}"#;
        let parsed: AppSettings = serde_json::from_str(broken).unwrap_or_default();
        assert_eq!(parsed.github_repo, "dimalinau-lab/PurgeCraft");
    }
}
