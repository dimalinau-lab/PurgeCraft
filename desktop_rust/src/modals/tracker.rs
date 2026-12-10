use eframe::egui::{self, Color32, RichText, Vec2, Stroke};
use crate::app::PurgeCraftApp;
use crate::types::{TrackerStep, truncate_chars};
use crate::scanner::{
    self, take_system_snapshot, diff_system_snapshot, save_traced_apps,
    pick_file_dialog, generate_traces_xml, scan_win32_apps, InstalledApp, SystemSnapshot, TracedApp,
};

fn find_new_uninstall_entries(before: &SystemSnapshot) -> Vec<InstalledApp> {
    scan_win32_apps()
        .into_iter()
        .filter(|a| {
            let leaf = a.registry_path.rsplit('\\').next().unwrap_or("");
            if leaf.is_empty() {
                return false;
            }
            if a.registry_path.starts_with("HKCU") {
                !before.uninstall_keys_hkcu.contains(leaf)
            } else {
                !before.uninstall_keys_hklm.contains(leaf)
            }
        })
        .collect()
}

pub fn render_tracker_modal(app: &mut PurgeCraftApp, ctx: &egui::Context) {
    if !app.tracker_modal_open {
        return;
    }

    let lang = app.lang();
    let is_detached = app.detached_modals.contains("modal_tracker");
    let mut should_close = false;

    let outcome = super::show_detachable_window(
        ctx,
        "modal_tracker",
        crate::i18n::t(lang, "Установить и следить за программой", "Install and Track Program"),
        None,
        egui::vec2(580.0, 390.0),
        egui::vec2(360.0, 240.0),
        true,
        is_detached,
        app.dark_mode,
        lang,
        |ui, _active_ctx| {
            match app.tracker_step {
                TrackerStep::SelectInstaller => {
                    ui.heading(crate::i18n::t(lang, "Установка программы с отслеживанием", "Program Installation with Tracking"));
                    ui.add_space(6.0);
                    ui.label(crate::i18n::t(
                        lang,
                        "PurgeCraft зафиксирует снимок реестра и файловой системы до установки, запустит инсталлятор, а затем определит все добавленные ключи, ветки и папки. Это гарантирует 100% чистое удаление в будущем.",
                        "PurgeCraft will take a snapshot of the registry and filesystem before installation, run the installer, and then record all added keys, entries, and folders. This ensures 100% clean uninstallation in the future."
                    ));
                    ui.add_space(12.0);

                    ui.label(crate::i18n::t(lang, "Путь к инсталлятору (.exe, .msi):", "Path to installer (.exe, .msi):"));
                    ui.horizontal(|ui| {
                        let input_w = (ui.available_width() - 105.0).max(140.0);
                        ui.add(egui::TextEdit::singleline(&mut app.tracker_installer_path).desired_width(input_w));
                        if ui.button(crate::i18n::t(lang, "Обзор...", "Browse...")).clicked() {
                            let filter_name = crate::i18n::t(lang, "Инсталляторы", "Installers");
                            if let Some(p) = pick_file_dialog(filter_name, "*.exe;*.msi") {
                                if app.tracker_app_name.is_empty() {
                                    if let Some(stem) = std::path::Path::new(&p).file_stem() {
                                        app.tracker_app_name = stem.to_string_lossy().to_string();
                                    }
                                }
                                app.tracker_installer_path = p;
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(crate::i18n::t(lang, "Название программы:", "Application name:"));
                    ui.add(egui::TextEdit::singleline(&mut app.tracker_app_name).desired_width(ui.available_width().max(150.0)));

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            should_close = true;
                        }
                        let can_start = !app.tracker_installer_path.trim().is_empty() && std::path::Path::new(&app.tracker_installer_path).exists();
                        let start_label = crate::i18n::t(lang, "Начать снимок и запустить установку", "Begin snapshot & run installer");
                        if ui.add_enabled(can_start, egui::Button::new(RichText::new(start_label).strong().color(Color32::WHITE))).clicked() {
                            let snap = take_system_snapshot();
                            app.tracker_snapshot_before = Some(snap);
                            app.tracker_live_log.clear();
                            app.tracker_process_finished = false;
                            match scanner::spawn_install_tracker(app.tracker_installer_path.clone()) {
                                Ok((rx, stop_tx, child)) => {
                                    app.tracker_rx = Some(rx);
                                    app.tracker_stop_tx = Some(stop_tx);
                                    app.tracker_child = Some(child);
                                    app.tracker_step = TrackerStep::Installing;
                                }
                                Err(e) => {
                                    app.status_msg = format!("{}: {}", crate::i18n::t(lang, "Ошибка запуска", "Launch error"), e);
                                }
                            }
                        }
                    });
                }
                TrackerStep::Installing => {
                    let mut finish_tracking = false;
                    let mut abort_tracking = false;

                    ui.heading(RichText::new(crate::i18n::t(lang, "Установить и следить за программой", "Install and Track Program")).size(15.0).strong());
                    ui.add_space(6.0);
                    ui.label(RichText::new(crate::i18n::t(lang, "Прогресс установки:", "Installation progress:")).strong().size(12.5));
                    ui.add_space(4.0);

                    // Dark Terminal Log Box (virtualized row rendering so 10,000+ entries scroll smoothly)
                    let log_bg = if app.dark_mode { Color32::from_rgb(15, 17, 23) } else { Color32::from_rgb(15, 23, 42) };
                    let border_color = if app.dark_mode { Color32::from_rgb(60, 64, 75) } else { Color32::from_rgb(51, 65, 85) };

                    egui::Frame::none()
                        .fill(log_bg)
                        .stroke(Stroke::new(1.0_f32, border_color))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            let panel_w = (ui.available_width()).max(220.0);
                            let log_box_h = super::fill_scroll_height(ui, 44.0, 96.0);
                            ui.set_width(panel_w);
                            ui.set_height(log_box_h);

                            let row_height = 18.0;
                            let total_rows = app.tracker_live_log.len();
                            egui::ScrollArea::vertical()
                                .id_salt("tracker_live_log_scroll")
                                .stick_to_bottom(true)
                                .auto_shrink([false, false])
                                .max_height((log_box_h - 4.0).max(80.0))
                                .show_rows(ui, row_height, total_rows, |ui, row_range| {
                                    ui.style_mut().interaction.selectable_labels = false;
                                    let row_w = ui.available_width().max(200.0);
                                    for idx in row_range {
                                        if let Some(entry) = app.tracker_live_log.get(idx) {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(row_w, row_height),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(64.0, row_height),
                                                        egui::Layout::left_to_right(egui::Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(&entry.time)
                                                                    .monospace()
                                                                    .size(11.5)
                                                                    .color(Color32::from_rgb(203, 213, 225)),
                                                            );
                                                        },
                                                    );

                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(112.0, row_height),
                                                        egui::Layout::left_to_right(egui::Align::Center),
                                                        |ui| {
                                                            if !entry.action.is_empty() {
                                                                let act_color = match entry.action.as_str() {
                                                                    "Создана папка" | "Folder Created" => Color32::from_rgb(234, 179, 8),
                                                                    "Создан ключ реестра" | "Запись реестра" | "Registry Key Created" | "Registry Entry" => Color32::from_rgb(168, 85, 247),
                                                                    _ => Color32::from_rgb(56, 189, 248),
                                                                };
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(crate::i18n::localize_runtime_str(lang, &entry.action).as_ref())
                                                                            .monospace()
                                                                            .size(11.5)
                                                                            .color(act_color),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            }
                                                        },
                                                    );

                                                    let path_color = if entry.action.is_empty() {
                                                        Color32::from_rgb(241, 245, 249)
                                                    } else {
                                                        Color32::from_rgb(226, 232, 240)
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&entry.path)
                                                                .monospace()
                                                                .size(11.5)
                                                                .color(path_color),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&entry.path);
                                                },
                                            );
                                        }
                                    }
                                });
                        });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let stop_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Стоп", "Stop")).size(12.5))
                                .min_size(Vec2::new(75.0, 26.0));
                            if ui.add(stop_btn).on_hover_text(crate::i18n::t(lang, "Остановить монитор установки", "Stop installation monitor")).clicked() {
                                abort_tracking = true;
                            }

                            let finish_btn = egui::Button::new(
                                RichText::new(crate::i18n::t(lang, "Установить и следить", "Install & Track")).size(12.5).strong().color(Color32::WHITE)
                            )
                            .fill(if app.dark_mode { Color32::from_rgb(45, 52, 65) } else { Color32::from_rgb(30, 41, 59) })
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(75, 85, 99)))
                            .min_size(Vec2::new(175.0, 26.0));

                            if ui.add(finish_btn).on_hover_text(crate::i18n::t(lang, "Завершить отслеживание и зафиксировать созданные следы", "Finish tracking and capture installed leftovers")).clicked() {
                                finish_tracking = true;
                            }
                        });
                    });

                    if abort_tracking {
                        if let Some(stop) = app.tracker_stop_tx.take() {
                            let _ = stop.send(());
                        }
                        app.tracker_rx = None;
                        app.tracker_child = None;
                        app.tracker_modal_open = false;
                        app.tracker_step = TrackerStep::SelectInstaller;
                    }

                    if finish_tracking {
                        if let Some(stop) = app.tracker_stop_tx.take() {
                            let _ = stop.send(());
                        }
                        app.tracker_rx = None;
                        app.tracker_child = None;
                        if let Some(before) = &app.tracker_snapshot_before {
                            let traces = diff_system_snapshot(before, &app.tracker_app_name);
                            app.tracker_traces = traces;
                            app.tracker_step = TrackerStep::ReviewTraces;
                        }
                    }
                }
                TrackerStep::ReviewTraces => {
                    let title = format!(
                        "{} «{}»",
                        crate::i18n::t(lang, "Следы установки", "Installation traces for"),
                        app.tracker_app_name
                    );
                    ui.heading(title);
                    ui.add_space(4.0);
                    let count_text = format!(
                        "{}: {}",
                        crate::i18n::t(lang, "Зафиксировано новых элементов в системе", "New system elements captured"),
                        app.tracker_traces.len()
                    );
                    ui.label(count_text);
                    ui.separator();

                    if app.tracker_traces.is_empty() {
                        ui.label(crate::i18n::t(lang, "Новых файлов или ключей реестра не зафиксировано.", "No new files or registry keys were detected."));
                    } else {
                        let row_height = 18.0;
                        let list_h = super::fill_scroll_height(ui, 50.0, 90.0);
                        egui::ScrollArea::vertical()
                            .id_salt("tracker_review_traces_scroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show_rows(ui, row_height, app.tracker_traces.len(), |ui, row_range| {
                                ui.style_mut().interaction.selectable_labels = false;
                                for idx in row_range {
                                    if let Some(t) = app.tracker_traces.get(idx) {
                                        let type_label = if t.trace_type == "registry_key" {
                                            crate::i18n::t(lang, "[Реестр]", "[Registry]")
                                        } else {
                                            crate::i18n::t(lang, "[Папка]", "[Folder]")
                                        };
                                        ui.add_sized(
                                            Vec2::new(ui.available_width(), row_height),
                                            egui::Label::new(format!("{} {}", type_label, t.path)).truncate(),
                                        )
                                        .on_hover_text(&t.path);
                                    }
                                }
                            });
                    }

                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::t(lang, "Отмена", "Cancel")).clicked() {
                            app.tracker_modal_open = false;
                        }
                        let save_btn = egui::Button::new(RichText::new(crate::i18n::t(lang, "Сохранить в базу отслеженных программ", "Save to tracked programs database")).strong().color(Color32::WHITE));
                        if ui.add(save_btn).clicked() {
                            let candidates = app
                                .tracker_snapshot_before
                                .as_ref()
                                .map(find_new_uninstall_entries)
                                .unwrap_or_default();

                            if candidates.len() == 1 {
                                let entry = &candidates[0];
                                let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                                let traced = TracedApp {
                                    id: entry.id.clone(),
                                    name: entry.name.clone(),
                                    install_date: now,
                                    installer_path: app.tracker_installer_path.clone(),
                                    traces: app.tracker_traces.clone(),
                                };
                                app.traced_apps.retain(|t| t.id != traced.id && !t.name.eq_ignore_ascii_case(&traced.name));
                                app.traced_apps.push(traced);
                                save_traced_apps(&app.traced_apps);
                                app.status_msg = format!(
                                    "{} «{}» {} ({} {}).",
                                    crate::i18n::t(lang, "Программа", "Program"),
                                    entry.name,
                                    crate::i18n::t(lang, "успешно зарегистрирована как отслеженная", "successfully registered as tracked"),
                                    app.tracker_traces.len(),
                                    crate::i18n::t(lang, "следов", "traces")
                                );
                                app.tracker_modal_open = false;
                                app.refresh_data();
                            } else {
                                // S15 (multiple new Uninstall entries) or S16 (no Uninstall entry -> custom entry)
                                app.tracker_post_candidates = candidates;
                                app.tracker_post_selected_idx = 0;
                                app.tracker_post_use_custom = app.tracker_post_candidates.is_empty();
                                app.tracker_post_custom_name = app.tracker_app_name.clone();
                                app.tracker_modal_open = false;
                                app.tracker_post_open = true;
                            }
                        }
                    });
                }
            }
        },
    );

    if should_close {
        app.tracker_modal_open = false;
    }
    super::sync_detachable_state("modal_tracker", &mut app.detached_modals, &mut app.tracker_modal_open, outcome);
    if !app.tracker_modal_open {
        if let Some(stop) = app.tracker_stop_tx.take() {
            let _ = stop.send(());
        }
        app.tracker_rx = None;
        app.tracker_child = None;
        app.tracker_step = TrackerStep::SelectInstaller;
    }
}

pub fn render_traced_manager_modal(app: &mut PurgeCraftApp, ctx: &egui::Context) {
    if !app.traced_manager_open {
        return;
    }

    let lang = app.lang();
    let is_detached = app.detached_modals.contains("modal_traced_manager");
    let mut should_close = false;
    let mut open_xml_for: Option<(String, String)> = None;
    let mut remove_idx: Option<usize> = None;

    let outcome = super::show_detachable_window(
        ctx,
        "modal_traced_manager",
        crate::i18n::t(lang, "База отслеженных программ", "Traced Programs Database"),
        Some(crate::i18n::t(lang, "Управление сохраненными следами установок (traced_apps.json)", "Manage saved installation traces (traced_apps.json)")),
        egui::vec2(680.0, 420.0),
        egui::vec2(420.0, 260.0),
        true,
        is_detached,
        app.dark_mode,
        lang,
        |ui, _active_ctx| {
            if app.traced_apps.is_empty() {
                ui.add_space(12.0);
                ui.label(crate::i18n::t(
                    lang,
                    "Нет сохраненных отслеженных установок. Используйте «Установить и следить» на панели инструментов.",
                    "No traced installations saved yet. Use \"Install and Track\" from the toolbar.",
                ));
            } else {
                let scroll_h = super::fill_scroll_height(ui, 44.0, 120.0);
                egui::ScrollArea::vertical()
                    .id_salt("traced_manager_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, item) in app.traced_apps.iter().enumerate() {
                            ui.group(|ui| {
                                super::split_row(
                                    ui,
                                    |right_ui| {
                                        if right_ui.button(crate::i18n::t(lang, "Удалить", "Delete")).clicked() {
                                            remove_idx = Some(idx);
                                        }
                                        if right_ui.button(crate::i18n::t(lang, "XML", "XML")).clicked() {
                                            open_xml_for = Some((
                                                item.name.clone(),
                                                generate_traces_xml(&item.name, &item.traces),
                                            ));
                                        }
                                    },
                                    |left_ui| {
                                        left_ui.label(RichText::new(&item.name).strong());
                                        let meta = format!(
                                            "{}: {} | {}: {} | {}",
                                            crate::i18n::t(lang, "Дата", "Date"),
                                            item.install_date,
                                            crate::i18n::t(lang, "Следов", "Traces"),
                                            item.traces.len(),
                                            truncate_chars(&item.installer_path, 48)
                                        );
                                        left_ui.label(RichText::new(meta).small().color(Color32::GRAY));
                                    },
                                );
                            });
                            ui.add_space(4.0);
                        }
                    });
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!(
                    "{}: {}",
                    crate::i18n::t(lang, "Всего записей", "Total entries"),
                    app.traced_apps.len()
                )).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::t(lang, "Закрыть", "Close")).clicked() {
                        should_close = true;
                    }
                });
            });
        },
    );

    if let Some((title, xml)) = open_xml_for {
        app.open_xml_viewer(title, xml);
    }
    if let Some(idx) = remove_idx {
        if idx < app.traced_apps.len() {
            app.traced_apps.remove(idx);
            save_traced_apps(&app.traced_apps);
            app.status_msg = crate::i18n::t(lang, "Запись удалена из базы отслеженных программ.", "Entry removed from traced programs database.").to_string();
        }
    }
    if should_close {
        app.traced_manager_open = false;
    }
    super::sync_detachable_state("modal_traced_manager", &mut app.detached_modals, &mut app.traced_manager_open, outcome);
}
