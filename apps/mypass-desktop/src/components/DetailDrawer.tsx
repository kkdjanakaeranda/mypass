import { useEffect, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  CreditCard,
  Edit3,
  ExternalLink,
  Eye,
  EyeOff,
  History,
  Shield,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../api";
import { detectBrand, formatDateTime } from "../brands";
import type { EntryDto, TotpDto, VaultSnapshot } from "../types";

interface DetailDrawerProps {
  entry: EntryDto;
  onClose: () => void;
  onEdit: (entry: EntryDto) => void;
  onSnapshot: (snap: VaultSnapshot) => void;
  onCopy: (label: string, value: string, isSecret: boolean, entryId: string) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

export function DetailDrawer({
  entry,
  onClose,
  onEdit,
  onSnapshot,
  onCopy,
  onNotify,
}: DetailDrawerProps) {
  const [showPw, setShowPw] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [totp, setTotp] = useState<TotpDto | null>(null);
  const [showHistory, setShowHistory] = useState(false);
  const [revealedHistoryIdx, setRevealedHistoryIdx] = useState<number | null>(null);
  const [showCardNumber, setShowCardNumber] = useState(false);
  const [showCvv, setShowCvv] = useState(false);
  const [revealedCustomIdx, setRevealedCustomIdx] = useState<number | null>(null);

  useEffect(() => {
    setShowPw(false);
    setConfirmDelete(false);
    setTotp(null);
    setShowHistory(false);
    setRevealedHistoryIdx(null);
    setShowCardNumber(false);
    setShowCvv(false);
    setRevealedCustomIdx(null);
  }, [entry.id]);

  useEffect(() => {
    if (!entry.has_totp) return;
    let active = true;
    const poll = () => {
      api
        .getEntryTotp(entry.id)
        .then((t) => {
          if (active) setTotp(t);
        })
        .catch(() => {});
    };
    poll();
    const timer = setInterval(poll, 1000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [entry.id, entry.has_totp]);

  const brand = detectBrand(entry.title, entry.url);
  const isPureNote = entry.category === "Notes" && !entry.username && !entry.password;

  const triggerCopy = (label: string, value: string, isSecret: boolean) => {
    onCopy(label, value, isSecret, entry.id);
    setCopiedField(label);
    setTimeout(() => setCopiedField((prev) => (prev === label ? null : prev)), 1800);
  };

  const handleToggleReveal = () => {
    const next = !showPw;
    setShowPw(next);
    if (next) {
      api.markEntryUsed(entry.id).then(onSnapshot).catch(() => {});
    }
  };

  const handleFavorite = async () => {
    try {
      const snap = await api.toggleFavorite(entry.id);
      onSnapshot(snap);
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const handleTrash = async () => {
    try {
      const snap = await api.moveToTrash(entry.id);
      onSnapshot(snap);
      onClose();
      onNotify("Moved to Recycle Bin (auto-deletes in 30 days).");
    } catch (err) {
      onNotify(String(err), true);
    }
  };

  const strengthColor =
    entry.strength === "Strong"
      ? "#10b981"
      : entry.strength === "Good"
        ? "#3b82f6"
        : entry.strength === "Fair"
          ? "#f59e0b"
          : "#ef4444";

  return (
    <>
      {/* Backdrop for compact/medium windows when drawer overlays content */}
      <div
        onClick={onClose}
        className="fixed inset-0 bg-black/30 backdrop-blur-[1px] z-20 lg:hidden"
      />
      <aside
        className="drawer-enter fixed lg:static top-9 lg:top-0 bottom-0 right-0 z-30 w-[min(376px,92vw)] lg:w-[348px] xl:w-[376px] shrink-0 border-l flex flex-col h-[calc(100vh-2.25rem)] lg:h-full overflow-hidden shadow-2xl lg:shadow-none"
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
      >
      {/* Header */}
      <div className="p-5 border-b" style={{ borderColor: "var(--border)" }}>
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div
              className="w-11 h-11 rounded-xl flex items-center justify-center text-white font-bold text-base shrink-0"
              style={{ background: brand?.color ?? "var(--accent)" }}
            >
              {brand?.label ?? entry.title.charAt(0).toUpperCase()}
            </div>
            <div className="min-w-0">
              <h3 className="text-base font-bold truncate">{entry.title}</h3>
              <span
                className="inline-block text-[10px] font-semibold px-2 py-0.5 rounded-full mt-0.5"
                style={{ background: "var(--surface-alt)", color: "var(--muted)" }}
              >
                {entry.category}
              </span>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-black/5 dark:hover:bg-white/10 cursor-pointer"
            style={{ color: "var(--muted)" }}
          >
            <X size={16} />
          </button>
        </div>

        <div className="flex gap-2 mt-4">
          <button
            type="button"
            onClick={handleFavorite}
            className="flex-1 flex items-center justify-center gap-1.5 text-xs font-semibold py-2 rounded-lg border cursor-pointer"
            style={{
              background: entry.favorite ? "var(--accent-soft)" : "var(--surface-alt)",
              borderColor: entry.favorite ? "var(--accent-border)" : "var(--border)",
              color: entry.favorite ? "var(--accent)" : "var(--text)",
            }}
          >
            <Star size={13} fill={entry.favorite ? "currentColor" : "none"} />
            {entry.favorite ? "Favorited" : "Favorite"}
          </button>
          <button
            type="button"
            onClick={() => onEdit(entry)}
            className="flex-1 flex items-center justify-center gap-1.5 text-xs font-semibold py-2 rounded-lg border cursor-pointer"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <Edit3 size={13} /> Edit
          </button>
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-5 space-y-3">
        {!isPureNote && (
          <>
            {/* Username */}
            <div
              className="p-3.5 rounded-xl border flex items-center justify-between gap-2"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            >
              <div className="min-w-0">
                <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Username
                </div>
                <div className="text-sm font-medium truncate mt-0.5 select-text">
                  {entry.username || "—"}
                </div>
              </div>
              {entry.username && (
                <button
                  type="button"
                  onClick={() => triggerCopy("Username", entry.username, false)}
                  className="px-2.5 py-1.5 rounded-lg text-xs font-semibold border flex items-center gap-1 cursor-pointer shrink-0"
                  style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                >
                  {copiedField === "Username" ? <Check size={13} /> : <Copy size={13} />}
                  {copiedField === "Username" ? "Copied" : "Copy"}
                </button>
              )}
            </div>

            {/* Password */}
            <div
              className="p-3.5 rounded-xl border"
              style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                    Password
                  </span>
                  <span
                    className="text-[10px] font-bold px-2 py-0.5 rounded-full"
                    style={{ background: `${strengthColor}22`, color: strengthColor }}
                  >
                    {entry.strength}
                  </span>
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={handleToggleReveal}
                    className="px-2 py-1 rounded-lg text-xs font-semibold border flex items-center gap-1 cursor-pointer"
                    style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                  >
                    {showPw ? <EyeOff size={13} /> : <Eye size={13} />}
                    {showPw ? "Hide" : "Show"}
                  </button>
                  <button
                    type="button"
                    onClick={() => triggerCopy("Password", entry.password, true)}
                    className="px-2.5 py-1 rounded-lg text-xs font-semibold btn-primary flex items-center gap-1 cursor-pointer"
                  >
                    {copiedField === "Password" ? <Check size={13} /> : <Copy size={13} />}
                    {copiedField === "Password" ? "Copied" : "Copy"}
                  </button>
                </div>
              </div>
              <div className="mt-2 font-mono text-sm break-all select-text">
                {showPw ? entry.password : "••••••••••••••"}
              </div>
            </div>
          </>
        )}

        {/* Live 2FA TOTP */}
        {entry.has_totp && totp && (
          <div
            className="p-3.5 rounded-xl border"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  <Shield size={11} /> 2FA Authenticator Code
                </div>
                <div className="text-xl font-mono font-bold tracking-widest mt-1" style={{ color: "var(--accent)" }}>
                  {totp.code.slice(0, 3)} {totp.code.slice(3)}
                </div>
              </div>
              <div className="flex items-center gap-2">
                <span className="text-xs font-mono font-semibold" style={{ color: "var(--muted)" }}>
                  {totp.remaining_seconds}s
                </span>
                <button
                  type="button"
                  onClick={() => triggerCopy("2FA Code", totp.code, true)}
                  className="px-2.5 py-1.5 rounded-lg text-xs font-semibold border flex items-center gap-1 cursor-pointer"
                  style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                >
                  {copiedField === "2FA Code" ? <Check size={13} /> : <Copy size={13} />}
                  Copy
                </button>
              </div>
            </div>
            <div className="w-full h-1.5 rounded-full mt-2.5 overflow-hidden" style={{ background: "var(--border)" }}>
              <div
                className="h-full rounded-full transition-all duration-500"
                style={{
                  width: `${(totp.remaining_seconds / 30) * 100}%`,
                  background: totp.remaining_seconds <= 5 ? "#ef4444" : "var(--accent)",
                }}
              />
            </div>
          </div>
        )}

        {/* Payment Card Details */}
        {entry.card && (
          <div
            className="p-3.5 rounded-xl border space-y-2.5"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--accent)" }}>
              <CreditCard size={12} /> Payment Card
            </div>

            {entry.card.cardholder_name && (
              <div>
                <div className="text-[10px] uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Cardholder
                </div>
                <div className="text-xs font-semibold mt-0.5 select-text">
                  {entry.card.cardholder_name}
                </div>
              </div>
            )}

            {entry.card.card_number && (
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-[10px] uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                    Card Number
                  </div>
                  <div className="font-mono text-sm font-semibold mt-0.5 select-text truncate">
                    {showCardNumber
                      ? entry.card.card_number
                      : `•••• •••• •••• ${entry.card.card_number.replace(/\s+/g, "").slice(-4)}`}
                  </div>
                </div>
                <div className="flex items-center gap-1 shrink-0">
                  <button
                    type="button"
                    onClick={() => setShowCardNumber((s) => !s)}
                    className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                    title={showCardNumber ? "Hide" : "Show"}
                  >
                    {showCardNumber ? <EyeOff size={12} /> : <Eye size={12} />}
                  </button>
                  <button
                    type="button"
                    onClick={() => triggerCopy("Card Number", entry.card?.card_number ?? "", true)}
                    className="px-2 py-1 rounded-lg text-[10px] font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                  >
                    {copiedField === "Card Number" ? <Check size={11} /> : <Copy size={11} />}
                    {copiedField === "Card Number" ? "Copied" : "Copy"}
                  </button>
                </div>
              </div>
            )}

            <div className="flex items-center justify-between gap-3 pt-1 border-t" style={{ borderColor: "var(--border)" }}>
              {entry.card.expiry && (
                <div>
                  <div className="text-[10px] uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                    Expiry
                  </div>
                  <div className="font-mono text-xs font-semibold mt-0.5 select-text">
                    {entry.card.expiry}
                  </div>
                </div>
              )}

              {entry.card.cvv && (
                <div className="flex items-center gap-2">
                  <div>
                    <div className="text-[10px] uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                      CVV
                    </div>
                    <div className="font-mono text-xs font-semibold mt-0.5 select-text">
                      {showCvv ? entry.card.cvv : "•••"}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => setShowCvv((s) => !s)}
                    className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                    title={showCvv ? "Hide CVV" : "Show CVV"}
                  >
                    {showCvv ? <EyeOff size={12} /> : <Eye size={12} />}
                  </button>
                  <button
                    type="button"
                    onClick={() => triggerCopy("CVV", entry.card?.cvv ?? "", true)}
                    className="px-2 py-1 rounded-lg text-[10px] font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                  >
                    {copiedField === "CVV" ? <Check size={11} /> : <Copy size={11} />}
                    Copy
                  </button>
                </div>
              )}
            </div>
          </div>
        )}

        {/* Custom Encrypted Fields */}
        {entry.custom_fields && entry.custom_fields.length > 0 && (
          <div className="space-y-2">
            {entry.custom_fields.map((field, idx) => {
              const hidden = field.concealed && revealedCustomIdx !== idx;
              const copyKey = `Custom-${idx}`;
              return (
                <div
                  key={`${field.label}-${idx}`}
                  className="p-3 rounded-xl border flex items-center justify-between gap-2"
                  style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                >
                  <div className="min-w-0">
                    <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                      {field.label}
                    </div>
                    <div className="font-mono text-xs font-medium truncate mt-0.5 select-text">
                      {hidden ? "••••••••••" : field.value || "—"}
                    </div>
                  </div>
                  <div className="flex items-center gap-1 shrink-0">
                    {field.concealed && (
                      <button
                        type="button"
                        onClick={() => setRevealedCustomIdx(revealedCustomIdx === idx ? null : idx)}
                        className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                        title={hidden ? "Show" : "Hide"}
                      >
                        {hidden ? <Eye size={12} /> : <EyeOff size={12} />}
                      </button>
                    )}
                    {field.value && (
                      <button
                        type="button"
                        onClick={() => triggerCopy(copyKey, field.value, field.concealed)}
                        className="px-2 py-1 rounded-lg text-[10px] font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                      >
                        {copiedField === copyKey ? <Check size={11} /> : <Copy size={11} />}
                        {copiedField === copyKey ? "Copied" : "Copy"}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {/* Website URL */}
        {entry.url && (
          <div
            className="p-3.5 rounded-xl border flex items-center justify-between gap-2"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <div className="min-w-0">
              <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                Website
              </div>
              <div className="text-xs truncate mt-0.5 select-text">{entry.url}</div>
            </div>
            <div className="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onClick={() => triggerCopy("URL", entry.url ?? "", false)}
                className="p-1.5 rounded-lg border cursor-pointer"
                style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                title="Copy URL"
              >
                <Copy size={13} />
              </button>
              <button
                type="button"
                onClick={() => api.openExternalUrl(entry.url ?? "")}
                className="p-1.5 rounded-lg border cursor-pointer"
                style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                title="Open in Browser"
              >
                <ExternalLink size={13} />
              </button>
            </div>
          </div>
        )}

        {/* Notes */}
        {entry.notes && (
          <div
            className="p-3.5 rounded-xl border"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center justify-between mb-2">
              <span className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                {isPureNote ? "Secure Note" : "Notes"}
              </span>
              <button
                type="button"
                onClick={() => triggerCopy("Notes", entry.notes ?? "", true)}
                className="px-2 py-1 rounded-lg text-xs font-semibold border flex items-center gap-1 cursor-pointer"
                style={{ background: "var(--surface)", borderColor: "var(--border)" }}
              >
                {copiedField === "Notes" ? <Check size={12} /> : <Copy size={12} />}
                Copy
              </button>
            </div>
            <pre className="text-xs whitespace-pre-wrap font-sans leading-relaxed select-text">
              {entry.notes}
            </pre>
          </div>
        )}

        {/* Collapsible Password History */}
        {entry.password_history && entry.password_history.length > 0 && (
          <div
            className="rounded-xl border overflow-hidden"
            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
          >
            <button
              type="button"
              onClick={() => setShowHistory((s) => !s)}
              className="w-full px-3.5 py-2.5 flex items-center justify-between text-left cursor-pointer hover:bg-black/[0.02] dark:hover:bg-white/[0.03]"
            >
              <span
                className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider"
                style={{ color: "var(--muted)" }}
              >
                <History size={12} />
                Password History ({entry.password_history.length})
              </span>
              {showHistory ? (
                <ChevronUp size={14} style={{ color: "var(--muted)" }} />
              ) : (
                <ChevronDown size={14} style={{ color: "var(--muted)" }} />
              )}
            </button>

            {showHistory && (
              <div className="px-3.5 pb-3 space-y-2 border-t pt-2.5" style={{ borderColor: "var(--border)" }}>
                {entry.password_history.map((item, idx) => {
                  const revealed = revealedHistoryIdx === idx;
                  const copyKey = `History-${idx}`;
                  return (
                    <div
                      key={`${item.changed_at}-${idx}`}
                      className="p-2.5 rounded-lg border flex items-center justify-between gap-2"
                      style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                    >
                      <div className="min-w-0">
                        <div className="font-mono text-xs truncate select-text">
                          {revealed ? item.password : "••••••••••••"}
                        </div>
                        <div className="text-[10px] mt-0.5" style={{ color: "var(--muted)" }}>
                          Replaced {formatDateTime(item.changed_at)}
                        </div>
                      </div>
                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          onClick={() => setRevealedHistoryIdx(revealed ? null : idx)}
                          className="p-1.5 rounded-lg btn-ghost cursor-pointer"
                          title={revealed ? "Hide" : "Show"}
                        >
                          {revealed ? <EyeOff size={12} /> : <Eye size={12} />}
                        </button>
                        <button
                          type="button"
                          onClick={() => triggerCopy(copyKey, item.password, true)}
                          className="px-2 py-1 rounded-lg text-[10px] font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                        >
                          {copiedField === copyKey ? <Check size={11} /> : <Copy size={11} />}
                          {copiedField === copyKey ? "Copied" : "Copy"}
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* Timestamps */}
        <div className="pt-2 text-[11px] space-y-1" style={{ color: "var(--muted)" }}>
          <div>
            Last used: {entry.last_used_at ? formatDateTime(entry.last_used_at) : "Never"}
          </div>
          <div>Updated: {formatDateTime(entry.updated_at)}</div>
        </div>
      </div>

      {/* Footer Delete */}
      <div className="p-4 border-t" style={{ borderColor: "var(--border)" }}>
        {confirmDelete ? (
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium text-red-500">Move to 30-day Recycle Bin?</span>
            <div className="flex gap-1.5">
              <button
                type="button"
                onClick={() => setConfirmDelete(false)}
                className="px-3 py-1.5 rounded-lg text-xs font-semibold border cursor-pointer"
                style={{ borderColor: "var(--border)" }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={handleTrash}
                className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-red-500 text-white hover:bg-red-600 cursor-pointer"
              >
                Move to Trash
              </button>
            </div>
          </div>
        ) : (
          <button
            type="button"
            onClick={() => setConfirmDelete(true)}
            className="w-full py-2 rounded-xl text-xs font-semibold text-red-500 border border-red-500/25 hover:bg-red-500/10 flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
          >
            <Trash2 size={14} /> Move to Recycle Bin
          </button>
        )}
      </div>
      </aside>
    </>
  );
}
