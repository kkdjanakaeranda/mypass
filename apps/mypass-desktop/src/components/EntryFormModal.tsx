import { useState } from "react";
import { Eye, EyeOff, Sparkles, X } from "lucide-react";
import { api } from "../api";
import type { Category, EntryDto, VaultSnapshot } from "../types";

interface EntryFormModalProps {
  editing: EntryDto | null;
  defaultCategory: Category;
  onClose: () => void;
  onSaved: (snap: VaultSnapshot) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

const CATEGORIES: Category[] = ["Login", "Finance", "Work", "Personal", "Notes"];

export function EntryFormModal({
  editing,
  defaultCategory,
  onClose,
  onSaved,
  onNotify,
}: EntryFormModalProps) {
  const [title, setTitle] = useState(editing?.title ?? "");
  const [category, setCategory] = useState<Category>(
    (editing?.category as Category) ?? defaultCategory
  );
  const [username, setUsername] = useState(editing?.username ?? "");
  const [password, setPassword] = useState(editing?.password ?? "");
  const [url, setUrl] = useState(editing?.url ?? "");
  const [totpSecret, setTotpSecret] = useState(editing?.totp_secret ?? "");
  const [notes, setNotes] = useState(editing?.notes ?? "");
  const [showPw, setShowPw] = useState(false);
  const [busy, setBusy] = useState(false);

  const isNote = category === "Notes";

  const handleGenerate = async () => {
    try {
      const res = await api.generatePassword({
        length: 20,
        uppercase: true,
        lowercase: true,
        digits: true,
        symbols: true,
        exclude_ambiguous: true,
      });
      setPassword(res.password);
      setShowPw(true);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) {
      onNotify("Title cannot be empty.", true);
      return;
    }
    setBusy(true);
    try {
      const snap = await api.saveEntry({
        id: editing?.id ?? null,
        title: title.trim(),
        username: isNote ? "" : username.trim(),
        password: isNote ? "" : password,
        url: isNote ? null : url.trim() || null,
        notes: notes.trim() ? notes : null,
        totp_secret: isNote ? null : totpSecret.trim() || null,
        category,
      });
      onSaved(snap);
      onNotify(editing ? "Entry updated and encrypted." : "Entry saved and encrypted.");
    } catch (err) {
      onNotify(String(err), true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/45 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div
        className="w-full max-w-[520px] rounded-2xl border shadow-2xl overflow-hidden"
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div
          className="px-5 py-4 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border)" }}
        >
          <h3 className="text-base font-bold">
            {editing
              ? isNote
                ? "Edit Secure Note"
                : "Edit Credential"
              : isNote
                ? "New Secure Note"
                : "Add Credential"}
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-black/5 dark:hover:bg-white/10 cursor-pointer"
            style={{ color: "var(--muted)" }}
          >
            <X size={16} />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-5 space-y-3.5 max-h-[78vh] overflow-y-auto">
          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                Title
              </label>
              <input
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={isNote ? "e.g. Wi-Fi Recovery Codes" : "e.g. GitHub, Facebook"}
                autoFocus
                className="w-full px-3 py-2 rounded-xl border text-sm outline-none"
                style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
              />
            </div>
            <div>
              <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                Category
              </label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value as Category)}
                className="w-full px-3 py-2 rounded-xl border text-sm outline-none"
                style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
              >
                {CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {!isNote && (
            <>
              <div>
                <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                  Username / Email
                </label>
                <input
                  type="text"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="you@example.com"
                  className="w-full px-3 py-2 rounded-xl border text-sm outline-none"
                  style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                />
              </div>

              <div>
                <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                  Password
                </label>
                <div className="flex gap-2">
                  <input
                    type={showPw ? "text" : "password"}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="Enter or generate strong password"
                    className="flex-1 px-3 py-2 rounded-xl border text-sm font-mono outline-none"
                    style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                  />
                  <button
                    type="button"
                    onClick={() => setShowPw((s) => !s)}
                    className="px-2.5 rounded-xl border cursor-pointer"
                    style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                    title={showPw ? "Hide" : "Show"}
                  >
                    {showPw ? <EyeOff size={15} /> : <Eye size={15} />}
                  </button>
                  <button
                    type="button"
                    onClick={handleGenerate}
                    className="px-3 rounded-xl text-xs font-semibold btn-accent-soft flex items-center gap-1 cursor-pointer"
                  >
                    <Sparkles size={13} /> Generate
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                    Website URL
                  </label>
                  <input
                    type="text"
                    value={url}
                    onChange={(e) => setUrl(e.target.value)}
                    placeholder="https://example.com"
                    className="w-full px-3 py-2 rounded-xl border text-sm outline-none"
                    style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                    2FA TOTP Secret (Base32)
                  </label>
                  <input
                    type="text"
                    value={totpSecret}
                    onChange={(e) => setTotpSecret(e.target.value)}
                    placeholder="Optional JBSWY3DPEHPK3PXP"
                    className="w-full px-3 py-2 rounded-xl border text-sm font-mono outline-none"
                    style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                  />
                </div>
              </div>
            </>
          )}

          <div>
            <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
              {isNote ? "Secure Note Content" : "Notes"}
            </label>
            <textarea
              rows={isNote ? 7 : 3}
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder={isNote ? "Write encrypted notes, recovery codes, license keys..." : "Optional notes..."}
              className="w-full px-3 py-2 rounded-xl border text-sm outline-none resize-y"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            />
          </div>

          <div className="flex justify-end gap-2 pt-2 border-t" style={{ borderColor: "var(--border)" }}>
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 rounded-xl text-xs font-semibold border cursor-pointer"
              style={{ borderColor: "var(--border)" }}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={busy}
              className="px-5 py-2 rounded-xl text-xs font-semibold btn-primary cursor-pointer disabled:opacity-60"
            >
              {busy ? "Encrypting..." : editing ? "Save Changes" : "Save to Vault"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
