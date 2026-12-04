import { ArrowDownToLine, CheckCircle2, ExternalLink, Loader2, RefreshCw, RotateCw } from "lucide-react";
import { useEffect, useState } from "react";
import { androidApi } from "@/lib/android";
import { useT } from "@/lib/i18n";
import { checkAndroidUpdate, startAndroidUpdate, useAndroidUpdate } from "@/lib/updater/android-update";
import {
  checkForUpdate,
  downloadUpdate,
  installUpdate,
  RELEASES_URL,
  UPDATES_AVAILABLE,
  useUpdate,
} from "@/lib/updater/use-update";
import { megabytes, updateErrorText } from "@/components/update/update-text";
import { openUrl } from "@/lib/window";

/**
 * The app's updates, at the top of the Settings page: the installed version, a check for a newer
 * one (also made by itself now and then) and the new version. On Android the download opens in
 * the browser and installs from there; on Windows it downloads here and installs over this copy.
 */
export function AppUpdateCard() {
  if (androidApi()) return <AndroidUpdateCard />;
  if (UPDATES_AVAILABLE) return <WindowsUpdateCard />;
  return null;
}

function AndroidUpdateCard() {
  const t = useT();
  const u = useAndroidUpdate();
  const [showNotes, setShowNotes] = useState(false);
  const [started, setStarted] = useState(false);

  // Opening Settings looks for a new version (no more than every few hours by itself).
  useEffect(() => {
    void checkAndroidUpdate(false);
  }, []);

  const available = u.status === "available";

  return (
    <div
      className={`flex flex-col gap-3 rounded-2xl p-4 ${
        available ? "bg-accent-soft shadow-[inset_0_0_0_1px_var(--color-accent)]" : "bg-elevated/60 shadow-[inset_0_0_0_1px_var(--color-edge-soft)]"
      }`}
    >
      <div className="flex items-center gap-3">
        <span
          className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl ${
            available ? "bg-accent text-canvas" : "bg-canvas/60 text-ink-subtle"
          }`}
        >
          {u.status === "uptodate" ? <CheckCircle2 size={20} strokeWidth={1.8} /> : <ArrowDownToLine size={20} strokeWidth={1.8} />}
        </span>
        <div className="min-w-0 flex-1">
          <p className="text-[14.5px] font-semibold text-ink">
            {available && u.latest ? t("Harbor {version} available", { version: u.latest }) : t("Updates")}
          </p>
          {/* One line whatever it says, so the card keeps its height while checking (the list
              under it used to jump on every tap). */}
          <p className="truncate text-[12.5px] text-ink-muted">
            {u.status === "checking"
              ? t("Checking…")
              : u.status === "uptodate"
                ? `${t("Up to date")} · ${u.current}`
                : u.status === "error"
                  ? t("Couldn't check for updates.")
                  : available
                    ? t("You have {version}.", { version: u.current })
                    : `Harbor ${u.current}`}
          </p>
        </div>
        {!available && (
          <button
            type="button"
            onClick={() => void checkAndroidUpdate(true)}
            disabled={u.status === "checking"}
            className="flex h-9 shrink-0 items-center gap-1.5 rounded-full bg-canvas/70 px-3 text-[12.5px] font-semibold text-ink shadow-[inset_0_0_0_1px_var(--color-edge-soft)] disabled:opacity-60"
          >
            {u.status === "checking" ? <Loader2 size={14} className="animate-spin" /> : <RefreshCw size={14} strokeWidth={2} />}
            {t("Check for updates")}
          </button>
        )}
      </div>

      {u.status === "error" && (
        <p className="text-[12px] leading-relaxed text-danger">
          {u.busy
            ? t("GitHub is limiting checks from your network right now. Try again in a little while.")
            : t("Check your internet connection and try again.")}
        </p>
      )}

      {available && u.notes && (
        <div className="flex flex-col gap-1.5">
          <button
            type="button"
            onClick={() => setShowNotes((v) => !v)}
            className="w-fit text-[12.5px] font-semibold text-ink underline-offset-2 hover:underline"
          >
            {t("What's new")}
          </button>
          {showNotes && (
            <p className="max-h-48 overflow-y-auto whitespace-pre-line rounded-xl bg-canvas/50 p-3 text-[12.5px] leading-relaxed text-ink-muted">
              {u.notes}
            </p>
          )}
        </div>
      )}

      {available && (
        <>
          <button
            type="button"
            onClick={() => {
              startAndroidUpdate();
              setStarted(true);
            }}
            className="flex h-11 items-center justify-center gap-2 rounded-xl bg-ink text-[14px] font-semibold text-canvas active:scale-[0.99]"
          >
            <ArrowDownToLine size={16} strokeWidth={2.2} />
            {t("Update")}
          </button>
          {started && (
            <p className="text-[12.5px] leading-relaxed text-ink-muted">
              {t("The download opens in your browser. When it's done, open it to install the new version over this one.")}
            </p>
          )}
        </>
      )}
    </div>
  );
}

/** The Windows app's card: the same look as Android's, the download and install done here. */
function WindowsUpdateCard() {
  const t = useT();
  const u = useUpdate();
  const offered = u.status === "available" || u.status === "downloading" || u.status === "downloaded" || u.status === "installing";
  const checking = u.status === "checking";
  const pct = Math.round(u.progress * 100);

  return (
    <div
      className={`flex flex-col gap-3 rounded-2xl p-4 ${
        offered ? "bg-accent-soft shadow-[inset_0_0_0_1px_var(--color-accent)]" : "bg-elevated/60 shadow-[inset_0_0_0_1px_var(--color-edge-soft)]"
      }`}
    >
      <div className="flex items-center gap-3">
        <span
          className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl ${
            offered ? "bg-accent text-canvas" : "bg-canvas/60 text-ink-subtle"
          }`}
        >
          {u.status === "uptodate" ? (
            <CheckCircle2 size={20} strokeWidth={1.8} />
          ) : u.status === "installing" ? (
            <Loader2 size={20} className="animate-spin" />
          ) : (
            <ArrowDownToLine size={20} strokeWidth={1.8} />
          )}
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate text-[14.5px] font-semibold text-ink">
            {offered && u.version ? t("Harbor {version} available", { version: u.version }) : t("Updates")}
          </p>
          <p className="truncate text-[12.5px] text-ink-muted">
            {checking
              ? t("Checking…")
              : u.status === "uptodate"
                ? `${t("Up to date")} · ${u.current}`
                : u.status === "error" && u.failedAt === "check"
                  ? t("Couldn't check for updates.")
                  : u.status === "downloading"
                    ? t("Downloading {pct}%", { pct })
                    : u.status === "downloaded"
                      ? t("Download complete")
                      : u.status === "installing"
                        ? t("Installing. Harbor will restart.")
                        : offered || u.status === "error"
                          ? t("You have {version}.", { version: u.current })
                          : `Harbor ${u.current}`}
          </p>
        </div>
      </div>

      {u.status === "error" && <p className="text-[12px] leading-relaxed text-danger">{updateErrorText(u)}</p>}

      {u.status === "downloading" && (
        <div className="flex flex-col gap-1.5">
          <div className="h-1.5 overflow-hidden rounded-full bg-canvas/60">
            <div
              className={`h-full rounded-full bg-accent transition-[width] duration-300 ${u.totalBytes > 0 ? "" : "w-2/5 animate-pulse"}`}
              style={u.totalBytes > 0 ? { width: `${Math.max(4, pct)}%` } : undefined}
            />
          </div>
          {u.totalBytes > 0 && (
            <p className="text-[11.5px] text-ink-muted">
              {t("{done} of {total}", { done: megabytes(u.downloadedBytes), total: megabytes(u.totalBytes) })}
            </p>
          )}
        </div>
      )}

      {u.status === "available" ? (
        <button
          type="button"
          onClick={() => void downloadUpdate()}
          className="flex h-10 items-center justify-center gap-2 rounded-xl bg-ink text-[13.5px] font-semibold text-canvas active:scale-[0.99]"
        >
          <ArrowDownToLine size={16} strokeWidth={2.2} />
          {t("Update")}
        </button>
      ) : u.status === "downloaded" ? (
        <button
          type="button"
          onClick={() => void installUpdate()}
          className="flex h-10 items-center justify-center gap-2 rounded-xl bg-ink text-[13.5px] font-semibold text-canvas active:scale-[0.99]"
        >
          <RotateCw size={16} strokeWidth={2.2} />
          {t("Install & restart")}
        </button>
      ) : u.status !== "downloading" && u.status !== "installing" ? (
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void checkForUpdate(true)}
            disabled={checking}
            className="flex h-9 flex-1 items-center justify-center gap-1.5 rounded-full bg-canvas/70 px-3 text-[12.5px] font-semibold text-ink shadow-[inset_0_0_0_1px_var(--color-edge-soft)] disabled:opacity-60"
          >
            {checking ? <Loader2 size={14} className="animate-spin" /> : <RefreshCw size={14} strokeWidth={2} />}
            {u.status === "error" ? t("Try again") : t("Check for updates")}
          </button>
          <button
            type="button"
            onClick={() => void openUrl(RELEASES_URL)}
            title={t("Releases on GitHub")}
            aria-label={t("Releases on GitHub")}
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-canvas/70 text-ink-subtle shadow-[inset_0_0_0_1px_var(--color-edge-soft)] transition-colors hover:text-ink"
          >
            <ExternalLink size={14} strokeWidth={2} />
          </button>
        </div>
      ) : null}
    </div>
  );
}
