//! Elm-architecture (`State`, `Message`, `update`, `view`, `subscription`)
//! implementation for the `MyPass` desktop application.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use arboard::Clipboard;
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, mouse_area, pick_list, progress_bar, row,
    scrollable, slider, text, text_editor, text_input, vertical_rule, Space,
};
use iced::{window, Alignment, Element, Length, Subscription, Task, Theme};
use mypass_core::{
    audit_vault, current_totp, estimate_strength, export_google_csv, generate_password,
    AtomicFileStorage, Category, EntryId, EntryUpdate, KdfParams, PasswordGeneratorConfig,
    SecretString, VaultEntry, VaultSession, VaultStorage, TRASH_RETENTION_DAYS,
};
use rfd::FileDialog;
use zeroize::Zeroize;

use crate::brands;
use crate::browser_bridge::{self, BridgeStatus};
use crate::config::{AccentColor, AppConfig};
use crate::icons::{self, Icon};
use crate::logo;
use crate::passkey;
use crate::theme;

const AUTO_LOCK_SECONDS: u64 = 300;
const CLIPBOARD_CLEAR_SECONDS: u64 = 20;
const INFO_TOAST_SECONDS: u64 = 4;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_DEVELOPER: &str = env!("CARGO_PKG_AUTHORS");
const APP_WEBSITE_URL: &str = "https://mypass.konx.cc/";
const APP_PORTFOLIO_URL: &str = env!("CARGO_PKG_HOMEPAGE");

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
    copied_feedback: Option<(&'static str, u64)>,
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

/// Left icon-rail filter selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarFilter {
    /// Show every entry in the vault (`Dashboard`).
    All,
    /// Show only entries marked as favorites.
    Favorites,
    /// Show only entries belonging to a specific [`Category`].
    Category(Category),
    /// Show soft-deleted entries in the 30-day Recycle Bin.
    Trash,
}

impl SidebarFilter {
    const fn heading(self) -> &'static str {
        match self {
            Self::All => "All Items",
            Self::Favorites => "Favorites",
            Self::Category(Category::Login) => "Passwords",
            Self::Category(Category::Finance) => "Finance",
            Self::Category(Category::Work) => "Work",
            Self::Category(Category::Personal) => "Personal",
            Self::Category(Category::Notes) => "Notes",
            Self::Trash => "Recycle Bin",
        }
    }
}

/// Sort order for the dashboard card grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Alphabetical,
    RecentlyUpdated,
    RecentlyUsed,
}

impl SortOrder {
    const fn toggle(self) -> Self {
        match self {
            Self::Alphabetical => Self::RecentlyUpdated,
            Self::RecentlyUpdated => Self::RecentlyUsed,
            Self::RecentlyUsed => Self::Alphabetical,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Alphabetical => "Sort By: Name (A to Z)",
            Self::RecentlyUpdated => "Sort By: Recently Updated",
            Self::RecentlyUsed => "Sort By: Recently Used",
        }
    }
}

/// Active destructive-action confirmation prompt in the unlocked UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PendingConfirm {
    #[default]
    None,
    DeleteEntry,
    EmptyTrash,
}

struct UnlockedState {
    session: VaultSession<AtomicFileStorage>,
    vault_path: PathBuf,
    search_query: String,
    filter: SidebarFilter,
    sort_order: SortOrder,
    selected_entry: Option<EntryId>,
    show_detail_password: bool,
    panel: MainPanel,
    pending_confirm: PendingConfirm,
    bridge_configured: bool,
    extension_guide_open: bool,
    guide_extension_id: String,
}

enum MainPanel {
    VaultGrid,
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
    note_editor: text_editor::Content,
    totp_secret: String,
    category: Category,
    show_password: bool,
}

impl EntryForm {
    fn for_filter(filter: SidebarFilter) -> Self {
        let category = match filter {
            SidebarFilter::Category(cat) => cat,
            SidebarFilter::All | SidebarFilter::Favorites | SidebarFilter::Trash => Category::Login,
        };
        Self {
            category,
            ..Self::default()
        }
    }
}

struct GeneratorState {
    config: PasswordGeneratorConfig,
    generated: Option<SecretString>,
}

struct ChangePasswordForm {
    current: String,
    new_password: String,
    confirm: String,
    show_passwords: bool,
    extension_id: String,
    bridge_status: BridgeStatus,
    passkey_password: String,
    passkey_enrolled: bool,
}

impl ChangePasswordForm {
    fn open(vault_path: &std::path::Path) -> Self {
        let bridge_status = browser_bridge::check_status();
        let extension_id = bridge_status.extension_id.clone().unwrap_or_default();
        Self {
            current: String::new(),
            new_password: String::new(),
            confirm: String::new(),
            show_passwords: false,
            extension_id,
            bridge_status,
            passkey_password: String::new(),
            passkey_enrolled: passkey::is_enrolled(vault_path),
        }
    }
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
    /// Dismiss active dialog/drawer/form or clear search (`Escape`).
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
    UnlockWithPasskey,
    BrowseOpenVault,
    BrowseNewVault,
    SwitchRecentVault(PathBuf),

    // Workspace navigation & filtering
    SearchChanged(String),
    ClearSearch,
    ToggleSortOrder,
    FilterSelected(SidebarFilter),
    SelectEntry(EntryId),
    CloseDetail,
    DismissWelcomeBanner,
    LockVault,
    RefreshVault,
    ToggleTheme,
    SelectAccent(AccentColor),
    DismissStatus,
    ClearClipboardNow,
    Shortcut(ShortcutAction),

    // Entry CRUD, Detail UX & Clipboard
    ToggleDetailPassword,
    ToggleFavorite(EntryId),
    OpenUrl(String),
    StartNewEntry,
    StartNewNote,
    StartEditEntry(EntryId),
    FormTitleChanged(String),
    FormUsernameChanged(String),
    FormPasswordChanged(String),
    FormUrlChanged(String),
    FormNotesChanged(String),
    FormNoteEditorAction(text_editor::Action),
    FormTotpChanged(String),
    FormCategoryChanged(Category),
    FormToggleShowPassword(bool),
    FormGeneratePassword,
    SaveEntryForm,
    CancelForm,
    RequestDeleteEntry,
    ConfirmDeleteEntry,
    CancelDeleteEntry,
    RestoreEntry(EntryId),
    PermanentDeleteEntry(EntryId),
    RequestEmptyTrash,
    CancelEmptyTrash,
    ConfirmEmptyTrash,
    CopyText {
        label: &'static str,
        value: String,
        is_secret: bool,
        entry_id: Option<EntryId>,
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
    BrowserExtensionIdChanged(String),
    ConnectBrowserBridge,
    OpenExtensionFolder,

    // Windows Hello / Passkey quick unlock
    PasskeyPasswordChanged(String),
    EnablePasskey,
    DisablePasskey,

    // Interactive Browser Extension Setup Guide popup
    OpenExtensionGuide,
    CloseExtensionGuide,
    DismissExtensionGuideForever,
    GuideExtensionIdChanged(String),
    ConnectFromExtensionGuide,

    // Google Chrome CSV Import & Export
    ImportChromeCsv,
    ExportChromeCsv,

    // Window chrome controls (frameless titlebar)
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,

    // Background 1-second tick for auto-lock, toast fade & clipboard auto-clear
    Tick,
}

impl MyPassApp {
    /// Initializes the application from persisted non-secret config.
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load();
        theme::set_accent(config.accent);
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
            copied_feedback: None,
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

    /// Active theme (Light or Dark).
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
            || self.copied_feedback.is_some()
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
            Message::SelectAccent(accent) => {
                self.config.accent = accent;
                theme::set_accent(accent);
                self.config.save();
                if let Some(icon) = logo::window_icon(accent) {
                    return window::get_latest()
                        .and_then(move |id| window::change_icon(id, icon.clone()));
                }
            }
            Message::DismissWelcomeBanner => {
                self.config.show_welcome_banner = false;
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
                entry_id,
            } => self.handle_copy(label, value, is_secret, entry_id),
            Message::OpenUrl(url) => self.handle_open_url(&url),
            Message::DragWindow => return window::get_latest().and_then(window::drag),
            Message::MinimizeWindow => {
                return window::get_latest().and_then(|id| window::minimize(id, true));
            }
            Message::ToggleMaximizeWindow => {
                return window::get_latest().and_then(window::toggle_maximize);
            }
            Message::CloseWindow => return window::get_latest().and_then(window::close),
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
            ShortcutAction::FocusSearch => {
                unlocked.panel = MainPanel::VaultGrid;
                text_input::focus(search_input_id())
            }
            ShortcutAction::NewEntry => {
                unlocked.panel = MainPanel::EditForm(EntryForm::for_filter(unlocked.filter));
                unlocked.pending_confirm = PendingConfirm::None;
                Task::none()
            }
            ShortcutAction::LockVault => {
                self.lock_now();
                text_input::focus(master_input_id())
            }
            ShortcutAction::Escape => {
                if unlocked.pending_confirm != PendingConfirm::None {
                    unlocked.pending_confirm = PendingConfirm::None;
                } else if !matches!(unlocked.panel, MainPanel::VaultGrid) {
                    unlocked.panel = MainPanel::VaultGrid;
                } else if unlocked.selected_entry.is_some() {
                    unlocked.selected_entry = None;
                    unlocked.show_detail_password = false;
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
                        let bridge_configured = browser_bridge::check_status().configured;
                        let extension_guide_open =
                            !bridge_configured && !self.config.dismiss_extension_guide;
                        self.config.record_vault(&path);
                        self.screen = Screen::Unlocked(Box::new(UnlockedState {
                            session,
                            vault_path: path,
                            search_query: String::new(),
                            filter: SidebarFilter::All,
                            sort_order: SortOrder::Alphabetical,
                            selected_entry: None,
                            show_detail_password: false,
                            panel: MainPanel::VaultGrid,
                            pending_confirm: PendingConfirm::None,
                            bridge_configured,
                            extension_guide_open,
                            guide_extension_id: String::new(),
                        }));
                        self.status_message = None;
                    }
                    Err(err) => self.set_error(err.to_string()),
                }
            }
            Message::UnlockWithPasskey => {
                let path = locked.vault_path.clone();
                match passkey::unlock(&path) {
                    Ok(secret) => {
                        let storage = AtomicFileStorage::new(&path);
                        match VaultSession::unlock(storage, &secret) {
                            Ok(session) => {
                                let bridge_configured = browser_bridge::check_status().configured;
                                let extension_guide_open =
                                    !bridge_configured && !self.config.dismiss_extension_guide;
                                self.config.record_vault(&path);
                                self.screen = Screen::Unlocked(Box::new(UnlockedState {
                                    session,
                                    vault_path: path,
                                    search_query: String::new(),
                                    filter: SidebarFilter::All,
                                    sort_order: SortOrder::Alphabetical,
                                    selected_entry: None,
                                    show_detail_password: false,
                                    panel: MainPanel::VaultGrid,
                                    pending_confirm: PendingConfirm::None,
                                    bridge_configured,
                                    extension_guide_open,
                                    guide_extension_id: String::new(),
                                }));
                                self.status_message = None;
                            }
                            Err(err) => self.set_error(format!(
                                "Passkey verified, but vault unlock failed ({err}). Use Master Password and re-enable Windows Hello."
                            )),
                        }
                    }
                    Err(err) => self.set_error(err),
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
                unlocked.panel = MainPanel::VaultGrid;
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::ClearSearch => {
                unlocked.search_query.clear();
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::ToggleSortOrder => {
                unlocked.sort_order = unlocked.sort_order.toggle();
            }
            Message::RefreshVault => match unlocked.session.reload() {
                Ok(()) => {
                    if let Some(sel) = unlocked.selected_entry {
                        if unlocked.session.vault().get_entry(sel).is_none() {
                            unlocked.selected_entry = None;
                            unlocked.show_detail_password = false;
                        }
                    }
                    unlocked.pending_confirm = PendingConfirm::None;
                    self.set_info("Vault refreshed from disk.");
                }
                Err(mypass_core::VaultError::AuthenticationFailed) => {
                    self.set_error(
                        "Master password changed externally — please lock and unlock again.",
                    );
                }
                Err(err) => self.set_error(format!("Refresh failed: {err}")),
            },
            Message::FilterSelected(filter) => {
                unlocked.filter = filter;
                unlocked.panel = MainPanel::VaultGrid;
                unlocked.pending_confirm = PendingConfirm::None;
                if filter == SidebarFilter::Trash {
                    unlocked.selected_entry = None;
                    unlocked.show_detail_password = false;
                }
            }
            Message::SelectEntry(id) => {
                unlocked.selected_entry = Some(id);
                unlocked.show_detail_password = false;
                unlocked.panel = MainPanel::VaultGrid;
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::CloseDetail => {
                unlocked.selected_entry = None;
                unlocked.show_detail_password = false;
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::ToggleDetailPassword => {
                unlocked.show_detail_password = !unlocked.show_detail_password;
                if unlocked.show_detail_password {
                    if let Some(id) = unlocked.selected_entry {
                        let _ = unlocked.session.mark_entry_used(id);
                    }
                }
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
                unlocked.panel = MainPanel::EditForm(EntryForm::for_filter(unlocked.filter));
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::StartNewNote => {
                unlocked.panel = MainPanel::EditForm(EntryForm::for_filter(
                    SidebarFilter::Category(Category::Notes),
                ));
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::StartEditEntry(id) => {
                if let Some(entry) = unlocked.session.vault().get_entry(id) {
                    let notes_text = entry.notes().map_or_default(|n| n.expose().to_owned());
                    let note_editor = text_editor::Content::with_text(&notes_text);
                    unlocked.panel = MainPanel::EditForm(EntryForm {
                        editing_id: Some(id),
                        title: entry.title().to_owned(),
                        username: entry.username().to_owned(),
                        password: entry.password().expose().to_owned(),
                        url: entry.url().unwrap_or_default().to_owned(),
                        notes: notes_text,
                        note_editor,
                        totp_secret: entry
                            .totp_secret()
                            .map_or_default(|t| t.expose().to_owned()),
                        category: entry.category(),
                        show_password: false,
                    });
                    unlocked.pending_confirm = PendingConfirm::None;
                }
            }
            Message::FormTitleChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.title = v;
                }
            }
            Message::FormUsernameChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.username = v;
                }
            }
            Message::FormPasswordChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.password = v;
                }
            }
            Message::FormUrlChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.url = v;
                }
            }
            Message::FormNotesChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.notes = v;
                }
            }
            Message::FormNoteEditorAction(action) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.note_editor.perform(action);
                }
            }
            Message::FormTotpChanged(v) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.totp_secret = v;
                }
            }
            Message::FormCategoryChanged(cat) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    if form.category == Category::Notes && cat != Category::Notes {
                        form.notes = form.note_editor.text();
                    } else if form.category != Category::Notes && cat == Category::Notes {
                        form.note_editor = text_editor::Content::with_text(&form.notes);
                    }
                    form.category = cat;
                }
            }
            Message::FormToggleShowPassword(show) => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    form.show_password = show;
                }
            }
            Message::FormGeneratePassword => {
                if let MainPanel::EditForm(form) = &mut unlocked.panel {
                    match generate_password(&PasswordGeneratorConfig::default()) {
                        Ok(pw) => pw.expose().clone_into(&mut form.password),
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::SaveEntryForm => self.save_entry_form(),
            Message::CancelForm => unlocked.panel = MainPanel::VaultGrid,
            Message::RequestDeleteEntry => unlocked.pending_confirm = PendingConfirm::DeleteEntry,
            Message::CancelDeleteEntry | Message::CancelEmptyTrash => {
                unlocked.pending_confirm = PendingConfirm::None;
            }
            Message::ConfirmDeleteEntry => {
                if let Some(id) = unlocked.selected_entry {
                    match unlocked.session.move_to_trash(id) {
                        Ok(()) => {
                            unlocked.selected_entry = None;
                            unlocked.show_detail_password = false;
                            unlocked.pending_confirm = PendingConfirm::None;
                            unlocked.panel = MainPanel::VaultGrid;
                            self.set_info(format!(
                                "Moved to Recycle Bin (auto-deletes in {TRASH_RETENTION_DAYS} days)."
                            ));
                        }
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::RestoreEntry(id) => match unlocked.session.restore_from_trash(id) {
                Ok(()) => {
                    unlocked.pending_confirm = PendingConfirm::None;
                    self.set_info("Entry restored to vault.");
                }
                Err(err) => self.set_error(err.to_string()),
            },
            Message::PermanentDeleteEntry(id) => match unlocked.session.remove_entry(id) {
                Ok(_) => {
                    unlocked.pending_confirm = PendingConfirm::None;
                    self.set_info("Entry permanently deleted.");
                }
                Err(err) => self.set_error(err.to_string()),
            },
            Message::RequestEmptyTrash => unlocked.pending_confirm = PendingConfirm::EmptyTrash,
            Message::ConfirmEmptyTrash => match unlocked.session.empty_trash() {
                Ok(count) => {
                    unlocked.pending_confirm = PendingConfirm::None;
                    self.set_info(format!(
                        "Permanently erased {count} item(s) from Recycle Bin."
                    ));
                }
                Err(err) => self.set_error(err.to_string()),
            },
            Message::OpenGenerator => {
                let cfg = PasswordGeneratorConfig::default();
                let generated = generate_password(&cfg).ok();
                unlocked.panel = MainPanel::Generator(GeneratorState {
                    config: cfg,
                    generated,
                });
            }
            Message::GenLengthChanged(len) => {
                if let MainPanel::Generator(gen_state) = &mut unlocked.panel {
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
                if let MainPanel::Generator(gen_state) = &mut unlocked.panel {
                    match generate_password(&gen_state.config) {
                        Ok(pw) => gen_state.generated = Some(pw),
                        Err(err) => self.set_error(err.to_string()),
                    }
                }
            }
            Message::OpenHealthAudit => {
                unlocked.panel = MainPanel::HealthAudit;
            }
            Message::OpenChangePassword => {
                unlocked.panel =
                    MainPanel::ChangeMasterPassword(ChangePasswordForm::open(&unlocked.vault_path));
            }
            Message::BrowserExtensionIdChanged(v) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.extension_id = v;
                }
            }
            Message::ConnectBrowserBridge => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    match browser_bridge::register_native_host(&form.extension_id) {
                        Ok(ext_id) => {
                            form.extension_id = ext_id;
                            form.bridge_status = browser_bridge::check_status();
                            unlocked.bridge_configured = form.bridge_status.configured;
                            self.set_info(
                                "Chrome / Edge bridge connected! Reload the MyPass extension in your browser.",
                            );
                        }
                        Err(err) => self.set_error(err),
                    }
                }
            }
            Message::OpenExtensionFolder => {
                let dir = browser_bridge::check_status().extension_dir;
                if let Some(dir) = dir {
                    if browser_bridge::open_folder(&dir) {
                        self.set_info("Opened extensions/mypass-browser folder.");
                    } else {
                        self.set_error("Could not open extension folder.");
                    }
                } else {
                    self.set_error("Could not locate extensions/mypass-browser folder.");
                }
            }
            Message::PasskeyPasswordChanged(v) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.passkey_password = v;
                }
            }
            Message::EnablePasskey => {
                let vault_path = unlocked.vault_path.clone();
                let raw_pw = if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    std::mem::take(&mut form.passkey_password)
                } else {
                    String::new()
                };
                if raw_pw.is_empty() {
                    self.set_error("Enter your current master password to enable Windows Hello.");
                } else {
                    let secret = SecretString::new(raw_pw);
                    // Verify password against the actual vault before enrolling Windows Hello
                    match VaultSession::unlock(AtomicFileStorage::new(&vault_path), &secret) {
                        Ok(verified_session) => {
                            let _ = verified_session.lock();
                            match passkey::enroll(&vault_path, &secret) {
                                Ok(()) => {
                                    if let MainPanel::ChangeMasterPassword(form) =
                                        &mut unlocked.panel
                                    {
                                        form.passkey_enrolled = true;
                                    }
                                    self.set_info(
                                        "Windows Hello / Passkey unlock enabled for this vault.",
                                    );
                                }
                                Err(err) => self.set_error(err),
                            }
                        }
                        Err(_) => {
                            self.set_error(
                                "Incorrect master password — Windows Hello not enabled.",
                            );
                        }
                    }
                }
            }
            Message::DisablePasskey => {
                passkey::disable(&unlocked.vault_path);
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.passkey_enrolled = false;
                    form.passkey_password.zeroize();
                }
                self.set_info("Windows Hello / Passkey unlock disabled.");
            }
            Message::OpenExtensionGuide => {
                unlocked.extension_guide_open = true;
                unlocked.panel = MainPanel::VaultGrid;
            }
            Message::CloseExtensionGuide => {
                unlocked.extension_guide_open = false;
            }
            Message::DismissExtensionGuideForever => {
                unlocked.extension_guide_open = false;
                self.config.dismiss_extension_guide = true;
                self.config.save();
            }
            Message::GuideExtensionIdChanged(v) => {
                unlocked.guide_extension_id = v;
            }
            Message::ConnectFromExtensionGuide => {
                let ext_id = unlocked.guide_extension_id.clone();
                match browser_bridge::register_native_host(&ext_id) {
                    Ok(normalized_id) => {
                        unlocked.guide_extension_id = normalized_id;
                        unlocked.bridge_configured = browser_bridge::check_status().configured;
                        unlocked.extension_guide_open = false;
                        self.set_info(
                            "Browser autofill connected! Reload MyPass in chrome://extensions.",
                        );
                    }
                    Err(err) => self.set_error(err),
                }
            }
            Message::ImportChromeCsv => {
                let picked = FileDialog::new()
                    .set_title("Import Passwords from Google Chrome CSV")
                    .add_filter("CSV Files", &["csv"])
                    .pick_file();
                if let Some(path) = picked {
                    match std::fs::read_to_string(&path) {
                        Ok(mut raw) => {
                            let res = unlocked.session.import_google_csv(&raw);
                            raw.zeroize();
                            match res {
                                Ok(summary) => {
                                    let msg = if summary.skipped_duplicates > 0 {
                                        format!(
                                            "Imported {} password(s) from CSV ({} duplicate(s) skipped).",
                                            summary.imported, summary.skipped_duplicates
                                        )
                                    } else {
                                        format!(
                                            "Imported {} password(s) from CSV.",
                                            summary.imported
                                        )
                                    };
                                    self.set_info(msg);
                                }
                                Err(err) => self.set_error(format!("Import failed: {err}")),
                            }
                        }
                        Err(err) => self.set_error(format!("Could not read CSV file: {err}")),
                    }
                }
            }
            Message::ExportChromeCsv => {
                let picked = FileDialog::new()
                    .set_title("Export Passwords to Google Chrome CSV")
                    .set_file_name("mypass-passwords.csv")
                    .add_filter("CSV Files", &["csv"])
                    .save_file();
                if let Some(path) = picked {
                    let (csv_buf, count) = export_google_csv(unlocked.session.vault());
                    match std::fs::write(&path, csv_buf.as_bytes()) {
                        Ok(()) => {
                            let filename = file_label(&path);
                            self.set_info(format!(
                                "Exported {count} password(s) to {filename} (Google Chrome CSV)."
                            ));
                        }
                        Err(err) => self.set_error(format!("Export failed: {err}")),
                    }
                }
            }
            Message::CurrentMasterChanged(v) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.current = v;
                }
            }
            Message::NewMasterChanged(v) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.new_password = v;
                }
            }
            Message::ConfirmNewMasterChanged(v) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
                    form.confirm = v;
                }
            }
            Message::ToggleShowMasterFormPasswords(show) => {
                if let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel {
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
        let MainPanel::EditForm(form) = &mut unlocked.panel else {
            return;
        };

        let is_note = form.category == Category::Notes;
        let raw_notes = if is_note {
            form.note_editor.text()
        } else {
            form.notes.clone()
        };
        let url = (!is_note && !form.url.trim().is_empty()).then(|| form.url.trim().to_owned());
        let notes = (!raw_notes.trim().is_empty()).then(|| SecretString::new(raw_notes));
        let totp_secret = (!is_note && !form.totp_secret.trim().is_empty())
            .then(|| SecretString::new(form.totp_secret.trim().to_owned()));
        let username = if is_note {
            String::new()
        } else {
            form.username.clone()
        };
        let password = if is_note {
            SecretString::new(String::new())
        } else {
            SecretString::new(form.password.clone())
        };

        let res = match form.editing_id {
            Some(id) => unlocked
                .session
                .update_entry(
                    id,
                    EntryUpdate {
                        title: form.title.clone(),
                        username,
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
                username,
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
                unlocked.panel = MainPanel::VaultGrid;
                self.set_info("Vault encrypted and saved.");
            }
            Err(err) => self.set_error(err.to_string()),
        }
    }

    fn submit_change_master_password(&mut self) {
        let Screen::Unlocked(unlocked) = &mut self.screen else {
            return;
        };
        let MainPanel::ChangeMasterPassword(form) = &mut unlocked.panel else {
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
                let had_passkey = passkey::is_enrolled(&unlocked.vault_path);
                if had_passkey {
                    passkey::disable(&unlocked.vault_path);
                }
                unlocked.panel = MainPanel::VaultGrid;
                if had_passkey {
                    self.set_info(
                        "Master password rotated. Re-enable Windows Hello / Passkey in Settings.",
                    );
                } else {
                    self.set_info("Master password rotated and vault re-encrypted.");
                }
            }
            Err(err) => self.set_error(err.to_string()),
        }
    }

    fn update_gen_flag(&mut self, mutate: impl FnOnce(&mut PasswordGeneratorConfig)) {
        if let Screen::Unlocked(unlocked) = &mut self.screen {
            if let MainPanel::Generator(gen_state) = &mut unlocked.panel {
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

        if let Some((label, rem)) = self.copied_feedback.take() {
            if rem > 1 {
                self.copied_feedback = Some((label, rem - 1));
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

    fn handle_copy(
        &mut self,
        label: &'static str,
        value: String,
        is_secret: bool,
        entry_id: Option<EntryId>,
    ) {
        match Clipboard::new().and_then(|mut cb| cb.set_text(value.clone())) {
            Ok(()) => {
                if let (Some(id), Screen::Unlocked(unlocked)) = (entry_id, &mut self.screen) {
                    let _ = unlocked.session.mark_entry_used(id);
                }
                self.copied_feedback = Some((label, 2));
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

        let titlebar = self.view_window_titlebar();

        container(
            column![
                titlebar,
                horizontal_rule(1).style(theme::subtle_rule),
                body,
                status_bar,
            ]
            .height(Length::Fill),
        )
        .style(theme::app_bg_style)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_window_titlebar(&self) -> Element<'_, Message> {
        let palette = theme::Palette::from_theme(&self.theme());
        let title_str = self.title();

        let drag_region = mouse_area(
            container(
                row![
                    brand_logo(18),
                    text(title_str).size(12).font(theme::FONT_SEMIBOLD),
                    Space::with_width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(34)
            .padding([0, 12])
            .align_y(Alignment::Center),
        )
        .on_press(Message::DragWindow);

        let controls = row![
            button(icons::view(Icon::WinMinimize, 13, palette.muted_text))
                .style(theme::window_ctrl_button)
                .on_press(Message::MinimizeWindow)
                .padding([6, 10]),
            button(icons::view(Icon::WinMaximize, 12, palette.muted_text))
                .style(theme::window_ctrl_button)
                .on_press(Message::ToggleMaximizeWindow)
                .padding([6, 10]),
            button(icons::view(Icon::WinClose, 13, palette.muted_text))
                .style(theme::window_close_button)
                .on_press(Message::CloseWindow)
                .padding([6, 11]),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        container(
            row![drag_region, controls]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .style(theme::titlebar_style)
        .width(Length::Fill)
        .height(36)
        .padding([0, 6])
        .into()
    }

    fn view_locked<'a>(&'a self, locked: &'a LockedState) -> Element<'a, Message> {
        let left_hero = view_auth_brand_hero();
        let right_form = self.view_auth_form_canvas(locked);

        row![
            left_hero,
            vertical_rule(1).style(theme::subtle_rule),
            right_form,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_auth_top_controls<'a>(
        &'a self,
        vault_path: &'a std::path::Path,
    ) -> Element<'a, Message> {
        let vault_name = file_label(vault_path);
        row![
            container(text(vault_name).size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::pill_badge_style)
                .padding([5, 11]),
            button(text("Open").size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::BrowseOpenVault)
                .padding([5, 10]),
            button(text("New").size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::BrowseNewVault)
                .padding([5, 10]),
            Space::with_width(Length::Fill),
            button(
                text(if self.config.dark_mode {
                    "Light"
                } else {
                    "Dark"
                })
                .size(11)
                .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::secondary_button)
            .on_press(Message::ToggleTheme)
            .padding([6, 12]),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_auth_form_canvas<'a>(&'a self, locked: &'a LockedState) -> Element<'a, Message> {
        let top_controls = self.view_auth_top_controls(&locked.vault_path);

        let heading = if locked.vault_exists {
            "Unlock Vault"
        } else {
            "Create Your Vault"
        };
        let subtitle = if locked.vault_exists {
            "Enter your master password to continue."
        } else {
            "Choose a strong master password to encrypt your new vault."
        };
        let action_label = if locked.vault_exists {
            "Unlock Vault"
        } else {
            "Create & Encrypt Vault"
        };

        let mut form_col = column![
            column![
                text(heading).size(28).font(theme::FONT_BOLD),
                text(subtitle).size(13).style(theme::muted_text_style),
            ]
            .spacing(6),
            Space::with_height(8),
            column![
                field_label("MASTER PASSWORD"),
                row![
                    text_input("Enter master password...", &locked.master_password)
                        .id(master_input_id())
                        .style(theme::styled_input)
                        .secure(!locked.show_password)
                        .on_input(Message::MasterPasswordChanged)
                        .on_submit(Message::SubmitAuth)
                        .padding(12),
                    button(
                        text(if locked.show_password { "Hide" } else { "Show" })
                            .size(12)
                            .font(theme::FONT_SEMIBOLD),
                    )
                    .style(theme::secondary_button)
                    .on_press(Message::ToggleShowAuthPassword(!locked.show_password))
                    .padding([12, 14]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(6),
        ]
        .spacing(14)
        .max_width(390)
        .width(Length::Fill);

        if !locked.vault_exists {
            form_col = form_col.push(view_confirm_master_section(locked));
        }

        form_col = form_col.push(
            button(
                container(text(action_label).size(14).font(theme::FONT_SEMIBOLD))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .style(theme::primary_button)
            .on_press(Message::SubmitAuth)
            .width(Length::Fill)
            .padding([13, 20]),
        );

        if locked.vault_exists && passkey::is_enrolled(&locked.vault_path) {
            form_col = form_col.push(view_passkey_unlock_button());
        }

        if let Some(recent) = self.view_recent_vaults(&locked.vault_path) {
            form_col = form_col.push(Space::with_height(8)).push(recent);
        }

        let centered_form = container(form_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill);

        let footer_caption = container(
            text("Argon2id  •  XChaCha20-Poly1305  •  100% Offline Local Storage")
                .size(11)
                .style(theme::muted_text_style),
        )
        .width(Length::Fill)
        .center_x(Length::Fill);

        container(column![top_controls, centered_form, footer_caption].height(Length::Fill))
            .style(theme::auth_hero_right_style)
            .width(Length::FillPortion(58))
            .height(Length::Fill)
            .padding([22, 32])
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
        let palette = theme::Palette::from_theme(&self.theme());
        let rail = view_icon_rail(unlocked, &palette);
        let top_bar = self.view_top_bar(unlocked, &palette);
        let main_area = self.view_main_area(unlocked);

        let right_column = column![top_bar, main_area]
            .width(Length::Fill)
            .height(Length::Fill);

        row![
            rail,
            vertical_rule(1).style(theme::subtle_rule),
            right_column
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_top_bar<'a>(
        &'a self,
        unlocked: &'a UnlockedState,
        palette: &theme::Palette,
    ) -> Element<'a, Message> {
        let remaining_lock = AUTO_LOCK_SECONDS.saturating_sub(self.idle_seconds);
        let mins = remaining_lock / 60;
        let secs = remaining_lock % 60;
        let vault_name = file_label(&unlocked.vault_path);

        let search_box = view_search_box(&unlocked.search_query, palette);

        let mut bar = row![search_box, Space::with_width(Length::Fill)]
            .spacing(10)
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
                .padding([4, 10]),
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
                button(
                    text(
                        if unlocked.filter == SidebarFilter::Category(Category::Notes) {
                            "+ Add Note"
                        } else {
                            "+ Add Item"
                        },
                    )
                    .size(12)
                    .font(theme::FONT_SEMIBOLD),
                )
                .style(theme::primary_button)
                .on_press(Message::StartNewEntry)
                .padding([8, 14]),
            )
            .push(
                button(text("Refresh").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::RefreshVault)
                    .padding([8, 12]),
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
                .padding([8, 12]),
            )
            .push(
                row![
                    column![
                        text(vault_name).size(12).font(theme::FONT_BOLD),
                        text("Local Encrypted Vault")
                            .size(10)
                            .style(theme::muted_text_style),
                    ]
                    .spacing(1)
                    .align_x(Alignment::End),
                    button(text("Lock").size(12).font(theme::FONT_SEMIBOLD))
                        .style(theme::accent_subtle_button)
                        .on_press(Message::LockVault)
                        .padding([8, 12]),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );

        container(bar).width(Length::Fill).padding([16, 24]).into()
    }

    fn view_main_area<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let copied_label = self.copied_feedback.map(|(lbl, _)| lbl);
        let content: Element<'a, Message> = match &unlocked.panel {
            MainPanel::VaultGrid => self.view_dashboard(unlocked),
            MainPanel::EditForm(form) => view_entry_form(form),
            MainPanel::Generator(gen_state) => view_generator(gen_state, copied_label),
            MainPanel::HealthAudit => view_health_audit(unlocked),
            MainPanel::ChangeMasterPassword(form) => {
                view_settings(form, self.config.dark_mode, self.config.accent)
            }
        };

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0, 24])
            .into()
    }

    fn view_dashboard<'a>(&'a self, unlocked: &'a UnlockedState) -> Element<'a, Message> {
        let has_drawer = unlocked.selected_entry.is_some();
        let columns_count = if has_drawer { 2 } else { 3 };
        let show_home_overview =
            unlocked.filter == SidebarFilter::All && unlocked.search_query.trim().is_empty();

        let mut left_col = column![].spacing(18).width(Length::Fill);

        if unlocked.extension_guide_open && !unlocked.bridge_configured {
            left_col = left_col.push(view_extension_guide_popup(unlocked));
        }

        if unlocked.filter == SidebarFilter::Trash {
            left_col = left_col.push(view_trash_panel(unlocked));
        } else if show_home_overview {
            if self.config.show_welcome_banner {
                left_col = left_col.push(view_welcome_banner(unlocked));
            }
            left_col = left_col.push(view_dashboard_home(
                unlocked,
                columns_count,
                self.config.dark_mode,
            ));
        } else {
            left_col = left_col.push(view_card_grid_panel(unlocked, columns_count));
        }

        let main_scroll = scrollable(container(left_col).width(Length::Fill).padding([0, 0]))
            .style(theme::thin_scrollable)
            .height(Length::Fill)
            .width(Length::Fill);

        let copied_label = self.copied_feedback.map(|(lbl, _)| lbl);
        if let Some(entry) = unlocked
            .selected_entry
            .and_then(|id| unlocked.session.vault().get_entry(id))
        {
            row![
                main_scroll,
                view_detail_drawer(
                    entry,
                    unlocked.show_detail_password,
                    unlocked.pending_confirm == PendingConfirm::DeleteEntry,
                    copied_label,
                ),
            ]
            .spacing(18)
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
        } else {
            main_scroll.into()
        }
    }
}

fn view_search_box<'a>(query: &'a str, palette: &theme::Palette) -> Element<'a, Message> {
    let mut inner = row![
        icons::view(Icon::Search, 15, palette.muted_text),
        text_input("Search my vault", query)
            .id(search_input_id())
            .style(theme::borderless_input)
            .on_input(Message::SearchChanged)
            .padding([6, 4])
            .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if !query.is_empty() {
        inner = inner.push(
            button(text("×").size(14))
                .style(theme::ghost_button)
                .on_press(Message::ClearSearch)
                .padding([2, 6]),
        );
    }

    container(inner)
        .style(theme::search_box_style)
        .padding([3, 12])
        .width(300)
        .into()
}

fn view_auth_brand_hero() -> Element<'static, Message> {
    let top_brand = row![
        text("MyPass").size(20).font(theme::FONT_BOLD),
        container(
            text(format!("v{APP_VERSION}"))
                .size(10)
                .font(theme::FONT_BOLD)
        )
        .style(theme::auth_hero_pill_style)
        .padding([3, 9]),
        Space::with_width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let logo_halo = container(brand_logo(76))
        .style(theme::auth_hero_halo_style)
        .width(126)
        .height(126)
        .center_x(126)
        .center_y(126);

    let hero_center = container(
        column![
            logo_halo,
            Space::with_height(10),
            text("Your passwords, safely yours.")
                .size(24)
                .font(theme::FONT_BOLD),
            text("Zero-knowledge local encryption that stays 100% offline on your device.")
                .size(13)
                .style(theme::auth_hero_subtext_style),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .max_width(300),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill);

    let bottom_credit = row![
        text(format!("Built by {APP_DEVELOPER}"))
            .size(11)
            .style(theme::auth_hero_subtext_style),
        Space::with_width(Length::Fill),
        button(text("Portfolio >").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::auth_hero_link_button)
            .on_press(Message::OpenUrl(APP_PORTFOLIO_URL.to_owned()))
            .padding([4, 8]),
    ]
    .align_y(Alignment::Center);

    container(column![top_brand, hero_center, bottom_credit].height(Length::Fill))
        .style(theme::auth_hero_left_style)
        .width(Length::FillPortion(42))
        .height(Length::Fill)
        .padding([24, 30])
        .into()
}

fn view_confirm_master_section(locked: &LockedState) -> Element<'_, Message> {
    let mismatch =
        !locked.confirm_password.is_empty() && locked.master_password != locked.confirm_password;
    let matched =
        !locked.confirm_password.is_empty() && locked.master_password == locked.confirm_password;

    let mut col = column![
        column![
            field_label("CONFIRM MASTER PASSWORD"),
            text_input("Re-enter master password...", &locked.confirm_password)
                .style(theme::styled_input)
                .secure(!locked.show_password)
                .on_input(Message::ConfirmPasswordChanged)
                .on_submit(Message::SubmitAuth)
                .padding(11),
        ]
        .spacing(6),
        view_strength_meter(&locked.master_password),
    ]
    .spacing(8);

    if mismatch {
        col = col.push(
            text("Master passwords do not match.")
                .size(11)
                .style(theme::danger_text_style),
        );
    } else if matched {
        col = col.push(
            text("Master passwords match.")
                .size(11)
                .style(theme::success_text_style),
        );
    }
    col.into()
}

fn view_icon_rail<'a>(
    unlocked: &'a UnlockedState,
    palette: &theme::Palette,
) -> Element<'a, Message> {
    let on_grid = matches!(unlocked.panel, MainPanel::VaultGrid);

    let nav = column![
        container(brand_logo(34))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding([8, 0]),
        Space::with_height(14),
        rail_item(
            Icon::Dashboard,
            "Dashboard",
            on_grid && unlocked.filter == SidebarFilter::All,
            palette,
            Message::FilterSelected(SidebarFilter::All),
        ),
        rail_item(
            Icon::Shield,
            "Passwords",
            on_grid && unlocked.filter == SidebarFilter::Category(Category::Login),
            palette,
            Message::FilterSelected(SidebarFilter::Category(Category::Login)),
        ),
        rail_item(
            Icon::Notes,
            "Notes",
            on_grid && unlocked.filter == SidebarFilter::Category(Category::Notes),
            palette,
            Message::FilterSelected(SidebarFilter::Category(Category::Notes)),
        ),
        rail_item(
            Icon::Star,
            "Favorites",
            on_grid && unlocked.filter == SidebarFilter::Favorites,
            palette,
            Message::FilterSelected(SidebarFilter::Favorites),
        ),
        rail_item(
            Icon::Finance,
            "Finance",
            on_grid && unlocked.filter == SidebarFilter::Category(Category::Finance),
            palette,
            Message::FilterSelected(SidebarFilter::Category(Category::Finance)),
        ),
        rail_item(
            Icon::Work,
            "Work",
            on_grid && unlocked.filter == SidebarFilter::Category(Category::Work),
            palette,
            Message::FilterSelected(SidebarFilter::Category(Category::Work)),
        ),
        rail_item(
            Icon::Personal,
            "Personal",
            on_grid && unlocked.filter == SidebarFilter::Category(Category::Personal),
            palette,
            Message::FilterSelected(SidebarFilter::Category(Category::Personal)),
        ),
        rail_item(
            Icon::Trash,
            "Trash",
            on_grid && unlocked.filter == SidebarFilter::Trash,
            palette,
            Message::FilterSelected(SidebarFilter::Trash),
        ),
        Space::with_height(Length::Fill),
        horizontal_rule(1).style(theme::subtle_rule),
        Space::with_height(6),
        rail_item(
            Icon::Key,
            "Generator",
            matches!(unlocked.panel, MainPanel::Generator(_)),
            palette,
            Message::OpenGenerator,
        ),
        rail_item(
            Icon::Audit,
            "Audit",
            matches!(unlocked.panel, MainPanel::HealthAudit),
            palette,
            Message::OpenHealthAudit,
        ),
        rail_item(
            Icon::Settings,
            "Settings",
            matches!(unlocked.panel, MainPanel::ChangeMasterPassword(_)),
            palette,
            Message::OpenChangePassword,
        ),
    ]
    .spacing(4)
    .align_x(Alignment::Center);

    container(nav)
        .style(theme::rail_style)
        .width(92)
        .height(Length::Fill)
        .padding([12, 8])
        .into()
}

fn rail_item(
    icon: Icon,
    label: &'static str,
    active: bool,
    palette: &theme::Palette,
    on_press: Message,
) -> Element<'static, Message> {
    let icon_color = if active {
        palette.accent
    } else {
        palette.muted_text
    };

    let content = column![
        icons::view(icon, 19, icon_color),
        text(label).size(10).font(if active {
            theme::FONT_BOLD
        } else {
            theme::FONT_SEMIBOLD
        }),
    ]
    .spacing(4)
    .align_x(Alignment::Center);

    let indicator: Element<'static, Message> = if active {
        container(Space::with_width(3))
            .style(theme::rail_indicator_style)
            .width(3)
            .height(22)
            .into()
    } else {
        Space::with_width(3).into()
    };

    let btn = button(
        container(content)
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .style(theme::rail_nav_button(active))
    .on_press(on_press)
    .width(Length::Fill)
    .padding([8, 4]);

    row![indicator, btn]
        .spacing(4)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn view_welcome_banner(unlocked: &UnlockedState) -> Element<'_, Message> {
    let total = unlocked.session.vault().len();
    let report = audit_vault(unlocked.session.vault());
    let summary = if total == 0 {
        "Your local vault is encrypted with Argon2id and XChaCha20-Poly1305. Add your first password, note, or 2FA token to stay organized and secure."
            .to_owned()
    } else {
        format!(
            "Your local vault securely stores {total} encrypted items with a {}% security health score. Everything stays 100% offline on your device.",
            report.health_score
        )
    };

    let badge = container(brand_logo(48))
        .style(theme::welcome_circle_style)
        .width(84)
        .height(84)
        .center_x(84)
        .center_y(84);

    let text_col = column![
        text("Welcome to your vault!")
            .size(18)
            .font(theme::FONT_BOLD),
        text(summary).size(13).style(theme::muted_text_style),
        Space::with_height(6),
        row![
            button(text("+ Add Credential").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::StartNewEntry)
                .padding([9, 18]),
            button(text("Security Audit").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::OpenHealthAudit)
                .padding([9, 18]),
            button(text("Maybe Later").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::DismissWelcomeBanner)
                .padding([9, 14]),
        ]
        .spacing(10),
    ]
    .spacing(6)
    .width(Length::Fill);

    let dismiss_btn = button(text("×").size(16))
        .style(theme::ghost_button)
        .on_press(Message::DismissWelcomeBanner)
        .padding([2, 8]);

    container(
        row![badge, text_col, dismiss_btn]
            .spacing(22)
            .align_y(Alignment::Start),
    )
    .style(theme::card_style)
    .padding(22)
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
        SidebarFilter::Trash => unlocked
            .session
            .vault()
            .trashed_entries()
            .into_iter()
            .filter(|e| e.matches_query(&unlocked.search_query))
            .collect(),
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
        SortOrder::RecentlyUsed => {
            list.sort_by_key(|a| std::cmp::Reverse(a.last_used_at().unwrap_or(0)));
        }
    }
    list
}

fn view_dashboard_home(
    unlocked: &UnlockedState,
    columns_count: usize,
    dark_mode: bool,
) -> Element<'_, Message> {
    let active_entries: Vec<&VaultEntry> = unlocked.session.vault().active_entries().collect();
    let entries = active_entries.as_slice();
    let report = audit_vault(unlocked.session.vault());

    let mut home_col = column![
        view_dashboard_kpi_row(entries, report.health_score, dark_mode),
        view_dashboard_quick_actions(unlocked.bridge_configured),
    ]
    .spacing(16)
    .width(Length::Fill);

    if !report.weak_entries.is_empty() || !report.reused_groups.is_empty() {
        home_col = home_col.push(view_dashboard_security_alert(
            report.weak_entries.len(),
            report.reused_groups.len(),
        ));
    }

    home_col = home_col.push(view_dashboard_categories(entries));

    let favorites: Vec<&VaultEntry> = unlocked
        .session
        .vault()
        .active_entries()
        .filter(|e| e.is_favorite())
        .take(columns_count * 2)
        .collect();
    if !favorites.is_empty() {
        home_col = home_col.push(view_dashboard_entry_section(
            "Pinned & Favorites",
            &favorites,
            unlocked.selected_entry,
            columns_count,
            Some((
                "View all >",
                Message::FilterSelected(SidebarFilter::Favorites),
            )),
        ));
    }

    let mut recent: Vec<&VaultEntry> = unlocked.session.vault().active_entries().collect();
    recent.sort_by_key(|e| std::cmp::Reverse(e.updated_at()));
    recent.truncate(columns_count * 2);

    if recent.is_empty() {
        home_col = home_col.push(
            container(view_grid_empty(true, false))
                .style(theme::card_style)
                .padding(18)
                .width(Length::Fill),
        );
    } else {
        home_col = home_col.push(view_dashboard_entry_section(
            "Recently Updated",
            &recent,
            unlocked.selected_entry,
            columns_count,
            Some((
                "View Passwords >",
                Message::FilterSelected(SidebarFilter::Category(Category::Login)),
            )),
        ));
    }

    home_col.into()
}

fn view_dashboard_kpi_row(
    entries: &[&VaultEntry],
    health_score: u8,
    dark_mode: bool,
) -> Element<'static, Message> {
    let notes_count = entries
        .iter()
        .filter(|e| e.category() == Category::Notes)
        .count();
    let creds_count = entries.len().saturating_sub(notes_count);
    let totp_count = entries.iter().filter(|e| e.totp_secret().is_some()).count();

    let health_card = button(
        row![
            icons::health_ring(health_score, 52, dark_mode),
            column![
                field_label("SECURITY SCORE"),
                text(format!("{health_score} / 100"))
                    .size(20)
                    .font(theme::FONT_BOLD)
                    .style(theme::accent_text_style),
                text("Click for Audit >")
                    .size(10)
                    .style(theme::muted_text_style),
            ]
            .spacing(3),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .style(theme::grid_card_button(false))
    .on_press(Message::OpenHealthAudit)
    .width(Length::Fill)
    .padding(14);

    let logins_card = button(
        column![
            field_label("SAVED CREDENTIALS"),
            text(creds_count.to_string())
                .size(24)
                .font(theme::FONT_BOLD),
            text("Logins, Finance & Work")
                .size(11)
                .style(theme::muted_text_style),
        ]
        .spacing(4),
    )
    .style(theme::grid_card_button(false))
    .on_press(Message::FilterSelected(SidebarFilter::Category(
        Category::Login,
    )))
    .width(Length::Fill)
    .padding(16);

    let notes_card = button(
        column![
            field_label("SECURE NOTES"),
            text(notes_count.to_string())
                .size(24)
                .font(theme::FONT_BOLD),
            text("Encrypted private notes")
                .size(11)
                .style(theme::muted_text_style),
        ]
        .spacing(4),
    )
    .style(theme::grid_card_button(false))
    .on_press(Message::FilterSelected(SidebarFilter::Category(
        Category::Notes,
    )))
    .width(Length::Fill)
    .padding(16);

    let totp_card = container(
        column![
            field_label("2FA PROTECTED"),
            text(totp_count.to_string())
                .size(24)
                .font(theme::FONT_BOLD)
                .style(theme::accent_text_style),
            text("Live TOTP tokens")
                .size(11)
                .style(theme::muted_text_style),
        ]
        .spacing(4),
    )
    .style(theme::card_style)
    .width(Length::Fill)
    .padding(16);

    row![health_card, logins_card, notes_card, totp_card]
        .spacing(14)
        .width(Length::Fill)
        .into()
}

fn view_dashboard_quick_actions(bridge_configured: bool) -> Element<'static, Message> {
    let browser_btn = if bridge_configured {
        button(
            text("Browser Autofill: Connected")
                .size(11)
                .font(theme::FONT_SEMIBOLD)
                .style(theme::success_text_style),
        )
        .style(theme::secondary_button)
        .on_press(Message::OpenChangePassword)
        .padding([8, 12])
    } else {
        button(
            text("Setup Browser Autofill >")
                .size(11)
                .font(theme::FONT_SEMIBOLD)
                .style(theme::accent_text_style),
        )
        .style(theme::secondary_button)
        .on_press(Message::OpenChangePassword)
        .padding([8, 12])
    };

    container(
        row![
            field_label("QUICK ACTIONS"),
            button(text("+ New Login").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::StartNewEntry)
                .padding([8, 14]),
            button(text("+ Secure Note").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::StartNewNote)
                .padding([8, 14]),
            button(
                text("Generate Password")
                    .size(12)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::secondary_button)
            .on_press(Message::OpenGenerator)
            .padding([8, 14]),
            Space::with_width(Length::Fill),
            browser_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .style(theme::card_style)
    .padding([12, 18])
    .width(Length::Fill)
    .into()
}

fn view_dashboard_security_alert(
    weak_count: usize,
    reused_count: usize,
) -> Element<'static, Message> {
    let summary = format!(
        "{weak_count} weak/fair password(s) and {reused_count} reused password group(s) need attention."
    );
    container(
        row![
            column![
                text("Security Attention Needed")
                    .size(13)
                    .font(theme::FONT_BOLD)
                    .style(theme::accent_text_style),
                text(summary).size(12).style(theme::muted_text_style),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Review Audit >").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::accent_subtle_button)
                .on_press(Message::OpenHealthAudit)
                .padding([7, 14]),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .style(theme::accent_banner_style)
    .padding([12, 16])
    .width(Length::Fill)
    .into()
}

fn view_dashboard_categories(entries: &[&VaultEntry]) -> Element<'static, Message> {
    let mut cats_row = row![].spacing(10).width(Length::Fill);
    for &cat in Category::all() {
        let count = entries.iter().filter(|e| e.category() == cat).count();
        let label = match cat {
            Category::Login => "Passwords",
            Category::Finance => "Finance",
            Category::Work => "Work",
            Category::Personal => "Personal",
            Category::Notes => "Notes",
        };
        cats_row = cats_row.push(
            button(
                row![
                    text(label).size(12).font(theme::FONT_SEMIBOLD),
                    Space::with_width(Length::Fill),
                    container(text(count.to_string()).size(11).font(theme::FONT_BOLD))
                        .style(theme::category_badge_style(cat))
                        .padding([2, 8]),
                ]
                .align_y(Alignment::Center),
            )
            .style(theme::grid_card_button(false))
            .on_press(Message::FilterSelected(SidebarFilter::Category(cat)))
            .width(Length::Fill)
            .padding([11, 14]),
        );
    }
    cats_row.into()
}

fn view_dashboard_entry_section<'a>(
    title: &'a str,
    items: &[&'a VaultEntry],
    selected_id: Option<EntryId>,
    columns_count: usize,
    action: Option<(&'static str, Message)>,
) -> Element<'a, Message> {
    let mut header = row![
        text(title).size(16).font(theme::FONT_BOLD),
        container(
            text(items.len().to_string())
                .size(11)
                .font(theme::FONT_SEMIBOLD)
        )
        .style(theme::muted_pill_style)
        .padding([2, 8]),
        Space::with_width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if let Some((label, msg)) = action {
        header = header.push(
            button(
                text(label)
                    .size(12)
                    .font(theme::FONT_SEMIBOLD)
                    .style(theme::accent_text_style),
            )
            .style(theme::ghost_button)
            .on_press(msg)
            .padding([4, 10]),
        );
    }

    let mut panel_col = column![header, Space::with_height(6)].spacing(10);
    for chunk in items.chunks(columns_count) {
        let mut grid_row = row![].spacing(16).width(Length::Fill);
        for entry in chunk {
            let selected = selected_id == Some(entry.id());
            grid_row = grid_row.push(view_entry_card(entry, selected));
        }
        for _ in chunk.len()..columns_count {
            grid_row = grid_row.push(Space::with_width(Length::Fill));
        }
        panel_col = panel_col.push(grid_row);
    }

    container(panel_col)
        .style(theme::card_style)
        .padding(20)
        .width(Length::Fill)
        .into()
}

fn view_trash_panel(unlocked: &UnlockedState) -> Element<'_, Message> {
    let trashed: Vec<&VaultEntry> = unlocked
        .session
        .vault()
        .trashed_entries()
        .into_iter()
        .filter(|e| e.matches_query(&unlocked.search_query))
        .collect();
    let total_trashed = unlocked.session.vault().trashed_len();

    let empty_action: Element<'_, Message> = if total_trashed == 0 {
        Space::with_width(0).into()
    } else if unlocked.pending_confirm == PendingConfirm::EmptyTrash {
        row![
            button(text("Cancel").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CancelEmptyTrash)
                .padding([7, 12]),
            button(
                text("Confirm Empty Trash")
                    .size(12)
                    .font(theme::FONT_SEMIBOLD)
            )
            .style(theme::danger_button)
            .on_press(Message::ConfirmEmptyTrash)
            .padding([7, 13]),
        ]
        .spacing(8)
        .into()
    } else {
        button(text("Empty Trash").size(12).font(theme::FONT_SEMIBOLD))
            .style(theme::danger_button)
            .on_press(Message::RequestEmptyTrash)
            .padding([7, 13])
            .into()
    };

    let header = row![
        row![
            text("Recycle Bin").size(17).font(theme::FONT_BOLD),
            container(
                text(total_trashed.to_string())
                    .size(11)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::muted_pill_style)
            .padding([3, 9]),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        Space::with_width(Length::Fill),
        empty_action,
    ]
    .align_y(Alignment::Center);

    let info_note = text(format!(
        "Deleted items stay in the Recycle Bin for {TRASH_RETENTION_DAYS} days before being permanently erased."
    ))
    .size(12)
    .style(theme::muted_text_style);

    let mut panel_col = column![header, info_note, Space::with_height(4)].spacing(10);

    if trashed.is_empty() {
        let empty = container(
            column![
                text("Recycle Bin is empty").size(16).font(theme::FONT_BOLD),
                text("Deleted credentials and notes will appear here for 30 days so you can restore them anytime.")
                    .size(13)
                    .style(theme::muted_text_style),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([48, 16]);
        panel_col = panel_col.push(empty);
    } else {
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());

        for entry in trashed {
            panel_col = panel_col.push(view_trash_item_row(entry, now_unix));
        }
    }

    container(panel_col)
        .style(theme::card_style)
        .padding(22)
        .width(Length::Fill)
        .into()
}

fn view_trash_item_row(entry: &VaultEntry, now_unix: u64) -> Element<'_, Message> {
    let days_left = entry.days_remaining_in_trash(now_unix).unwrap_or(0);
    let days_label = match days_left {
        0 => "Deletes today".to_owned(),
        1 => "1 day left".to_owned(),
        d => format!("{d} days left"),
    };
    let deleted_date = entry.deleted_at().map_or_else(String::new, |ts| {
        format!("Deleted {}", format_unix_date(ts))
    });
    let sub = if entry.username().is_empty() {
        deleted_date
    } else {
        format!("{}  •  {deleted_date}", entry.username())
    };

    container(
        row![
            column![
                text(entry.title()).size(14).font(theme::FONT_BOLD),
                text(sub).size(11).style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            container(text(days_label).size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::muted_pill_style)
                .padding([4, 9]),
            button(text("Restore").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::RestoreEntry(entry.id()))
                .padding([7, 13]),
            button(text("Delete Forever").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::danger_button)
                .on_press(Message::PermanentDeleteEntry(entry.id()))
                .padding([7, 12]),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .style(theme::field_row_style)
    .padding([12, 16])
    .width(Length::Fill)
    .into()
}

fn view_card_grid_panel(unlocked: &UnlockedState, columns_count: usize) -> Element<'_, Message> {
    let filtered = filtered_entries(unlocked);
    let heading = unlocked.filter.heading();

    let header = row![
        row![
            text(heading).size(17).font(theme::FONT_BOLD),
            container(
                text(filtered.len().to_string())
                    .size(11)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::muted_pill_style)
            .padding([3, 9]),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        Space::with_width(Length::Fill),
        button(
            text(unlocked.sort_order.label())
                .size(12)
                .font(theme::FONT_SEMIBOLD)
        )
        .style(theme::secondary_button)
        .on_press(Message::ToggleSortOrder)
        .padding([7, 13]),
    ]
    .align_y(Alignment::Center);

    let mut panel_col = column![header, Space::with_height(8)].spacing(10);

    let is_notes_view = unlocked.filter == SidebarFilter::Category(Category::Notes);
    if filtered.is_empty() {
        panel_col = panel_col.push(view_grid_empty(
            unlocked.search_query.is_empty(),
            is_notes_view,
        ));
    } else {
        let groups = group_entries_for_grid(filtered, unlocked.sort_order);
        for chunk in groups.chunks(columns_count) {
            let mut grid_row = row![].spacing(16).width(Length::Fill);
            for group in chunk {
                if let [single] = group.as_slice() {
                    let selected = unlocked.selected_entry == Some(single.id());
                    grid_row = grid_row.push(view_entry_card(single, selected));
                } else {
                    grid_row =
                        grid_row.push(view_grouped_entry_card(group, unlocked.selected_entry));
                }
            }
            for _ in chunk.len()..columns_count {
                grid_row = grid_row.push(Space::with_width(Length::Fill));
            }
            panel_col = panel_col.push(grid_row);
        }
    }

    container(panel_col)
        .style(theme::card_style)
        .padding(22)
        .width(Length::Fill)
        .into()
}

fn view_grid_empty(search_is_empty: bool, is_notes_view: bool) -> Element<'static, Message> {
    let inner =
        if !search_is_empty {
            column![
                text("No matching items").size(16).font(theme::FONT_BOLD),
                text("Try a different search keyword or clear the search filter.")
                    .size(13)
                    .style(theme::muted_text_style),
                Space::with_height(6),
                button(text("Clear Search").size(13).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::ClearSearch)
                    .padding([8, 16]),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
        } else if is_notes_view {
            column![
            brand_logo(48),
            text("No secure notes yet").size(16).font(theme::FONT_BOLD),
            text("Store encrypted recovery codes, license keys, Wi-Fi passwords, or private memos.")
                .size(13)
                .style(theme::muted_text_style),
            Space::with_height(6),
            button(
                text("+ Add Secure Note")
                    .size(13)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::primary_button)
            .on_press(Message::StartNewEntry)
            .padding([9, 20]),
        ]
            .spacing(8)
            .align_x(Alignment::Center)
        } else {
            column![
                brand_logo(48),
                text("No items in this view yet")
                    .size(16)
                    .font(theme::FONT_BOLD),
                text("Click below to store your first encrypted credential or note.")
                    .size(13)
                    .style(theme::muted_text_style),
                Space::with_height(6),
                button(text("+ Add Credential").size(13).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::StartNewEntry)
                    .padding([9, 20]),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
        };

    container(inner)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([48, 16])
        .into()
}

fn site_group_key(entry: &VaultEntry) -> String {
    if entry.category() == Category::Notes {
        return format!("note:{}", entry.id());
    }
    if let Some(brand) = brands::detect(entry.title(), entry.url()) {
        return format!("brand:{brand:?}");
    }
    if let Some(url) = entry.url() {
        let host = display_domain(url).trim().to_ascii_lowercase();
        if !host.is_empty() {
            return format!("domain:{host}");
        }
    }
    format!("title:{}", entry.title().trim().to_ascii_lowercase())
}

fn group_entries_for_grid<'a>(
    entries: Vec<&'a VaultEntry>,
    sort_order: SortOrder,
) -> Vec<Vec<&'a VaultEntry>> {
    let mut groups: Vec<(String, Vec<&'a VaultEntry>)> = Vec::new();
    for entry in entries {
        let key = site_group_key(entry);
        if let Some((_, bucket)) = groups.iter_mut().find(|(k, _)| *k == key) {
            bucket.push(entry);
        } else {
            groups.push((key, vec![entry]));
        }
    }

    match sort_order {
        SortOrder::Alphabetical => {
            groups.sort_by(|(_, a), (_, b)| {
                let ta = a
                    .first()
                    .map_or_else(String::new, |e| e.title().to_ascii_lowercase());
                let tb = b
                    .first()
                    .map_or_else(String::new, |e| e.title().to_ascii_lowercase());
                ta.cmp(&tb)
            });
        }
        SortOrder::RecentlyUpdated => {
            groups.sort_by_key(|(_, list)| {
                std::cmp::Reverse(list.iter().map(|e| e.updated_at()).max().unwrap_or(0))
            });
        }
        SortOrder::RecentlyUsed => {
            groups.sort_by_key(|(_, list)| {
                std::cmp::Reverse(
                    list.iter()
                        .filter_map(|e| e.last_used_at())
                        .max()
                        .unwrap_or(0),
                )
            });
        }
    }

    groups.into_iter().map(|(_, list)| list).collect()
}

fn view_grouped_entry_card<'a>(
    entries: &[&'a VaultEntry],
    selected_id: Option<EntryId>,
) -> Element<'a, Message> {
    let Some(first) = entries.first() else {
        return Space::with_width(Length::Fill).into();
    };

    let any_selected = selected_id.is_some_and(|sel| entries.iter().any(|e| e.id() == sel));
    let brand_col = theme::brand_color(first.title(), first.url());
    let accent_strip = container(Space::with_height(3))
        .style(theme::brand_strip_style(brand_col))
        .width(Length::Fill);

    let header = container(
        row![
            view_card_brand_visual(first, brand_col),
            Space::with_width(Length::Fill),
            container(
                text(format!("{} accounts", entries.len()))
                    .size(10)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::muted_pill_style)
            .padding([3, 8]),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 14])
    .width(Length::Fill);

    let mut accounts_col = column![].spacing(4).width(Length::Fill);
    for entry in entries {
        let is_selected = selected_id == Some(entry.id());
        let account_label = if entry.username().is_empty() {
            entry.title().to_owned()
        } else {
            entry.username().to_owned()
        };
        let sub_label = entry.last_used_at().map_or_else(
            || "Never used".to_owned(),
            |ts| format!("Last used {}", format_unix_date(ts)),
        );

        let mut select_row = row![column![
            text(account_label).size(12).font(theme::FONT_SEMIBOLD),
            text(sub_label).size(10).style(theme::muted_text_style),
        ]
        .spacing(1)
        .width(Length::Fill),]
        .spacing(6)
        .align_y(Alignment::Center);

        if entry.totp_secret().is_some() {
            select_row = select_row.push(
                container(text("2FA").size(9).font(theme::FONT_BOLD))
                    .style(theme::muted_pill_style)
                    .padding([2, 6]),
            );
        }

        let item_row = row![
            button(select_row)
                .style(if is_selected {
                    theme::accent_subtle_button
                } else {
                    theme::ghost_button
                })
                .on_press(Message::SelectEntry(entry.id()))
                .width(Length::Fill)
                .padding([5, 8]),
            button(text("Copy").size(10).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CopyText {
                    label: "Password",
                    value: entry.password().expose().to_owned(),
                    is_secret: true,
                    entry_id: Some(entry.id()),
                })
                .padding([5, 9]),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        accounts_col = accounts_col.push(item_row);
    }

    let body = container(accounts_col).padding([8, 10]).width(Length::Fill);

    container(
        column![
            accent_strip,
            header,
            horizontal_rule(1).style(theme::subtle_rule),
            body,
        ]
        .width(Length::Fill),
    )
    .style(theme::selectable_card_style(any_selected))
    .width(Length::Fill)
    .into()
}

fn view_entry_card(entry: &VaultEntry, selected: bool) -> Element<'_, Message> {
    if entry.category() == Category::Notes {
        return view_note_card(entry, selected);
    }

    let brand_col = theme::brand_color(entry.title(), entry.url());
    let domain_line = entry
        .url()
        .map_or_else(|| entry.title().to_owned(), display_domain);
    let username_line = if entry.username().is_empty() {
        entry.category().to_string()
    } else {
        entry.username().to_owned()
    };

    let mut top_badges = row![Space::with_width(Length::Fill)].spacing(4);
    if entry.totp_secret().is_some() {
        top_badges = top_badges.push(
            container(text("2FA").size(9).font(theme::FONT_BOLD))
                .style(theme::muted_pill_style)
                .padding([2, 6]),
        );
    }
    if entry.is_favorite() {
        top_badges = top_badges.push(
            text("*")
                .size(14)
                .font(theme::FONT_BOLD)
                .style(theme::favorite_text_style),
        );
    }

    let wordmark = container(view_card_brand_visual(entry, brand_col))
        .width(Length::Fill)
        .height(68)
        .center_x(Length::Fill)
        .center_y(68);

    let main_click = button(column![top_badges, wordmark].spacing(4))
        .style(theme::ghost_button)
        .on_press(Message::SelectEntry(entry.id()))
        .width(Length::Fill)
        .padding([10, 12]);

    let footer = container(
        row![
            button(
                column![
                    text(domain_line).size(13).font(theme::FONT_BOLD),
                    text(username_line).size(11).style(theme::muted_text_style),
                    text(entry.last_used_at().map_or_else(
                        || "Never used".to_owned(),
                        |ts| format!("Last used {}", format_unix_date(ts)),
                    ))
                    .size(10)
                    .style(theme::muted_text_style),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .style(theme::ghost_button)
            .on_press(Message::SelectEntry(entry.id()))
            .width(Length::Fill)
            .padding([2, 2]),
            button(text("Copy").size(10).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CopyText {
                    label: "Password",
                    value: entry.password().expose().to_owned(),
                    is_secret: true,
                    entry_id: Some(entry.id()),
                })
                .padding([5, 9]),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .width(Length::Fill);

    let accent_strip = container(Space::with_height(3))
        .style(theme::brand_strip_style(brand_col))
        .width(Length::Fill);

    container(
        column![
            accent_strip,
            main_click,
            horizontal_rule(1).style(theme::subtle_rule),
            footer,
        ]
        .width(Length::Fill),
    )
    .style(theme::selectable_card_style(selected))
    .width(Length::Fill)
    .into()
}

fn view_card_brand_visual(entry: &VaultEntry, brand_col: iced::Color) -> Element<'_, Message> {
    if let Some(brand) = brands::detect(entry.title(), entry.url()) {
        row![
            brands::view(brand, 30),
            text(entry.title())
                .size(19)
                .font(theme::FONT_BOLD)
                .color(brand_col),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else {
        let initial = first_initial(entry.title());
        row![
            avatar_box(&initial, entry.title(), 32, 14),
            text(entry.title())
                .size(18)
                .font(theme::FONT_BOLD)
                .color(brand_col),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }
}

fn view_note_card(entry: &VaultEntry, selected: bool) -> Element<'_, Message> {
    let mut header_row = row![
        container(text("Secure Note").size(10).font(theme::FONT_SEMIBOLD))
            .style(theme::category_badge_style(Category::Notes))
            .padding([2, 8]),
        Space::with_width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if entry.is_favorite() {
        header_row = header_row.push(
            text("*")
                .size(14)
                .font(theme::FONT_BOLD)
                .style(theme::favorite_text_style),
        );
    }

    let snippet = entry.notes().map_or_else(
        || "No note content yet.".to_owned(),
        |n| note_preview_snippet(n.expose()),
    );

    let body = column![
        header_row,
        Space::with_height(4),
        text(entry.title()).size(16).font(theme::FONT_BOLD),
        container(text(snippet).size(12).style(theme::muted_text_style))
            .height(52)
            .width(Length::Fill),
        text(entry.last_used_at().map_or_else(
            || format!("Updated {}", format_unix_date(entry.updated_at())),
            |ts| format!("Last used {}", format_unix_date(ts)),
        ))
        .size(10)
        .style(theme::muted_text_style),
    ]
    .spacing(6)
    .width(Length::Fill);

    button(body)
        .style(theme::grid_card_button(selected))
        .on_press(Message::SelectEntry(entry.id()))
        .width(Length::Fill)
        .padding(14)
        .into()
}

fn view_detail_drawer<'a>(
    entry: &'a VaultEntry,
    show_password: bool,
    confirm_delete: bool,
    copied_label: Option<&'static str>,
) -> Element<'a, Message> {
    let is_pure_note = entry.category() == Category::Notes
        && entry.username().is_empty()
        && entry.password().is_empty();

    let mut drawer_col = column![
        view_drawer_header(entry),
        horizontal_rule(1).style(theme::subtle_rule),
    ]
    .spacing(12);

    if !is_pure_note {
        drawer_col = drawer_col.push(view_entry_credentials(entry, show_password, copied_label));
    }

    if let Some(totp_row) = view_totp_section(entry, copied_label) {
        drawer_col = drawer_col.push(totp_row);
    }
    if let Some(url_row) = view_entry_url(entry, copied_label) {
        drawer_col = drawer_col.push(url_row);
    }
    if let Some(notes_row) = view_entry_notes(entry, is_pure_note, copied_label) {
        drawer_col = drawer_col.push(notes_row);
    } else if is_pure_note {
        drawer_col = drawer_col.push(
            container(
                text("This secure note is empty. Click Edit to add content.")
                    .size(13)
                    .style(theme::muted_text_style),
            )
            .style(theme::field_row_style)
            .padding(14)
            .width(Length::Fill),
        );
    }

    let updated_label = format_unix_timestamp(entry.updated_at());
    let last_used_label = entry.last_used_at().map_or_else(
        || "Last used: Never".to_owned(),
        |ts| format!("Last used: {}", format_unix_timestamp(ts)),
    );
    drawer_col = drawer_col
        .push(horizontal_rule(1).style(theme::subtle_rule))
        .push(
            column![
                text(last_used_label)
                    .size(11)
                    .style(theme::muted_text_style),
                text(format!("Updated {updated_label}"))
                    .size(11)
                    .style(theme::muted_text_style),
            ]
            .spacing(3),
        )
        .push(view_delete_bar(confirm_delete));

    container(scrollable(drawer_col).style(theme::thin_scrollable))
        .style(theme::card_style)
        .width(385)
        .height(Length::Fill)
        .padding(20)
        .into()
}

fn view_drawer_header(entry: &VaultEntry) -> Element<'_, Message> {
    let initial = first_initial(entry.title());
    let fav_label = if entry.is_favorite() {
        "* Favorited"
    } else {
        "Favorite"
    };

    let header_icon: Element<'_, Message> =
        if let Some(brand) = brands::detect(entry.title(), entry.url()) {
            brands::view(brand, 40)
        } else {
            avatar_box(&initial, entry.title(), 42, 16)
        };

    column![
        row![
            header_icon,
            column![
                text(entry.title()).size(18).font(theme::FONT_BOLD),
                container(
                    text(entry.category().to_string())
                        .size(10)
                        .font(theme::FONT_SEMIBOLD),
                )
                .style(theme::category_badge_style(entry.category()))
                .padding([2, 8]),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text("×").size(16))
                .style(theme::ghost_button)
                .on_press(Message::CloseDetail)
                .padding([3, 9]),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            button(text(fav_label).size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::favorite_button(entry.is_favorite()))
                .on_press(Message::ToggleFavorite(entry.id()))
                .padding([7, 12]),
            button(text("Edit").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::StartEditEntry(entry.id()))
                .padding([7, 16]),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .into()
}

fn view_entry_url<'a>(
    entry: &'a VaultEntry,
    copied_label: Option<&'static str>,
) -> Option<Element<'a, Message>> {
    let url = entry.url()?;
    let url_copied = copied_label == Some("URL");
    Some(
        container(
            row![
                column![field_label("WEBSITE"), text(url).size(13)]
                    .spacing(3)
                    .width(Length::Fill),
                button(
                    text(if url_copied { "Copied!" } else { "Copy" })
                        .size(11)
                        .font(theme::FONT_SEMIBOLD),
                )
                .style(if url_copied {
                    theme::success_button
                } else {
                    theme::secondary_button
                })
                .on_press(Message::CopyText {
                    label: "URL",
                    value: url.to_owned(),
                    is_secret: false,
                    entry_id: Some(entry.id()),
                })
                .padding([6, 10]),
                button(text("Open").size(11).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::OpenUrl(url.to_owned()))
                    .padding([6, 10]),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(12)
        .into(),
    )
}

fn view_entry_notes<'a>(
    entry: &'a VaultEntry,
    primary_copy: bool,
    copied_label: Option<&'static str>,
) -> Option<Element<'a, Message>> {
    let notes = entry.notes()?;
    let label = if primary_copy { "SECURE NOTE" } else { "NOTES" };
    let msg_label = if primary_copy { "Secure Note" } else { "Notes" };
    let is_copied = copied_label == Some(msg_label);
    let copy_btn = if is_copied {
        button(text("Copied!").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::success_button)
            .on_press(Message::CopyText {
                label: msg_label,
                value: notes.expose().to_owned(),
                is_secret: true,
                entry_id: Some(entry.id()),
            })
            .padding([5, 11])
    } else if primary_copy {
        button(text("Copy Note").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::primary_button)
            .on_press(Message::CopyText {
                label: "Secure Note",
                value: notes.expose().to_owned(),
                is_secret: true,
                entry_id: Some(entry.id()),
            })
            .padding([5, 11])
    } else {
        button(text("Copy").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::ghost_button)
            .on_press(Message::CopyText {
                label: "Notes",
                value: notes.expose().to_owned(),
                is_secret: true,
                entry_id: Some(entry.id()),
            })
            .padding([3, 8])
    };
    Some(
        container(
            column![
                row![
                    field_label(label),
                    Space::with_width(Length::Fill),
                    copy_btn
                ]
                .align_y(Alignment::Center),
                text(notes.expose()).size(13),
            ]
            .spacing(8),
        )
        .style(theme::field_row_style)
        .padding(14)
        .width(Length::Fill)
        .into(),
    )
}

fn view_entry_credentials<'a>(
    entry: &'a VaultEntry,
    show_password: bool,
    copied_label: Option<&'static str>,
) -> Element<'a, Message> {
    let pw_display = if show_password {
        entry.password().expose()
    } else {
        "••••••••••••••"
    };
    let show_btn_label = if show_password { "Hide" } else { "Show" };
    let strength = estimate_strength(entry.password().expose());
    let (strength_color, strength_tint, _) = theme::strength_visuals(strength);
    let user_copied = copied_label == Some("Username");
    let pw_copied = copied_label == Some("Password");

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
                    .size(14),
                ]
                .spacing(3)
                .width(Length::Fill),
                button(
                    text(if user_copied { "Copied!" } else { "Copy" })
                        .size(11)
                        .font(theme::FONT_SEMIBOLD),
                )
                .style(if user_copied {
                    theme::success_button
                } else {
                    theme::secondary_button
                })
                .on_press(Message::CopyText {
                    label: "Username",
                    value: entry.username().to_owned(),
                    is_secret: false,
                    entry_id: Some(entry.id()),
                })
                .padding([6, 11]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(theme::field_row_style)
        .padding(12),
        container(
            column![
                row![
                    field_label("PASSWORD"),
                    container(
                        text(strength.to_string())
                            .size(10)
                            .font(theme::FONT_SEMIBOLD),
                    )
                    .style(theme::colored_pill_style(strength_color, strength_tint))
                    .padding([2, 7]),
                    Space::with_width(Length::Fill),
                    button(text(show_btn_label).size(11).font(theme::FONT_SEMIBOLD))
                        .style(theme::secondary_button)
                        .on_press(Message::ToggleDetailPassword)
                        .padding([5, 10]),
                    button(
                        text(if pw_copied { "Copied!" } else { "Copy" })
                            .size(11)
                            .font(theme::FONT_SEMIBOLD),
                    )
                    .style(if pw_copied {
                        theme::success_button
                    } else {
                        theme::primary_button
                    })
                    .on_press(Message::CopyText {
                        label: "Password",
                        value: entry.password().expose().to_owned(),
                        is_secret: true,
                        entry_id: Some(entry.id()),
                    })
                    .padding([5, 11]),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(pw_display).size(14).font(theme::FONT_MONO),
            ]
            .spacing(6),
        )
        .style(theme::field_row_style)
        .padding(12),
    ]
    .spacing(10)
    .into()
}

fn view_delete_bar(confirm_delete: bool) -> Element<'static, Message> {
    if confirm_delete {
        container(
            column![
                text("Delete this entry permanently?")
                    .size(13)
                    .font(theme::FONT_BOLD)
                    .style(theme::danger_text_style),
                row![
                    button(text("Cancel").size(12).font(theme::FONT_SEMIBOLD))
                        .style(theme::secondary_button)
                        .on_press(Message::CancelDeleteEntry)
                        .padding([6, 12]),
                    button(text("Yes, Delete").size(12).font(theme::FONT_SEMIBOLD))
                        .style(theme::danger_button)
                        .on_press(Message::ConfirmDeleteEntry)
                        .padding([6, 12]),
                ]
                .spacing(8),
            ]
            .spacing(8),
        )
        .style(theme::warning_bar_style)
        .padding(12)
        .width(Length::Fill)
        .into()
    } else {
        row![
            Space::with_width(Length::Fill),
            button(text("Delete Entry").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::danger_subtle_button)
                .on_press(Message::RequestDeleteEntry)
                .padding([7, 14]),
        ]
        .into()
    }
}

fn view_entry_form(form: &EntryForm) -> Element<'_, Message> {
    if form.category == Category::Notes {
        return view_secure_note_form(form);
    }

    let heading = if form.editing_id.is_some() {
        "Edit Credential"
    } else {
        "New Credential Entry"
    };

    let form_col = column![
        row![
            button(text("< Back to Vault").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::CancelForm)
                .padding([6, 10]),
            Space::with_width(Length::Fill),
        ],
        text(heading).size(22).font(theme::FONT_BOLD),
        horizontal_rule(1).style(theme::subtle_rule),
        column![
            field_label("TITLE *"),
            text_input("e.g. Figma, Webflow, GitHub", &form.title)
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
    .spacing(12)
    .max_width(600);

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

fn view_secure_note_form(form: &EntryForm) -> Element<'_, Message> {
    let heading = if form.editing_id.is_some() {
        "Edit Secure Note"
    } else {
        "New Secure Note"
    };

    let form_col = column![
        row![
            button(text("< Back to Vault").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::CancelForm)
                .padding([6, 10]),
            Space::with_width(Length::Fill),
        ],
        column![
            text(heading).size(22).font(theme::FONT_BOLD),
            text("Encrypted locally with XChaCha20-Poly1305. Ideal for recovery codes, license keys, or private memos.")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            column![
                field_label("NOTE TITLE *"),
                text_input("e.g. GitHub Recovery Codes, Wi-Fi Password", &form.title)
                    .style(theme::styled_input)
                    .on_input(Message::FormTitleChanged)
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
        column![
            field_label("SECURE NOTE CONTENT"),
            text_editor(&form.note_editor)
                .placeholder("Write recovery codes, software keys, Wi-Fi details, or private notes...")
                .style(theme::styled_editor)
                .on_action(Message::FormNoteEditorAction)
                .height(220)
                .padding(12),
        ]
        .spacing(6),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            Space::with_width(Length::Fill),
            button(text("Cancel").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CancelForm)
                .padding([10, 18]),
            button(text("Save Secure Note").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::SaveEntryForm)
                .padding([10, 22]),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .max_width(620);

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

fn view_generator<'a>(
    gen_state: &'a GeneratorState,
    copied_label: Option<&'static str>,
) -> Element<'a, Message> {
    let preview = gen_state
        .generated
        .as_ref()
        .map_or("", SecretString::expose);
    let gen_copied = copied_label == Some("Generated password");

    #[allow(clippy::cast_precision_loss)]
    let len_f32 = gen_state.config.length as f32;

    let gen_col = column![
        row![
            button(text("< Back to Vault").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::CancelForm)
                .padding([6, 10]),
            Space::with_width(Length::Fill),
        ],
        column![
            text("Password Generator").size(22).font(theme::FONT_BOLD),
            text("Cryptographically secure passwords generated via OS CSPRNG.")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        container(
            text(preview)
                .size(18)
                .font(theme::FONT_MONO_BOLD)
                .width(Length::Fill),
        )
        .style(theme::code_display_style)
        .padding(16)
        .width(Length::Fill),
        view_strength_meter(preview),
        row![
            field_label("PASSWORD LENGTH"),
            Space::with_width(Length::Fill),
            container(
                text(format!("{} chars", gen_state.config.length))
                    .size(11)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::pill_badge_style)
            .padding([3, 9]),
        ]
        .align_y(Alignment::Center),
        slider(8.0..=64.0, len_f32, Message::GenLengthChanged).style(theme::styled_slider),
        view_generator_options(&gen_state.config),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            button(text("Regenerate").size(13).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::GeneratePasswordNow)
                .padding([10, 18]),
            button(
                text(if gen_copied {
                    "Copied!"
                } else {
                    "Copy Password"
                })
                .size(13)
                .font(theme::FONT_SEMIBOLD),
            )
            .style(if gen_copied {
                theme::success_button
            } else {
                theme::primary_button
            })
            .on_press(Message::CopyText {
                label: "Generated password",
                value: preview.to_owned(),
                is_secret: true,
                entry_id: None,
            })
            .padding([10, 20]),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .max_width(580);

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

fn view_settings(
    form: &ChangePasswordForm,
    dark_mode: bool,
    active_accent: AccentColor,
) -> Element<'_, Message> {
    let settings_stack = column![
        row![
            button(text("< Back to Vault").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::CancelForm)
                .padding([6, 10]),
            Space::with_width(Length::Fill),
        ],
        view_appearance_card(dark_mode, active_accent),
        view_passkey_card(form),
        view_browser_integration_card(form),
        view_import_export_card(),
        view_master_password_card(form),
        view_about_card(),
    ]
    .spacing(16);

    scrollable(settings_stack)
        .style(theme::thin_scrollable)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn view_appearance_card(dark_mode: bool, active_accent: AccentColor) -> Element<'static, Message> {
    let mut swatches = row![].spacing(10);
    for &accent in AccentColor::all() {
        let selected = accent == active_accent;
        swatches = swatches.push(
            button(
                row![
                    container(Space::with_width(12))
                        .style(theme::swatch_dot_style(accent))
                        .width(12)
                        .height(12),
                    text(accent.label()).size(12).font(if selected {
                        theme::FONT_BOLD
                    } else {
                        theme::FONT_SEMIBOLD
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .style(theme::accent_choice_button(accent, selected))
            .on_press(Message::SelectAccent(accent))
            .padding([8, 14]),
        );
    }

    let card_col = column![
        row![
            column![
                text("Appearance & Accent Theme")
                    .size(18)
                    .font(theme::FONT_BOLD),
                text("Customize light/dark mode and your vault's primary accent color.")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(
                text(if dark_mode {
                    "Switch to Light"
                } else {
                    "Switch to Dark"
                })
                .size(12)
                .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::secondary_button)
            .on_press(Message::ToggleTheme)
            .padding([8, 14]),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        column![field_label("ACCENT COLOR"), swatches].spacing(8),
    ]
    .spacing(12)
    .max_width(680);

    container(card_col)
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .into()
}

fn view_passkey_unlock_button() -> Element<'static, Message> {
    button(
        container(
            text("Unlock with Windows Hello / Passkey")
                .size(13)
                .font(theme::FONT_SEMIBOLD),
        )
        .width(Length::Fill)
        .center_x(Length::Fill),
    )
    .style(theme::accent_subtle_button)
    .on_press(Message::UnlockWithPasskey)
    .width(Length::Fill)
    .padding([11, 18])
    .into()
}

fn view_passkey_card(form: &ChangePasswordForm) -> Element<'_, Message> {
    let status_pill = if form.passkey_enrolled {
        container(text("Enabled").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::colored_pill_style(
                iced::Color::from_rgb(0.08, 0.65, 0.42),
                iced::Color::from_rgba(0.08, 0.65, 0.42, 0.14),
            ))
            .padding([4, 10])
    } else {
        container(text("Not Enabled").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::muted_pill_style)
            .padding([4, 10])
    };

    let action_area: Element<'_, Message> = if form.passkey_enrolled {
        row![
            text("Unlock this vault anytime with Windows Hello Fingerprint, Face, or PIN.")
                .size(12)
                .style(theme::muted_text_style)
                .width(Length::Fill),
            button(
                text("Disable Windows Hello")
                    .size(12)
                    .font(theme::FONT_SEMIBOLD),
            )
            .style(theme::danger_button)
            .on_press(Message::DisablePasskey)
            .padding([8, 14]),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    } else {
        column![
            field_label("CONFIRM MASTER PASSWORD TO ENROLL"),
            row![
                text_input("Enter current master password...", &form.passkey_password,)
                    .style(theme::styled_input)
                    .secure(true)
                    .on_input(Message::PasskeyPasswordChanged)
                    .on_submit(Message::EnablePasskey)
                    .padding(10)
                    .width(Length::Fill),
                button(
                    text("Enable Windows Hello / Passkey")
                        .size(12)
                        .font(theme::FONT_SEMIBOLD),
                )
                .style(theme::primary_button)
                .on_press(Message::EnablePasskey)
                .padding([10, 16]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(6)
        .into()
    };

    let col = column![
        row![
            column![
                text("Windows Hello / Passkey Unlock")
                    .size(18)
                    .font(theme::FONT_BOLD),
                text("Use your PC's Fingerprint, Face recognition, or PIN to unlock MyPass locally (protected by Windows DPAPI).")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            status_pill,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        action_area,
    ]
    .spacing(12)
    .max_width(640);

    container(col)
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .into()
}

fn view_extension_guide_popup(unlocked: &UnlockedState) -> Element<'_, Message> {
    let ext_path = browser_bridge::check_status().extension_dir.map_or_else(
        || "extensions\\mypass-browser".to_owned(),
        |p| p.display().to_string(),
    );

    let col = column![
        row![
            column![
                text("Set Up Chrome / Edge Autofill Extension")
                    .size(17)
                    .font(theme::FONT_BOLD),
                text("Follow these 3 quick steps (one-time) to autofill passwords automatically on websites.")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text("Maybe Later").size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::CloseExtensionGuide)
                .padding([6, 12]),
            button(text("Don't Show Again").size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::DismissExtensionGuideForever)
                .padding([6, 10]),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        column![
            text("1. Open chrome://extensions (or edge://extensions) and turn ON Developer mode (top-right).")
                .size(12),
            text("2. Click Load unpacked (top-left) and select the bundled MyPass extension folder:")
                .size(12),
            row![
                text(ext_path.clone())
                    .size(11)
                    .font(theme::FONT_MONO)
                    .style(theme::muted_text_style)
                    .width(Length::Fill),
                button(text("Copy Path").size(11).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::CopyText {
                        label: "Extension path",
                        value: ext_path,
                        is_secret: false,
                        entry_id: None,
                    })
                    .padding([6, 10]),
                button(text("Open Folder").size(11).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::OpenExtensionFolder)
                    .padding([6, 10]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text("3. Copy the 32-letter Extension ID shown on the MyPass card, paste it below, and click Connect:")
                .size(12),
            row![
                text_input(
                    "Paste 32-letter Chrome/Edge Extension ID...",
                    &unlocked.guide_extension_id,
                )
                .style(theme::styled_input)
                .on_input(Message::GuideExtensionIdChanged)
                .on_submit(Message::ConnectFromExtensionGuide)
                .padding(9)
                .width(Length::Fill),
                button(text("Connect Browser").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::ConnectFromExtensionGuide)
                    .padding([9, 16]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    ]
    .spacing(12);

    container(col)
        .style(theme::accent_banner_style)
        .padding(18)
        .width(Length::Fill)
        .into()
}

fn view_import_export_card() -> Element<'static, Message> {
    let col = column![
        column![
            text("Import & Export Passwords (Google Chrome CSV)")
                .size(20)
                .font(theme::FONT_BOLD),
            text("Move logins between Google Chrome, Edge, Brave, and MyPass using standard Chrome CSV format (name,url,username,password,note).")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(3),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            column![
                text("Import from Google Chrome / Edge")
                    .size(13)
                    .font(theme::FONT_SEMIBOLD),
                text("Automatically skips duplicate entries and encrypts imported logins into your vault.")
                    .size(11)
                    .style(theme::muted_text_style),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Import CSV...").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::primary_button)
                .on_press(Message::ImportChromeCsv)
                .padding([8, 16]),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            column![
                text("Export to Google Chrome CSV")
                    .size(13)
                    .font(theme::FONT_SEMIBOLD),
                text("Warning: Exported CSV files are unencrypted plaintext. Keep safe or delete after importing.")
                    .size(11)
                    .style(theme::muted_text_style),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Export CSV...").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::ExportChromeCsv)
                .padding([8, 16]),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    ]
    .spacing(12)
    .max_width(640);

    container(col)
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .into()
}

fn view_master_password_card(form: &ChangePasswordForm) -> Element<'_, Message> {
    let passwords_match = !form.confirm.is_empty() && form.new_password == form.confirm;
    let mismatch = !form.confirm.is_empty() && form.new_password != form.confirm;

    let mut col = column![
        column![
            text("Vault Security & Master Password")
                .size(20)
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
    .max_width(540);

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
                        .font(theme::FONT_SEMIBOLD),
                )
                .style(theme::primary_button)
                .on_press(Message::SubmitChangeMasterPassword)
                .padding([10, 20]),
            ]
            .spacing(10),
        );

    container(col)
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .into()
}

fn view_bridge_status_pill(connected: bool) -> Element<'static, Message> {
    if connected {
        container(text("Connected").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::colored_pill_style(
                iced::Color::from_rgb(0.13, 0.77, 0.37),
                iced::Color::from_rgba(0.13, 0.77, 0.37, 0.14),
            ))
            .padding([3, 10])
            .into()
    } else {
        container(text("Not Connected").size(11).font(theme::FONT_SEMIBOLD))
            .style(theme::warning_pill_style)
            .padding([3, 10])
            .into()
    }
}

fn view_browser_integration_card(form: &ChangePasswordForm) -> Element<'_, Message> {
    let status_pill = view_bridge_status_pill(form.bridge_status.configured);

    let ext_path_str = form.bridge_status.extension_dir.as_ref().map_or_else(
        || "extensions/mypass-browser".to_owned(),
        |p| p.display().to_string(),
    );

    let host_note = if form.bridge_status.host_exe.is_some() {
        "mypass-host.exe detected — ready for 1-click setup."
    } else {
        "mypass-host.exe not found yet — build workspace with `cargo build --release --workspace`."
    };

    let card_col = column![
        row![
            column![
                text("Browser Autofill Integration (Chrome / Edge / Brave)")
                    .size(18)
                    .font(theme::FONT_BOLD),
                text("Auto-popup & autofill on website email, username, and password fields.")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text("Setup Guide").size(11).font(theme::FONT_SEMIBOLD))
                .style(theme::secondary_button)
                .on_press(Message::OpenExtensionGuide)
                .padding([5, 10]),
            status_pill,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        container(
            column![
                field_label("STEP 1 — LOAD UNPACKED EXTENSION (ONE-TIME)"),
                text("Open chrome://extensions or edge://extensions -> Enable Developer Mode -> Load unpacked -> select this folder:")
                    .size(12)
                    .style(theme::muted_text_style),
                row![
                    text(ext_path_str.clone())
                        .size(11)
                        .font(theme::FONT_MONO)
                        .width(Length::Fill),
                    button(text("Copy Path").size(11).font(theme::FONT_SEMIBOLD))
                        .style(theme::secondary_button)
                        .on_press(Message::CopyText {
                            label: "Extension path",
                            value: ext_path_str,
                            is_secret: false,
                            entry_id: None,
                        })
                        .padding([6, 10]),
                    button(text("Open Folder").size(11).font(theme::FONT_SEMIBOLD))
                        .style(theme::secondary_button)
                        .on_press(Message::OpenExtensionFolder)
                        .padding([6, 10]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(6),
        )
        .style(theme::field_row_style)
        .padding(12)
        .width(Length::Fill),
        column![
            field_label("STEP 2 — PASTE EXTENSION ID & CONNECT"),
            row![
                text_input("Paste 32-letter Extension ID...", &form.extension_id)
                    .style(theme::styled_input)
                    .on_input(Message::BrowserExtensionIdChanged)
                    .on_submit(Message::ConnectBrowserBridge)
                    .padding(10),
                button(text("Connect Browser").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::ConnectBrowserBridge)
                    .padding([10, 16]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(host_note).size(11).style(theme::muted_text_style),
        ]
        .spacing(6),
    ]
    .spacing(12)
    .max_width(680);

    container(card_col)
        .style(theme::card_style)
        .padding(24)
        .width(Length::Fill)
        .into()
}

fn view_about_card() -> Element<'static, Message> {
    let about_col = column![
        row![
            brand_logo(44),
            column![
                row![
                    text("MyPass").size(18).font(theme::FONT_BOLD),
                    container(
                        text(format!("v{APP_VERSION}"))
                            .size(11)
                            .font(theme::FONT_BOLD),
                    )
                    .style(theme::pill_badge_style)
                    .padding([3, 9]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("Local-First, Pure Rust Desktop Password Wallet")
                    .size(12)
                    .style(theme::muted_text_style),
            ]
            .spacing(3)
            .width(Length::Fill),
            row![
                button(text("Website").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::secondary_button)
                    .on_press(Message::OpenUrl(APP_WEBSITE_URL.to_owned()))
                    .padding([8, 14]),
                button(text("Portfolio").size(12).font(theme::FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::OpenUrl(APP_PORTFOLIO_URL.to_owned()))
                    .padding([8, 14]),
            ]
            .spacing(8),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
        horizontal_rule(1).style(theme::subtle_rule),
        row![
            container(
                column![
                    field_label("DEVELOPER"),
                    text(APP_DEVELOPER).size(14).font(theme::FONT_SEMIBOLD),
                    text(APP_PORTFOLIO_URL)
                        .size(11)
                        .style(theme::muted_text_style),
                ]
                .spacing(3),
            )
            .style(theme::field_row_style)
            .padding(12)
            .width(Length::Fill),
            container(
                column![
                    field_label("VERSION & SECURITY"),
                    text(format!("Release v{APP_VERSION}"))
                        .size(14)
                        .font(theme::FONT_SEMIBOLD),
                    text("Argon2id • XChaCha20-Poly1305 • MIT / Apache-2.0")
                        .size(11)
                        .style(theme::muted_text_style),
                ]
                .spacing(3),
            )
            .style(theme::field_row_style)
            .padding(12)
            .width(Length::Fill),
        ]
        .spacing(12),
    ]
    .spacing(12)
    .max_width(680);

    container(about_col)
        .style(theme::card_style)
        .padding(24)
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

fn view_totp_section<'a>(
    entry: &'a VaultEntry,
    copied_label: Option<&'static str>,
) -> Option<Element<'a, Message>> {
    let secret = entry.totp_secret()?;
    let totp_copied = copied_label == Some("2FA Code");
    match current_totp(secret.expose()) {
        Ok(totp) => {
            #[allow(clippy::cast_precision_loss)]
            let rem = totp.remaining_seconds as f32;
            let bar_color = if totp.remaining_seconds <= 5 {
                iced::Color::from_rgb(0.94, 0.27, 0.27)
            } else {
                theme::accent_tokens(theme::current_accent()).0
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
                                text(formatted_code).size(22).font(theme::FONT_MONO_BOLD),
                            ]
                            .spacing(3),
                            Space::with_width(Length::Fill),
                            container(
                                text(format!("{}s", totp.remaining_seconds))
                                    .size(11)
                                    .font(theme::FONT_SEMIBOLD),
                            )
                            .style(if totp.remaining_seconds <= 5 {
                                theme::warning_pill_style
                            } else {
                                theme::muted_pill_style
                            })
                            .padding([4, 8]),
                            button(
                                text(if totp_copied { "Copied!" } else { "Copy" })
                                    .size(11)
                                    .font(theme::FONT_SEMIBOLD),
                            )
                            .style(if totp_copied {
                                theme::success_button
                            } else {
                                theme::secondary_button
                            })
                            .on_press(Message::CopyText {
                                label: "2FA Code",
                                value: totp.code,
                                is_secret: true,
                                entry_id: Some(entry.id()),
                            })
                            .padding([6, 11]),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        progress_bar(0.0..=30.0, rem)
                            .style(theme::colored_bar(bar_color))
                            .height(5),
                    ]
                    .spacing(8),
                )
                .style(theme::field_row_style)
                .padding(12)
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
            button(text("< Back to Vault").size(12).font(theme::FONT_SEMIBOLD))
                .style(theme::ghost_button)
                .on_press(Message::CancelForm)
                .padding([6, 10]),
            Space::with_width(Length::Fill),
        ],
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

fn note_preview_snippet(raw: &str) -> String {
    let compact: String = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" • ");
    if compact.is_empty() {
        return "Empty note".to_owned();
    }
    let mut chars = compact.chars();
    let preview: String = chars.by_ref().take(88).collect();
    if chars.next().is_some() {
        format!("{preview}...")
    } else {
        preview
    }
}

fn format_unix_date(ts: u64) -> String {
    let full = format_unix_timestamp(ts);
    full.split(" • ").next().unwrap_or(&full).to_owned()
}

fn display_domain(url: &str) -> String {
    let stripped = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    stripped
        .split('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(url)
        .to_owned()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_same_site_accounts_and_keeps_notes_separate() -> mypass_core::VaultResult<()> {
        let fb1 = VaultEntry::new(
            "Facebook",
            "personal@fb.com",
            SecretString::new("pass1"),
            Some("https://facebook.com".to_owned()),
            None,
            Category::Login,
        )?;
        let fb2 = VaultEntry::new(
            "Facebook Page",
            "page@fb.com",
            SecretString::new("pass2"),
            Some("https://www.facebook.com/login".to_owned()),
            None,
            Category::Work,
        )?;
        let note1 = VaultEntry::new(
            "Recovery",
            "",
            SecretString::new(""),
            None,
            Some(SecretString::new("codes 1")),
            Category::Notes,
        )?;
        let note2 = VaultEntry::new(
            "Recovery",
            "",
            SecretString::new(""),
            None,
            Some(SecretString::new("codes 2")),
            Category::Notes,
        )?;

        let groups =
            group_entries_for_grid(vec![&fb1, &fb2, &note1, &note2], SortOrder::Alphabetical);
        // 1 grouped Facebook card (2 accounts) + 2 separate Note cards = 3 groups
        assert_eq!(groups.len(), 3);
        assert!(groups.iter().any(|g| g.len() == 2));
        assert_eq!(groups.iter().filter(|g| g.len() == 1).count(), 2);
        Ok(())
    }
}
