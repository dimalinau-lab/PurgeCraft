//! Localization module for PurgeCraft (Russian / English / Simplified Chinese / French / Spanish / Japanese)

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Russian,
    English,
    Chinese,
    French,
    Spanish,
    Japanese,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Language::Chinese => "简体中文 (Chinese)",
            Language::English => "English",
            Language::Russian => "Russian (Русский)",
            Language::French => "Français (French)",
            Language::Spanish => "Español (Spanish)",
            Language::Japanese => "日本語 (Japanese)",
        }
    }

    pub fn from_label(s: &str) -> Self {
        let lower = s.trim().to_lowercase();
        if s.contains("中文")
            || lower.contains("chinese")
            || lower == "zh"
            || lower.starts_with("zh-")
            || lower.starts_with("zh_")
            || lower == "cn"
        {
            Language::Chinese
        } else if s.contains("日本語")
            || lower.contains("japanese")
            || lower == "ja"
            || lower.starts_with("ja-")
            || lower.starts_with("ja_")
            || lower == "jp"
        {
            Language::Japanese
        } else if lower.contains("français")
            || lower.contains("french")
            || lower == "fr"
            || lower.starts_with("fr-")
            || lower.starts_with("fr_")
        {
            Language::French
        } else if lower.contains("español")
            || lower.contains("spanish")
            || lower == "es"
            || lower.starts_with("es-")
            || lower.starts_with("es_")
        {
            Language::Spanish
        } else if s.contains("Русский")
            || lower.contains("russian")
            || lower == "ru"
            || lower.starts_with("ru-")
            || lower.starts_with("ru_")
        {
            Language::Russian
        } else {
            Language::English
        }
    }

    /// Detects the Windows user UI language and maps it to a supported PurgeCraft language.
    pub fn detect_system() -> Self {
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            let lang_id = unsafe { GetUserDefaultUILanguage() };
            let primary = lang_id & 0x03FF;
            return match primary {
                0x04 => Language::Chinese,
                0x19 => Language::Russian,
                0x0C => Language::French,
                0x0A => Language::Spanish,
                0x11 => Language::Japanese,
                _ => Language::English,
            };
        }
        #[cfg(not(windows))]
        {
            Language::English
        }
    }
}

pub fn t(lang: Language, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Language::Russian => ru,
        Language::English => en,
        Language::Chinese => crate::i18n_zh::translate(en),
        Language::French => crate::i18n_fr::translate(en),
        Language::Spanish => crate::i18n_es::translate(en),
        Language::Japanese => crate::i18n_ja::translate(en),
    }
}

/// Localizes fixed Russian labels emitted by backend scanners/workers when displayed in UI.
pub fn localize_runtime_str<'a>(lang: Language, s: &'a str) -> Cow<'a, str> {
    if lang == Language::Russian {
        return Cow::Borrowed(s);
    }
    let mapped = match (lang, s) {
        // Startup sources
        (Language::Chinese, "Реестр (Все пользователи)") => Some("注册表 (所有用户)"),
        (Language::English, "Реестр (Все пользователи)") => Some("Registry (All Users)"),
        (Language::French, "Реестр (Все пользователи)") => Some("Registre (Tous les utilisateurs)"),
        (Language::Spanish, "Реестр (Все пользователи)") => Some("Registro (Todos los usuarios)"),
        (Language::Japanese, "Реестр (Все пользователи)") => Some("レジストリ (すべてのユーザー)"),

        (Language::Chinese, "Реестр (Все пользователи, x86)") => Some("注册表 (所有用户, x86)"),
        (Language::English, "Реестр (Все пользователи, x86)") => Some("Registry (All Users, x86)"),
        (Language::French, "Реестр (Все пользователи, x86)") => Some("Registre (Tous les utilisateurs, x86)"),
        (Language::Spanish, "Реестр (Все пользователи, x86)") => Some("Registro (Todos los usuarios, x86)"),
        (Language::Japanese, "Реестр (Все пользователи, x86)") => Some("レジストリ (すべてのユーザー, x86)"),

        (Language::Chinese, "Реестр (Текущий пользователь)") => Some("注册表 (当前用户)"),
        (Language::English, "Реестр (Текущий пользователь)") => Some("Registry (Current User)"),
        (Language::French, "Реестр (Текущий пользователь)") => Some("Registre (Utilisateur actuel)"),
        (Language::Spanish, "Реестр (Текущий пользователь)") => Some("Registro (Usuario actual)"),
        (Language::Japanese, "Реестр (Текущий пользователь)") => Some("レジストリ (現在のユーザー)"),

        (Language::Chinese, "Реестр RunOnce (Все пользователи)") => Some("注册表 RunOnce (所有用户)"),
        (Language::English, "Реестр RunOnce (Все пользователи)") => Some("Registry RunOnce (All Users)"),
        (Language::French, "Реестр RunOnce (Все пользователи)") => Some("Registre RunOnce (Tous les utilisateurs)"),
        (Language::Spanish, "Реестр RunOnce (Все пользователи)") => Some("Registro RunOnce (Todos los usuarios)"),
        (Language::Japanese, "Реестр RunOnce (Все пользователи)") => Some("レジストリ RunOnce (すべてのユーザー)"),

        (Language::Chinese, "Реестр RunOnce (Текущий)") => Some("注册表 RunOnce (当前用户)"),
        (Language::English, "Реестр RunOnce (Текущий)") => Some("Registry RunOnce (Current User)"),
        (Language::French, "Реестр RunOnce (Текущий)") => Some("Registre RunOnce (Utilisateur actuel)"),
        (Language::Spanish, "Реестр RunOnce (Текущий)") => Some("Registro RunOnce (Usuario actual)"),
        (Language::Japanese, "Реестр RunOnce (Текущий)") => Some("レジストリ RunOnce (現在のユーザー)"),

        (Language::Chinese, "Реестр RunOnce") => Some("注册表 RunOnce"),
        (Language::English, "Реестр RunOnce") => Some("Registry RunOnce"),
        (Language::French, "Реестр RunOnce") => Some("Registre RunOnce"),
        (Language::Spanish, "Реестр RunOnce") => Some("Registro RunOnce"),
        (Language::Japanese, "Реестр RunOnce") => Some("レジストリ RunOnce"),

        (Language::Chinese, "Меню Пуск (Пользователь)") => Some("开始菜单 (当前用户)"),
        (Language::English, "Меню Пуск (Пользователь)") => Some("Start Menu (Current User)"),
        (Language::French, "Меню Пуск (Пользователь)") => Some("Menu Démarrer (Utilisateur)"),
        (Language::Spanish, "Меню Пуск (Пользователь)") => Some("Menú Inicio (Usuario)"),
        (Language::Japanese, "Меню Пуск (Пользователь)") => Some("スタートメニュー (現在のユーザー)"),

        (Language::Chinese, "Меню Пуск (Все пользователи)") => Some("开始菜单 (所有用户)"),
        (Language::English, "Меню Пуск (Все пользователи)") => Some("Start Menu (All Users)"),
        (Language::French, "Меню Пуск (Все пользователи)") => Some("Menu Démarrer (Tous les utilisateurs)"),
        (Language::Spanish, "Меню Пуск (Все пользователи)") => Some("Menú Inicio (Todos los usuarios)"),
        (Language::Japanese, "Меню Пуск (Все пользователи)") => Some("スタートメニュー (すべてのユーザー)"),

        (Language::Chinese, "Планировщик заданий") => Some("任务计划程序"),
        (Language::English, "Планировщик заданий") => Some("Task Scheduler"),
        (Language::French, "Планировщик заданий") => Some("Planificateur de tâches"),
        (Language::Spanish, "Планировщик заданий") => Some("Programador de tareas"),
        (Language::Japanese, "Планировщик заданий") => Some("タスクスケジューラ"),

        // App metadata & fallback values
        (Language::Chinese, "Магазин Windows") => Some("Windows 商店"),
        (Language::English, "Магазин Windows") => Some("Windows Store"),
        (Language::French, "Магазин Windows") => Some("Windows Store"),
        (Language::Spanish, "Магазин Windows") => Some("Windows Store"),
        (Language::Japanese, "Магазин Windows") => Some("Windows ストア"),

        (Language::Chinese, "Неизвестно") => Some("未知"),
        (Language::English, "Неизвестно") => Some("Unknown"),
        (Language::French, "Неизвестно") => Some("Inconnu"),
        (Language::Spanish, "Неизвестно") => Some("Desconocido"),
        (Language::Japanese, "Неизвестно") => Some("不明"),

        (Language::Chinese, "Не указана") => Some("未指定"),
        (Language::English, "Не указана") => Some("Not specified"),
        (Language::French, "Не указана") => Some("Non spécifié"),
        (Language::Spanish, "Не указана") => Some("No especificado"),
        (Language::Japanese, "Не указана") => Some("未指定"),

        (Language::Chinese, "Другая") => Some("其他"),
        (Language::English, "Другая") => Some("Other"),
        (Language::French, "Другая") => Some("Autre"),
        (Language::Spanish, "Другая") => Some("Otro"),
        (Language::Japanese, "Другая") => Some("その他"),

        // Batch uninstall queue statuses
        (Language::Chinese, "Ожидает") => Some("等待中"),
        (Language::English, "Ожидает") => Some("Pending"),
        (Language::French, "Ожидает") => Some("En attente"),
        (Language::Spanish, "Ожидает") => Some("Pendiente"),
        (Language::Japanese, "Ожидает") => Some("待機中"),

        (Language::Chinese, "Выполняется...") => Some("正在进行..."),
        (Language::English, "Выполняется...") => Some("In progress..."),
        (Language::French, "Выполняется...") => Some("En cours..."),
        (Language::Spanish, "Выполняется...") => Some("En curso..."),
        (Language::Japanese, "Выполняется...") => Some("実行中..."),

        (Language::Chinese, "Пропущено") => Some("已跳过"),
        (Language::English, "Пропущено") => Some("Skipped"),
        (Language::French, "Пропущено") => Some("Ignoré"),
        (Language::Spanish, "Пропущено") => Some("Omitido"),
        (Language::Japanese, "Пропущено") => Some("スキップ"),

        (Language::Chinese, "Завершено") => Some("已完成"),
        (Language::English, "Завершено") => Some("Completed"),
        (Language::French, "Завершено") => Some("Terminé"),
        (Language::Spanish, "Завершено") => Some("Completado"),
        (Language::Japanese, "Завершено") => Some("完了"),

        // Tracker trace actions
        (Language::Chinese, "Создана папка") => Some("已创建文件夹"),
        (Language::English, "Создана папка") => Some("Folder Created"),
        (Language::French, "Создана папка") => Some("Dossier créé"),
        (Language::Spanish, "Создана папка") => Some("Carpeta creada"),
        (Language::Japanese, "Создана папка") => Some("フォルダー作成"),

        (Language::Chinese, "Создан файл") => Some("已创建文件"),
        (Language::English, "Создан файл") => Some("File Created"),
        (Language::French, "Создан файл") => Some("Fichier créé"),
        (Language::Spanish, "Создан файл") => Some("Archivo creado"),
        (Language::Japanese, "Создан файл") => Some("ファイル作成"),

        (Language::Chinese, "Создан ключ реестра") => Some("已创建注册表项"),
        (Language::English, "Создан ключ реестра") => Some("Registry Key Created"),
        (Language::French, "Создан ключ реестра") => Some("Clé de Registre créée"),
        (Language::Spanish, "Создан ключ реестра") => Some("Clave de Registro creada"),
        (Language::Japanese, "Создан ключ реестра") => Some("レジストリキー作成"),

        (Language::Chinese, "Запись реестра") => Some("注册表值"),
        (Language::English, "Запись реестра") => Some("Registry Entry"),
        (Language::French, "Запись реестра") => Some("Entrée de Registre"),
        (Language::Spanish, "Запись реестра") => Some("Entrada de Registro"),
        (Language::Japanese, "Запись реестра") => Some("レジストリエントリ"),

        (Language::Chinese, "Сканирование завершено") => Some("扫描完成"),
        (Language::English, "Сканирование завершено") => Some("Scan complete"),
        (Language::French, "Сканирование завершено") => Some("Analyse terminée"),
        (Language::Spanish, "Сканирование завершено") => Some("Análisis completado"),
        (Language::Japanese, "Сканирование завершено") => Some("スキャン完了"),

        (Language::Chinese, "Запускается сервис Монитора Установки...") => Some("正在启动安装监控服务..."),
        (Language::English, "Запускается сервис Монитора Установки...") => Some("Starting Install Monitor service..."),
        (Language::French, "Запускается сервис Монитора Установки...") => Some("Démarrage du moniteur d'installation..."),
        (Language::Spanish, "Запускается сервис Монитора Установки...") => Some("Iniciando el monitor de instalación..."),
        (Language::Japanese, "Запускается сервис Монитора Установки...") => Some("インストール監視サービスを開始中..."),

        (Language::Chinese, "Монитор установки запущен") => Some("安装监控已启动"),
        (Language::English, "Монитор установки запущен") => Some("Install Monitor started"),
        (Language::French, "Монитор установки запущен") => Some("Moniteur d'installation démarré"),
        (Language::Spanish, "Монитор установки запущен") => Some("Monitor de instalación iniciado"),
        (Language::Japanese, "Монитор установки запущен") => Some("インストール監視を開始しました"),

        _ => None,
    };
    if let Some(m) = mapped {
        Cow::Borrowed(m)
    } else {
        Cow::Borrowed(s)
    }
}

// Tabs
pub fn tab_uninstaller(lang: Language) -> &'static str {
    t(lang, "Программы (Ctrl+1)", "Programs (Ctrl+1)")
}

pub fn tab_treemap(lang: Language) -> &'static str {
    t(lang, "Размер диска (Ctrl+2)", "Disk space (Ctrl+2)")
}

pub fn tab_startup(lang: Language) -> &'static str {
    t(lang, "Автозагрузка (Ctrl+3)", "Startup (Ctrl+3)")
}

// Menus
pub fn menu_file(lang: Language) -> &'static str {
    t(lang, "Файл ▾", "File ▾")
}

pub fn menu_tools(lang: Language) -> &'static str {
    t(lang, "Утилиты ▾", "Tools ▾")
}

pub fn menu_help(lang: Language) -> &'static str {
    t(lang, "Справка ▾", "Help ▾")
}

pub fn menu_refresh(lang: Language) -> &'static str {
    t(lang, "Обновить список (F5)", "Refresh list (F5)")
}

pub fn menu_settings(lang: Language) -> &'static str {
    t(lang, "Настройки...", "Settings...")
}

pub fn menu_exit(lang: Language) -> &'static str {
    t(lang, "Выход", "Exit")
}

pub fn menu_system_clean(lang: Language) -> &'static str {
    t(lang, "Очистка системы Windows...", "Windows system clean...")
}

pub fn menu_dev_clean(lang: Language) -> &'static str {
    t(lang, "Кэши сред разработки...", "Developer caches...")
}

pub fn menu_services(lang: Language) -> &'static str {
    t(lang, "Службы Windows...", "Windows services...")
}

pub fn menu_path(lang: Language) -> &'static str {
    t(lang, "Санитайзер переменной PATH...", "PATH sanitizer...")
}

pub fn menu_portable(lang: Language) -> &'static str {
    t(lang, "Сканер Portable-программ...", "Portable apps scanner...")
}

pub fn menu_runtimes(lang: Language) -> &'static str {
    t(lang, "Анализатор дубликатов VC++/Java...", "VC++/Java duplicate analyzer...")
}

pub fn menu_winget(lang: Language) -> &'static str {
    t(lang, "Менеджер Winget...", "Winget manager...")
}

pub fn menu_about(lang: Language) -> &'static str {
    t(lang, "О программе PurgeCraft", "About PurgeCraft")
}

pub fn menu_check_updates(lang: Language) -> &'static str {
    t(lang, "Проверить обновления...", "Check for updates...")
}

// Uninstaller Actions
pub fn search_placeholder(lang: Language) -> &'static str {
    t(lang, "Поиск программы", "Search programs")
}

pub fn btn_uninstall(lang: Language) -> &'static str {
    t(lang, "Деинсталляция (Del)", "Uninstall (Del)")
}

pub fn btn_force_remove(lang: Language) -> &'static str {
    t(lang, "Принудительное удаление", "Force removal")
}

pub fn btn_install_tracker(lang: Language) -> &'static str {
    t(lang, "Установка с мониторингом...", "Install with tracker...")
}

pub fn btn_batch_uninstall(lang: Language) -> &'static str {
    t(lang, "Пакетное удаление...", "Batch uninstall...")
}

// Startup Actions
pub fn btn_add_startup(lang: Language) -> &'static str {
    t(lang, "Добавить программу в автозапуск", "Add program to startup")
}

pub fn btn_disable(lang: Language) -> &'static str {
    t(lang, "Отключить", "Disable")
}

pub fn btn_enable(lang: Language) -> &'static str {
    t(lang, "Включить", "Enable")
}

pub fn btn_delete(lang: Language) -> &'static str {
    t(lang, "Удалить", "Delete")
}

pub fn btn_jump_reg(lang: Language) -> &'static str {
    t(lang, "Перейти в реестре", "Jump in registry")
}

// Columns
pub fn col_name(lang: Language) -> &'static str {
    t(lang, "Имя программы", "Application Name")
}

pub fn col_size(lang: Language) -> &'static str {
    t(lang, "Размер", "Size")
}

pub fn col_date(lang: Language) -> &'static str {
    t(lang, "Дата установки", "Install Date")
}

pub fn col_version(lang: Language) -> &'static str {
    t(lang, "Версия", "Version")
}

pub fn col_publisher(lang: Language) -> &'static str {
    t(lang, "Издатель", "Publisher")
}

// Categories & Filters
pub fn filter_all(lang: Language) -> &'static str {
    t(lang, "Все", "All")
}

pub fn category_user(lang: Language) -> &'static str {
    t(lang, "Программы", "Programs")
}

pub fn category_system(lang: Language) -> &'static str {
    t(lang, "Системные", "System")
}

pub fn filter_all_programs(lang: Language) -> &'static str {
    t(lang, "Все программы", "All Programs")
}

pub fn filter_win32(lang: Language) -> &'static str {
    t(lang, "Классические Win32", "Classic Win32")
}

pub fn filter_uwp(lang: Language) -> &'static str {
    t(lang, "Приложения Windows Store", "Windows Store Apps")
}

pub fn filter_system(lang: Language) -> &'static str {
    t(lang, "Системные компоненты", "System Components")
}

pub fn filter_hidden(lang: Language) -> &'static str {
    t(lang, "Скрытые программы", "Hidden Programs")
}

pub fn filter_menu_title(lang: Language) -> &'static str {
    t(lang, "Фильтры ▾", "Filters ▾")
}

pub fn filter_reset(lang: Language) -> &'static str {
    t(lang, "Сбросить фильтры", "Reset filters")
}

pub fn filter_app_type_header(lang: Language) -> &'static str {
    t(lang, "Тип приложения:", "Application type:")
}

pub fn filter_portable_label(lang: Language) -> &'static str {
    t(lang, "Portable", "Portable")
}

pub fn filter_store_label(lang: Language) -> &'static str {
    t(lang, "Магазин Windows", "Windows Store")
}

pub fn filter_arch_header(lang: Language) -> &'static str {
    t(lang, "Архитектура:", "Architecture:")
}

pub fn filter_arch_64(lang: Language) -> &'static str {
    t(lang, "64-бит", "64-bit")
}

pub fn filter_arch_32(lang: Language) -> &'static str {
    t(lang, "32-бит", "32-bit")
}

pub fn filter_drive_header(lang: Language) -> &'static str {
    t(lang, "Диск установки:", "Install drive:")
}

pub fn filter_all_drives(lang: Language) -> &'static str {
    t(lang, "Все диски", "All drives")
}

pub fn filter_drive_item(lang: Language) -> &'static str {
    t(lang, "Диск", "Drive")
}

pub fn filter_apps_suffix(lang: Language) -> &'static str {
    t(lang, "прогр.", "apps")
}

pub fn selected_count(lang: Language) -> &'static str {
    t(lang, "Выбрано", "Selected")
}

pub fn view_treemap_btn(lang: Language) -> &'static str {
    t(lang, "Treemap", "Treemap")
}

pub fn view_treemap_tip(lang: Language) -> &'static str {
    t(lang, "Карта дискового пространства", "Visual map of disk space usage")
}

pub fn view_list_btn(lang: Language) -> &'static str {
    t(lang, "Список", "List")
}

pub fn view_list_tip(lang: Language) -> &'static str {
    t(lang, "Табличный список установленных программ", "Table list of installed programs")
}

pub fn not_found_title(lang: Language) -> &'static str {
    t(lang, "Ничего не найдено", "Nothing found")
}

pub fn not_found_hint(lang: Language) -> &'static str {
    t(lang, "Сбросьте поисковый фильтр или смените категорию.", "Clear the search filter or change category.")
}

pub fn sidebar_actions_header(lang: Language) -> &'static str {
    t(lang, "Действия", "Actions")
}

pub fn sidebar_remove_entry(lang: Language) -> &'static str {
    t(lang, "Удалить запись из списка", "Remove entry from list")
}

pub fn sidebar_remove_entry_tip(lang: Language) -> &'static str {
    t(lang, "Удалить запись из реестра без запуска деинсталлятора", "Remove entry from registry without running uninstaller")
}

pub fn sidebar_open_folder(lang: Language) -> &'static str {
    t(lang, "Открыть папку программы", "Open program folder")
}

pub fn sidebar_open_reg(lang: Language) -> &'static str {
    t(lang, "Ключ в реестре Windows", "Windows registry key")
}

pub fn sidebar_search_google(lang: Language) -> &'static str {
    t(lang, "Найти в Google", "Search Google")
}

pub fn sidebar_select_hint(lang: Language) -> &'static str {
    t(lang, "Выберите программу из списка для просмотра сведений.", "Select a program from the list to view details.")
}

// Startup Strings
pub fn startup_filter_all(lang: Language) -> &'static str {
    t(lang, "Все", "All")
}

pub fn startup_filter_registry(lang: Language) -> &'static str {
    t(lang, "Реестр", "Registry")
}

pub fn startup_filter_startmenu(lang: Language) -> &'static str {
    t(lang, "Меню Пуск", "Start Menu")
}

pub fn startup_filter_taskscheduler(lang: Language) -> &'static str {
    t(lang, "Планировщик", "Task Scheduler")
}

pub fn startup_add_btn(lang: Language) -> &'static str {
    t(lang, "Добавить программу...", "Add program...")
}

pub fn startup_add_btn_tip(lang: Language) -> &'static str {
    t(lang, "Добавить приложение в автозапуск Windows", "Add application to Windows startup")
}

pub fn startup_col_state(lang: Language) -> &'static str {
    t(lang, "Состояние", "State")
}

pub fn startup_col_name(lang: Language) -> &'static str {
    t(lang, "Имя", "Name")
}

pub fn startup_col_impact(lang: Language) -> &'static str {
    t(lang, "Влияние", "Impact")
}

pub fn startup_col_source(lang: Language) -> &'static str {
    t(lang, "Источник", "Source")
}

pub fn startup_col_command(lang: Language) -> &'static str {
    t(lang, "Команда / Расположение", "Command / Location")
}

pub fn startup_col_action(lang: Language) -> &'static str {
    t(lang, "Действие", "Action")
}

pub fn startup_status_on(lang: Language) -> &'static str {
    t(lang, "Вкл", "On")
}

pub fn startup_status_off(lang: Language) -> &'static str {
    t(lang, "Откл", "Off")
}

pub fn startup_impact_high(lang: Language) -> &'static str {
    t(lang, "Высокое", "High")
}

pub fn startup_impact_medium(lang: Language) -> &'static str {
    t(lang, "Среднее", "Medium")
}

pub fn startup_impact_low(lang: Language) -> &'static str {
    t(lang, "Низкое", "Low")
}

pub fn startup_impact_none(lang: Language) -> &'static str {
    t(lang, "Не измерено", "Not measured")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_from_label_and_translations() {
        for lang in [
            Language::Chinese,
            Language::English,
            Language::Russian,
            Language::French,
            Language::Spanish,
            Language::Japanese,
        ] {
            assert_eq!(Language::from_label(lang.label()), lang);
        }
        assert_eq!(Language::from_label("zh-CN"), Language::Chinese);
        assert_eq!(Language::from_label("fr-FR"), Language::French);
        assert_eq!(Language::from_label("es-ES"), Language::Spanish);
        assert_eq!(Language::from_label("ja-JP"), Language::Japanese);

        assert_eq!(tab_uninstaller(Language::Chinese), "程序 (Ctrl+1)");
        assert_eq!(tab_uninstaller(Language::French), "Programmes (Ctrl+1)");
        assert_eq!(tab_uninstaller(Language::Spanish), "Programas (Ctrl+1)");
        assert_eq!(tab_uninstaller(Language::Japanese), "プログラム (Ctrl+1)");

        assert_eq!(
            localize_runtime_str(Language::Japanese, "Планировщик заданий").as_ref(),
            "タスクスケジューラ"
        );
        assert_eq!(
            localize_runtime_str(Language::French, "Магазин Windows").as_ref(),
            "Windows Store"
        );
    }
}

