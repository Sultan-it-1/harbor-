import { androidOpenExternal } from "@/lib/android";
import { openUrl as tauriOpenUrl } from "@tauri-apps/plugin-opener";
import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

const win: Window | null = isTauri() ? getCurrentWindow() : null;

const IS_MAC =
  typeof navigator !== "undefined" && /Mac|iP(hone|ad|od)/.test(navigator.platform || navigator.userAgent);

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// The player controls drawn over an HDR picture live in their own window (harbor-hdr-overlay),
// which may not move, resize or close itself: its window buttons act on the main window, which
// carries them out (hdr-stage-bridge.tsx).
const IN_HDR_OVERLAY = win?.label === "harbor-hdr-overlay";
function toMainWindow(op: "minimize" | "toggle-maximize" | "close") {
  void invoke("hdr_overlay_emit_action", { event: "hdr-stage://window", payload: { op } }).catch(() => {});
}

export const minimize = () => (IN_HDR_OVERLAY ? toMainWindow("minimize") : win?.minimize());

export const toggleMaximize = async () => {
  if (!win) return;
  if (IN_HDR_OVERLAY) {
    toMainWindow("toggle-maximize");
    return;
  }
  if (IS_MAC) {
    const fs = await win.isFullscreen().catch(() => false);
    await win.setFullscreen(!fs).catch(() => {});
    return;
  }
  await win.toggleMaximize().catch(() => {});
};

export const close = () => (IN_HDR_OVERLAY ? toMainWindow("close") : win?.close());

export type ResizeDir =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

export function startResize(direction: ResizeDir) {
  win?.startResizeDragging(direction).catch(() => {});
}

export function useMaximized(): boolean {
  const [maxed, setMaxed] = useState(false);
  useEffect(() => {
    if (!win) return;
    let cancelled = false;
    let timer: number | null = null;
    const check = () => {
      (IS_MAC ? win.isFullscreen() : win.isMaximized()).then(
        (v) => {
          if (!cancelled) setMaxed(v);
        },
        () => {},
      );
    };
    check();
    const schedule = () => {
      if (timer != null) return;
      timer = window.setTimeout(() => {
        timer = null;
        check();
      }, 150);
    };
    const unlisten = win.onResized(schedule);
    return () => {
      cancelled = true;
      if (timer != null) window.clearTimeout(timer);
      unlisten.then((fn) => fn());
    };
  }, []);
  return maxed;
}

export function openUrl(url: string) {
  if (!url) return;
  if (isTauri()) {
    tauriOpenUrl(url).catch(() => {
      invoke("browser_open", { url }).catch(() => {
        try {
          window.open(url, "_blank", "noopener,noreferrer");
        } catch {
          /* swallow */
        }
      });
    });
    return;
  }
  // Android app: hand the link to Android (browser / the app that owns it) directly.
  if (androidOpenExternal(url)) return;
  try {
    window.open(url, "_blank", "noopener,noreferrer");
  } catch {
    /* swallow */
  }
}

// Hosts that aggressively block iframe embedding (X-Frame-Options DENY,
// bot/captcha challenges, etc.). For these, skip the viewport — open
// in the user's real browser instead, like a normal link.
const IFRAME_HOSTILE_HOSTS = [
  "imdb.com",
  "www.imdb.com",
  "m.imdb.com",
  "youtube.com",
  "www.youtube.com",
  "accounts.google.com",
  "github.com",
  "x.com",
  "twitter.com",
];

function isIframeHostile(url: string): boolean {
  try {
    const host = new URL(url).hostname.toLowerCase();
    return IFRAME_HOSTILE_HOSTS.some((h) => host === h || host.endsWith(`.${h}`));
  } catch {
    return false;
  }
}

export function openInAppBrowser(url: string, title?: string) {
  if (!url) return;
  if (isIframeHostile(url)) {
    openUrl(url);
    return;
  }
  if (typeof window !== "undefined") {
    window.dispatchEvent(
      new CustomEvent("harbor:open-embed-viewport", { detail: { url, title } }),
    );
  }
}
