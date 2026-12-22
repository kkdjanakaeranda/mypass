const LATEST_RELEASE_API =
  "https://api.github.com/repos/kkdjanakaeranda/mypass/releases/latest";
const FALLBACK_DOWNLOAD_URL =
  "https://github.com/kkdjanakaeranda/mypass/releases/latest/download/MyPass-Setup.exe";

export interface UpdateInfo {
  version: string;
  releaseUrl: string;
  downloadUrl: string;
}

function parseSemver(raw: string): [number, number, number] | null {
  const cleaned = raw.trim().replace(/^v/i, "").split("-")[0] ?? "";
  const parts = cleaned.split(".").map((n) => Number.parseInt(n, 10));
  if (parts.length < 3 || parts.some((n) => Number.isNaN(n))) return null;
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
}

export function isNewerVersion(latest: string, current: string): boolean {
  const l = parseSemver(latest);
  const c = parseSemver(current);
  if (!l || !c) return false;
  if (l[0] !== c[0]) return l[0] > c[0];
  if (l[1] !== c[1]) return l[1] > c[1];
  return l[2] > c[2];
}

/**
 * Checks GitHub Releases for a newer MyPass version.
 * Sends zero vault or user data; returns `null` when up to date or offline.
 */
export async function checkLatestRelease(currentVersion: string): Promise<UpdateInfo | null> {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 6000);
  try {
    const res = await fetch(LATEST_RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
    });
    if (!res.ok) return null;
    const data = (await res.json()) as {
      tag_name?: string;
      html_url?: string;
      assets?: Array<{ name?: string; browser_download_url?: string }>;
    };
    const tag = data.tag_name ?? "";
    if (!tag || !isNewerVersion(tag, currentVersion)) return null;

    const installerAsset = data.assets?.find(
      (a) => a.name === "MyPass-Setup.exe" || a.name?.startsWith("MyPass-Setup-")
    );
    return {
      version: tag.replace(/^v/i, ""),
      releaseUrl: data.html_url ?? "https://github.com/kkdjanakaeranda/mypass/releases/latest",
      downloadUrl: installerAsset?.browser_download_url ?? FALLBACK_DOWNLOAD_URL,
    };
  } catch {
    return null;
  } finally {
    clearTimeout(timeout);
  }
}
