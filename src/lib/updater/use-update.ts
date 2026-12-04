/**
 * Updates for the Windows app, from this repository's releases on GitHub (the Android app has its
 * own: android-update.ts). Every build of main is published as a release tagged
 * `windows-v<version>-<build>` with `harbor-windows-setup.exe` and its SHA-256 in the notes; a
 * newer version, or the same version with a higher build number, is offered. The installer
 * downloads inside the app, is checked against that SHA-256 and runs in passive mode: it installs
 * over this copy and starts Harbor again (src-tauri/src/app_update.rs).
 */
import { useSyncExternalStore } from "react";
import { APP_BUILD, APP_VERSION_LABEL } from "@/lib/build-info";
import { isWindowsDesktop } from "@/lib/platform";

/** Where the Windows app's releases are published. */
export const RELEASES_REPO = "Sultan-it-1/harbor-";
export const RELEASES_URL = `https://github.com/${RELEASES_REPO}/releases`;
const INSTALLER = "harbor-windows-setup.exe";
const TAG_RX = /^windows-v(\d+(?:\.\d+)*)-(\d+)$/;

const DISMISS_KEY = "harbor.update.dismissed";
const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

/** In-app updates: the Windows app only (the releases carry a Windows installer). */
export const UPDATES_AVAILABLE = typeof window !== "undefined" && isWindowsDesktop();

export type UpdateStatus =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "downloaded"
  | "installing"
  | "uptodate"
  | "error";

export type UpdateState = {
  status: UpdateStatus;
  /** The installed version ("1.3.0.14": the version, then the build number). */
  current: string;
  /** The newer release's version, once one is found. */
  version: string | null;
  notes: string | null;
  progress: number;
  downloadedBytes: number;
  totalBytes: number;
  error: string | null;
  /** The last check failed because GitHub is limiting requests from this network. */
  busy: boolean;
  /** What [error] is about. */
  failedAt: "check" | "download" | "install" | null;
  manualCheck: boolean;
  dismissed: string | null;
  panelOpen: boolean;
};

/** A release that can be installed. */
type Release = { version: string; build: number; label: string; url: string; sha256: string | null; size: number };

function readDismissed(): string | null {
  try {
    return localStorage.getItem(DISMISS_KEY);
  } catch {
    return null;
  }
}

let state: UpdateState = {
  status: "idle",
  current: APP_VERSION_LABEL,
  version: null,
  notes: null,
  progress: 0,
  downloadedBytes: 0,
  totalBytes: 0,
  error: null,
  busy: false,
  failedAt: null,
  manualCheck: false,
  dismissed: typeof window !== "undefined" ? readDismissed() : null,
  panelOpen: false,
};

let found: Release | null = null;
const listeners = new Set<() => void>();

function set(patch: Partial<UpdateState>): void {
  state = { ...state, ...patch };
  for (const fn of listeners) fn();
}

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

function snapshot(): UpdateState {
  return state;
}

export function useUpdate(): UpdateState {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

export function updateAvailable(s: UpdateState): boolean {
  return s.status === "available" || s.status === "downloading" || s.status === "downloaded";
}

/** -1, 0 or 1 as version [a] is older than, the same as, or newer than [b] ("1.2.3"). */
function compareVersions(a: string, b: string): number {
  const pa = a.split(".").map((x) => Number.parseInt(x, 10) || 0);
  const pb = b.split(".").map((x) => Number.parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d < 0 ? -1 : 1;
  }
  return 0;
}

/** [r] is newer than version [version] build [build]. A build without a number (0: built on a
 *  computer, not by the release workflow) is compared by version only. */
function isNewer(r: { version: string; build: number }, version: string, build: number): boolean {
  const c = compareVersions(r.version, version);
  if (c !== 0) return c > 0;
  return build > 0 && r.build > build;
}

/** The check failed; [busy]: GitHub is limiting requests from this network (403 / 429). */
class CheckFailed extends Error {
  constructor(
    readonly busy: boolean,
    message: string,
  ) {
    super(message);
  }
}

type GhRelease = {
  tag_name?: string;
  draft?: boolean;
  prerelease?: boolean;
  body?: string | null;
  assets?: Array<{ name?: string; browser_download_url?: string; size?: number; digest?: string | null }>;
};

/** The newest Windows release (not a pre-release: those are builds of other branches). */
async function newestRelease(): Promise<Release | null> {
  const res = await fetch(`https://api.github.com/repos/${RELEASES_REPO}/releases?per_page=50`, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!res.ok) throw new CheckFailed(res.status === 403 || res.status === 429, `GitHub answered HTTP ${res.status}`);
  const list = (await res.json()) as GhRelease[];
  let best: Release | null = null;
  for (const rel of Array.isArray(list) ? list : []) {
    if (rel.draft || rel.prerelease) continue;
    const m = TAG_RX.exec(rel.tag_name ?? "");
    if (!m) continue;
    const asset = rel.assets?.find((a) => a.name === INSTALLER);
    if (!asset?.browser_download_url) continue;
    const sha =
      (rel.body ?? "").match(/SHA-256:\s*`?([0-9a-f]{64})/i)?.[1] ??
      (asset.digest?.startsWith("sha256:") ? asset.digest.slice(7) : null);
    const r: Release = {
      version: m[1],
      build: Number(m[2]),
      label: `${m[1]}.${m[2]}`,
      url: asset.browser_download_url,
      sha256: sha,
      size: asset.size ?? 0,
    };
    if (!best || isNewer(r, best.version, best.build)) best = r;
  }
  return best;
}

/** Looks for a newer release. [manual]: asked from Settings or the update card. */
export async function checkForUpdate(manual = false): Promise<void> {
  if (!UPDATES_AVAILABLE) return;
  const prev = state.status;
  if (prev === "checking" || prev === "downloading" || prev === "installing") return;
  // A download that's ready stays ready; only a check asked for replaces it.
  if (prev === "downloaded" && !manual) return;
  set({ status: "checking", manualCheck: manual, error: null, busy: false, failedAt: null });
  try {
    const r = await newestRelease();
    if (!r || !isNewer(r, __APP_VERSION__, APP_BUILD)) {
      found = null;
      set({ status: "uptodate", version: null, notes: null });
      return;
    }
    found = r;
    const dismissed = readDismissed();
    set({
      status: "available",
      version: r.label,
      notes: null,
      progress: 0,
      downloadedBytes: 0,
      totalBytes: r.size,
      dismissed,
      panelOpen: manual || dismissed !== r.label,
    });
  } catch (e) {
    set({
      // A check made by itself that fails stays quiet (and keeps an update it already found);
      // Settings says so when asked.
      status: manual ? "error" : prev === "available" && found ? "available" : "idle",
      error: e instanceof Error ? e.message : String(e),
      busy: e instanceof CheckFailed && e.busy,
      failedAt: "check",
    });
  }
}

export async function downloadUpdate(): Promise<void> {
  const r = found;
  if (!r || state.status === "downloading" || state.status === "installing") return;
  if (!r.sha256) {
    set({ status: "error", error: "The release has no SHA-256 to check the download against.", failedAt: "download", panelOpen: true });
    return;
  }
  set({ status: "downloading", progress: 0, downloadedBytes: 0, totalBytes: r.size, error: null, busy: false, failedAt: null });
  try {
    const { invoke, Channel } = await import("@tauri-apps/api/core");
    const onProgress = new Channel<{ downloaded: number; total: number }>();
    onProgress.onmessage = (p) => {
      const total = p.total || r.size;
      set({ downloadedBytes: p.downloaded, totalBytes: total, progress: total > 0 ? Math.min(1, p.downloaded / total) : 0 });
    };
    await invoke("app_update_download", { url: r.url, sha256: r.sha256, onProgress });
    set({ status: "downloaded", progress: 1 });
  } catch (e) {
    set({ status: "error", error: String(e), failedAt: "download", panelOpen: true });
  }
}

/** Runs the downloaded installer; Harbor closes, and the installer starts the new version. */
export async function installUpdate(): Promise<void> {
  if (state.status !== "downloaded") return;
  set({ status: "installing", error: null, failedAt: null });
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("close_aux_windows").catch(() => {});
    await invoke("app_update_install");
  } catch (e) {
    // The download is still there: installing can be tried again.
    set({ status: "error", error: String(e), failedAt: "install", panelOpen: true });
  }
}

export function openUpdatePanel(): void {
  set({ panelOpen: true });
}

export function closeUpdatePanel(): void {
  set({ panelOpen: false });
}

export function dismissUpdate(): void {
  if (state.version) {
    try {
      localStorage.setItem(DISMISS_KEY, state.version);
    } catch {
      /* private mode */
    }
  }
  set({ dismissed: state.version, panelOpen: false });
}

export function clearStagedUpdate(): void {
  found = null;
  set({
    status: "idle",
    version: null,
    notes: null,
    progress: 0,
    downloadedBytes: 0,
    totalBytes: 0,
    error: null,
    busy: false,
    failedAt: null,
    panelOpen: false,
  });
}

let started = false;
/** Looks at startup, then every few hours. */
export function startUpdateWatcher(): void {
  if (started || !UPDATES_AVAILABLE) return;
  started = true;
  void checkForUpdate(false);
  window.setInterval(() => void checkForUpdate(false), CHECK_INTERVAL_MS);
}
