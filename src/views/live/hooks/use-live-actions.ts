import { useCallback } from "react";
import { buildCatchupUrl } from "@/lib/iptv/catchup";
import { headersFromChannel } from "@/lib/iptv/channel-headers";
import { recordChannelPlay } from "@/lib/iptv/channel-stats";
import { buildM3u, suggestExportFilename } from "@/lib/iptv/export";
import { findCurrent } from "@/lib/iptv/xmltv";
import type { EpgIndex, EpgProgram, IptvChannel, IptvPlaylist } from "@/lib/iptv/types";
import type { Meta } from "@/lib/cinemeta";
import { useSettings } from "@/lib/settings";
import { useView } from "@/lib/view";
import { isWeb } from "@/lib/platform";
import { downloadText } from "@/lib/download-text";
import { alertDialog } from "@/lib/dialog";
import { t } from "@/lib/i18n";

export function synthChannelMeta(ch: IptvChannel): Meta {
  return {
    id: `iptv:${ch.id}`,
    type: "tv",
    name: ch.name,
    poster: ch.logo ?? undefined,
    logo: ch.logo ?? undefined,
    background: ch.logo ?? undefined,
    description: ch.group ? `Live channel: ${ch.group}` : "Live channel",
    releaseInfo: "Live",
  };
}

export function useLiveActions(params: {
  epg: EpgIndex | null;
  activeId: string | null;
  playlist: IptvPlaylist | null;
}) {
  const { epg, activeId, playlist } = params;
  const { openPlayer } = useView();
  const { settings } = useSettings();

  const handlePlay = useCallback(
    (ch: IptvChannel) => {
      recordChannelPlay(ch);
      const programs = ch.tvgId ? epg?.byChannel.get(ch.tvgId) : undefined;
      const liveProgram = findCurrent(programs, Date.now()).current?.title ?? undefined;
      openPlayer({
        meta: synthChannelMeta(ch),
        url: ch.url,
        title: ch.name,
        subtitle: ch.group ?? "Live",
        notWebReady: true,
        isLive: true,
        headers: headersFromChannel(ch),
        liveProgram,
      });
    },
    [openPlayer, epg],
  );

  const handlePlayCatchup = useCallback(
    (ch: IptvChannel, program: EpgProgram) => {
      const url = buildCatchupUrl(ch, program.startMs, program.endMs);
      if (!url) {
        handlePlay(ch);
        return;
      }
      openPlayer({
        meta: synthChannelMeta(ch),
        url,
        title: program.title || ch.name,
        subtitle: `${ch.name} · catch up`,
        notWebReady: true,
        isLive: true,
        headers: headersFromChannel(ch),
        liveProgram: program.title || undefined,
      });
    },
    [openPlayer, handlePlay],
  );

  const exportPlaylist = useCallback(
    async (id: string) => {
      if (id !== activeId || !playlist) return;
      const source = settings.iptvPlaylists.find((s) => s.id === id);
      const filename = suggestExportFilename(source?.name ?? "playlist");
      try {
        // downloadText saves on every platform: the desktop app through its save dialog and the
        // app's own save_text_file command (the file plugin may not write where the user picks),
        // Android through the system "save as" screen, the web page as a browser download.
        const saved = await downloadText(
          filename,
          buildM3u(playlist.channels, playlist.epgUrl),
          ["m3u", "m3u8"],
          t("M3U playlist"),
        );
        // Cancelling the desktop save dialog is the user's choice, not a failure. Android and
        // the web page only report whether a file was written.
        if (!saved && isWeb()) void alertDialog(t("The playlist was not saved."));
      } catch (e) {
        console.warn("[live] export playlist failed", e);
        void alertDialog(t("Couldn't export the playlist."));
      }
    },
    [activeId, playlist, settings.iptvPlaylists],
  );

  return { handlePlay, handlePlayCatchup, exportPlaylist };
}
