// Desktop smoke test for the Windows app's web UI (run after `pnpm run build`):
// serves dist/, opens it in a desktop-sized Chromium with a stand-in for the Tauri shell (as
// WebView2 on Windows hosts it, offline: every network request fails and every native command
// answers as an offline Windows PC would), visits every main view and every Settings section at
// 1280x720 and 1920x1080 in English and Arabic, and fails on a page error or Harbor's error
// screen, a view without a <main>, a frameless window without its window controls, anything
// wider than the window (a view that scrolls sideways, controls cut off at its edge), a short
// button label wrapping onto two lines, text the Arabic catalog is missing, a page that is not
// right to left in Arabic, a service worker registered inside the app, or Settings text that
// still mentions harbor.site (that service is gone). Native commands the stand-in does not know
// are printed. DESKTOP_SMOKE_SHOTS=<dir> also saves a screenshot of every screen it checks.
// Usage: pnpm run build && pnpm run test:desktop
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const DIST = path.join(ROOT, "dist");
// Every value of `View` in src/lib/view.tsx (the sidebar's entries, Settings included).
const VIEWS = ["home", "discover", "movies", "shows", "anime", "live", "vod", "calendar", "library", "downloads", "addons", "settings"];
const SIZES = [
  { width: 1280, height: 720 },
  { width: 1920, height: 1080 },
];
// WebView2 (Edge) on Windows 11.
const WEBVIEW2_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp", ".jpg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".ttf": "font/ttf", ".wasm": "application/wasm", ".webmanifest": "application/manifest+json" };

if (!fs.existsSync(path.join(DIST, "index.html"))) {
  console.error("desktop-smoke: dist/ not found. Run `pnpm run build` first.");
  process.exit(1);
}

const server = http.createServer((req, res) => {
  let p = decodeURIComponent((req.url || "/").split("?")[0]);
  if (p === "/") p = "/index.html";
  const file = path.join(DIST, path.normalize(p).replace(/^(\.\.[/\\])+/, ""));
  if (!file.startsWith(DIST) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
    res.statusCode = 404;
    return res.end();
  }
  res.setHeader("content-type", TYPES[path.extname(file)] || "application/octet-stream");
  fs.createReadStream(file).pipe(res);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

// The Tauri shell, minus the native parts. Runs in the page before any of the app's scripts.
// invoke() answers like Harbor on an offline Windows PC: nothing playing, no downloads, no
// recordings, no players or devices found, the local engines not started, and anything that
// would reach the internet failing with a connection error.
const SHELL = ({ lang }) => {
  window.__harborI18nMisses = new Set();
  Object.defineProperty(Navigator.prototype, "platform", { get: () => "Win32", configurable: true });

  const calls = [];
  const unknown = new Set();
  const callbacks = new Map();
  let nextId = 1;
  const offline = (what) => Promise.reject(`error sending request for url (${what}): error trying to connect: dns error: No such host is known. (os error 11001)`);
  const winPath = (...parts) => parts.filter(Boolean).join("\\").replace(/\\+/g, "\\");
  const HOME = "C:\\Users\\Smoke";
  // tauri::path::BaseDirectory (its numbers in @tauri-apps/api/path) as Windows resolves them;
  // the ones Windows has no folder for are errors there too.
  const DIRS = {
    1: `${HOME}\\Music`, 2: `${HOME}\\AppData\\Local`, 3: `${HOME}\\AppData\\Roaming`, 4: `${HOME}\\AppData\\Roaming`,
    5: `${HOME}\\AppData\\Local`, 6: `${HOME}\\Documents`, 7: `${HOME}\\Downloads`, 8: `${HOME}\\Pictures`,
    9: "C:\\Users\\Public", 10: `${HOME}\\Videos`, 11: "C:\\Program Files\\Harbor App", 12: `${HOME}\\AppData\\Local\\Temp`,
    13: `${HOME}\\AppData\\Roaming\\app.harbor.desktop`, 14: `${HOME}\\AppData\\Roaming\\app.harbor.desktop`,
    15: `${HOME}\\AppData\\Local\\app.harbor.desktop`, 16: `${HOME}\\AppData\\Local\\app.harbor.desktop`,
    17: `${HOME}\\AppData\\Local\\app.harbor.desktop\\logs`, 18: `${HOME}\\Desktop`, 21: HOME,
    23: `${HOME}\\AppData\\Roaming\\Microsoft\\Windows\\Templates`,
  };
  const size = () => ({ width: Math.round(window.innerWidth), height: Math.round(window.innerHeight) });

  // Command -> answer (a value, or a function of the args). Anything not listed is recorded as
  // unknown and answered with null.
  const ANSWERS = {
    // @tauri-apps/api/event
    "plugin:event|listen": () => nextId++,
    "plugin:event|unlisten": null,
    "plugin:event|emit": null,
    "plugin:event|emit_to": null,
    // @tauri-apps/api/app
    "plugin:app|version": "1.3.0",
    "plugin:app|name": "Harbor App",
    "plugin:app|tauri_version": "2.10.1",
    "plugin:app|identifier": "app.harbor.desktop",
    // @tauri-apps/api/window and webview: one normal, focused, not maximized window.
    "plugin:window|is_maximized": false,
    "plugin:window|is_minimized": false,
    "plugin:window|is_fullscreen": false,
    "plugin:window|is_focused": true,
    "plugin:window|is_visible": true,
    "plugin:window|is_decorated": false,
    "plugin:window|is_resizable": true,
    "plugin:window|is_always_on_top": false,
    "plugin:window|scale_factor": 1,
    "plugin:window|inner_size": size,
    "plugin:window|outer_size": size,
    "plugin:window|inner_position": { x: 0, y: 0 },
    "plugin:window|outer_position": { x: 0, y: 0 },
    "plugin:window|title": "Harbor",
    "plugin:window|theme": "dark",
    "plugin:window|current_monitor": () => ({ name: "\\\\.\\DISPLAY1", size: size(), position: { x: 0, y: 0 }, scaleFactor: 1, workArea: { position: { x: 0, y: 0 }, size: size() } }),
    "plugin:window|primary_monitor": () => ({ name: "\\\\.\\DISPLAY1", size: size(), position: { x: 0, y: 0 }, scaleFactor: 1, workArea: { position: { x: 0, y: 0 }, size: size() } }),
    "plugin:window|available_monitors": () => [{ name: "\\\\.\\DISPLAY1", size: size(), position: { x: 0, y: 0 }, scaleFactor: 1, workArea: { position: { x: 0, y: 0 }, size: size() } }],
    "plugin:window|get_all_windows": ["main"],
    "plugin:webview|get_all_webviews": [{ windowLabel: "main", label: "main" }],
    // @tauri-apps/api/path
    "plugin:path|resolve_directory": ({ directory, path: p }) => (DIRS[directory] ? winPath(DIRS[directory], p) : Promise.reject("unknown path")),
    "plugin:path|join": ({ paths }) => winPath(...paths),
    "plugin:path|resolve": ({ paths }) => winPath(...paths),
    "plugin:path|normalize": ({ path: p }) => winPath(p),
    "plugin:path|dirname": ({ path: p }) => String(p).replace(/[\\/][^\\/]*$/, ""),
    "plugin:path|basename": ({ path: p }) => String(p).split(/[\\/]/).pop(),
    "plugin:path|extname": ({ path: p }) => (String(p).match(/\.([^.\\/]+)$/) || [, ""])[1],
    "plugin:path|is_absolute": ({ path: p }) => /^[a-zA-Z]:[\\/]/.test(String(p)),
    // Plugins: no deep link waiting, no update (the updater's server is gone), offline HTTP.
    "plugin:deep-link|get_current": null,
    "plugin:deep-link|is_registered": true,
    "plugin:updater|check": () => offline("updater"),
    "plugin:http|fetch": ({ clientConfig }) => offline(clientConfig?.url ?? "plugin:http"),
    "plugin:http|fetch_cancel": null,
    "plugin:fs|exists": false,
    "plugin:fs|read_dir": [],
    "plugin:fs|mkdir": null,
    // Harbor's own commands (src-tauri/src/lib.rs, generate_handler!).
    harbor_fetch: ({ args }) => offline(args?.url ?? "harbor_fetch"),
    harbor_flush_done: null,
    close_aux_windows: null,
    power_inhibit: null,
    harbor_set_webview_memory_low: null,
    harbor_set_webview_visible: null,
    harbor_try_suspend_webview: false,
    harbor_resume_webview: null,
    window_fullscreen_enter: null,
    window_fullscreen_exit: null,
    harbor_process_memory: { harborRss: 90e6, webviewRss: 250e6, total: 340e6, totalPhys: 16e9 },
    settings_read: null,
    settings_write: null,
    web_serve_status: false,
    web_serve_start: null,
    web_serve_stop: null,
    cast_server_status: { bundled: true, running: false, ready: false, last_error: null, restart_count: 0 },
    torrent_engine_status: { ready: false, port: null, active_torrents: 0, last_error: null, dht_tier: 0, dht_nodes: 0 },
    torrent_engine_set_options: null,
    external_players_list: [],
    svp_status: { installed: false, ready: false },
    anime4k_dir: null,
    dvr_list: [],
    dvr_default_dir: `${HOME}\\Videos\\Harbor`,
    cf_list_accounts: () => offline("api.cloudflare.com"),
    cf_relay_status: () => offline("api.cloudflare.com"),
    lan_ip: null,
    deeplink_is_stremio_registered: false,
    deeplink_set_stremio: null,
    streams_core_version: "1.3.0",
    display_hdr_active: false,
    cast_ffmpeg_present: true,
    cast_status: null,
    cast_discover: [],
    pip_get_session: null,
    modal_overlay_get_pending: null,
    modal_overlay_sync: null,
    hdr_overlay_sync: null,
    mpv_probe: { available: true, binary: "libmpv-2.dll", version: "mpv v0.40.0", error: null },
    mpv_stop: null,
    multiview_stop_all: null,
    proxy_gc_idle: null,
    thumbs_stop: null,
    tray_set_prefs: null,
    discord_set_enabled: null,
    discord_set_presence: null,
    discord_clear: null,
    webview_reapply_transparency: null,
  };

  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    plugins: { path: { sep: "\\", delimiter: ";" } },
    transformCallback(callback, once = false) {
      const id = nextId++;
      callbacks.set(id, (data) => {
        if (once) callbacks.delete(id);
        return callback?.(data);
      });
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    runCallback(id, data) {
      callbacks.get(id)?.(data);
    },
    callbacks,
    convertFileSrc(filePath, protocol = "asset") {
      return `http://${protocol}.localhost/${encodeURIComponent(filePath)}`;
    },
    async invoke(cmd, args = {}) {
      calls.push(cmd);
      if (!Object.prototype.hasOwnProperty.call(ANSWERS, cmd)) {
        // Window and webview setters, and every other "do it" command of the window plugin.
        if (/^plugin:(window|webview)\|(set_|start_|request_|toggle_|minimize|maximize|unmaximize|show|hide|close|destroy|center|unminimize|internal_toggle_maximize)/.test(cmd)) return null;
        unknown.add(cmd);
        return null;
      }
      const a = ANSWERS[cmd];
      return typeof a === "function" ? a(args) : a;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  // Harbor's full-screen error page (a crash caught by an error boundary, or an error the app
  // reports itself) never reaches Playwright's pageerror: catch what it would show.
  const appErrors = [];
  window.addEventListener("harbor:error", (e) => appErrors.push(`${e.detail?.code ?? "?"}: ${String(e.detail?.message ?? "").slice(0, 160)}`));
  window.__smoke = { calls, unknown, appErrors };

  try {
    localStorage.setItem("harbor.onboarding", JSON.stringify({ onboarded: true, nudges: {} }));
    const cur = JSON.parse(localStorage.getItem("harbor.settings") || "{}");
    // A saved relay address, so Settings > Harbor Relay shows its connected state too.
    localStorage.setItem("harbor.settings", JSON.stringify({ ...cur, uiLanguage: lang, togetherRelayUrl: "wss://smoke-relay.example.workers.dev" }));
  } catch {}
};

// Layout checks for the view on screen (its <main>): things past the window's edge or a view that
// scrolls sideways, single words split over two lines, and short button labels on two lines.
const LAYOUT = (rootSel) => {
  const roots = [...document.querySelectorAll(rootSel)].filter((m) => m.getBoundingClientRect().width > 0);
  const vw = window.innerWidth;
  const rtl = document.documentElement.dir === "rtl";
  // A box that scrolls the view up and down (the view's <main>, or a tall scroller inside it) must
  // not also scroll sideways; a short sideways-scrolling strip (a row of posters, a strip of
  // chips) is meant to.
  const scrolls = (p) => /(auto|scroll)/.test(getComputedStyle(p).overflowX);
  const pageScroller = (p) => scrolls(p) && p.clientHeight >= window.innerHeight * 0.5;
  const se = document.scrollingElement;
  const scrollers = roots.flatMap((m) => [m, ...[...m.querySelectorAll("*")].filter((e) => e.getBoundingClientRect().width > 0 && pageScroller(e))]);
  const pageOverflow = Math.max(
    getComputedStyle(se).overflowX === "hidden" ? 0 : se.scrollWidth - se.clientWidth,
    ...scrollers.map((m) => m.scrollWidth - m.clientWidth),
  );
  const past = (r) => (rtl ? r.left < -1 : r.right > vw + 1);
  const label = (e) => `"${(e.innerText || e.getAttribute("aria-label") || e.tagName).trim().replace(/\s+/g, " ").slice(0, 40)}"`;
  // Sideways-scrolling strips, text cut with "…" on purpose, absolutely placed decorations and
  // things inside a box that clips them on purpose don't count.
  const exempt = (e, root) => {
    for (let p = e; p && p !== root; p = p.parentElement) {
      const ps = getComputedStyle(p);
      if (ps.textOverflow === "ellipsis" || ps.position === "absolute" || ps.position === "fixed") return true;
      if (p !== e && /(hidden|clip)/.test(ps.overflowX)) return true;
      if (p !== e && scrolls(p) && !pageScroller(p)) return true;
    }
    return false;
  };
  const lines = (el) => {
    const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    const mids = [];
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      if (!n.textContent.trim()) continue;
      const rg = document.createRange();
      rg.selectNodeContents(n);
      for (const x of rg.getClientRects()) if (x.width > 1) mids.push(x.top + x.height / 2);
    }
    mids.sort((a, b) => a - b);
    let count = 0;
    let last = -1e9;
    for (const m of mids) if (m - last > 6) { count++; last = m; }
    return count;
  };
  const cut = [];
  const wrapped = [];
  const broken = [];
  for (const root of roots) {
    for (const e of root.querySelectorAll("*")) {
      const r = e.getBoundingClientRect();
      if (r.width === 0 || r.height === 0 || !past(r) || exempt(e, root)) continue;
      if (e.parentElement && e.parentElement !== root && past(e.parentElement.getBoundingClientRect())) continue;
      cut.push(label(e));
    }
    const tw = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      const word = n.textContent.trim();
      if (word.length < 2 || word.length > 16 || /\s/.test(word)) continue;
      const pe = n.parentElement;
      if (!pe || pe.closest("input, textarea, select, [aria-hidden='true']")) continue;
      if (pe.getBoundingClientRect().width === 0) continue;
      if (lines(pe) >= 2 && pe.textContent.trim() === word) broken.push(`"${word}"`);
    }
  }
  // Short labels stay on one line, in the view and in the window's chrome (sidebar, top bar,
  // Settings list) alike.
  for (const b of document.querySelectorAll('button, a, [role="button"], [role="tab"]')) {
    const txt = (b.innerText || "").trim();
    const r = b.getBoundingClientRect();
    if (!txt || txt.length > 28 || txt.includes("\n") || r.width === 0) continue;
    if (getComputedStyle(b).visibility === "hidden") continue;
    if (lines(b) >= 2) wrapped.push(`"${txt}"`);
  }
  return { pageOverflow, cut: [...new Set(cut)], wrapped: [...new Set(wrapped)], broken: [...new Set(broken)] };
};

// The window's own chrome (sidebar, top bar, window controls, the Settings jump bar): every
// visible control outside the view lies fully inside the window. Only the part a scrolling strip
// shows counts (a chip scrolled out of a sideways-scrolling strip can be scrolled back); a box
// that merely clips, the app's root included, is what cuts a control off.
const CHROME = () => {
  const vw = window.innerWidth;
  const out = [];
  for (const b of document.querySelectorAll('button, a, [role="button"], input')) {
    if (b.closest("main")) continue;
    const cs = getComputedStyle(b);
    if (cs.visibility === "hidden" || Number(cs.opacity) === 0) continue;
    const br = b.getBoundingClientRect();
    let left = br.left;
    let right = br.right;
    for (let p = b.parentElement; p && p !== document.body; p = p.parentElement) {
      if (!/(auto|scroll)/.test(getComputedStyle(p).overflowX)) continue;
      const pr = p.getBoundingClientRect();
      left = Math.max(left, pr.left);
      right = Math.min(right, pr.right);
    }
    if (right - left <= 0 || br.height === 0) continue;
    if (right > vw + 1 || left < -1) out.push(`"${(b.innerText || b.getAttribute("aria-label") || b.getAttribute("placeholder") || b.tagName).trim().replace(/\s+/g, " ").slice(0, 40)}"`);
  }
  return [...new Set(out)];
};

const WINDOW_CONTROLS = { en: ["Minimize", "Close"], ar: ["تصغير", "إغلاق"] };
const SHOTS = process.env.DESKTOP_SMOKE_SHOTS;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });

const failures = [];
const unknownCommands = new Set();
const allCommands = new Set();
const arMissing = new Set();
let sectionsSeen = 0;

async function checkLayout(page, where) {
  const r = await page.evaluate(LAYOUT, "main");
  if (r.pageOverflow > 1) failures.push(`${where}: the page scrolls sideways by ${r.pageOverflow}px`);
  if (r.cut.length) failures.push(`${where}: cut off at the window edge: ${r.cut.slice(0, 6).join(", ")}`);
  if (r.wrapped.length) failures.push(`${where}: button text wraps onto two lines: ${r.wrapped.slice(0, 6).join(", ")}`);
  if (r.broken.length) failures.push(`${where}: a word is split across two lines: ${r.broken.slice(0, 6).join(", ")}`);
  const chrome = await page.evaluate(CHROME);
  if (chrome.length) failures.push(`${where}: window chrome cut off at the window edge: ${chrome.slice(0, 6).join(", ")}`);
  if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `${where.replace(/[^a-z0-9@x-]+/gi, "_")}.png`) });
}

const browser = await chromium.launch();
for (const lang of ["en", "ar"]) {
  for (const vp of SIZES) {
    const tag = `${lang}@${vp.width}x${vp.height}`;
    const ctx = await browser.newContext({ viewport: vp, locale: lang === "ar" ? "ar" : "en-US", userAgent: WEBVIEW2_UA });
    // Nothing leaves the machine: the test must not depend on outside services.
    await ctx.route((url) => !url.href.startsWith(base) && !url.href.startsWith("data:") && !url.href.startsWith("blob:"), (route) => route.abort("internetdisconnected"));
    const page = await ctx.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(String(e.message || e).slice(0, 200)));
    await page.addInitScript(SHELL, { lang });
    try {
      await page.goto(`${base}/index.html`);
      await page.waitForFunction(() => !!window.harbor?.navigate, null, { timeout: 30_000 });
      await page.waitForTimeout(1500);

      if ((await page.evaluate(() => document.documentElement.dataset.os)) !== "windows") failures.push(`${tag}: the app does not see itself as the Windows desktop app`);
      if (lang === "ar" && (await page.evaluate(() => document.documentElement.dir)) !== "rtl") failures.push(`${tag}: the page is not right to left`);
      const sw = await page.evaluate(async () => ("serviceWorker" in navigator ? (await navigator.serviceWorker.getRegistrations()).length : 0));
      if (sw) failures.push(`${tag}: a service worker is registered inside the desktop app (WebView2 then fails to load the app)`);

      for (const v of VIEWS) {
        await page.evaluate((v) => window.harbor.navigate(v), v);
        await page.waitForTimeout(1500);
        const info = await page.evaluate(() => {
          const mains = [...document.querySelectorAll("main")].filter((m) => m.getBoundingClientRect().width > 0);
          const labels = [...document.querySelectorAll("button[aria-label]")].filter((b) => b.getBoundingClientRect().width > 0).map((b) => b.getAttribute("aria-label"));
          return { mains: mains.length, labels };
        });
        if (!info.mains) failures.push(`${tag}/${v}: no <main> rendered`);
        for (const want of WINDOW_CONTROLS[lang]) if (!info.labels.includes(want)) failures.push(`${tag}/${v}: no "${want}" window control (the window has no title bar of its own)`);
        await checkLayout(page, `${tag}/${v}`);
      }

      // Settings: every section in its list, opened one by one.
      await page.evaluate(() => window.harbor.navigate("settings"));
      await page.waitForTimeout(1500);
      const sections = await page.evaluate(() => {
        const nav = [...document.querySelectorAll("nav")].find((n) => n.getBoundingClientRect().width > 0 && n.querySelector("button[data-section]"));
        return nav ? [...nav.querySelectorAll("button[data-section]")].map((b) => b.dataset.section) : [];
      });
      if (sections.length < 15) failures.push(`${tag}: the Settings list shows only ${sections.length} sections`);
      const navText = await page.evaluate(() => [...document.querySelectorAll("nav")].map((n) => n.innerText).join("\n"));
      if (/harbor\.site/i.test(navText)) failures.push(`${tag}/settings: the section list mentions harbor.site`);
      for (const id of sections) {
        const opened = await page.evaluate((id) => {
          const b = document.querySelector(`nav button[data-section="${id}"]`);
          b?.click();
          return !!b;
        }, id);
        if (!opened) {
          failures.push(`${tag}/settings "${id}": could not open it from the list`);
          continue;
        }
        sectionsSeen++;
        await page.waitForTimeout(900);
        await checkLayout(page, `${tag}/settings/${id}`);
        const site = await page.evaluate(() => {
          const main = [...document.querySelectorAll("main")].find((m) => m.getBoundingClientRect().width > 0);
          if (!main) return ["no <main>"];
          const hits = [];
          if (/harbor\.site/i.test(main.innerText)) hits.push("text");
          for (const e of main.querySelectorAll("*"))
            for (const at of ["href", "src", "placeholder", "title", "aria-label", "value"])
              if (/harbor\.site/i.test(e.getAttribute(at) || "")) hits.push(`${e.tagName.toLowerCase()}[${at}]`);
          return [...new Set(hits)];
        });
        if (site.length) failures.push(`${tag}/settings/${id}: mentions harbor.site (${site.join(", ")}), a service that no longer exists`);
      }

      if (lang === "ar") {
        // Arabic text keys are fine; anything else falls back to English.
        for (const k of await page.evaluate(() => [...window.__harborI18nMisses])) if (!/[؀-ۿ]/.test(k)) arMissing.add(k);
      }
      const smoke = await page.evaluate(() => ({ calls: [...new Set(window.__smoke.calls)], unknown: [...window.__smoke.unknown], appErrors: window.__smoke.appErrors }));
      for (const c of smoke.calls) allCommands.add(c);
      for (const c of smoke.unknown) unknownCommands.add(c);
      if (errors.length) failures.push(`${tag}: page errors ${JSON.stringify([...new Set(errors)].slice(0, 5))}`);
      if (smoke.appErrors.length) failures.push(`${tag}: Harbor's error screen came up: ${JSON.stringify([...new Set(smoke.appErrors)].slice(0, 5))}`);
    } catch (e) {
      failures.push(`${tag}: the run stopped: ${String(e.message || e).split("\n")[0]}${errors.length ? ` (page errors ${JSON.stringify(errors.slice(0, 3))})` : ""}`);
    } finally {
      await ctx.close();
    }
  }
}
if (arMissing.size) failures.push(`ar: missing Arabic for ${arMissing.size} texts: ${JSON.stringify([...arMissing])}`);
await browser.close();
server.close();

console.log(`desktop-smoke: native commands called: ${[...allCommands].sort().join(", ")}`);
if (unknownCommands.size) console.log(`desktop-smoke: commands the stand-in does not know (answered null): ${[...unknownCommands].sort().join(", ")}`);
if (failures.length) {
  console.error("desktop-smoke: FAILED");
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log(
  `desktop-smoke: ${VIEWS.length} views and ${sectionsSeen / (SIZES.length * 2)} Settings sections at ${SIZES.map((s) => `${s.width}x${s.height}`).join(" and ")} in English and Arabic: no page errors, every view has a <main> and window controls, nothing wider than the window, no wrapped button labels, no missing Arabic, right to left in Arabic, no service worker, no harbor.site.`,
);
