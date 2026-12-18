import { useState } from "react";
import { Eye, EyeOff, Fingerprint, FolderOpen, KeyRound, Lock, Moon, Plus, ShieldCheck, Sun } from "lucide-react";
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
    <div className="flex-1 flex min-h-0" style={{ background: "var(--canvas)" }}>
      {/* Left Brand Panel */}
      <aside
        className="hidden md:flex w-[42%] max-w-[440px] flex-col justify-between p-10 border-r"
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div>
          <div className="flex items-center gap-3.5">
            <MyPassLogo size={46} />
            <div>
              <div className="flex items-center gap-2">
                <h1 className="text-2xl font-bold tracking-tight">MyPass</h1>
                <span
                  className="text-[11px] font-semibold px-2 py-0.5 rounded-full"
                  style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                >
                  v{bootstrap.app_version}
                </span>
              </div>
              <p className="text-xs" style={{ color: "var(--muted)" }}>
                Local-First Password Wallet
              </p>
            </div>
          </div>

          <div className="mt-10 space-y-5">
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
                desc: "Secrets stay on your disk and wipe from RAM immediately on lock.",
              },
            ].map((item) => (
              <div key={item.title} className="flex items-start gap-3.5">
                <div
                  className="w-9 h-9 rounded-xl flex items-center justify-center shrink-0"
                  style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                >
                  <item.icon size={18} />
                </div>
                <div>
                  <div className="text-sm font-semibold">{item.title}</div>
                  <div className="text-xs mt-0.5 leading-relaxed" style={{ color: "var(--muted)" }}>
                    {item.desc}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="pt-6 border-t flex items-center justify-between text-xs" style={{ borderColor: "var(--border)", color: "var(--muted)" }}>
          <span>Built by {bootstrap.developer}</span>
          <button
            type="button"
            onClick={() => api.openExternalUrl(bootstrap.website_url)}
            className="font-semibold hover:underline cursor-pointer"
            style={{ color: "var(--accent)" }}
          >
            mypass.konx.cc
          </button>
        </div>
      </aside>

      {/* Right Auth Canvas */}
      <main className="flex-1 flex flex-col justify-between p-8 overflow-y-auto">
        <div className="flex justify-end">
          <button
            type="button"
            onClick={handleToggleDark}
            className="flex items-center gap-1.5 text-xs font-semibold px-3 py-1.5 rounded-lg border cursor-pointer transition-colors"
            style={{
              background: "var(--surface)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            {bootstrap.config.dark_mode ? <Sun size={14} /> : <Moon size={14} />}
            {bootstrap.config.dark_mode ? "Light" : "Dark"}
          </button>
        </div>

        <div className="w-full max-w-[400px] mx-auto my-auto py-6">
          <h2 className="text-3xl font-bold tracking-tight">
            {bootstrap.vault_exists ? "Welcome back" : "Create your vault"}
          </h2>
          <p className="text-sm mt-1.5" style={{ color: "var(--muted)" }}>
            {bootstrap.vault_exists
              ? "Enter your master password to decrypt and open your vault."
              : "Choose a strong master password to encrypt your new vault."}
          </p>

          {/* Active Vault Card */}
          <div
            className="mt-6 p-3.5 rounded-xl border"
            style={{ background: "var(--surface)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="text-[10px] font-bold tracking-wider uppercase" style={{ color: "var(--muted)" }}>
                Active Vault
              </span>
              <span
                className="text-[11px] font-semibold px-2 py-0.5 rounded-full"
                style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
              >
                {bootstrap.vault_name}
              </span>
            </div>
            <p className="text-[11px] font-mono truncate mt-1.5" style={{ color: "var(--muted)" }}>
              {bootstrap.vault_path}
            </p>
            <div className="flex gap-2 mt-3">
              <button
                type="button"
                onClick={() => handlePickVault(false)}
                className="flex items-center gap-1.5 text-xs font-semibold px-3 py-1.5 rounded-lg border cursor-pointer"
                style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
              >
                <FolderOpen size={13} /> Open Vault...
              </button>
              <button
                type="button"
                onClick={() => handlePickVault(true)}
                className="flex items-center gap-1.5 text-xs font-semibold px-3 py-1.5 rounded-lg border cursor-pointer"
                style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
              >
                <Plus size={13} /> New Vault...
              </button>
            </div>
          </div>

          {/* Unlock Form */}
          <form onSubmit={handleSubmit} className="mt-5 space-y-3.5">
            <div>
              <label className="block text-[11px] font-bold tracking-wider uppercase mb-1.5" style={{ color: "var(--muted)" }}>
                Master Password
              </label>
              <div className="flex gap-2">
                <input
                  type={showPw ? "text" : "password"}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Enter master password..."
                  autoFocus
                  className="flex-1 px-3.5 py-2.5 rounded-xl border text-sm outline-none transition-colors"
                  style={{
                    background: "var(--surface)",
                    borderColor: "var(--border)",
                    color: "var(--text)",
                  }}
                />
                <button
                  type="button"
                  onClick={() => setShowPw((s) => !s)}
                  className="px-3 rounded-xl border cursor-pointer"
                  style={{
                    background: "var(--surface)",
                    borderColor: "var(--border)",
                    color: "var(--muted)",
                  }}
                  title={showPw ? "Hide" : "Show"}
                >
                  {showPw ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            {!bootstrap.vault_exists && (
              <div>
                <label className="block text-[11px] font-bold tracking-wider uppercase mb-1.5" style={{ color: "var(--muted)" }}>
                  Confirm Master Password
                </label>
                <input
                  type={showPw ? "text" : "password"}
                  value={confirm}
                  onChange={(e) => setConfirm(e.target.value)}
                  placeholder="Re-enter master password..."
                  className="w-full px-3.5 py-2.5 rounded-xl border text-sm outline-none"
                  style={{
                    background: "var(--surface)",
                    borderColor: "var(--border)",
                    color: "var(--text)",
                  }}
                />
              </div>
            )}

            <button
              type="submit"
              disabled={busy}
              className="w-full py-3 rounded-xl text-sm font-semibold btn-primary cursor-pointer disabled:opacity-60"
            >
              {busy
                ? "Unlocking..."
                : bootstrap.vault_exists
                  ? "Unlock Vault"
                  : "Create & Encrypt Vault"}
            </button>

            {bootstrap.vault_exists && bootstrap.passkey_enrolled && (
              <button
                type="button"
                disabled={busy}
                onClick={handlePasskey}
                className="w-full py-2.5 rounded-xl text-sm font-semibold btn-accent-soft flex items-center justify-center gap-2 cursor-pointer disabled:opacity-60"
              >
                <Fingerprint size={17} />
                Unlock with Windows Hello / Passkey
              </button>
            )}
          </form>

          {bootstrap.config.recent_vaults.length > 1 && (
            <div className="mt-6">
              <div className="text-[10px] font-bold uppercase tracking-wider mb-2" style={{ color: "var(--muted)" }}>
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
                        className="text-xs px-2.5 py-1 rounded-lg border cursor-pointer"
                        style={{
                          background: "var(--surface)",
                          borderColor: "var(--border)",
                          color: "var(--muted)",
                        }}
                      >
                        {name}
                      </button>
                    );
                  })}
              </div>
            </div>
          )}
        </div>

        <div className="text-center text-[11px]" style={{ color: "var(--muted)" }}>
          Zero-knowledge local encryption • Auto-lock 5m • Clipboard auto-clear 20s
        </div>
      </main>
    </div>
  );
}
