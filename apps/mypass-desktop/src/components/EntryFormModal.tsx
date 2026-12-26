import { useState } from "react";
import { CreditCard, Eye, EyeOff, Plus, Sparkles, Trash2, X } from "lucide-react";
import { api } from "../api";
import type { Category, CustomFieldDto, EntryDto, VaultSnapshot } from "../types";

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
  const [cardholderName, setCardholderName] = useState(editing?.card?.cardholder_name ?? "");
  const [cardNumber, setCardNumber] = useState(editing?.card?.card_number ?? "");
  const [cardExpiry, setCardExpiry] = useState(editing?.card?.expiry ?? "");
  const [cardCvv, setCardCvv] = useState(editing?.card?.cvv ?? "");
  const [customFields, setCustomFields] = useState<CustomFieldDto[]>(
    editing?.custom_fields ? editing.custom_fields.map((f) => ({ ...f })) : []
  );
  const [showPw, setShowPw] = useState(false);
  const [busy, setBusy] = useState(false);

  const isNote = category === "Notes";
  const showCardSection = category === "Finance" || Boolean(editing?.card);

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

  const addCustomField = () => {
    setCustomFields((prev) => [...prev, { label: "", value: "", concealed: true }]);
  };

  const updateCustomField = (idx: number, patch: Partial<CustomFieldDto>) => {
    setCustomFields((prev) =>
      prev.map((item, i) => (i === idx ? { ...item, ...patch } : item))
    );
  };

  const removeCustomField = (idx: number) => {
    setCustomFields((prev) => prev.filter((_, i) => i !== idx));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) {
      onNotify("Title cannot be empty.", true);
      return;
    }
    setBusy(true);
    try {
      const hasCard =
        showCardSection &&
        Boolean(
          cardholderName.trim() || cardNumber.trim() || cardExpiry.trim() || cardCvv.trim()
        );
      const snap = await api.saveEntry({
        id: editing?.id ?? null,
        title: title.trim(),
        username: isNote ? "" : username.trim(),
        password: isNote ? "" : password,
        url: isNote ? null : url.trim() || null,
        notes: notes.trim() ? notes : null,
        totp_secret: isNote ? null : totpSecret.trim() || null,
        category,
        card: hasCard
          ? {
              cardholder_name: cardholderName.trim(),
              card_number: cardNumber.trim(),
              expiry: cardExpiry.trim(),
              cvv: cardCvv.trim(),
            }
          : null,
        custom_fields: customFields.filter((f) => f.label.trim().length > 0),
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
        className="w-full max-w-[560px] rounded-2xl border shadow-2xl overflow-hidden"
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
                : "Edit Entry"
              : isNote
                ? "New Secure Note"
                : "Add Entry"}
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

        <form onSubmit={handleSubmit} className="p-5 space-y-3.5 max-h-[80vh] overflow-y-auto">
          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                Title
              </label>
              <input
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={
                  isNote
                    ? "e.g. Wi-Fi Recovery Codes"
                    : category === "Finance"
                      ? "e.g. Visa Platinum, Bank Portal"
                      : "e.g. GitHub, Google"
                }
                autoFocus
                className="w-full px-3 py-2 rounded-xl border text-sm outline-none input-field"
              />
            </div>
            <div>
              <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
                Category
              </label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value as Category)}
                className="w-full px-3 py-2 rounded-xl border text-sm outline-none input-field"
              >
                {CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Dedicated Payment Card Details (Finance) */}
          {showCardSection && (
            <div
              className="p-3.5 rounded-xl border space-y-2.5"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            >
              <div className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--accent)" }}>
                <CreditCard size={13} /> Payment Card Details (Optional)
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                <input
                  type="text"
                  value={cardholderName}
                  onChange={(e) => setCardholderName(e.target.value)}
                  placeholder="Cardholder name"
                  className="px-3 py-2 rounded-xl text-xs outline-none input-field"
                />
                <input
                  type="text"
                  value={cardNumber}
                  onChange={(e) => setCardNumber(e.target.value)}
                  placeholder="Card number (4242 4242 ...)"
                  className="px-3 py-2 rounded-xl text-xs font-mono outline-none input-field"
                />
                <input
                  type="text"
                  value={cardExpiry}
                  onChange={(e) => setCardExpiry(e.target.value)}
                  placeholder="Expiry (MM/YY)"
                  className="px-3 py-2 rounded-xl text-xs font-mono outline-none input-field"
                />
                <input
                  type="password"
                  value={cardCvv}
                  onChange={(e) => setCardCvv(e.target.value)}
                  placeholder="CVV / Security Code"
                  className="px-3 py-2 rounded-xl text-xs font-mono outline-none input-field"
                />
              </div>
            </div>
          )}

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
                  className="w-full px-3 py-2 rounded-xl text-sm outline-none input-field"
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
                    className="flex-1 px-3 py-2 rounded-xl text-sm font-mono outline-none input-field"
                  />
                  <button
                    type="button"
                    onClick={() => setShowPw((s) => !s)}
                    className="px-2.5 rounded-xl btn-ghost cursor-pointer"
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
                    className="w-full px-3 py-2 rounded-xl text-sm outline-none input-field"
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
                    className="w-full px-3 py-2 rounded-xl text-sm font-mono outline-none input-field"
                  />
                </div>
              </div>
            </>
          )}

          {/* Custom Encrypted Fields */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <label className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                Custom Fields ({customFields.length})
              </label>
              <button
                type="button"
                onClick={addCustomField}
                className="text-[11px] font-semibold flex items-center gap-1 cursor-pointer hover:underline"
                style={{ color: "var(--accent)" }}
              >
                <Plus size={12} /> Add Custom Field
              </button>
            </div>
            {customFields.map((field, idx) => (
              <div key={idx} className="flex items-center gap-1.5">
                <input
                  type="text"
                  value={field.label}
                  onChange={(e) => updateCustomField(idx, { label: e.target.value })}
                  placeholder="Label (e.g. PIN)"
                  className="w-[36%] px-2.5 py-1.5 rounded-lg text-xs outline-none input-field"
                />
                <input
                  type={field.concealed ? "password" : "text"}
                  value={field.value}
                  onChange={(e) => updateCustomField(idx, { value: e.target.value })}
                  placeholder="Value"
                  className="flex-1 px-2.5 py-1.5 rounded-lg text-xs font-mono outline-none input-field"
                />
                <button
                  type="button"
                  onClick={() => updateCustomField(idx, { concealed: !field.concealed })}
                  className="p-1.5 rounded-lg btn-ghost cursor-pointer shrink-0"
                  title={field.concealed ? "Concealed (click to make visible)" : "Visible (click to conceal)"}
                >
                  {field.concealed ? <EyeOff size={13} /> : <Eye size={13} />}
                </button>
                <button
                  type="button"
                  onClick={() => removeCustomField(idx)}
                  className="p-1.5 rounded-lg text-red-500 hover:bg-red-500/10 cursor-pointer shrink-0"
                  title="Remove field"
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))}
          </div>

          <div>
            <label className="block text-[10px] font-bold uppercase tracking-wider mb-1" style={{ color: "var(--muted)" }}>
              {isNote ? "Secure Note Content" : "Notes"}
            </label>
            <textarea
              rows={isNote ? 6 : 3}
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder={isNote ? "Write encrypted notes, recovery codes, license keys..." : "Optional notes..."}
              className="w-full px-3 py-2 rounded-xl text-sm outline-none resize-y input-field"
            />
          </div>

          <div className="flex justify-end gap-2 pt-2 border-t" style={{ borderColor: "var(--border)" }}>
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 rounded-xl text-xs font-semibold btn-ghost cursor-pointer"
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
