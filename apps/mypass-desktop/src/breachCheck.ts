import type { EntryDto } from "./types";

const HIBP_RANGE_API = "https://api.pwnedpasswords.com/range/";

async function sha1HexUpper(input: string): Promise<string> {
  const bytes = new TextEncoder().encode(input);
  const digest = await crypto.subtle.digest("SHA-1", bytes);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();
}

/**
 * Checks active entries against Have I Been Pwned using k-Anonymity.
 * Only the first 5 characters of each SHA-1 hash are transmitted; raw passwords
 * and full hashes never leave the device.
 */
export async function checkVaultBreaches(
  entries: EntryDto[],
  onProgress?: (checked: number, total: number) => void
): Promise<Record<string, number>> {
  const targets = entries.filter((e) => e.category !== "Notes" && e.password.length > 0);
  const hashed: Array<{ id: string; prefix: string; suffix: string }> = [];
  const prefixCache = new Map<string, Map<string, number>>();

  for (const entry of targets) {
    const hash = await sha1HexUpper(entry.password);
    hashed.push({
      id: entry.id,
      prefix: hash.slice(0, 5),
      suffix: hash.slice(5),
    });
  }

  const uniquePrefixes = [...new Set(hashed.map((h) => h.prefix))];
  let completed = 0;

  for (const prefix of uniquePrefixes) {
    const res = await fetch(`${HIBP_RANGE_API}${prefix}`, {
      headers: { "Add-Padding": "true" },
    });
    if (!res.ok) {
      throw new Error(`HIBP service returned HTTP ${res.status}.`);
    }
    const text = await res.text();
    const map = new Map<string, number>();
    for (const line of text.split(/\r?\n/)) {
      const [suffix, countRaw] = line.split(":");
      if (suffix && countRaw) {
        const count = Number.parseInt(countRaw.trim(), 10);
        if (!Number.isNaN(count) && count > 0) {
          map.set(suffix.trim().toUpperCase(), count);
        }
      }
    }
    prefixCache.set(prefix, map);
    completed += 1;
    onProgress?.(completed, uniquePrefixes.length);
  }

  const breached: Record<string, number> = {};
  for (const item of hashed) {
    const count = prefixCache.get(item.prefix)?.get(item.suffix);
    if (count && count > 0) {
      breached[item.id] = count;
    }
  }
  return breached;
}
