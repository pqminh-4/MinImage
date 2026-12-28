// Prevents console window on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod win_ops;

use std::path::PathBuf;
use std::sync::OnceLock;

use iced::futures::SinkExt;
use iced::widget::{button, checkbox, column, container, mouse_area, row, text, Space};
use iced::{
    stream, window, Alignment, Background, Border, Color, Element, Length, Padding, Size,
    Subscription, Task, Theme,
};

use crate::ui::{backdrop, icons, theme};
use crate::win_ops::{
    apply_installer_win32_chrome, default_install_dir, detect_existing_install,
    detect_system_prefers_light, detect_system_prefers_vi, estimate_required_install_bytes,
    format_bytes, launch_minimage, measure_dir_bytes, open_windows_default_apps,
    parse_current_cli, perform_install, perform_uninstall, query_free_disk_bytes,
    reclaimable_install_bytes, schedule_self_delete, user_data_dir, validate_free_disk_space,
    CliConfig, ExistingInstall, InstallConfig, InstallProgressUpdate, MIN_REQUIRED_INSTALL_BYTES,
};

const WIN_WIDTH: f32 = 590.0;
const WIN_HEIGHT_COMPACT: f32 = 452.0;
const WIN_HEIGHT_EXPANDED: f32 = 576.0;

static STARTUP_CLI: OnceLock<CliConfig> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Vi,
    En,
}

impl Lang {
    fn toggle(self) -> Self {
        match self {
            Self::Vi => Self::En,
            Self::En => Self::Vi,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Vi => "VI",
            Self::En => "EN",
        }
    }

    fn t<'a>(self, vi: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Vi => vi,
            Self::En => en,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Screen {
    Express,
    Installing,
    Finished,
    UninstallConfirm,
    Uninstalling,
    UninstallFinished,
    Error(String),
}

#[derive(Debug, Clone)]
enum WorkerEvent {
    Progress(InstallProgressUpdate),
    InstallDone(Result<u64, String>),
    UninstallDone(Result<(), String>),
}

#[derive(Debug, Clone)]
enum Message {
    WindowIdResolved(Option<window::Id>),
    ChromeSynced,
    WindowEvent(window::Id, window::Event),
    DragWindow,
    MinimizeWindow,
    CloseApp,
    ToggleLang,
    ToggleTheme,
    ToggleCustomize,
    BrowseInstallDir,
    InstallDirPicked(Option<PathBuf>),
    ToggleDesktopShortcut(bool),
    ToggleContextMenu(bool),
    ToggleFileAssoc(bool),
    ToggleRemoveUserData(bool),
    StartInstall,
    StartUninstall,
    Worker(WorkerEvent),
    LaunchAppAndExit,
    OpenDefaultAppsSettings,
    FinishUninstallAndExit,
    QaCaptureTrigger,
    QaScreenshotCaptured(window::Screenshot),
}

struct InstallerApp {
    window_id: Option<window::Id>,
    lang: Lang,
    is_light: bool,
    screen: Screen,
    show_customize: bool,
    install_dir: PathBuf,
    free_disk_bytes: Option<u64>,
    reclaimable_disk_bytes: u64,
    required_disk_bytes: u64,
    existing: Option<ExistingInstall>,
    create_desktop_shortcut: bool,
    add_context_menu: bool,
    register_file_associations: bool,
    remove_user_data: bool,
    user_data_bytes: u64,
    progress: f32,
    step_key: String,
    step_detail: String,
    installed_bytes: u64,
    default_apps_opened: bool,
    qa_capture_path: Option<PathBuf>,
}

fn boot() -> (InstallerApp, Task<Message>) {
    let cli = STARTUP_CLI.get().cloned().unwrap_or_default();
    let existing = detect_existing_install();

    let lang = match cli.qa_lang.as_deref() {
        Some("vi") => Lang::Vi,
        Some("en") => Lang::En,
        _ => {
            if detect_system_prefers_vi() {
                Lang::Vi
            } else {
                Lang::En
            }
        }
    };

    let is_light = match cli.qa_theme.as_deref() {
        Some("light") => true,
        Some("dark") => false,
        _ => detect_system_prefers_light(),
    };

    let install_dir = if let Some(d) = cli.custom_dir.clone() {
        d
    } else if cli.uninstall {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .or_else(|| existing.as_ref().map(|e| e.install_dir.clone()))
            .unwrap_or_else(default_install_dir)
    } else if let Some(ex) = &existing {
        ex.install_dir.clone()
    } else {
        default_install_dir()
    };

    let free_disk_bytes = query_free_disk_bytes(&install_dir);
    let reclaimable_disk_bytes = reclaimable_install_bytes(&install_dir);
    let required_disk_bytes = std::env::current_exe()
        .ok()
        .map(|p| estimate_required_install_bytes(&p))
        .unwrap_or(MIN_REQUIRED_INSTALL_BYTES);
    let user_data_bytes = measure_dir_bytes(&user_data_dir());

    let mut screen = if cli.uninstall {
        Screen::UninstallConfirm
    } else {
        Screen::Express
    };
    let mut show_customize = false;
    let mut progress = 0.0f32;
    let mut step_key = String::new();
    let mut step_detail = String::new();

    if let Some(mode) = cli.qa_mode.as_deref() {
        match mode {
            "express" => screen = Screen::Express,
            "customize" => {
                screen = Screen::Express;
                show_customize = true;
            }
            "progress" => {
                screen = Screen::Installing;
                progress = 0.68;
                step_key = "extract".to_string();
                step_detail = "minimage.exe".to_string();
            }
            "finish" => screen = Screen::Finished,
            "uninstall" => screen = Screen::UninstallConfirm,
            _ => {}
        }
    }

    let app = InstallerApp {
        window_id: None,
        lang,
        is_light,
        screen,
        show_customize,
        install_dir,
        free_disk_bytes,
        reclaimable_disk_bytes,
        required_disk_bytes,
        existing,
        create_desktop_shortcut: true,
        add_context_menu: true,
        register_file_associations: true,
        remove_user_data: false,
        user_data_bytes,
        progress,
        step_key,
        step_detail,
        installed_bytes: 0,
        default_apps_opened: false,
        qa_capture_path: cli.qa_capture_path.clone(),
    };

    let mut tasks = vec![window::oldest().map(Message::WindowIdResolved)];
    if cli.qa_capture_path.is_some() {
        tasks.push(Task::perform(
            async {
                std::thread::sleep(std::time::Duration::from_millis(450));
            },
            |_| Message::QaCaptureTrigger,
        ));
    }

    (app, Task::batch(tasks))
}

fn title(app: &InstallerApp) -> String {
    match app.screen {
        Screen::UninstallConfirm | Screen::Uninstalling | Screen::UninstallFinished => {
            format!("Uninstall MinImage v{}", env!("CARGO_PKG_VERSION"))
        }
        _ => format!("MinImage v{} Setup", env!("CARGO_PKG_VERSION")),
    }
}

fn app_theme(app: &InstallerApp) -> Theme {
    if app.is_light {
        Theme::Light
    } else {
        Theme::Dark
    }
}

fn sync_chrome_task(id: window::Id, is_light: bool) -> Task<Message> {
    window::run(id, move |win| {
        apply_installer_win32_chrome(win, is_light);
        Message::ChromeSynced
    })
}

fn update(app: &mut InstallerApp, msg: Message) -> Task<Message> {
    match msg {
        Message::WindowIdResolved(id) => {
            if let Some(wid) = id {
                app.window_id = Some(wid);
                let mut tasks = vec![sync_chrome_task(wid, app.is_light)];
                if app.show_customize {
                    tasks.push(window::resize(wid, Size::new(WIN_WIDTH, WIN_HEIGHT_EXPANDED)));
                }
                return Task::batch(tasks);
            }
            Task::none()
        }
        Message::ChromeSynced => Task::none(),
        Message::WindowEvent(id, ev) => {
            app.window_id = Some(id);
            if matches!(ev, window::Event::CloseRequested) {
                if matches!(app.screen, Screen::UninstallFinished) {
                    schedule_self_delete(&app.install_dir);
                }
                return iced::exit();
            }
            Task::none()
        }
        Message::DragWindow => match app.window_id {
            Some(id) => window::drag(id),
            None => window::oldest().and_then(window::drag),
        },
        Message::MinimizeWindow => match app.window_id {
            Some(id) => window::minimize(id, true),
            None => window::oldest().and_then(|id| window::minimize(id, true)),
        },
        Message::CloseApp => {
            if matches!(app.screen, Screen::UninstallFinished) {
                schedule_self_delete(&app.install_dir);
            }
            iced::exit()
        }
        Message::ToggleLang => {
            app.lang = app.lang.toggle();
            Task::none()
        }
        Message::ToggleTheme => {
            app.is_light = !app.is_light;
            if let Some(wid) = app.window_id {
                return sync_chrome_task(wid, app.is_light);
            }
            Task::none()
        }
        Message::ToggleCustomize => {
            app.show_customize = !app.show_customize;
            let h = if app.show_customize {
                WIN_HEIGHT_EXPANDED
            } else {
                WIN_HEIGHT_COMPACT
            };
            match app.window_id {
                Some(id) => window::resize(id, Size::new(WIN_WIDTH, h)),
                None => window::oldest().and_then(move |id| window::resize(id, Size::new(WIN_WIDTH, h))),
            }
        }
        Message::BrowseInstallDir => {
            let current = app.install_dir.clone();
            Task::perform(
                async move {
                    let mut dlg = rfd::FileDialog::new();
                    if current.exists() {
                        dlg = dlg.set_directory(&current);
                    }
                    dlg.pick_folder()
                },
                Message::InstallDirPicked,
            )
        }
        Message::InstallDirPicked(opt) => {
            if let Some(dir) = opt {
                // Append "MinImage" cleanly if the chosen folder isn't already named MinImage and isn't empty
                let needs_sub = dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| !n.eq_ignore_ascii_case("MinImage"))
                    .unwrap_or(true);
                let final_dir = if needs_sub && dir.read_dir().map(|mut d| d.next().is_some()).unwrap_or(false) {
                    dir.join("MinImage")
                } else {
                    dir
                };
                app.free_disk_bytes = query_free_disk_bytes(&final_dir);
                app.reclaimable_disk_bytes = reclaimable_install_bytes(&final_dir);
                app.install_dir = final_dir;
            }
            Task::none()
        }
        Message::ToggleDesktopShortcut(v) => {
            app.create_desktop_shortcut = v;
            Task::none()
        }
        Message::ToggleContextMenu(v) => {
            app.add_context_menu = v;
            Task::none()
        }
        Message::ToggleFileAssoc(v) => {
            app.register_file_associations = v;
            Task::none()
        }
        Message::ToggleRemoveUserData(v) => {
            app.remove_user_data = v;
            Task::none()
        }
        Message::StartInstall => {
            let reclaimable = reclaimable_install_bytes(&app.install_dir);
            if let Err(err) = validate_free_disk_space(
                app.free_disk_bytes,
                reclaimable,
                app.required_disk_bytes,
                &app.install_dir,
            ) {
                app.screen = Screen::Error(err);
                return Task::none();
            }

            app.screen = Screen::Installing;
            app.show_customize = false;
            app.progress = 0.03;
            app.step_key = "close".to_string();
            app.step_detail.clear();

            let resize_task = app
                .window_id
                .map(|id| window::resize(id, Size::new(WIN_WIDTH, WIN_HEIGHT_COMPACT)))
                .unwrap_or_else(Task::none);

            let cfg = InstallConfig {
                install_dir: app.install_dir.clone(),
                create_desktop_shortcut: app.create_desktop_shortcut,
                add_context_menu: app.add_context_menu,
                register_file_associations: app.register_file_associations,
                silent_preserve_desktop_choice: false,
            };

            let s = stream::channel(32, async move |mut output| {
                let (tx, rx) = std::sync::mpsc::channel::<WorkerEvent>();
                std::thread::spawn(move || {
                    let exe = match std::env::current_exe() {
                        Ok(p) => p,
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::InstallDone(Err(e.to_string())));
                            return;
                        }
                    };
                    let tx_p = tx.clone();
                    let res = perform_install(&exe, &cfg, move |u| {
                        let _ = tx_p.send(WorkerEvent::Progress(u));
                    });
                    let _ = tx.send(WorkerEvent::InstallDone(res));
                });

                while let Ok(ev) = rx.recv() {
                    if output.send(ev).await.is_err() {
                        break;
                    }
                }
            });

            Task::batch([resize_task, Task::run(s, Message::Worker)])
        }
        Message::StartUninstall => {
            app.screen = Screen::Uninstalling;
            app.progress = 0.05;
            app.step_key = "close".to_string();
            app.step_detail.clear();

            let dir = app.install_dir.clone();
            let remove_ud = app.remove_user_data;

            let s = stream::channel(32, async move |mut output| {
                let (tx, rx) = std::sync::mpsc::channel::<WorkerEvent>();
                std::thread::spawn(move || {
                    let tx_p = tx.clone();
                    let res = perform_uninstall(&dir, remove_ud, move |u| {
                        let _ = tx_p.send(WorkerEvent::Progress(u));
                    });
                    let _ = tx.send(WorkerEvent::UninstallDone(res));
                });

                while let Ok(ev) = rx.recv() {
                    if output.send(ev).await.is_err() {
                        break;
                    }
                }
            });

            Task::run(s, Message::Worker)
        }
        Message::Worker(ev) => match ev {
            WorkerEvent::Progress(u) => {
                app.progress = u.progress.clamp(0.0, 1.0);
                app.step_key = u.step_key;
                app.step_detail = u.detail;
                Task::none()
            }
            WorkerEvent::InstallDone(res) => match res {
                Ok(total) => {
                    app.installed_bytes = total;
                    app.progress = 1.0;
                    app.screen = Screen::Finished;
                    Task::none()
                }
                Err(e) => {
                    app.screen = Screen::Error(e);
                    Task::none()
                }
            },
            WorkerEvent::UninstallDone(res) => match res {
                Ok(()) => {
                    app.progress = 1.0;
                    app.screen = Screen::UninstallFinished;
                    Task::none()
                }
                Err(e) => {
                    app.screen = Screen::Error(e);
                    Task::none()
                }
            },
        },
        Message::LaunchAppAndExit => {
            let _ = launch_minimage(&app.install_dir, false);
            iced::exit()
        }
        Message::OpenDefaultAppsSettings => {
            if open_windows_default_apps().is_ok() {
                app.default_apps_opened = true;
            }
            Task::none()
        }
        Message::FinishUninstallAndExit => {
            schedule_self_delete(&app.install_dir);
            iced::exit()
        }
        Message::QaCaptureTrigger => match app.window_id {
            Some(id) => window::screenshot(id).map(Message::QaScreenshotCaptured),
            None => window::oldest()
                .and_then(window::screenshot)
                .map(Message::QaScreenshotCaptured),
        },
        Message::QaScreenshotCaptured(shot) => {
            if let Some(out_path) = app.qa_capture_path.clone() {
                let _ = save_rgba_png(&out_path, shot.size.width, shot.size.height, &shot.rgba);
            }
            iced::exit()
        }
    }
}

fn subscription(_app: &InstallerApp) -> Subscription<Message> {
    window::events().map(|(id, ev)| Message::WindowEvent(id, ev))
}

fn view(app: &InstallerApp) -> Element<'_, Message> {
    let uninstall_mode = matches!(
        app.screen,
        Screen::UninstallConfirm | Screen::Uninstalling | Screen::UninstallFinished
    );

    let top_bar = view_top_bar(app, uninstall_mode);

    let card_inner: Element<'_, Message> = match &app.screen {
        Screen::Express => view_express(app),
        Screen::Installing => view_progress(app, false),
        Screen::Finished => view_finished(app),
        Screen::UninstallConfirm => view_uninstall_confirm(app),
        Screen::Uninstalling => view_progress(app, true),
        Screen::UninstallFinished => view_uninstall_finished(app),
        Screen::Error(err) => view_error(app, err),
    };

    let card = container(card_inner)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .style(theme::vision_card);

    let framed_card = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 0.0,
            right: 1.0,
            bottom: 2.0,
            left: 1.0,
        })
        .style(theme::vision_card_rim);

    let foreground = column![
        top_bar,
        container(framed_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 4.0,
                right: 21.0,
                bottom: 20.0,
                left: 21.0,
            }),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    container(foreground)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(backdrop::backdrop_container(uninstall_mode))
        .into()
}

fn view_top_bar(app: &InstallerApp, uninstall_mode: bool) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);
    let subtitle = if uninstall_mode {
        lang.t("Gỡ cài đặt", "Uninstaller")
    } else {
        lang.t("Trình cài đặt", "Setup")
    };

    let drag_brand = mouse_area(
        row![
            icons::brand_icon(19.0),
            text(format!("MinImage · {subtitle}"))
                .size(12.5)
                .font(theme::ui_semibold())
                .color(p.text_primary),
            Space::new().width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(Message::DragWindow);

    let theme_icon = if p.is_light { icons::MOON } else { icons::SUN };

    let controls = row![
        button(icons::icon(theme_icon, 13.5, p.amber))
            .padding([4, 7])
            .style(theme::ghost_button)
            .on_press(Message::ToggleTheme),
        button(
            text(lang.code())
                .size(10.5)
                .font(theme::mono_medium())
                .color(p.text_primary)
        )
        .padding([3, 9])
        .style(theme::glass_chip_button(false))
        .on_press(Message::ToggleLang),
        Space::new().width(4),
        button(icons::icon(icons::WIN_MIN, 12.5, p.text_primary))
            .padding([5, 8])
            .style(theme::ghost_button)
            .on_press(Message::MinimizeWindow),
        button(icons::icon(icons::WIN_CLOSE, 12.5, p.text_primary))
            .padding([5, 8])
            .style(theme::window_close_button)
            .on_press(Message::CloseApp),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    container(
        row![drag_brand, controls]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding {
        top: 10.0,
        right: 12.0,
        bottom: 6.0,
        left: 16.0,
    })
    .into()
}

fn view_express(app: &InstallerApp) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);
    let ver = env!("CARGO_PKG_VERSION");

    let header = column![
        icons::brand_icon(54.0),
        Space::new().height(4),
        row![
            text("MinImage")
                .size(24)
                .font(theme::ui_semibold())
                .color(p.text_primary),
            container(
                text(format!("v{ver}"))
                    .size(11)
                    .font(theme::mono_medium())
                    .color(p.plum)
            )
            .padding([3, 9])
            .style(theme::badge_pill(
                p.plum.scale_alpha(if p.is_light { 0.13 } else { 0.20 }),
                p.plum.scale_alpha(if p.is_light { 0.36 } else { 0.44 }),
                p.plum
            )),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(lang.t(
            "Xem RAW / HEIC / PSD < 15 ms · Nén WebP/AVIF · AI Offline DX12",
            "Sub-15ms RAW / HEIC / PSD Viewer · WebP/AVIF Batch · Offline DX12 AI"
        ))
        .size(12.5)
        .color(p.text_secondary),
    ]
    .spacing(5)
    .align_x(Alignment::Center)
    .width(Length::Fill);

    let feature_pills = row![
        pill_tag(p, lang.t("42 định dạng · 21 RAW", "42 Formats · 21 RAW")),
        pill_tag(p, "0 WebView2"),
        pill_tag(p, lang.t("Không cần Admin / UAC", "Zero-UAC Install")),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![
        header,
        container(feature_pills)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    ]
    .spacing(14);

    if let Some(ex) = &app.existing {
        let banner_txt = match &ex.version {
            Some(old) if old != ver => format!(
                "{} v{old} → v{ver}",
                lang.t("Đã phát hiện bản cài cũ — sẵn sàng nâng cấp", "Existing installation detected — ready to upgrade")
            ),
            Some(old) => format!(
                "{} v{old}",
                lang.t("MinImage đã được cài trên máy — chọn để cài lại / sửa lỗi", "MinImage is already installed — ready to reinstall / repair")
            ),
            None => lang
                .t("Đã phát hiện bản cài đặt trước đó", "Previous installation detected")
                .to_string(),
        };
        body = body.push(
            container(
                row![
                    icons::icon(icons::SPARKLES, 14.0, p.emerald),
                    text(banner_txt).size(11.5).color(p.emerald),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::badge_pill(
                p.emerald.scale_alpha(if p.is_light { 0.11 } else { 0.16 }),
                p.emerald.scale_alpha(if p.is_light { 0.34 } else { 0.36 }),
                p.emerald,
            )),
        );
    }

    let low_disk = validate_free_disk_space(
        app.free_disk_bytes,
        app.reclaimable_disk_bytes,
        app.required_disk_bytes,
        &app.install_dir,
    )
    .is_err();

    if low_disk {
        let free_label = app
            .free_disk_bytes
            .map(format_bytes)
            .unwrap_or_else(|| "0 B".to_string());
        let warn_txt = format!(
            "{} ({}: {}, {}: ~{})",
            lang.t(
                "Không đủ dung lượng đĩa trống — hãy giải phóng bộ nhớ hoặc chọn ổ khác",
                "Insufficient free disk space — free up space or choose another folder"
            ),
            lang.t("còn trống", "available"),
            free_label,
            lang.t("cần", "needs"),
            format_bytes(app.required_disk_bytes),
        );
        body = body.push(
            container(text(warn_txt).size(11.5).color(p.rose))
                .width(Length::Fill)
                .padding([8, 12])
                .style(theme::badge_pill(
                    p.rose.scale_alpha(if p.is_light { 0.10 } else { 0.16 }),
                    p.rose.scale_alpha(0.42),
                    p.rose,
                )),
        );
    }

    if app.show_customize {
        let req_label = format_bytes(app.required_disk_bytes);
        let free_str = app
            .free_disk_bytes
            .map(|b| {
                format!(
                    "{}: {} ({} ~{req_label})",
                    lang.t("Ổ đĩa còn trống", "Free disk space"),
                    format_bytes(b),
                    lang.t("cần", "needs")
                )
            })
            .unwrap_or_else(|| {
                format!(
                    "{} ~{req_label}",
                    lang.t("Cần dung lượng trống", "Requires free space")
                )
            });

        let path_display = app.install_dir.to_string_lossy().to_string();

        let custom_box = container(
            column![
                row![
                    text(lang.t("THƯ MỤC CÀI ĐẶT", "INSTALL LOCATION"))
                        .size(10)
                        .font(theme::mono_medium())
                        .color(p.text_muted),
                    Space::new().width(Length::Fill),
                    text(free_str)
                        .size(10.5)
                        .font(theme::mono_medium())
                        .color(if low_disk { p.rose } else { p.text_muted }),
                ],
                row![
                    container(
                        text(path_display)
                            .size(11.5)
                            .font(theme::mono_medium())
                            .color(p.text_primary)
                    )
                    .width(Length::Fill)
                    .padding([7, 10])
                    .style(theme::inner_glass_card),
                    button(
                        row![
                            icons::icon(icons::FOLDER, 13.5, p.text_primary),
                            text(lang.t("Chọn...", "Browse")).size(11.5),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center)
                    )
                    .padding([7, 12])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::BrowseInstallDir),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                checkbox(app.create_desktop_shortcut)
                    .label(lang.t("Tạo biểu tượng MinImage ngoài Desktop", "Create Desktop shortcut"))
                    .on_toggle(Message::ToggleDesktopShortcut)
                    .text_size(12)
                    .size(15)
                    .style(theme::aero_checkbox),
                checkbox(app.add_context_menu)
                    .label(lang.t(
                        "Thêm \"Open with MinImage\" vào Menu chuột phải Explorer",
                        "Add \"Open with MinImage\" to Explorer context menu"
                    ))
                    .on_toggle(Message::ToggleContextMenu)
                    .text_size(12)
                    .size(15)
                    .style(theme::aero_checkbox),
                checkbox(app.register_file_associations)
                    .label(lang.t(
                        "Đăng ký 42 định dạng ảnh & 21 Camera RAW vào Windows 11 Default Apps",
                        "Register all 42 image & 21 Camera RAW formats in Windows 11 Default Apps"
                    ))
                    .on_toggle(Message::ToggleFileAssoc)
                    .text_size(12)
                    .size(15)
                    .style(theme::aero_checkbox),
            ]
            .spacing(9),
        )
        .width(Length::Fill)
        .padding(14)
        .style(theme::inner_glass_card);

        body = body.push(custom_box);
    } else {
        let dir_hint = app.install_dir.to_string_lossy().to_string();
        body = body.push(
            container(
                row![
                    icons::icon(icons::FOLDER, 14.0, p.text_muted),
                    text(dir_hint)
                        .size(11.5)
                        .font(theme::mono_medium())
                        .color(p.text_secondary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::inner_glass_card),
        );
    }

    let cta_label = match &app.existing {
        Some(ex) if ex.version.as_deref() != Some(ver) => {
            format!("{} v{ver}", lang.t("Nâng cấp lên", "Upgrade to"))
        }
        Some(_) => lang.t("Cài đặt lại MinImage", "Reinstall MinImage").to_string(),
        None => lang.t("Cài đặt ngay", "Install Now").to_string(),
    };

    let footer = row![
        button(
            row![
                icons::icon(icons::SLIDERS, 13.5, p.text_secondary),
                text(if app.show_customize {
                    lang.t("Thu gọn", "Less")
                } else {
                    lang.t("Tùy chỉnh", "Customize")
                })
                .size(12)
                .color(p.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
        )
        .padding([10, 16])
        .style(theme::glass_chip_button(app.show_customize))
        .on_press(Message::ToggleCustomize),
        Space::new().width(10),
        button(
            container(
                row![
                    icons::icon(icons::DOWNLOAD, 15.0, p.text_on_cta),
                    text(cta_label)
                        .size(13.5)
                        .font(theme::ui_semibold())
                        .color(p.text_on_cta),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([11, 20])
        .style(theme::luminous_white_cta)
        .on_press_maybe((!low_disk).then_some(Message::StartInstall)),
    ]
    .align_y(Alignment::Center);

    body.push(Space::new().height(Length::Fill))
        .push(footer)
        .into()
}

fn view_progress(app: &InstallerApp, is_uninstall: bool) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);
    let pct = (app.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
    let fill_part = ((app.progress.clamp(0.02, 1.0) * 1000.0).round() as u16).max(20);
    let rem_part = 1000u16.saturating_sub(fill_part).max(1);

    let heading = if is_uninstall {
        lang.t("Đang gỡ cài đặt MinImage...", "Uninstalling MinImage...")
    } else {
        lang.t("Đang cài đặt MinImage...", "Installing MinImage...")
    };

    let step_desc = match app.step_key.as_str() {
        "close" => lang.t("Đang đóng phiên bản MinImage đang chạy...", "Closing running MinImage instance...").to_string(),
        "verify" => lang.t("Đang xác thực toàn vẹn gói cài đặt (SHA-256)...", "Verifying payload integrity (SHA-256)...").to_string(),
        "extract" if !app.step_detail.is_empty() => format!(
            "{} {}...",
            lang.t("Đang giải nén", "Extracting"),
            app.step_detail
        ),
        "extract" => lang.t("Đang giải nén lõi DX12 & DirectML...", "Extracting DX12 core & DirectML...").to_string(),
        "uninstaller" => lang.t("Đang tạo trình gỡ cài đặt gọn nhẹ (Uninstall.exe)...", "Creating compact Uninstall.exe...").to_string(),
        "files" => lang.t("Đang xóa các tệp chương trình...", "Removing application binaries...").to_string(),
        "shortcuts" => lang.t("Đang cập nhật lối tắt Start Menu & Desktop...", "Updating Start Menu & Desktop shortcuts...").to_string(),
        "registry" => lang.t("Đang cấu hình 42 định dạng & 21 RAW Windows 11...", "Configuring 42 image & 21 RAW Windows 11 entries...").to_string(),
        "userdata" => lang.t("Đang xóa AI Models & Cache SQLite...", "Removing AI Models & SQLite cache...").to_string(),
        _ => lang.t("Đang hoàn tất...", "Finalizing...").to_string(),
    };

    let fill_color = if is_uninstall { p.rose } else { p.emerald };
    let track_bg = if p.is_light {
        Color::from_rgba(0.11, 0.10, 0.14, 0.12)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
    };

    let bar = container(
        row![
            container(Space::new())
                .width(Length::FillPortion(fill_part))
                .height(Length::Fixed(8.0))
                .style(move |_t| container::Style {
                    background: Some(Background::Color(fill_color)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            Space::new().width(Length::FillPortion(rem_part)),
        ]
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(8.0))
    .style(move |_t| container::Style {
        background: Some(Background::Color(track_bg)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    container(
        column![
            icons::brand_icon(56.0),
            Space::new().height(8),
            text(heading)
                .size(20)
                .font(theme::ui_semibold())
                .color(p.text_primary),
            text(step_desc).size(12.5).color(p.text_secondary),
            Space::new().height(10),
            bar,
            text(format!("{pct}%"))
                .size(13)
                .font(theme::mono_medium())
                .color(fill_color),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .padding([0, 24])
    .into()
}

fn view_finished(app: &InstallerApp) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);
    let ver = env!("CARGO_PKG_VERSION");

    let check_badge = container(icons::icon(icons::CHECK, 28.0, p.emerald))
        .width(Length::Fixed(58.0))
        .height(Length::Fixed(58.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::check_halo_circle(
            p.emerald.scale_alpha(if p.is_light { 0.14 } else { 0.24 }),
            p.emerald.scale_alpha(0.60),
        ));

    let summary_card = container(
        column![
            row![
                text(lang.t("Thư mục cài đặt", "Installed to"))
                    .size(11.5)
                    .color(p.text_muted),
                Space::new().width(Length::Fill),
                text(app.install_dir.to_string_lossy().to_string())
                    .size(11)
                    .font(theme::mono_medium())
                    .color(p.text_primary),
            ],
            row![
                text(lang.t("Định dạng Windows 11", "Windows 11 Formats"))
                    .size(11.5)
                    .color(p.text_muted),
                Space::new().width(Length::Fill),
                text(if app.register_file_associations {
                    lang.t("42 định dạng ảnh · 21 RAW ✓", "42 image formats · 21 RAW ✓")
                } else {
                    lang.t("Đã bỏ qua theo tùy chọn", "Skipped by preference")
                })
                .size(11)
                .font(theme::mono_medium())
                .color(p.emerald),
            ],
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let emerald_fg = if p.is_light {
        Color::WHITE
    } else {
        Color::from_rgb(0.92, 1.0, 0.96)
    };

    let default_apps_btn = button(
        container(
            row![
                icons::icon(icons::SHIELD, 14.5, emerald_fg),
                text(if app.default_apps_opened {
                    lang.t("Đã mở trang Default Apps ✓", "Default Apps Opened ✓")
                } else {
                    lang.t("Đặt làm app mặc định Windows 11", "Set as Windows 11 Default App")
                })
                .size(12.5)
                .font(theme::ui_semibold())
                .color(emerald_fg),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 14])
    .style(theme::emerald_glass_pill)
    .on_press(Message::OpenDefaultAppsSettings);

    let launch_btn = button(
        container(
            row![
                icons::icon(icons::EXTERNAL_LINK, 14.5, p.text_on_cta),
                text(lang.t("Mở MinImage ngay", "Launch MinImage Now"))
                    .size(13.5)
                    .font(theme::ui_semibold())
                    .color(p.text_on_cta),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([11, 18])
    .style(theme::luminous_white_cta)
    .on_press(Message::LaunchAppAndExit);

    column![
        container(check_badge)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        container(
            column![
                text(format!(
                    "{} v{ver}!",
                    lang.t("Đã cài đặt MinImage", "MinImage Installed")
                ))
                .size(21)
                .font(theme::ui_semibold())
                .color(p.text_primary),
                text(lang.t(
                    "Sẵn sàng mở ảnh RAW, HEIC, AVIF, WebP, PSD tức thì trên DX12.",
                    "Ready to open RAW, HEIC, AVIF, WebP & PSD photos instantaneously on DX12."
                ))
                .size(12)
                .color(p.text_secondary),
            ]
            .spacing(4)
            .align_x(Alignment::Center)
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
        summary_card,
        Space::new().height(Length::Fill),
        default_apps_btn,
        launch_btn,
    ]
    .spacing(11)
    .into()
}

fn view_uninstall_confirm(app: &InstallerApp) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);

    let trash_badge = container(icons::icon(icons::TRASH, 24.0, p.rose))
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::check_halo_circle(
            p.rose.scale_alpha(if p.is_light { 0.12 } else { 0.22 }),
            p.rose.scale_alpha(0.55),
        ));

    let ud_label = if app.user_data_bytes > 0 {
        format!(
            "{} ({})",
            lang.t(
                "Xóa luôn AI Models, Cache SQLite & cài đặt cá nhân",
                "Also delete AI Models, SQLite cache & personal preferences"
            ),
            format_bytes(app.user_data_bytes)
        )
    } else {
        lang.t(
            "Xóa luôn thư mục dữ liệu người dùng (%LOCALAPPDATA%\\MinImage)",
            "Also delete user data folder (%LOCALAPPDATA%\\MinImage)",
        )
        .to_string()
    };

    let info_card = container(
        column![
            row![
                text(lang.t("Vị trí cài đặt", "Installed path"))
                    .size(11.5)
                    .color(p.text_muted),
                Space::new().width(Length::Fill),
                text(app.install_dir.to_string_lossy().to_string())
                    .size(11)
                    .font(theme::mono_medium())
                    .color(p.text_primary),
            ],
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(theme::card_hairline),
            checkbox(app.remove_user_data)
                .label(ud_label)
                .on_toggle(Message::ToggleRemoveUserData)
                .text_size(12)
                .size(15)
                .style(theme::aero_checkbox),
            text(lang.t(
                "Mặc định giữ lại AI Models để bạn không phải tải lại khi cài lại MinImage.",
                "AI Models are kept by default so you won't need to re-download them later."
            ))
            .size(11)
            .color(p.text_muted),
        ]
        .spacing(9),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let footer = row![
        button(text(lang.t("Hủy", "Cancel")).size(12.5))
            .padding([10, 20])
            .style(theme::glass_chip_button(false))
            .on_press(Message::CloseApp),
        Space::new().width(Length::Fill),
        button(
            row![
                icons::icon(icons::TRASH, 14.5, Color::WHITE),
                text(lang.t("Gỡ cài đặt MinImage", "Uninstall MinImage"))
                    .size(13)
                    .font(theme::ui_semibold())
                    .color(Color::WHITE),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding([10, 22])
        .style(theme::danger_glass_cta)
        .on_press(Message::StartUninstall),
    ]
    .align_y(Alignment::Center);

    column![
        container(trash_badge)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        container(
            column![
                text(lang.t("Gỡ cài đặt MinImage", "Uninstall MinImage"))
                    .size(21)
                    .font(theme::ui_semibold())
                    .color(p.text_primary),
                text(lang.t(
                    "Toàn bộ tệp chương trình, lối tắt và 42 đăng ký định dạng Windows 11 sẽ được dọn sạch.",
                    "Program binaries, shortcuts, and all 42 Windows 11 associations will be cleanly removed."
                ))
                .size(12)
                .color(p.text_secondary),
            ]
            .spacing(5)
            .align_x(Alignment::Center)
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
        info_card,
        Space::new().height(Length::Fill),
        footer,
    ]
    .spacing(12)
    .into()
}

fn view_uninstall_finished(app: &InstallerApp) -> Element<'_, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);

    let check_badge = container(icons::icon(icons::CHECK, 26.0, p.emerald))
        .width(Length::Fixed(56.0))
        .height(Length::Fixed(56.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::check_halo_circle(
            p.emerald.scale_alpha(if p.is_light { 0.14 } else { 0.24 }),
            p.emerald.scale_alpha(0.60),
        ));

    column![
        Space::new().height(20),
        container(check_badge)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        container(
            column![
                text(lang.t("Đã gỡ cài đặt MinImage hoàn tất!", "MinImage Successfully Uninstalled"))
                    .size(20)
                    .font(theme::ui_semibold())
                    .color(p.text_primary),
                text(if app.remove_user_data {
                    lang.t(
                        "Tất cả tệp chương trình, Registry và dữ liệu cá nhân đã được xóa sạch.",
                        "All program files, registry keys, and user data have been removed."
                    )
                } else {
                    lang.t(
                        "Đã xóa chương trình & Registry sạch sẽ. AI Models và cài đặt cá nhân vẫn được giữ an toàn.",
                        "Program files & registry removed cleanly. AI Models and preferences were preserved."
                    )
                })
                .size(12.5)
                .color(p.text_secondary),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
        Space::new().height(Length::Fill),
        button(
            container(
                text(lang.t("Đóng", "Close"))
                    .size(13)
                    .font(theme::ui_semibold())
                    .color(p.text_on_cta)
            )
            .width(Length::Fill)
            .align_x(Alignment::Center)
        )
        .width(Length::Fill)
        .padding([11, 18])
        .style(theme::luminous_white_cta)
        .on_press(Message::FinishUninstallAndExit),
    ]
    .spacing(14)
    .into()
}

fn view_error<'a>(app: &'a InstallerApp, err: &'a str) -> Element<'a, Message> {
    let lang = app.lang;
    let p = theme::palette(app.is_light);
    column![
        text(lang.t("Đã xảy ra lỗi khi cài đặt", "Installation Error"))
            .size(18)
            .font(theme::ui_semibold())
            .color(p.rose),
        container(text(err).size(12).color(p.text_primary))
            .width(Length::Fill)
            .padding(14)
            .style(theme::inner_glass_card),
        Space::new().height(Length::Fill),
        row![
            Space::new().width(Length::Fill),
            button(
                text(lang.t("Đóng", "Close"))
                    .size(12.5)
                    .font(theme::ui_semibold())
                    .color(p.text_on_cta)
            )
            .padding([9, 20])
            .style(theme::luminous_white_cta)
            .on_press(Message::CloseApp),
        ],
    ]
    .spacing(12)
    .into()
}

fn pill_tag<'a>(p: theme::StudioPalette, label: &'a str) -> Element<'a, Message> {
    let (bg, border_c) = if p.is_light {
        (
            Color::from_rgba(0.11, 0.10, 0.14, 0.055),
            Color::from_rgba(0.11, 0.10, 0.14, 0.12),
        )
    } else {
        (
            Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            Color::from_rgba(1.0, 1.0, 1.0, 0.16),
        )
    };
    container(
        text(label)
            .size(11)
            .font(theme::mono_medium())
            .color(p.text_secondary),
    )
    .padding([4, 10])
    .style(theme::badge_pill(bg, border_c, p.text_secondary))
    .into()
}

fn save_rgba_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let w = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(w, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    Ok(())
}

fn run_silent_cli(cli: &CliConfig) -> i32 {
    if cli.uninstall {
        let dir = cli
            .custom_dir
            .clone()
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            })
            .or_else(|| detect_existing_install().map(|e| e.install_dir))
            .unwrap_or_else(default_install_dir);

        if let Err(e) = perform_uninstall(&dir, false, |_| {}) {
            eprintln!("Silent uninstall error: {e}");
            return 1;
        }
        schedule_self_delete(&dir);
        return 0;
    }

    let install_dir = cli
        .custom_dir
        .clone()
        .or_else(|| detect_existing_install().map(|e| e.install_dir))
        .unwrap_or_else(default_install_dir);

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("current_exe failed: {e}");
            return 1;
        }
    };

    let cfg = InstallConfig {
        install_dir: install_dir.clone(),
        create_desktop_shortcut: true,
        add_context_menu: true,
        register_file_associations: true,
        silent_preserve_desktop_choice: true,
    };

    if let Err(e) = perform_install(&exe, &cfg, |_| {}) {
        eprintln!("Silent install error: {e}");
        return 1;
    }

    if cli.relaunch {
        let _ = launch_minimage(&install_dir, true);
    }
    0
}

fn main() -> iced::Result {
    let cli = parse_current_cli();

    // Fast headless path for Auto-Updater (`/S /RELAUNCH /D=...`) and Quiet Uninstall (`--uninstall /S`)
    if cli.silent {
        let code = run_silent_cli(&cli);
        std::process::exit(code);
    }

    let initial_height = if cli.qa_mode.as_deref() == Some("customize") {
        WIN_HEIGHT_EXPANDED
    } else {
        WIN_HEIGHT_COMPACT
    };

    let _ = STARTUP_CLI.set(cli);

    #[cfg(target_os = "windows")]
    let platform_specific = window::settings::PlatformSpecific {
        drag_and_drop: false,
        skip_taskbar: false,
        undecorated_shadow: true,
        corner_preference: window::settings::platform::CornerPreference::Round,
    };

    #[cfg(not(target_os = "windows"))]
    let platform_specific = window::settings::PlatformSpecific::default();

    let win_settings = window::Settings {
        size: Size::new(WIN_WIDTH, initial_height),
        min_size: Some(Size::new(WIN_WIDTH, WIN_HEIGHT_COMPACT)),
        position: window::Position::Centered,
        decorations: false,
        transparent: false,
        resizable: false,
        platform_specific,
        ..Default::default()
    };

    iced::application(boot, update, view)
        .title(title)
        .subscription(subscription)
        .theme(app_theme)
        .font(include_bytes!("../../../assets/fonts/Inter-Regular.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-Medium.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-Bold.ttf"))
        .font(include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"))
        .font(include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf"))
        .default_font(theme::FONT_UI)
        .antialiasing(true)
        .window(win_settings)
        .run()
}
