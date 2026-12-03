import { Channel, invoke } from "@tauri-apps/api/core";

export type DownloadProgress = {
  receivedBytes: number;
  totalBytes: number | null;
  ratio: number;
};

export type DownloadHandle = {
  promise: Promise<void>;
  abort: () => void;
};

type DownloadEvent =
  | { kind: "started"; total: number | null; resumed: number }
  | { kind: "progress"; received: number; total: number | null }
  | { kind: "done"; received: number }
  | { kind: "error"; message: string; code?: string | null; http?: number | null }
  | { kind: "canceled"; received: number };

/** A failed download: `code` is what download.rs says went wrong ("expired", "refused",
 *  "network", "server", "timeout", "not_media", "placeholder", "no_space", "http_error"). */
export type DownloadError = Error & { code?: string; http?: number };

export type StartOptions = {
  /** The stream's own headers (a debrid or addon link that needs them). */
  headers?: Record<string, string>;
  /** A whole file smaller than this is a placeholder clip, not the video: refused. */
  minBytes?: number;
  /** The size the .part was started for: a fresh link to another file starts over. */
  expectTotal?: number | null;
};

/**
 * Desktop: downloads `url` to `destPath` in the app (download.rs). What an earlier run left in
 * `<destPath>.part` is kept and the rest is asked for with a Range request, so the same id and
 * path carry on where a paused, failed or interrupted download stopped.
 */
export function startDownload(
  id: string,
  url: string,
  destPath: string,
  onProgress: (p: DownloadProgress) => void,
  opts: StartOptions = {},
): DownloadHandle {
  if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
    try {
      const a = document.createElement("a");
      a.href = url;
      a.download = destPath.split(/[\\/]/).pop() || "download";
      a.target = "_blank";
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
    } catch {}
    return {
      promise: Promise.resolve(),
      abort: () => {},
    };
  }

  let settle = () => {};
  let fail = (_e: Error) => {};
  const promise = new Promise<void>((res, rej) => {
    settle = res;
    fail = rej;
  });

  const emit = (received: number, total: number | null) =>
    onProgress({
      receivedBytes: received,
      totalBytes: total,
      ratio: total ? Math.min(1, received / total) : 0,
    });

  const channel = new Channel<DownloadEvent>();
  channel.onmessage = (ev) => {
    switch (ev.kind) {
      case "started":
        emit(ev.resumed, ev.total);
        break;
      case "progress":
        emit(ev.received, ev.total);
        break;
      case "done":
        emit(ev.received, ev.received);
        settle();
        break;
      case "canceled": {
        const e = new Error("Download canceled");
        e.name = "AbortError";
        fail(e);
        break;
      }
      case "error": {
        const e: DownloadError = new Error(ev.message);
        if (ev.code) e.code = ev.code;
        if (ev.http) e.http = ev.http;
        fail(e);
        break;
      }
    }
  };

  const headers = opts.headers && Object.keys(opts.headers).length > 0 ? opts.headers : null;
  invoke("download_start", {
    id,
    url,
    dest: destPath,
    headers,
    minBytes: opts.minBytes && opts.minBytes > 0 ? opts.minBytes : null,
    expectTotal: opts.expectTotal && opts.expectTotal > 0 ? opts.expectTotal : null,
    onEvent: channel,
  }).catch((e: unknown) => {
    // The "error" event carries the reason's code; the command's own answer can arrive first.
    const err = e instanceof Error ? e : new Error(String(e));
    window.setTimeout(() => fail(err), 300);
  });

  return {
    promise,
    abort: () => {
      void invoke("download_cancel", { id });
    },
  };
}
