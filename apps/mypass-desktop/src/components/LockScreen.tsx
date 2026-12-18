import { useState } from "react";
import {
  ArrowRight,
  Eye,
  EyeOff,
  Fingerprint,
  FolderOpen,
  HardDrive,
  KeyRound,
  Lock,
  Moon,
  Plus,
  ShieldCheck,
  Sun,
} from "lucide-react";
import { api } from "../api";
import type { BootstrapState, VaultSnapshot } from "../types";
import { MyPassLogo } from "./MyPassLogo";

interface LockScreenProps {
  bootstrap: BootstrapState;
  onUnlocked: (snap: VaultSnapshot) => void;
  onBootstrapUpdated: (next: BootstrapState) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

export function LockScreen({
  bootstrap,
  onUnlocked,
  onBootstrapUpdated,
  onNotify,
}: LockScreenProps) {
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPw, setShowPw] = useState(false);
  const [busy, setBusy] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) {
      onNotify("Enter your master password.", true);
      return;
    }
    setBusy(true);
    try {
      const snap = await api.unlockVault(
        password,
        bootstrap.vault_exists ? undefined : confirm
      );
      setPassword("");
      setConfirm("");
      onUnlocked(snap);
    } catch (err) {
      onNotify(String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handlePasskey = async () => {
    setBusy(true);
    try {
      const snap = await api.unlockWithPasskey();
      onUnlocked(snap);
    } catch (err) {
      onNotify(String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handlePickVault = async (createMode: boolean) => {
    try {
      const next = await api.pickVaultFile(createMode);
      if (next) onBootstrapUpdated(next);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleToggleDark = async () => {
    try {
      const next = await api.updatePreferences({
        dark_mode: !bootstrap.config.dark_mode,
      });
      onBootstrapUpdated(next);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden" style={{ background: "var(--canvas)" }}>
      {/* Left Deep-Obsidian Brand Hero Panel */}
      <aside
        className="hidden md:flex w-[43%] max-w-[440px] flex-col justify-between p-8 lg:p-9 relative overflow-hidden text-slate-100 shrink-0"
        style={{
          background: "linear-gradient(155deg, #0b1222 0%, #111b33 55%, #0c1324 100%)",
          borderRight: "1px solid rgba(255,255,255,0.08)",
        }}
      >
        {/* Subtle ambient accent aurora glows */}
        <div
          className="pointer-events-none absolute -top-24 -left-20 w-72 h-72 rounded-full blur-3xl opacity-30"
          style={{ background: "var(--accent)" }}
        />
        <div
          className="pointer-events-none absolute -bottom-28 -right-20 w-72 h-72 rounded-full blur-3xl opacity-20"
          style={{ background: "var(--accent-grad-end)" }}
        />
        {/* Subtle dot grid texture */}
        <div
          className="pointer-events-none absolute inset-0 opacity-[0.06]"
          style={{
            backgroundImage: "radial-gradient(#ffffff 1px, transparent 1px)",
            backgroundSize: "20px 20px",
          }}
        />

        {/* Top Brand Identity */}
        <div className="relative space-y-6">
          <div className="flex items-center gap-3.5">
            <div
              className="p-1 rounded-2xl shadow-lg"
              style={{
                background: "rgba(255,255,255,0.06)",
                border: "1px solid rgba(255,255,255,0.12)",
              }}
            >
              <MyPassLogo size={42} />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h1 className="text-xl font-bold tracking-tight text-white">MyPass</h1>
                <span
                  className="text-[10px] font-bold px-2 py-0.5 rounded-full"
                  style={{
                    background: "var(--accent-soft)",
                    color: "var(--accent-grad-end)",
                    border: "1px solid var(--accent-border)",
                  }}
                >
                  v{bootstrap.app_version}
                </span>
              </div>
              <p className="text-xs text-slate-400">Local-First Password Wallet</p>
            </div>
          </div>

          {/* Hero Tagline */}
          <div className="pt-1">
            <h2 className="text-lg font-semibold text-white leading-snug">
              Your passwords stay on your device —{" "}
              <span style={{ color: "var(--accent-grad-end)" }}>never in the cloud.</span>
            </h2>
            <p className="text-xs text-slate-400 mt-1.5 leading-relaxed">
              Built in pure Rust with memory-hard cryptography and instant Windows Hello unlock.
            </p>
          </div>

          {/* Frosted Glass Security Spec Cards */}
          <div className="space-y-2.5 pt-1">
            {[
              {
                icon: ShieldCheck,
                title: "Argon2id Key Derivation",
                desc: "Memory-hard master key protection with unique 32-byte salt.",
              },
              {
                icon: KeyRound,
                title: "XChaCha20-Poly1305 AEAD",
                desc: "Authenticated encryption with fresh 24-byte nonces on every save.",
              },
              {
                icon: Lock,
                title: "100% Offline & Zeroized",
                desc: "Zero telemetry. Secrets wipe from RAM immediately on lock.",
              },
            ].map((item) => (
              <div
                key={item.title}
                className="flex items-start gap-3 p-3 rounded-xl transition-colors"
                style={{
                  background: "rgba(255,255,255,0.04)",
                  border: "1px solid rgba(255,255,255,0.08)",
                }}
              >
                <div
                  className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0 mt-0.5"
                  style={{
                    background: "var(--accent-soft)",
                    color: "var(--accent-grad-end)",
                    border: "1px solid var(--accent-border)",
                  }}
                >
                  <item.icon size={15} />
                </div>
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-slate-100">{item.title}</div>
                  <div className="text-[11px] text-slate-400 mt-0.5 leading-relaxed">
                    {item.desc}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Bottom Developer Footer */}
        <div
          className="relative pt-4 border-t flex items-center justify-between text-[11px] text-slate-400"
          style={{ borderColor: "rgba(255,255,255,0.08)" }}
        >
          <span>Built by {bootstrap.developer}</span>
          <button
            type="button"
            onClick={() => api.openExternalUrl(bootstrap.website_url)}
            className="font-semibold hover:underline cursor-pointer"
            style={{ color: "var(--accent-grad-end)" }}
          >
            mypass.konx.cc
          </button>
        </div>
      </aside>

      {/* Right Auth Workspace */}
      <main className="flex-1 flex flex-col justify-between p-5 sm:p-7 overflow-y-auto relative">
        {/* Top Controls: Accent Picker + Dark/Light Toggle */}
        <div className="flex items-center justify-between md:justify-end gap-2">
          <div className="flex items-center gap-2 md:hidden">
            <MyPassLogo size={28} />
            <span className="text-sm font-bold tracking-tight">MyPass</span>
            <span
              className="text-[10px] font-semibold px-2 py-0.5 rounded-full"
              style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
            >
              v{bootstrap.app_version}
            </span>
          </div>

          <button
            type="button"
            onClick={handleToggleDark}
            className="flex items-center gap-1.5 text-xs font-semibold px-3 py-1.5 rounded-xl btn-ghost cursor-pointer"
          >
            {bootstrap.config.dark_mode ? <Sun size={13} /> : <Moon size={13} />}
            {bootstrap.config.dark_mode ? "Light" : "Dark"}
          </button>
        </div>

        {/* Centered Elevated Auth Card */}
        <div className="w-full max-w-[410px] mx-auto my-auto py-4">
          <div className="p-6 sm:p-7 rounded-2xl card-elevated space-y-5">
            {/* Header */}
            <div>
              <div
                className="inline-flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider px-2.5 py-1 rounded-full mb-2.5"
                style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
              >
                <Lock size={11} />
                {bootstrap.vault_exists ? "Encrypted Vault Locked" : "New Vault Setup"}
              </div>
              <h2 className="text-2xl font-bold tracking-tight">
                {bootstrap.vault_exists ? "Welcome back" : "Create your vault"}
              </h2>
              <p className="text-xs mt-1" style={{ color: "var(--muted)" }}>
                {bootstrap.vault_exists
                  ? "Enter your master password or use Windows Hello to unlock."
                  : "Choose a strong master password to encrypt your new vault."}
              </p>
            </div>

            {/* Compact Active Vault Selector */}
            <div
              className="p-3 rounded-xl border flex items-center justify-between gap-2.5"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <div
                  className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
                  style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                >
                  <HardDrive size={15} />
                </div>
                <div className="min-w-0">
                  <div className="text-xs font-bold truncate">{bootstrap.vault_name}</div>
                  <div
                    className="text-[10px] font-mono truncate"
                    style={{ color: "var(--muted)" }}
                    title={bootstrap.vault_path}
                  >
                    {bootstrap.vault_path}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  onClick={() => handlePickVault(false)}
                  title="Open another vault file"
                  className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                  style={{ color: "var(--muted)" }}
                >
                  <FolderOpen size={14} />
                </button>
                <button
                  type="button"
                  onClick={() => handlePickVault(true)}
                  title="Create a new vault"
                  className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                  style={{ color: "var(--muted)" }}
                >
                  <Plus size={14} />
                </button>
              </div>
            </div>

            {/* Unlock Form */}
            <form onSubmit={handleSubmit} className="space-y-3.5">
              <div>
                <label
                  className="block text-[10px] font-bold tracking-wider uppercase mb-1.5"
                  style={{ color: "var(--muted)" }}
                >
                  Master Password
                </label>
                <div className="flex items-center rounded-xl input-field px-3">
                  <KeyRound size={15} className="shrink-0 mr-2" style={{ color: "var(--muted)" }} />
                  <input
                    type={showPw ? "text" : "password"}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="Enter master password..."
                    autoFocus
                    className="flex-1 py-2.5 bg-transparent text-sm outline-none min-w-0"
                    style={{ color: "var(--text)" }}
                  />
                  <button
                    type="button"
                    onClick={() => setShowPw((s) => !s)}
                    className="p-1 rounded-lg hover:bg-black/5 dark:hover:bg-white/10 cursor-pointer shrink-0 ml-1"
                    style={{ color: "var(--muted)" }}
                    title={showPw ? "Hide password" : "Show password"}
                  >
                    {showPw ? <EyeOff size={15} /> : <Eye size={15} />}
                  </button>
                </div>
              </div>

              {!bootstrap.vault_exists && (
                <div>
                  <label
                    className="block text-[10px] font-bold tracking-wider uppercase mb-1.5"
                    style={{ color: "var(--muted)" }}
                  >
                    Confirm Master Password
                  </label>
                  <div className="flex items-center rounded-xl input-field px-3">
                    <KeyRound size={15} className="shrink-0 mr-2" style={{ color: "var(--muted)" }} />
                    <input
                      type={showPw ? "text" : "password"}
                      value={confirm}
                      onChange={(e) => setConfirm(e.target.value)}
                      placeholder="Re-enter master password..."
                      className="flex-1 py-2.5 bg-transparent text-sm outline-none min-w-0"
                      style={{ color: "var(--text)" }}
                    />
                  </div>
                </div>
              )}

              <button
                type="submit"
                disabled={busy}
                className="w-full py-2.5 rounded-xl text-sm font-semibold btn-primary flex items-center justify-center gap-2 cursor-pointer disabled:opacity-60"
              >
                <span>
                  {busy
                    ? "Unlocking..."
                    : bootstrap.vault_exists
                      ? "Unlock Vault"
                      : "Create & Encrypt Vault"}
                </span>
                {!busy && <ArrowRight size={15} />}
              </button>

              {bootstrap.vault_exists && bootstrap.passkey_enrolled && (
                <>
                  <div className="flex items-center gap-3 py-0.5">
                    <div className="flex-1 h-px" style={{ background: "var(--border)" }} />
                    <span className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                      or
                    </span>
                    <div className="flex-1 h-px" style={{ background: "var(--border)" }} />
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={handlePasskey}
                    className="w-full py-2.5 rounded-xl text-xs font-semibold btn-accent-soft flex items-center justify-center gap-2 cursor-pointer disabled:opacity-60"
                  >
                    <Fingerprint size={16} />
                    Unlock with Windows Hello / Passkey
                  </button>
                </>
              )}
            </form>

            {bootstrap.config.recent_vaults.length > 1 && (
              <div className="pt-2 border-t" style={{ borderColor: "var(--border)" }}>
                <div
                  className="text-[10px] font-bold uppercase tracking-wider mb-2"
                  style={{ color: "var(--muted)" }}
                >
                  Recent Vaults
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {bootstrap.config.recent_vaults
                    .filter((p) => p !== bootstrap.vault_path)
                    .map((p) => {
                      const name = p.split(/[\\/]/).pop() ?? p;
                      return (
                        <button
                          key={p}
                          type="button"
                          onClick={() =>
                            api
                              .switchVaultPath(p)
                              .then(onBootstrapUpdated)
                              .catch((err) => onNotify(String(err), true))
                          }
                          className="text-[11px] font-medium px-2.5 py-1 rounded-lg btn-ghost cursor-pointer"
                          style={{ color: "var(--muted)" }}
                        >
                          {name}
                        </button>
                      );
                    })}
                </div>
              </div>
            )}
          </div>
        </div>

        {/* Bottom Security Footer */}
        <div className="text-center text-[11px]" style={{ color: "var(--muted)" }}>
          Zero-knowledge local encryption • Auto-lock 5m • Clipboard auto-clear 20s
        </div>
      </main>
    </div>
  );
}
