use std::process::Command;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use eframe::egui::{self, Color32, RichText, Vec2, Stroke};
use crate::app::PurgeCraftApp;
use crate::scanner::{
    self, InstalledApp, LeftoverTrace, TracedApp,
    scan_leftovers, add_startup_item, scan_startup_items, delete_startup_item, pick_file_dialog, save_traced_apps, save_known_apps,
};
use crate::types::{WizardPhase, format_size_lang, truncate_chars};

fn collect_batch_leftovers(batch: &[InstalledApp], all_apps: &[InstalledApp]) -> Vec<LeftoverTrace> {
    let batch_ids: std::collections::HashSet<&str> = batch.iter().map(|a| a.id.as_str()).collect();
    let other_apps: Vec<InstalledApp> = all_apps
        .iter()
        .filter(|a| !batch_ids.contains(a.id.as_str()))
        .cloned()
        .collect();
    let mut combined = Vec::new();
    for a in batch {
        combined.extend(scan_leftovers(a, &other_apps));
    }
    let mut seen = std::collections::HashSet::new();
    combined.retain(|t| seen.insert(t.path.to_lowercase()));
    combined
}

pub fn render_dialogs(app: &mut PurgeCraftApp, ctx: &egui::Context) {
    let lang = app.lang();

    // 0. Single Uninstall Confirmation Modal
    if app.uninstall_confirm_open {
        if let Some(target_app) = app.uninstall_target_app.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_uninstall_confirm",
                crate::i18n::t(lang, "Подтверждение деинсталляции", "Uninstall Confirmation"),
                egui::vec2(450.0, 175.0),
                egui::vec2(300.0, 140.0),
                |ui| {
                    ui.heading(crate::i18n::t(lang, "Деинсталляция программы", "Program Uninstallation"));
                    ui.add_space(8.0);
                    let confirm_msg = format!(
                        "{} «{}»?",
                        crate::i18n::t(lang, "Вы действительно хотите удалить программу", "Are you sure you want to uninstall"),
                        target_app.name
                    );
                    ui.label(confirm_msg);
                    ui.label(crate::i18n::t(
                        lang,
                        "После выполнения удаления PurgeCraft проверит систему на оставшиеся файлы, папки и записи реестра.",
                        "After uninstallation completes, PurgeCraft will scan the system for leftover files, folders, and registry keys."
                    ));
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(crate::i18n::t(lang, "Отмена", "Cancel")).min_size(Vec2::new(85.0, 26.0))).clicked() {
                                app.uninstall_confirm_open = false;
                                app.uninstall_target_app = None;
                            }
                            let uninst_btn = egui::Button::new(
                                RichText::new(crate::i18n::t(lang, "Деинсталлировать", "Uninstall")).strong().color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(37, 99, 235))
                            .min_size(Vec2::new(145.0, 26.0));

                            if ui.add(uninst_btn).clicked() {
                                app.uninstall_confirm_open = false;
                                app.uninstall_target_app = None;
                                let running = scanner::find_running_processes_for_app(&target_app);
                                if !running.is_empty() {
                                    app.running_processes = running;
                                    app.running_processes_target_app = Some(target_app);
                                    app.running_processes_modal_open = true;
                                } else {
                                    app.execute_uninstall(target_app);
                                }
                            }
                        });
                    });
                });
        }
    }

    // 0a. Running Processes Termination Modal
    if app.running_processes_modal_open {
        if let Some(target_app) = app.running_processes_target_app.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_running_procs",
                crate::i18n::t(lang, "Принудительно завершить запущенные процессы?", "Terminate Running Processes?"),
                egui::vec2(520.0, 320.0),
                egui::vec2(340.0, 220.0),
                |ui| {

                    ui.vertical(|ui| {
                        ui.heading(RichText::new(crate::i18n::t(lang, "Принудительно завершить запущенные процессы?", "Terminate Running Processes?")).strong());
                        ui.label(RichText::new(crate::i18n::t(lang, "Следующие процессы были обнаружены:", "The following active processes were detected:")).color(Color32::from_rgb(156, 163, 175)));
                    });

                    ui.add_space(8.0);

                    egui::Frame::none()
                        .fill(if app.dark_mode { Color32::from_rgb(24, 24, 27) } else { Color32::from_rgb(243, 244, 246) })
                        .rounding(4.0)
                        .stroke(Stroke::new(1.0_f32, if app.dark_mode { Color32::from_rgb(63, 63, 70) } else { Color32::from_rgb(229, 231, 235) }))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            let scroll_h = super::fill_scroll_height(ui, 95.0, 70.0);
                            egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                                for proc in &app.running_processes {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("[PID {}]", proc.pid)).monospace().color(Color32::from_rgb(245, 158, 11)));
                                        ui.label(RichText::new(&proc.name).strong());
                                        ui.add(egui::Label::new(RichText::new(format!("({})", truncate_chars(&proc.exe_path, 40))).color(Color32::GRAY)).truncate());
                                    });
                                }
                            });
                        });

                    ui.add_space(10.0);
                    ui.label(RichText::new(crate::i18n::t(
                        lang,
                        "Рекомендуется завершать процессы вручную (если это возможно) перед удалением программы, однако Мастер Удаления это может сделать принудительно.",
                        "It is recommended to close running apps before uninstalling, but the Removal Wizard can terminate them forcibly."
                    ))
                        .small()
                        .color(if app.dark_mode { Color32::from_rgb(209, 213, 219) } else { Color32::from_rgb(55, 65, 81) }));

                    ui.add_space(14.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui.button(RichText::new(crate::i18n::t(lang, "Завершить процессы", "Terminate processes")).strong().color(Color32::WHITE)).clicked() {
                            for proc in &app.running_processes {
                                let _ = scanner::terminate_process_by_pid(proc.pid);
                            }
                            app.running_processes_modal_open = false;
                            app.running_processes.clear();
                            app.running_processes_target_app = None;
                            app.execute_uninstall(target_app.clone());
                        }

                        if ui.button(crate::i18n::t(lang, "Пропустить", "Skip")).clicked() {
                            app.running_processes_modal_open = false;
                            app.running_processes.clear();
                            app.running_processes_target_app = None;
                            app.execute_uninstall(target_app);
                        }

                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            app.running_processes_modal_open = false;
                            app.running_processes.clear();
                            app.running_processes_target_app = None;
                        }
                    });
                });
        }
    }

    // 0d. Delayed Files Removal On Reboot Modal
    if app.delayed_removal_modal_open {
        super::show_confirm_window(
            ctx,
            "dlg_delayed_removal",
            crate::i18n::t(lang, "Некоторые файлы не удалены", "Some files could not be deleted"),
            egui::vec2(540.0, 320.0),
            egui::vec2(340.0, 220.0),
            |ui| {

                ui.vertical(|ui| {
                    ui.heading(RichText::new(crate::i18n::t(lang, "Некоторые файлы не удалены", "Some files could not be deleted")).strong());
                    ui.label(RichText::new(crate::i18n::t(
                        lang,
                        "Следующие файлы на данный момент используются системой и не могут быть удалены:",
                        "The following files are currently in use by the system and cannot be deleted:"
                    )).color(Color32::from_rgb(156, 163, 175)));
                });

                ui.add_space(8.0);

                egui::Frame::none()
                    .fill(if app.dark_mode { Color32::from_rgb(24, 24, 27) } else { Color32::from_rgb(243, 244, 246) })
                    .rounding(4.0)
                    .stroke(Stroke::new(1.0_f32, if app.dark_mode { Color32::from_rgb(63, 63, 70) } else { Color32::from_rgb(229, 231, 235) }))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        let scroll_h = super::fill_scroll_height(ui, 90.0, 70.0);
                        egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                            for file in &app.delayed_removal_files {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(RichText::new(file).monospace().color(if app.dark_mode { Color32::from_rgb(229, 231, 235) } else { Color32::from_rgb(31, 41, 55) })).truncate())
                                        .on_hover_text(file);
                                });
                            }
                        });
                    });

                ui.add_space(10.0);
                ui.label(RichText::new(crate::i18n::t(
                    lang,
                    "Эти файлы будут удалены автоматически при следующем запуске компьютера.",
                    "These files will be deleted automatically upon next system restart."
                ))
                    .small()
                    .strong()
                    .color(Color32::from_rgb(34, 197, 94)));

                ui.add_space(14.0);

                ui.horizontal(|ui| {
                    if ui.button(RichText::new(crate::i18n::t(lang, "Перезагрузить", "Restart")).strong().color(Color32::WHITE)).clicked() {
                        app.delayed_removal_modal_open = false;
                        app.delayed_removal_files.clear();
                        let mut cmd = Command::new("shutdown");
                        #[cfg(windows)]
                        cmd.creation_flags(scanner::CREATE_NO_WINDOW);
                        let _ = cmd.args(["/r", "/t", "5"]).spawn();
                    }

                    if ui.button(crate::i18n::t(lang, "Позже", "Later")).clicked() {
                        app.delayed_removal_modal_open = false;
                        app.delayed_removal_files.clear();
                    }
                });
            });
    }

    // 0b. Waiting for Native Uninstaller Completion Modal
    if app.uninstall_waiting_open {
        if let Some(target_app) = app.uninstall_waiting_app.clone() {
            super::show_confirm_window(
                ctx,
                "single_uninstall_progress_dialog",
                format!("{}: {}", crate::i18n::t(lang, "Деинсталляция", "Uninstallation"), target_app.name),
                egui::vec2(480.0, 200.0),
                egui::vec2(320.0, 160.0),
                |ui| {
                    ui.heading(RichText::new(crate::i18n::t(lang, "Выполняется штатная деинсталляция...", "Standard uninstaller in progress...")).color(Color32::from_rgb(96, 165, 250)));
                    ui.add_space(8.0);
                    ui.label(crate::i18n::t(lang, "Запущен штатный деинсталлятор программы.", "Standard program uninstaller has been launched."));
                    ui.label(crate::i18n::t(lang, "Пожалуйста, завершите процесс удаления в окне программы.", "Please complete the uninstallation in the program's window."));
                    ui.label(crate::i18n::t(lang, "Как только процесс завершится, PurgeCraft автоматически запустит поиск оставшихся следов.", "Once the process finishes, PurgeCraft will automatically scan for leftover traces."));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::t(lang, "Ожидание закрытия деинсталлятора...", "Waiting for uninstaller to exit..."));
                    });
                    ui.add_space(12.0);
                    if ui.button(RichText::new(crate::i18n::t(lang, "Перейти к поиску остатков", "Proceed to leftover scan")).strong()).clicked() {
                        app.uninstall_waiting_open = false;
                        app.uninstall_child = None;
                        app.start_wizard_scan(target_app);
                    }
                });
        }
    }

    // 1. Single Force Removal Confirmation
    if app.force_confirm_open {
        if let Some(target_app) = app.force_confirm_app.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_force_confirm",
                crate::i18n::t(lang, "Принудительное удаление программы", "Force Program Removal"),
                egui::vec2(450.0, 180.0),
                egui::vec2(300.0, 145.0),
                |ui| {
                    ui.label(RichText::new(crate::i18n::t(lang, "Внимание!", "Warning!")).color(Color32::from_rgb(239, 68, 68)).heading());
                    ui.add_space(8.0);
                    ui.label(format!("{} «{}»?", crate::i18n::t(lang, "Вы действительно хотите принудительно удалить", "Are you sure you want to forcibly remove"), target_app.name));
                    ui.label(crate::i18n::t(
                        lang,
                        "Штатный деинсталлятор запускаться не будет. Система напрямую выполнит поиск и зачистку всех связанных записей реестра и папок установки.",
                        "Standard uninstaller will not be launched. The system will directly scan and clean all associated registry entries and install directories."
                    ));
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(crate::i18n::t(lang, "Отмена", "Cancel")).min_size(Vec2::new(85.0, 26.0))).clicked() {
                                app.force_confirm_open = false;
                                app.force_confirm_app = None;
                            }
                            let btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Начать удаление", "Start Removal")).strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(220, 38, 38))
                                .min_size(Vec2::new(135.0, 26.0));
                            if ui.add(btn).clicked() {
                                app.force_confirm_open = false;
                                app.force_confirm_app = None;
                                app.start_wizard_scan(target_app);
                            }
                        });
                    });
                });
        }
    }

    // 1b. Remove Registry Entry Confirmation Modal
    if app.remove_entry_confirm_open {
        if let Some(target_app) = app.remove_entry_confirm_app.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_remove_entry_confirm",
                crate::i18n::t(lang, "Удаление записи из реестра", "Remove Registry Entry"),
                egui::vec2(450.0, 185.0),
                egui::vec2(300.0, 145.0),
                |ui| {
                    ui.label(RichText::new(crate::i18n::t(lang, "Удалить запись из списка?", "Remove entry from list?")).heading());
                    ui.add_space(8.0);
                    ui.label(format!("{} «{}»?", crate::i18n::t(lang, "Вы действительно хотите удалить запись", "Are you sure you want to remove entry"), target_app.name));
                    ui.label(crate::i18n::t(
                        lang,
                        "Штатный деинсталлятор запускаться не будет, а файлы программы не будут затронуты. Это действие удаляет только запись из реестра Windows (полезно для уже удаленных вручную программ).",
                        "The standard uninstaller will not run and program files will remain untouched. This action only removes the entry from the Windows registry (useful for manually deleted apps)."
                    ));
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(crate::i18n::t(lang, "Отмена", "Cancel")).min_size(Vec2::new(85.0, 26.0))).clicked() {
                                app.remove_entry_confirm_open = false;
                                app.remove_entry_confirm_app = None;
                            }
                            let btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Удалить запись", "Remove Entry")).strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(220, 38, 38))
                                .min_size(Vec2::new(135.0, 26.0));
                            if ui.add(btn).clicked() {
                                app.remove_entry_confirm_open = false;
                                app.remove_entry_confirm_app = None;
                                app.remove_registry_entry(&target_app);
                            }
                        });
                    });
                });
        }
    }

    // 2. Batch Uninstall Queue Modal
    if app.batch_queue_open {
        let total = app.batch_queue_apps.len();
        let curr = app.batch_queue_idx;

        super::show_confirm_window(
            ctx,
            "batch_uninstall_queue_dialog",
            format!("{} ({}/{})", crate::i18n::t(lang, "Очередь пакетной деинсталляции", "Batch Uninstall Queue"), (curr + 1).min(total), total),
            egui::vec2(540.0, 350.0),
            egui::vec2(340.0, 220.0),
            |ui| {
                ui.heading(crate::i18n::t(lang, "Процесс пакетного удаления программ", "Batch Program Uninstallation Process"));
                ui.add_space(4.0);
                ui.label(crate::i18n::t(lang, "Программы удаляются по очереди для исключения конфликтов деинсталляторов.", "Programs are uninstalled sequentially to avoid uninstaller conflicts."));
                ui.separator();

                let scroll_h = super::fill_scroll_height(ui, 60.0, 90.0);
                egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                    for (i, a) in app.batch_queue_apps.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let raw_st = &app.batch_queue_statuses[i];
                            let (label_st, color) = match raw_st.as_str() {
                                "Выполняется..." => (crate::i18n::t(lang, "Выполняется...", "In progress..."), Color32::from_rgb(56, 189, 248)),
                                "Завершено" => (crate::i18n::t(lang, "Завершено", "Completed"), Color32::from_rgb(34, 197, 94)),
                                "Пропущено" => (crate::i18n::t(lang, "Пропущено", "Skipped"), Color32::from_rgb(148, 163, 184)),
                                _ => (crate::i18n::t(lang, "Ожидает", "Pending"), Color32::from_rgb(100, 116, 139)),
                            };
                            ui.label(RichText::new(format!("[{}]", label_st)).color(color).strong());
                            ui.label(RichText::new(&a.name).strong());
                            ui.label(format!("({})", format_size_lang(a.size_bytes, lang)));
                        });
                    }
                });

                ui.separator();
                ui.add_space(8.0);

                if curr < total {
                    let app_name = app.batch_queue_apps[curr].name.clone();
                    ui.label(format!("{}: «{}»", crate::i18n::t(lang, "Текущая", "Current"), app_name));
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::t(lang, "Следующая программа", "Next program")).clicked() {
                            app.batch_queue_child = None;
                            app.batch_queue_statuses[curr] = "Завершено".to_string();
                            app.batch_queue_idx += 1;
                            app.launch_current_batch_app();
                        }
                        if ui.button(crate::i18n::t(lang, "Пропустить", "Skip")).clicked() {
                            app.batch_queue_child = None;
                            app.batch_queue_statuses[curr] = "Пропущено".to_string();
                            app.batch_queue_idx += 1;
                            app.launch_current_batch_app();
                        }
                        if ui.button(crate::i18n::t(lang, "Прервать очередь", "Abort queue")).clicked() {
                            app.batch_queue_child = None;
                            app.batch_queue_open = false;
                        }
                    });
                } else {
                    ui.label(RichText::new(crate::i18n::t(lang, "Все программы из очереди обработаны!", "All queue programs have been processed!")).color(Color32::from_rgb(34, 197, 94)).strong());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::t(lang, "Запустить поиск остатков для всех", "Scan leftovers for all")).clicked() {
                            app.wizard_traces = collect_batch_leftovers(&app.batch_queue_apps, &app.apps);
                            app.wizard_app_title = format!("{} {} {}", crate::i18n::t(lang, "Пакет из", "Batch of"), app.batch_queue_apps.len(), crate::i18n::t(lang, "программ", "programs"));
                            app.wizard_target_app = None;
                            app.wizard_extra_apps = app.batch_queue_apps.clone();
                            app.wizard_phase = WizardPhase::Review;
                            app.wizard_report = None;
                            app.wizard_last_backup_dir = None;
                            app.wizard_xml_status = None;
                            app.batch_queue_open = false;
                            app.wizard_open = true;
                        }
                        if ui.button(crate::i18n::t(lang, "Закрыть", "Close")).clicked() {
                            app.batch_queue_open = false;
                            app.batch_selected.clear();
                            app.refresh_data();
                        }
                    });
                }
            });
    }

    // 3. Batch Force Removal Confirmation Modal
    if app.batch_force_open {
        let count = app.batch_force_apps.len();
        super::show_confirm_window(
            ctx,
            "batch_force_modal",
            format!("{} ({} {})", crate::i18n::t(lang, "Пакетное принудительное удаление", "Batch Force Removal"), count, crate::i18n::t(lang, "программ", "programs")),
            egui::vec2(480.0, 190.0),
            egui::vec2(320.0, 150.0),
            |ui| {
                ui.label(RichText::new(crate::i18n::t(lang, "Внимание! Пакетная зачистка следов", "Warning! Batch leftover purge")).color(Color32::from_rgb(239, 68, 68)).heading());
                ui.add_space(8.0);
                ui.label(format!("{} {} {}", crate::i18n::t(lang, "Вы выбрали", "You selected"), count, crate::i18n::t(lang, "программ для одновременного принудительного удаления.", "programs for concurrent force removal.")));
                ui.label(crate::i18n::t(
                    lang,
                    "Система соберет все следы (реестр, папки, пакеты) воедино и полностью удалит их без запуска штатных деинсталляторов.",
                    "The system will aggregate all traces (registry, folders, packages) and completely remove them without running standard uninstallers."
                ));
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(crate::i18n::t(lang, "Отмена", "Cancel")).min_size(Vec2::new(85.0, 26.0))).clicked() {
                            app.batch_force_open = false;
                        }
                        let btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Собрать остатки и удалить", "Collect leftovers and delete")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(220, 38, 38))
                            .min_size(Vec2::new(195.0, 26.0));
                        if ui.add(btn).clicked() {
                            app.wizard_traces = collect_batch_leftovers(&app.batch_force_apps, &app.apps);
                            app.wizard_app_title = format!("{} {} {}", crate::i18n::t(lang, "Пакет из", "Batch of"), count, crate::i18n::t(lang, "программ", "programs"));
                            app.wizard_target_app = None;
                            app.wizard_extra_apps = app.batch_force_apps.clone();
                            app.wizard_phase = WizardPhase::Review;
                            app.wizard_report = None;
                            app.wizard_last_backup_dir = None;
                            app.wizard_xml_status = None;
                            app.batch_force_open = false;
                            app.wizard_open = true;
                        }
                    });
                });
            });
    }

    // 5. Add Startup Item Modal
    if app.add_startup_modal_open {
        super::show_confirm_window(
            ctx,
            "dlg_add_startup",
            crate::i18n::t(lang, "Добавить программу в автозапуск", "Add program to startup"),
            egui::vec2(460.0, 290.0),
            egui::vec2(320.0, 220.0),
            |ui| {
                ui.heading(crate::i18n::t(lang, "Новая запись автозагрузки", "New Startup Entry"));
                ui.add_space(8.0);

                ui.label(crate::i18n::t(lang, "Имя программы:", "Program Name:"));
                ui.text_edit_singleline(&mut app.new_startup_name);

                ui.add_space(6.0);
                ui.label(crate::i18n::t(lang, "Путь к исполняемому файлу (.exe):", "Executable Path (.exe):"));
                ui.horizontal(|ui| {
                    let path_w = (ui.available_width() - 105.0).max(140.0);
                    ui.add(egui::TextEdit::singleline(&mut app.new_startup_path).desired_width(path_w));
                    if ui.button(crate::i18n::t(lang, "Обзор...", "Browse...")).clicked() {
                        if let Some(p) = pick_file_dialog(crate::i18n::t(lang, "Исполняемые файлы", "Executables"), "*.exe") {
                            if app.new_startup_name.is_empty() {
                                if let Some(stem) = std::path::Path::new(&p).file_stem() {
                                    app.new_startup_name = stem.to_string_lossy().to_string();
                                }
                            }
                            app.new_startup_path = p;
                        }
                    }
                });

                ui.add_space(6.0);
                ui.label(crate::i18n::t(lang, "Аргументы запуска (необязательно):", "Launch Arguments (optional):"));
                ui.text_edit_singleline(&mut app.new_startup_args);

                ui.add_space(8.0);
                ui.checkbox(&mut app.new_startup_hklm, crate::i18n::t(lang, "Для всех пользователей (HKLM - требует прав администратора)", "For all users (HKLM - requires admin rights)"));

                if let Some(err) = &app.new_startup_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).color(Color32::from_rgb(239, 68, 68)));
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(crate::i18n::t(lang, "Отмена", "Cancel")).min_size(Vec2::new(85.0, 26.0))).clicked() {
                            app.add_startup_modal_open = false;
                        }
                        let add_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Добавить", "Add")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(37, 99, 235))
                            .min_size(Vec2::new(95.0, 26.0));
                        if ui.add(add_btn).clicked() {
                            if app.new_startup_name.trim().is_empty() {
                                app.new_startup_error = Some(crate::i18n::t(lang, "Укажите имя программы", "Specify program name").to_string());
                            } else if app.new_startup_path.trim().is_empty() {
                                app.new_startup_error = Some(crate::i18n::t(lang, "Укажите путь к исполняемому файлу", "Specify executable path").to_string());
                            } else if add_startup_item(&app.new_startup_name, &app.new_startup_path, &app.new_startup_args, app.new_startup_hklm) {
                                app.startup_items = scan_startup_items();
                                app.status_msg = format!("{} «{}» {}", crate::i18n::t(lang, "Программа", "Program"), app.new_startup_name, crate::i18n::t(lang, "добавлена в автозапуск.", "added to startup."));
                                app.add_startup_modal_open = false;
                            } else {
                                app.new_startup_error = Some(crate::i18n::t(lang, "Ошибка добавления в реестр. Возможно, требуются права администратора.", "Failed to add to registry. Admin privileges may be required.").to_string());
                            }
                        }
                    });
                });
            });
    }

    // 6. Ask Before Wizard Scan (wizard_auto_start == "ask")
    if app.wizard_ask_open {
        if let Some(target_app) = app.wizard_ask_app.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_wizard_ask",
                crate::i18n::t(lang, "Поиск оставшихся следов", "Leftovers Scan"),
                egui::vec2(440.0, 170.0),
                egui::vec2(300.0, 140.0),
                |ui| {
                    ui.heading(crate::i18n::t(lang, "Штатный деинсталлятор завершен", "Standard uninstaller finished"));
                    ui.add_space(6.0);
                    ui.label(format!(
                        "{} «{}»?",
                        crate::i18n::t(lang, "Запустить Мастер удаления остатков для", "Launch Removal Wizard to scan leftovers for"),
                        target_app.name
                    ));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::i18n::t(lang, "Нет", "No")).clicked() {
                                app.wizard_ask_open = false;
                                app.wizard_ask_app = None;
                                app.refresh_data();
                            }
                            let yes_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Сканировать остатки", "Scan leftovers")).strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(37, 99, 235));
                            if ui.add(yes_btn).clicked() {
                                app.wizard_ask_open = false;
                                app.wizard_ask_app = None;
                                app.start_wizard_scan(target_app);
                            }
                        });
                    });
                },
            );
        }
    }

    // 7. Recently Installed Apps Popup (popup_recent == true)
    if app.recent_popup_open {
        let recent_apps: Vec<InstalledApp> = app.apps.iter().filter(|a| a.is_new).cloned().collect();
        if recent_apps.is_empty() {
            app.recent_popup_open = false;
        } else {
            super::show_confirm_window(
                ctx,
                "dlg_recent_popup",
                crate::i18n::t(lang, "Недавно установленные программы", "Recently Installed Programs"),
                egui::vec2(480.0, 290.0),
                egui::vec2(320.0, 200.0),
                |ui| {
                    ui.heading(crate::i18n::t(lang, "Обнаружены новые программы", "New Programs Detected"));
                    ui.add_space(4.0);
                    ui.label(crate::i18n::t(
                        lang,
                        "Следующие приложения появились со времени последнего запуска:",
                        "The following applications were installed since the last launch:",
                    ));
                    ui.add_space(6.0);
                    let scroll_h = super::fill_scroll_height(ui, 44.0, 90.0);
                    egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                        for a in &recent_apps {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&a.name).strong().color(Color32::from_rgb(234, 179, 8)));
                                if !a.publisher.is_empty() {
                                    ui.label(RichText::new(format!("({})", a.publisher)).small().color(Color32::GRAY));
                                }
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::i18n::t(lang, "Закрыть", "Close")).clicked() {
                                app.recent_popup_open = false;
                            }
                            if ui.button(crate::i18n::t(lang, "Снять отметку «Новое»", "Dismiss \"New\" marks")).clicked() {
                                save_known_apps(&app.apps);
                                for a in &mut app.apps {
                                    a.is_new = false;
                                }
                                app.bump_apps_generation();
                                app.new_apps_count = 0;
                                app.recent_popup_open = false;
                            }
                        });
                    });
                },
            );
        }
    }

    // 8. S18/S19 Related / Dependent Packages Prompt
    if app.related_apps_open {
        if let Some(primary) = app.related_apps_primary.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_related_apps",
                crate::i18n::t(lang, "Обнаружены связанные компоненты", "Related Components Detected"),
                egui::vec2(520.0, 310.0),
                egui::vec2(340.0, 210.0),
                |ui| {
                    ui.heading(crate::i18n::t(lang, "Связанные и зависимые программы", "Related and Dependent Programs"));
                    ui.add_space(6.0);
                    ui.label(format!(
                        "{} «{}» {}:",
                        crate::i18n::t(lang, "Помимо", "Alongside"),
                        primary.name,
                        crate::i18n::t(lang, "найдены связанные пакеты в системе", "related packages were found on this system")
                    ));
                    ui.add_space(6.0);
                    let scroll_h = super::fill_scroll_height(ui, 48.0, 80.0);
                    egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                        for rel in &app.related_apps_matches {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&rel.name).strong());
                                ui.label(RichText::new(format!("({})", format_size_lang(rel.size_bytes, lang))).small().color(Color32::GRAY));
                            });
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        let all_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Удалить все пакетом", "Uninstall all as batch")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(37, 99, 235));
                        if ui.add(all_btn).clicked() {
                            app.batch_selected.clear();
                            app.batch_selected.insert(primary.id.clone());
                            for rel in &app.related_apps_matches {
                                app.batch_selected.insert(rel.id.clone());
                            }
                            app.related_apps_open = false;
                            app.related_apps_primary = None;
                            app.related_apps_matches.clear();
                            app.start_batch_uninstall();
                        }
                        if ui.button(crate::i18n::t(lang, "Только выбранную", "Selected only")).clicked() {
                            app.related_apps_open = false;
                            app.related_apps_primary = None;
                            app.related_apps_matches.clear();
                            app.confirm_uninstall_direct(primary);
                        }
                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            app.related_apps_open = false;
                            app.related_apps_primary = None;
                            app.related_apps_matches.clear();
                        }
                    });
                },
            );
        }
    }

    // 9. S15/S16 Post-Tracking Binding (Multiple Uninstall Entries or Custom Name)
    if app.tracker_post_open {
        super::show_confirm_window(
            ctx,
            "dlg_tracker_post",
            crate::i18n::t(lang, "Привязка следов установки", "Bind Installation Traces"),
            egui::vec2(520.0, 320.0),
            egui::vec2(340.0, 220.0),
            |ui| {
                if !app.tracker_post_candidates.is_empty() {
                    ui.heading(crate::i18n::t(lang, "Обнаружено несколько новых программ", "Multiple New Entries Detected"));
                    ui.add_space(4.0);
                    ui.label(crate::i18n::t(
                        lang,
                        "Выберите основную программу для привязки зафиксированных следов или задайте собственное имя:",
                        "Select the primary program to bind captured traces to, or specify a custom entry name:",
                    ));
                    ui.add_space(6.0);
                    let scroll_h = super::fill_scroll_height(ui, 82.0, 80.0);
                    egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                        for (idx, cand) in app.tracker_post_candidates.iter().enumerate() {
                            let is_sel = !app.tracker_post_use_custom && app.tracker_post_selected_idx == idx;
                            if ui.radio(is_sel, format!("{} ({})", cand.name, cand.publisher)).clicked() {
                                app.tracker_post_use_custom = false;
                                app.tracker_post_selected_idx = idx;
                            }
                        }
                        if ui.radio(app.tracker_post_use_custom, crate::i18n::t(lang, "Создать отдельную запись:", "Create custom entry:")).clicked() {
                            app.tracker_post_use_custom = true;
                        }
                    });
                } else {
                    ui.heading(crate::i18n::t(lang, "Запись в Uninstall не обнаружена", "No Uninstall Entry Found"));
                    ui.add_space(4.0);
                    ui.label(crate::i18n::t(
                        lang,
                        "Инсталлятор не создал стандартной записи в реестре. Сохраните следы под пользовательским именем:",
                        "The installer did not create a standard registry entry. Save traces under a custom name:",
                    ));
                    app.tracker_post_use_custom = true;
                }

                if app.tracker_post_use_custom {
                    ui.add_space(6.0);
                    ui.add(egui::TextEdit::singleline(&mut app.tracker_post_custom_name).desired_width(ui.available_width()));
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            app.tracker_post_open = false;
                        }
                        let save_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Сохранить привязку", "Save Binding")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(37, 99, 235));
                        if ui.add(save_btn).clicked() {
                            let (id, name) = if !app.tracker_post_use_custom {
                                if let Some(cand) = app.tracker_post_candidates.get(app.tracker_post_selected_idx) {
                                    (cand.id.clone(), cand.name.clone())
                                } else {
                                    (format!("traced_{}", app.tracker_traces.len()), app.tracker_app_name.clone())
                                }
                            } else {
                                let cname = app.tracker_post_custom_name.trim().to_string();
                                let final_name = if cname.is_empty() { app.tracker_app_name.clone() } else { cname };
                                (format!("traced_{}_{}", final_name, app.tracker_traces.len()), final_name)
                            };
                            let traced = TracedApp {
                                id,
                                name: name.clone(),
                                install_date: chrono::Local::now().format("%Y-%m-%d").to_string(),
                                installer_path: app.tracker_installer_path.clone(),
                                traces: app.tracker_traces.clone(),
                            };
                            app.traced_apps.retain(|t| t.id != traced.id && !t.name.eq_ignore_ascii_case(&traced.name));
                            app.traced_apps.push(traced);
                            save_traced_apps(&app.traced_apps);
                            app.status_msg = format!(
                                "{} «{}» ({} {})",
                                crate::i18n::t(lang, "Сохранены следы для", "Saved traces for"),
                                name,
                                app.tracker_traces.len(),
                                crate::i18n::t(lang, "элементов", "items")
                            );
                            app.tracker_post_open = false;
                            app.refresh_data();
                        }
                    });
                });
            },
        );
    }

    // 10. S17 Built-in XML Viewer Modal
    if app.xml_viewer_open {
        let is_detached = app.detached_modals.contains("modal_xml_viewer");
        let mut should_close = false;
        let outcome = super::show_detachable_window(
            ctx,
            "modal_xml_viewer",
            format!("{}: {}", crate::i18n::t(lang, "Просмотрщик XML", "XML Viewer"), app.xml_viewer_title),
            None,
            egui::vec2(660.0, 440.0),
            egui::vec2(380.0, 260.0),
            true,
            is_detached,
            app.dark_mode,
            lang,
            |ui, active_ctx| {
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::t(lang, "Копировать в буфер", "Copy to Clipboard")).clicked() {
                        active_ctx.copy_text(app.xml_viewer_content.clone());
                        app.xml_viewer_copied = true;
                    }
                    if ui.button(crate::i18n::t(lang, "Сохранить XML...", "Save XML...")).clicked() {
                        let safe_name: String = app.xml_viewer_title.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
                        let default_name = format!("{}.xml", if safe_name.is_empty() { "traces" } else { &safe_name });
                        if let Some(save_path) = rfd::FileDialog::new()
                            .set_file_name(&default_name)
                            .add_filter("XML", &["xml"])
                            .save_file()
                        {
                            let _ = std::fs::write(&save_path, &app.xml_viewer_content);
                        }
                    }
                    if app.xml_viewer_copied {
                        ui.label(RichText::new(crate::i18n::t(lang, "Скопировано", "Copied")).small().color(Color32::from_rgb(34, 197, 94)));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(crate::i18n::t(lang, "Закрыть", "Close")).clicked() {
                            should_close = true;
                        }
                    });
                });
                ui.add_space(6.0);
                let scroll_h = super::fill_scroll_height(ui, 12.0, 120.0);
                egui::ScrollArea::both().max_height(scroll_h).auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut app.xml_viewer_content.as_str())
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY),
                    );
                });
            },
        );
        if should_close {
            app.xml_viewer_open = false;
        }
        super::sync_detachable_state("modal_xml_viewer", &mut app.detached_modals, &mut app.xml_viewer_open, outcome);
    }

    // 11. Control Panel Self-Uninstall Dialog (--uninstall)
    if app.self_uninstall_open {
        super::show_confirm_window(
            ctx,
            "dlg_self_uninstall",
            crate::i18n::t(lang, "Удаление интеграции PurgeCraft", "Remove PurgeCraft Integration"),
            egui::vec2(460.0, 185.0),
            egui::vec2(300.0, 145.0),
            |ui| {
                ui.heading(crate::i18n::t(lang, "Удалить регистрацию PurgeCraft из системы?", "Remove PurgeCraft system registration?"));
                ui.add_space(6.0);
                ui.label(crate::i18n::t(
                    lang,
                    "Будут удалены запись из Панели управления, задача планировщика UAC и пункты контекстного меню Проводника.",
                    "This removes the Control Panel entry, UAC Task Scheduler task, and Explorer context menu entries.",
                ));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            app.self_uninstall_open = false;
                        }
                        let btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Удалить интеграцию", "Remove integration")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(220, 38, 38));
                        if ui.add(btn).clicked() {
                            crate::settings::apply_control_panel_icon(false);
                            crate::settings::apply_skip_uac_task(false);
                            crate::settings::apply_explorer_context_menu(false, &app.settings.language);
                            app.settings.show_in_control_panel = false;
                            app.settings.skip_uac_task = false;
                            app.settings.explorer_context_menu = false;
                            crate::settings::save_settings(&app.settings);
                            app.self_uninstall_open = false;
                            app.status_msg = crate::i18n::t(lang, "Системная интеграция PurgeCraft удалена.", "PurgeCraft system integration removed.").to_string();
                        }
                    });
                });
            },
        );
    }

    // 12. Startup Entry Delete Confirmation
    if app.startup_delete_confirm_open {
        if let Some(target_item) = app.startup_delete_target.clone() {
            super::show_confirm_window(
                ctx,
                "dlg_startup_delete_confirm",
                crate::i18n::t(lang, "Удаление записи автозагрузки", "Delete Startup Entry"),
                egui::vec2(450.0, 180.0),
                egui::vec2(300.0, 145.0),
                |ui| {
                    ui.heading(crate::i18n::t(lang, "Удалить программу из автозагрузки?", "Remove program from startup?"));
                    ui.add_space(6.0);
                    ui.label(format!(
                        "{} «{}»?",
                        crate::i18n::t(lang, "Вы действительно хотите удалить запись", "Are you sure you want to delete"),
                        target_item.name
                    ));
                    ui.label(
                        RichText::new(truncate_chars(&target_item.command, 64))
                            .small()
                            .monospace()
                            .color(Color32::GRAY),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                                app.startup_delete_confirm_open = false;
                                app.startup_delete_target = None;
                            }
                            let del_btn = egui::Button::new(
                                RichText::new(crate::i18n::t(lang, "Удалить", "Delete"))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(220, 38, 38));
                            if ui.add(del_btn).clicked() {
                                if delete_startup_item(&target_item) {
                                    app.startup_items.retain(|i| i.id != target_item.id);
                                    app.status_msg = format!(
                                        "{} «{}».",
                                        crate::i18n::t(lang, "Запись автозагрузки успешно удалена:", "Startup entry successfully deleted:"),
                                        target_item.name
                                    );
                                } else {
                                    app.status_msg = format!(
                                        "{} «{}».",
                                        crate::i18n::t(lang, "Не удалось удалить запись", "Failed to delete entry"),
                                        target_item.name
                                    );
                                }
                                app.startup_delete_confirm_open = false;
                                app.startup_delete_target = None;
                            }
                        });
                    });
                },
            );
        }
    }
}
