// Desktop: pressing Play on a title or an episode that is saved in Downloads plays the file on
// disk instead of opening the source picker (the Android app plays its saved copy the same way).
// The downloads store registers the lookup when it loads; this module stays tiny so the view
// stack (lib/view.tsx) can ask without pulling the whole store in.
import type { Meta } from "@/lib/cinemeta";
import type { PlayEpisode, PlayerSrc } from "@/lib/view";

/** null: nothing saved (decided at once); a promise: a saved copy that is checked on disk. */
type Lookup = (meta: Meta, episode?: PlayEpisode) => Promise<PlayerSrc | null> | null;

let lookup: Lookup | null = null;

export function registerSavedCopyLookup(fn: Lookup): void {
  lookup = fn;
}

/**
 * The finished download of this title / episode as a player source. null right away when there
 * is none (Android, the web, nothing saved); otherwise a promise that is null when its file is
 * gone, so the caller falls back to the source picker.
 */
export function savedCopyFor(meta: Meta, episode?: PlayEpisode): Promise<PlayerSrc | null> | null {
  try {
    return lookup ? lookup(meta, episode) : null;
  } catch {
    return null;
  }
}
