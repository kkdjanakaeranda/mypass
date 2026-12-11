//! Elm-architecture (`State`, `Message`, `update`, `view`, `subscription`)
//! implementation for the `MyPass` desktop application.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use arboard::Clipboard;
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, pick_list, progress_bar, row, scrollable,
    slider, text, text_input, vertical_rule, Space,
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
use crate::logo;
use crate::theme;

const AUTO_LOCK_SECONDS: u64 = 300;
const CLIPBOARD_CLEAR_SECONDS: u64 = 20;
const INFO_TOAST_SECONDS: u64 = 4;

fn master_input_id() -> text_input::Id {
    text_input::Id::new("master_password_input")
}

fn search_input_id() -> text_input::Id {
    text_input::Id::new("vault_search_input")
}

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
    /// Show every entry in the vault.
    All,
    /// Show only entries marked as favorites.
    Favorites,
    /// Show only entries belonging to a specific [`Category`].
    Category(Category),
}

/// Sort order for the middle entry list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Alphabetical,
    RecentlyUpdated,
}

impl SortOrder {
    const fn toggle(self) -> Self {
        match self {
            Self::Alphabetical => Self::RecentlyUpdated,
            Self::RecentlyUpdated => Self::Alphabetical,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Alphabetical => "Sort: A-Z",
            Self::RecentlyUpdated => "Sort: Recent",
        }
    }
}

struct UnlockedState {
    session: VaultSession<AtomicFileStorage>,
    vault_path: PathBuf,
    search_query: String,
    filter: SidebarFilter,
    sort_order: SortOrder,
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
    show_passwords: bool,
}

struct StatusBanner {
    text: String,
    is_error: bool,
    remaining_seconds: Option<u64>,
}

/// Keyboard shortcut events captured globally.
#[derive(Debug, Clone, Copy)]
pub enum ShortcutAction {
    /// Focus the entry search input (`Ctrl+F`).
    FocusSearch,
    /// Start creating a new entry (`Ctrl+N`).
    NewEntry,
    /// Lock the vault immediately (`Ctrl+L`).
    LockVault,
    /// Dismiss active dialog/form or clear search (`Escape`).
    Escape,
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
    ClearSearch,
    ToggleSortOrder,
    FilterSelected(SidebarFilter),
    SelectEntry(EntryId),
    LockVault,
    ToggleTheme,
    DismissStatus,
    ClearClipboardNow,
    Shortcut(ShortcutAction),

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
    ToggleShowMasterFormPasswords(bool),
    SubmitChangeMasterPassword,

    // Background 1-second tick for auto-lock, toast fade & clipboard auto-clear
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
        (app, text_input::focus(master_input_id()))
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

    /// Background 1-second timer and global keyboard shortcut subscriptions.
    pub fn subscription(&self) -> Subscription<Message> {
        let needs_tick = matches!(self.screen, Screen::Unlocked(_))
            || self.clipboard_countdown.is_some()
            || self
                .status_message
                .as_ref()
                .is_some_and(|s| s.remaining_seconds.is_some());

        let timer = if needs_tick {
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        };

        let keys = keyboard::on_key_press(|key, modifiers| map_shortcut(&key, modifiers));

        Subscription::batch([timer, keys])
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
            Message::DismissStatus => {
                self.status_message = None;
            }
            Message::ClearClipboardNow => {
                if let Some((_, secret)) = self.clipboard_countdown.take() {
                    clear_clipboard_if_matches(&secret);
                    self.set_info("Clipboard cleared.");
                }
            }
            Message::BrowseOpenVault => return self.handle_browse_vault(false),
            Message::BrowseNewVault => return self.handle_browse_vault(true),
            Message::SwitchRecentVault(path) => return self.switch_vault_path(path),
            Message::CopyText {
                label,
                value,
                is_secret,
            } => self.handle_copy(label, value, is_secret),
            Message::OpenUrl(url) => self.handle_open_url(&url),
            Message::Shortcut(action) => return self.handle_shortcut(action),
            _ => match &mut self.screen {
                Screen::Locked(_) => self.update_locked(message),
                Screen::Unlocked(_) => return self.update_unlocked(message),
            },
        }
        Task::none()
    }

    fn handle_shortcut(&mut self, action: ShortcutAction) -> Task<Message> {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            if matches!(action, ShortcutAction::Escape) {
                self.status_message = None;
            }
            return Task::none();
        };

        match action {
            ShortcutAction::FocusSearch => text_input::focus(search_input_id()),
            ShortcutAction::NewEntry => {
                unlocked.panel = RightPanel::EditForm(EntryForm::default());
                unlocked.confirm_delete = false;
                Task::none()
            }
            ShortcutAction::LockVault => {
                self.lock_now();
                text_input::focus(master_input_id())
            }
            ShortcutAction::Escape => {
                if unlocked.confirm_delete {
                    unlocked.confirm_delete = false;
                } else if !matches!(unlocked.panel, RightPanel::ViewEntry) {
                    unlocked.panel = RightPanel::ViewEntry;
                } else if !unlocked.search_query.is_empty() {
                    unlocked.search_query.clear();
                } else {
                    self.status_message = None;
                }
                Task::none()
            }
        }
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
                            sort_order: SortOrder::Alphabetical,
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
    fn update_unlocked(&mut self, message: Message) -> Task<Message> {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            return Task::none();
        };

        match message {
            Message::LockVault => {
                self.lock_now();
                return text_input::focus(master_input_id());
            }
            Message::SearchChanged(q) => {
                unlocked.search_query = q;
                unlocked.confirm_delete = false;
            }
            Message::ClearSearch => {
                unlocked.search_query.clear();
                unlocked.confirm_delete = false;
            }
            Message::ToggleSortOrder => {
                unlocked.sort_order = unlocked.sort_order.toggle();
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
            Message::ToggleShowMasterFormPasswords(show) => {
                if let RightPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.show_passwords = show;
                }
            }
            Message::SubmitChangeMasterPassword => self.submit_change_master_password(),
            _ => {}
        }
        Task::none()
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
                self.set_info("Vault encrypted and saved.");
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
                self.set_info("Master password rotated and vault re-encrypted.");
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

        if let Some(banner) = &mut self.status_message {
            if let Some(rem) = &mut banner.remaining_seconds {
                if *rem <= 1 {
                    self.status_message = None;
                } else {
                    *rem -= 1;
                }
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
                        "{label} copied — clipboard auto-clears in {CLIPBOARD_CLEAR_SECONDS}s."
                    ));
                } else {
                    self.set_info(format!("{label} copied to clipboard."));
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

    fn handle_browse_vault(&mut self, create_mode: bool) -> Task<Message> {
        let dialog = FileDialog::new()
            .add_filter("MyPass Vault", &["mypass"])
            .set_file_name("personal.mypass");
        let chosen = if create_mode {
            dialog.save_file()
        } else {
            dialog.pick_file()
        };
        if let Some(path) = chosen {
            return self.switch_vault_path(path);
        }
        Task::none()
    }

    fn switch_vault_path(&mut self, path: PathBuf) -> Task<Message> {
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
        text_input::focus(master_input_id())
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
            remaining_seconds: Some(INFO_TOAST_SECONDS),
        });
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.status_message = Some(StatusBanner {
            text: msg.into(),
            is_error: true,
            remaining_seconds: None,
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
            let label = if banner.is_error { "Error" } else { "Notice" };
            let text_style = if banner.is_error {
                theme::danger_text_style
            } else {
                theme::success_text_style
            };
            container(
                row![
                    text(label)
                        .size(12)
                        .font(theme::FONT_BOLD)
                        .style(text_style),
                    text(&banner.text).size(13),
                    Space::with_width(Length::Fill),
                    button(text("×").size(14))
                        .style(theme::ghost_button)
                        .on_press(Message::DismissStatus)
                        .padding([2, 8]),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .style(theme::toast_banner_style(banner.is_error))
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
        let mut card_col = column![
            view_locked_header(locked),
            horizontal_rule(1).style(theme::subtle_rule),
            field_label("MASTER PASSWORD"),
            row![
                text_input("Enter master password...", &locked.master_password)
                    .id(master_input_id())
                    .style(theme::styled_input)
                    .secure(!locked.show_password)
                    .on_input(Message::MasterPasswordChanged)
                    .on_submit(Message::SubmitAuth)
                    .padding(11),
                button(
                    text(if locked.show_password { "Hide" } else { "Show" })
                        .size(12)
                        .font(theme::FONT_SEMIBOLD)
                )
                .style(theme::secondary_button)
                .on_press(Message::ToggleShowAuthPassword(!locked.show_password))
                .padding([11, 14]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .max_width(460);

        if !locked.vault_exists {
            card_col = card_col
                .push(field_label("CONFIRM MASTER PASSWORD"))
                .push(
                    text_input("Re-enter master password...", &locked.confirm_password)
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
            .push(Space::with_height(4))
            .push(
                button(
                    container(text(action_label).size(14).font(theme::FONT_SEMIBOLD))
                        .width(Length::Fill)
                        .center_x(Length::Fill),
                )
                .style(theme::primary_button)
                .on_press(Message::SubmitAuth)
                .width(Length::Fill)
                .padding([12, 18]),
            )
            .push(Space::with_height(2))
            .push(horizontal_rule(1).style(theme::subtle_rule))
            .push(self.view_locked_footer());

        if let Some(recent) = self.view_recent_vaults(&locked.vault_path) {
            card_col = card_col.push(recent);
        }

        let card = container(card_col)
            .style(theme::elevated_card_style)
            .padding(28);

        let security_caption = text("Argon2id  •  XChaCha20-Poly1305  •  100% Offline Local Vault")
            .size(11)
            .style(theme::muted_text_style);

        let stack = column![card, security_caption]
            .spacing(16)
            .align_x(Alignment::Center);

        container(stack)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(24)
            .into()
    }

    fn view_locked_footer(&self) -> Element<'_, Message> {
        row![
            button(text("Open Vault...").size(12))
                .style(theme::secondary_button)
                .on_press(Message::BrowseOpenVault)
                .padding([7, 12]),
            button(text("New Vault...").size(12))
                .style(theme::secondary_button)
                .on_press(Message::BrowseNewVault)
                .padding([7, 12]),
            Space::with_width(Length::Fill),
            button(
                text(if self.config.dark_mode {
                    "Light Theme"
                } else {
                    "Dark Theme"
                })
                .size(12),
            )
            .style(theme::ghost_button)
            .on_press(Message::ToggleTheme)
            .padding([7, 12]),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_recent_vaults<'a>(
        &'a self,
        active_path: &'a std::path::Path,
    ) -> Option<Element<'a, Message>> {
        if self.config.recent_vaults.len() <= 1 {
            return None;
        }
        let mut recent_col = column![field_label("RECENT VAULTS")].spacing(6);
        for path in &self.config.recent_vaults {
            let is_active = path == active_path;
            let row_content = row![
                text(file_label(path)).size(12).font(if is_active {
                    theme::FONT_SEMIBOLD
                } else {
                    iced::Font::DEFAULT
                }),
                Space::with_width(Length::Fill),
                text(if is_active { "Active" } else { "Switch" })
                    .size(11)
                    .style(if is_active {
                        theme::accent_text_style
                    } else {
                        theme::muted_text_style
                    }),
            ]
            .align_y(Alignment::Center);

            recent_col = recent_col.push(
                button(row_content)
                    .style(theme::nav_button(is_active))
                    .on_press(Message::SwitchRecentVault(path.clone()))
                    .width(Length::Fill)
                    .padding([7, 10]),
            );
        }
        Some(recent_col.into())
    }

    fn view_unlocked<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let top_bar = self.view_top_bar(unlocked);
        let sidebar = view_sidebar(unlocked);
        let entry_list = view_entry_list(unlocked);
        let detail = view_right_panel(unlocked);

        let workspace_body = row![
            sidebar,
            vertical_rule(1).style(theme::subtle_rule),
            entry_list,
            vertical_rule(1).style(theme::subtle_rule),
            detail,
        ]
        .height(Length::Fill)
        .width(Length::Fill);

        column![
            top_bar,
            horizontal_rule(1).style(theme::subtle_rule),
            workspace_body
        ]
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
    }

    fn view_top_bar<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let remaining_lock = AUTO_LOCK_SECONDS.saturating_sub(self.idle_seconds);
        let mins = remaining_lock / 60;
        let secs = remaining_lock % 60;
        let vault_name = file_label(&unlocked.vault_path);

        let mut bar = row![
            row![
                brand_logo(30),
                text("MyPass").size(17).font(theme::FONT_BOLD),
                container(text(vault_name).size(11).font(theme::FONT_SEMIBOLD))
                    .style(theme::pill_badge_style)
                    .padding([4, 10]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            Space::with_width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some((clip_secs, _)) = &self.clipboard_countdown {
            bar = bar.push(
                container(
                    row![
                        text(format!("Clipboard {clip_secs}s"))
                            .size(11)
                            .font(theme::FONT_SEMIBOLD),
                        button(text("Clear").size(11).font(theme::FONT_SEMIBOLD))
                            .style(theme::ghost_button)
                            .on_press(Message::ClearClipboardNow)
                            .padding([1, 6]),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .style(theme::warning_pill_style)
                .padding([3, 10]),
            );
        }

        let lock_pill_style = if remaining_lock <= 60 {
            theme::warning_pill_style
        } else {
            theme::muted_pill_style
        };

        bar = bar
            .push(
                container(text(format!("Auto-lock {mins}:{secs:02}")).size(11))
                    .style(lock_pill_style)
                    .padding([5, 10]),
            )
            .push(
                button(text("+ New Entry").size(13).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::StartNewEntry)
                    .padding([7, 14]),
            )
            .push(
                button(
                    text(if self.config.dark_mode {
                        "Light"
                    } else {
                        "Dark"
                    })
                    .size(12)
                    .font(theme::FONT_SEMIBOLD),
                )
                .style(theme::secondary_button)
                .on_press(Message::ToggleTheme)
                .padding([7, 12]),
            )
            .push(
                button(text("Lock").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::danger_subtle_button)
                    .on_press(Message::LockVault)
                    .padding([7, 14]),
            );

        container(bar)
            .style(theme::top_bar_style)
            .width(Length::Fill)
            .padding([10, 18])
            .into()
    }
}

fn view_locked_header(locked: &LockedState) -> Element<'_, Message> {
    let heading = if locked.vault_exists {
        "Unlock Your Vault"
    } else {
        "Create New Vault"
    };
    let subtitle = if locked.vault_exists {
        "Enter your master password to decrypt credentials locally."
    } else {
        "Choose a strong master password to initialize an encrypted vault."
    };
    let vault_name = file_label(&locked.vault_path);

    column![
        row![
            brand_logo(48),
            column![
                row![
                    text(heading).size(22).font(theme::FONT_BOLD),
                    Space::with_width(Length::Fill),
                    container(text(vault_name).size(11).font(theme::FONT_SEMIBOLD))
                        .style(theme::pill_badge_style)
                        .padding([4, 10]),
                ]
                .align_y(Alignment::Center),
                text(subtitle).size(12).style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
        container(
            text(format!("{}", locked.vault_path.display()))
                .size(11)
                .style(theme::muted_text_style),
        )
        .style(theme::field_row_style)
        .padding([8, 12])
        .width(Length::Fill),
    ]
    .spacing(10)
    .into()
}

fn view_sidebar(unlocked: &UnlockedState) -> Element<'_, Message> {
    let entries = unlocked.session.vault().entries();
    let total_count = entries.len();
    let fav_count = entries.iter().filter(|e| e.is_favorite()).count();
    let audit = audit_vault(unlocked.session.vault());

    let mut col = column![
        section_header("VAULT"),
        sidebar_nav_item(
            "All Items",
            total_count,
            unlocked.filter == SidebarFilter::All,
            Message::FilterSelected(SidebarFilter::All),
        ),
        sidebar_nav_item(
            "Favorites",
            fav_count,
            unlocked.filter == SidebarFilter::Favorites,
            Message::FilterSelected(SidebarFilter::Favorites),
        ),
        Space::with_height(8),
        horizontal_rule(1).style(theme::subtle_rule),
        Space::with_height(6),
        section_header("CATEGORIES"),
    ]
    .spacing(4);

    for &cat in Category::all() {
        let count = entries.iter().filter(|e| e.category() == cat).count();
        let active = unlocked.filter == SidebarFilter::Category(cat);
        col = col.push(sidebar_nav_item(
            cat.to_string(),
            count,
            active,
            Message::FilterSelected(SidebarFilter::Category(cat)),
        ));
    }

    let health_badge: Element<'_, Message> = if total_count > 0 {
        let (fg, bg) = theme::health_score_colors(audit.health_score);
        container(
            text(format!("{}%", audit.health_score))
                .size(11)
                .font(theme::FONT_SEMIBOLD),
        )
        .style(theme::colored_pill_style(fg, bg))
        .padding([2, 7])
        .into()
    } else {
        Space::with_width(0).into()
    };

    col = col
        .push(Space::with_height(Length::Fill))
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(Space::with_height(6))
        .push(view_sidebar_tools(unlocked, health_badge));

    container(col)
        .style(theme::sidebar_style)
        .width(228)
        .height(Length::Fill)
        .padding(14)
        .into()
}

fn view_sidebar_tools<'a>(
    unlocked: &'a UnlockedState,
    health_badge: Element<'a, Message>,
) -> Element<'a, Message> {
    column![
        section_header("TOOLS"),
        button(
            text("Password Generator")
                .size(13)
                .font(theme::FONT_SEMIBOLD),
        )
        .style(theme::nav_button(matches!(
            unlocked.panel,
            RightPanel::Generator(_)
        )))
        .on_press(Message::OpenGenerator)
        .padding([8, 12])
        .width(Length::Fill),
        button(
            row![
                text("Security Audit").size(13).font(theme::FONT_SEMIBOLD),
                Space::with_width(Length::Fill),
                health_badge,
            ]
            .align_y(Alignment::Center),
        )
        .style(theme::nav_button(matches!(
            unlocked.panel,
            RightPanel::HealthAudit
        )))
        .on_press(Message::OpenHealthAudit)
        .padding([8, 12])
        .width(Length::Fill),
        button(text("Master Password").size(13).font(theme::FONT_SEMIBOLD))
            .style(theme::nav_button(matches!(
                unlocked.panel,
                RightPanel::ChangeMasterPassword(_)
            )))
            .on_press(Message::OpenChangePassword)
            .padding([8, 12])
            .width(Length::Fill),
        Space::with_height(4),
        text("Ctrl+F Search • Ctrl+N New • Ctrl+L Lock")
            .size(10)
            .style(theme::muted_text_style),
    ]
    .spacing(4)
    .into()
}

fn sidebar_nav_item<'a>(
    label: impl Into<String>,
    count: usize,
    active: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let content = row![
        text(label.into()).size(13).font(if active {
            theme::FONT_SEMIBOLD
        } else {
            iced::Font::DEFAULT
        }),
        Space::with_width(Length::Fill),
        container(text(count.to_string()).size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::count_badge_style(active))
            .padding([2, 7]),
    ]
    .align_y(Alignment::Center);

    button(content)
        .style(theme::nav_button(active))
        .on_press(on_press)
        .padding([8, 12])
        .width(Length::Fill)
        .into()
}

fn filtered_entries(unlocked: &UnlockedState) -> Vec<&VaultEntry> {
    let mut list: Vec<&VaultEntry> = match unlocked.filter {
        SidebarFilter::All => unlocked.session.search(&unlocked.search_query, None),
        SidebarFilter::Favorites => unlocked
            .session
            .search(&unlocked.search_query, None)
            .into_iter()
            .filter(|e| e.is_favorite())
            .collect(),
        SidebarFilter::Category(cat) => unlocked.session.search(&unlocked.search_query, Some(cat)),
    };

    match unlocked.sort_order {
        SortOrder::Alphabetical => {
            list.sort_by(|a, b| {
                a.title()
                    .to_ascii_lowercase()
                    .cmp(&b.title().to_ascii_lowercase())
            });
        }
        SortOrder::RecentlyUpdated => {
            list.sort_by_key(|a| std::cmp::Reverse(a.updated_at()));
        }
    }
    list
}

fn view_entry_list(unlocked: &UnlockedState) -> Element<'_, Message> {
    let filtered = filtered_entries(unlocked);
    let total_in_vault = unlocked.session.vault().len();

    let mut search_bar = row![
        text_input("Search title, username, URL...", &unlocked.search_query)
            .id(search_input_id())
            .style(theme::styled_input)
            .on_input(Message::SearchChanged)
            .padding(10),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !unlocked.search_query.is_empty() {
        search_bar = search_bar.push(
            button(text("×").size(15))
                .style(theme::ghost_button)
                .on_press(Message::ClearSearch)
                .padding([8, 10]),
        );
    }

    let count_label = if filtered.len() == total_in_vault {
        if total_in_vault == 1 {
            "1 item".to_owned()
        } else {
            format!("{total_in_vault} items")
        }
    } else {
        format!("{} of {} items", filtered.len(), total_in_vault)
    };

    let meta_row = row![
        text(count_label).size(11).style(theme::muted_text_style),
        Space::with_width(Length::Fill),
        button(text(unlocked.sort_order.label()).size(11))
            .style(theme::ghost_button)
            .on_press(Message::ToggleSortOrder)
            .padding([3, 8]),
    ]
    .align_y(Alignment::Center);

    let mut list_col = column![].spacing(8);
    if filtered.is_empty() {
        list_col = list_col.push(view_entry_list_empty(unlocked.search_query.is_empty()));
    } else {
        for entry in filtered {
            let selected = unlocked.selected_entry == Some(entry.id());
            list_col = list_col.push(view_entry_list_item(entry, selected));
        }
    }

    let pane = column![
        search_bar,
        meta_row,
        scrollable(list_col)
            .style(theme::thin_scrollable)
            .height(Length::Fill),
    ]
    .spacing(10);

    container(pane)
        .style(theme::list_pane_style)
        .width(320)
        .height(Length::Fill)
        .padding(14)
        .into()
}

fn view_entry_list_empty(search_is_empty: bool) -> Element<'static, Message> {
    let empty_box = if search_is_empty {
        column![
            text("No entries here yet")
                .size(14)
                .font(theme::FONT_SEMIBOLD),
            text("Add your first encrypted credential to get started.")
                .size(12)
                .style(theme::muted_text_style),
            Space::with_height(4),
            button(text("+ Add Entry").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::StartNewEntry)
                .padding([6, 14]),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
    } else {
        column![
            text("No matching entries")
                .size(14)
                .font(theme::FONT_SEMIBOLD),
            text("Try another keyword or clear the search filter.")
                .size(12)
                .style(theme::muted_text_style),
            Space::with_height(4),
            button(text("Clear Search").size(12))
                .style(theme::secondary_button)
                .on_press(Message::ClearSearch)
                .padding([6, 12]),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
    };

    container(empty_box)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([36, 12])
        .into()
}

fn view_entry_list_item(entry: &VaultEntry, selected: bool) -> Element<'_, Message> {
    let initial = first_initial(entry.title());

    let mut title_row = row![text(entry.title()).size(14).font(theme::FONT_SEMIBOLD)]
        .spacing(6)
        .align_y(Alignment::Center);

    if entry.is_favorite() {
        title_row = title_row.push(
            text("*")
                .size(14)
                .font(theme::FONT_BOLD)
                .style(theme::favorite_text_style),
        );
    }

    let mut badges_row = row![container(text(entry.category().to_string()).size(10))
        .style(theme::category_badge_style(entry.category()))
        .padding([2, 7]),]
    .spacing(4)
    .align_y(Alignment::Center);

    if entry.totp_secret().is_some() {
        badges_row = badges_row.push(
            container(text("2FA").size(9).font(theme::FONT_BOLD))
                .style(theme::muted_pill_style)
                .padding([2, 5]),
        );
    }

    let username_display = if entry.username().is_empty() {
        "No username"
    } else {
        entry.username()
    };

    let item_row = row![
        avatar_box(&initial, entry.title(), 36, 14),
        column![
            title_row,
            text(username_display)
                .size(12)
                .style(theme::muted_text_style),
            badges_row,
        ]
        .spacing(3)
        .width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    button(item_row)
        .style(theme::entry_item_button(selected))
        .on_press(Message::SelectEntry(entry.id()))
        .width(Length::Fill)
        .padding(10)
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
        return view_empty_detail();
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

    if let Some(url_row) = view_entry_url(entry) {
        card_col = card_col.push(url_row);
    }

    if let Some(notes_row) = view_entry_notes(entry) {
        card_col = card_col.push(notes_row);
    }

    let updated_label = format_unix_timestamp(entry.updated_at());
    let created_label = format_unix_timestamp(entry.created_at());
    card_col = card_col
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(
            row![
                text(format!("Updated {updated_label}"))
                    .size(11)
                    .style(theme::muted_text_style),
                Space::with_width(Length::Fill),
                text(format!("Created {created_label}"))
                    .size(11)
                    .style(theme::muted_text_style),
            ]
            .align_y(Alignment::Center),
        );

    let main_card = container(card_col)
        .style(theme::card_style)
        .padding(22)
        .width(Length::Fill);

    let full_detail = column![main_card, view_delete_bar(unlocked.confirm_delete)].spacing(16);

    scrollable(full_detail)
        .style(theme::thin_scrollable)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn view_empty_detail() -> Element<'static, Message> {
    let hero = container(
        column![
            brand_logo(60),
            text("No Entry Selected").size(22).font(theme::FONT_BOLD),
            text("Select an item from the list or create a new encrypted credential.")
                .size(13)
                .style(theme::muted_text_style),
            Space::with_height(8),
            button(
                text("+ Create New Entry")
                    .size(14)
                    .font(theme::FONT_SEMIBOLD)
            )
            .style(theme::primary_button)
            .on_press(Message::StartNewEntry)
            .padding([10, 22]),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .style(theme::elevated_card_style)
    .padding(36);

    container(hero)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn view_entry_url(entry: &VaultEntry) -> Option<Element<'_, Message>> {
    let url = entry.url()?;
    Some(
        container(
            row![
                column![field_label("WEBSITE"), text(url).size(14)]
                    .spacing(3)
                    .width(Length::Fill),
                button(text("Copy").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::CopyText {
                        label: "URL",
                        value: url.to_owned(),
                        is_secret: false,
                    })
                    .padding([7, 12]),
                button(text("Open").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::OpenUrl(url.to_owned()))
                    .padding([7, 12]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(14)
        .into(),
    )
}

fn view_entry_notes(entry: &VaultEntry) -> Option<Element<'_, Message>> {
    let notes = entry.notes()?;
    Some(
        container(
            column![
                row![
                    field_label("NOTES"),
                    Space::with_width(Length::Fill),
                    button(text("Copy").size(11).font(theme::FONT_SEMIBOLD))
                        .style(theme::ghost_button)
                        .on_press(Message::CopyText {
                            label: "Notes",
                            value: notes.expose().to_owned(),
                            is_secret: true,
                        })
                        .padding([3, 8]),
                ]
                .align_y(Alignment::Center),
                text(notes.expose()).size(14),
            ]
            .spacing(6),
        )
        .style(theme::field_row_style)
        .padding(14)
        .width(Length::Fill)
        .into(),
    )
}

fn view_entry_header(entry: &VaultEntry) -> Element<'_, Message> {
    let initial = first_initial(entry.title());
    let fav_label = if entry.is_favorite() {
        "* Favorited"
    } else {
        "Favorite"
    };

    row![
        avatar_box(&initial, entry.title(), 48, 19),
        column![
            text(entry.title()).size(22).font(theme::FONT_BOLD),
            row![container(
                text(entry.category().to_string())
                    .size(11)
                    .font(theme::FONT_SEMIBOLD)
            )
            .style(theme::category_badge_style(entry.category()))
            .padding([3, 9]),]
            .spacing(6),
        ]
        .spacing(4)
        .width(Length::Fill),
        button(text(fav_label).size(12).font(theme::FONT_SEMIBOLD))
            .style(theme::favorite_button(entry.is_favorite()))
            .on_press(Message::ToggleFavorite(entry.id()))
            .padding([8, 13]),
        button(text("Edit").size(12).font(theme::FONT_SEMIBOLD))
            .style(theme::primary_button)
            .on_press(Message::StartEditEntry(entry.id()))
            .padding([8, 16]),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn view_entry_credentials(entry: &VaultEntry, show_password: bool) -> Element<'_, Message> {
    let pw_display = if show_password {
        entry.password().expose()
    } else {
        "••••••••••••••••"
    };
    let show_btn_label = if show_password { "Hide" } else { "Show" };
    let strength = estimate_strength(entry.password().expose());
    let (strength_color, strength_tint, _) = theme::strength_visuals(strength);

    column![
        container(
            row![
                column![
                    field_label("USERNAME"),
                    text(if entry.username().is_empty() {
                        "—"
                    } else {
                        entry.username()
                    })
                    .size(15),
                ]
                .spacing(3)
                .width(Length::Fill),
                button(text("Copy").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::CopyText {
                        label: "Username",
                        value: entry.username().to_owned(),
                        is_secret: false,
                    })
                    .padding([7, 13]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(14),
        container(
            row![
                column![
                    row![
                        field_label("PASSWORD"),
                        container(
                            text(strength.to_string())
                                .size(10)
                                .font(theme::FONT_SEMIBOLD)
                        )
                        .style(theme::colored_pill_style(strength_color, strength_tint))
                        .padding([2, 7]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(pw_display).size(15).font(theme::FONT_MONO),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(text(show_btn_label).size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::ToggleDetailPassword)
                    .padding([7, 13]),
                button(text("Copy").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::CopyText {
                        label: "Password",
                        value: entry.password().expose().to_owned(),
                        is_secret: true,
                    })
                    .padding([7, 14]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(14),
    ]
    .spacing(10)
    .into()
}

fn view_delete_bar(confirm_delete: bool) -> Element<'static, Message> {
    if confirm_delete {
        container(
            row![
                column![
                    text("Delete this entry permanently?")
                        .size(13)
                        .font(theme::FONT_BOLD)
                        .style(theme::danger_text_style),
                    text("This removes the credential and re-encrypts the vault immediately.")
                        .size(11)
                        .style(theme::muted_text_style),
                ]
                .spacing(2),
                Space::with_width(Length::Fill),
                button(text("Cancel").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::CancelDeleteEntry)
                    .padding([7, 14]),
                button(text("Yes, Delete").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::danger_button)
                    .on_press(Message::ConfirmDeleteEntry)
                    .padding([7, 14]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .style(theme::warning_bar_style)
        .padding(14)
        .width(Length::Fill)
        .into()
    } else {
        row![
            Space::with_width(Length::Fill),
            button(text("Delete Entry").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::danger_subtle_button)
                .on_press(Message::RequestDeleteEntry)
                .padding([8, 16]),
        ]
        .into()
    }
}

fn view_entry_form(form: &EntryForm) -> Element<'_, Message> {
    let heading = if form.editing_id.is_some() {
        "Edit Entry"
    } else {
        "New Credential Entry"
    };
    let subtitle = if form.editing_id.is_some() {
        "Update credential details. Saving will re-encrypt the vault with a fresh nonce."
    } else {
        "Store a new encrypted login, financial credential, or secure note."
    };

    let form_col = column![
        column![
            text(heading).size(22).font(theme::FONT_BOLD),
            text(subtitle).size(12).style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        column![
            field_label("TITLE *"),
            text_input("e.g. GitHub, Stripe, AWS Console", &form.title)
                .style(theme::styled_input)
                .on_input(Message::FormTitleChanged)
                .padding(10),
        ]
        .spacing(5),
        row![
            column![
                field_label("USERNAME / EMAIL"),
                text_input("name@example.com", &form.username)
                    .style(theme::styled_input)
                    .on_input(Message::FormUsernameChanged)
                    .padding(10),
            ]
            .spacing(5)
            .width(Length::FillPortion(3)),
            column![
                field_label("CATEGORY"),
                pick_list(
                    Category::all(),
                    Some(form.category),
                    Message::FormCategoryChanged
                )
                .style(theme::styled_pick_list)
                .padding(10)
                .width(Length::Fill),
            ]
            .spacing(5)
            .width(Length::FillPortion(2)),
        ]
        .spacing(12),
        view_entry_form_password_section(form),
        view_entry_form_optional_fields(form),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            Space::with_width(Length::Fill),
            button(text("Cancel").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CancelForm)
                .padding([10, 18]),
            button(text("Save Entry").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::SaveEntryForm)
                .padding([10, 22]),
        ]
        .spacing(10),
    ]
    .spacing(14)
    .max_width(580);

    scrollable(
        container(form_col)
            .style(theme::card_style)
            .padding(24)
            .width(Length::Fill),
    )
    .style(theme::thin_scrollable)
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_entry_form_password_section(form: &EntryForm) -> Element<'_, Message> {
    column![
        field_label("PASSWORD"),
        row![
            text_input("Enter or generate a strong password", &form.password)
                .style(theme::styled_input)
                .secure(!form.show_password)
                .on_input(Message::FormPasswordChanged)
                .padding(10),
            button(
                text(if form.show_password { "Hide" } else { "Show" })
                    .size(12)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::secondary_button)
            .on_press(Message::FormToggleShowPassword(!form.show_password))
            .padding([10, 12]),
            button(text("Generate").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::FormGeneratePassword)
                .padding([10, 14]),
        ]
        .spacing(8),
        view_strength_meter(&form.password),
    ]
    .spacing(6)
    .into()
}

fn view_entry_form_optional_fields(form: &EntryForm) -> Element<'_, Message> {
    column![
        column![
            field_label("WEBSITE URL (OPTIONAL)"),
            text_input("https://example.com", &form.url)
                .style(theme::styled_input)
                .on_input(Message::FormUrlChanged)
                .padding(10),
        ]
        .spacing(5),
        column![
            field_label("2FA / TOTP SECRET (BASE32, OPTIONAL)"),
            text_input("JBSWY3DPEHPK3PXP", &form.totp_secret)
                .style(theme::styled_input)
                .on_input(Message::FormTotpChanged)
                .padding(10),
        ]
        .spacing(5),
        column![
            field_label("NOTES (OPTIONAL)"),
            text_input(
                "Recovery hints, account details, or secure notes...",
                &form.notes
            )
            .style(theme::styled_input)
            .on_input(Message::FormNotesChanged)
            .padding(10),
        ]
        .spacing(5),
    ]
    .spacing(12)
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
        column![
            text("Password Generator").size(22).font(theme::FONT_BOLD),
            text("Cryptographically secure passwords generated via OS CSPRNG.")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        container(
            row![text(preview)
                .size(18)
                .font(theme::FONT_MONO_BOLD)
                .width(Length::Fill),]
            .align_y(Alignment::Center),
        )
        .style(theme::code_display_style)
        .padding(16)
        .width(Length::Fill),
        view_strength_meter(preview),
        Space::with_height(4),
        row![
            field_label("PASSWORD LENGTH"),
            Space::with_width(Length::Fill),
            container(
                text(format!("{} chars", gen_state.config.length))
                    .size(11)
                    .font(theme::FONT_SEMIBOLD)
            )
            .style(theme::pill_badge_style)
            .padding([3, 9]),
        ]
        .align_y(Alignment::Center),
        slider(8.0..=64.0, len_f32, Message::GenLengthChanged).style(theme::styled_slider),
        Space::with_height(4),
        view_generator_options(&gen_state.config),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            button(text("Regenerate").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::GeneratePasswordNow)
                .padding([10, 18]),
            button(text("Copy Password").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::CopyText {
                    label: "Generated password",
                    value: preview.to_owned(),
                    is_secret: true,
                })
                .padding([10, 20]),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .max_width(560);

    scrollable(
        container(gen_col)
            .style(theme::card_style)
            .padding(24)
            .width(Length::Fill),
    )
    .style(theme::thin_scrollable)
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_generator_options(cfg: &PasswordGeneratorConfig) -> Element<'_, Message> {
    column![
        field_label("CHARACTER SETS"),
        row![
            column![
                checkbox("Uppercase (A-Z)", cfg.uppercase)
                    .style(theme::styled_checkbox)
                    .on_toggle(Message::GenUppercaseToggled),
                checkbox("Lowercase (a-z)", cfg.lowercase)
                    .style(theme::styled_checkbox)
                    .on_toggle(Message::GenLowercaseToggled),
            ]
            .spacing(10)
            .width(Length::Fill),
            column![
                checkbox("Digits (0-9)", cfg.digits)
                    .style(theme::styled_checkbox)
                    .on_toggle(Message::GenDigitsToggled),
                checkbox("Symbols (!@#$...)", cfg.symbols)
                    .style(theme::styled_checkbox)
                    .on_toggle(Message::GenSymbolsToggled),
            ]
            .spacing(10)
            .width(Length::Fill),
        ]
        .spacing(16),
        checkbox(
            "Exclude ambiguous characters (0, O, o, 1, l, I)",
            cfg.exclude_ambiguous,
        )
        .style(theme::styled_checkbox)
        .on_toggle(Message::GenAmbiguousToggled),
    ]
    .spacing(10)
    .into()
}

fn view_change_password(form: &ChangePasswordForm) -> Element<'_, Message> {
    let passwords_match = !form.confirm.is_empty() && form.new_password == form.confirm;
    let mismatch = !form.confirm.is_empty() && form.new_password != form.confirm;

    let mut col = column![
        column![
            text("Rotate Master Password")
                .size(22)
                .font(theme::FONT_BOLD),
            text("Generates a new Argon2id salt, derives a fresh 256-bit key, and atomically re-encrypts the vault.")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        column![
            field_label("CURRENT MASTER PASSWORD"),
            text_input("Enter current master password", &form.current)
                .style(theme::styled_input)
                .secure(!form.show_passwords)
                .on_input(Message::CurrentMasterChanged)
                .padding(10),
        ]
        .spacing(5),
        column![
            field_label("NEW MASTER PASSWORD"),
            text_input("Enter new master password", &form.new_password)
                .style(theme::styled_input)
                .secure(!form.show_passwords)
                .on_input(Message::NewMasterChanged)
                .padding(10),
            view_strength_meter(&form.new_password),
        ]
        .spacing(6),
        column![
            field_label("CONFIRM NEW MASTER PASSWORD"),
            text_input("Re-enter new master password", &form.confirm)
                .style(theme::styled_input)
                .secure(!form.show_passwords)
                .on_input(Message::ConfirmNewMasterChanged)
                .padding(10),
        ]
        .spacing(5),
    ]
    .spacing(12)
    .max_width(520);

    if mismatch {
        col = col.push(
            text("Passwords do not match.")
                .size(12)
                .style(theme::danger_text_style),
        );
    } else if passwords_match {
        col = col.push(
            text("Passwords match.")
                .size(12)
                .style(theme::success_text_style),
        );
    }

    col = col
        .push(
            checkbox("Show passwords", form.show_passwords)
                .style(theme::styled_checkbox)
                .on_toggle(Message::ToggleShowMasterFormPasswords),
        )
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(
            row![
                Space::with_width(Length::Fill),
                button(text("Cancel").size(13).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::CancelForm)
                    .padding([10, 18]),
                button(
                    text("Update Master Password")
                        .size(13)
                        .font(theme::FONT_SEMIBOLD)
                )
                .style(theme::primary_button)
                .on_press(Message::SubmitChangeMasterPassword)
                .padding([10, 20]),
            ]
            .spacing(10),
        );

    scrollable(
        container(col)
            .style(theme::card_style)
            .padding(24)
            .width(Length::Fill),
    )
    .style(theme::thin_scrollable)
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_strength_meter(password: &str) -> Element<'_, Message> {
    let strength = estimate_strength(password);
    let (color, _, score) = theme::strength_visuals(strength);
    column![
        row![
            text("Password Strength")
                .size(11)
                .style(theme::muted_text_style),
            Space::with_width(Length::Fill),
            text(strength.to_string())
                .size(11)
                .font(theme::FONT_SEMIBOLD)
                .color(color),
        ],
        progress_bar(0.0..=100.0, score)
            .style(theme::colored_bar(color))
            .height(6),
    ]
    .spacing(5)
    .into()
}

fn view_totp_section(entry: &VaultEntry) -> Option<Element<'_, Message>> {
    let secret = entry.totp_secret()?;
    match current_totp(secret.expose()) {
        Ok(totp) => {
            #[allow(clippy::cast_precision_loss)]
            let rem = totp.remaining_seconds as f32;
            let bar_color = if totp.remaining_seconds <= 5 {
                iced::Color::from_rgb(0.94, 0.27, 0.27)
            } else {
                iced::Color::from_rgb(0.27, 0.58, 0.97)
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
                                field_label("2FA / TOTP CODE"),
                                text(formatted_code).size(24).font(theme::FONT_MONO_BOLD),
                            ]
                            .spacing(3),
                            Space::with_width(Length::Fill),
                            container(
                                text(format!("{}s left", totp.remaining_seconds))
                                    .size(11)
                                    .font(theme::FONT_SEMIBOLD)
                            )
                            .style(if totp.remaining_seconds <= 5 {
                                theme::warning_pill_style
                            } else {
                                theme::muted_pill_style
                            })
                            .padding([4, 9]),
                            button(text("Copy 2FA").size(12).font(theme::FONT_SEMIBOLD))
                                .style(theme::secondary_button)
                                .on_press(Message::CopyText {
                                    label: "2FA Code",
                                    value: totp.code,
                                    is_secret: true,
                                })
                                .padding([7, 13]),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                        progress_bar(0.0..=30.0, rem)
                            .style(theme::colored_bar(bar_color))
                            .height(5),
                    ]
                    .spacing(10),
                )
                .style(theme::field_row_style)
                .padding(14)
                .into(),
            )
        }
        Err(_) => Some(
            container(
                text("Invalid Base32 TOTP secret. Edit this entry to fix it.")
                    .size(12)
                    .style(theme::danger_text_style),
            )
            .style(theme::warning_bar_style)
            .padding(12)
            .width(Length::Fill)
            .into(),
        ),
    }
}

fn view_health_audit(unlocked: &UnlockedState) -> Element<'_, Message> {
    let report = audit_vault(unlocked.session.vault());
    let score_f32 = f32::from(report.health_score);
    let (score_color, score_soft) = theme::health_score_colors(report.health_score);

    let weak_color = if report.weak_entries.is_empty() {
        iced::Color::from_rgb(0.18, 0.80, 0.44)
    } else {
        iced::Color::from_rgb(0.94, 0.27, 0.27)
    };
    let reused_color = if report.reused_groups.is_empty() {
        iced::Color::from_rgb(0.18, 0.80, 0.44)
    } else {
        iced::Color::from_rgb(0.96, 0.62, 0.04)
    };

    let stats_row = row![
        stat_card("TOTAL ITEMS", report.total_entries.to_string(), None),
        stat_card(
            "WEAK / FAIR",
            report.weak_entries.len().to_string(),
            Some(weak_color),
        ),
        stat_card(
            "REUSED GROUPS",
            report.reused_groups.len().to_string(),
            Some(reused_color),
        ),
    ]
    .spacing(12);

    let audit_col = column![
        row![
            column![
                text("Security & Password Health")
                    .size(22)
                    .font(theme::FONT_BOLD),
                text("Live local audit of password strength and reuse across your vault.")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3),
            Space::with_width(Length::Fill),
            container(
                text(format!("{} / 100", report.health_score))
                    .size(15)
                    .font(theme::FONT_BOLD),
            )
            .style(theme::colored_pill_style(score_color, score_soft))
            .padding([6, 14]),
        ]
        .align_y(Alignment::Center),
        stats_row,
        column![
            row![
                field_label("OVERALL VAULT SCORE"),
                Space::with_width(Length::Fill),
                text(format!("{} entries audited", report.total_entries))
                    .size(11)
                    .style(theme::muted_text_style),
            ],
            progress_bar(0.0..=100.0, score_f32)
                .style(theme::colored_bar(score_color))
                .height(8),
        ]
        .spacing(6),
        horizontal_rule(1).style(theme::subtle_rule),
        view_weak_entries_section(unlocked, &report.weak_entries),
        horizontal_rule(1).style(theme::subtle_rule),
        view_reused_groups_section(unlocked, &report.reused_groups),
    ]
    .spacing(12);

    container(scrollable(audit_col).style(theme::thin_scrollable))
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_weak_entries_section<'a>(
    unlocked: &'a UnlockedState,
    weak_entries: &[EntryId],
) -> Element<'a, Message> {
    let mut section = column![
        text(format!("Weak / Fair Passwords ({})", weak_entries.len()))
            .size(15)
            .font(theme::FONT_BOLD),
    ]
    .spacing(8);

    if weak_entries.is_empty() {
        section = section.push(
            container(
                text("All passwords meet strong security standards.")
                    .size(13)
                    .style(theme::success_text_style),
            )
            .style(theme::field_row_style)
            .padding(12)
            .width(Length::Fill),
        );
        return section.into();
    }

    for id in weak_entries {
        if let Some(entry) = unlocked.session.vault().get_entry(*id) {
            let strength = estimate_strength(entry.password().expose());
            let (fg, bg, _) = theme::strength_visuals(strength);
            let initial = first_initial(entry.title());
            section = section.push(
                button(
                    row![
                        avatar_box(&initial, entry.title(), 32, 12),
                        column![
                            text(entry.title()).size(13).font(theme::FONT_SEMIBOLD),
                            text(entry.username())
                                .size(11)
                                .style(theme::muted_text_style),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        container(
                            text(strength.to_string())
                                .size(10)
                                .font(theme::FONT_SEMIBOLD),
                        )
                        .style(theme::colored_pill_style(fg, bg))
                        .padding([3, 8]),
                        text("Review >").size(12).style(theme::accent_text_style),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .style(theme::secondary_button)
                .on_press(Message::SelectEntry(*id))
                .width(Length::Fill)
                .padding(10),
            );
        }
    }

    section.into()
}

fn view_reused_groups_section<'a>(
    unlocked: &'a UnlockedState,
    reused_groups: &[Vec<EntryId>],
) -> Element<'a, Message> {
    let mut section = column![
        text(format!("Reused Password Groups ({})", reused_groups.len()))
            .size(15)
            .font(theme::FONT_BOLD),
    ]
    .spacing(8);

    if reused_groups.is_empty() {
        section = section.push(
            container(
                text("No reused passwords detected across your vault.")
                    .size(13)
                    .style(theme::success_text_style),
            )
            .style(theme::field_row_style)
            .padding(12)
            .width(Length::Fill),
        );
        return section.into();
    }

    for (idx, group) in reused_groups.iter().enumerate() {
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
        let label = format!("Group {} ({} items)", idx + 1, group.len());
        if let Some(id) = group.first().copied() {
            section = section.push(
                button(
                    row![
                        column![
                            text(label).size(13).font(theme::FONT_SEMIBOLD),
                            text(titles.join(", "))
                                .size(12)
                                .style(theme::muted_text_style),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        text("Inspect >").size(12).style(theme::accent_text_style),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .style(theme::secondary_button)
                .on_press(Message::SelectEntry(id))
                .width(Length::Fill)
                .padding(10),
            );
        }
    }

    section.into()
}

fn stat_card(label: &str, value: String, accent: Option<iced::Color>) -> Element<'_, Message> {
    let val_text = if let Some(color) = accent {
        text(value).size(24).font(theme::FONT_BOLD).color(color)
    } else {
        text(value).size(24).font(theme::FONT_BOLD)
    };
    container(column![field_label(label), val_text].spacing(4))
        .style(theme::field_row_style)
        .padding(14)
        .width(Length::Fill)
        .into()
}

fn section_header(label: &str) -> Element<'_, Message> {
    container(
        text(label)
            .size(10)
            .font(theme::FONT_BOLD)
            .style(theme::muted_text_style),
    )
    .padding([4, 6])
    .into()
}

fn field_label(label: &str) -> Element<'_, Message> {
    text(label)
        .size(10)
        .font(theme::FONT_BOLD)
        .style(theme::muted_text_style)
        .into()
}

fn brand_logo(size: u16) -> Element<'static, Message> {
    logo::view(size)
}

fn avatar_box<'a>(
    initials: &str,
    seed: &'a str,
    size: u16,
    font_size: u16,
) -> Element<'a, Message> {
    let len = f32::from(size);
    container(
        text(initials.to_owned())
            .size(font_size)
            .font(theme::FONT_BOLD),
    )
    .style(move |_| theme::avatar_badge_style(seed))
    .width(len)
    .height(len)
    .center_x(len)
    .center_y(len)
    .into()
}

fn first_initial(title: &str) -> String {
    title
        .chars()
        .next()
        .map_or('?', |c| c.to_ascii_uppercase())
        .to_string()
}

fn map_shortcut(key: &Key, modifiers: Modifiers) -> Option<Message> {
    if modifiers.command() {
        if let Key::Character(c) = key.as_ref() {
            return match c.to_ascii_lowercase().as_str() {
                "f" => Some(Message::Shortcut(ShortcutAction::FocusSearch)),
                "n" => Some(Message::Shortcut(ShortcutAction::NewEntry)),
                "l" => Some(Message::Shortcut(ShortcutAction::LockVault)),
                _ => None,
            };
        }
    }
    if matches!(key.as_ref(), Key::Named(Named::Escape)) {
        return Some(Message::Shortcut(ShortcutAction::Escape));
    }
    None
}

/// Formats a Unix epoch timestamp (seconds) into a human-readable UTC string
/// (e.g. `Dec 11, 2026 • 15:42 UTC`) without external date crates.
fn format_unix_timestamp(ts: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let secs_in_day = ts % 86_400;
    let hours = secs_in_day / 3_600;
    let minutes = (secs_in_day % 3_600) / 60;

    #[allow(clippy::cast_possible_wrap)]
    let days = (ts / 86_400) as i64;
    // Howard Hinnant's civil-from-days algorithm (Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097).unsigned_abs();
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    #[allow(clippy::cast_possible_wrap)]
    let mut year = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    #[allow(clippy::cast_possible_truncation)]
    let month_idx = (month.saturating_sub(1)) as usize;
    let month_name = MONTHS.get(month_idx).copied().unwrap_or("Jan");

    format!("{month_name} {day:02}, {year} • {hours:02}:{minutes:02} UTC")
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
