//! DLAUNCHER - Красивый лаунчер для Minecraft
//! Написан на Rust с использованием egui для графического интерфейса

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{DateTime, Utc};
use eframe::egui;
use egui::{Color32, Key, RichText, TextureHandle, Ui, Vec2, ViewportBuilder};
use egui_themed_buffer::{ColorFormat, ThemedBuffer};
use log::{error, info, warn};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sha1::Sha1;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use uuid::Uuid;

// ============================================================================
// Константы и конфигурация
// ============================================================================

const MC_VERSION_API: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";
const MICROSOFT_AUTH_URL: &str = "https://login.live.com/oauth20_authorize.srf";
const MICROSOFT_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
const XSTS_URL: &str = "https://xsts.login.microsoftonline.com/xsts/v2.0";
const MINECRAFT_AUTH_URL: &str = "https://api.minecraftservices.com/authentication/token/types/colonel";

// Цвета Minecraft
const MC_DARK_BROWN: Color32 = Color32::from_rgb(35, 27, 16);
const MC_GOLD: Color32 = Color32::from_rgb(233, 179, 47);
const MC_GREEN: Color32 = Color32::from_rgb(112, 160, 60);
const MC_RED: Color32 = Color32::from_rgb(180, 50, 50);
const MC_CREAM: Color32 = Color32::from_rgb(222, 200, 140);
const MC_GRAY: Color32 = Color32::from_rgb(100, 100, 100);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GameProfile {
    id: String,
    name: String,
    is_microsoft: bool,
    microsoft_uuid: Option<String>,
    microsoft_xuid: Option<String>,
    icon_url: Option<String>,
    created_at: String,
    last_played: Option<String>,
    play_time: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GameVersion {
    id: String,
    name: String,
    type_: String,
    url: Option<String>,
    release_time: Option<String>,
    is_installed: bool,
    installed_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
enum Theme {
    Dark,
    Light,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Dark
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Config {
    theme: Theme,
    memory_mb: String,
}

// ============================================================================
// Приложение
// ============================================================================

pub struct DLauncher {
    // Вводники
    nickname_input: String,
    password_input: String,
    memory_input: String,

    // Состояние
    is_logged_in: bool,
    show_microsoft_login: bool,
    microsoft_auth_url: String,
    show_fps: bool,
    show_about: bool,
    selected_profile_index: usize,
    expanded_versions: HashSet<usize>,
    collapsed_versions: HashSet<usize>,

    // Данные
    profiles: Vec<GameProfile>,
    selected_profile: Option<GameProfile>,
    versions: Vec<GameVersion>,
    versions_folder: PathBuf,

    // Загрузка
    is_loading: bool,
    loading_progress: f32,
    loading_text: String,

    // Текстуры
    logo_texture: Option<TextureHandle>,

    // Процесс
    running_process: Option<std::process::Child>,

    // Тема
    current_theme: Theme,
}

impl DLauncher {
    pub fn new() -> Self {
        let app_data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DLauncher");

        fs::create_dir_all(&app_data_dir).ok();
        fs::create_dir_all(app_data_dir.join("profiles")).ok();
        fs::create_dir_all(app_data_dir.join("versions")).ok();
        fs::create_dir_all(app_data_dir.join("assets")).ok();

        let versions_folder = app_data_dir.join("versions");

        let profiles_path = app_data_dir.join("profiles").join("profiles.json");
        let profiles = if profiles_path.exists() {
            serde_json::from_str(
                &fs::read_to_string(&profiles_path).unwrap_or_default(),
            )
            .unwrap_or_default()
        } else {
            vec![]
        };

        let theme_path = app_data_dir.join("config.json");
        let current_theme = if theme_path.exists() {
            serde_json::from_str::<Config>(&fs::read_to_string(&theme_path).unwrap_or_default())
                .map(|c| c.theme)
                .unwrap_or(Theme::Dark)
        } else {
            Theme::Dark
        };

        Self {
            nickname_input: String::new(),
            password_input: String::new(),
            memory_input: "4096".to_string(),
            is_logged_in: false,
            show_microsoft_login: false,
            microsoft_auth_url: String::new(),
            show_fps: true,
            show_about: false,
            selected_profile_index: 0,
            expanded_versions: HashSet::new(),
            collapsed_versions: HashSet::new(),
            profiles,
            selected_profile: None,
            versions: vec![],
            versions_folder,
            is_loading: false,
            loading_progress: 0.0,
            loading_text: String::new(),
            logo_texture: None,
            running_process: None,
            current_theme,
        }
    }
}

impl eframe::App for DLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint();

        egui::CentralArea::default().show(ctx, |ui| {
            if self.running_process.is_some() {
                self.draw_running_ui(ui);
            } else {
                self.draw_main_ui(ui);
            }
        });
    }

    fn on_exit(&mut self, _locked_rc: eframe::LockedRc<egui::Context>) {
        self.save_profiles();
        self.save_config();
        if let Some(mut child) = self.running_process.take() {
            child.kill().ok();
        }
    }
}

impl DLauncher {
    fn draw_main_ui(&mut self, ui: &mut Ui) {
        let bg_color = match self.current_theme {
            Theme::Dark => Color32::from_rgb(20, 17, 13),
            Theme::Light => Color32::from_rgb(245, 245, 240),
        };

        ui.painter().rect_filled(ui.available_rect_before_wrap(), egui::Rounding::same(0.0), bg_color);

        // Боковая панель
        let sidebar_width = 280.0;
        ui.allocate_ui_with_width(sidebar_width, |ui| {
            self.draw_sidebar(ui);
        });

        // Основной контент
        ui.allocate_ui_with_width(ui.available_size().x - sidebar_width, |ui| {
            self.draw_content(ui);
        });
    }

    fn draw_sidebar(&mut self, ui: &mut Ui) {
        let sidebar_bg = match self.current_theme {
            Theme::Dark => Color32::from_rgb(25, 20, 15),
            Theme::Light => Color32::from_rgb(235, 235, 230),
        };

        ui.painter().rect_filled(ui.available_rect_before_wrap(), egui::Rounding::same(8.0), sidebar_bg);

        ui.vertical(|ui| {
            ui.spacing_mut().scroll_offset = 0.0;

            if !self.is_logged_in {
                self.draw_sidebar_not_logged_in(ui);
            } else {
                self.draw_sidebar_logged_in(ui);
            }
        });
    }

    fn draw_sidebar_not_logged_in(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);

            // Логотип
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.colored_label(RichText::new("D").size(36.0).color(MC_GOLD));
                ui.colored_label(RichText::new("Launcher").size(20.0).color(MC_CREAM));
            });

            ui.add_space(30.0);

            ui.label(
                RichText::new("🎮 Minecraft")
                    .size(18.0)
                    .color(MC_CREAM),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Войдите, чтобы начать")
                    .size(14.0)
                    .color(MC_GRAY),
            );

            ui.add_space(25.0);

            // Кнопки входа
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;

                if ui.button(
                    RichText::new("🔑 Microsoft")
                        .size(14.0)
                        .color(Color32::WHITE),
                    egui::Ui::button_size(ui, egui::vec2(120.0, 40.0)),
                )
                .clicked()
                {
                    self.show_microsoft_login = true;
                    self.generate_microsoft_auth_url();
                }

                if ui.button(
                    RichText::new("👤 Локальный")
                        .size(14.0)
                        .color(MC_GOLD),
                    egui::Ui::button_size(ui, egui::vec2(120.0, 40.0)),
                )
                .clicked()
                {
                    // Локальный вход - просто создать профиль
                    self.is_logged_in = true;
                }
            });
        });
    }

    fn draw_sidebar_logged_in(&mut self, ui: &mut Ui) {
        ui.add_space(15.0);

        // Заголовок
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.colored_label(RichText::new("D").size(24.0).color(MC_GOLD));
            ui.colored_label(RichText::new("Launcher").size(16.0).color(MC_CREAM));
        });

        ui.add_space(15.0);
        ui.horizontal_line(MC_GRAY);
        ui.add_space(12.0);

        if self.is_logged_in {
            // Профили
            ui.label(
                RichText::new("👤 Профили")
                    .size(14.0)
                    .color(MC_GOLD)
                    .strong(),
            );
            ui.add_space(8.0);
            self.draw_profile_list(ui);
            ui.add_space(12.0);

            // Версии
            ui.label(
                RichText::new("📦 Версии")
                    .size(14.0)
                    .color(MC_GOLD)
                    .strong(),
            );
            ui.add_space(8.0);
            self.draw_versions_in_sidebar(ui);
            ui.add_space(12.0);

            // Настройки
            ui.horizontal_line(MC_GRAY);
            ui.add_space(12.0);
            ui.label(
                RichText::new("⚙️ Настройки")
                    .size(14.0)
                    .color(MC_GOLD)
                    .strong(),
            );
            ui.add_space(8.0);
            self.draw_settings_in_sidebar(ui);
        }

        ui.add_space(10.0);
        ui.horizontal_line(MC_GRAY);
        ui.add_space(8.0);

        // Нижняя панель информации
        ui.horizontal(|ui| {
            let version = env!("CARGO_PKG_VERSION");
            ui.label(
                RichText::new(format!("v{}", version))
                    .size(11.0)
                    .color(MC_GRAY),
            );
            ui.allocate_space(Vec2::new(ui.available_size().x - 80.0, 0.0));
            ui.label(
                RichText::new("Память: {} MB")
                    .size(11.0)
                    .color(MC_GRAY)
                    .update_text(|t| t.replace("{}", &self.memory_input)),
            );
        });
    }

    fn draw_profile_list(&mut self, ui: &mut Ui) {
        if self.profiles.is_empty() {
            ui.label(
                RichText::new("Нет профилей")
                    .size(12.0)
                    .color(MC_GRAY),
            );
            return;
        }

        for (i, profile) in self.profiles.iter().enumerate() {
            let is_selected = self.selected_profile_index == i;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                let bg_color = if is_selected {
                    MC_GOLD.with_alpha(0.25)
                } else {
                    Color32::TRANSPARENT
                };

                let btn_rect = ui.button(RichText::new("").size(10.0)).rect;
                ui.painter().rect_filled(btn_rect, egui::Rounding::same(5.0), bg_color);

                let text_color = if is_selected { MC_GOLD } else { MC_CREAM };
                let text_size = if is_selected { 13.0 } else { 12.0 };

                if ui.button(
                    RichText::new(format!("{} {}", profile.name, if profile.is_microsoft { "🔗" } else { "" }))
                        .size(text_size)
                        .color(text_color),
                    egui::Ui::button_size(ui, egui::vec2(190.0, is_selected ? 38.0 : 33.0)),
                )
                .clicked()
                {
                    self.selected_profile_index = i;
                    self.selected_profile = Some(profile.clone());
                }

                if is_selected {
                    ui.small_button("✏️").on_disabled();
                    ui.small_button("🗑").on_disabled();
                }
            });

            ui.add_space(3.0);
        }
    }

    fn draw_versions_in_sidebar(&mut self, ui: &mut Ui) {
        if self.versions.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(10.0);
                ui.horizontal_centered(|ui| {
                    if ui.button(
                        RichText::new("📁 +")
                            .size(14.0)
                            .color(MC_GOLD),
                        egui::Ui::button_size(ui, egui::vec2(80.0, 30.0)),
                    )
                    .clicked()
                    {
                        self.open_versions_folder();
                        self.load_versions();
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Добавить версию")
                        .size(11.0)
                        .color(MC_GRAY),
                );
                ui.add_space(10.0);
            });
        } else {
            // Список версий
            for (i, version) in self.versions.iter().enumerate() {
                let is_expanded = self.expanded_versions.contains(&i);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let icon = match version.type_.as_str() {
                        "release" => "🟢",
                        "snapshot" => "🟡",
                        _ => "🔴",
                    };

                    let status = if version.is_installed { "✅" } else { "❌" };

                    let is_selected = self.selected_profile_index == i;

                    let bg_color = if is_selected {
                        MC_GOLD.with_alpha(0.2)
                    } else {
                        Color32::TRANSPARENT
                    };

                    ui.painter().rect_filled(
                        ui.button(RichText::new("").size(5.0)).rect,
                        egui::Rounding::same(4.0),
                        bg_color,
                    );

                    if ui.button(
                        RichText::new(format!("{} {} {}", icon, version.name, status))
                            .size(12.0)
                            .color(if is_selected { MC_GOLD } else { MC_CREAM }),
                        egui::Ui::button_size(ui, egui::vec2(190.0, 28.0)),
                    )
                    .clicked()
                    {
                        self.selected_profile_index = i;
                        self.expanded_versions.insert(i);
                    }
                });

                ui.add_space(2.0);
            }

            ui.add_space(5.0);
            ui.horizontal_centered(|ui| {
                if ui.small_button("+").clicked() {
                    self.open_versions_folder();
                    self.load_versions();
                }
            });
        }
    }

    fn draw_settings_in_sidebar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button(
                RichText::new("🌙 Тёмная")
                    .size(12.0)
                    .color(MC_CREAM),
                egui::Ui::button_size(ui, egui::vec2(90.0, 30.0)),
            )
            .clicked()
            {
                self.current_theme = Theme::Light;
                self.save_config();
            }
            if ui.button(
                RichText::new("☀️ Светлая")
                    .size(12.0)
                    .color(MC_CREAM),
                egui::Ui::button_size(ui, egui::vec2(90.0, 30.0)),
            )
            .clicked()
            {
                self.current_theme = Theme::Dark;
                self.save_config();
            }
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Память:").size(12.0).color(MC_GOLD));
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.text_edit_singleline(&mut self.memory_input)
                .float_length(60.0);
        });

        ui.add_space(8.0);

        ui.checkbox(&mut self.show_fps, "FPS");

        ui.add_space(8.0);

        if ui.button(
            RichText::new("ℹ О программе")
                .size(12.0)
                .color(MC_GOLD),
            egui::Ui::button_size(ui, egui::vec2(100.0, 30.0)),
        )
        .clicked()
        {
            self.show_about = true;
            if self.show_about {
                ui.close();
            }
        }
    }

    fn draw_content(&mut self, ui: &mut Ui) {
        if !self.is_logged_in {
            self.draw_login_ui(ui);
        } else {
            self.draw_library_ui(ui);
        }

        // Панель загрузки внизу
        if self.is_loading {
            self.draw_loading_bar(ui);
        }
    }

    fn draw_login_ui(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.add_space(30.0);

                // Заголовок
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.colored_label(RichText::new("D").size(44.0).color(MC_GOLD));
                    ui.colored_label(RichText::new("Launcher").size(28.0).color(MC_CREAM));
                    ui.separator(egui::Stroke::new(1.5, MC_GOLD));
                });

                ui.add_space(40.0);

                if self.show_microsoft_login {
                    self.draw_microsoft_login_ui(ui);
                } else {
                    self.draw_local_login_ui(ui);
                }
            });
        });
    }

    fn draw_local_login_ui(&mut self, ui: &mut Ui) {
        ui.group(egui::Group::new("local_login").header(
            RichText::new("Локальная игра")
                .size(20.0)
                .color(MC_CREAM),
        ));

        ui.spacing_mut().indent(20.0);

        ui.add_space(15.0);

        // Поле никнейма
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 15.0;
            ui.label(RichText::new("Никнейм:").size(14.0).color(MC_GOLD));
            ui.text_edit_singleline(&mut self.nickname_input)
                .hint_text("Введите имя игрока");
        });

        ui.add_space(12.0);

        // Поле пароля
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 15.0;
            ui.label(RichText::new("Пароль:").size(14.0).color(MC_GOLD));
            ui.text_edit_singleline(&mut self.password_input)
                .hint_text("Для локальной игры не нужен");
        });

        ui.add_space(25.0);

        // Кнопка запуска
        if ui.button(
            RichText::new("▶ Создать профиль и войти")
                .size(18.0)
                .color(MC_DARK_BROWN),
            egui::Ui::button_size(ui, egui::vec2(220.0, 48.0)),
        )
        .clicked()
        && !self.nickname_input.is_empty()
        {
            self.create_local_profile();
            self.is_logged_in = true;
        }

        ui.add_space(10.0);

        if self.nickname_input.is_empty() {
            ui.label(
                RichText::new("Введите имя для создания профиля")
                    .size(12.0)
                    .color(MC_GRAY),
            );
        }

        ui.spacing_mut().unindent(20.0);
    }

    fn draw_microsoft_login_ui(&mut self, ui: &mut Ui) {
        // Microsoft OAuth UI
        ui.horizontal_centered(|ui| {
            ui.add_space(20.0);

            ui.label(
                RichText::new("🔑 Вход через Microsoft")
                    .size(18.0)
                    .color(MC_GOLD),
            );

            ui.add_space(15.0);

            // Ссылка для авторизации
            ui.add(
                egui::Hyperlink::from_raw_url(
                    egui::url::Url::parse(&self.microsoft_auth_url).unwrap_or_default(),
                )
                .with_text("Перейти на страницу авторизации Microsoft"),
            );

            ui.add_space(15.0);

            // Кнопка скрытия
            if ui.small_button("← Назад").clicked() {
                self.show_microsoft_login = false;
            }
        });
    }

    fn draw_library_ui(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.add_space(20.0);

                // Заголовок
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.colored_label(RichText::new("D").size(40.0).color(MC_GOLD));
                    ui.colored_label(RichText::new("Launcher").size(24.0).color(MC_CREAM));
                    ui.separator(egui::Stroke::new(1.5, MC_GOLD));
                });

                ui.add_space(30.0);

                // Карточка профиля
                if let Some(profile) = &self.selected_profile {
                    self.draw_profile_card(ui, profile);
                }

                ui.add_space(25.0);

                // Выбор версии
                self.draw_version_selector(ui);

                ui.add_space(25.0);

                // Память
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Java:").size(14.0).color(MC_GOLD));
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.allocate_space(Vec2::new(80.0, 0.0));
                    ui.label(RichText::new("Java 21+").size(14.0).color(MC_CREAM));
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Память:").size(14.0).color(MC_GOLD));
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.allocate_space(Vec2::new(80.0, 0.0));
                    ui.label(RichText::new(format!("{} MB", self.memory_input)).size(14.0).color(MC_CREAM));
                });

                ui.add_space(30.0);

                // Кнопка запуска
                let button_text = if self.running_process.is_some() {
                    RichText::new("⏹ Остановить Minecraft")
                        .size(20.0)
                        .color(MC_RED)
                } else {
                    RichText::new("▶ Запустить Minecraft")
                        .size(20.0)
                        .color(MC_GOLD)
                };

                if ui.button(button_text, egui::Ui::button_size(ui, egui::vec2(250.0, 55.0))).clicked() {
                    if self.running_process.is_none() {
                        self.start_minecraft();
                    } else {
                        self.stop_minecraft();
                    }
                }

                ui.add_space(15.0);

                // Информация
                if self.versions.is_empty() {
                    ui.horizontal_centered(|ui| {
                        ui.label(
                            RichText::new("📁 Нажмите '+' в боковой панели, чтобы добавить версии")
                                .size(12.0)
                                .color(MC_GRAY),
                        );
                    });
                }
            });
        });
    }

    fn draw_profile_card(&mut self, ui: &mut Ui, profile: &GameProfile) {
        let card_bg = match self.current_theme {
            Theme::Dark => Color32::from_rgb(30, 25, 20),
            Theme::Light => Color32::from_rgb(250, 250, 248),
        };

        ui.group(egui::Group::new("profile_card").header(
            RichText::new(format!("👤 {}", profile.name))
                .size(20.0)
                .color(MC_GOLD),
        ));

        ui.spacing_mut().indent(15.0);

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let info_text = if profile.is_microsoft {
                    "🔗 Microsoft Account"
                } else {
                    "🖥 Локальный профиль"
                };

                ui.label(
                    RichText::new(info_text)
                        .size(12.0)
                        .color(if profile.is_microsoft { MC_GREEN } else { MC_CREAM }),
                );

                ui.allocate_space(Vec2::new(20.0, 0.0));

                if let Some(last_played) = &profile.last_played {
                    ui.label(
                        RichText::new(format!("Последняя игра: {}", last_played))
                            .size(12.0)
                            .color(MC_CREAM),
                    );
                }
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Время игры: {:?}", profile.play_time))
                        .size(12.0)
                        .color(MC_CREAM),
                );
            });
        });

        ui.spacing_mut().unindent(15.0);
    }

    fn draw_version_selector(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Выбранная версия:")
                    .size(15.0)
                    .color(MC_GOLD),
            );
            ui.allocate_space(Vec2::new(10.0, 0.0));

            if self.versions.is_empty() {
                ui.label(
                    RichText::new("Версии не найдены")
                        .size(14.0)
                        .color(MC_GRAY),
                );
            } else {
                let version = &self.versions[self.selected_profile_index.min(self.versions.len() - 1)];

                let icon = match version.type_.as_str() {
                    "release" => "🟢",
                    "snapshot" => "🟡",
                    _ => "🔴",
                };

                ui.label(
                    RichText::new(format!("{} {}", icon, version.name))
                        .size(16.0)
                        .color(MC_GOLD)
                        .strong(),
                );
            }
        });
    }

    fn draw_running_ui(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(
            ui.available_rect_before_wrap(),
            egui::Rounding::same(0.0),
            MC_DARK_BROWN,
        );

        ui.vertical_centered(|ui| {
            ui.spacing_mut().vertical = 20.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 15.0;
                ui.colored_label(RichText::new("🎮").size(40.0).color(MC_GOLD));
                ui.colored_label(RichText::new("Minecraft запущен").size(24.0).color(MC_CREAM));
            });

            ui.add_space(30.0);

            ui.label(
                RichText::new("Игра работает")
                    .size(16.0)
                    .color(MC_CREAM),
            );

            ui.add_space(40.0);

            if ui.button(
                RichText::new("⏹ Остановить")
                    .size(18.0)
                    .color(MC_RED),
                egui::Ui::button_size(ui, egui::vec2(150.0, 45.0)),
            )
            .clicked()
            {
                self.stop_minecraft();
            }
        });
    }

    fn draw_loading_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.allocate_space(Vec2::new(30.0, 0.0));

            // Фон
            let bar_width = 200.0;
            let bar_height = 8.0;
            let bar_rect = egui::Rect::from_min_size(ui.cursor(), Vec2::new(bar_width, bar_height));

            ui.painter().rect_filled(bar_rect, egui::Rounding::same(4.0), MC_DARK_BROWN);

            // Прогресс
            let progress_width = bar_width * self.loading_progress;
            let progress_rect = egui::Rect::from_min_max(
                bar_rect.min,
                egui::pos2(bar_rect.min.x + progress_width, bar_rect.max.y),
            );

            ui.painter().rect_filled(progress_rect, egui::Rounding::same(4.0), MC_GOLD);

            ui.allocate_space(Vec2::new(bar_width, 0.0));

            ui.label(
                RichText::new(format!("{:.0}%", self.loading_progress * 100.0))
                    .size(11.0)
                    .color(MC_CREAM),
            );

            ui.allocate_space(Vec2::new(30.0, 0.0));
        });

        ui.add_space(2.0);

        if !self.loading_text.is_empty() {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new(&self.loading_text)
                        .size(11.0)
                        .color(MC_GRAY),
                );
            });
        }
    }

    fn save_profiles(&mut self) {
        let app_data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DLauncher");
        let profiles_path = app_data_dir.join("profiles").join("profiles.json");

        if let Ok(json) = serde_json::to_string_pretty(&self.profiles) {
            fs::write(&profiles_path, json).ok();
        }
    }

    fn save_config(&mut self) {
        let app_data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DLauncher");
        let config_path = app_data_dir.join("config.json");

        let config = Config {
            theme: self.current_theme,
            memory_mb: self.memory_input.clone(),
        };

        if let Ok(json) = serde_json::to_string_pretty(&config) {
            fs::write(&config_path, json).ok();
        }
    }

    fn create_local_profile(&mut self) {
        let profile = GameProfile {
            id: Uuid::new_v4().to_string(),
            name: self.nickname_input.clone(),
            is_microsoft: false,
            microsoft_uuid: None,
            microsoft_xuid: None,
            icon_url: None,
            created_at: Utc::now().to_rfc3339(),
            last_played: None,
            play_time: 0,
        };

        self.profiles.push(profile);
        self.save_profiles();

        self.selected_profile_index = self.profiles.len() - 1;
        self.selected_profile = Some(self.profiles.last().unwrap().clone());
    }

    fn generate_microsoft_auth_url(&mut self) {
        let client_id = "00000000402b5328";
        let redirect_uri = "https://localhost";
        let scope = "XboxLive.signin offline_access";

        self.microsoft_auth_url = format!(
            "{}?client_id={}&response_type=code&redirect_uri={}&scope={}",
            MICROSOFT_AUTH_URL, client_id, redirect_uri, scope
        );
    }

    fn start_minecraft(&mut self) {
        info!("Запуск Minecraft...");

        if let Some(profile) = &self.selected_profile {
            if self.versions.is_empty() {
                warn!("Нет доступных версий!");
                self.loading_text = "Нет версий";
                self.is_loading = true;
                self.loading_progress = 1.0;
                return;
            }

            let version_index = self.selected_profile_index.min(self.versions.len() - 1);
            let version = &self.versions[version_index];

            if !version.is_installed {
                warn!("Версия не установлена!");
                self.loading_text = "Версия не установлена";
                self.is_loading = true;
                self.loading_progress = 1.0;
                return;
            }

            if let Some(installed_path) = &version.installed_path {
                let app_data_dir = dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("DLauncher");

                let game_dir = app_data_dir.join("versions").join(&version.name);
                fs::create_dir_all(&game_dir).ok();

                let memory = self.memory_input.parse::<u32>().unwrap_or(4096);
                let memory_start = (memory / 2).max(1024);

                let launch_script = if cfg!(target_os = "windows") {
                    format!(
                        r#"@echo off
cd /d "{game_dir}"
java -Xmx{mb}M -Xms{start}M -jar "{jar}" --username "{user}" --version "{ver}"
pause"#,
                        game_dir = game_dir.display(),
                        mb = memory,
                        start = memory_start,
                        jar = installed_path.display(),
                        user = profile.name,
                        ver = version.name,
                    )
                } else {
                    format!(
                        r#"#!/bin/bash
cd "{game_dir}"
java -Xmx{mb}M -Xms{start}M -jar "{jar}" --username "{user}" --version "{ver}"
"#,
                        game_dir = game_dir.display(),
                        mb = memory,
                        start = memory_start,
                        jar = installed_path.display(),
                        user = profile.name,
                        ver = version.name,
                    )
                };

                let script_path = game_dir.join("launch.sh");
                fs::write(&script_path, launch_script).ok();

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&script_path)
                        .ok()
                        .map(|m| m.permissions())
                        .unwrap_or_default();
                    perms.set_mode(0o755);
                    fs::set_permissions(&script_path, perms).ok();
                }

                let child = if cfg!(target_os = "windows") {
                    std::process::Command::new("cmd")
                        .args(["/c", launch_script.as_str()])
                        .spawn()
                        .ok()
                } else {
                    std::process::Command::new("bash")
                        .args([launch_script.as_str()])
                        .spawn()
                        .ok()
                };

                if let Some(child) = child {
                    self.running_process = Some(child);
                    info!("Minecraft запущен!");

                    if let Some(idx) = self.profiles.iter().position(|p| p.id == profile.id) {
                        self.profiles[idx].last_played = Some(Utc::now().to_rfc3339());
                    }
                    self.save_profiles();
                } else {
                    error!("Не удалось запустить Minecraft!");
                    self.loading_text = "Ошибка запуска";
                    self.is_loading = true;
                    self.loading_progress = 1.0;
                }
            }
        }
    }

    fn stop_minecraft(&mut self) {
        if let Some(mut child) = self.running_process.take() {
            child.kill().ok();
            info!("Minecraft остановлен");
        }
    }

    fn open_versions_folder(&mut self) {
        use std::process::Command;

        if cfg!(target_os = "windows") {
            Command::new("explorer")
                .arg(self.versions_folder.to_string_lossy())
                .spawn()
                .ok();
        } else {
            Command::new("xdg-open")
                .arg(&self.versions_folder)
                .spawn()
                .ok();
        }
    }

    fn load_versions(&mut self) {
        info!("Загрузка версий из {:?}", self.versions_folder);
        let mut versions = Vec::new();

        if self.versions_folder.exists() {
            if let Ok(entries) = fs::read_dir(&self.versions_folder) {
                for entry in entries.flatten() {
                    let path = entry.path();

                    if path.extension().map_or(false, |ext| ext == "jar") {
                        if let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) {
                            let version_info = self.parse_version(file_stem);

                            versions.push(GameVersion {
                                id: version_info.id,
                                name: version_info.name,
                                type_: version_info.type_,
                                url: None,
                                release_time: None,
                                is_installed: true,
                                installed_path: Some(path.clone()),
                            });
                        }
                    }
                }
            }
        }

        self.versions = versions;
        info!("Найдено версий: {}", self.versions.len());
    }

    fn parse_version(&self, filename: &str) -> VersionInfo {
        // Парсим версию из имени файла
        let re = regex::Regex::new(r"^(\d+\.\d+(?:\.\d+)?)$").unwrap();

        if let Some(caps) = re.captures(filename) {
            let version = caps.get(1).map(|m| m.as_str()).unwrap_or(filename);

            let type_ = if version.starts_with("1.") {
                "release"
            } else if version.starts_with("2.") {
                "snapshot"
            } else {
                "unknown"
            };

            VersionInfo {
                id: version.to_string(),
                name: version.to_string(),
                type_: type_.to_string(),
                release_time: None,
            }
        } else {
            VersionInfo {
                id: filename.to_string(),
                name: filename.to_string(),
                type_: "unknown".to_string(),
                release_time: None,
            }
        }
    }
}

#[derive(Debug, Default)]
struct VersionInfo {
    id: String,
    name: String,
    type_: String,
    release_time: Option<String>,
}
