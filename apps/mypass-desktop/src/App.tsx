import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Briefcase,
  Check,
  Copy,
  CreditCard,
  Download,
  FileText,
  FolderOpen,
  Globe,
  KeyRound,
  LayoutGrid,
  Lock,
  Moon,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Settings,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Star,
  Sun,
  Trash2,
  User,
  X,
} from "lucide-react";
import { api } from "./api";
import { detectBrand, displayDomain, formatDate, groupEntriesBySite } from "./brands";
import { DetailDrawer } from "./components/DetailDrawer";
import { EntryFormModal } from "./components/EntryFormModal";
import { LockScreen } from "./components/LockScreen";
import { MyPassLogo } from "./components/MyPassLogo";
import { SettingsView } from "./components/SettingsView";
import { Titlebar } from "./components/Titlebar";
import { checkVaultBreaches } from "./breachCheck";
import { checkLatestRelease, type UpdateInfo } from "./updater";
import type {
  BootstrapState,
  Category,
  EntryDto,
  GeneratedPasswordDto,
  GeneratorInput,
  SidebarTab,
  SortOrder,
  VaultSnapshot,
} from "./types";

const AUTO_LOCK_SECONDS = 300;
const CLIPBOARD_CLEAR_SECONDS = 20;

export default function App() {
  const [bootstrap, setBootstrap] = useState<BootstrapState | null>(null);
  const [snapshot, setSnapshot] = useState<VaultSnapshot | null>(null);
  const [tab, setTab] = useState<SidebarTab>("dashboard");
  const [search, setSearch] = useState("");
  const [sortOrder, setSortOrder] = useState<SortOrder>("alpha");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [formModal, setFormModal] = useState<{ open: boolean; editing: EntryDto | null; defaultCategory: Category }>({
    open: false,
    editing: null,
    defaultCategory: "Login",
  });
  const [toast, setToast] = useState<{ msg: string; isError: boolean } | null>(null);
  const [idleSeconds, setIdleSeconds] = useState(0);
  const [clipboardTimer, setClipboardTimer] = useState(0);
  const [showExtGuide, setShowExtGuide] = useState(false);
  const [guideExtId, setGuideExtId] = useState("");
  const [confirmEmptyTrash, setConfirmEmptyTrash] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [breachResults, setBreachResults] = useState<Record<string, number> | null>(null);
  const [breachScanning, setBreachScanning] = useState(false);
  const [breachProgress, setBreachProgress] = useState<{ checked: number; total: number } | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  // Generator state
  const [genCfg, setGenCfg] = useState<GeneratorInput>({
    length: 20,
    uppercase: true,
    lowercase: true,
    digits: true,
    symbols: true,
    exclude_ambiguous: true,
  });
  const [genResult, setGenResult] = useState<GeneratedPasswordDto | null>(null);

  const notify = useCallback((msg: string, isError = false) => {
    setToast({ msg, isError });
  }, []);

  // Auto-hide toast after 4s
  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 4000);
    return () => clearTimeout(t);
  }, [toast]);

  // Initial load + non-blocking GitHub release update check
  useEffect(() => {
    api
      .getBootstrap()
      .then((b) => {
        setBootstrap(b);
        if (b.unlocked) {
          api.getSnapshot().then(setSnapshot).catch(() => {});
        }
        checkLatestRelease(b.app_version)
          .then((info) => {
            if (info) setUpdateInfo(info);
          })
          .catch(() => {});
      })
      .catch((err) => notify(String(err), true));
  }, [notify]);

  // Listen for "Lock Vault" and "quick-focus" (Ctrl+Shift+M / single-instance) from Tauri
  useEffect(() => {
    let unlistenLock: (() => void) | null = null;
    let unlistenFocus: (() => void) | null = null;
    listen("vault-locked", () => {
      setSnapshot(null);
      setSelectedId(null);
      setBreachResults(null);
      setIdleSeconds(0);
      api.getBootstrap().then(setBootstrap).catch(() => {});
    })
      .then((fn) => {
        unlistenLock = fn;
      })
      .catch(() => {});
    listen("quick-focus", () => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    })
      .then((fn) => {
        unlistenFocus = fn;
      })
      .catch(() => {});
    return () => {
      if (unlistenLock) unlistenLock();
      if (unlistenFocus) unlistenFocus();
    };
  }, []);

  // Sync CSS theme variables to <html>
  useEffect(() => {
    if (!bootstrap) return;
    document.documentElement.setAttribute("data-accent", bootstrap.config.accent);
    document.documentElement.setAttribute("data-dark", bootstrap.config.dark_mode ? "true" : "false");
  }, [bootstrap]);

  // Auto-lock & clipboard auto-clear 1s tick (only when unlocked)
  const handleLock = useCallback(async () => {
    try {
      const b = await api.lockVault();
      setSnapshot(null);
      setSelectedId(null);
      setBreachResults(null);
      setBootstrap(b);
      setIdleSeconds(0);
    } catch (err) {
      notify(String(err), true);
    }
  }, [notify]);

  useEffect(() => {
    if (!snapshot) return;
    const resetIdle = () => setIdleSeconds(0);
    window.addEventListener("mousemove", resetIdle);
    window.addEventListener("keydown", resetIdle);
    window.addEventListener("mousedown", resetIdle);
    return () => {
      window.removeEventListener("mousemove", resetIdle);
      window.removeEventListener("keydown", resetIdle);
      window.removeEventListener("mousedown", resetIdle);
    };
  }, [snapshot]);

  useEffect(() => {
    if (!snapshot) return;
    const interval = setInterval(() => {
      setIdleSeconds((prev) => {
        if (prev + 1 >= AUTO_LOCK_SECONDS) {
          void handleLock();
          notify("Vault auto-locked due to inactivity.");
          return 0;
        }
        return prev + 1;
      });
      setClipboardTimer((prev) => {
        if (prev === 1) {
          void api.clearClipboardIfMatches().then((cleared) => {
            if (cleared) notify("Clipboard cleared.");
          });
          return 0;
        }
        return prev > 1 ? prev - 1 : 0;
      });
    }, 1000);
    return () => clearInterval(interval);
  }, [snapshot, handleLock, notify]);

  // Keyboard shortcuts when unlocked: Ctrl+K (search), Ctrl+N (new), Ctrl+L (lock), Esc (close)
  useEffect(() => {
    if (!snapshot) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT";

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
      } else if (e.key === "/" && !inInput) {
        e.preventDefault();
        searchInputRef.current?.focus();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
        e.preventDefault();
        setFormModal({
          open: true,
          editing: null,
          defaultCategory: tab === "Notes" ? "Notes" : "Login",
        });
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        void handleLock();
      } else if (e.key === "Escape") {
        if (formModal.open) {
          setFormModal({ open: false, editing: null, defaultCategory: "Login" });
        } else if (selectedId) {
          setSelectedId(null);
        } else if (search) {
          setSearch("");
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [snapshot, tab, handleLock, formModal.open, selectedId, search]);

  // Refresh generator when entering generator tab or changing config
  useEffect(() => {
    if (tab !== "generator") return;
    api.generatePassword(genCfg).then(setGenResult).catch(() => {});
  }, [tab, genCfg]);

  const handleUnlocked = (snap: VaultSnapshot) => {
    setSnapshot(snap);
    setBootstrap(snap.bootstrap);
    setIdleSeconds(0);
    setTab("dashboard");
    setShowExtGuide(
      !snap.bootstrap.bridge_status.configured && !snap.bootstrap.config.dismiss_extension_guide
    );
  };

  const handleSnapshot = (snap: VaultSnapshot) => {
    setSnapshot(snap);
    setBootstrap(snap.bootstrap);
  };

  const handleCopy = async (label: string, value: string, isSecret: boolean, entryId?: string) => {
    try {
      const updated = await api.copyToClipboard(value, isSecret, entryId);
      if (updated) handleSnapshot(updated);
      if (isSecret) {
        setClipboardTimer(CLIPBOARD_CLEAR_SECONDS);
        notify(`${label} copied — clipboard clears in ${CLIPBOARD_CLEAR_SECONDS}s.`);
      } else {
        notify(`${label} copied to clipboard.`);
      }
    } catch (err) {
      notify(String(err), true);
    }
  };

  const handleReload = async () => {
    try {
      const snap = await api.reloadVault();
      handleSnapshot(snap);
      if (selectedId && !snap.entries.some((e) => e.id === selectedId)) {
        setSelectedId(null);
      }
      notify("Vault refreshed from disk.");
    } catch (err) {
      notify(String(err), true);
    }
  };

  const handleToggleDark = async () => {
    if (!bootstrap) return;
    try {
      const next = await api.updatePreferences({ dark_mode: !bootstrap.config.dark_mode });
      setBootstrap(next);
    } catch (err) {
      notify(String(err), true);
    }
  };

  const handleCheckBreaches = async () => {
    if (!snapshot || breachScanning) return;
    setBreachScanning(true);
    setBreachProgress(null);
    try {
      const results = await checkVaultBreaches(snapshot.entries, (checked, total) => {
        setBreachProgress({ checked, total });
      });
      setBreachResults(results);
      const count = Object.keys(results).length;
      if (count > 0) {
        notify(`Found ${count} password(s) exposed in known data breaches!`, true);
      } else {
        notify("Great news — 0 passwords found in known data breaches.");
      }
    } catch (err) {
      notify(`Breach check failed: ${String(err)}`, true);
    } finally {
      setBreachScanning(false);
      setBreachProgress(null);
    }
  };

  const handleConnectGuide = async () => {
    try {
      await api.connectBrowserBridge(guideExtId);
      const next = await api.getBootstrap();
      setBootstrap(next);
      setShowExtGuide(false);
      notify("Browser autofill connected! Reload MyPass in chrome://extensions.");
    } catch (err) {
      notify(String(err), true);
    }
  };

  const filteredEntries = useMemo(() => {
    if (!snapshot) return [];
    const q = search.trim().toLowerCase();
    return snapshot.entries.filter((e) => {
      if (tab === "favorites" && !e.favorite) return false;
      if (
        (tab === "Login" || tab === "Notes" || tab === "Finance" || tab === "Work" || tab === "Personal") &&
        e.category !== tab
      ) {
        return false;
      }
      if (!q) return true;
      return (
        e.title.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q) ||
        (e.url ?? "").toLowerCase().includes(q)
      );
    });
  }, [snapshot, tab, search]);

  const groupedCards = useMemo(
    () => groupEntriesBySite(filteredEntries, sortOrder),
    [filteredEntries, sortOrder]
  );

  const selectedEntry = useMemo(
    () => snapshot?.entries.find((e) => e.id === selectedId) ?? null,
    [snapshot, selectedId]
  );

  const countByCat = useMemo(() => {
    if (!snapshot) return { Login: 0, Notes: 0, Finance: 0, Work: 0, Personal: 0, favorites: 0 };
    return {
      Login: snapshot.entries.filter((e) => e.category === "Login").length,
      Notes: snapshot.entries.filter((e) => e.category === "Notes").length,
      Finance: snapshot.entries.filter((e) => e.category === "Finance").length,
      Work: snapshot.entries.filter((e) => e.category === "Work").length,
      Personal: snapshot.entries.filter((e) => e.category === "Personal").length,
      favorites: snapshot.entries.filter((e) => e.favorite).length,
    };
  }, [snapshot]);

  if (!bootstrap) {
    return (
      <div className="h-screen w-screen flex flex-col">
        <Titlebar title="MyPass" />
        <div className="flex-1 flex items-center justify-center text-sm" style={{ color: "var(--muted)" }}>
          Loading MyPass...
        </div>
      </div>
    );
  }

  const titlebarText = snapshot
    ? `MyPass — ${bootstrap.vault_name}`
    : `MyPass — Locked (${bootstrap.vault_name})`;

  if (!snapshot) {
    return (
      <div className="h-screen w-screen flex flex-col overflow-hidden">
        <Titlebar title={titlebarText} />
        {toast && (
          <div
            className={`px-4 py-2 text-xs font-semibold text-center ${
              toast.isError ? "bg-red-500 text-white" : "bg-emerald-500 text-white"
            }`}
          >
            {toast.msg}
          </div>
        )}
        <LockScreen
          bootstrap={bootstrap}
          onUnlocked={handleUnlocked}
          onBootstrapUpdated={setBootstrap}
          onNotify={notify}
        />
      </div>
    );
  }

  const remainingLock = Math.max(0, AUTO_LOCK_SECONDS - idleSeconds);
  const lockMins = Math.floor(remainingLock / 60);
  const lockSecs = remainingLock % 60;
  const sortLabel =
    sortOrder === "alpha"
      ? "Sort: Name (A–Z)"
      : sortOrder === "updated"
        ? "Sort: Recently Updated"
        : "Sort: Recently Used";
  const cycleSort = () =>
    setSortOrder((s) => (s === "alpha" ? "updated" : s === "updated" ? "used" : "alpha"));

  const navItems: Array<{ id: SidebarTab; label: string; icon: typeof LayoutGrid; badge?: number; accentBadge?: boolean }> = [
    { id: "dashboard", label: "Dashboard", icon: LayoutGrid },
    { id: "Login", label: "Passwords", icon: Shield, badge: countByCat.Login || undefined },
    { id: "Notes", label: "Notes", icon: FileText, badge: countByCat.Notes || undefined },
    { id: "favorites", label: "Favorites", icon: Star, badge: countByCat.favorites || undefined },
    { id: "Finance", label: "Finance", icon: CreditCard, badge: countByCat.Finance || undefined },
    { id: "Work", label: "Work", icon: Briefcase, badge: countByCat.Work || undefined },
    { id: "Personal", label: "Personal", icon: User, badge: countByCat.Personal || undefined },
    { id: "trash", label: "Trash", icon: Trash2, badge: snapshot.trashed.length || undefined, accentBadge: true },
  ];

  const bottomItems: Array<{ id: SidebarTab; label: string; icon: typeof KeyRound }> = [
    { id: "generator", label: "Generator", icon: KeyRound },
    { id: "audit", label: "Audit", icon: ShieldCheck },
    { id: "settings", label: "Settings", icon: Settings },
  ];

  const showDashboardHome = tab === "dashboard" && !search.trim();

  return (
    <div className="h-screen w-screen flex flex-col overflow-hidden" style={{ background: "var(--canvas)" }}>
      <Titlebar title={titlebarText} />

      <div className="flex-1 flex min-h-0">
        {/* Adaptive Responsive Sidebar: slim icon rail (< xl) -> full labeled sidebar (xl+) */}
        <nav
          className="w-[70px] xl:w-[204px] shrink-0 border-r flex flex-col py-3 px-1.5 xl:px-3 gap-0.5 overflow-y-auto transition-[width] duration-200"
          style={{ background: "var(--rail)", borderColor: "var(--border)" }}
        >
          <div className="mb-3 px-1 flex items-center justify-center xl:justify-start gap-2.5">
            <MyPassLogo size={32} />
            <div className="hidden xl:block min-w-0">
              <div className="text-sm font-bold leading-tight truncate">MyPass</div>
              <div className="text-[10px] truncate" style={{ color: "var(--muted)" }}>
                {bootstrap.vault_name}
              </div>
            </div>
          </div>

          {navItems.map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                title={item.label}
                onClick={() => {
                  setTab(item.id);
                  if (item.id === "trash") setSelectedId(null);
                }}
                className="relative w-full py-1.5 xl:py-2 px-1 xl:px-2.5 rounded-xl flex flex-col xl:flex-row items-center xl:justify-between gap-0.5 xl:gap-2.5 text-[10px] xl:text-xs font-semibold cursor-pointer transition-colors hover:bg-black/[0.03] dark:hover:bg-white/[0.04]"
                style={{
                  background: active ? "var(--accent-soft)" : "transparent",
                  color: active ? "var(--accent)" : "var(--muted)",
                }}
              >
                {active && (
                  <span
                    className="hidden xl:block absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full"
                    style={{ background: "var(--accent)" }}
                  />
                )}
                <div className="flex flex-col xl:flex-row items-center gap-0.5 xl:gap-2.5 min-w-0">
                  <item.icon size={16} className="shrink-0" />
                  <span className="truncate">{item.label}</span>
                </div>
                {item.badge !== undefined && (
                  <span
                    className={`${
                      item.accentBadge ? "inline-block" : "hidden xl:inline-block"
                    } xl:static absolute top-0.5 right-1 text-[9px] xl:text-[10px] font-bold px-1.5 py-0.5 rounded-full leading-none`}
                    style={{
                      background: item.accentBadge || active ? "var(--accent)" : "var(--surface-alt)",
                      color: item.accentBadge || active ? "#ffffff" : "var(--muted)",
                    }}
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}

          <div className="flex-1 min-h-3" />
          <div className="w-full h-px my-1.5" style={{ background: "var(--border)" }} />

          {bottomItems.map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                title={item.label}
                onClick={() => {
                  setTab(item.id);
                  setSelectedId(null);
                }}
                className="relative w-full py-1.5 xl:py-2 px-1 xl:px-2.5 rounded-xl flex flex-col xl:flex-row items-center gap-0.5 xl:gap-2.5 text-[10px] xl:text-xs font-semibold cursor-pointer transition-colors hover:bg-black/[0.03] dark:hover:bg-white/[0.04]"
                style={{
                  background: active ? "var(--accent-soft)" : "transparent",
                  color: active ? "var(--accent)" : "var(--muted)",
                }}
              >
                {active && (
                  <span
                    className="hidden xl:block absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full"
                    style={{ background: "var(--accent)" }}
                  />
                )}
                <item.icon size={16} className="shrink-0" />
                <span className="truncate">{item.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Main Workspace Column */}
        <div className="flex-1 flex flex-col min-w-0 min-h-0">
          {/* Top Bar */}
          <div
            className="px-4 sm:px-6 py-2.5 flex items-center gap-2 sm:gap-2.5 shrink-0 border-b"
            style={{ background: "var(--surface)", borderColor: "var(--border)" }}
          >
            <div className="flex-1 max-w-[380px] flex items-center gap-2 px-3 py-1.5 rounded-xl input-field">
              <Search size={14} style={{ color: "var(--muted)" }} className="shrink-0" />
              <input
                ref={searchInputRef}
                type="text"
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  if (tab === "generator" || tab === "audit" || tab === "settings") {
                    setTab("dashboard");
                  }
                }}
                placeholder="Search passwords, URLs, notes..."
                className="flex-1 min-w-0 bg-transparent text-xs outline-none"
                style={{ color: "var(--text)" }}
              />
              {search ? (
                <button
                  type="button"
                  onClick={() => setSearch("")}
                  className="cursor-pointer p-0.5 rounded hover:bg-black/5 dark:hover:bg-white/10"
                  style={{ color: "var(--muted)" }}
                >
                  <X size={13} />
                </button>
              ) : (
                <kbd
                  className="hidden sm:inline-block text-[10px] font-mono px-1.5 py-0.5 rounded border shrink-0"
                  style={{
                    background: "var(--surface-alt)",
                    borderColor: "var(--border)",
                    color: "var(--muted)",
                  }}
                >
                  Ctrl K
                </kbd>
              )}
            </div>

            <div className="flex-1" />

            {clipboardTimer > 0 && (
              <span
                className="text-[11px] font-semibold px-2.5 py-1 rounded-full shrink-0"
                style={{
                  background: "var(--accent-soft)",
                  color: "var(--accent)",
                  border: "1px solid var(--accent-border)",
                }}
              >
                Clipboard {clipboardTimer}s
              </span>
            )}

            <span
              className="text-[11px] font-semibold px-2.5 py-1 rounded-full hidden lg:inline-block shrink-0"
              style={{
                background: remainingLock <= 30 ? "rgba(239,68,68,0.14)" : "var(--surface-alt)",
                color: remainingLock <= 30 ? "#ef4444" : "var(--muted)",
                border: "1px solid var(--border)",
              }}
            >
              Auto-lock {lockMins}:{lockSecs.toString().padStart(2, "0")}
            </span>

            <button
              type="button"
              onClick={() =>
                setFormModal({
                  open: true,
                  editing: null,
                  defaultCategory: tab === "Notes" ? "Notes" : "Login",
                })
              }
              title="Add Item (Ctrl+N)"
              className="flex items-center gap-1.5 px-3 sm:px-3.5 py-1.5 rounded-xl text-xs font-semibold btn-primary cursor-pointer shrink-0"
            >
              <Plus size={14} />
              <span className="hidden sm:inline">{tab === "Notes" ? "Add Note" : "Add Item"}</span>
            </button>

            <button
              type="button"
              onClick={handleReload}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-xs font-semibold btn-ghost cursor-pointer shrink-0"
              title="Reload vault from disk"
            >
              <RefreshCw size={13} />
              <span className="hidden md:inline">Refresh</span>
            </button>

            <button
              type="button"
              onClick={handleToggleDark}
              className="p-1.5 rounded-xl btn-ghost cursor-pointer shrink-0"
              title="Toggle Dark / Light theme"
            >
              {bootstrap.config.dark_mode ? <Sun size={15} /> : <Moon size={15} />}
            </button>

            <button
              type="button"
              onClick={handleLock}
              title="Lock Vault (Ctrl+L)"
              className="flex items-center gap-1.5 px-2.5 sm:px-3 py-1.5 rounded-xl text-xs font-semibold btn-accent-soft cursor-pointer shrink-0"
            >
              <Lock size={13} />
              <span className="hidden sm:inline">Lock</span>
            </button>
          </div>

          {/* Content + Responsive Detail Drawer */}
          <div className="flex-1 flex min-h-0 overflow-hidden relative">
            <main className="flex-1 overflow-y-auto px-4 sm:px-6 py-5 pb-12 space-y-5">
              {/* In-App Update Available Banner */}
              {updateInfo && !updateDismissed && (
                <div
                  className="px-4 py-3 rounded-2xl border flex items-center justify-between gap-3 flex-wrap"
                  style={{
                    background: "var(--accent-soft)",
                    borderColor: "var(--accent-border)",
                  }}
                >
                  <div className="flex items-center gap-2.5 text-xs">
                    <Download size={15} style={{ color: "var(--accent)" }} className="shrink-0" />
                    <span>
                      <strong style={{ color: "var(--accent)" }}>
                        MyPass v{updateInfo.version} is available!
                      </strong>{" "}
                      <span style={{ color: "var(--muted)" }}>
                        A newer release is ready to install from GitHub Releases.
                      </span>
                    </span>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() => api.openExternalUrl(updateInfo.releaseUrl)}
                      className="px-2.5 py-1 rounded-lg text-xs font-semibold btn-ghost cursor-pointer"
                    >
                      Release Notes
                    </button>
                    <button
                      type="button"
                      onClick={() => api.openExternalUrl(updateInfo.downloadUrl)}
                      className="px-3 py-1 rounded-lg text-xs font-semibold btn-primary cursor-pointer"
                    >
                      Download Update
                    </button>
                    <button
                      type="button"
                      onClick={() => setUpdateDismissed(true)}
                      className="p-1 rounded-lg cursor-pointer"
                      style={{ color: "var(--muted)" }}
                      title="Dismiss"
                    >
                      <X size={13} />
                    </button>
                  </div>
                </div>
              )}

              {/* Interactive Browser Extension Setup Guide Banner */}
              {showExtGuide && !bootstrap.bridge_status.configured && tab !== "settings" && (
                <div
                  className="p-5 rounded-2xl border space-y-3"
                  style={{
                    background: "var(--accent-soft)",
                    borderColor: "var(--accent-border)",
                  }}
                >
                  <div className="flex items-start justify-between gap-3">
                    <div>
                      <h3 className="text-sm font-bold">
                        Set Up Chrome / Edge Autofill Extension (3 Quick Steps)
                      </h3>
                      <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
                        Autofill and save website passwords directly from your local encrypted vault.
                      </p>
                    </div>
                    <div className="flex gap-2 shrink-0">
                      <button
                        type="button"
                        onClick={() => setShowExtGuide(false)}
                        className="text-xs font-semibold px-2.5 py-1 rounded-lg border cursor-pointer"
                        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                      >
                        Maybe Later
                      </button>
                      <button
                        type="button"
                        onClick={async () => {
                          setShowExtGuide(false);
                          const next = await api.updatePreferences({
                            dismiss_extension_guide: true,
                          });
                          setBootstrap(next);
                        }}
                        className="text-xs font-semibold px-2.5 py-1 rounded-lg cursor-pointer"
                        style={{ color: "var(--muted)" }}
                      >
                        Don&apos;t Show Again
                      </button>
                    </div>
                  </div>

                  <div className="text-xs space-y-2">
                    <div>
                      1. Open <code className="font-mono font-semibold">chrome://extensions</code> (or{" "}
                      <code className="font-mono font-semibold">edge://extensions</code>) and turn ON{" "}
                      <strong>Developer mode</strong>.
                    </div>
                    <div className="flex items-center gap-2 flex-wrap">
                      <span>2. Click <strong>Load unpacked</strong> and select:</span>
                      <code className="text-[11px] font-mono px-2 py-0.5 rounded bg-black/5 dark:bg-white/10">
                        {bootstrap.bridge_status.extension_dir ?? "extensions\\mypass-browser"}
                      </code>
                      <button
                        type="button"
                        onClick={() =>
                          handleCopy(
                            "Extension path",
                            bootstrap.bridge_status.extension_dir ?? "extensions\\mypass-browser",
                            false
                          )
                        }
                        className="px-2 py-1 rounded-md text-[11px] font-semibold border cursor-pointer flex items-center gap-1"
                        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                      >
                        <Copy size={11} /> Copy Path
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          api.openExtensionFolder().catch((e) => notify(String(e), true))
                        }
                        className="px-2 py-1 rounded-md text-[11px] font-semibold border cursor-pointer flex items-center gap-1"
                        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                      >
                        <FolderOpen size={11} /> Open Folder
                      </button>
                    </div>
                    <div className="flex items-center gap-2 pt-1">
                      <input
                        type="text"
                        value={guideExtId}
                        onChange={(e) => setGuideExtId(e.target.value)}
                        placeholder="3. Paste 32-letter Extension ID here..."
                        className="flex-1 px-3 py-2 rounded-xl border text-xs font-mono outline-none"
                        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                      />
                      <button
                        type="button"
                        onClick={handleConnectGuide}
                        className="px-4 py-2 rounded-xl text-xs font-semibold btn-primary cursor-pointer"
                      >
                        Connect Browser
                      </button>
                    </div>
                  </div>
                </div>
              )}

              {/* Settings View */}
              {tab === "settings" && (
                <SettingsView
                  bootstrap={bootstrap}
                  onBootstrapUpdated={setBootstrap}
                  onSnapshot={handleSnapshot}
                  onCopy={(lbl, val, sec) => void handleCopy(lbl, val, sec)}
                  onNotify={notify}
                  onShowExtensionGuide={() => {
                    setShowExtGuide(true);
                    setTab("dashboard");
                  }}
                />
              )}

              {/* Password Generator View */}
              {tab === "generator" && (
                <section className="max-w-[680px] mx-auto w-full p-6 rounded-2xl card-elevated space-y-5">
                  <div className="flex items-start justify-between gap-3">
                    <div>
                      <h2 className="text-lg font-bold">Password Generator</h2>
                      <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
                        Cryptographically secure CSPRNG passwords powered by mypass-core.
                      </p>
                    </div>
                    {genResult && (
                      <span
                        className="text-[11px] font-bold px-3 py-1 rounded-full shrink-0"
                        style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                      >
                        {genResult.strength}
                      </span>
                    )}
                  </div>

                  <div
                    className="p-4 rounded-xl border space-y-2.5"
                    style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                  >
                    <div className="font-mono text-lg sm:text-xl font-semibold tracking-wide break-all select-text">
                      {genResult?.password ?? "..."}
                    </div>
                    <div className="w-full h-1.5 rounded-full overflow-hidden" style={{ background: "var(--border)" }}>
                      <div
                        className="h-full rounded-full transition-all duration-300"
                        style={{
                          width: `${Math.min(100, Math.max(20, (genCfg.length / 32) * 100))}%`,
                          background: "var(--accent)",
                        }}
                      />
                    </div>
                  </div>

                  <div>
                    <div className="flex justify-between text-xs font-semibold mb-1.5">
                      <span>Password Length</span>
                      <span
                        className="font-mono px-2 py-0.5 rounded-md"
                        style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                      >
                        {genCfg.length} characters
                      </span>
                    </div>
                    <input
                      type="range"
                      min={8}
                      max={64}
                      value={genCfg.length}
                      onChange={(e) => setGenCfg((c) => ({ ...c, length: Number(e.target.value) }))}
                      className="w-full accent-[var(--accent)] cursor-pointer"
                    />
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 text-xs">
                    {(
                      [
                        ["uppercase", "Uppercase (A–Z)"],
                        ["lowercase", "Lowercase (a–z)"],
                        ["digits", "Digits (0–9)"],
                        ["symbols", "Symbols (!@#$...)"],
                        ["exclude_ambiguous", "Exclude ambiguous characters (0, O, l, 1)"],
                      ] as const
                    ).map(([key, label]) => (
                      <label
                        key={key}
                        className={`flex items-center gap-2.5 p-3 rounded-xl border cursor-pointer transition-colors hover:border-[var(--accent-border)] ${
                          key === "exclude_ambiguous" ? "sm:col-span-2" : ""
                        }`}
                        style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                      >
                        <input
                          type="checkbox"
                          checked={genCfg[key]}
                          onChange={(e) => setGenCfg((c) => ({ ...c, [key]: e.target.checked }))}
                          className="accent-[var(--accent)] w-3.5 h-3.5"
                        />
                        <span className="font-medium">{label}</span>
                      </label>
                    ))}
                  </div>

                  <div className="flex gap-2.5 pt-1">
                    <button
                      type="button"
                      onClick={() => api.generatePassword(genCfg).then(setGenResult).catch(() => {})}
                      className="px-4 py-2.5 rounded-xl text-xs font-semibold btn-ghost flex items-center gap-1.5 cursor-pointer"
                    >
                      <RefreshCw size={13} /> Regenerate
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        genResult && void handleCopy("Generated password", genResult.password, true)
                      }
                      className="flex-1 sm:flex-none px-6 py-2.5 rounded-xl text-xs font-semibold btn-primary flex items-center justify-center gap-1.5 cursor-pointer"
                    >
                      <Copy size={14} /> Copy Password
                    </button>
                  </div>
                </section>
              )}

              {/* Security Audit View */}
              {tab === "audit" && (
                <section className="max-w-[920px] mx-auto w-full p-6 rounded-2xl card-elevated space-y-5">
                  <div className="flex items-center justify-between gap-4 flex-wrap">
                    <div className="flex items-center gap-4">
                      <HealthRing score={snapshot.audit.health_score} size={64} />
                      <div>
                        <h2 className="text-lg font-bold">
                          Security Health Score: {snapshot.audit.health_score} / 100
                        </h2>
                        <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
                          {snapshot.audit.weak_ids.length} weak/fair password(s) •{" "}
                          {snapshot.audit.reused_groups.length} reused password group(s)
                        </p>
                      </div>
                    </div>

                    <div className="flex flex-col items-end gap-1">
                      <button
                        type="button"
                        disabled={breachScanning}
                        onClick={handleCheckBreaches}
                        className="px-4 py-2 rounded-xl text-xs font-semibold btn-accent-soft flex items-center gap-1.5 cursor-pointer disabled:opacity-60"
                      >
                        <ShieldAlert size={14} />
                        {breachScanning
                          ? breachProgress
                            ? `Checking ${breachProgress.checked} / ${breachProgress.total}...`
                            : "Checking Breaches..."
                          : "Check Data Breaches (HIBP)"}
                      </button>
                      <span className="text-[10px]" style={{ color: "var(--muted)" }}>
                        k-Anonymity: only 5-char SHA-1 prefix sent
                      </span>
                    </div>
                  </div>

                  {/* Breach Check Results */}
                  {breachResults !== null && (
                    Object.keys(breachResults).length > 0 ? (
                      <div className="space-y-2">
                        <h3 className="text-xs font-bold uppercase tracking-wider text-red-500 flex items-center gap-1.5">
                          <ShieldAlert size={13} />
                          Compromised in Known Data Breaches ({Object.keys(breachResults).length})
                        </h3>
                        {Object.entries(breachResults).map(([id, count]) => {
                          const e = snapshot.entries.find((x) => x.id === id);
                          if (!e) return null;
                          return (
                            <button
                              key={id}
                              type="button"
                              onClick={() => {
                                setSelectedId(e.id);
                                setTab("Login");
                              }}
                              className="w-full p-3 rounded-xl border border-red-500/30 bg-red-500/5 flex items-center justify-between text-left cursor-pointer hover:border-red-500"
                            >
                              <div>
                                <div className="text-sm font-semibold">{e.title}</div>
                                <div className="text-xs" style={{ color: "var(--muted)" }}>
                                  {e.username}
                                </div>
                              </div>
                              <span className="text-xs font-bold text-red-500">
                                Seen in {count.toLocaleString()} breaches
                              </span>
                            </button>
                          );
                        })}
                      </div>
                    ) : (
                      <div className="px-4 py-3 rounded-xl text-xs font-semibold text-emerald-600 dark:text-emerald-400 bg-emerald-500/10 border border-emerald-500/25 flex items-center gap-2">
                        <Check size={15} /> 0 passwords found in known Have I Been Pwned data breaches.
                      </div>
                    )
                  )}

                  {snapshot.audit.weak_ids.length > 0 && (
                    <div className="space-y-2">
                      <h3 className="text-xs font-bold uppercase tracking-wider text-amber-500">
                        Weak or Fair Passwords
                      </h3>
                      {snapshot.audit.weak_ids.map((id) => {
                        const e = snapshot.entries.find((x) => x.id === id);
                        if (!e) return null;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() => {
                              setSelectedId(e.id);
                              setTab("Login");
                            }}
                            className="w-full p-3 rounded-xl border flex items-center justify-between text-left cursor-pointer hover:border-[var(--accent)]"
                            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                          >
                            <div>
                              <div className="text-sm font-semibold">{e.title}</div>
                              <div className="text-xs" style={{ color: "var(--muted)" }}>
                                {e.username}
                              </div>
                            </div>
                            <span className="text-xs font-bold text-red-500">{e.strength}</span>
                          </button>
                        );
                      })}
                    </div>
                  )}

                  {snapshot.audit.reused_groups.length > 0 && (
                    <div className="space-y-2.5">
                      <h3 className="text-xs font-bold uppercase tracking-wider text-red-500">
                        Reused Password Groups ({snapshot.audit.reused_groups.length})
                      </h3>
                      {snapshot.audit.reused_groups.map((ids, idx) => (
                        <div
                          key={ids.join("-")}
                          className="p-3.5 rounded-xl border space-y-2"
                          style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                        >
                          <div className="text-[11px] font-bold" style={{ color: "var(--muted)" }}>
                            Group #{idx + 1} — {ids.length} accounts share the same password
                          </div>
                          <div className="flex flex-wrap gap-2">
                            {ids.map((id) => {
                              const e = snapshot.entries.find((x) => x.id === id);
                              if (!e) return null;
                              return (
                                <button
                                  key={id}
                                  type="button"
                                  onClick={() => {
                                    setSelectedId(e.id);
                                    setTab("Login");
                                  }}
                                  className="px-3 py-1.5 rounded-lg text-xs font-semibold btn-ghost cursor-pointer"
                                >
                                  {e.title}
                                  {e.username ? ` (${e.username})` : ""}
                                </button>
                              );
                            })}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}

                  {snapshot.audit.weak_ids.length === 0 &&
                    snapshot.audit.reused_groups.length === 0 && (
                      <div className="p-6 rounded-xl text-center text-sm font-semibold text-emerald-500 bg-emerald-500/10">
                        <Check size={20} className="inline mr-1.5" /> All your passwords are strong and unique!
                      </div>
                    )}
                </section>
              )}

              {/* 30-Day Recycle Bin View */}
              {tab === "trash" && (
                <section className="max-w-[920px] mx-auto w-full p-6 rounded-2xl card-elevated space-y-4">
                  <div className="flex items-center justify-between gap-3">
                    <div>
                      <div className="flex items-center gap-2.5">
                        <h2 className="text-lg font-bold">Recycle Bin</h2>
                        <span
                          className="text-xs font-semibold px-2.5 py-0.5 rounded-full"
                          style={{ background: "var(--surface-alt)", color: "var(--muted)" }}
                        >
                          {snapshot.trashed.length}
                        </span>
                      </div>
                      <p className="text-xs mt-0.5" style={{ color: "var(--muted)" }}>
                        Deleted items stay in the Recycle Bin for {bootstrap.trash_retention_days}{" "}
                        days before being permanently erased.
                      </p>
                    </div>

                    {snapshot.trashed.length > 0 &&
                      (confirmEmptyTrash ? (
                        <div className="flex gap-2">
                          <button
                            type="button"
                            onClick={() => setConfirmEmptyTrash(false)}
                            className="px-3 py-1.5 rounded-xl text-xs font-semibold border cursor-pointer"
                            style={{ borderColor: "var(--border)" }}
                          >
                            Cancel
                          </button>
                          <button
                            type="button"
                            onClick={async () => {
                              try {
                                const res = await api.emptyTrash();
                                handleSnapshot(res.snapshot);
                                setConfirmEmptyTrash(false);
                                notify(`Permanently erased ${res.erased} item(s).`);
                              } catch (err) {
                                notify(String(err), true);
                              }
                            }}
                            className="px-3.5 py-1.5 rounded-xl text-xs font-semibold bg-red-500 text-white cursor-pointer"
                          >
                            Confirm Empty Trash
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setConfirmEmptyTrash(true)}
                          className="px-3.5 py-1.5 rounded-xl text-xs font-semibold bg-red-500/10 text-red-500 border border-red-500/25 hover:bg-red-500/20 cursor-pointer"
                        >
                          Empty Trash
                        </button>
                      ))}
                  </div>

                  {snapshot.trashed.length === 0 ? (
                    <div className="py-14 text-center">
                      <Trash2 size={32} className="mx-auto mb-2 opacity-40" />
                      <div className="text-sm font-bold">Recycle Bin is empty</div>
                      <p className="text-xs mt-1" style={{ color: "var(--muted)" }}>
                        Deleted credentials and notes will appear here for 30 days so you can restore them anytime.
                      </p>
                    </div>
                  ) : (
                    <div className="space-y-2.5">
                      {snapshot.trashed.map((item) => {
                        const days = item.days_remaining_in_trash ?? 0;
                        return (
                          <div
                            key={item.id}
                            className="p-3.5 rounded-xl border flex items-center justify-between gap-3"
                            style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                          >
                            <div className="min-w-0">
                              <div className="text-sm font-bold truncate">{item.title}</div>
                              <div className="text-xs truncate" style={{ color: "var(--muted)" }}>
                                {item.username ? `${item.username} • ` : ""}
                                Deleted {formatDate(item.deleted_at ?? 0)}
                              </div>
                            </div>
                            <div className="flex items-center gap-2 shrink-0">
                              <span
                                className="text-[11px] font-semibold px-2.5 py-1 rounded-full"
                                style={{
                                  background: days <= 5 ? "rgba(239,68,68,0.14)" : "var(--surface)",
                                  color: days <= 5 ? "#ef4444" : "var(--muted)",
                                }}
                              >
                                {days === 0 ? "Deletes today" : `${days}d left`}
                              </span>
                              <button
                                type="button"
                                onClick={async () => {
                                  const snap = await api.restoreFromTrash(item.id);
                                  handleSnapshot(snap);
                                  notify("Entry restored to vault.");
                                }}
                                className="px-3 py-1.5 rounded-lg text-xs font-semibold btn-primary flex items-center gap-1 cursor-pointer"
                              >
                                <RotateCcw size={12} /> Restore
                              </button>
                              <button
                                type="button"
                                onClick={async () => {
                                  const snap = await api.permanentDelete(item.id);
                                  handleSnapshot(snap);
                                  notify("Entry permanently deleted.");
                                }}
                                className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-red-500/10 text-red-500 border border-red-500/25 cursor-pointer"
                              >
                                Delete Forever
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </section>
              )}

              {/* Dashboard Home Overview */}
              {showDashboardHome && (
                <div className="space-y-4">
                  {/* Quick Actions & Browser Status Strip */}
                  <div className="px-4 py-2.5 rounded-2xl card-elevated flex items-center justify-between gap-2.5 flex-wrap">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span
                        className="text-[10px] font-bold uppercase tracking-wider mr-1 hidden sm:inline"
                        style={{ color: "var(--muted)" }}
                      >
                        Quick Actions
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          setFormModal({ open: true, editing: null, defaultCategory: "Login" })
                        }
                        className="px-3 py-1.5 rounded-xl text-xs font-semibold btn-primary flex items-center gap-1 cursor-pointer"
                      >
                        <Plus size={13} /> New Login
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          setFormModal({ open: true, editing: null, defaultCategory: "Notes" })
                        }
                        className="px-3 py-1.5 rounded-xl text-xs font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                      >
                        <FileText size={13} /> Secure Note
                      </button>
                      <button
                        type="button"
                        onClick={() => setTab("generator")}
                        className="px-3 py-1.5 rounded-xl text-xs font-semibold btn-ghost flex items-center gap-1 cursor-pointer"
                      >
                        <KeyRound size={13} /> Generator
                      </button>
                    </div>

                    <button
                      type="button"
                      onClick={() => setTab("settings")}
                      className="text-[11px] font-semibold px-2.5 py-1 rounded-full flex items-center gap-1.5 cursor-pointer transition-colors"
                      style={{
                        background: bootstrap.bridge_status.configured
                          ? "rgba(16,185,129,0.12)"
                          : "var(--surface-alt)",
                        color: bootstrap.bridge_status.configured ? "#10b981" : "var(--muted)",
                        border: `1px solid ${
                          bootstrap.bridge_status.configured
                            ? "rgba(16,185,129,0.28)"
                            : "var(--border)"
                        }`,
                      }}
                    >
                      <Globe size={12} />
                      {bootstrap.bridge_status.configured
                        ? "Browser Autofill: Connected"
                        : "Set Up Browser Autofill"}
                    </button>
                  </div>

                  {/* 4 KPI Cards */}
                  <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
                    <button
                      type="button"
                      onClick={() => setTab("audit")}
                      className="p-4 rounded-2xl card-interactive flex items-center gap-3 text-left cursor-pointer"
                    >
                      <HealthRing score={snapshot.audit.health_score} size={46} />
                      <div className="min-w-0">
                        <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                          Security Score
                        </div>
                        <div className="text-xl font-bold leading-tight mt-0.5" style={{ color: "var(--accent)" }}>
                          {snapshot.audit.health_score}
                          <span className="text-xs font-semibold opacity-70"> / 100</span>
                        </div>
                      </div>
                    </button>

                    <button
                      type="button"
                      onClick={() => setTab("Login")}
                      className="p-4 rounded-2xl card-interactive text-left cursor-pointer"
                    >
                      <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                        Saved Logins
                      </div>
                      <div className="text-2xl font-bold mt-0.5 leading-tight">
                        {snapshot.entries.filter((e) => e.category !== "Notes").length}
                      </div>
                      <div className="text-[11px] mt-0.5" style={{ color: "var(--muted)" }}>
                        Encrypted credentials
                      </div>
                    </button>

                    <button
                      type="button"
                      onClick={() => setTab("Notes")}
                      className="p-4 rounded-2xl card-interactive text-left cursor-pointer"
                    >
                      <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                        Secure Notes
                      </div>
                      <div className="text-2xl font-bold mt-0.5 leading-tight">
                        {snapshot.entries.filter((e) => e.category === "Notes").length}
                      </div>
                      <div className="text-[11px] mt-0.5" style={{ color: "var(--muted)" }}>
                        Private encrypted notes
                      </div>
                    </button>

                    <div className="p-4 rounded-2xl card-elevated">
                      <div className="text-[10px] font-bold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                        2FA Protected
                      </div>
                      <div className="text-2xl font-bold mt-0.5 leading-tight" style={{ color: "var(--accent)" }}>
                        {snapshot.entries.filter((e) => e.has_totp).length}
                      </div>
                      <div className="text-[11px] mt-0.5" style={{ color: "var(--muted)" }}>
                        Live TOTP tokens
                      </div>
                    </div>
                  </div>

                  {/* Security Attention Banner */}
                  {(snapshot.audit.weak_ids.length > 0 || snapshot.audit.reused_groups.length > 0) && (
                    <div
                      className="px-4 py-3 rounded-2xl border flex items-center justify-between gap-3"
                      style={{ background: "var(--accent-soft)", borderColor: "var(--accent-border)" }}
                    >
                      <div className="flex items-center gap-2.5">
                        <AlertTriangle size={17} style={{ color: "var(--accent)" }} />
                        <div className="text-xs">
                          <strong style={{ color: "var(--accent)" }}>Security Attention Needed:</strong>{" "}
                          <span style={{ color: "var(--muted)" }}>
                            {snapshot.audit.weak_ids.length} weak/fair and{" "}
                            {snapshot.audit.reused_groups.length} reused password group(s).
                          </span>
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => setTab("audit")}
                        className="text-xs font-semibold px-3 py-1.5 rounded-lg btn-accent-soft cursor-pointer shrink-0"
                      >
                        Review Audit
                      </button>
                    </div>
                  )}

                  {/* Recently Updated */}
                  <section
                    className="p-5 rounded-2xl border space-y-4"
                    style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                  >
                    <div className="flex items-center justify-between">
                      <h3 className="text-sm font-bold">Recently Updated</h3>
                      <button
                        type="button"
                        onClick={() => setTab("Login")}
                        className="text-xs font-semibold cursor-pointer hover:underline"
                        style={{ color: "var(--accent)" }}
                      >
                        View Passwords &gt;
                      </button>
                    </div>

                    {snapshot.entries.length === 0 ? (
                      <div className="py-12 text-center space-y-2">
                        <MyPassLogo size={44} />
                        <div className="text-sm font-bold pt-2">Your vault is empty</div>
                        <p className="text-xs" style={{ color: "var(--muted)" }}>
                          Add your first encrypted password or import from Google Chrome CSV in Settings.
                        </p>
                      </div>
                    ) : (
                      <div className="grid grid-cols-[repeat(auto-fill,minmax(255px,1fr))] gap-3">
                        {[...snapshot.entries]
                          .sort((a, b) => b.updated_at - a.updated_at)
                          .slice(0, 6)
                          .map((entry) => (
                            <EntryCard
                              key={entry.id}
                              group={[entry]}
                              selectedId={selectedId}
                              onSelect={setSelectedId}
                              onQuickCopy={(e) => void handleCopy("Password", e.password, true, e.id)}
                            />
                          ))}
                      </div>
                    )}
                  </section>
                </div>
              )}

              {/* Filtered / Grouped Card Grid */}
              {!showDashboardHome &&
                tab !== "settings" &&
                tab !== "generator" &&
                tab !== "audit" &&
                tab !== "trash" && (
                  <section
                    className="p-5 rounded-2xl border space-y-4"
                    style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                  >
                    <div className="flex items-center justify-between gap-3">
                      <div className="flex items-center gap-2.5">
                        <h2 className="text-base font-bold">
                          {search.trim()
                            ? `Search results`
                            : tab === "Login"
                              ? "Passwords"
                              : tab === "favorites"
                                ? "Favorites"
                                : tab}
                        </h2>
                        <span
                          className="text-xs font-semibold px-2.5 py-0.5 rounded-full"
                          style={{ background: "var(--surface-alt)", color: "var(--muted)" }}
                        >
                          {filteredEntries.length}
                        </span>
                      </div>

                      <button
                        type="button"
                        onClick={cycleSort}
                        className="text-xs font-semibold px-3 py-1.5 rounded-xl border cursor-pointer"
                        style={{ background: "var(--surface-alt)", borderColor: "var(--border)" }}
                      >
                        {sortLabel}
                      </button>
                    </div>

                    {groupedCards.length === 0 ? (
                      <div className="py-12 text-center text-sm" style={{ color: "var(--muted)" }}>
                        No items match this view.
                      </div>
                    ) : (
                      <div className="grid grid-cols-[repeat(auto-fill,minmax(255px,1fr))] gap-3">
                        {groupedCards.map((group) => (
                          <EntryCard
                            key={group.map((g) => g.id).join("-")}
                            group={group}
                            selectedId={selectedId}
                            onSelect={setSelectedId}
                            onQuickCopy={(e) => void handleCopy("Password", e.password, true, e.id)}
                          />
                        ))}
                      </div>
                    )}
                  </section>
                )}
            </main>

            {selectedEntry && (
              <DetailDrawer
                entry={selectedEntry}
                onClose={() => setSelectedId(null)}
                onEdit={(entry) =>
                  setFormModal({
                    open: true,
                    editing: entry,
                    defaultCategory: (entry.category as Category) ?? "Login",
                  })
                }
                onSnapshot={handleSnapshot}
                onCopy={(lbl, val, sec, id) => void handleCopy(lbl, val, sec, id)}
                onNotify={notify}
              />
            )}
          </div>
        </div>
      </div>

      {formModal.open && (
        <EntryFormModal
          editing={formModal.editing}
          defaultCategory={formModal.defaultCategory}
          onClose={() => setFormModal({ open: false, editing: null, defaultCategory: "Login" })}
          onSaved={(snap) => {
            handleSnapshot(snap);
            setFormModal({ open: false, editing: null, defaultCategory: "Login" });
          }}
          onNotify={notify}
        />
      )}

      {/* Floating Toast Pill (no layout shift) */}
      {toast && (
        <div
          className="fixed bottom-5 left-1/2 z-50 toast-float px-4 py-2.5 rounded-full text-xs font-semibold flex items-center gap-2.5 max-w-[90vw]"
          style={{
            background: toast.isError ? "#dc2626" : "var(--text)",
            color: toast.isError ? "#ffffff" : "var(--canvas)",
          }}
        >
          {toast.isError ? (
            <AlertTriangle size={14} className="shrink-0" />
          ) : (
            <Check size={14} className="shrink-0" style={{ color: "var(--accent)" }} />
          )}
          <span className="truncate">{toast.msg}</span>
          <button
            type="button"
            onClick={() => setToast(null)}
            className="opacity-70 hover:opacity-100 cursor-pointer shrink-0"
          >
            <X size={13} />
          </button>
        </div>
      )}
    </div>
  );
}

function HealthRing({ score, size }: { score: number; size: number }) {
  const clamped = Math.min(100, Math.max(0, score));
  const circ = 2 * Math.PI * 18;
  const filled = (circ * clamped) / 100;
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" className="shrink-0">
      <circle cx="24" cy="24" r="18" fill="none" stroke="var(--border)" strokeWidth="4.5" />
      <circle
        cx="24"
        cy="24"
        r="18"
        fill="none"
        stroke="var(--accent)"
        strokeWidth="4.5"
        strokeLinecap="round"
        strokeDasharray={`${filled} ${circ - filled}`}
        transform="rotate(-90 24 24)"
        className="transition-all duration-500"
      />
    </svg>
  );
}

function EntryCard({
  group,
  selectedId,
  onSelect,
  onQuickCopy,
}: {
  group: EntryDto[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onQuickCopy: (entry: EntryDto) => void;
}) {
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const first = group[0];
  if (!first) return null;

  const triggerQuickCopy = (entry: EntryDto) => {
    onQuickCopy(entry);
    setCopiedId(entry.id);
    setTimeout(() => setCopiedId((prev) => (prev === entry.id ? null : prev)), 1500);
  };

  // Secure Note Card
  if (group.length === 1 && first.category === "Notes") {
    const selected = selectedId === first.id;
    return (
      <button
        type="button"
        onClick={() => onSelect(first.id)}
        className="p-4 rounded-2xl card-interactive text-left flex flex-col justify-between gap-2 cursor-pointer"
        style={{
          borderColor: selected ? "var(--accent)" : undefined,
        }}
      >
        <div>
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-600 dark:text-amber-400">
              Secure Note
            </span>
            {first.favorite && <Star size={13} className="text-amber-500" fill="currentColor" />}
          </div>
          <div className="text-sm font-bold mt-2 truncate">{first.title}</div>
          <p className="text-xs mt-1 line-clamp-2" style={{ color: "var(--muted)" }}>
            {first.notes ?? "No note content yet."}
          </p>
        </div>
        <div className="text-[10px]" style={{ color: "var(--muted)" }}>
          {first.last_used_at
            ? `Last used ${formatDate(first.last_used_at)}`
            : `Updated ${formatDate(first.updated_at)}`}
        </div>
      </button>
    );
  }

  const brand = detectBrand(first.title, first.url);
  const stripColor = brand?.color ?? "var(--accent)";
  const anySelected = group.some((e) => e.id === selectedId);

  return (
    <div
      className="rounded-2xl card-interactive overflow-hidden flex flex-col"
      style={{
        borderColor: anySelected ? "var(--accent)" : undefined,
      }}
    >
      <div className="h-1 w-full" style={{ background: stripColor }} />

      {/* Brand Header */}
      <div
        onClick={() => onSelect(first.id)}
        className="px-4 py-3.5 flex items-center justify-between gap-2 cursor-pointer"
      >
        <div className="flex items-center gap-2.5 min-w-0">
          <div
            className="w-8 h-8 rounded-lg flex items-center justify-center text-white font-bold text-xs shrink-0"
            style={{ background: stripColor }}
          >
            {brand?.label ?? first.title.charAt(0).toUpperCase()}
          </div>
          <div className="min-w-0">
            <div className="text-sm font-bold truncate" style={{ color: brand ? stripColor : "var(--text)" }}>
              {first.title}
            </div>
            <div className="text-[11px] truncate" style={{ color: "var(--muted)" }}>
              {displayDomain(first.url, first.title)}
            </div>
          </div>
        </div>

        {group.length > 1 ? (
          <span
            className="text-[10px] font-semibold px-2 py-0.5 rounded-full shrink-0"
            style={{ background: "var(--surface)", color: "var(--muted)" }}
          >
            {group.length} accounts
          </span>
        ) : (
          <div className="flex items-center gap-1.5 shrink-0">
            {first.has_totp && (
              <span
                className="text-[9px] font-bold px-1.5 py-0.5 rounded-full"
                style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
              >
                2FA
              </span>
            )}
            {first.favorite && <Star size={13} className="text-amber-500" fill="currentColor" />}
          </div>
        )}
      </div>

      <div className="h-px w-full" style={{ background: "var(--border)" }} />

      {/* Account Row(s) */}
      <div className="p-2.5 space-y-1.5">
        {group.map((entry) => {
          const isSel = selectedId === entry.id;
          return (
            <div
              key={entry.id}
              className="flex items-center justify-between gap-2 px-2 py-1.5 rounded-xl transition-colors"
              style={{ background: isSel ? "var(--accent-soft)" : "transparent" }}
            >
              <button
                type="button"
                onClick={() => onSelect(entry.id)}
                className="min-w-0 flex-1 text-left cursor-pointer"
              >
                <div className="text-xs font-semibold truncate">
                  {entry.username || entry.category}
                </div>
                <div className="text-[10px] truncate" style={{ color: "var(--muted)" }}>
                  {entry.last_used_at
                    ? `Last used ${formatDate(entry.last_used_at)}`
                    : "Never used"}
                </div>
              </button>
              <button
                type="button"
                onClick={() => triggerQuickCopy(entry)}
                className="px-2.5 py-1 rounded-lg text-[10px] font-semibold btn-ghost cursor-pointer shrink-0 flex items-center gap-1"
                style={
                  copiedId === entry.id
                    ? {
                        background: "rgba(16,185,129,0.14)",
                        borderColor: "rgba(16,185,129,0.4)",
                        color: "#10b981",
                      }
                    : undefined
                }
              >
                {copiedId === entry.id ? <Check size={11} /> : <Copy size={11} />}
                {copiedId === entry.id ? "Copied" : "Copy"}
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
