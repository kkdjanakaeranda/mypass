import { useState } from "react";
import {
  Copy,
  Download,
  ExternalLink,
  Fingerprint,
  FolderOpen,
  Globe,
  KeyRound,
  Moon,
  RefreshCw,
  Sun,
  Upload,
} from "lucide-react";
import { api } from "../api";
import { checkLatestRelease } from "../updater";
import type { AccentColor, BootstrapState, VaultSnapshot } from "../types";

interface SettingsViewProps {
  bootstrap: BootstrapState;
  onBootstrapUpdated: (next: BootstrapState) => void;
  onSnapshot: (snap: VaultSnapshot) => void;
  onCopy: (label: string, value: string, isSecret: boolean) => void;
  onNotify: (msg: string, isError?: boolean) => void;
  onShowExtensionGuide: () => void;
}

const ACCENTS: Array<{ name: AccentColor; dot: string }> = [
  { name: "Coral", dot: "#f25c54" },
  { name: "Ocean", dot: "#2563eb" },
  { name: "Emerald", dot: "#10b981" },
  { name: "Violet", dot: "#7c3aed" },
];

export function SettingsView({
  bootstrap,
  onBootstrapUpdated,
  onSnapshot,
  onCopy,
  onNotify,
  onShowExtensionGuide,
}: SettingsViewProps) {
  const [passkeyPw, setPasskeyPw] = useState("");
  const [extId, setExtId] = useState(bootstrap.bridge_status.extension_id ?? "");
  const [curMaster, setCurMaster] = useState("");
  const [newMaster, setNewMaster] = useState("");
  const [confirmMaster, setConfirmMaster] = useState("");
  const [busy, setBusy] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    try {
      const info = await checkLatestRelease(bootstrap.app_version);
      if (info) {
        onNotify(`Update available: MyPass v${info.version} — opening download...`);
        await api.openExternalUrl(info.releaseUrl);
      } else {
        onNotify(`You are on the latest version (v${bootstrap.app_version}).`);
      }
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleAccent = async (accent: AccentColor) => {
    try {
      const next = await api.updatePreferences({ accent });
      onBootstrapUpdated(next);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleDarkToggle = async () => {
    try {
      const next = await api.updatePreferences({ dark_mode: !bootstrap.config.dark_mode });
      onBootstrapUpdated(next);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleEnablePasskey = async () => {
    if (!passkeyPw) {
      onNotify("Enter your current master password to enroll Windows Hello.", true);
      return;
    }
    setBusy(true);
    try {
      const next = await api.enablePasskey(passkeyPw);
      setPasskeyPw("");
      onBootstrapUpdated(next);
      onNotify("Windows Hello / Passkey unlock enabled!");
    } catch (err) {
      onNotify(String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleDisablePasskey = async () => {
    try {
      const next = await api.disablePasskey();
      onBootstrapUpdated(next);
      onNotify("Windows Hello / Passkey disabled.");
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleConnectBridge = async () => {
    try {
      await api.connectBrowserBridge(extId);
      const next = await api.getBootstrap();
      onBootstrapUpdated(next);
      onNotify("Browser autofill connected! Reload MyPass in chrome://extensions.");
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleImportCsv = async () => {
    try {
      const res = await api.importChromeCsv();
      if (res) {
        onSnapshot(res.snapshot);
        const dup =
          res.skipped_duplicates > 0 ? ` (${res.skipped_duplicates} duplicates skipped)` : "";
        onNotify(`Imported ${res.imported} password(s) from Google Chrome CSV${dup}.`);
      }
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleExportCsv = async () => {
    try {
      const res = await api.exportChromeCsv();
      if (res) {
        onNotify(`Exported ${res.exported} password(s) to ${res.filename}.`);
      }
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleRotateMaster = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!curMaster || !newMaster) {
      onNotify("Fill in current and new master passwords.", true);
      return;
    }
    if (newMaster !== confirmMaster) {
      onNotify("New master passwords do not match.", true);
      return;
    }
    setBusy(true);
    try {
      const resetPasskey = await api.changeMasterPassword(curMaster, newMaster);
      setCurMaster("");
      setNewMaster("");
      setConfirmMaster("");
      const next = await api.getBootstrap();
      onBootstrapUpdated(next);
      onNotify(
        resetPasskey
          ? "Master password rotated! Re-enable Windows Hello in Settings."
          : "Master password rotated and vault re-encrypted."
      );
    } catch (err) {
      onNotify(String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const cleanExtDir = (
    bootstrap.bridge_status.extension_dir ?? "extensions\\mypass-browser"
  ).replace(/^\\\\\?\\/, "");

  return (
    <div className="max-w-[880px] mx-auto w-full space-y-4 pb-10">
      {/* Appearance */}
      <section className="p-6 rounded-2xl card-elevated">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-lg font-bold">Appearance & Accent Theme</h3>
            <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
              Syncs automatically with your Chrome / Edge MyPass browser extension.
            </p>
          </div>
          <button
            type="button"
            onClick={handleDarkToggle}
            className="flex items-center gap-1.5 text-xs font-semibold px-3.5 py-2 rounded-xl border cursor-pointer"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            {bootstrap.config.dark_mode ? <Sun size={14} /> : <Moon size={14} />}
            {bootstrap.config.dark_mode ? "Switch to Light" : "Switch to Dark"}
          </button>
        </div>

        <div className="flex flex-wrap gap-2.5 mt-4">
          {ACCENTS.map((a) => {
            const active = bootstrap.config.accent === a.name;
            return (
              <button
                key={a.name}
                type="button"
                onClick={() => handleAccent(a.name)}
                className="flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-semibold border cursor-pointer transition-all"
                style={{
                  background: active ? "var(--accent-soft)" : "var(--surface-alt)",
                  borderColor: active ? "var(--accent)" : "var(--border)",
                  color: active ? "var(--accent)" : "var(--text)",
                }}
              >
                <span className="w-3 h-3 rounded-full" style={{ background: a.dot }} />
                {a.name}
              </button>
            );
          })}
        </div>
      </section>

      {/* Windows Hello / Passkey */}
      <section className="p-6 rounded-2xl card-elevated">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-lg font-bold flex items-center gap-2">
              <Fingerprint size={19} style={{ color: "var(--accent)" }} />
              Windows Hello / Passkey Unlock
            </h3>
            <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
              Unlock both MyPass Desktop and Chrome Extension with Fingerprint, Face, or PIN (Windows DPAPI).
            </p>
          </div>
          <span
            className="text-xs font-semibold px-3 py-1 rounded-full shrink-0"
            style={{
              background: bootstrap.passkey_enrolled
                ? "rgba(16,185,129,0.14)"
                : "var(--surface-alt)",
              color: bootstrap.passkey_enrolled ? "#10b981" : "var(--muted)",
            }}
          >
            {bootstrap.passkey_enrolled ? "Enabled" : "Not Enabled"}
          </span>
        </div>

        <div className="mt-4 pt-4 border-t" style={{ borderColor: "var(--border)" }}>
          {bootstrap.passkey_enrolled ? (
            <div className="flex items-center justify-between gap-4">
              <p className="text-xs" style={{ color: "var(--muted)" }}>
                Active for <span className="font-semibold">{bootstrap.vault_name}</span>.
              </p>
              <button
                type="button"
                onClick={handleDisablePasskey}
                className="px-3.5 py-2 rounded-xl text-xs font-semibold bg-red-500/10 text-red-500 border border-red-500/25 hover:bg-red-500/20 cursor-pointer"
              >
                Disable Windows Hello
              </button>
            </div>
          ) : (
            <div className="flex gap-2.5">
              <input
                type="password"
                value={passkeyPw}
                onChange={(e) => setPasskeyPw(e.target.value)}
                placeholder="Confirm current master password..."
                className="flex-1 px-3.5 py-2 rounded-xl border text-xs outline-none"
                style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
              />
              <button
                type="button"
                disabled={busy}
                onClick={handleEnablePasskey}
                className="px-4 py-2 rounded-xl text-xs font-semibold btn-primary cursor-pointer"
              >
                Enable Windows Hello
              </button>
            </div>
          )}
        </div>
      </section>

      {/* Browser Autofill Integration */}
      <section className="p-6 rounded-2xl card-elevated">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h3 className="text-lg font-bold flex items-center gap-2">
              <Globe size={18} style={{ color: "var(--accent)" }} />
              Browser Autofill (Chrome / Edge / Brave)
            </h3>
            <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
              1-click native messaging bridge for automatic website autofill and save prompts.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onShowExtensionGuide}
              className="text-xs font-semibold px-3 py-1.5 rounded-lg border cursor-pointer"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            >
              Setup Guide
            </button>
            <span
              className="text-xs font-semibold px-3 py-1 rounded-full"
              style={{
                background: bootstrap.bridge_status.configured
                  ? "rgba(16,185,129,0.14)"
                  : "rgba(245,158,11,0.14)",
                color: bootstrap.bridge_status.configured ? "#10b981" : "#f59e0b",
              }}
            >
              {bootstrap.bridge_status.configured ? "Connected" : "Not Connected"}
            </span>
          </div>
        </div>

        <div className="mt-4 space-y-3 pt-4 border-t" style={{ borderColor: "var(--border)" }}>
          <div
            className="p-3 rounded-xl border flex items-center justify-between gap-2"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <span className="text-[11px] font-mono truncate" style={{ color: "var(--muted)" }} title={cleanExtDir}>
              {cleanExtDir}
            </span>
            <div className="flex gap-1.5 shrink-0">
              <button
                type="button"
                onClick={() => onCopy("Extension path", cleanExtDir, false)}
                className="px-2.5 py-1.5 rounded-lg text-xs font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
              >
                <Copy size={12} /> Copy Path
              </button>
              <button
                type="button"
                onClick={() =>
                  api.openExtensionFolder().catch((err) => onNotify(String(err), true))
                }
                className="px-2.5 py-1.5 rounded-lg text-xs font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
              >
                <FolderOpen size={12} /> Open Folder
              </button>
            </div>
          </div>

          <div className="flex gap-2">
            <input
              type="text"
              value={extId}
              onChange={(e) => setExtId(e.target.value)}
              placeholder="Paste 32-letter Chrome / Edge Extension ID..."
              className="flex-1 px-3.5 py-2 rounded-xl border text-xs font-mono outline-none"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            />
            <button
              type="button"
              onClick={handleConnectBridge}
              className="px-4 py-2 rounded-xl text-xs font-semibold btn-primary cursor-pointer"
            >
              Connect Browser
            </button>
          </div>
        </div>
      </section>

      {/* Google Chrome CSV Import & Export */}
      <section
        className="p-6 rounded-2xl border"
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
      >
        <h3 className="text-lg font-bold">Import & Export Passwords (Google Chrome CSV)</h3>
        <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
          Standard Chrome CSV schema (name,url,username,password,note) with automatic duplicate skipping.
        </p>

        <div className="mt-4 pt-4 border-t flex flex-wrap gap-3" style={{ borderColor: "var(--border)" }}>
          <button
            type="button"
            onClick={handleImportCsv}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold btn-primary cursor-pointer"
          >
            <Upload size={14} /> Import Chrome CSV...
          </button>
          <button
            type="button"
            onClick={handleExportCsv}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold border cursor-pointer"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <Download size={14} /> Export Chrome CSV...
          </button>
        </div>
      </section>

      {/* Master Password Rotation */}
      <section className="p-6 rounded-2xl card-elevated">
        <h3 className="text-lg font-bold flex items-center gap-2">
          <KeyRound size={18} style={{ color: "var(--accent)" }} />
          Vault Security & Master Password
        </h3>
        <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
          Generates a fresh Argon2id salt, derives a new 256-bit key, and atomically re-encrypts the vault.
        </p>

        <form onSubmit={handleRotateMaster} className="mt-4 space-y-3 pt-4 border-t" style={{ borderColor: "var(--border)" }}>
          <input
            type="password"
            value={curMaster}
            onChange={(e) => setCurMaster(e.target.value)}
            placeholder="Current master password"
            className="w-full px-3.5 py-2 rounded-xl border text-xs outline-none"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          />
          <div className="grid grid-cols-2 gap-3">
            <input
              type="password"
              value={newMaster}
              onChange={(e) => setNewMaster(e.target.value)}
              placeholder="New master password"
              className="px-3.5 py-2 rounded-xl border text-xs outline-none"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            />
            <input
              type="password"
              value={confirmMaster}
              onChange={(e) => setConfirmMaster(e.target.value)}
              placeholder="Confirm new master password"
              className="px-3.5 py-2 rounded-xl border text-xs outline-none"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            className="px-4 py-2 rounded-xl text-xs font-semibold btn-primary cursor-pointer"
          >
            Update Master Password
          </button>
        </form>
      </section>

      {/* About */}
      <section className="p-6 rounded-2xl card-elevated flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h3 className="text-sm font-bold">
            MyPass v{bootstrap.app_version} — Tauri v2 + Pure Rust Core
          </h3>
          <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
            Developed by {bootstrap.developer} • MIT / Apache-2.0
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={checkingUpdate}
            onClick={handleCheckUpdate}
            className="flex items-center gap-1.5 text-xs font-semibold px-3 py-1.5 rounded-lg btn-ghost cursor-pointer disabled:opacity-60"
          >
            <RefreshCw size={12} className={checkingUpdate ? "animate-spin" : ""} />
            {checkingUpdate ? "Checking..." : "Check for Updates"}
          </button>
          <button
            type="button"
            onClick={() => api.openExternalUrl(bootstrap.website_url)}
            className="flex items-center gap-1 text-xs font-semibold px-3 py-1.5 rounded-lg btn-ghost cursor-pointer"
          >
            Website <ExternalLink size={12} />
          </button>
          <button
            type="button"
            onClick={() => api.openExternalUrl(bootstrap.portfolio_url)}
            className="flex items-center gap-1 text-xs font-semibold px-3 py-1.5 rounded-lg btn-ghost cursor-pointer"
          >
            Portfolio <ExternalLink size={12} />
          </button>
        </div>
      </section>
    </div>
  );
}
