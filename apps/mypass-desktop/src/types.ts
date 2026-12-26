export type AccentColor = "Coral" | "Ocean" | "Emerald" | "Violet";

export type Category = "Login" | "Finance" | "Work" | "Personal" | "Notes";

export type SidebarTab =
  | "dashboard"
  | "Login"
  | "Notes"
  | "favorites"
  | "Finance"
  | "Work"
  | "Personal"
  | "trash"
  | "generator"
  | "audit"
  | "settings";

export type SortOrder = "alpha" | "updated" | "used";

export interface AppConfig {
  last_vault_path: string;
  recent_vaults: string[];
  dark_mode: boolean;
  show_welcome_banner: boolean;
  accent: AccentColor;
  dismiss_extension_guide: boolean;
}

export interface BridgeStatus {
  configured: boolean;
  extension_id: string | null;
  host_exe: string | null;
  extension_dir: string | null;
}

export interface BootstrapState {
  unlocked: boolean;
  vault_path: string;
  vault_name: string;
  vault_exists: boolean;
  passkey_enrolled: boolean;
  config: AppConfig;
  bridge_status: BridgeStatus;
  app_version: string;
  developer: string;
  website_url: string;
  portfolio_url: string;
  trash_retention_days: number;
}

export interface CardDetailsDto {
  cardholder_name: string;
  card_number: string;
  expiry: string;
  cvv: string;
}

export interface CustomFieldDto {
  label: string;
  value: string;
  concealed: boolean;
}

export interface PasswordHistoryDto {
  password: string;
  changed_at: number;
}

export interface EntryDto {
  id: string;
  title: string;
  username: string;
  password: string;
  strength: "Weak" | "Fair" | "Good" | "Strong" | string;
  url: string | null;
  notes: string | null;
  has_totp: boolean;
  totp_secret: string | null;
  category: Category | string;
  favorite: boolean;
  created_at: number;
  updated_at: number;
  last_used_at: number | null;
  deleted_at: number | null;
  days_remaining_in_trash: number | null;
  password_history: PasswordHistoryDto[];
  card: CardDetailsDto | null;
  custom_fields: CustomFieldDto[];
}

export interface AuditDto {
  total_entries: number;
  weak_ids: string[];
  reused_groups: string[][];
  health_score: number;
}

export interface VaultSnapshot {
  entries: EntryDto[];
  trashed: EntryDto[];
  audit: AuditDto;
  bootstrap: BootstrapState;
}

export interface SaveEntryInput {
  id: string | null;
  title: string;
  username: string;
  password: string;
  url: string | null;
  notes: string | null;
  totp_secret: string | null;
  category: string;
  card?: CardDetailsDto | null;
  custom_fields?: CustomFieldDto[];
}

export interface TotpDto {
  code: string;
  remaining_seconds: number;
}

export interface GeneratorInput {
  length: number;
  uppercase: boolean;
  lowercase: boolean;
  digits: boolean;
  symbols: boolean;
  exclude_ambiguous: boolean;
}

export interface GeneratedPasswordDto {
  password: string;
  strength: string;
}

export interface CsvImportResultDto {
  imported: number;
  skipped_duplicates: number;
  skipped_invalid: number;
  snapshot: VaultSnapshot;
}

export interface CsvExportResultDto {
  exported: number;
  filename: string;
}

export interface EmptyTrashResultDto {
  erased: number;
  snapshot: VaultSnapshot;
}
