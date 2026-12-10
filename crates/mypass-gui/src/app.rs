//! Elm-architecture (`State`, `Message`, `update`, `view`, `subscription`)
//! implementation for the `MyPass` desktop application.

use std::path::PathBuf;
use std::time::Duration;

use arboard::Clipboard;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, pick_list, row, scrollable, slider, text,
    text_input, Space,
};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use mypass_core::{
    estimate_strength, generate_password, AtomicFileStorage, Category, EntryId, EntryUpdate,
    KdfParams, PasswordGeneratorConfig, SecretString, VaultEntry, VaultSession, VaultStorage,
};
use rfd::FileDialog;
use zeroize::Zeroize;

use crate::config::AppConfig;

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

struct UnlockedState {
    session: VaultSession<AtomicFileStorage>,
    vault_path: PathBuf,
    search_query: String,
    selected_category: Option<Category>,
    selected_entry: Option<EntryId>,
    panel: RightPanel,
    confirm_delete: bool,
}

enum RightPanel {
    ViewEntry,
    EditForm(EntryForm),
    Generator(GeneratorState),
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
    CategorySelected(Option<Category>),
    SelectEntry(EntryId),
    LockVault,
    ToggleTheme,

    // Entry CRUD & Clipboard
    StartNewEntry,
    StartEditEntry(EntryId),
    FormTitleChanged(String),
    FormUsernameChanged(String),
    FormPasswordChanged(String),
    FormUrlChanged(String),
    FormNotesChanged(String),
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

    // Master password rotation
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
                            selected_category: None,
                            selected_entry: first_id,
                            panel: RightPanel::ViewEntry,
                            confirm_delete: false,
                        }));
                        self.status_message = None;
                    }
                    Err(err) => {
                        self.set_error(err.to_string());
                    }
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
            Message::LockVault => {
                self.lock_now();
            }
            Message::SearchChanged(q) => {
                unlocked.search_query = q;
                unlocked.confirm_delete = false;
            }
            Message::CategorySelected(cat) => {
                unlocked.selected_category = cat;
                unlocked.confirm_delete = false;
            }
            Message::SelectEntry(id) => {
                unlocked.selected_entry = Some(id);
                unlocked.panel = RightPanel::ViewEntry;
                unlocked.confirm_delete = false;
            }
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
            Message::CancelForm => {
                unlocked.panel = RightPanel::ViewEntry;
            }
            Message::RequestDeleteEntry => {
                unlocked.confirm_delete = true;
            }
            Message::CancelDeleteEntry => {
                unlocked.confirm_delete = false;
            }
            Message::ConfirmDeleteEntry => {
                if let Some(id) = unlocked.selected_entry {
                    match unlocked.session.remove_entry(id) {
                        Ok(_) => {
                            unlocked.selected_entry = unlocked
                                .session
                                .search(&unlocked.search_query, unlocked.selected_category)
                                .first()
                                .map(|e| e.id());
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
            .and_then(|entry| unlocked.session.add_entry(entry)),
        };

        match res {
            Ok(id) => {
                unlocked.selected_entry = Some(id);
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
                iced::Color::from_rgb(0.92, 0.35, 0.35)
            } else {
                iced::Color::from_rgb(0.35, 0.82, 0.55)
            };
            container(text(&banner.text).size(13).color(color))
                .padding([6, 14])
                .width(Length::Fill)
                .into()
        } else {
            Space::with_height(0).into()
        };

        column![body, status_bar].height(Length::Fill).into()
    }

    fn view_locked<'a>(&'a self, locked: &'a LockedState) -> Element<'a, Message> {
        let heading = if locked.vault_exists {
            "Unlock MyPass Vault"
        } else {
            "Create New MyPass Vault"
        };

        let mut card = column![
            text(heading).size(26),
            text(format!("Vault: {}", locked.vault_path.display())).size(13),
            Space::with_height(8),
            text_input("Master password", &locked.master_password)
                .secure(!locked.show_password)
                .on_input(Message::MasterPasswordChanged)
                .on_submit(Message::SubmitAuth)
                .padding(10),
        ]
        .spacing(10)
        .max_width(420);

        if !locked.vault_exists {
            let strength = estimate_strength(&locked.master_password);
            card = card
                .push(
                    text_input("Confirm master password", &locked.confirm_password)
                        .secure(!locked.show_password)
                        .on_input(Message::ConfirmPasswordChanged)
                        .on_submit(Message::SubmitAuth)
                        .padding(10),
                )
                .push(text(format!("Strength: {strength}")).size(13));
        }

        let action_label = if locked.vault_exists {
            "Unlock Vault"
        } else {
            "Create & Encrypt Vault"
        };

        card = card
            .push(
                row![
                    checkbox("Show password", locked.show_password)
                        .on_toggle(Message::ToggleShowAuthPassword),
                    Space::with_width(Length::Fill),
                    button(text(action_label))
                        .on_press(Message::SubmitAuth)
                        .padding([8, 16]),
                ]
                .align_y(Alignment::Center),
            )
            .push(horizontal_rule(1))
            .push(
                row![
                    button("Open .mypass...").on_press(Message::BrowseOpenVault),
                    button("New .mypass...").on_press(Message::BrowseNewVault),
                    Space::with_width(Length::Fill),
                    button(if self.config.dark_mode {
                        "Light"
                    } else {
                        "Dark"
                    })
                    .on_press(Message::ToggleTheme),
                ]
                .spacing(8),
            );

        if self.config.recent_vaults.len() > 1 {
            let recent_label = text("Recent vaults:").size(12);
            let mut recent_col = column![recent_label].spacing(4);
            for path in &self.config.recent_vaults {
                let label = file_label(path);
                recent_col = recent_col.push(
                    button(text(label).size(12)).on_press(Message::SwitchRecentVault(path.clone())),
                );
            }
            card = card.push(recent_col);
        }

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(24)
            .into()
    }

    fn view_unlocked<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let sidebar = self.view_sidebar(unlocked);
        let entry_list = view_entry_list(unlocked);
        let detail = view_right_panel(unlocked);

        row![sidebar, entry_list, detail]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    fn view_sidebar<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let mut col = column![
            text("MyPass").size(22),
            text(format!("{} entries", unlocked.session.vault().len())).size(12),
            Space::with_height(8),
            button("+ New Entry")
                .on_press(Message::StartNewEntry)
                .width(Length::Fill),
            button("Generator")
                .on_press(Message::OpenGenerator)
                .width(Length::Fill),
            horizontal_rule(1),
            button(if unlocked.selected_category.is_none() {
                "> All"
            } else {
                "All"
            })
            .on_press(Message::CategorySelected(None))
            .width(Length::Fill),
        ]
        .spacing(6);

        for &cat in Category::all() {
            let active = unlocked.selected_category == Some(cat);
            let label = if active {
                format!("> {cat}")
            } else {
                cat.to_string()
            };
            col = col.push(
                button(text(label))
                    .on_press(Message::CategorySelected(Some(cat)))
                    .width(Length::Fill),
            );
        }

        let remaining_lock = AUTO_LOCK_SECONDS.saturating_sub(self.idle_seconds);
        col = col
            .push(Space::with_height(Length::Fill))
            .push(text(format!("Auto-lock: {remaining_lock}s")).size(11))
            .push(
                button("Change Master PW")
                    .on_press(Message::OpenChangePassword)
                    .width(Length::Fill),
            )
            .push(
                button(if self.config.dark_mode {
                    "Light Theme"
                } else {
                    "Dark Theme"
                })
                .on_press(Message::ToggleTheme)
                .width(Length::Fill),
            )
            .push(
                button("Lock Vault")
                    .on_press(Message::LockVault)
                    .width(Length::Fill),
            );

        container(col)
            .width(190)
            .height(Length::Fill)
            .padding(12)
            .into()
    }
}

fn view_entry_list(unlocked: &UnlockedState) -> Element<'_, Message> {
    let filtered = unlocked
        .session
        .search(&unlocked.search_query, unlocked.selected_category);

    let mut list_col = column![].spacing(6);
    if filtered.is_empty() {
        list_col = list_col.push(text("No matching entries.").size(14));
    } else {
        for entry in filtered {
            let selected = unlocked.selected_entry == Some(entry.id());
            let prefix = if selected { "> " } else { "" };
            let title = format!("{prefix}{}", entry.title());
            let sub = entry.username();
            let card = column![text(title).size(15), text(sub).size(12)].spacing(2);
            list_col = list_col.push(
                button(card)
                    .on_press(Message::SelectEntry(entry.id()))
                    .width(Length::Fill)
                    .padding(8),
            );
        }
    }

    let pane = column![
        text_input("Search title, username, URL...", &unlocked.search_query)
            .on_input(Message::SearchChanged)
            .padding(8),
        scrollable(list_col).height(Length::Fill),
    ]
    .spacing(10);

    container(pane)
        .width(280)
        .height(Length::Fill)
        .padding(12)
        .into()
}

fn view_right_panel(unlocked: &UnlockedState) -> Element<'_, Message> {
    let content: Element<'_, Message> = match &unlocked.panel {
        RightPanel::ViewEntry => view_selected_entry(unlocked),
        RightPanel::EditForm(form) => view_entry_form(form),
        RightPanel::Generator(gen_state) => view_generator(gen_state),
        RightPanel::ChangeMasterPassword(form) => view_change_password(form),
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(20)
        .into()
}

fn view_selected_entry(unlocked: &UnlockedState) -> Element<'_, Message> {
    let Some(entry) = unlocked
        .selected_entry
        .and_then(|id| unlocked.session.vault().get_entry(id))
    else {
        return container(text("Select an entry or click '+ New Entry' to add one.").size(16))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    };

    let mut col = column![
        row![
            text(entry.title()).size(24),
            Space::with_width(Length::Fill),
            button("Edit").on_press(Message::StartEditEntry(entry.id())),
        ]
        .align_y(Alignment::Center),
        text(format!("Category: {}", entry.category())).size(13),
        horizontal_rule(1),
        row![
            text(format!("Username: {}", entry.username())).size(15),
            Space::with_width(Length::Fill),
            button("Copy Username").on_press(Message::CopyText {
                label: "Username",
                value: entry.username().to_owned(),
                is_secret: false,
            }),
        ]
        .align_y(Alignment::Center),
        row![
            text("Password: ••••••••••••").size(15),
            Space::with_width(Length::Fill),
            button("Copy Password").on_press(Message::CopyText {
                label: "Password",
                value: entry.password().expose().to_owned(),
                is_secret: true,
            }),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    if let Some(url) = entry.url() {
        col = col.push(text(format!("URL: {url}")).size(14));
    }
    if let Some(notes) = entry.notes() {
        col = col.push(text(format!("Notes: {}", notes.expose())).size(14));
    }

    col = col.push(Space::with_height(Length::Fill));

    if unlocked.confirm_delete {
        col = col.push(
            row![
                text("Confirm delete?").size(14),
                button("Yes, Delete").on_press(Message::ConfirmDeleteEntry),
                button("Cancel").on_press(Message::CancelDeleteEntry),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else {
        col = col.push(button("Delete Entry").on_press(Message::RequestDeleteEntry));
    }

    col.into()
}

fn view_entry_form(form: &EntryForm) -> Element<'_, Message> {
    let heading = if form.editing_id.is_some() {
        "Edit Entry"
    } else {
        "New Entry"
    };
    let strength = estimate_strength(&form.password);

    column![
        text(heading).size(22),
        text_input("Title (e.g. GitHub)", &form.title)
            .on_input(Message::FormTitleChanged)
            .padding(8),
        text_input("Username or email", &form.username)
            .on_input(Message::FormUsernameChanged)
            .padding(8),
        row![
            text_input("Password", &form.password)
                .secure(!form.show_password)
                .on_input(Message::FormPasswordChanged)
                .padding(8),
            button("Generate").on_press(Message::FormGeneratePassword),
        ]
        .spacing(8),
        row![
            checkbox("Show password", form.show_password)
                .on_toggle(Message::FormToggleShowPassword),
            Space::with_width(Length::Fill),
            text(format!("Strength: {strength}")).size(13),
        ],
        text_input("URL (optional)", &form.url)
            .on_input(Message::FormUrlChanged)
            .padding(8),
        text_input("Notes (optional)", &form.notes)
            .on_input(Message::FormNotesChanged)
            .padding(8),
        pick_list(
            Category::all(),
            Some(form.category),
            Message::FormCategoryChanged
        ),
        Space::with_height(10),
        row![
            button("Save").on_press(Message::SaveEntryForm),
            button("Cancel").on_press(Message::CancelForm),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .max_width(500)
    .into()
}

fn view_generator(gen_state: &GeneratorState) -> Element<'_, Message> {
    let preview = gen_state
        .generated
        .as_ref()
        .map_or("", SecretString::expose);
    let strength = estimate_strength(preview);

    #[allow(clippy::cast_precision_loss)]
    let len_f32 = gen_state.config.length as f32;

    column![
        text("Password Generator").size(22),
        container(text(preview).size(18)).padding(12),
        text(format!(
            "Length: {} | Strength: {strength}",
            gen_state.config.length
        ))
        .size(13),
        slider(8.0..=64.0, len_f32, Message::GenLengthChanged),
        checkbox("Uppercase (A-Z)", gen_state.config.uppercase)
            .on_toggle(Message::GenUppercaseToggled),
        checkbox("Lowercase (a-z)", gen_state.config.lowercase)
            .on_toggle(Message::GenLowercaseToggled),
        checkbox("Digits (0-9)", gen_state.config.digits).on_toggle(Message::GenDigitsToggled),
        checkbox("Symbols (!@#$...)", gen_state.config.symbols)
            .on_toggle(Message::GenSymbolsToggled),
        checkbox(
            "Exclude ambiguous (0, O, o, 1, l, I)",
            gen_state.config.exclude_ambiguous
        )
        .on_toggle(Message::GenAmbiguousToggled),
        row![
            button("Regenerate").on_press(Message::GeneratePasswordNow),
            button("Copy Password").on_press(Message::CopyText {
                label: "Generated password",
                value: preview.to_owned(),
                is_secret: true,
            }),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .max_width(480)
    .into()
}

fn view_change_password(form: &ChangePasswordForm) -> Element<'_, Message> {
    let strength = estimate_strength(&form.new_password);
    column![
        text("Change Master Password").size(22),
        text_input("Current master password", &form.current)
            .secure(true)
            .on_input(Message::CurrentMasterChanged)
            .padding(8),
        text_input("New master password", &form.new_password)
            .secure(true)
            .on_input(Message::NewMasterChanged)
            .padding(8),
        text(format!("Strength: {strength}")).size(13),
        text_input("Confirm new master password", &form.confirm)
            .secure(true)
            .on_input(Message::ConfirmNewMasterChanged)
            .padding(8),
        row![
            button("Update Master Password").on_press(Message::SubmitChangeMasterPassword),
            button("Cancel").on_press(Message::CancelForm),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .max_width(440)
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

fn file_label(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("vault.mypass")
        .to_owned()
}
