import { Component, useEffect, useMemo, useRef, useState } from "react";
import { AuthProvider } from "@/lib/auth";
import { ProfilesProvider } from "@/lib/profiles";
import { SettingsProvider } from "@/lib/settings";
import { ShellLayer } from "./player/shell-layer";
import { DragClickStage } from "./player/drag-click-stage";
import { emptySnapshot, type PlayerSnapshot } from "@/lib/player/bridge";
import { createForwardingMpvBridge } from "@/lib/player/mpv-forward";
import { hdrOverlayEmitAction, onHdrStageProps } from "@/lib/hdr-overlay";
import { SecondSubProvider, type SecondSubControls } from "@/lib/player/second-sub-context";
import type { PlayerSrc } from "@/lib/view";
import type { ExternalPlayer } from "@/lib/external-player";

export type HdrStagePayload = {
  snap: PlayerSnapshot;
  src: PlayerSrc;
  shellId: string;
  engine: "html5" | "mpv";
  visible: boolean;
  fullscreen: boolean;
  resolvedImdbId: string | null;
  tmdbKey: string | null;
  canChangeEpisode: boolean;
  hasPrevEp: boolean;
  hasNextEp: boolean;
  pipMode: boolean;
  /** Whether "open in another player" would hand over a stream (not a file on this PC): the
   *  menu leaves out "Windows default" when Windows has no app for that. */
  externalOpensStream?: boolean;
};

function emitDead() {
  void hdrOverlayEmitAction("hdr-stage://dead", {});
}

class OverlayErrorBoundary extends Component<{ children: React.ReactNode }, { crashed: boolean }> {
  state = { crashed: false };
  static getDerivedStateFromError() {
    return { crashed: true };
  }
  componentDidCatch() {
    emitDead();
  }
  render() {
    return this.state.crashed ? null : this.props.children;
  }
}

export function HdrOverlayApp() {
  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    const root = document.getElementById("root");
    if (root) root.style.background = "transparent";
    window.addEventListener("beforeunload", emitDead);
    window.addEventListener("pagehide", emitDead);
    return () => {
      window.removeEventListener("beforeunload", emitDead);
      window.removeEventListener("pagehide", emitDead);
    };
  }, []);
  // The same providers as the main window (AuthProvider reads the active profile), inside the
  // error boundary so that a crash anywhere tells the main window to take the controls back.
  return (
    <OverlayErrorBoundary>
      <ProfilesProvider>
        <AuthProvider>
          <SettingsProvider>
            <HdrOverlayChrome />
          </SettingsProvider>
        </AuthProvider>
      </ProfilesProvider>
    </OverlayErrorBoundary>
  );
}

function HdrOverlayChrome() {
  const [payload, setPayload] = useState<HdrStagePayload | null>(null);
  const bridge = useMemo(() => createForwardingMpvBridge(), []);
  const bridgeRef = useRef(bridge);
  const snapRef = useRef<PlayerSnapshot>(emptySnapshot);
  const gotPayloadRef = useRef(false);
  const engineIsMpv = payload?.engine === "mpv";
  // The second subtitle is changed by the main window (it also remembers the choice); this
  // window's menu only passes the request on.
  const secondSub = useMemo<SecondSubControls | null>(
    () =>
      engineIsMpv
        ? {
            onSelect: (id) => void hdrOverlayEmitAction("hdr-stage://sub2-select", { id }),
            onAdd: async (url, lang, title) => {
              await hdrOverlayEmitAction("hdr-stage://sub2-add", { url, lang, title });
              return true;
            },
            onDelay: (sec) => void hdrOverlayEmitAction("hdr-stage://sub2-delay", { sec }),
          }
        : null,
    [engineIsMpv],
  );

  useEffect(() => {
    const un = onHdrStageProps<HdrStagePayload>((p) => {
      gotPayloadRef.current = true;
      setPayload(p);
      snapRef.current = p.snap;
      bridge.pushSnapshot(p.snap);
    });
    void hdrOverlayEmitAction("hdr-stage://request", {});
    let tries = 0;
    const id = window.setInterval(() => {
      if (gotPayloadRef.current || tries++ > 40) {
        window.clearInterval(id);
        return;
      }
      void hdrOverlayEmitAction("hdr-stage://request", {});
    }, 150);
    return () => {
      window.clearInterval(id);
      void un.then((fn) => fn()).catch(() => {});
    };
  }, [bridge]);

  useEffect(() => {
    if (!payload) return;
    const id = requestAnimationFrame(() => void hdrOverlayEmitAction("hdr-stage://ready", {}));
    return () => cancelAnimationFrame(id);
  }, [payload]);

  useEffect(() => {
    let last = 0;
    const onMove = () => {
      const now = performance.now();
      if (now - last < 200) return;
      last = now;
      void hdrOverlayEmitAction("hdr-stage://activity", {});
    };
    window.addEventListener("pointermove", onMove);
    return () => window.removeEventListener("pointermove", onMove);
  }, []);

  if (!payload) return <div className="fixed inset-0" style={{ background: "transparent" }} />;
  const { snap, src } = payload;

  const act = (event: string, args: unknown = {}) => void hdrOverlayEmitAction(event, args);
  const download = {
    status: { kind: "idle" } as const,
    url: src.url,
    start: async () => {},
    cancel: () => {},
    reveal: async () => {},
    reset: () => {},
  };

  return (
    <div className="fixed inset-0 overflow-hidden" style={{ background: "transparent" }}>
      <DragClickStage
        drawMode={false}
        pipMode={payload.pipMode}
        onClick={() => act("hdr-stage://play-pause")}
        onDoubleClick={() => act("hdr-stage://fullscreen")}
        onSeekStep={(delta) => act("hdr-stage://seek-step", { delta })}
        // The main window owns playback: it speeds up while the button is held here.
        onHoldStart={() => act("hdr-stage://hold-speed", { on: true })}
        onHoldEnd={() => act("hdr-stage://hold-speed", { on: false })}
        canHold={() => snapRef.current.status === "playing" && !snapRef.current.buffering}
      />
      <SecondSubProvider value={secondSub}>
        <ShellLayer
          shellId={payload.shellId}
          shellSnap={snap}
          snapRef={snapRef}
          bridgeRef={bridgeRef}
          engine={payload.engine}
          visible={payload.visible}
          fullscreen={payload.fullscreen}
          drawMode={false}
          hideOthersDrawings={false}
          pipMode={payload.pipMode}
          showDraw={false}
          metaId={src.meta.id}
          onMenuOpenChange={(open) => act("hdr-stage://menu-open", { open })}
          onBack={() => act("hdr-stage://back")}
          onPlayPause={() => act("hdr-stage://play-pause")}
          onSeek={(sec) => act("hdr-stage://seek", { sec })}
          onSeekStep={(delta) => act("hdr-stage://seek-step", { delta })}
          rememberSubChoice={(t) =>
            act(
              "hdr-stage://remember-sub",
              t
                ? {
                    off: false,
                    id: t.id,
                    lang: t.lang ?? null,
                    title: t.title,
                    url: t.url,
                    external: t.external,
                    forced: t.forced,
                    hearingImpaired: t.hearingImpaired,
                    secondarySelected: t.secondarySelected,
                  }
                : { off: true, lang: null },
            )
          }
          onPiP={() => act("hdr-stage://pip")}
          onFullscreen={() => act("hdr-stage://fullscreen")}
          openCastMenu={() => act("hdr-stage://cast")}
          onToggleDraw={() => {}}
          onToggleHideOthers={() => {}}
          onScreenshot={() => act("hdr-stage://screenshot")}
          onPickAnother={() => act("hdr-stage://pick-another")}
          canPickAnother={false}
          title={src.title}
          subtitle={src.subtitle}
          hoverTitle={src.meta.name}
          hoverSub={
            src.episode
              ? `S${src.episode.imdbSeason ?? src.episode.season} · E${String(src.episode.imdbEpisode ?? src.episode.episode).padStart(2, "0")}`
              : undefined
          }
          hasPrevEp={payload.hasPrevEp}
          hasNextEp={payload.hasNextEp}
          onPrevEp={() => act("hdr-stage://prev-ep")}
          onNextEp={() => act("hdr-stage://next-ep")}
          metaImdbId={payload.resolvedImdbId}
          metaTitle={src.meta.name ?? null}
          metaReleaseDate={src.meta.releaseDate ?? null}
          meta={src.meta}
          tmdbKey={payload.tmdbKey}
          season={src.episode?.season ?? null}
          episode={src.episode?.episode ?? null}
          download={download}
          onOpenExternal={Object.assign((player: ExternalPlayer) => act("hdr-stage://open-external", { player }), {
            opensStream: () => payload.externalOpensStream,
          })}
          sleep={undefined}
        />
      </SecondSubProvider>
    </div>
  );
}
