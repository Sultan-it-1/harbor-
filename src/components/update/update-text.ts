import { t } from "@/lib/i18n/translate";
import type { UpdateState } from "@/lib/updater/use-update";

/** What went wrong with an update, in the app's language. */
export function updateErrorText(u: UpdateState): string {
  if (u.failedAt === "download") {
    return /SHA-256/.test(u.error ?? "")
      ? t("The download didn't match the release's checksum, so it wasn't installed. Try again.")
      : t("The update didn't finish downloading. Check your internet connection and try again.");
  }
  if (u.failedAt === "install") return t("Couldn't start the installer. Try again.");
  return u.busy
    ? t("GitHub is limiting checks from your network right now. Try again in a little while.")
    : t("Check your internet connection and try again.");
}

export function megabytes(bytes: number): string {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
