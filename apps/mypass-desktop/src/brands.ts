import type { EntryDto, SortOrder } from "./types";

export interface BrandMeta {
  key: string;
  color: string;
  label: string;
}

const KNOWN_BRANDS: Array<{ match: string[]; key: string; color: string; label: string }> = [
  { match: ["google", "gmail", "gstatic"], key: "google", color: "#4285F4", label: "G" },
  { match: ["github"], key: "github", color: "#24292F", label: "GH" },
  { match: ["youtube", "youtu.be"], key: "youtube", color: "#FF0000", label: "YT" },
  { match: ["facebook", "fb.com"], key: "facebook", color: "#1877F2", label: "f" },
  { match: ["instagram"], key: "instagram", color: "#E1306C", label: "IG" },
  { match: ["twitter", "x.com"], key: "x", color: "#111827", label: "X" },
  { match: ["linkedin"], key: "linkedin", color: "#0A66C2", label: "in" },
  { match: ["figma"], key: "figma", color: "#A259FF", label: "F" },
  { match: ["spotify"], key: "spotify", color: "#1DB954", label: "S" },
  { match: ["netflix"], key: "netflix", color: "#E50914", label: "N" },
  { match: ["discord"], key: "discord", color: "#5865F2", label: "D" },
  { match: ["stripe"], key: "stripe", color: "#635BFF", label: "S" },
  { match: ["slack"], key: "slack", color: "#4A154B", label: "#" },
  { match: ["notion"], key: "notion", color: "#111827", label: "N" },
  { match: ["apple", "icloud"], key: "apple", color: "#334155", label: "A" },
  { match: ["microsoft", "outlook", "live.com"], key: "microsoft", color: "#0078D4", label: "M" },
  { match: ["amazon", "aws"], key: "amazon", color: "#FF9900", label: "a" },
  { match: ["zoom"], key: "zoom", color: "#2D8CFF", label: "Z" },
  { match: ["webflow"], key: "webflow", color: "#4353FF", label: "W" },
];

export function detectBrand(title: string, url: string | null): BrandMeta | null {
  const hay = `${title} ${url ?? ""}`.toLowerCase();
  for (const b of KNOWN_BRANDS) {
    if (b.match.some((k) => hay.includes(k))) {
      return { key: b.key, color: b.color, label: b.label };
    }
  }
  return null;
}

export function displayDomain(url: string | null, fallbackTitle: string): string {
  if (!url) return fallbackTitle;
  const clean = url
    .trim()
    .replace(/^https?:\/\//i, "")
    .replace(/^www\./i, "")
    .split(/[/?#]/)[0];
  return clean || fallbackTitle;
}

export function siteGroupKey(entry: EntryDto): string {
  if (entry.category === "Notes") return `note:${entry.id}`;
  const brand = detectBrand(entry.title, entry.url);
  if (brand) return `brand:${brand.key}`;
  if (entry.url) {
    const host = displayDomain(entry.url, "").toLowerCase();
    if (host) return `domain:${host}`;
  }
  return `title:${entry.title.trim().toLowerCase()}`;
}

export function groupEntriesBySite(entries: EntryDto[], sortOrder: SortOrder): EntryDto[][] {
  const map = new Map<string, EntryDto[]>();
  for (const e of entries) {
    const key = siteGroupKey(e);
    const bucket = map.get(key);
    if (bucket) bucket.push(e);
    else map.set(key, [e]);
  }
  const groups = Array.from(map.values());

  if (sortOrder === "alpha") {
    groups.sort((a, b) => a[0].title.toLowerCase().localeCompare(b[0].title.toLowerCase()));
  } else if (sortOrder === "updated") {
    groups.sort(
      (a, b) =>
        Math.max(...b.map((e) => e.updated_at)) - Math.max(...a.map((e) => e.updated_at))
    );
  } else {
    groups.sort(
      (a, b) =>
        Math.max(...b.map((e) => e.last_used_at ?? 0)) -
        Math.max(...a.map((e) => e.last_used_at ?? 0))
    );
  }
  return groups;
}

export function formatDate(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  return new Date(unixSeconds * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

export function formatDateTime(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  return new Date(unixSeconds * 1000).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
