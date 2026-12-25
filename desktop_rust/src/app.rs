use std::process::Command;
use std::collections::{HashSet, HashMap};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

use eframe::egui::{self, Color32, RichText, Stroke};
use crate::scanner::{
    self, scan_desktop_apps, scan_uwp_apps, scan_startup_items,
    load_traced_apps,
    spawn_scan_leftovers_stream,
    ScanProgressMsg, DeleteProgressMsg,
    InstalledApp, StartupItem, LeftoverTrace, TracedApp, SystemSnapshot,
    ShaderCacheLocation,
    PathEntry, scan_path_entries,
    PortableApp, scan_portable_apps,
    RuntimeFamilyGroup, detect_runtime_duplicates,
    WingetAppItem, scan_winget_packages,
};
use crate::settings::{AppSettings, load_settings, save_settings, resolve_dark_mode};
use crate::autoupdater;
use crate::types::{
    WizardPhase, ActiveTab, SettingsTab, AppCategory, StartupFilter, TrackerStep,
    SortColumn, SortOrder, jump_to_regedit, open_system_folder, spawn_size_calculator,
    UninstallerViewMode,
};
use crate::tabs;
use crate::modals;

pub type WingetTaskMsg = (Result<String, String>, Option<Vec<WingetAppItem>>);
pub type Win32ScanMsg = (Vec<InstalledApp>, Vec<TracedApp>);
pub type TreemapCacheKey = (u64, AppCategory, Option<char>, String);

#[derive(PartialEq, Clone)]
pub struct AppFilterKey {
    pub query: String,
    pub category: AppCategory,
    pub drive_filter: Option<char>,
    pub sort_column: SortColumn,
    pub sort_order: SortOrder,
    pub highlight_recent: bool,
    pub tree_updates_mode: String,
    pub apps_generation: u64,
}

pub struct PurgeCraftApp {
    pub active_tab: ActiveTab,
    pub uninstaller_view: UninstallerViewMode,
    pub category: AppCategory,
    pub drive_filter: Option<char>,
    pub startup_filter: StartupFilter,
    pub apps: Vec<InstalledApp>,
    pub startup_items: Vec<StartupItem>,
    pub selected_app_idx: Option<usize>,
    pub search_query: String,
    pub status_msg: String,
    pub dark_mode: bool,

    // Background size calculation stream
    pub size_rx: Option<std::sync::mpsc::Receiver<(String, u64)>>,
    pub measured_ids: HashSet<String>,

    // Sorting
    pub sort_column: SortColumn,
    pub sort_order: SortOrder,

    // Real App Icon texture cache & async worker
    pub icon_textures: HashMap<String, Option<egui::TextureHandle>>,
    pub icon_requested: HashSet<String>,
    pub icon_req_tx: std::sync::mpsc::Sender<(String, String)>,
    pub icon_res_rx: std::sync::mpsc::Receiver<(String, Option<egui::ColorImage>)>,
    pub win32_rx: Option<std::sync::mpsc::Receiver<Win32ScanMsg>>,
    pub pending_clean_path: Option<String>,
    pub treemap_cache_key: Option<TreemapCacheKey>,
    pub cached_treemap_apps: Vec<(usize, u64)>,

    // Batch operations
    pub batch_selected: HashSet<String>, // set of app.id
    pub batch_queue_open: bool,
    pub batch_queue_apps: Vec<InstalledApp>,
    pub batch_queue_idx: usize,
    pub batch_queue_statuses: Vec<String>,
    pub batch_queue_child: Option<std::process::Child>,
    pub batch_force_open: bool,
    pub batch_force_apps: Vec<InstalledApp>,

    // Leftovers wizard (1:1 with Uninstall Tool 4-step wizard)
    pub wizard_open: bool,
    pub wizard_phase: WizardPhase,
    pub wizard_app_title: String,
    pub wizard_target_app: Option<InstalledApp>,
    pub wizard_extra_apps: Vec<InstalledApp>,
    pub wizard_scan_current_path: String,
    pub wizard_scan_progress: f32,
    pub wizard_scan_rx: Option<std::sync::mpsc::Receiver<ScanProgressMsg>>,
    pub wizard_traces: Vec<LeftoverTrace>,
    pub wizard_delete_progress: f32,
    pub wizard_delete_rx: Option<std::sync::mpsc::Receiver<DeleteProgressMsg>>,
    pub wizard_last_log_path: Option<std::path::PathBuf>,
    pub wizard_last_log_content: String,
    pub wizard_last_backup_dir: Option<std::path::PathBuf>,
    pub wizard_xml_status: Option<String>,
    pub wizard_report: Option<String>,
    pub wizard_ask_open: bool,
    pub wizard_ask_app: Option<InstalledApp>,

    // Uninstaller Execution & Waiting
    pub uninstall_confirm_open: bool,
    pub uninstall_target_app: Option<InstalledApp>,
    pub uninstall_waiting_open: bool,
    pub uninstall_waiting_app: Option<InstalledApp>,
    pub uninstall_child: Option<std::process::Child>,

    // Force removal confirm
    pub force_confirm_open: bool,
    pub force_confirm_app: Option<InstalledApp>,

    // Running processes detection & termination modal
    pub running_processes_modal_open: bool,
    pub running_processes: Vec<scanner::RunningProcessInfo>,
    pub running_processes_target_app: Option<InstalledApp>,

    // Delayed reboot files removal modal
    pub delayed_removal_modal_open: bool,
    pub delayed_removal_files: Vec<String>,

    // New Apps Notification
    pub history: crate::recent::History,
    pub history_error: Option<String>,
    pub recent_popup_open: bool,

    // Related / Dependent Apps (S18/S19)
    pub related_apps_open: bool,
    pub related_apps_primary: Option<InstalledApp>,
    pub related_apps_matches: Vec<InstalledApp>,

    // XML Viewer (S17) & Traced Manager
    pub xml_viewer_open: bool,
    pub xml_viewer_title: String,
    pub xml_viewer_content: String,
    pub xml_viewer_copied: bool,
    pub traced_manager_open: bool,

    // Post-tracker binding (S15/S16)
    pub tracker_post_open: bool,
    pub tracker_post_candidates: Vec<InstalledApp>,
    pub tracker_post_selected_idx: usize,
    pub tracker_post_custom_name: String,
    pub tracker_post_use_custom: bool,

    // Control Panel self-uninstall (--uninstall)
    pub self_uninstall_open: bool,

    // Startup entry delete confirmation
    pub startup_delete_confirm_open: bool,
    pub startup_delete_target: Option<StartupItem>,

    // Remove entry confirm
    pub remove_entry_confirm_open: bool,
    pub remove_entry_confirm_app: Option<InstalledApp>,
    pub focus_search_requested: bool,
    pub uwp_rx: Option<std::sync::mpsc::Receiver<Vec<InstalledApp>>>,

    // Add Startup Item Dialog
    pub add_startup_modal_open: bool,
    pub new_startup_name: String,
    pub new_startup_path: String,
    pub new_startup_args: String,
    pub new_startup_hklm: bool,
    pub new_startup_error: Option<String>,

    // Install Tracker
    pub tracker_modal_open: bool,
    pub tracker_step: TrackerStep,
    pub tracker_installer_path: String,
    pub tracker_app_name: String,
    pub tracker_snapshot_before: Option<SystemSnapshot>,
    pub tracker_traces: Vec<LeftoverTrace>,
    pub traced_apps: Vec<TracedApp>,
    pub tracker_live_log: std::collections::VecDeque<scanner::TrackerLiveMsg>,
    pub tracker_rx: Option<std::sync::mpsc::Receiver<scanner::TrackerLiveMsg>>,
    pub tracker_stop_tx: Option<std::sync::mpsc::Sender<()>>,
    pub tracker_child: Option<std::process::Child>,
    pub tracker_process_finished: bool,

    // Settings Window
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub settings: AppSettings,
    pub temp_settings: AppSettings,

    // Detached modal windows (rendered in native OS viewports outside the main window)
    pub detached_modals: HashSet<&'static str>,

    // Shader Cache Cleaner
    pub shader_modal_open: bool,
    pub shader_review: bool,
    pub shader_locations: Vec<ShaderCacheLocation>,
    pub shader_clean_msg: Option<String>,
    pub shader_job: Option<std::thread::JoinHandle<crate::scanner::ShaderResult>>,

    // PATH Sanitizer
    pub path_modal_open: bool,
    pub path_entries: Vec<PathEntry>,
    pub path_msg: Option<String>,

    // Portable Apps Scanner
    pub portable_modal_open: bool,
    pub portable_apps: Vec<PortableApp>,
    pub portable_review: Option<PortableApp>,
    pub portable_msg: Option<String>,

    // Duplicate Runtime Detector
    pub runtime_modal_open: bool,
    pub runtime_groups: Vec<RuntimeFamilyGroup>,
    pub runtime_msg: Option<String>,

    // Winget Manager
    pub winget_modal_open: bool,
    pub winget_packages: Vec<WingetAppItem>,
    pub winget_msg: Option<String>,
    pub winget_task_rx: Option<std::sync::mpsc::Receiver<WingetTaskMsg>>,
    pub winget_is_busy: bool,
    pub winget_busy_msg: String,

    // System Deep Clean
    pub system_clean_modal_open: bool,
    pub system_clean_review: bool,
    pub system_clean_items: Vec<crate::cleaner::SystemCleanItem>,
    pub system_clean_msg: Option<String>,
    pub system_clean_is_busy: bool,
    pub system_clean_busy_msg: String,
    pub system_clean_rx: Option<std::sync::mpsc::Receiver<crate::cleaner::SystemCleanTaskMsg>>,

    // Dev Environments Clean
    pub dev_clean_modal_open: bool,
    pub dev_clean_review: bool,
    pub dev_clean_items: Vec<crate::cleaner::DevCleanItem>,
    pub dev_clean_msg: Option<String>,
    pub dev_clean_is_busy: bool,
    pub dev_clean_busy_msg: String,
    pub dev_clean_rx: Option<std::sync::mpsc::Receiver<crate::cleaner::DevCleanTaskMsg>>,

    // Windows Services & Zombie Hunter
    pub services_modal_open: bool,
    pub services_items: Vec<crate::cleaner::ServiceItem>,
    pub services_search: String,
    pub services_filter: crate::cleaner::ServiceFilter,
    pub services_msg: Option<String>,

    // Async Startup & Portable Scan
    pub startup_rx: Option<std::sync::mpsc::Receiver<Vec<StartupItem>>>,
    pub portable_rx: Option<std::sync::mpsc::Receiver<Vec<PortableApp>>>,
    pub is_refreshing: bool,

    // Blacklist of uninstalled apps during this session
    pub recently_uninstalled: HashSet<String>,

    // GitHub Auto-updater
    pub update_status: autoupdater::UpdateStatus,
    pub update_rx: std::sync::mpsc::Receiver<autoupdater::UpdateStatus>,
    pub update_tx: std::sync::mpsc::Sender<autoupdater::UpdateStatus>,
    pub update_modal_open: bool,

    // Responsive UI state & render caches
    pub sidebar_open: bool,
    pub apps_generation: u64,
    pub applied_dark_mode: Option<bool>,
    pub applied_text_scale: Option<f32>,
    pub filter_cache_key: Option<AppFilterKey>,
    pub cached_filtered_indices: Vec<usize>,
}

impl Default for PurgeCraftApp {
    fn default() -> Self {
        let settings = load_settings();
        let temp_settings = settings.clone();
        let dark_mode = resolve_dark_mode(&settings.theme_mode);
        let init_lang = if settings.language.to_ascii_lowercase().contains("english") {
            crate::i18n::Language::English
        } else {
            crate::i18n::Language::Russian
        };

        let (win32_tx, win32_rx) = std::sync::mpsc::channel();
        let (portable_tx, portable_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let apps = scan_desktop_apps();
            let traced_apps = load_traced_apps();
            let apps_snap = apps.clone();
            let _ = win32_tx.send((apps, traced_apps));
            let portables = scan_portable_apps(&[], &apps_snap);
            let _ = portable_tx.send(portables);
        });

        let (uwp_tx, uwp_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let uwp = scan_uwp_apps();
            let _ = uwp_tx.send(uwp);
        });

        let (startup_tx, startup_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let startup = scan_startup_items();
            let _ = startup_tx.send(startup);
        });

        // Background icon extraction worker (keeps UI scroll 100% stutter-free)
        let (icon_req_tx, icon_req_rx) = std::sync::mpsc::channel::<(String, String)>();
        let (icon_res_tx, icon_res_rx) = std::sync::mpsc::channel::<(String, Option<egui::ColorImage>)>();
        std::thread::spawn(move || {
            while let Ok((id, raw_icon)) = icon_req_rx.recv() {
                let img = crate::icons::extract_app_icon(&raw_icon);
                if icon_res_tx.send((id, img)).is_err() {
                    break;
                }
            }
        });

        let (update_tx, update_rx) = std::sync::mpsc::channel();
        if settings.check_updates {
            autoupdater::check_for_updates_async(
                settings.github_repo.clone(),
                env!("CARGO_PKG_VERSION").to_string(),
                settings.check_beta,
                init_lang,
                update_tx.clone(),
            );
        }

        Self {
            active_tab: ActiveTab::Uninstaller,
            uninstaller_view: UninstallerViewMode::List,
            category: AppCategory::All,
            drive_filter: None,
            startup_filter: StartupFilter::All,
            apps: Vec::new(),
            startup_items: Vec::new(),
            selected_app_idx: None,
            search_query: String::new(),
            status_msg: crate::i18n::t(init_lang, "Сканирование установленных программ...", "Scanning installed applications...").to_string(),
            dark_mode,
            sort_column: SortColumn::Name,
            sort_order: SortOrder::Ascending,
            icon_textures: HashMap::new(),
            icon_requested: HashSet::new(),
            icon_req_tx,
            icon_res_rx,
            win32_rx: Some(win32_rx),
            pending_clean_path: None,
            treemap_cache_key: None,
            cached_treemap_apps: Vec::new(),
            size_rx: None,
            measured_ids: HashSet::new(),
            uwp_rx: Some(uwp_rx),
            batch_selected: HashSet::new(),
            batch_queue_open: false,
            batch_queue_apps: Vec::new(),
            batch_queue_idx: 0,
            batch_queue_statuses: Vec::new(),
            batch_queue_child: None,
            batch_force_open: false,
            batch_force_apps: Vec::new(),
            wizard_open: false,
            wizard_phase: WizardPhase::Scanning,
            wizard_app_title: String::new(),
            wizard_target_app: None,
            wizard_extra_apps: Vec::new(),
            wizard_scan_current_path: String::new(),
            wizard_scan_progress: 0.0,
            wizard_scan_rx: None,
            wizard_traces: Vec::new(),
            wizard_delete_progress: 0.0,
            wizard_delete_rx: None,
            wizard_last_log_path: None,
            wizard_last_log_content: String::new(),
            wizard_last_backup_dir: None,
            wizard_xml_status: None,
            wizard_report: None,
            wizard_ask_open: false,
            wizard_ask_app: None,
            uninstall_confirm_open: false,
            uninstall_target_app: None,
            uninstall_waiting_open: false,
            uninstall_waiting_app: None,
            uninstall_child: None,
            force_confirm_open: false,
            force_confirm_app: None,
            running_processes_modal_open: false,
            running_processes: Vec::new(),
            running_processes_target_app: None,
            delayed_removal_modal_open: false,
            delayed_removal_files: Vec::new(),
            history: Default::default(),
            history_error: None,
            recent_popup_open: false,
            related_apps_open: false,
            related_apps_primary: None,
            related_apps_matches: Vec::new(),
            xml_viewer_open: false,
            xml_viewer_title: String::new(),
            xml_viewer_content: String::new(),
            xml_viewer_copied: false,
            traced_manager_open: false,
            tracker_post_open: false,
            tracker_post_candidates: Vec::new(),
            tracker_post_selected_idx: 0,
            tracker_post_custom_name: String::new(),
            tracker_post_use_custom: false,
            self_uninstall_open: false,
            startup_delete_confirm_open: false,
            startup_delete_target: None,
            remove_entry_confirm_open: false,
            remove_entry_confirm_app: None,
            focus_search_requested: false,
            add_startup_modal_open: false,
            new_startup_name: String::new(),
            new_startup_path: String::new(),
            new_startup_args: String::new(),
            new_startup_hklm: false,
            new_startup_error: None,
            tracker_modal_open: false,
            tracker_step: TrackerStep::SelectInstaller,
            tracker_installer_path: String::new(),
            tracker_app_name: String::new(),
            tracker_snapshot_before: None,
            tracker_traces: Vec::new(),
            traced_apps: Vec::new(),
            tracker_live_log: std::collections::VecDeque::new(),
            tracker_rx: None,
            tracker_stop_tx: None,
            tracker_child: None,
            tracker_process_finished: false,
            settings_open: false,
            settings_tab: SettingsTab::General,
            settings,
            temp_settings,
            detached_modals: HashSet::new(),
            shader_modal_open: false,
            shader_review: false,
            shader_locations: Vec::new(),
            shader_clean_msg: None,
            shader_job: None,
            path_modal_open: false,
            path_entries: Vec::new(),
            path_msg: None,
            portable_modal_open: false,
            portable_apps: Vec::new(),
            portable_review: None,
            portable_msg: None,
            runtime_modal_open: false,
            runtime_groups: Vec::new(),
            runtime_msg: None,
            winget_modal_open: false,
            winget_packages: Vec::new(),
            winget_msg: None,
            winget_task_rx: None,
            winget_is_busy: false,
            winget_busy_msg: String::new(),
            system_clean_modal_open: false,
            system_clean_review: false,
            system_clean_items: Vec::new(),
            system_clean_msg: None,
            system_clean_is_busy: false,
            system_clean_busy_msg: String::new(),
            system_clean_rx: None,
            dev_clean_modal_open: false,
            dev_clean_review: false,
            dev_clean_items: Vec::new(),
            dev_clean_msg: None,
            dev_clean_is_busy: false,
            dev_clean_busy_msg: String::new(),
            dev_clean_rx: None,
            services_modal_open: false,
            services_items: Vec::new(),
            services_search: String::new(),
            services_filter: crate::cleaner::ServiceFilter::All,
            services_msg: None,
            startup_rx: Some(startup_rx),
            portable_rx: Some(portable_rx),
            is_refreshing: true,
            recently_uninstalled: HashSet::new(),
            update_status: autoupdater::UpdateStatus::Idle,
            update_rx,
            update_tx,
            update_modal_open: false,
            sidebar_open: true,
            apps_generation: 0,
            applied_dark_mode: None,
            applied_text_scale: None,
            filter_cache_key: None,
            cached_filtered_indices: Vec::new(),
        }
    }
}

fn alternate_layout(word: &str) -> String {
    const EN: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";
    const RU: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю";
    let (from, to) = if word.chars().any(|c| RU.contains(c)) {
        (RU, EN)
    } else {
        (EN, RU)
    };
    word.chars().map(|ch| {
        from.chars().zip(to.chars()).find_map(|(a,b)| (ch == a).then_some(b)).unwrap_or(ch)
    }).collect()
}

fn matches_program(app: &InstalledApp, terms: &[&str]) -> bool {
    let source = if app.source_badge.is_empty() { "win32" } else { &app.source_badge };
    let fields = [app.name.as_str(), &app.publisher, source, &app.version,
        &app.install_location, &app.display_icon, &app.id, &app.package_full_name];
    terms.iter().all(|term| {
        fields.iter().any(|field| crate::types::contains_ignore_case_fast(field, term))
            || (term.chars().all(char::is_alphanumeric)
                && [app.name.as_str(), &app.publisher].iter().any(|field| {
                    field.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase)
                        .collect::<String>().contains(term)
                }))
    })
}

pub fn filter_and_sort_app_indices(
    apps: &[InstalledApp],
    key: &AppFilterKey,
    history: &crate::recent::History,
) -> Vec<usize> {
    let terms: Vec<_> = key.query.split_whitespace().collect();
    let hide_updates = key.tree_updates_mode == "hidden";
    let candidates = apps
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            let cat_match = match key.category {
                AppCategory::All => true,
                AppCategory::New => a.is_new,
                AppCategory::UserApps => !a.is_system_component && !a.is_uwp && a.source_badge != "[Portable]",
                AppCategory::System => a.is_system_component,
                AppCategory::StoreApps => a.is_uwp,
                AppCategory::Portable => a.source_badge == "[Portable]",
                AppCategory::Arch64 => a.is_64bit,
                AppCategory::Arch32 => !a.is_64bit,
            };
            if !cat_match {
                return false;
            }
            if let Some(target_drive) = key.drive_filter {
                if scanner::get_app_drive_letter(a) != target_drive {
                    return false;
                }
            }
            if hide_updates && key.category != AppCategory::New
                && (a.name.starts_with("KB")
                    || crate::types::contains_ignore_case_fast(&a.name, "hotfix")
                    || crate::types::contains_ignore_case_fast(&a.name, "update for")
                    || crate::types::contains_ignore_case_fast(&a.name, "обновление для"))
            {
                return false;
            }
            true
        });
    let mut indices: Vec<usize> = candidates.clone()
        .filter(|(_, app)| matches_program(app, &terms))
        .map(|(i, _)| i)
        .collect();
    if indices.is_empty() && !terms.is_empty() {
        let alternatives: Vec<_> = terms.iter().map(|word| alternate_layout(word)).collect();
        indices.extend(candidates.filter_map(|(i,app)| {
            terms.iter().zip(&alternatives).all(|(&term, alt)| {
                matches_program(app, &[term]) || (alt != term && matches_program(app, &[alt]))
            }).then_some(i)
        }));
    }

    let sort_col = key.sort_column;
    let sort_ord = key.sort_order;
    let highlight_recent = key.highlight_recent;

    // Precompute sort keys once for string columns so sorting is O(N) lowercase allocs instead of O(N log N).
    let sort_by_str_key = |indices: &mut Vec<usize>, extract: fn(&InstalledApp) -> &str| {
        let keys: Vec<(bool, String)> = indices
            .iter()
            .map(|&i| (!apps[i].is_new, extract(&apps[i]).to_lowercase()))
            .collect();
        let mut order: Vec<usize> = (0..indices.len()).collect();
        order.sort_by(|&ia, &ib| {
            if highlight_recent && keys[ia].0 != keys[ib].0 {
                return keys[ia].0.cmp(&keys[ib].0);
            }
            let cmp = keys[ia].1.cmp(&keys[ib].1);
            if sort_ord == SortOrder::Descending { cmp.reverse() } else { cmp }
        });
        *indices = order.into_iter().map(|o| indices[o]).collect();
    };

    match sort_col {
        SortColumn::Date if key.category == AppCategory::New => {
            indices.sort_by_cached_key(|&idx| history.detected(&apps[idx]));
            if sort_ord == SortOrder::Descending {
                indices.reverse();
            }
        }
        SortColumn::Name => sort_by_str_key(&mut indices, |a| &a.name),
        SortColumn::Publisher => sort_by_str_key(&mut indices, |a| &a.publisher),
        _ => {
            indices.sort_by(|&a_idx, &b_idx| {
                let a = &apps[a_idx];
                let b = &apps[b_idx];
                if highlight_recent && a.is_new != b.is_new {
                    return if a.is_new { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
                }
                let cmp = match sort_col {
                    SortColumn::Size => a.size_bytes.cmp(&b.size_bytes),
                    SortColumn::Date => a.install_date.cmp(&b.install_date),
                    SortColumn::AppType => {
                        let a_type = if a.is_uwp { 2 } else if a.is_64bit { 1 } else { 0 };
                        let b_type = if b.is_uwp { 2 } else if b.is_64bit { 1 } else { 0 };
                        a_type.cmp(&b_type)
                    }
                    SortColumn::Name | SortColumn::Publisher => unreachable!(),
                };
                if sort_ord == SortOrder::Descending { cmp.reverse() } else { cmp }
            });
        }
    }

    indices
}

// Keep early Store and portable results queued until the base list has arrived.
fn poll_scan<T>(slot: &mut Option<std::sync::mpsc::Receiver<T>>, ready: bool) -> Option<T> {
    if !ready { return None; }
    match slot.as_ref()?.try_recv() {
        Ok(value) => { *slot = None; Some(value) }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => { *slot = None; None }
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
    }
}

impl PurgeCraftApp {
    pub fn bump_apps_generation(&mut self) {
        self.apps_generation = self.apps_generation.wrapping_add(1);
    }

    pub fn remove_app_from_list(&mut self, id: &str, name: &str) {
        let id_low = id.to_lowercase();
        let name_low = name.to_lowercase();
        self.recently_uninstalled.insert(id_low.clone());
        self.recently_uninstalled.insert(name_low.clone());
        self.apps.retain(|a| a.id.to_lowercase() != id_low && a.name.to_lowercase() != name_low);
        self.bump_apps_generation();
    }

    pub fn ensure_filtered_indices(&mut self) -> Vec<usize> {
        let key = AppFilterKey {
            query: self.search_query.to_lowercase(),
            category: self.category,
            drive_filter: self.drive_filter,
            sort_column: self.sort_column,
            sort_order: self.sort_order,
            highlight_recent: self.settings.highlight_recent,
            tree_updates_mode: self.settings.tree_updates_mode.clone(),
            apps_generation: self.apps_generation,
        };
        if self.filter_cache_key.as_ref() == Some(&key) {
            return self.cached_filtered_indices.clone();
        }
        let indices = filter_and_sort_app_indices(&self.apps, &key, &self.history);
        self.filter_cache_key = Some(key);
        self.cached_filtered_indices = indices.clone();
        indices
    }

    pub fn start_system_clean_scan(&mut self) {
        let lang = self.lang();
        self.system_clean_is_busy = true;
        self.system_clean_busy_msg = crate::i18n::t(lang, "Сканирование системы...", "Scanning system...").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.system_clean_rx = Some(rx);
        crate::cleaner::spawn_system_clean_scan(tx);
    }

    pub fn start_system_clean_delete(&mut self) {
        let lang = self.lang();
        self.system_clean_is_busy = true;
        self.system_clean_busy_msg = crate::i18n::t(lang, "Очистка системного мусора...", "Cleaning system junk...").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.system_clean_rx = Some(rx);
        crate::cleaner::spawn_system_clean_delete(self.system_clean_items.clone(), tx);
    }

    pub fn start_dev_clean_scan(&mut self) {
        let lang = self.lang();
        self.dev_clean_is_busy = true;
        self.dev_clean_busy_msg = crate::i18n::t(lang, "Сканирование сред разработки...", "Scanning dev environments...").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.dev_clean_rx = Some(rx);
        crate::cleaner::spawn_dev_clean_scan(tx);
    }

    pub fn start_dev_clean_delete(&mut self) {
        let lang = self.lang();
        self.dev_clean_is_busy = true;
        self.dev_clean_busy_msg = crate::i18n::t(lang, "Очистка кэшей библиотек...", "Cleaning package caches...").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.dev_clean_rx = Some(rx);
        crate::cleaner::spawn_dev_clean_delete(self.dev_clean_items.clone(), tx);
    }

    pub fn start_winget_scan(&mut self) {
        if self.winget_is_busy {
            return;
        }
        let lang = self.lang();
        self.winget_is_busy = true;
        self.winget_busy_msg = crate::i18n::t(lang, "Получение списка пакетов Winget...", "Fetching Winget packages...").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.winget_task_rx = Some(rx);
        let ok_msg = crate::i18n::t(lang, "Список пакетов Winget успешно обновлен.", "Winget package list updated.").to_string();
        std::thread::spawn(move || {
            let pkgs = scan_winget_packages();
            let _ = tx.send((Ok(ok_msg), Some(pkgs)));
        });
    }

    pub fn lang(&self) -> crate::i18n::Language {
        crate::i18n::Language::from_label(&self.settings.language)
    }

    pub fn any_modal_open(&self) -> bool {
        self.settings_open
            || self.wizard_open
            || self.uninstall_confirm_open
            || self.uninstall_waiting_open
            || self.force_confirm_open
            || self.running_processes_modal_open
            || self.delayed_removal_modal_open
            || self.batch_queue_open
            || self.batch_force_open
            || self.remove_entry_confirm_open
            || self.add_startup_modal_open
            || self.path_modal_open
            || self.portable_modal_open
            || self.runtime_modal_open
            || self.winget_modal_open
            || self.system_clean_modal_open
            || self.dev_clean_modal_open
            || self.services_modal_open
            || self.update_modal_open
            || self.shader_modal_open
            || self.tracker_modal_open
            || self.xml_viewer_open
            || self.traced_manager_open
            || self.tracker_post_open
            || self.related_apps_open
            || self.wizard_ask_open
            || self.recent_popup_open
            || self.self_uninstall_open
            || self.startup_delete_confirm_open
    }

    pub fn close_all_modals(&mut self) {
        self.settings_open = false;
        if self.wizard_phase != WizardPhase::Deleting {
            self.wizard_open = false;
        }
        self.uninstall_confirm_open = false;
        self.force_confirm_open = false;
        self.running_processes_modal_open = false;
        self.delayed_removal_modal_open = false;
        self.remove_entry_confirm_open = false;
        self.add_startup_modal_open = false;
        self.path_modal_open = false;
        self.portable_modal_open = false;
        self.runtime_modal_open = false;
        self.winget_modal_open = false;
        self.system_clean_modal_open = false;
        self.dev_clean_modal_open = false;
        self.services_modal_open = false;
        self.update_modal_open = false;
        self.shader_modal_open = false;
        self.tracker_modal_open = false;
        self.xml_viewer_open = false;
        self.traced_manager_open = false;
        self.tracker_post_open = false;
        self.related_apps_open = false;
        self.wizard_ask_open = false;
        self.recent_popup_open = false;
        self.self_uninstall_open = false;
        self.startup_delete_confirm_open = false;
    }

    pub fn show_new_apps(&mut self) {
        self.active_tab = ActiveTab::Uninstaller;
        self.uninstaller_view = UninstallerViewMode::List;
        self.category = AppCategory::New;
        self.drive_filter = None;
        self.search_query.clear();
        self.selected_app_idx = None;
        self.recent_popup_open = false;
    }

    fn close_empty_recent_view(&mut self) {
        if self.apps.iter().any(|a| a.is_new) {
            return;
        }
        self.recent_popup_open = false;
        if self.category == AppCategory::New {
            self.category = AppCategory::All;
            self.selected_app_idx = None;
            self.drive_filter = None;
            self.search_query.clear();
        }
    }

    pub fn mark_seen(&mut self, only: Option<&str>) {
        if self.is_refreshing { return; }
        match self.history.dismiss(&mut self.apps, only) {
            Ok(()) => {
                self.history_error = None;
                self.bump_apps_generation();
                self.close_empty_recent_view();
            }
            Err(err) => self.history_error = Some(err.to_string()),
        }
    }

    fn finish_app_scan(&mut self) {
        self.is_refreshing = false;
        let (tx, rx) = std::sync::mpsc::channel();
        self.size_rx = Some(rx);
        spawn_size_calculator(&self.apps, tx);
        let selected = self.selected_app_idx.and_then(|idx| self.apps.get(idx)).map(crate::recent::key);
        self.apps.sort_by_cached_key(|a| a.name.to_lowercase());
        self.selected_app_idx = selected.and_then(|id| self.apps.iter().position(|a| crate::recent::key(a) == id));
        match crate::recent::History::sync(&mut self.apps) {
            Ok((history, added)) => {
                self.history = history;
                self.history_error = None;
                self.recent_popup_open = self.settings.popup_recent && added > 0;
                self.close_empty_recent_view();
            }
            Err(err) => self.history_error = Some(err.to_string()),
        }
        self.bump_apps_generation();
    }

    pub fn refresh_data(&mut self) {
        let lang = self.lang();
        let mut apps = scan_desktop_apps();
        apps.retain(|a| !self.recently_uninstalled.contains(&a.id.to_lowercase()) && !self.recently_uninstalled.contains(&a.name.to_lowercase()));
        // Discard any late results belonging to a previous refresh.
        self.win32_rx = None;
        self.recent_popup_open = false;
        let selected = self.selected_app_idx.and_then(|idx| self.apps.get(idx)).map(crate::recent::key);
        self.selected_app_idx = selected.and_then(|id| apps.iter().position(|a| crate::recent::key(a) == id));
        self.apps = apps;
        self.bump_apps_generation();
        self.traced_apps = load_traced_apps();
        self.size_rx = None;
        self.measured_ids.clear();
        let total_size: u64 = self.apps.iter().map(|a| a.size_bytes).sum();
        self.status_msg = format!(
            "{} {}, {}, {}",
            self.apps.len(),
            crate::i18n::t(lang, "программ", "programs"),
            crate::types::format_size_lang(total_size, lang),
            crate::i18n::t(lang, "обновление данных...", "refreshing...")
        );
        self.is_refreshing = true;

        let (u_tx, u_rx) = std::sync::mpsc::channel();
        self.uwp_rx = Some(u_rx);
        std::thread::spawn(move || {
            let uwp = scan_uwp_apps();
            let _ = u_tx.send(uwp);
        });

        let (st_tx, st_rx) = std::sync::mpsc::channel();
        self.startup_rx = Some(st_rx);
        std::thread::spawn(move || {
            let startup = scan_startup_items();
            let _ = st_tx.send(startup);
        });

        let (port_tx, port_rx) = std::sync::mpsc::channel();
        self.portable_rx = Some(port_rx);
        let apps_snap = self.apps.clone();
        std::thread::spawn(move || {
            let portables = scan_portable_apps(&[], &apps_snap);
            let _ = port_tx.send(portables);
        });

        self.batch_selected.clear();
        self.icon_textures.clear();
        self.icon_requested.clear();
        if !self.apps.is_empty() && self.selected_app_idx.is_none() {
            self.selected_app_idx = Some(0);
        }
    }

    pub fn request_app_icon(&mut self, id: &str, display_icon: &str) {
        if display_icon.is_empty()
            || self.icon_textures.contains_key(id)
            || !self.icon_requested.insert(id.to_string())
        {
            return;
        }
        let _ = self.icon_req_tx.send((id.to_string(), display_icon.to_string()));
    }

    pub fn remove_registry_entry(&mut self, app: &InstalledApp) {
        if app.is_uwp {
            let mut cmd = Command::new("powershell");
            #[cfg(windows)]
            cmd.creation_flags(scanner::CREATE_NO_WINDOW);
            let _ = cmd.args(["-NoProfile", "-NonInteractive", "-Command", &app.uninstall_string]).output();
        } else if !app.registry_path.is_empty() {
            if self.settings.backup_registry {
                let extra = vec![app.registry_path.clone()];
                let _ = scanner::backup_registry_traces(&app.name, &[], &extra);
            }
            let _ = scanner::delete_registry_key_by_path(&app.registry_path);
        }
        self.remove_app_from_list(&app.id, &app.name);
        let lang = self.lang();
        self.status_msg = format!(
            "{} «{}» {}",
            crate::i18n::t(lang, "Запись", "Entry"),
            app.name,
            crate::i18n::t(lang, "удалена из списка Windows.", "removed from Windows list.")
        );
        self.refresh_data();
    }

    pub fn open_xml_viewer(&mut self, title: String, content: String) {
        self.xml_viewer_title = title;
        self.xml_viewer_content = content;
        self.xml_viewer_copied = false;
        self.xml_viewer_open = true;
    }

    pub fn find_related_apps(&self, target: &InstalledApp) -> Vec<InstalledApp> {
        find_related_apps_in(&self.apps, target)
    }

    pub fn confirm_uninstall_direct(&mut self, app: InstalledApp) {
        self.uninstall_target_app = Some(app);
        self.uninstall_confirm_open = true;
    }

    pub fn request_uninstall(&mut self, app: InstalledApp) {
        let related = self.find_related_apps(&app);
        if !related.is_empty() {
            self.related_apps_primary = Some(app);
            self.related_apps_matches = related;
            self.related_apps_open = true;
        } else {
            self.confirm_uninstall_direct(app);
        }
    }

    pub fn finish_uninstaller_and_maybe_wizard(&mut self, app: InstalledApp) {
        match self.settings.wizard_auto_start.as_str() {
            "never" => {
                self.remove_app_from_list(&app.id, &app.name);
                self.refresh_data();
            }
            "ask" => {
                self.remove_app_from_list(&app.id, &app.name);
                self.wizard_ask_app = Some(app);
                self.wizard_ask_open = true;
            }
            _ => {
                self.start_wizard_scan(app);
            }
        }
    }

    pub fn render_uninstaller(&mut self, ui: &mut egui::Ui) {
        tabs::render_uninstaller_tab(self, ui);
    }

    pub fn render_startup(&mut self, ui: &mut egui::Ui) {
        tabs::render_startup_tab(self, ui);
    }

    pub fn execute_uninstall(&mut self, app: InstalledApp) {
        if !app.uninstall_string.is_empty() {
            let child = if app.is_uwp {
                let mut cmd = Command::new("powershell");
                #[cfg(windows)]
                cmd.creation_flags(scanner::CREATE_NO_WINDOW);
                cmd.args(["-NoProfile", "-NonInteractive", "-Command", &app.uninstall_string]).spawn().ok()
            } else {
                let mut cmd = Command::new("cmd");
                #[cfg(windows)]
                cmd.creation_flags(scanner::CREATE_NO_WINDOW);
                cmd.args(["/c", &app.uninstall_string]).spawn().ok()
            };

            if let Some(ch) = child {
                self.uninstall_child = Some(ch);
                self.uninstall_waiting_app = Some(app);
                self.uninstall_waiting_open = true;
                return;
            }
        }

        self.finish_uninstaller_and_maybe_wizard(app);
    }

    pub fn push_tracker_log(&mut self, msg: scanner::TrackerLiveMsg) {
        Self::push_bounded_tracker_log(&mut self.tracker_live_log, msg);
    }

    fn push_bounded_tracker_log(
        log: &mut std::collections::VecDeque<scanner::TrackerLiveMsg>,
        msg: scanner::TrackerLiveMsg,
    ) {
        const MAX_TRACKER_LOG_LINES: usize = 10_000;
        if log.len() >= MAX_TRACKER_LOG_LINES {
            log.pop_front();
        }
        log.push_back(msg);
    }

    pub fn start_wizard_scan(&mut self, app: InstalledApp) {
        self.remove_app_from_list(&app.id, &app.name);
        if let Some(idx) = self.selected_app_idx {
            if idx >= self.apps.len() {
                self.selected_app_idx = if !self.apps.is_empty() { Some(0) } else { None };
            }
        }
        let lang = self.lang();
        self.wizard_app_title = app.name.clone();
        self.wizard_target_app = Some(app.clone());
        self.wizard_extra_apps.clear();
        self.wizard_phase = WizardPhase::Scanning;
        self.wizard_scan_progress = 0.0;
        self.wizard_scan_current_path = crate::i18n::t(lang, "Инициализация поиска остатков...", "Initializing leftover scan...").to_string();
        self.wizard_traces.clear();
        self.wizard_report = None;
        self.wizard_last_backup_dir = None;
        self.wizard_xml_status = None;
        self.wizard_scan_rx = Some(spawn_scan_leftovers_stream(
            app,
            self.traced_apps.clone(),
            self.apps.clone(),
        ));
        self.wizard_open = true;
    }

    pub fn start_uninstall(&mut self, app: InstalledApp) {
        self.request_uninstall(app);
    }

    pub fn start_batch_uninstall(&mut self) {
        let targets: Vec<InstalledApp> = self.apps.iter()
            .filter(|a| self.batch_selected.contains(&a.id))
            .cloned()
            .collect();

        if targets.is_empty() {
            return;
        }

        let n = targets.len();
        self.batch_queue_apps = targets;
        self.batch_queue_idx = 0;
        self.batch_queue_statuses = vec!["Ожидает".to_string(); n];
        if !self.batch_queue_statuses.is_empty() {
            self.batch_queue_statuses[0] = "Выполняется...".to_string();
        }
        self.batch_queue_open = true;

        // Launch first app in queue
        self.launch_current_batch_app();
    }

    pub fn launch_current_batch_app(&mut self) {
        self.batch_queue_child = None;
        while self.batch_queue_idx < self.batch_queue_apps.len() {
            let app = &self.batch_queue_apps[self.batch_queue_idx];
            if app.uninstall_string.is_empty() {
                self.batch_queue_statuses[self.batch_queue_idx] = "Пропущено".to_string();
                self.batch_queue_idx += 1;
                continue;
            }
            let child = if app.is_uwp {
                let mut cmd = Command::new("powershell");
                #[cfg(windows)]
                cmd.creation_flags(scanner::CREATE_NO_WINDOW);
                cmd.args(["-NoProfile", "-NonInteractive", "-Command", &app.uninstall_string]).spawn().ok()
            } else {
                let mut cmd = Command::new("cmd");
                #[cfg(windows)]
                cmd.creation_flags(scanner::CREATE_NO_WINDOW);
                cmd.args(["/c", &app.uninstall_string]).spawn().ok()
            };
            self.batch_queue_child = child;
            self.batch_queue_statuses[self.batch_queue_idx] = "Выполняется...".to_string();
            break;
        }
    }

    pub fn start_batch_force_removal(&mut self) {
        let targets: Vec<InstalledApp> = self.apps.iter()
            .filter(|a| self.batch_selected.contains(&a.id))
            .cloned()
            .collect();

        if targets.is_empty() {
            return;
        }

        self.batch_force_apps = targets;
        self.batch_force_open = true;
    }

    pub fn render_modals(&mut self, ctx: &egui::Context) {
        modals::render_all_modals(self, ctx);
    }

    pub fn export_html(&mut self) {
        let lang = self.lang();
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("PurgeCraft_Audit.html")
            .add_filter("HTML", &["html"])
            .save_file()
        else {
            return;
        };

        use crate::types::html_escape;
        let title = crate::i18n::t(lang, "Аудит установленного ПО и автозагрузки", "Installed Software & Startup Audit");
        let apps_hdr = crate::i18n::t(lang, "Установленные программы", "Installed Programs");
        let startup_hdr = crate::i18n::t(lang, "Автозагрузка", "Startup Programs");
        let col_name = crate::i18n::col_name(lang);
        let col_type = crate::i18n::t(lang, "Тип", "Type");
        let col_size = crate::i18n::col_size(lang);
        let col_date = crate::i18n::col_date(lang);
        let col_pub = crate::i18n::col_publisher(lang);
        let col_cmd = crate::i18n::t(lang, "Команда", "Command");
        let col_loc = crate::i18n::t(lang, "Расположение", "Location");
        let col_state = crate::i18n::t(lang, "Статус", "Status");

        let mut html = format!(
            "<!DOCTYPE html><html><head><meta charset='utf-8'><title>{}</title>\
             <style>body{{font-family:Segoe UI,sans-serif;padding:24px;background:#f9fafb;color:#111827;}}\
             h1,h2{{margin-top:24px;}}table{{width:100%;border-collapse:collapse;background:#fff;margin-bottom:24px;}}\
             th,td{{padding:8px 12px;border:1px solid #e5e7eb;text-align:left;font-size:13px;}}th{{background:#f3f4f6;}}</style></head><body>\
             <h1>{}</h1><h2>{} ({})</h2><table><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>",
            html_escape(title),
            html_escape(title),
            html_escape(apps_hdr),
            self.apps.len(),
            html_escape(col_name),
            html_escape(col_type),
            html_escape(col_size),
            html_escape(col_date),
            html_escape(col_pub),
        );

        for a in &self.apps {
            let type_str = if a.is_uwp {
                "Windows Store"
            } else if a.is_64bit {
                crate::i18n::t(lang, "64-бит", "64-bit")
            } else {
                crate::i18n::t(lang, "32-бит", "32-bit")
            };
            html.push_str(&format!(
                "<tr><td><b>{}</b></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(&a.name),
                html_escape(type_str),
                html_escape(&crate::types::format_size_lang(a.size_bytes, lang)),
                html_escape(&a.install_date),
                html_escape(&a.publisher),
            ));
        }
        html.push_str(&format!(
            "</table><h2>{} ({})</h2><table><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>",
            html_escape(startup_hdr),
            self.startup_items.len(),
            html_escape(col_name),
            html_escape(col_state),
            html_escape(col_loc),
            html_escape(col_cmd),
        ));
        for s in &self.startup_items {
            let state = if s.is_enabled {
                crate::i18n::t(lang, "Включено", "Enabled")
            } else {
                crate::i18n::t(lang, "Отключено", "Disabled")
            };
            html.push_str(&format!(
                "<tr><td><b>{}</b></td><td>{}</td><td>{}</td><td><code>{}</code></td></tr>",
                html_escape(&s.name),
                html_escape(state),
                html_escape(&s.source),
                html_escape(&s.command),
            ));
        }
        html.push_str("</table></body></html>");

        match std::fs::write(&path, html) {
            Ok(()) => {
                self.status_msg = format!(
                    "{}: {}",
                    crate::i18n::t(lang, "Отчет сохранен", "Report exported"),
                    path.display()
                );
                let _ = open::that(&path);
            }
            Err(e) => {
                self.status_msg = format!(
                    "{}: {}",
                    crate::i18n::t(lang, "Ошибка экспорта HTML", "HTML export error"),
                    e
                );
            }
        }
    }
}

impl eframe::App for PurgeCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_shader_job(ctx);
        // Apply text zoom factor only when changed
        if self.applied_text_scale != Some(self.settings.text_scale) {
            ctx.set_zoom_factor(self.settings.text_scale);
            self.applied_text_scale = Some(self.settings.text_scale);
        }

        // Drain initial asynchronous Win32 scan so the window appears instantaneously
        if let Some((mut apps, traced)) = poll_scan(&mut self.win32_rx, true) {
            apps.retain(|a| {
                !self.recently_uninstalled.contains(&a.id.to_lowercase())
                    && !self.recently_uninstalled.contains(&a.name.to_lowercase())
            });
            let total_size: u64 = apps.iter().map(|a| a.size_bytes).sum();
            let count = apps.len();
            self.apps = apps;
            self.traced_apps = traced;
            if let Some(clean_path) = self.pending_clean_path.take() {
                let clean_low = clean_path.to_lowercase();
                let stem_low = std::path::Path::new(&clean_path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_else(|| clean_low.clone());
                if let Some(pos) = self.apps.iter().position(|a| {
                    (!a.install_location.is_empty() && clean_low.contains(&a.install_location.to_lowercase()))
                        || a.name.to_lowercase().contains(&stem_low)
                }) {
                    self.selected_app_idx = Some(pos);
                }
            } else if count > 0 && self.selected_app_idx.is_none() {
                self.selected_app_idx = Some(0);
            }
            self.bump_apps_generation();
            let lang = self.lang();
            self.status_msg = format!(
                "{} {}, {}",
                count,
                crate::i18n::t(lang, "программ", "programs"),
                crate::types::format_size_lang(total_size, lang)
            );
            ctx.request_repaint();
        }

        // Drain background icon extractions and upload textures on UI thread without blocking scroll
        let mut icons_arrived = false;
        while let Ok((id, img_opt)) = self.icon_res_rx.try_recv() {
            let tex_opt = img_opt.map(|img| ctx.load_texture(&id, img, Default::default()));
            self.icon_textures.insert(id.clone(), tex_opt);
            self.icon_requested.remove(&id);
            icons_arrived = true;
        }
        if icons_arrived {
            ctx.request_repaint();
        }

        if let Some(rx) = self.size_rx.take() {
            let mut changed = false;
            loop {
                match rx.try_recv() {
                    Ok((id, bytes)) => {
                        if bytes > 0 {
                            if let Some(app) = self.apps.iter_mut().find(|app| app.id == id) {
                                app.size_bytes = bytes;
                                self.measured_ids.insert(id);
                                changed = true;
                            }
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        self.size_rx = Some(rx);
                        ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
            if changed {
                // Both the table and the treemap cache sizes even when sorted by name.
                self.bump_apps_generation();
                let lang = self.lang();
                let total: u64 = self.apps.iter().map(|app| app.size_bytes).sum();
                self.status_msg = format!("{} {}, ≈ {}", self.apps.len(),
                    crate::i18n::t(lang, "программ", "programs"), crate::types::format_size_lang(total,lang));
                ctx.request_repaint();
            }
        }

        // Drain asynchronous background UWP app scanning
        if let Some(uwp_apps) = poll_scan(&mut self.uwp_rx, self.win32_rx.is_none()) {
            for uwp in uwp_apps {
                let id_low = uwp.id.to_lowercase();
                let name_low = uwp.name.to_lowercase();
                if self.recently_uninstalled.contains(&id_low) || self.recently_uninstalled.contains(&name_low) {
                    continue;
                }
                if !self.apps.iter().any(|a| a.id == uwp.id) {
                    self.apps.push(uwp);
                }
            }
            self.bump_apps_generation();
            let total_size: u64 = self.apps.iter().map(|a| a.size_bytes).sum();
            let lang = self.lang();
            self.status_msg = format!("{} {}, ≈ {}", self.apps.len(), crate::i18n::t(lang, "программ", "programs"),
                crate::types::format_size_lang(total_size, lang));
            ctx.request_repaint();
        }

        // Drain asynchronous background startup scan
        if let Some(rx) = &self.startup_rx {
            if let Ok(items) = rx.try_recv() {
                self.startup_items = items;
                self.startup_rx = None;
                ctx.request_repaint();
            }
        }

        // Drain asynchronous background portable apps scan
        if let Some(portables) = poll_scan(&mut self.portable_rx, self.win32_rx.is_none()) {
            for p in portables {
                let port_app = InstalledApp {
                    id: format!("portable_{}", p.exe_path.to_lowercase()),
                    name: p.name,
                    version: String::new(),
                    publisher: "Portable".to_string(),
                    install_date: p.modified_date,
                    size_bytes: p.size_bytes,
                    install_location: p.folder_path.clone(),
                    uninstall_string: String::new(),
                    registry_path: String::new(),
                    is_64bit: true,
                    is_system_component: false,
                    is_uwp: false,
                    package_full_name: String::new(),
                    display_icon: p.exe_path,
                    is_new: false,
                    source_badge: "[Portable]".to_string(),
                };
                let id_low = port_app.id.to_lowercase();
                let name_low = port_app.name.to_lowercase();
                if self.recently_uninstalled.contains(&id_low) || self.recently_uninstalled.contains(&name_low) {
                    continue;
                }
                if !self.apps.iter().any(|a| a.id == port_app.id) {
                    self.apps.push(port_app);
                }
            }
            self.bump_apps_generation();
            let lang = self.lang();
            let total_size: u64 = self.apps.iter().map(|a| a.size_bytes).sum();
            self.status_msg = format!(
                "{} {}, {}",
                self.apps.len(),
                crate::i18n::t(lang, "программ", "programs"),
                crate::types::format_size_lang(total_size, lang)
            );
            ctx.request_repaint();
        }

        if self.is_refreshing {
            if self.win32_rx.is_none() && self.uwp_rx.is_none() && self.portable_rx.is_none() {
                self.finish_app_scan();
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }

        // Drain asynchronous Winget task
        if let Some(rx) = &self.winget_task_rx {
            if let Ok((res, pkgs)) = rx.try_recv() {
                let lang = self.lang();
                self.winget_is_busy = false;
                self.winget_task_rx = None;
                if let Some(pkgs) = pkgs {
                    self.winget_packages = pkgs;
                }
                match res {
                    Ok(msg) => {
                        self.winget_msg = Some(msg);
                    }
                    Err(e) => {
                        self.winget_msg = Some(format!("{}: {}", crate::i18n::t(lang, "Ошибка", "Error"), e));
                    }
                }
                self.refresh_data();
                ctx.request_repaint();
            }
        }

        // Drain asynchronous System Clean Task
        if let Some(rx) = &self.system_clean_rx {
            if let Ok(msg) = rx.try_recv() {
                let lang = self.lang();
                self.system_clean_is_busy = false;
                self.system_clean_rx = None;
                match msg {
                    crate::cleaner::SystemCleanTaskMsg::ScanFinished(mut items) => {
                        if !self.system_clean_items.is_empty() {
                            for item in &mut items {
                                item.selected = self.system_clean_items.iter()
                                    .any(|old| old.selected && old.id == item.id);
                            }
                        }
                        self.system_clean_items = items;
                        self.system_clean_msg = Some(crate::i18n::t(lang, "Сканирование системы завершено", "System scan complete").to_string());
                    }
                    crate::cleaner::SystemCleanTaskMsg::CleanFinished { stats, refreshed_items } => {
                        self.system_clean_items = refreshed_items;
                        self.system_clean_msg = Some(stats.summary(lang));
                    }
                }
                ctx.request_repaint();
            }
        }
        if self.system_clean_is_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // Drain asynchronous Dev Clean Task
        if let Some(rx) = &self.dev_clean_rx {
            if let Ok(msg) = rx.try_recv() {
                let lang = self.lang();
                self.dev_clean_is_busy = false;
                self.dev_clean_rx = None;
                match msg {
                    crate::cleaner::DevCleanTaskMsg::ScanFinished(mut items) => {
                        if !self.dev_clean_items.is_empty() {
                            for item in &mut items {
                                item.selected = self.dev_clean_items.iter()
                                    .any(|old| old.selected && old.id == item.id);
                            }
                        }
                        self.dev_clean_items = items;
                        self.dev_clean_msg = Some(crate::i18n::t(lang, "Сканирование сред разработки завершено", "Dev environments scan complete").to_string());
                    }
                    crate::cleaner::DevCleanTaskMsg::CleanFinished { stats, refreshed_items } => {
                        self.dev_clean_items = refreshed_items;
                        self.dev_clean_msg = Some(stats.summary(lang));
                    }
                }
                ctx.request_repaint();
            }
        }
        if self.dev_clean_is_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // Drain asynchronous GitHub auto-update messages
        while let Ok(msg) = self.update_rx.try_recv() {
            match &msg {
                autoupdater::UpdateStatus::Available(_) => {
                    self.update_modal_open = true;
                }
                autoupdater::UpdateStatus::Downloading { .. } => {
                    ctx.request_repaint();
                }
                _ => {}
            }
            self.update_status = msg;
            ctx.request_repaint();
        }

        // Poll native uninstaller process completion
        if self.uninstall_waiting_open {
            if let Some(child) = &mut self.uninstall_child {
                if let Ok(Some(_status)) = child.try_wait() {
                    self.uninstall_child = None;
                    self.uninstall_waiting_open = false;
                    if let Some(app) = self.uninstall_waiting_app.take() {
                        self.finish_uninstaller_and_maybe_wizard(app);
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        // Poll batch uninstaller queue process completion and auto-advance
        if self.batch_queue_open && self.batch_queue_idx < self.batch_queue_apps.len() {
            if let Some(child) = &mut self.batch_queue_child {
                if let Ok(Some(_status)) = child.try_wait() {
                    self.batch_queue_child = None;
                    let idx = self.batch_queue_idx;
                    if idx < self.batch_queue_statuses.len() {
                        self.batch_queue_statuses[idx] = "Завершено".to_string();
                    }
                    self.batch_queue_idx += 1;
                    self.launch_current_batch_app();
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }

        // Drain Realtime Leftovers Scan Stream
        if let Some(rx) = &self.wizard_scan_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ScanProgressMsg::Path { path, progress } => {
                        self.wizard_scan_current_path = path;
                        self.wizard_scan_progress = progress;
                    }
                    ScanProgressMsg::TraceFound(trace) => {
                        if !self.wizard_traces.iter().any(|t| t.path.eq_ignore_ascii_case(&trace.path)) {
                            self.wizard_traces.push(trace);
                        }
                    }
                    ScanProgressMsg::Done(traces) => {
                        self.wizard_traces = traces;
                        self.wizard_phase = WizardPhase::Review;
                        self.wizard_scan_rx = None;
                        break;
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }

        // Drain Realtime Leftovers Delete Stream
        if let Some(rx) = &self.wizard_delete_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    DeleteProgressMsg::ItemDeleted { path, success: _, log_line: _, progress } => {
                        self.wizard_delete_progress = progress;
                        self.wizard_scan_current_path = path;
                    }
                    DeleteProgressMsg::Done { deleted_count, bytes_freed, log_path, log_content, scheduled_reboot_items, backup_dir } => {
                        let lang = self.lang();
                        self.wizard_last_log_path = Some(log_path);
                        self.wizard_last_log_content = log_content;
                        self.wizard_last_backup_dir = backup_dir;
                        self.wizard_report = Some(format!(
                            "{}: {}\n{}: {}",
                            crate::i18n::t(lang, "Успешно удалено элементов", "Items successfully deleted"),
                            deleted_count,
                            crate::i18n::t(lang, "Освобождено дискового пространства", "Disk space freed"),
                            crate::types::format_size_lang(bytes_freed, lang)
                        ));
                        self.wizard_phase = WizardPhase::Finished;
                        self.wizard_delete_rx = None;
                        self.batch_selected.clear();
                        if let Some(app) = self.wizard_target_app.clone() {
                            self.remove_app_from_list(&app.id, &app.name);
                        }
                        let extras = self.wizard_extra_apps.clone();
                        for extra in extras {
                            self.remove_app_from_list(&extra.id, &extra.name);
                        }
                        self.refresh_data();

                        if !scheduled_reboot_items.is_empty() {
                            self.delayed_removal_files = scheduled_reboot_items;
                            self.delayed_removal_modal_open = true;
                        }
                        break;
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }

        // Drain Realtime Install Tracker Log Stream
        if let Some(rx) = &self.tracker_rx {
            while let Ok(msg) = rx.try_recv() {
                Self::push_bounded_tracker_log(&mut self.tracker_live_log, msg);
            }
            if let Some(child) = &mut self.tracker_child {
                if let Ok(Some(_status)) = child.try_wait() {
                    self.tracker_child = None;
                    self.tracker_process_finished = true;
                    let lang = self.lang();
                    Self::push_bounded_tracker_log(
                        &mut self.tracker_live_log,
                        scanner::TrackerLiveMsg {
                            time: chrono::Local::now().format("%H:%M:%S").to_string(),
                            action: String::new(),
                            path: crate::i18n::t(
                                lang,
                                "Процесс инсталлятора завершен. Нажмите 'Установить и следить' для анализа.",
                                "Installer process finished. Click 'Install & Track' to analyze traces.",
                            ).to_string(),
                        },
                    );
                }
            }
            let wait_ms = if self.tracker_process_finished { 250 } else { 120 };
            ctx.request_repaint_after(std::time::Duration::from_millis(wait_ms));
        }

        let lang = self.lang();
        let wants_kb = ctx.wants_keyboard_input();

        // Global Keyboard Shortcuts
        ctx.input(|i| {
            // F5 - Refresh data
            if i.key_pressed(egui::Key::F5) {
                self.refresh_data();
            }

            // Ctrl + 1..4, Ctrl+F, Ctrl+, - Navigation and quick actions
            if i.modifiers.command {
                if i.key_pressed(egui::Key::Num1) {
                    self.active_tab = ActiveTab::Uninstaller;
                    self.uninstaller_view = UninstallerViewMode::List;
                } else if i.key_pressed(egui::Key::Num2) {
                    self.active_tab = ActiveTab::Uninstaller;
                    self.uninstaller_view = UninstallerViewMode::DiskTreemap;
                } else if i.key_pressed(egui::Key::Num3) {
                    self.active_tab = ActiveTab::Startup;
                } else if i.key_pressed(egui::Key::Num4) {
                    self.tracker_installer_path.clear();
                    self.tracker_app_name.clear();
                    self.tracker_traces.clear();
                    self.tracker_snapshot_before = None;
                    self.tracker_step = TrackerStep::SelectInstaller;
                    self.tracker_modal_open = true;
                } else if i.key_pressed(egui::Key::F) {
                    self.focus_search_requested = true;
                } else if i.key_pressed(egui::Key::Comma) {
                    self.temp_settings = self.settings.clone();
                    self.settings_open = true;
                }
            }

            // Escape - close modals or clear search
            if i.key_pressed(egui::Key::Escape) {
                if self.any_modal_open() {
                    self.close_all_modals();
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                }
            }

            // Delete - uninstall selected app (only when no text input has keyboard focus)
            if i.key_pressed(egui::Key::Delete) && !wants_kb && !self.any_modal_open() && self.active_tab == ActiveTab::Uninstaller {
                if let Some(idx) = self.selected_app_idx {
                    if let Some(target_app) = self.apps.get(idx).cloned() {
                        self.start_uninstall(target_app);
                    }
                }
            }
        });

        // Apply theme visuals only when dark_mode changes (avoids rebuilding Visuals every frame)
        if self.applied_dark_mode != Some(self.dark_mode) {
            if self.dark_mode {
                let mut visuals = egui::Visuals::dark();
                visuals.window_fill = Color32::from_rgb(18, 18, 20); // Neutral dark black/charcoal
                visuals.panel_fill = Color32::from_rgb(18, 18, 20);
                visuals.faint_bg_color = Color32::from_rgb(26, 26, 30);
                visuals.extreme_bg_color = Color32::from_rgb(12, 12, 14);
                visuals.override_text_color = Some(Color32::from_rgb(244, 244, 245));
                visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 18, 20);
                visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 42));
                visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 26, 30);
                visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 48));
                visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 38, 45);
                visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(63, 63, 70));
                visuals.widgets.active.bg_fill = Color32::from_rgb(48, 52, 60);
                visuals.selection.bg_fill = Color32::from_rgb(45, 48, 56);
                visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(90, 95, 105));
                ctx.set_visuals(visuals);
            } else {
                let mut visuals = egui::Visuals::light();
                visuals.window_fill = Color32::from_rgb(240, 242, 245);
                visuals.panel_fill = Color32::from_rgb(240, 242, 245);
                visuals.faint_bg_color = Color32::from_rgb(248, 250, 252);
                visuals.extreme_bg_color = Color32::WHITE;
                visuals.override_text_color = Some(Color32::from_rgb(30, 41, 59));
                ctx.set_visuals(visuals);
            }
            self.applied_dark_mode = Some(self.dark_mode);
        }

        // 1. Menu Bar (MFC / Win32 style)
        egui::TopBottomPanel::top("top_menu_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(crate::i18n::menu_file(lang), |ui| {
                    if ui.button(crate::i18n::t(lang, "Экспорт списка в HTML...", "Export list to HTML...")).clicked() {
                        self.export_html();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(crate::i18n::menu_exit(lang)).clicked() {
                        std::process::exit(0);
                    }
                });

                ui.menu_button(crate::i18n::t(lang, "Действие", "Action"), |ui| {
                    let selected_count = self.batch_selected.len();
                    if selected_count > 1 {
                        if ui.button(format!("{} ({})", crate::i18n::t(lang, "Пакетная деинсталляция", "Batch uninstall"), selected_count)).clicked() {
                            self.start_batch_uninstall();
                            ui.close_menu();
                        }
                        if ui.button(format!("{} ({})", crate::i18n::t(lang, "Пакетное принудительное удаление", "Batch force removal"), selected_count)).clicked() {
                            self.start_batch_force_removal();
                            ui.close_menu();
                        }
                        if ui.button(crate::i18n::t(lang, "Снять выбор со всех", "Deselect all")).clicked() {
                            self.batch_selected.clear();
                            ui.close_menu();
                        }
                    } else {
                        let selected_app_opt = self.selected_app_idx.and_then(|idx| self.apps.get(idx).cloned());
                        if let Some(app) = selected_app_opt {
                            if ui.button(crate::i18n::btn_uninstall(lang)).clicked() {
                                self.start_uninstall(app.clone());
                                ui.close_menu();
                            }
                            if ui.button(crate::i18n::btn_force_remove(lang)).clicked() {
                                self.force_confirm_app = Some(app.clone());
                                self.force_confirm_open = true;
                                ui.close_menu();
                            }
                            if ui.button(crate::i18n::t(lang, "Удалить запись из списка...", "Remove entry from list...")).clicked() {
                                self.remove_entry_confirm_app = Some(app.clone());
                                self.remove_entry_confirm_open = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button(crate::i18n::t(lang, "Папка программы", "Program folder")).clicked() {
                                if !app.install_location.is_empty() {
                                    open_system_folder(&app.install_location, self.settings.use_total_commander);
                                }
                                ui.close_menu();
                            }
                            if !app.is_uwp
                                && !app.registry_path.is_empty()
                                && ui.button(crate::i18n::t(lang, "Запись в реестре", "Registry entry")).clicked()
                            {
                                jump_to_regedit(&app.registry_path);
                                ui.close_menu();
                            }
                            if ui.button(crate::i18n::t(lang, "Искать в Google", "Search on Google")).clicked() {
                                let url = format!("https://www.google.com/search?q={}+{}", app.name, app.publisher);
                                let _ = open::that(url);
                                ui.close_menu();
                            }
                        } else {
                            ui.label(crate::i18n::t(lang, "Программа не выбрана", "No program selected"));
                        }
                    }
                });

                ui.menu_button(crate::i18n::t(lang, "Вид", "View"), |ui| {
                    if ui.button(crate::i18n::menu_refresh(lang)).clicked() {
                        self.refresh_data();
                        ui.close_menu();
                    }
                    ui.separator();
                    let theme_menu_label = if self.dark_mode {
                        crate::i18n::t(lang, "Переключить на светлую тему", "Switch to Light Theme")
                    } else {
                        crate::i18n::t(lang, "Переключить на темную тему", "Switch to Dark Theme")
                    };
                    if ui.button(theme_menu_label).clicked() {
                        self.dark_mode = !self.dark_mode;
                        self.settings.theme_mode = if self.dark_mode { "dark" } else { "light" }.to_string();
                        save_settings(&self.settings);
                        ui.close_menu();
                    }
                });

                ui.menu_button(crate::i18n::menu_help(lang), |ui| {
                    if ui.button(crate::i18n::menu_check_updates(lang)).clicked() {
                        autoupdater::check_for_updates_async(
                            self.settings.github_repo.clone(),
                            env!("CARGO_PKG_VERSION").to_string(),
                            self.settings.check_beta,
                            lang,
                            self.update_tx.clone(),
                        );
                        self.update_modal_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t(lang, "Репозиторий на GitHub...", "GitHub repository...")).clicked() {
                        let _ = open::that(format!("https://github.com/{}", self.settings.github_repo));
                        ui.close_menu();
                    }
                });

                if ui.button(crate::i18n::t(lang, "Обновить", "Refresh")).on_hover_text(crate::i18n::t(lang, "Обновить список программ (F5)", "Refresh programs list (F5)")).clicked() {
                    self.refresh_data();
                }

                if ui.button(crate::i18n::t(lang, "Настройки", "Settings")).clicked() {
                    self.temp_settings = self.settings.clone();
                    self.settings_tab = SettingsTab::General;
                    self.settings_open = true;
                }

                match &self.update_status {
                    autoupdater::UpdateStatus::Available(info) => {
                        if ui.button(RichText::new(format!("{} v{}", crate::i18n::t(lang, "Доступно обновление", "Update available"), info.version)).color(Color32::from_rgb(59, 130, 246)).strong())
                            .clicked()
                        {
                            self.update_modal_open = true;
                        }
                    }
                    autoupdater::UpdateStatus::ReadyToRestart
                        if ui.button(RichText::new(crate::i18n::t(lang, "Перезапустить для обновления", "Restart to update")).color(Color32::from_rgb(34, 197, 94)).strong())
                            .clicked() =>
                    {
                        self.update_modal_open = true;
                    }
                    _ => {}
                }
            });
        });

        // 2. Main Toolbar (Responsive & Clean for Windowed Mode)
        egui::TopBottomPanel::top("main_toolbar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // Sidebar collapse toggle button
                let side_tip = if self.sidebar_open { crate::i18n::t(lang, "Скрыть боковую панель", "Hide sidebar") } else { crate::i18n::t(lang, "Показать боковую панель", "Show sidebar") };
                let side_icon = if self.sidebar_open { "◀" } else { "▶" };
                if ui.button(RichText::new(side_icon).strong()).on_hover_text(side_tip).clicked() {
                    self.sidebar_open = !self.sidebar_open;
                }
                ui.separator();

                // Core Mode: Деинсталлятор
                let uninst_active = self.active_tab == ActiveTab::Uninstaller;
                let (uninst_fill, uninst_stroke, uninst_text) = if uninst_active {
                    if self.dark_mode {
                        (Color32::from_rgb(45, 48, 56), Color32::from_rgb(82, 82, 91), Color32::WHITE)
                    } else {
                        (Color32::from_rgb(224, 242, 254), Color32::from_rgb(186, 230, 253), Color32::from_rgb(2, 132, 199))
                    }
                } else {
                    if self.dark_mode {
                        (Color32::from_rgb(24, 24, 28), Color32::from_rgb(39, 39, 44), Color32::from_rgb(161, 161, 170))
                    } else {
                        (Color32::from_rgb(241, 245, 249), Color32::from_rgb(226, 232, 240), Color32::from_rgb(71, 85, 105))
                    }
                };

                let uninst_title = if self.settings.show_toolbar_labels { crate::i18n::tab_uninstaller(lang) } else { "Программы" };
                let uninst_btn = egui::Button::new(
                    RichText::new(uninst_title).strong().color(uninst_text)
                )
                .fill(uninst_fill)
                .stroke(Stroke::new(1.0_f32, uninst_stroke));

                if ui.add(uninst_btn).clicked() {
                    self.active_tab = ActiveTab::Uninstaller;
                }

                // Core Mode: Автозапуск
                let startup_active = self.active_tab == ActiveTab::Startup;
                let (startup_fill, startup_stroke, startup_text) = if startup_active {
                    if self.dark_mode {
                        (Color32::from_rgb(45, 48, 56), Color32::from_rgb(82, 82, 91), Color32::WHITE)
                    } else {
                        (Color32::from_rgb(224, 242, 254), Color32::from_rgb(186, 230, 253), Color32::from_rgb(2, 132, 199))
                    }
                } else {
                    if self.dark_mode {
                        (Color32::from_rgb(24, 24, 28), Color32::from_rgb(39, 39, 44), Color32::from_rgb(161, 161, 170))
                    } else {
                        (Color32::from_rgb(241, 245, 249), Color32::from_rgb(226, 232, 240), Color32::from_rgb(71, 85, 105))
                    }
                };

                let startup_title = if self.settings.show_toolbar_labels { crate::i18n::t(lang, "Автозапуск", "Startup") } else { "Автозапуск" };
                let startup_btn = egui::Button::new(
                    RichText::new(startup_title).strong().color(startup_text)
                )
                .fill(startup_fill)
                .stroke(Stroke::new(1.0_f32, startup_stroke));

                if ui.add(startup_btn).clicked() {
                    self.active_tab = ActiveTab::Startup;
                }

                // Install Tracker
                let tracker_title = if self.settings.show_toolbar_labels { crate::i18n::t(lang, "Следить", "Track") } else { "Следить" };
                let tracker_btn = egui::Button::new(
                    RichText::new(tracker_title)
                        .strong()
                        .color(if self.dark_mode { Color32::from_rgb(253, 224, 71) } else { Color32::from_rgb(180, 83, 9) })
                )
                .fill(if self.dark_mode { Color32::from_rgb(66, 32, 6) } else { Color32::from_rgb(254, 243, 199) })
                .stroke(Stroke::new(1.0_f32, if self.dark_mode { Color32::from_rgb(202, 138, 4) } else { Color32::from_rgb(245, 158, 11) }));

                let tracker_tip = crate::i18n::t(
                    lang,
                    "Монитор установки: отслеживание компонентов для полного удаления",
                    "Install Tracker: monitor components for clean uninstall"
                );
                if ui.add(tracker_btn).on_hover_text(tracker_tip).clicked() {
                    self.tracker_installer_path.clear();
                    self.tracker_app_name.clear();
                    self.tracker_traces.clear();
                    self.tracker_snapshot_before = None;
                    self.tracker_step = TrackerStep::SelectInstaller;
                    self.tracker_modal_open = true;
                }

                // Always keep tools cleanly grouped into dropdown menu to avoid toolbar clutter
                ui.menu_button(crate::i18n::menu_tools(lang), |ui| {
                    if ui.button(crate::i18n::t(lang, "Шейдеры GPU...", "GPU shaders...")).clicked() {
                        self.start_shader_job(false);
                        self.shader_review = false;
                        self.shader_modal_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_path(lang)).clicked() {
                        self.path_entries = scan_path_entries();
                        self.path_msg = None;
                        self.path_modal_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_portable(lang)).clicked() {
                        self.portable_apps = scan_portable_apps(&[], &self.apps);
                        self.portable_msg = None;
                        self.portable_review = None;
                        self.portable_modal_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_runtimes(lang)).clicked() {
                        self.runtime_groups = detect_runtime_duplicates(&self.apps);
                        self.runtime_msg = None;
                        self.runtime_modal_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_winget(lang)).clicked() {
                        self.winget_msg = None;
                        self.winget_modal_open = true;
                        if self.winget_packages.is_empty() && !self.winget_is_busy {
                            self.start_winget_scan();
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(crate::i18n::menu_system_clean(lang)).clicked() {
                        self.system_clean_msg = None;
                        self.system_clean_review = false;
                        self.system_clean_modal_open = true;
                        if !self.system_clean_is_busy {
                            self.start_system_clean_scan();
                        }
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_dev_clean(lang)).clicked() {
                        self.dev_clean_msg = None;
                        self.dev_clean_review = false;
                        self.dev_clean_modal_open = true;
                        if self.dev_clean_items.is_empty() && !self.dev_clean_is_busy {
                            self.start_dev_clean_scan();
                        }
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::menu_services(lang)).clicked() {
                        self.services_items = crate::cleaner::scan_windows_services();
                        self.services_search.clear();
                        self.services_filter = crate::cleaner::ServiceFilter::All;
                        self.services_msg = None;
                        self.services_modal_open = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(crate::i18n::t(lang, "База отслеженных программ...", "Traced programs database...")).clicked() {
                        self.traced_manager_open = true;
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t(lang, "Экспорт списка в HTML...", "Export list to HTML...")).clicked() {
                        self.export_html();
                        ui.close_menu();
                    }
                });

                // Right aligned search
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let search_w = (ui.available_width() - 28.0).clamp(100.0, 200.0);
                    let search_hint = crate::i18n::t(lang, "Поиск", "Search");
                    let search_box = ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .id(egui::Id::new("toolbar_search_input"))
                            .hint_text(search_hint)
                            .desired_width(search_w),
                    );
                    if self.active_tab == ActiveTab::Uninstaller {
                        search_box.clone().on_hover_text(crate::i18n::t(lang,
                            "Поиск по названию, издателю, версии, источнику, пути и ID. Если совпадений нет, проверяется другая раскладка (RU/EN).",
                            "Search name, publisher, version, source, path and ID. If nothing matches, the other keyboard layout (RU/EN) is tried."));
                    }
                    if self.focus_search_requested {
                        search_box.request_focus();
                        self.focus_search_requested = false;
                    }
                    if search_box.changed() {
                        self.selected_app_idx = None;
                    }
                    if !self.search_query.is_empty() {
                        let clear_tip = crate::i18n::t(lang, "Очистить поиск (Esc)", "Clear search (Esc)");
                        if ui.button("✕").on_hover_text(clear_tip).clicked() {
                            self.search_query.clear();
                            search_box.request_focus();
                        }
                    }
                });
            });
            ui.add_space(4.0);
        });

        // 3. Secondary Toolbar (Compact Category Tabs & Filter Menu)
        if self.active_tab == ActiveTab::Uninstaller {
            egui::TopBottomPanel::top("category_bar").show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let total_all = self.apps.len();
                    let total_user = self.apps.iter().filter(|a| !a.is_system_component && !a.is_uwp && a.source_badge != "[Portable]").count();
                    let total_sys = self.apps.iter().filter(|a| a.is_system_component).count();
                    let total_store = self.apps.iter().filter(|a| a.is_uwp).count();
                    let total_portable = self.apps.iter().filter(|a| a.source_badge == "[Portable]").count();
                    let total_64 = self.apps.iter().filter(|a| a.is_64bit).count();
                    let total_32 = self.apps.iter().filter(|a| !a.is_64bit).count();

                    // Primary Category Tabs
                    ui.selectable_value(&mut self.category, AppCategory::All, format!("{} ({})", crate::i18n::filter_all(lang), total_all));
                    ui.selectable_value(&mut self.category, AppCategory::UserApps, format!("{} ({})", crate::i18n::category_user(lang), total_user));
                    ui.selectable_value(&mut self.category, AppCategory::System, format!("{} ({})", crate::i18n::category_system(lang), total_sys));

                    ui.separator();

                    // Secondary Filters Dropdown Menu [ 🔍 Фильтры ▾ ]
                    let is_sub_filter_active = match self.category {
                        AppCategory::StoreApps | AppCategory::Portable | AppCategory::Arch64 | AppCategory::Arch32 => true,
                        _ => self.drive_filter.is_some(),
                    };

                    let mut drives_count: std::collections::BTreeMap<char, usize> = std::collections::BTreeMap::new();
                    for a in &self.apps {
                        let d = scanner::get_app_drive_letter(a);
                        *drives_count.entry(d).or_insert(0) += 1;
                    }

                    let filter_title = match self.category {
                        AppCategory::StoreApps => format!("{} ({}) ▾", crate::i18n::t(lang, "Магазин", "Store"), total_store),
                        AppCategory::Portable => format!("Portable ({}) ▾", total_portable),
                        AppCategory::Arch64 => format!("{} ({}) ▾", crate::i18n::t(lang, "64-бит", "64-bit"), total_64),
                        AppCategory::Arch32 => format!("{} ({}) ▾", crate::i18n::t(lang, "32-бит", "32-bit"), total_32),
                        _ => if let Some(d) = self.drive_filter {
                            format!("{} {}: ▾", crate::i18n::filter_drive_item(lang), d)
                        } else {
                            crate::i18n::filter_menu_title(lang).to_string()
                        },
                    };

                    let filter_label = if is_sub_filter_active {
                        RichText::new(&filter_title).strong().color(Color32::from_rgb(56, 189, 248))
                    } else {
                        RichText::new(&filter_title)
                    };

                    ui.menu_button(filter_label, |ui| {
                        if is_sub_filter_active {
                            if ui.button(crate::i18n::filter_reset(lang)).clicked() {
                                self.category = AppCategory::All;
                                self.drive_filter = None;
                                self.selected_app_idx = None;
                                ui.close_menu();
                            }
                            ui.separator();
                        }

                        ui.label(RichText::new(crate::i18n::filter_app_type_header(lang)).size(11.0).color(Color32::GRAY));
                        if ui.selectable_value(&mut self.category, AppCategory::Portable, format!("{} ({})", crate::i18n::filter_portable_label(lang), total_portable)).clicked() {
                            self.selected_app_idx = None;
                            ui.close_menu();
                        }
                        if ui.selectable_value(&mut self.category, AppCategory::StoreApps, format!("{} ({})", crate::i18n::filter_store_label(lang), total_store)).clicked() {
                            self.selected_app_idx = None;
                            ui.close_menu();
                        }

                        ui.separator();
                        ui.label(RichText::new(crate::i18n::filter_arch_header(lang)).size(11.0).color(Color32::GRAY));
                        if ui.selectable_value(&mut self.category, AppCategory::Arch64, format!("{} ({})", crate::i18n::filter_arch_64(lang), total_64)).clicked() {
                            self.selected_app_idx = None;
                            ui.close_menu();
                        }
                        if ui.selectable_value(&mut self.category, AppCategory::Arch32, format!("{} ({})", crate::i18n::filter_arch_32(lang), total_32)).clicked() {
                            self.selected_app_idx = None;
                            ui.close_menu();
                        }

                        ui.separator();
                        ui.label(RichText::new(crate::i18n::filter_drive_header(lang)).size(11.0).color(Color32::GRAY));
                        if ui.selectable_value(&mut self.drive_filter, None, format!("{} ({})", crate::i18n::filter_all_drives(lang), self.apps.len())).clicked() {
                            self.selected_app_idx = None;
                            ui.close_menu();
                        }
                        for (&drive, &count) in &drives_count {
                            let drive_label = format!("{} {}: ({} {})", crate::i18n::filter_drive_item(lang), drive, count, crate::i18n::filter_apps_suffix(lang));
                            if ui.selectable_value(&mut self.drive_filter, Some(drive), drive_label).clicked() {
                                self.selected_app_idx = None;
                                ui.close_menu();
                            }
                        }
                    });

                    let count = self.apps.iter().filter(|a| a.is_new).count();
                    let active = self.category == AppCategory::New;
                    if self.settings.show_recent_in_toolbar && (count > 0 || active || self.history_error.is_some()) {
                        let name = crate::i18n::t(lang, "Новое", "New");
                        let title = if self.is_refreshing {
                            format!("{name} (…)")
                        } else if self.history_error.is_some() {
                            format!("{name} (!)")
                        } else {
                            format!("{name} ({count})")
                        };
                        let mut label = RichText::new(title);
                        if count > 0 { label = label.strong().color(Color32::from_rgb(222, 155, 22)); }
                        if ui.selectable_label(active, label)
                            .on_hover_text(crate::i18n::t(lang, "Фильтр не снимает отметки. Нажмите «Все просмотрены», чтобы убрать их.", "Filtering keeps the marks. Click Mark all seen to clear them.")).clicked() {
                            if active { self.category = AppCategory::All; } else { self.show_new_apps(); }
                        }
                        if active && count > 0 && !self.is_refreshing && ui.available_width() > 350.0
                            && ui.button(crate::i18n::t(lang, "Все просмотрены", "Mark all seen"))
                                .on_hover_text(crate::i18n::t(lang, "Снять все отметки, включая скрытые поиском", "Clear all marks, including hidden search results")).clicked() {
                            self.mark_seen(None);
                        }
                    }

                    // Right side: Batch counter & Compact View Switcher
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.batch_selected.is_empty() {
                            ui.label(RichText::new(format!("{}: {}", crate::i18n::selected_count(lang), self.batch_selected.len())).strong().color(Color32::from_rgb(56, 189, 248)));
                            ui.separator();
                        }

                        // Compact Segmented View Switcher
                        let treemap_active = self.uninstaller_view == UninstallerViewMode::DiskTreemap;
                        let list_active = self.uninstaller_view == UninstallerViewMode::List;

                        let treemap_btn = ui.selectable_value(
                            &mut self.uninstaller_view,
                            UninstallerViewMode::DiskTreemap,
                            RichText::new(crate::i18n::view_treemap_btn(lang)).color(if treemap_active { Color32::WHITE } else { Color32::GRAY }),
                        );
                        treemap_btn.on_hover_text(crate::i18n::view_treemap_tip(lang));

                        let list_btn = ui.selectable_value(
                            &mut self.uninstaller_view,
                            UninstallerViewMode::List,
                            RichText::new(crate::i18n::view_list_btn(lang)).color(if list_active { Color32::WHITE } else { Color32::GRAY }),
                        );
                        list_btn.on_hover_text(crate::i18n::view_list_tip(lang));
                    });
                });
                ui.add_space(4.0);
            });
        } else if self.active_tab == ActiveTab::Startup {
            egui::TopBottomPanel::top("startup_category_bar").show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let total_all = self.startup_items.len();
                    let total_reg = self.startup_items.iter().filter(|i| i.source_type.contains("run")).count();
                    let total_sm = self.startup_items.iter().filter(|i| i.source_type == "startmenu").count();
                    let total_ts = self.startup_items.iter().filter(|i| i.source_type == "taskscheduler").count();

                    ui.selectable_value(&mut self.startup_filter, StartupFilter::All, format!("{} ({})", crate::i18n::startup_filter_all(lang), total_all));
                    ui.selectable_value(&mut self.startup_filter, StartupFilter::Registry, format!("{} ({})", crate::i18n::startup_filter_registry(lang), total_reg));
                    ui.selectable_value(&mut self.startup_filter, StartupFilter::StartMenu, format!("{} ({})", crate::i18n::startup_filter_startmenu(lang), total_sm));
                    ui.selectable_value(&mut self.startup_filter, StartupFilter::TaskScheduler, format!("{} ({})", crate::i18n::startup_filter_taskscheduler(lang), total_ts));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add_btn = egui::Button::new(RichText::new(crate::i18n::startup_add_btn(lang)).strong().color(Color32::WHITE))
                            .fill(if self.dark_mode { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(5, 150, 105) });
                        if ui.add(add_btn).on_hover_text(crate::i18n::startup_add_btn_tip(lang)).clicked() {
                            self.new_startup_name.clear();
                            self.new_startup_path.clear();
                            self.new_startup_args.clear();
                            self.new_startup_hklm = false;
                            self.new_startup_error = None;
                            self.add_startup_modal_open = true;
                        }
                    });
                });
                ui.add_space(4.0);
            });
        }

        // 4. Status Bar (Bottom)
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let status_color = if self.dark_mode { Color32::from_rgb(161, 161, 170) } else { Color32::from_rgb(71, 85, 105) };
                ui.label(RichText::new(&self.status_msg).small().color(status_color));
                if self.size_rx.is_some() {
                    ui.add(egui::Spinner::new().size(13.0));
                    ui.small(crate::i18n::t(lang, "Размеры…", "Measuring…"));
                } else if !self.is_refreshing && !self.apps.is_empty() {
                    let known = self.apps.iter().filter(|a| a.size_bytes > 0).count();
                    ui.small(format!("{} {}/{}", crate::i18n::t(lang, "Размеры:", "Sizes:"), known, self.apps.len()))
                        .on_hover_text(crate::i18n::t(lang, "Известные размеры включают оценки установщиков. Наведите на размер программы, чтобы узнать источник.",
                            "Known sizes include installer estimates. Hover over a program size for its source."));
                }
                if let Some(error) = &self.history_error {
                    ui.colored_label(Color32::LIGHT_RED, crate::i18n::t(lang,
                        "Ошибка истории программ", "Program history error")).on_hover_text(error);
                }
                let count = self.apps.iter().filter(|a| a.is_new).count();
                if count > 0 {
                    ui.separator();
                    let title = format!("{} ({})", crate::i18n::t(lang, "Обзор новых", "Review new"), count);
                    if ui.small_button(title).clicked() {
                        self.recent_popup_open = true;
                    }
                    if ui.small_button(crate::i18n::t(lang, "Все просмотрены", "Mark all seen")).clicked() {
                        self.mark_seen(None);
                    }
                }
            });
            ui.add_space(4.0);
        });

        // 5. Central Work Area
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.active_tab {
                ActiveTab::Uninstaller => self.render_uninstaller(ui),
                ActiveTab::Startup => self.render_startup(ui),
            }
        });

        // 6. Modals (Wizard, Force Removal, Batch Queue, Batch Force, Tools, Settings, Updates)
        self.render_modals(ctx);
    }
}

fn find_related_apps_in(apps: &[InstalledApp], target: &InstalledApp) -> Vec<InstalledApp> {
    if target.is_system_component || target.name.trim().len() < 5 {
        return Vec::new();
    }
    let words: Vec<&str> = target
        .name
        .split_whitespace()
        .filter(|w| !w.starts_with('(') && !w.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .collect();
    let stem = if words.len() >= 2 {
        format!("{} {}", words[0], words[1]).to_lowercase()
    } else if let Some(first) = words.first() {
        if first.len() >= 6 { first.to_lowercase() } else { String::new() }
    } else {
        String::new()
    };
    let target_loc = target.install_location.trim().trim_end_matches('\\').to_lowercase();
    let has_safe_loc = !target_loc.is_empty() && scanner::is_safe_app_dir(std::path::Path::new(&target_loc));

    let mut matches: Vec<InstalledApp> = apps
        .iter()
        .filter(|other| {
            if other.id == target.id || other.is_system_component {
                return false;
            }
            let same_loc = has_safe_loc
                && !other.install_location.is_empty()
                && other.install_location.trim().trim_end_matches('\\').to_lowercase() == target_loc;
            let same_stem = !stem.is_empty()
                && other.name.to_lowercase().starts_with(&format!("{} ", stem))
                && (target.publisher.is_empty()
                    || other.publisher.is_empty()
                    || other.publisher.eq_ignore_ascii_case(&target.publisher));
            same_loc || same_stem
        })
        .take(15)
        .cloned()
        .collect();
    matches.sort_by(|a, b| a.name.cmp(&b.name));
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app(id: &str, name: &str, pub_name: &str, size: u64, is_new: bool, is_sys: bool) -> InstalledApp {
        InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            version: "1.0".to_string(),
            publisher: pub_name.to_string(),
            install_date: "20261110".to_string(),
            size_bytes: size,
            install_location: r"C:\Apps\Sample".to_string(),
            uninstall_string: String::new(),
            registry_path: String::new(),
            is_64bit: true,
            is_system_component: is_sys,
            is_uwp: false,
            package_full_name: String::new(),
            display_icon: String::new(),
            is_new,
            source_badge: String::new(),
        }
    }

    #[test]
    fn layout_retry_respects_direct_matches_and_filters() {
        let mut apps = vec![sample_app("zip", "7-Zip", "Igor", 0, false, false)];
        let history = Default::default();
        let mut key = AppFilterKey {
            query: "7яшз igor".into(), category: AppCategory::All, drive_filter: None,
            sort_column: SortColumn::Name, sort_order: SortOrder::Ascending,
            highlight_recent: false, tree_updates_mode: "collapsed".into(), apps_generation: 0,
        };
        assert_eq!(filter_and_sort_app_indices(&apps, &key, &history), vec![0]);
        apps.push(sample_app("direct", "7яшз", "Igor", 0, false, false));
        assert_eq!(filter_and_sort_app_indices(&apps, &key, &history), vec![1]);
        key.category = AppCategory::System;
        assert!(filter_and_sort_app_indices(&apps, &key, &history).is_empty());
        assert_eq!(alternate_layout("zyltrc"),"яндекс");
    }

    #[test]
    fn search_combines_fields_and_spacing() {
        let mut app = sample_app("Acme-77", "7-Zip", "Издатель", 1, false, false);
        app.install_location = r"D:\Tools\Archivers".into();
        assert!(matches_program(&app, &["7zip","издат","1.0", "archivers", "acme-77"]));
        assert!(!matches_program(&app, &["7zip", "steam"]));
    }

    #[test]
    fn measured_sizes_replace_estimates_but_skip_shared_roots() {
        let dir = crate::cache::tests::Fixture::new();
        let mut apps = Vec::new();
        for (id,folder) in [("a","shared"),("b","SHARED"),("c","own"),("d","suite"),("e","suite/child")] {
            let path=dir.0.join(folder);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("data"),b"1234").unwrap();
            let mut item=sample_app(id,id,"",200,false,false);
            item.install_location=path.to_string_lossy().to_string();
            apps.push(item);
        }
        let (tx,rx)=std::sync::mpsc::channel();
        spawn_size_calculator(&apps,tx);
        let mut results:Vec<_>=rx.into_iter().collect();
        results.sort();
        assert_eq!(results,vec![("c".into(),4),("e".into(),4)]);
    }

    #[test]
    fn early_results_are_not_lost_or_processed_twice() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut slot = Some(rx);
        tx.send(7).unwrap();
        assert_eq!(poll_scan(&mut slot, false), None);
        assert_eq!(poll_scan(&mut slot, true), Some(7));
        assert!(slot.is_none());
        let (tx, rx) = std::sync::mpsc::channel::<usize>();
        let mut slot = Some(rx);
        drop(tx);
        assert_eq!(poll_scan(&mut slot, true), None);
        assert!(slot.is_none());
    }

    #[test]
    fn new_filter_matches_count_even_with_highlight_off() {
        let apps = vec![
            sample_app("1", "KB500123", "Microsoft", 1, true, true),
            sample_app("2", "Old", "Acme", 2, false, false),
            sample_app("3", "New", "Acme", 3, true, false),
        ];
        let mut key = AppFilterKey {
            query: String::new(), category: AppCategory::New, drive_filter: None,
            sort_column: SortColumn::Name, sort_order: SortOrder::Ascending,
            highlight_recent: false, tree_updates_mode: "hidden".into(), apps_generation: 0,
        };
        assert_eq!(filter_and_sort_app_indices(&apps, &key, &Default::default()), vec![0, 2]);
        key.sort_column = SortColumn::Date;
        let history = serde_json::from_str(r#"{"entries":{"app:1":"2026-03-01 09:00","app:3":"2026-01-03 12:00"},"store_initialized":true}"#).unwrap();
        assert_eq!(filter_and_sort_app_indices(&apps, &key, &history), vec![2, 0]);
        key.query = "acme".into();
        assert_eq!(filter_and_sort_app_indices(&apps, &key, &Default::default()), vec![2]);
    }

    #[test]
    fn test_filter_and_sort_app_indices_categories_and_recent() {
        let apps = vec![
            sample_app("1", "Zebra", "Acme", 100, false, false),
            sample_app("2", "Alpha", "Beta", 500, true, false),
            sample_app("3", "KB500123", "Microsoft", 200, false, true),
        ];

        let key = AppFilterKey {
            query: String::new(),
            category: AppCategory::UserApps,
            drive_filter: None,
            sort_column: SortColumn::Name,
            sort_order: SortOrder::Ascending,
            highlight_recent: true,
            tree_updates_mode: "hidden".to_string(),
            apps_generation: 0,
        };
        let res = filter_and_sort_app_indices(&apps, &key, &Default::default());
        // "Alpha" (is_new=true) comes before "Zebra", and KB500123 (system + hidden update) is excluded
        assert_eq!(res, vec![1, 0]);
    }

    #[test]
    fn test_filter_and_sort_app_indices_search_and_size_desc() {
        let apps = vec![
            sample_app("1", "Obsidian", "Dynalist", 100, false, false),
            sample_app("2", "OBS Studio", "OBS", 900, false, false),
            sample_app("3", "Firefox", "Mozilla", 300, false, false),
        ];

        let key = AppFilterKey {
            query: "obs".to_string(),
            category: AppCategory::All,
            drive_filter: None,
            sort_column: SortColumn::Size,
            sort_order: SortOrder::Descending,
            highlight_recent: false,
            tree_updates_mode: "collapsed".to_string(),
            apps_generation: 0,
        };
        let res = filter_and_sort_app_indices(&apps, &key, &Default::default());
        assert_eq!(res, vec![1, 0]);
    }

    #[test]
    fn test_find_related_apps_in_prefix_and_isolation() {
        let mut primary = sample_app("1", "Acme Studio", "Acme Corp", 100, false, false);
        primary.install_location = r"C:\Apps\AcmeStudio".to_string();
        let mut plugin = sample_app("2", "Acme Studio Audio Pack", "Acme Corp", 50, false, false);
        plugin.install_location = r"C:\Apps\AcmeAudio".to_string();
        let mut unrelated = sample_app("3", "Firefox", "Mozilla", 200, false, false);
        unrelated.install_location = r"C:\Apps\Firefox".to_string();
        let mut sys = sample_app("4", "Acme Studio Runtime Update", "Acme Corp", 20, false, true);
        sys.install_location = r"C:\Apps\AcmeSys".to_string();

        let all = vec![primary.clone(), plugin, unrelated, sys];
        let rel = find_related_apps_in(&all, &primary);
        assert_eq!(rel.len(), 1);
        assert_eq!(rel[0].id, "2");
    }

    #[test]
    #[ignore]
    fn perf_baseline_suite() {
        use std::time::Instant;

        let t0 = Instant::now();
        let win32 = scan_desktop_apps();
        let win32_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let uwp = scan_uwp_apps();
        let uwp_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let startup = scan_startup_items();
        let startup_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let sys_clean = crate::cleaner::scan_system_clean_items();
        let sys_clean_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let dev_clean = crate::cleaner::scan_dev_clean_items();
        let dev_clean_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let shaders = crate::scanner::scan_shader_caches();
        let shaders_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0 = Instant::now();
        let services = crate::cleaner::scan_windows_services();
        let services_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let sample_target = win32
            .iter()
            .find(|a| !a.is_system_component && !a.install_location.is_empty())
            .cloned()
            .unwrap_or_else(|| sample_app("x", "PurgeCraftTestApp", "PurgeCraft", 0, false, false));
        let t0 = Instant::now();
        let leftovers = scanner::scan_leftovers(&sample_target, &win32);
        let leftovers_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let key = AppFilterKey {
            query: "micro".to_string(),
            category: AppCategory::All,
            drive_filter: None,
            sort_column: SortColumn::Name,
            sort_order: SortOrder::Ascending,
            highlight_recent: true,
            tree_updates_mode: "collapsed".to_string(),
            apps_generation: 0,
        };
        let t0 = Instant::now();
        let history = crate::recent::History::default();
        let mut sink = 0usize;
        for _ in 0..1000 {
            sink ^= filter_and_sort_app_indices(&win32, &key, &history).len();
        }
        let filter_1000_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let mut size_targets: Vec<InstalledApp> = win32
            .iter()
            .filter(|a| !a.install_location.is_empty())
            .take(30)
            .cloned()
            .collect();
        for a in &mut size_targets {
            a.size_bytes = 0;
        }
        let t0 = Instant::now();
        let (stx, srx) = std::sync::mpsc::channel();
        spawn_size_calculator(&size_targets, stx);
        let mut calculated = 0usize;
        while let Ok((_, bytes)) = srx.recv() {
            calculated += usize::from(bytes > 0);
        }
        let size_calc_ms = t0.elapsed().as_secs_f64() * 1000.0;

        println!("PERF|scan_desktop_apps|{:.2}|{}", win32_ms, win32.len());
        println!("PERF|scan_uwp_apps|{:.2}|{}", uwp_ms, uwp.len());
        println!("PERF|scan_startup_items|{:.2}|{}", startup_ms, startup.len());
        println!("PERF|scan_system_clean|{:.2}|{}", sys_clean_ms, sys_clean.len());
        println!("PERF|scan_dev_clean|{:.2}|{}", dev_clean_ms, dev_clean.len());
        println!("PERF|scan_shader_caches|{:.2}|{}", shaders_ms, shaders.len());
        println!("PERF|scan_windows_services|{:.2}|{}", services_ms, services.len());
        println!("PERF|scan_leftovers|{:.2}|{}", leftovers_ms, leftovers.len());
        println!("PERF|filter_sort_1000x|{:.2}|{}", filter_1000_ms, sink);
        println!("PERF|batch_folder_sizes_30|{:.2}|{}", size_calc_ms, calculated);
    }
}
