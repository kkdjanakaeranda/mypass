import { invoke } from "@tauri-apps/api/core";
import type {
  AccentColor,
  BootstrapState,
  BridgeStatus,
  CsvExportResultDto,
  CsvImportResultDto,
  EmptyTrashResultDto,
  GeneratedPasswordDto,
  GeneratorInput,
  SaveEntryInput,
  TotpDto,
  VaultSnapshot,
} from "./types";

export const api = {
  getBootstrap: () => invoke<BootstrapState>("get_bootstrap_state"),
  unlockVault: (masterPassword: string, confirmPassword?: string) =>
    invoke<VaultSnapshot>("unlock_vault", {
      masterPassword,
      confirmPassword: confirmPassword ?? null,
    }),
  unlockWithPasskey: () => invoke<VaultSnapshot>("unlock_with_passkey"),
  lockVault: () => invoke<BootstrapState>("lock_vault"),
  reloadVault: () => invoke<VaultSnapshot>("reload_vault"),
  getSnapshot: () => invoke<VaultSnapshot>("get_vault_snapshot"),
  saveEntry: (input: SaveEntryInput) => invoke<VaultSnapshot>("save_entry", { input }),
  toggleFavorite: (id: string) => invoke<VaultSnapshot>("toggle_favorite", { id }),
  markEntryUsed: (id: string) => invoke<VaultSnapshot>("mark_entry_used", { id }),
  moveToTrash: (id: string) => invoke<VaultSnapshot>("move_to_trash", { id }),
  restoreFromTrash: (id: string) => invoke<VaultSnapshot>("restore_from_trash", { id }),
  permanentDelete: (id: string) => invoke<VaultSnapshot>("permanent_delete_entry", { id }),
  emptyTrash: () => invoke<EmptyTrashResultDto>("empty_trash"),
  getEntryTotp: (id: string) => invoke<TotpDto | null>("get_entry_totp", { id }),
  generatePassword: (input: GeneratorInput) =>
    invoke<GeneratedPasswordDto>("generate_password_cmd", { input }),
  copyToClipboard: (value: string, isSecret: boolean, entryId?: string) =>
    invoke<VaultSnapshot | null>("copy_to_clipboard", {
      value,
      isSecret,
      entryId: entryId ?? null,
    }),
  clearClipboardIfMatches: () => invoke<boolean>("clear_clipboard_if_matches"),
  pickVaultFile: (createMode: boolean) =>
    invoke<BootstrapState | null>("pick_vault_file", { createMode }),
  switchVaultPath: (path: string) => invoke<BootstrapState>("switch_vault_path", { path }),
  importChromeCsv: () => invoke<CsvImportResultDto | null>("import_chrome_csv"),
  exportChromeCsv: () => invoke<CsvExportResultDto | null>("export_chrome_csv"),
  changeMasterPassword: (current: string, next: string) =>
    invoke<boolean>("change_master_password", { current, next }),
  enablePasskey: (masterPassword: string) =>
    invoke<BootstrapState>("enable_passkey", { masterPassword }),
  disablePasskey: () => invoke<BootstrapState>("disable_passkey"),
  updatePreferences: (input: {
    dark_mode?: boolean;
    accent?: AccentColor;
    show_welcome_banner?: boolean;
    dismiss_extension_guide?: boolean;
  }) => invoke<BootstrapState>("update_preferences", { input }),
  connectBrowserBridge: (extensionId: string) =>
    invoke<BridgeStatus>("connect_browser_bridge", { extensionId }),
  openExtensionFolder: () => invoke<void>("open_extension_folder"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
};
