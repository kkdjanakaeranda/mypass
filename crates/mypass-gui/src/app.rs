//! Elm-architecture (`State`, `Message`, `update`, `view`, `subscription`)
//! implementation for the `MyPass` desktop application.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use arboard::Clipboard;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, pick_list, progress_bar, row, scrollable,
    slider, text, text_input, Space,
};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use mypass_core::{
    audit_vault, current_totp, estimate_strength, generate_password, AtomicFileStorage, Category,
    EntryId, EntryUpdate, KdfParams, PasswordGeneratorConfig, SecretString, VaultEntry,
    VaultSession, VaultStorage,
};
use rfd::FileDialog;
use zeroize::Zeroize;

use crate::config::AppConfig;
use crate::theme;

const AUTO_LOCK_SECONDS: u64 = 300;
const CLIPBOARD_CLEAR_SECONDS: u64 = 20;

/// Root application state.
pub struct MyPassApp {
    config: AppConfig,
    screen: Screen,
    status_message: Option<StatusBanner>,
    idle_seconds: u64,
    clipboard_countdown: Option<(u64, SecretString)>,
}

enum Screen {
    Locked(LockedState),
    Unlocked(Box<UnlockedState>),
}

struct LockedState {
    vault_path: PathBuf,
    vault_exists: bool,
    master_password: String,
    confirm_password: String,
    show_password: bool,
}

/// Sidebar filter selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarFilter {
    All,
    Favorites,
    Category(Category),
}

struct UnlockedState {
    session: VaultSession<AtomicFileStorage>,
    vault_path: PathBuf,
    search_query: String,
    filter: SidebarFilter,
    selected_entry: Option<EntryId>,
    show_detail_password: bool,
    panel: RightPanel,
    confirm_delete: bool,
}

enum RightPanel {
    ViewEntry,
    EditForm(EntryForm),
    Generator(GeneratorState),
    HealthAudit,
    ChangeMasterPassword(ChangePasswordForm),
}

#[derive(Default)]
struct EntryForm {
    editing_id: Option<EntryId>,
    title: String,
    username: String,
    password: String,
    url: String,
    notes: String,
    totp_secret: String,
    category: Category,
    show_password: bool,
}

struct GeneratorState {
    config: PasswordGeneratorConfig,
    generated: Option<SecretString>,
}

#[derive(Default)]
struct ChangePasswordForm {
    current: String,
    new_password: String,
    confirm: String,
}

struct StatusBanner {
    text: String,
    is_error: bool,
}

/// All user and timer events handled by [`MyPassApp::update`].
#[derive(Debug, Clone)]
pub enum Message {
    // Auth & Multi-Vault
    MasterPasswordChanged(String),
    ConfirmPasswordChanged(String),
    ToggleShowAuthPassword(bool),
    SubmitAuth,
    BrowseOpenVault,
    BrowseNewVault,
    SwitchRecentVault(PathBuf),

    // Workspace navigation & filtering
    SearchChanged(String),
    FilterSelected(SidebarFilter),
    SelectEntry(EntryId),
    LockVault,
    ToggleTheme,

    // Entry CRUD, Detail UX & Clipboard
    ToggleDetailPassword,
    ToggleFavorite(EntryId),
    OpenUrl(String),
    StartNewEntry,
    StartEditEntry(EntryId),
    FormTitleChanged(String),
    FormUsernameChanged(String),
    FormPasswordChanged(String),
    FormUrlChanged(String),
    FormNotesChanged(String),
    FormTotpChanged(String),
    FormCategoryChanged(Category),
    FormToggleShowPassword(bool),
    FormGeneratePassword,
    SaveEntryForm,
    CancelForm,
    RequestDeleteEntry,
    ConfirmDeleteEntry,
    CancelDeleteEntry,
    CopyText {
        label: &'static str,
        value: String,
        is_secret: bool,
    },

    // Password Generator panel
    OpenGenerator,
    GenLengthChanged(f32),
    GenUppercaseToggled(bool),
    GenLowercaseToggled(bool),
    GenDigitsToggled(bool),
    GenSymbolsToggled(bool),
    GenAmbiguousToggled(bool),
    GeneratePasswordNow,

    // Security Audit & Master password rotation
    OpenHealthAudit,
    OpenChangePassword,
    CurrentMasterChanged(String),
    NewMasterChanged(String),
    ConfirmNewMasterChanged(String),
    SubmitChangeMasterPassword,

    // Background 1-second tick for auto-lock & clipboard auto-clear
    Tick,
}

impl MyPassApp {
    /// Initializes the application from persisted non-secret config.
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load();
        let vault_path = config.last_vault_path.clone();
        let vault_exists = AtomicFileStorage::new(&vault_path).exists();

        let app = Self {
            config,
            screen: Screen::Locked(LockedState {
                vault_path,
                vault_exists,
                master_password: String::new(),
                confirm_password: String::new(),
                show_password: false,
            }),
            status_message: None,
            idle_seconds: 0,
            clipboard_countdown: None,
        };
        (app, Task::none())
    }

    /// Window title.
    #[must_use]
    pub fn title(&self) -> String {
        match &self.screen {
            Screen::Locked(state) => {
                let name = file_label(&state.vault_path);
                format!("MyPass — Locked ({name})")
            }
            Screen::Unlocked(state) => {
                let name = file_label(&state.vault_path);
                format!("MyPass — {name}")
            }
        }
    }

    /// Active theme (Dark or Light).
    #[must_use]
    pub const fn theme(&self) -> Theme {
        if self.config.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    /// 1-second timer subscription when unlocked or holding a clipboard countdown.
    pub fn subscription(&self) -> Subscription<Message> {
        let needs_tick =
            matches!(self.screen, Screen::Unlocked(_)) || self.clipboard_countdown.is_some();
        if needs_tick {
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        }
    }

    /// Handles all [`Message`] transitions.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(message, Message::Tick) {
            self.idle_seconds = 0;
        }

        match message {
            Message::Tick => self.handle_tick(),
            Message::ToggleTheme => {
                self.config.dark_mode = !self.config.dark_mode;
                self.config.save();
            }
            Message::BrowseOpenVault => self.handle_browse_vault(false),
            Message::BrowseNewVault => self.handle_browse_vault(true),
            Message::SwitchRecentVault(path) => self.switch_vault_path(path),
            Message::CopyText {
                label,
                value,
                is_secret,
            } => self.handle_copy(label, value, is_secret),
            Message::OpenUrl(url) => self.handle_open_url(&url),
            _ => match &mut self.screen {
                Screen::Locked(_) => self.update_locked(message),
                Screen::Unlocked(_) => self.update_unlocked(message),
            },
        }
        Task::none()
    }

    fn update_locked(&mut self, message: Message) {
        let Screen::Locked(locked) = &mut self.screen else {
            return;
        };

        match message {
            Message::MasterPasswordChanged(val) => locked.master_password = val,
            Message::ConfirmPasswordChanged(val) => locked.confirm_password = val,
            Message::ToggleShowAuthPassword(show) => locked.show_password = show,
            Message::SubmitAuth => {
                let path = locked.vault_path.clone();
                let exists = locked.vault_exists;
                let mut pw = std::mem::take(&mut locked.master_password);
                let mut confirm = std::mem::take(&mut locked.confirm_password);

                let result = if exists {
                    let secret = SecretString::new(pw.clone());
                    pw.zeroize();
                    confirm.zeroize();
                    VaultSession::unlock(AtomicFileStorage::new(&path), &secret)
                } else if pw != confirm {
                    pw.zeroize();
                    confirm.zeroize();
                    self.set_error("Master passwords do not match.");
                    return;
                } else {
                    let secret = SecretString::new(pw.clone());
                    pw.zeroize();
                    confirm.zeroize();
                    VaultSession::create_new(
                        AtomicFileStorage::new(&path),
                        &secret,
                        KdfParams::DEFAULT,
                    )
                };

                match result {
                    Ok(session) => {
                        self.config.record_vault(&path);
                        let first_id = session.vault().search("", None).first().map(|e| e.id());
                        self.screen = Screen::Unlocked(Box::new(UnlockedState {
                            session,
                            vault_path: path,
                            search_query: String::new(),
                            filter: SidebarFilter::All,
                            selected_entry: first_id,
                            show_detail_password: false,
                            panel: RightPanel::ViewEntry,
                            confirm_delete: false,
                        }));
                        self.status_message = None;
                    }
                    Err(err) => self.set_error(err.to_string()),
                }
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_lines)]
    fn update_unlocked(&mut self, message: Message) {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            return;
        };

        match message {
            Message::LockVault => self.lock_now(),
            Message::SearchChanged(q) => {
                unlocked.search_query = q;
                unlocked.confirm_delete = false;
            }
            Message::FilterSelected(filter) => {
                unlocked.filter = filter;
                unlocked.confirm_delete = false;
            }
            Message::SelectEntry(id) => {
                unlocked.selected_entry = Some(id);
                unlocked.show_detail_password = false;
                unlocked.panel = RightPanel::ViewEntry;
                unlocked.confirm_delete = false;
            }
            Message::ToggleDetailPassword => {
                unlocked.show_detail_password = !unlocked.show_detail_password;
            }
            Message::ToggleFavorite(id) => match unlocked.session.toggle_favorite(id) {
                Ok(is_fav) => {
                    self.set_info(if is_fav {
                        "Added to favorites."
                    } else {
                        "Removed from favorites."
                    });
                }
                Err(err) => self.set_error(err.to_string()),
            },
            Message::StartNewEntry => {
                unlocked.panel = RightPanel::EditForm(EntryForm::default());
                unlocked.confirm_delete = false;
            }
            Message::StartEditEntry(id) => {
                if let Some(entry) = unlocked.session.vault().get_entry(id) {
                    unlocked.panel = RightPanel::EditForm(EntryForm {
                        editing_id: Some(id),
                        title: entry.title().to_owned(),
                        username: entry.username().to_owned(),
                        password: entry.password().expose().to_owned(),
                        url: entry.url().unwrap_or_default().to_owned(),
                        notes: entry.notes().map_or_default(|n| n.expose().to_owned()),
                        totp_secret: entry
                            .totp_secret()
                            .map_or_default(|t| t.expose().to_owned()),
                        category: entry.category(),
                        show_password: false,
                    });
                    unlocked.confirm_delete = false;
                }
            }
            Message::FormTitleChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.title = v;
                }
            }
            Message::FormUsernameChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.username = v;
                }
            }
            Message::FormPasswordChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.password = v;
                }
            }
            Message::FormUrlChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.url = v;
                }
            }
            Message::FormNotesChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.notes = v;
                }
            }
            Message::FormTotpChanged(v) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.totp_secret = v;
                }
            }
            Message::FormCategoryChanged(cat) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.category = cat;
                }
            }
            Message::FormToggleShowPassword(show) => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    form.show_password = show;
                }
            }
            Message::FormGeneratePassword => {
                if let RightPanel::EditForm(form) = &mut unlocked.panel {
                    match generate_password(&PasswordGeneratorConfig::default()) {
                        Ok(pw) => pw.expose().clone_into(&mut form.password),
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::SaveEntryForm => self.save_entry_form(),
            Message::CancelForm => unlocked.panel = RightPanel::ViewEntry,
            Message::RequestDeleteEntry => unlocked.confirm_delete = true,
            Message::CancelDeleteEntry => unlocked.confirm_delete = false,
            Message::ConfirmDeleteEntry => {
                if let Some(id) = unlocked.selected_entry {
                    match unlocked.session.remove_entry(id) {
                        Ok(_) => {
                            unlocked.selected_entry =
                                filtered_entries(unlocked).first().map(|e| e.id());
                            unlocked.show_detail_password = false;
                            unlocked.confirm_delete = false;
                            unlocked.panel = RightPanel::ViewEntry;
                            self.set_info("Entry deleted.");
                        }
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::OpenGenerator => {
                let cfg = PasswordGeneratorConfig::default();
                let generated = generate_password(&cfg).ok();
                unlocked.panel = RightPanel::Generator(GeneratorState {
                    config: cfg,
                    generated,
                });
            }
            Message::GenLengthChanged(len) => {
                if let RightPanel::Generator(gen_state) = &mut unlocked.panel {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    {
                        gen_state.config.length = (len.round() as usize).clamp(8, 64);
                    }
                    gen_state.generated = generate_password(&gen_state.config).ok();
                }
            }
            Message::GenUppercaseToggled(v) => self.update_gen_flag(|c| c.uppercase = v),
            Message::GenLowercaseToggled(v) => self.update_gen_flag(|c| c.lowercase = v),
            Message::GenDigitsToggled(v) => self.update_gen_flag(|c| c.digits = v),
            Message::GenSymbolsToggled(v) => self.update_gen_flag(|c| c.symbols = v),
            Message::GenAmbiguousToggled(v) => self.update_gen_flag(|c| c.exclude_ambiguous = v),
            Message::GeneratePasswordNow => {
                if let RightPanel::Generator(gen_state) = &mut unlocked.panel {
                    match generate_password(&gen_state.config) {
                        Ok(pw) => gen_state.generated = Some(pw),
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::OpenHealthAudit => {
                unlocked.panel = RightPanel::HealthAudit;
            }
            Message::OpenChangePassword => {
                unlocked.panel = RightPanel::ChangeMasterPassword(ChangePasswordForm::default());
            }
            Message::CurrentMasterChanged(v) => {
                if let RightPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.current = v;
                }
            }
            Message::NewMasterChanged(v) => {
                if let RightPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.new_password = v;
                }
            }
            Message::ConfirmNewMasterChanged(v) => {
                if let RightPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.confirm = v;
                }
            }
            Message::SubmitChangeMasterPassword => self.submit_change_master_password(),
            _ => {}
        }
    }

    fn save_entry_form(&mut self) {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            return;
        };
        let RightPanel::EditForm(form) = &mut unlocked.panel else {
            return;
        };

        let url = (!form.url.trim().is_empty()).then(|| form.url.trim().to_owned());
        let notes = (!form.notes.trim().is_empty()).then(|| SecretString::new(form.notes.clone()));
        let totp_secret = (!form.totp_secret.trim().is_empty())
            .then(|| SecretString::new(form.totp_secret.trim().to_owned()));
        let password = SecretString::new(form.password.clone());

        let res = match form.editing_id {
            Some(id) => unlocked
                .session
                .update_entry(
                    id,
                    EntryUpdate {
                        title: form.title.clone(),
                        username: form.username.clone(),
                        password,
                        url,
                        notes,
                        totp_secret,
                        category: form.category,
                    },
                )
                .map(|()| id),
            None => VaultEntry::new(
                form.title.clone(),
                form.username.clone(),
                password,
                url,
                notes,
                form.category,
            )
            .and_then(|mut entry| {
                entry.set_totp_secret(totp_secret);
                unlocked.session.add_entry(entry)
            }),
        };

        match res {
            Ok(id) => {
                unlocked.selected_entry = Some(id);
                unlocked.show_detail_password = false;
                unlocked.panel = RightPanel::ViewEntry;
                self.set_info("Vault saved.");
            }
            Err(err) => self.set_error(err.to_string()),
        }
    }

    fn submit_change_master_password(&mut self) {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            return;
        };
        let RightPanel::ChangeMasterPassword(form) = &mut unlocked.panel else {
            return;
        };

        if form.new_password != form.confirm {
            self.set_error("New master passwords do not match.");
            return;
        }

        let cur = SecretString::new(std::mem::take(&mut form.current));
        let next = SecretString::new(std::mem::take(&mut form.new_password));
        form.confirm.zeroize();

        match unlocked.session.change_master_password(&cur, &next) {
            Ok(()) => {
                unlocked.panel = RightPanel::ViewEntry;
                self.set_info("Master password updated.");
            }
            Err(err) => self.set_error(err.to_string()),
        }
    }

    fn update_gen_flag(&mut self, mutate: impl FnOnce(&mut PasswordGeneratorConfig)) {
        if let Screen::Unlocked(unlocked) = &mut self.screen {
            if let RightPanel::Generator(gen_state) = &mut unlocked.panel {
                mutate(&mut gen_state.config);
                if let Ok(pw) = generate_password(&gen_state.config) {
                    gen_state.generated = Some(pw);
                }
            }
        }
    }

    fn handle_tick(&mut self) {
        if matches!(self.screen, Screen::Unlocked(_)) {
            self.idle_seconds = self.idle_seconds.saturating_add(1);
            if self.idle_seconds >= AUTO_LOCK_SECONDS {
                self.lock_now();
                self.set_info("Vault auto-locked due to inactivity.");
            }
        }

        if let Some((remaining, secret)) = self.clipboard_countdown.take() {
            if remaining <= 1 {
                clear_clipboard_if_matches(&secret);
            } else {
                self.clipboard_countdown = Some((remaining - 1, secret));
            }
        }
    }

    fn handle_copy(&mut self, label: &'static str, value: String, is_secret: bool) {
        match Clipboard::new().and_then(|mut cb| cb.set_text(value.clone())) {
            Ok(()) => {
                if is_secret {
                    self.clipboard_countdown =
                        Some((CLIPBOARD_CLEAR_SECONDS, SecretString::new(value)));
                    self.set_info(format!(
                        "{label} copied (auto-clears in {CLIPBOARD_CLEAR_SECONDS}s)."
                    ));
                } else {
                    self.set_info(format!("{label} copied."));
                }
            }
            Err(err) => self.set_error(format!("Clipboard error: {err}")),
        }
    }

    fn handle_open_url(&mut self, url: &str) {
        let trimmed = url.trim();
        let target = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            trimmed.to_owned()
        } else {
            format!("https://{trimmed}")
        };
        if open_url_in_browser(&target) {
            self.set_info(format!("Opened {target}"));
        } else {
            self.set_error("Could not launch browser for URL.");
        }
    }

    fn handle_browse_vault(&mut self, create_mode: bool) {
        let dialog = FileDialog::new()
            .add_filter("MyPass Vault", &["mypass"])
            .set_file_name("personal.mypass");
        let chosen = if create_mode {
            dialog.save_file()
        } else {
            dialog.pick_file()
        };
        if let Some(path) = chosen {
            self.switch_vault_path(path);
        }
    }

    fn switch_vault_path(&mut self, path: PathBuf) {
        self.lock_now();
        let exists = AtomicFileStorage::new(&path).exists();
        self.config.record_vault(&path);
        self.screen = Screen::Locked(LockedState {
            vault_path: path,
            vault_exists: exists,
            master_password: String::new(),
            confirm_password: String::new(),
            show_password: false,
        });
        self.status_message = None;
    }

    fn lock_now(&mut self) {
        let placeholder = Screen::Locked(LockedState {
            vault_path: self.config.last_vault_path.clone(),
            vault_exists: AtomicFileStorage::new(&self.config.last_vault_path).exists(),
            master_password: String::new(),
            confirm_password: String::new(),
            show_password: false,
        });
        let previous = std::mem::replace(&mut self.screen, placeholder);
        if let Screen::Unlocked(unlocked) = previous {
            let storage = unlocked.session.lock();
            let path = storage.path().to_path_buf();
            let exists = storage.exists();
            self.screen = Screen::Locked(LockedState {
                vault_path: path,
                vault_exists: exists,
                master_password: String::new(),
                confirm_password: String::new(),
                show_password: false,
            });
        }
        self.idle_seconds = 0;
    }

    fn set_info(&mut self, msg: impl Into<String>) {
        self.status_message = Some(StatusBanner {
            text: msg.into(),
            is_error: false,
        });
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.status_message = Some(StatusBanner {
            text: msg.into(),
            is_error: true,
        });
    }

    /// Renders the active screen.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let body = match &self.screen {
            Screen::Locked(locked) => self.view_locked(locked),
            Screen::Unlocked(unlocked) => self.view_unlocked(unlocked),
        };

        let status_bar: Element<'_, Message> = if let Some(banner) = &self.status_message {
            let color = if banner.is_error {
                iced::Color::from_rgb(0.95, 0.36, 0.36)
            } else {
                iced::Color::from_rgb(0.24, 0.82, 0.52)
            };
            container(text(&banner.text).size(13).color(color))
                .style(theme::sidebar_style)
                .padding([8, 16])
                .width(Length::Fill)
                .into()
        } else {
            Space::with_height(0).into()
        };

        container(column![body, status_bar].height(Length::Fill))
            .style(theme::app_bg_style)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_locked<'a>(&'a self, locked: &'a LockedState) -> Element<'a, Message> {
        let heading = if locked.vault_exists {
            "Unlock MyPass Vault"
        } else {
            "Create New MyPass Vault"
        };

        let mut card_col = column![
            row![
                container(text("MP").size(16))
                    .style(|_| theme::avatar_badge_style("MyPass"))
                    .padding([8, 12]),
                column![
                    text(heading).size(24),
                    text(format!("Vault: {}", locked.vault_path.display())).size(12),
                ]
                .spacing(2),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text_input("Master password", &locked.master_password)
                .style(theme::styled_input)
                .secure(!locked.show_password)
                .on_input(Message::MasterPasswordChanged)
                .on_submit(Message::SubmitAuth)
                .padding(11),
        ]
        .spacing(12)
        .max_width(440);

        if !locked.vault_exists {
            card_col = card_col
                .push(
                    text_input("Confirm master password", &locked.confirm_password)
                        .style(theme::styled_input)
                        .secure(!locked.show_password)
                        .on_input(Message::ConfirmPasswordChanged)
                        .on_submit(Message::SubmitAuth)
                        .padding(11),
                )
                .push(view_strength_meter(&locked.master_password));
        }

        let action_label = if locked.vault_exists {
            "Unlock Vault"
        } else {
            "Create & Encrypt Vault"
        };

        card_col = card_col
            .push(
                row![
                    checkbox("Show password", locked.show_password)
                        .style(theme::styled_checkbox)
                        .on_toggle(Message::ToggleShowAuthPassword),
                    Space::with_width(Length::Fill),
                    button(text(action_label))
                        .style(theme::primary_button)
                        .on_press(Message::SubmitAuth)
                        .padding([10, 18]),
                ]
                .align_y(Alignment::Center),
            )
            .push(horizontal_rule(1).style(theme::subtle_rule))
            .push(
                row![
                    button("Open .mypass...")
                        .style(theme::secondary_button)
                        .on_press(Message::BrowseOpenVault)
                        .padding([7, 12]),
                    button("New .mypass...")
                        .style(theme::secondary_button)
                        .on_press(Message::BrowseNewVault)
                        .padding([7, 12]),
                    Space::with_width(Length::Fill),
                    button(if self.config.dark_mode {
                        "Light"
                    } else {
                        "Dark"
                    })
                    .style(theme::secondary_button)
                    .on_press(Message::ToggleTheme)
                    .padding([7, 12]),
                ]
                .spacing(8),
            );

        if let Some(recent) = self.view_recent_vaults() {
            card_col = card_col.push(recent);
        }

        let card = container(card_col).style(theme::card_style).padding(24);

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(24)
            .into()
    }

    fn view_recent_vaults(&self) -> Option<Element<'_, Message>> {
        if self.config.recent_vaults.len() <= 1 {
            return None;
        }
        let mut recent_col = column![text("Recent vaults").size(12)].spacing(6);
        for path in &self.config.recent_vaults {
            recent_col = recent_col.push(
                button(text(file_label(path)).size(12))
                    .style(theme::secondary_button)
                    .on_press(Message::SwitchRecentVault(path.clone()))
                    .padding([5, 10]),
            );
        }
        Some(recent_col.into())
    }

    fn view_unlocked<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let top_bar = self.view_top_bar(unlocked);
        let sidebar = view_sidebar(unlocked);
        let entry_list = view_entry_list(unlocked);
        let detail = view_right_panel(unlocked);

        let workspace_body = row![sidebar, entry_list, detail]
            .height(Length::Fill)
            .width(Length::Fill);

        column![top_bar, workspace_body]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    fn view_top_bar<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let remaining_lock = AUTO_LOCK_SECONDS.saturating_sub(self.idle_seconds);
        let mins = remaining_lock / 60;
        let secs = remaining_lock % 60;
        let vault_name = file_label(&unlocked.vault_path);

        let bar = row![
            row![
                container(text("MP").size(13))
                    .style(|_| theme::avatar_badge_style("MyPass"))
                    .padding([5, 9]),
                text("MyPass").size(18),
                container(text(vault_name).size(11))
                    .style(theme::pill_badge_style)
                    .padding([4, 10]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            Space::with_width(Length::Fill),
            container(text(format!("Auto-lock {mins}:{secs:02}")).size(11))
                .style(theme::muted_pill_style)
                .padding([4, 10]),
            button(text("+ New Entry").size(13))
                .style(theme::primary_button)
                .on_press(Message::StartNewEntry)
                .padding([6, 14]),
            button(
                text(if self.config.dark_mode {
                    "Light"
                } else {
                    "Dark"
                })
                .size(13)
            )
            .style(theme::secondary_button)
            .on_press(Message::ToggleTheme)
            .padding([6, 12]),
            button(text("Lock").size(13))
                .style(theme::danger_button)
                .on_press(Message::LockVault)
                .padding([6, 14]),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        container(bar)
            .style(theme::top_bar_style)
            .width(Length::Fill)
            .padding([10, 16])
            .into()
    }
}

fn view_sidebar(unlocked: &UnlockedState) -> Element<'_, Message> {
    let mut col = column![
        text("VAULT").size(11),
        button(text("All Items"))
            .style(theme::nav_button(unlocked.filter == SidebarFilter::All))
            .on_press(Message::FilterSelected(SidebarFilter::All))
            .padding([8, 12])
            .width(Length::Fill),
        button(text("Favorites"))
            .style(theme::nav_button(
                unlocked.filter == SidebarFilter::Favorites
            ))
            .on_press(Message::FilterSelected(SidebarFilter::Favorites))
            .padding([8, 12])
            .width(Length::Fill),
        Space::with_height(6),
        horizontal_rule(1).style(theme::subtle_rule),
        Space::with_height(4),
        text("CATEGORIES").size(11),
    ]
    .spacing(5);

    for &cat in Category::all() {
        let active = unlocked.filter == SidebarFilter::Category(cat);
        col = col.push(
            button(text(cat.to_string()))
                .style(theme::nav_button(active))
                .on_press(Message::FilterSelected(SidebarFilter::Category(cat)))
                .padding([7, 12])
                .width(Length::Fill),
        );
    }

    col = col
        .push(Space::with_height(Length::Fill))
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(text("TOOLS").size(11))
        .push(
            button(text("Password Generator"))
                .style(theme::nav_button(matches!(
                    unlocked.panel,
                    RightPanel::Generator(_)
                )))
                .on_press(Message::OpenGenerator)
                .padding([8, 12])
                .width(Length::Fill),
        )
        .push(
            button(text("Security Audit"))
                .style(theme::nav_button(matches!(
                    unlocked.panel,
                    RightPanel::HealthAudit
                )))
                .on_press(Message::OpenHealthAudit)
                .padding([8, 12])
                .width(Length::Fill),
        )
        .push(
            button(text("Master Password"))
                .style(theme::nav_button(matches!(
                    unlocked.panel,
                    RightPanel::ChangeMasterPassword(_)
                )))
                .on_press(Message::OpenChangePassword)
                .padding([8, 12])
                .width(Length::Fill),
        );

    container(col)
        .style(theme::sidebar_style)
        .width(210)
        .height(Length::Fill)
        .padding(14)
        .into()
}

fn filtered_entries(unlocked: &UnlockedState) -> Vec<&VaultEntry> {
    match unlocked.filter {
        SidebarFilter::All => unlocked.session.search(&unlocked.search_query, None),
        SidebarFilter::Favorites => unlocked
            .session
            .search(&unlocked.search_query, None)
            .into_iter()
            .filter(|e| e.is_favorite())
            .collect(),
        SidebarFilter::Category(cat) => unlocked.session.search(&unlocked.search_query, Some(cat)),
    }
}

fn view_entry_list(unlocked: &UnlockedState) -> Element<'_, Message> {
    let filtered = filtered_entries(unlocked);

    let mut list_col = column![].spacing(8);
    if filtered.is_empty() {
        list_col = list_col.push(text("No matching entries.").size(14));
    } else {
        for entry in filtered {
            let selected = unlocked.selected_entry == Some(entry.id());
            let initial = entry
                .title()
                .chars()
                .next()
                .map_or('?', |c| c.to_ascii_uppercase())
                .to_string();
            let title_text = if entry.is_favorite() {
                format!("* {}", entry.title())
            } else {
                entry.title().to_owned()
            };

            let item_row = row![
                container(text(initial).size(14))
                    .style(|_| theme::avatar_badge_style(entry.title()))
                    .padding([7, 11]),
                column![text(title_text).size(14), text(entry.username()).size(12),]
                    .spacing(2)
                    .width(Length::Fill),
                container(text(entry.category().to_string()).size(10))
                    .style(theme::pill_badge_style)
                    .padding([3, 7]),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            list_col = list_col.push(
                button(item_row)
                    .style(theme::entry_item_button(selected))
                    .on_press(Message::SelectEntry(entry.id()))
                    .width(Length::Fill)
                    .padding(10),
            );
        }
    }

    let pane = column![
        text_input("Search title, username, URL...", &unlocked.search_query)
            .style(theme::styled_input)
            .on_input(Message::SearchChanged)
            .padding(10),
        scrollable(list_col)
            .style(theme::thin_scrollable)
            .height(Length::Fill),
    ]
    .spacing(12);

    container(pane)
        .style(theme::list_pane_style)
        .width(305)
        .height(Length::Fill)
        .padding(14)
        .into()
}

fn view_right_panel(unlocked: &UnlockedState) -> Element<'_, Message> {
    let content: Element<'_, Message> = match &unlocked.panel {
        RightPanel::ViewEntry => view_selected_entry(unlocked),
        RightPanel::EditForm(form) => view_entry_form(form),
        RightPanel::Generator(gen_state) => view_generator(gen_state),
        RightPanel::HealthAudit => view_health_audit(unlocked),
        RightPanel::ChangeMasterPassword(form) => view_change_password(form),
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .into()
}

fn view_selected_entry(unlocked: &UnlockedState) -> Element<'_, Message> {
    let Some(entry) = unlocked
        .selected_entry
        .and_then(|id| unlocked.session.vault().get_entry(id))
    else {
        let hero = container(
            column![
                container(text("MP").size(22))
                    .style(|_| theme::avatar_badge_style("MyPass"))
                    .padding([14, 18]),
                text("No Entry Selected").size(22),
                text("Select an item from the list or create a new encrypted credential.").size(13),
                Space::with_height(6),
                button(text("+ Create New Entry"))
                    .style(theme::primary_button)
                    .on_press(Message::StartNewEntry)
                    .padding([10, 20]),
            ]
            .spacing(10)
            .align_x(Alignment::Center),
        )
        .style(theme::card_style)
        .padding(32);

        return container(hero)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    };

    let mut card_col = column![
        view_entry_header(entry),
        horizontal_rule(1).style(theme::subtle_rule),
        view_entry_credentials(entry, unlocked.show_detail_password),
    ]
    .spacing(14);

    if let Some(totp_row) = view_totp_section(entry) {
        card_col = card_col.push(totp_row);
    }

    if let Some(url) = entry.url() {
        card_col = card_col.push(
            container(
                row![
                    column![text("Website").size(11), text(url).size(14)].spacing(2),
                    Space::with_width(Length::Fill),
                    button(text("Open URL"))
                        .style(theme::secondary_button)
                        .on_press(Message::OpenUrl(url.to_owned()))
                        .padding([6, 12]),
                ]
                .align_y(Alignment::Center),
            )
            .style(theme::field_row_style)
            .padding(12),
        );
    }

    if let Some(notes) = entry.notes() {
        card_col = card_col.push(
            container(column![text("Notes").size(11), text(notes.expose()).size(14)].spacing(4))
                .style(theme::field_row_style)
                .padding(12)
                .width(Length::Fill),
        );
    }

    card_col = card_col
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(text(format!("Last updated (Unix): {}", entry.updated_at())).size(11));

    column![
        container(card_col).style(theme::card_style).padding(20),
        Space::with_height(Length::Fill),
        view_delete_bar(unlocked.confirm_delete),
    ]
    .spacing(16)
    .into()
}

fn view_entry_header(entry: &VaultEntry) -> Element<'_, Message> {
    let initial = entry
        .title()
        .chars()
        .next()
        .map_or('?', |c| c.to_ascii_uppercase())
        .to_string();
    let fav_label = if entry.is_favorite() {
        "Unfavorite"
    } else {
        "Favorite"
    };

    row![
        container(text(initial).size(18))
            .style(|_| theme::avatar_badge_style(entry.title()))
            .padding([10, 14]),
        column![
            text(entry.title()).size(22),
            text(format!("Category: {}", entry.category())).size(12),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        button(text(fav_label))
            .style(theme::secondary_button)
            .on_press(Message::ToggleFavorite(entry.id()))
            .padding([7, 12]),
        button(text("Edit"))
            .style(theme::primary_button)
            .on_press(Message::StartEditEntry(entry.id()))
            .padding([7, 14]),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn view_entry_credentials(entry: &VaultEntry, show_password: bool) -> Element<'_, Message> {
    let pw_display = if show_password {
        entry.password().expose()
    } else {
        "••••••••••••"
    };
    let show_btn_label = if show_password { "Hide" } else { "Show" };

    column![
        container(
            row![
                column![text("Username").size(11), text(entry.username()).size(15)].spacing(2),
                Space::with_width(Length::Fill),
                button(text("Copy"))
                    .style(theme::secondary_button)
                    .on_press(Message::CopyText {
                        label: "Username",
                        value: entry.username().to_owned(),
                        is_secret: false,
                    })
                    .padding([6, 12]),
            ]
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(12),
        container(
            row![
                column![text("Password").size(11), text(pw_display).size(15)].spacing(2),
                Space::with_width(Length::Fill),
                button(text(show_btn_label))
                    .style(theme::secondary_button)
                    .on_press(Message::ToggleDetailPassword)
                    .padding([6, 12]),
                button(text("Copy"))
                    .style(theme::primary_button)
                    .on_press(Message::CopyText {
                        label: "Password",
                        value: entry.password().expose().to_owned(),
                        is_secret: true,
                    })
                    .padding([6, 12]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(12),
    ]
    .spacing(10)
    .into()
}

fn view_delete_bar(confirm_delete: bool) -> Element<'static, Message> {
    if confirm_delete {
        row![
            text("Confirm delete this entry?").size(14),
            Space::with_width(Length::Fill),
            button(text("Cancel"))
                .style(theme::secondary_button)
                .on_press(Message::CancelDeleteEntry)
                .padding([7, 14]),
            button(text("Yes, Delete"))
                .style(theme::danger_button)
                .on_press(Message::ConfirmDeleteEntry)
                .padding([7, 14]),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            Space::with_width(Length::Fill),
            button(text("Delete Entry"))
                .style(theme::danger_button)
                .on_press(Message::RequestDeleteEntry)
                .padding([7, 14]),
        ]
        .into()
    }
}

fn view_entry_form(form: &EntryForm) -> Element<'_, Message> {
    let heading = if form.editing_id.is_some() {
        "Edit Entry"
    } else {
        "New Entry"
    };

    let form_col = column![
        text(heading).size(22),
        text_input("Title (e.g. GitHub)", &form.title)
            .style(theme::styled_input)
            .on_input(Message::FormTitleChanged)
            .padding(10),
        text_input("Username or email", &form.username)
            .style(theme::styled_input)
            .on_input(Message::FormUsernameChanged)
            .padding(10),
        row![
            text_input("Password", &form.password)
                .style(theme::styled_input)
                .secure(!form.show_password)
                .on_input(Message::FormPasswordChanged)
                .padding(10),
            button(text("Generate"))
                .style(theme::secondary_button)
                .on_press(Message::FormGeneratePassword)
                .padding([10, 14]),
        ]
        .spacing(8),
        checkbox("Show password", form.show_password)
            .style(theme::styled_checkbox)
            .on_toggle(Message::FormToggleShowPassword),
        view_strength_meter(&form.password),
        text_input("URL (optional)", &form.url)
            .style(theme::styled_input)
            .on_input(Message::FormUrlChanged)
            .padding(10),
        text_input("Notes (optional)", &form.notes)
            .style(theme::styled_input)
            .on_input(Message::FormNotesChanged)
            .padding(10),
        text_input("2FA / TOTP Secret (Base32, optional)", &form.totp_secret)
            .style(theme::styled_input)
            .on_input(Message::FormTotpChanged)
            .padding(10),
        pick_list(
            Category::all(),
            Some(form.category),
            Message::FormCategoryChanged
        )
        .style(theme::styled_pick_list),
        Space::with_height(8),
        row![
            button(text("Save Entry"))
                .style(theme::primary_button)
                .on_press(Message::SaveEntryForm)
                .padding([9, 18]),
            button(text("Cancel"))
                .style(theme::secondary_button)
                .on_press(Message::CancelForm)
                .padding([9, 16]),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .max_width(520);

    container(form_col)
        .style(theme::card_style)
        .padding(22)
        .into()
}

fn view_generator(gen_state: &GeneratorState) -> Element<'_, Message> {
    let preview = gen_state
        .generated
        .as_ref()
        .map_or("", SecretString::expose);

    #[allow(clippy::cast_precision_loss)]
    let len_f32 = gen_state.config.length as f32;

    let gen_col = column![
        text("Password Generator").size(22),
        container(text(preview).size(18))
            .style(theme::list_pane_style)
            .padding(14)
            .width(Length::Fill),
        view_strength_meter(preview),
        text(format!("Length: {} characters", gen_state.config.length)).size(13),
        slider(8.0..=64.0, len_f32, Message::GenLengthChanged).style(theme::styled_slider),
        checkbox("Uppercase (A-Z)", gen_state.config.uppercase)
            .style(theme::styled_checkbox)
            .on_toggle(Message::GenUppercaseToggled),
        checkbox("Lowercase (a-z)", gen_state.config.lowercase)
            .style(theme::styled_checkbox)
            .on_toggle(Message::GenLowercaseToggled),
        checkbox("Digits (0-9)", gen_state.config.digits)
            .style(theme::styled_checkbox)
            .on_toggle(Message::GenDigitsToggled),
        checkbox("Symbols (!@#$...)", gen_state.config.symbols)
            .style(theme::styled_checkbox)
            .on_toggle(Message::GenSymbolsToggled),
        checkbox(
            "Exclude ambiguous (0, O, o, 1, l, I)",
            gen_state.config.exclude_ambiguous
        )
        .style(theme::styled_checkbox)
        .on_toggle(Message::GenAmbiguousToggled),
        row![
            button(text("Regenerate"))
                .style(theme::secondary_button)
                .on_press(Message::GeneratePasswordNow)
                .padding([9, 16]),
            button(text("Copy Password"))
                .style(theme::primary_button)
                .on_press(Message::CopyText {
                    label: "Generated password",
                    value: preview.to_owned(),
                    is_secret: true,
                })
                .padding([9, 16]),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .max_width(500);

    container(gen_col)
        .style(theme::card_style)
        .padding(22)
        .into()
}

fn view_change_password(form: &ChangePasswordForm) -> Element<'_, Message> {
    let col = column![
        text("Change Master Password").size(22),
        text_input("Current master password", &form.current)
            .style(theme::styled_input)
            .secure(true)
            .on_input(Message::CurrentMasterChanged)
            .padding(10),
        text_input("New master password", &form.new_password)
            .style(theme::styled_input)
            .secure(true)
            .on_input(Message::NewMasterChanged)
            .padding(10),
        view_strength_meter(&form.new_password),
        text_input("Confirm new master password", &form.confirm)
            .style(theme::styled_input)
            .secure(true)
            .on_input(Message::ConfirmNewMasterChanged)
            .padding(10),
        row![
            button(text("Update Master Password"))
                .style(theme::primary_button)
                .on_press(Message::SubmitChangeMasterPassword)
                .padding([9, 16]),
            button(text("Cancel"))
                .style(theme::secondary_button)
                .on_press(Message::CancelForm)
                .padding([9, 16]),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .max_width(460);

    container(col).style(theme::card_style).padding(22).into()
}

fn view_strength_meter(password: &str) -> Element<'_, Message> {
    let strength = estimate_strength(password);
    let (color, score) = theme::strength_visuals(strength);
    column![
        row![
            text("Password Strength").size(12),
            Space::with_width(Length::Fill),
            text(strength.to_string()).size(12).color(color),
        ],
        progress_bar(0.0..=100.0, score)
            .style(theme::colored_bar(color))
            .height(6),
    ]
    .spacing(4)
    .into()
}

fn view_totp_section(entry: &VaultEntry) -> Option<Element<'_, Message>> {
    let secret = entry.totp_secret()?;
    match current_totp(secret.expose()) {
        Ok(totp) => {
            #[allow(clippy::cast_precision_loss)]
            let rem = totp.remaining_seconds as f32;
            let bar_color = if totp.remaining_seconds <= 5 {
                iced::Color::from_rgb(0.92, 0.30, 0.30)
            } else {
                iced::Color::from_rgb(0.23, 0.51, 0.96)
            };
            let formatted_code = match (totp.code.get(..3), totp.code.get(3..)) {
                (Some(a), Some(b)) => format!("{a} {b}"),
                _ => totp.code.clone(),
            };
            Some(
                container(
                    column![
                        row![
                            column![
                                text("2FA / TOTP Code").size(11),
                                text(formatted_code).size(22),
                            ]
                            .spacing(2),
                            Space::with_width(Length::Fill),
                            text(format!("{}s", totp.remaining_seconds)).size(12),
                            button(text("Copy 2FA"))
                                .style(theme::secondary_button)
                                .on_press(Message::CopyText {
                                    label: "2FA Code",
                                    value: totp.code,
                                    is_secret: true,
                                })
                                .padding([6, 12]),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                        progress_bar(0.0..=30.0, rem)
                            .style(theme::colored_bar(bar_color))
                            .height(4),
                    ]
                    .spacing(8),
                )
                .style(theme::field_row_style)
                .padding(12)
                .into(),
            )
        }
        Err(_) => Some(text("Invalid Base32 TOTP secret.").size(13).into()),
    }
}

fn view_health_audit(unlocked: &UnlockedState) -> Element<'_, Message> {
    let report = audit_vault(unlocked.session.vault());
    let score_f32 = f32::from(report.health_score);
    let score_color = match report.health_score {
        80..=100 => iced::Color::from_rgb(0.13, 0.77, 0.37),
        50..=79 => iced::Color::from_rgb(0.96, 0.62, 0.04),
        _ => iced::Color::from_rgb(0.92, 0.30, 0.30),
    };

    let stats_row = row![
        stat_card("Total Items", report.total_entries.to_string()),
        stat_card("Weak Passwords", report.weak_entries.len().to_string()),
        stat_card("Reused Groups", report.reused_groups.len().to_string()),
    ]
    .spacing(12);

    let mut audit_col = column![
        text("Security & Password Health").size(22),
        stats_row,
        row![
            text(format!("Overall Score: {} / 100", report.health_score))
                .size(15)
                .color(score_color),
            Space::with_width(Length::Fill),
            text(format!("{} entries audited", report.total_entries)).size(12),
        ],
        progress_bar(0.0..=100.0, score_f32)
            .style(theme::colored_bar(score_color))
            .height(8),
        horizontal_rule(1).style(theme::subtle_rule),
        text(format!(
            "Weak / Fair Passwords ({})",
            report.weak_entries.len()
        ))
        .size(16),
    ]
    .spacing(12);

    if report.weak_entries.is_empty() {
        audit_col = audit_col.push(text("All passwords are strong.").size(13));
    } else {
        for id in &report.weak_entries {
            if let Some(entry) = unlocked.session.vault().get_entry(*id) {
                audit_col = audit_col.push(
                    button(text(format!("{} ({})", entry.title(), entry.username())).size(13))
                        .style(theme::secondary_button)
                        .on_press(Message::SelectEntry(*id))
                        .padding([8, 12]),
                );
            }
        }
    }

    audit_col = audit_col
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(
            text(format!(
                "Reused Password Groups ({})",
                report.reused_groups.len()
            ))
            .size(16),
        );

    if report.reused_groups.is_empty() {
        audit_col = audit_col.push(text("No reused passwords detected.").size(13));
    } else {
        for (idx, group) in report.reused_groups.iter().enumerate() {
            let titles: Vec<&str> = group
                .iter()
                .filter_map(|id| {
                    unlocked
                        .session
                        .vault()
                        .get_entry(*id)
                        .map(VaultEntry::title)
                })
                .collect();
            let first_id = group.first().copied();
            let label = format!("Group {}: {}", idx + 1, titles.join(", "));
            if let Some(id) = first_id {
                audit_col = audit_col.push(
                    button(text(label).size(13))
                        .style(theme::secondary_button)
                        .on_press(Message::SelectEntry(id))
                        .padding([8, 12]),
                );
            }
        }
    }

    container(scrollable(audit_col).style(theme::thin_scrollable))
        .style(theme::card_style)
        .padding(22)
        .width(Length::Fill)
        .into()
}

fn stat_card(label: &str, value: String) -> Element<'_, Message> {
    container(column![text(label).size(11), text(value).size(22)].spacing(4))
        .style(theme::field_row_style)
        .padding(14)
        .width(Length::Fill)
        .into()
}

fn clear_clipboard_if_matches(secret: &SecretString) {
    if let Ok(mut cb) = Clipboard::new() {
        if let Ok(current) = cb.get_text() {
            if current == secret.expose() {
                let _ = cb.set_text(String::new());
            }
        }
    }
}

fn open_url_in_browser(url: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(url).spawn().is_ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(url).spawn().is_ok()
    }
}

fn file_label(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("vault.mypass")
        .to_owned()
}
