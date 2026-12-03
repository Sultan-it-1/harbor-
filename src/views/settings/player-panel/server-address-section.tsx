import { Check, Copy, ExternalLink } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useSettings } from "@/lib/settings";
import { openUrl } from "@/lib/window";
import { ToggleRow, settingsAnchor } from "../shared";
import { isTauri } from "./internals";
import { useT } from "@/lib/i18n";

const WEB_PORT = 11471;

function AddressRow({ label, url, openable }: { label: string; url: string; openable?: boolean }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void navigator.clipboard.writeText(url).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-[11.5px] font-semibold uppercase tracking-wider text-ink-subtle">{label}</span>
      <div className="flex items-center gap-2">
        <span className="h-10 flex-1 truncate rounded-xl border border-edge-soft bg-canvas px-3.5 font-mono text-[13px] leading-10 text-ink">
          {url}
        </span>
        <button
          type="button"
          onClick={copy}
          className={`flex h-10 shrink-0 items-center gap-1.5 rounded-xl border px-3.5 text-[12.5px] font-medium transition-colors ${
            copied
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
              : "border-edge text-ink-muted hover:bg-elevated hover:text-ink"
          }`}
        >
          {copied ? <Check size={13} strokeWidth={2.4} /> : <Copy size={13} strokeWidth={1.9} />}
          {copied ? t("Copied") : t("Copy")}
        </button>
        {openable && (
          <button
            type="button"
            onClick={() => openUrl(url)}
            className="flex h-10 shrink-0 items-center gap-1.5 rounded-xl border border-edge px-3.5 text-[12.5px] font-medium text-ink-muted transition-colors hover:bg-elevated hover:text-ink"
          >
            <ExternalLink size={13} strokeWidth={1.9} />
            {t("Open")}
          </button>
        )}
      </div>
    </div>
  );
}

/**
 * Harbor served as a web app to the other devices on the network (desktop app only: the
 * section draws nothing on Android or in the web page).
 *
 * Harbor no longer ships a streaming server of its own (the stremio-server sidecar was dropped
 * and the cast_server commands do nothing), so there is no engine here to start, stop or point
 * another device at: torrents play through the local engine above, and only the web app on
 * port 11471 is served to other devices.
 */
export function ServerAddressSection() {
  const t = useT();
  const { settings, update } = useSettings();
  const [lanIp, setLanIp] = useState<string | null>(null);
  const [webError, setWebError] = useState(false);
  const aliveRef = useRef(true);

  useEffect(() => {
    if (!isTauri) return;
    aliveRef.current = true;
    void invoke<string | null>("lan_ip")
      .then((ip) => {
        if (aliveRef.current) setLanIp(ip);
      })
      .catch(() => {});
    return () => {
      aliveRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!isTauri || !settings.serveWebUi) {
      setWebError(false);
      return;
    }
    const timer = window.setTimeout(() => {
      void invoke<boolean>("web_serve_status")
        .then((ok) => {
          if (aliveRef.current) setWebError(!ok);
        })
        .catch(() => {});
    }, 800);
    return () => window.clearTimeout(timer);
  }, [settings.serveWebUi]);

  if (!isTauri) return null;

  return (
    <section id={settingsAnchor("Harbor on your network")} className="scroll-mt-28 flex flex-col gap-4 rounded-2xl border border-edge-soft bg-elevated/40 p-7">
      <div className="flex flex-col gap-1">
        <h2 className="text-[19px] font-medium tracking-tight text-ink">{t("Harbor on your network")}</h2>
        <p className="text-[13.5px] leading-relaxed text-ink-muted">
          {t("This computer can serve Harbor to the other devices on your Wi-Fi, so a phone, laptop, or TV can use it in a browser without installing anything.")}
        </p>
      </div>

      <ToggleRow
        label={t("Harbor in your browser")}
        sub={t("Serves this install of Harbor as a web app. Open the address below in a browser and sign in there. Videos play in that browser.")}
        value={settings.serveWebUi}
        onChange={(v) => update({ serveWebUi: v })}
      />
      {settings.serveWebUi && (
        <>
          <AddressRow label={t("On this computer")} url={`http://127.0.0.1:${WEB_PORT}`} openable />
          {lanIp && <AddressRow label={t("From any browser on your Wi-Fi")} url={`http://${lanIp}:${WEB_PORT}`} />}
          {webError && (
            <span className="text-[12px] text-danger">
              {t("Couldn't start on port {WEB_PORT}. Another app may be using it; toggle off and on to retry.", { WEB_PORT: String(WEB_PORT) })}
            </span>
          )}
        </>
      )}
    </section>
  );
}
