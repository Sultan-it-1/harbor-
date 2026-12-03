import { getActiveProfile, updateActiveProfileConfig, type SaveResult } from "./player-chrome-profiles";

export type PlayerSlot =
  | "top-left"
  | "top-right"
  | "seek-leading"
  | "seek-trailing"
  | "bottom-left"
  | "bottom-center"
  | "bottom-right";

export type PlayerControlId =
  | "back"
  | "title-info"
  | "time-start"
  | "time-end"
  | "volume"
  | "dvr"
  | "download"
  | "prev-episode"
  | "seek-back"
  | "play-pause"
  | "seek-forward"
  | "next-episode"
  | "pick-another"
  | "audio-menu"
  | "subtitle-menu"
  | "speed-menu"
  | "aspect-menu"
  | "anime4k-menu"
  | "hdr-toggle"
  | "draw-toggle"
  | "screenshot"
  | "pip"
  | "cast"
  | "external-player"
  | "fullscreen"
  | "window-controls";

export type PanelId = "avatars" | "chat" | "episodes";
export type PanelCorner = "top-left" | "top-right" | "bottom-left" | "bottom-right";

export type PanelConfig = {
  corner: PanelCorner;
  hidden?: boolean;
};

export const PANELS: readonly PanelId[] = ["avatars", "chat", "episodes"];

export type PanelPlacementMode = "corner" | "side";

export const PANEL_META: Record<
  PanelId,
  { label: string; defaultCorner: PanelCorner; placementMode: PanelPlacementMode }
> = {
  avatars: { label: "Viewer avatars", defaultCorner: "top-right", placementMode: "corner" },
  chat: { label: "Chat", defaultCorner: "bottom-left", placementMode: "corner" },
  episodes: { label: "Next-up episodes tab", defaultCorner: "top-right", placementMode: "side" },
};

export const PANEL_CORNERS: readonly PanelCorner[] = [
  "top-left",
  "top-right",
  "bottom-left",
  "bottom-right",
];

export type ControlVariant = "auto" | "full" | "condensed";

export type PlayerControlConfig = {
  id: PlayerControlId;
  slot: PlayerSlot;
  order: number;
  hidden?: boolean;
  variant?: ControlVariant;
};

export const VARIANT_AWARE_CONTROLS: readonly PlayerControlId[] = [
  "prev-episode",
  "next-episode",
];

export function isVariantAware(id: PlayerControlId): boolean {
  return VARIANT_AWARE_CONTROLS.includes(id);
}

export type VolumeStyle = "slider" | "stepper" | "icon-only";
export type TimeFormat = "start-end" | "remaining" | "elapsed-only";

export type CustomIconMap = Record<string, string>;

export const CONTROL_STATES: Partial<Record<PlayerControlId, readonly string[]>> = {
  "play-pause": ["playing", "paused"],
  "fullscreen": ["fullscreen", "windowed"],
  "draw-toggle": ["active", "inactive"],
  cast: ["connected", "idle"],
  dvr: ["recording", "idle"],
  pip: ["active", "inactive"],
  download: ["idle", "downloading", "complete", "error"],
};

export const STATE_LABEL: Record<string, string> = {
  playing: "Playing",
  paused: "Paused",
  fullscreen: "Fullscreen",
  windowed: "Windowed",
  active: "Active",
  inactive: "Inactive",
  connected: "Connected",
  idle: "Idle",
  recording: "Recording",
  downloading: "Downloading",
  complete: "Complete",
  error: "Error",
};

export function controlStates(id: PlayerControlId): readonly string[] {
  return CONTROL_STATES[id] ?? [];
}

export function iconKey(id: PlayerControlId, state?: string): string {
  return state ? `${id}:${state}` : id;
}

export function getCustomIcon(
  map: CustomIconMap | undefined,
  id: PlayerControlId,
  state?: string,
): string | undefined {
  if (!map) return undefined;
  if (state) {
    const k = iconKey(id, state);
    if (map[k]) return map[k];
  }
  return map[id];
}

export const ICON_REPLACEABLE_CONTROLS: readonly PlayerControlId[] = [
  "back",
  "play-pause",
  "seek-back",
  "seek-forward",
  "prev-episode",
  "next-episode",
  "pick-another",
  "dvr",
  "download",
  "draw-toggle",
  "pip",
  "cast",
  "fullscreen",
];

export function isIconReplaceable(id: PlayerControlId): boolean {
  return ICON_REPLACEABLE_CONTROLS.includes(id);
}

export type PlayerChromeConfig = {
  controls: PlayerControlConfig[];
  customIcons?: CustomIconMap;
  panels?: Partial<Record<PanelId, PanelConfig>>;
  options: {
    volumeStyle: VolumeStyle;
    timeFormat: TimeFormat;
  };
};

export const DEFAULT_DEFAULT_CONFIG: PlayerChromeConfig = {
  controls: [
    { id: "back", slot: "top-left", order: 0 },
    { id: "title-info", slot: "top-left", order: 10 },
    { id: "window-controls", slot: "top-right", order: 100 },
    { id: "time-start", slot: "seek-leading", order: 0 },
    { id: "time-end", slot: "seek-trailing", order: 0 },
    { id: "volume", slot: "bottom-left", order: 0 },
    { id: "dvr", slot: "bottom-left", order: 10 },
    { id: "download", slot: "bottom-left", order: 20 },
    { id: "external-player", slot: "bottom-left", order: 30 },
    { id: "prev-episode", slot: "bottom-center", order: 0 },
    { id: "seek-back", slot: "bottom-center", order: 10 },
    { id: "play-pause", slot: "bottom-center", order: 20 },
    { id: "seek-forward", slot: "bottom-center", order: 30 },
    { id: "next-episode", slot: "bottom-center", order: 40 },
    { id: "pick-another", slot: "bottom-right", order: 0 },
    { id: "audio-menu", slot: "bottom-right", order: 10 },
    { id: "subtitle-menu", slot: "bottom-right", order: 20 },
    { id: "aspect-menu", slot: "bottom-right", order: 25 },
    { id: "anime4k-menu", slot: "bottom-right", order: 27 },
    { id: "hdr-toggle", slot: "bottom-right", order: 28, hidden: true },
    { id: "speed-menu", slot: "bottom-right", order: 30 },
    { id: "draw-toggle", slot: "bottom-right", order: 40 },
    { id: "screenshot", slot: "bottom-right", order: 45, hidden: true },
    { id: "pip", slot: "bottom-right", order: 50 },
    { id: "cast", slot: "bottom-right", order: 60 },
    { id: "fullscreen", slot: "bottom-right", order: 70 },
  ],
  options: {
    volumeStyle: "slider",
    timeFormat: "start-end",
  },
};

export const DEFAULT_STREMIO_CONFIG: PlayerChromeConfig = {
  controls: [
    { id: "back", slot: "top-left", order: 0 },
    { id: "title-info", slot: "top-left", order: 10 },
    { id: "fullscreen", slot: "top-right", order: 0 },
    // Where the old "VLC" pill was in this layout.
    { id: "external-player", slot: "top-right", order: 50 },
    { id: "window-controls", slot: "top-right", order: 100 },
    { id: "play-pause", slot: "bottom-left", order: 0 },
    { id: "volume", slot: "bottom-left", order: 10 },
    { id: "time-start", slot: "bottom-left", order: 20 },
    { id: "time-end", slot: "bottom-left", order: 30 },
    { id: "dvr", slot: "bottom-left", order: 40 },
    { id: "prev-episode", slot: "bottom-center", order: 0 },
    { id: "seek-back", slot: "bottom-center", order: 10 },
    { id: "seek-forward", slot: "bottom-center", order: 20 },
    { id: "next-episode", slot: "bottom-center", order: 30 },
    { id: "speed-menu", slot: "bottom-right", order: 0 },
    { id: "audio-menu", slot: "bottom-right", order: 10 },
    { id: "subtitle-menu", slot: "bottom-right", order: 20 },
    { id: "aspect-menu", slot: "bottom-right", order: 25 },
    { id: "anime4k-menu", slot: "bottom-right", order: 27 },
    { id: "hdr-toggle", slot: "bottom-right", order: 28, hidden: true },
    { id: "draw-toggle", slot: "bottom-right", order: 30 },
    { id: "screenshot", slot: "bottom-right", order: 35, hidden: true },
    { id: "cast", slot: "bottom-right", order: 40 },
    { id: "pick-another", slot: "bottom-right", order: 50 },
    { id: "pip", slot: "bottom-right", order: 60 },
  ],
  options: {
    volumeStyle: "slider",
    timeFormat: "start-end",
  },
};

export type PlayerControlGroup = "transport" | "menus" | "info" | "actions";

export const CONTROL_META: Record<
  PlayerControlId,
  { label: string; group: PlayerControlGroup; defaultSlot: PlayerSlot }
> = {
  back: { label: "Back", group: "actions", defaultSlot: "top-left" },
  "title-info": { label: "Title & info", group: "info", defaultSlot: "top-left" },
  "time-start": { label: "Time elapsed", group: "info", defaultSlot: "seek-leading" },
  "time-end": { label: "Time remaining or duration", group: "info", defaultSlot: "seek-trailing" },
  volume: { label: "Volume", group: "transport", defaultSlot: "bottom-left" },
  dvr: { label: "DVR record (Live TV)", group: "actions", defaultSlot: "bottom-left" },
  download: { label: "Download", group: "actions", defaultSlot: "bottom-left" },
  "prev-episode": { label: "Previous episode", group: "transport", defaultSlot: "bottom-center" },
  "seek-back": { label: "Seek back 10s", group: "transport", defaultSlot: "bottom-center" },
  "play-pause": { label: "Play / Pause", group: "transport", defaultSlot: "bottom-center" },
  "seek-forward": { label: "Seek forward 10s", group: "transport", defaultSlot: "bottom-center" },
  "next-episode": { label: "Next episode", group: "transport", defaultSlot: "bottom-center" },
  "pick-another": { label: "Switch stream / TV Guide", group: "actions", defaultSlot: "bottom-right" },
  "audio-menu": { label: "Audio tracks", group: "menus", defaultSlot: "bottom-right" },
  "subtitle-menu": { label: "Subtitles", group: "menus", defaultSlot: "bottom-right" },
  "speed-menu": { label: "Playback speed", group: "menus", defaultSlot: "bottom-right" },
  "aspect-menu": { label: "Aspect ratio", group: "menus", defaultSlot: "bottom-right" },
  "anime4k-menu": { label: "Anime4K", group: "menus", defaultSlot: "bottom-right" },
  "hdr-toggle": { label: "HDR to SDR toggle", group: "menus", defaultSlot: "bottom-right" },
  "draw-toggle": { label: "Draw on video", group: "actions", defaultSlot: "bottom-right" },
  screenshot: { label: "Screenshot", group: "actions", defaultSlot: "bottom-right" },
  pip: { label: "Picture-in-picture", group: "actions", defaultSlot: "bottom-right" },
  cast: { label: "Cast", group: "actions", defaultSlot: "bottom-right" },
  "external-player": { label: "Open in another player", group: "actions", defaultSlot: "bottom-left" },
  fullscreen: { label: "Fullscreen", group: "transport", defaultSlot: "bottom-right" },
  "window-controls": { label: "Window buttons (minimize, maximize, close)", group: "actions", defaultSlot: "top-right" },
};

// Display names in the UI language. The `label`s above are the English source; draw these
// instead. Every text is a literal t("…") so scripts/check-i18n.mjs can see it.
// `t` is useT()'s translator or the `t` exported from "@/lib/i18n".
export type ChromeTranslate = (key: string, vars?: Record<string, string | number>) => string;

const CONTROL_LABEL: Record<PlayerControlId, (t: ChromeTranslate) => string> = {
  back: (t) => t("Back"),
  "title-info": (t) => t("Title & info"),
  "time-start": (t) => t("Time elapsed"),
  "time-end": (t) => t("Time remaining or duration"),
  volume: (t) => t("Volume"),
  dvr: (t) => t("DVR record (Live TV)"),
  download: (t) => t("Download"),
  "prev-episode": (t) => t("Previous episode"),
  "seek-back": (t) => t("Seek back 10s"),
  "play-pause": (t) => t("Play / Pause"),
  "seek-forward": (t) => t("Seek forward 10s"),
  "next-episode": (t) => t("Next episode"),
  "pick-another": (t) => t("Switch stream / TV Guide"),
  "audio-menu": (t) => t("Audio tracks"),
  "subtitle-menu": (t) => t("Subtitles"),
  "speed-menu": (t) => t("Playback speed"),
  "aspect-menu": (t) => t("Aspect ratio"),
  "anime4k-menu": () => "Anime4K",
  "hdr-toggle": (t) => t("HDR to SDR toggle"),
  "draw-toggle": (t) => t("Draw on video"),
  screenshot: (t) => t("Screenshot"),
  pip: (t) => t("Picture-in-picture"),
  cast: (t) => t("Cast"),
  "external-player": (t) => t("Open in another player"),
  fullscreen: (t) => t("Fullscreen"),
  "window-controls": (t) => t("Window buttons (minimize, maximize, close)"),
};

export function controlLabel(id: PlayerControlId, t: ChromeTranslate): string {
  return CONTROL_LABEL[id]?.(t) ?? id;
}

const CONTROL_GROUP_LABEL: Record<PlayerControlGroup, (t: ChromeTranslate) => string> = {
  transport: (t) => t("Transport"),
  menus: (t) => t("Menus"),
  info: (t) => t("Info"),
  actions: (t) => t("Actions"),
};

export function controlGroupLabel(group: PlayerControlGroup, t: ChromeTranslate): string {
  return CONTROL_GROUP_LABEL[group]?.(t) ?? group;
}

const PANEL_LABEL: Record<PanelId, (t: ChromeTranslate) => string> = {
  avatars: (t) => t("Viewer avatars"),
  chat: (t) => t("Chat"),
  episodes: (t) => t("Next-up episodes tab"),
};

export function panelLabel(id: PanelId, t: ChromeTranslate): string {
  return PANEL_LABEL[id]?.(t) ?? id;
}

const SLOT_DISPLAY_LABEL: Record<PlayerSlot, (t: ChromeTranslate) => string> = {
  "top-left": (t) => t("Top · left"),
  "top-right": (t) => t("Top · right"),
  "seek-leading": (t) => t("Above bar · left"),
  "seek-trailing": (t) => t("Above bar · right"),
  "bottom-left": (t) => t("Bottom · left"),
  "bottom-center": (t) => t("Bottom · center"),
  "bottom-right": (t) => t("Bottom · right"),
};

export function slotLabel(slot: PlayerSlot, t: ChromeTranslate): string {
  return SLOT_DISPLAY_LABEL[slot]?.(t) ?? slot;
}

// The states in CONTROL_STATES (English in STATE_LABEL).
export function controlStateLabel(state: string, t: ChromeTranslate): string {
  switch (state) {
    case "playing":
      return t("Playing");
    case "paused":
      return t("Paused");
    case "fullscreen":
      return t("Fullscreen");
    case "windowed":
      return t("Windowed");
    case "active":
      return t("Active");
    case "inactive":
      return t("Inactive");
    case "connected":
      return t("Connected");
    case "idle":
      return t("Idle");
    case "recording":
      return t("Recording");
    case "downloading":
      return t("Downloading");
    case "complete":
      return t("Complete");
    case "error":
      return t("Error");
    default:
      return STATE_LABEL[state] ?? state;
  }
}

export type ThemeId = "default" | "stremio";

function baselineFor(theme: ThemeId): PlayerChromeConfig {
  return theme === "stremio" ? DEFAULT_STREMIO_CONFIG : DEFAULT_DEFAULT_CONFIG;
}

export function readPlayerChromeConfig(theme: ThemeId): PlayerChromeConfig {
  const active = getActiveProfile(theme);
  return active?.config ?? baselineFor(theme);
}

export function writePlayerChromeConfig(theme: ThemeId, config: PlayerChromeConfig): SaveResult {
  const res = updateActiveProfileConfig(theme, config);
  return res.ok ? { ok: true } : { ok: false, error: res.error };
}

export function resetPlayerChromeConfig(theme: ThemeId): PlayerChromeConfig {
  const baseline = baselineFor(theme);
  updateActiveProfileConfig(theme, baseline);
  return baseline;
}

export function controlsInSlot(
  config: PlayerChromeConfig,
  slot: PlayerSlot,
): PlayerControlConfig[] {
  return config.controls
    .filter((c) => c.slot === slot && (!c.hidden || c.id === "aspect-menu"))
    .slice()
    .sort((a, b) => a.order - b.order);
}

export const PLAYER_CHROME_CHANGED_EVENT = "harbor:player-chrome-changed";

export function notifyPlayerChromeChanged(theme: ThemeId): void {
  if (typeof window === "undefined") return;
  window.dispatchEvent(
    new CustomEvent(PLAYER_CHROME_CHANGED_EVENT, { detail: { theme } }),
  );
}
