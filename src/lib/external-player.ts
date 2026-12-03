import { invoke } from "@tauri-apps/api/core";
import { isWeb, isWindowsDesktop } from "@/lib/platform";

/** "system" is the system's default app for the address (the Windows default on Windows). */
export type ExternalPlayerId = "vlc" | "mpv" | "potplayer" | "mpc-hc" | "system";

export type ExternalPlayer = {
  id: ExternalPlayerId;
  /** Product name, shown as is (not translated). Empty for "system". */
  name: string;
  /** Where the program was found, shown as a hint. */
  path?: string;
  /**
   * "system" only: whether the system's default app can be given a network stream. On
   * Windows a stream goes to the app Windows plays video files with, and there may be none
   * that takes an address (only a browser or a Store app). Left out where it isn't known.
   */
  streams?: boolean;
};

/**
 * Opens the video playing now in another app, as the player view hands it to its controls.
 * `opensStream` says whether that is a network stream rather than a file on this computer;
 * it is missing where that isn't known (the HDR overlay window only passes the pick on).
 */
export type ExternalOpener = ((player: ExternalPlayer) => void | Promise<void>) & {
  opensStream?: () => boolean;
};

export type ExternalOpenRequest = {
  player: ExternalPlayerId;
  url: string;
  title?: string;
  /** Where to start, when the player supports it. Left out for live streams. */
  startSec?: number;
  headers?: Record<string, string>;
};

const LAST_KEY = "harbor.external-player.last";

export const SYSTEM_PLAYER: ExternalPlayer = { id: "system", name: "" };

/** Starting another app needs the desktop shell: the web build and the Android app have none. */
export function externalPlayersSupported(): boolean {
  return !isWeb();
}

/** Label for the system's default app: Windows users know it as the Windows default. */
export function systemPlayerLabel(t: (key: string) => string): string {
  return isWindowsDesktop() ? t("Windows default") : t("System default");
}

export function externalPlayerLabel(p: ExternalPlayer, t: (key: string) => string): string {
  return p.id === "system" ? systemPlayerLabel(t) : p.name;
}

/**
 * A file on this computer, as the player gets it: a plain path ("C:\…", "\\server\…", "/…")
 * or a file:// address. Anything else is a network stream.
 */
export function isLocalFileAddress(url: string): boolean {
  const s = url.trim();
  return /^file:\/\//i.test(s) || /^[a-z]:[\\/]/i.test(s) || s.startsWith("\\\\") || s.startsWith("/");
}

/**
 * Whether a player can be picked for what is playing: the system's default app is left out
 * for a stream when it can't open one. `stream` is undefined where that isn't known.
 */
export function externalPlayerUsable(p: ExternalPlayer, stream: boolean | undefined): boolean {
  return !(p.id === "system" && stream === true && p.streams === false);
}

let lastFound: ExternalPlayer[] | null = null;

/** The installed players, then the system's default app: from the list on Windows (where it
 * says whether it takes streams), otherwise always offered. */
function withSystemPlayer(found: ExternalPlayer[]): ExternalPlayer[] {
  const system = found.find((p) => p.id === "system");
  return [...found.filter((p) => p.id !== "system"), system ?? SYSTEM_PLAYER];
}

/** The last list found, so a menu can show it at once while it looks again. */
export function knownExternalPlayers(): ExternalPlayer[] | null {
  return lastFound ? withSystemPlayer(lastFound) : null;
}

/** Installed players, then the system's default app, which is always there. */
export async function listExternalPlayers(): Promise<ExternalPlayer[]> {
  try {
    lastFound = await invoke<ExternalPlayer[]>("external_players_list");
  } catch {
    lastFound = lastFound ?? [];
  }
  return withSystemPlayer(lastFound);
}

export async function openInExternalPlayer(req: ExternalOpenRequest): Promise<void> {
  await invoke("external_player_open", { args: req });
}

export function readLastExternalPlayer(): ExternalPlayerId | null {
  try {
    const v = localStorage.getItem(LAST_KEY);
    return v === "vlc" || v === "mpv" || v === "potplayer" || v === "mpc-hc" || v === "system" ? v : null;
  } catch {
    return null;
  }
}

export function rememberExternalPlayer(id: ExternalPlayerId): void {
  try {
    localStorage.setItem(LAST_KEY, id);
  } catch {
    /* storage full or blocked: only the "last used" mark is lost */
  }
}
