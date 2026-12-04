<div align="center">

<img src="docs/media/harbor-mark.svg" width="72" alt="Harbor">

# Harbor App for Windows

A Stremio client for Windows.

<a href="https://github.com/Sultan-it-1/harbor-/releases/latest/download/harbor-windows-setup.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%20installer-0078D4?style=for-the-badge&logo=windows&logoColor=white"></a>

<sub><a href="https://github.com/Sultan-it-1/harbor-/releases">All releases</a> · <a href="https://github.com/Sultan-it-1/harbor-/actions/workflows/tauri-build.yml">Builds</a> · <a href="https://github.com/Sultan-it-1/Harbor-App">Android app</a></sub>

</div>

This repository is the Windows desktop app only. It has the features of the Android app,
[Harbor App](https://github.com/Sultan-it-1/Harbor-App) 1.1.0, built from the same interface, with
a desktop player and desktop downloads. The Android APK is published in that repository.

## Features

- Home, Discover, Movies, Shows, Anime (AniList), Calendar, My Library, Live TV, Downloads and Addons, with search across your addons.
- Plays in mpv (libmpv, bundled with the app), which decodes Dolby and DTS audio itself.
- Addon subtitles with adjustable size, colour, outline, shadow or background box, position and delay, plus line-by-line sync to the audio.
- Two subtitles at once (for example Arabic and English), stacked or side by side, each with its own look and delay.
- Hold the left mouse button on the video, or hold the play/pause key, to play at 2x until you let go.
- Open the current stream in VLC, mpv, PotPlayer or MPC-HC when one is installed, or in Windows' default video app.
- Skip-intro button, sleep timer, picture-in-picture, and switching source without leaving the player.
- Download a movie, an episode or a whole season to a folder you choose, with its subtitles, and play it offline: Play on a downloaded title opens the saved file. Downloads run two at a time, can be paused, and carry on from where they stopped after a dropped connection or a restart.
- Plays video files from a folder on your computer (My Library → Local).
- Watched marks on posters and episodes from Harbor's history, your Stremio library and Trakt.
- Sign in to Stremio, Trakt and Simkl; Trakt and Simkl can use your own API keys.
- Live TV from M3U or Xtream playlists, with an EPG guide and multi-view.
- Watch Together rooms through your own relay (Harbor can set one up on your Cloudflare account).
- English and Arabic, with a right-to-left layout in Arabic. Themes and custom themes.
- `stremio://` install links open in Harbor; optionally close to the system tray instead of quitting.

## Install

1. Download [`harbor-windows-setup.exe`](https://github.com/Sultan-it-1/harbor-/releases/latest/download/harbor-windows-setup.exe).
2. Run it. It installs for your Windows user only, so no administrator rights are needed.
3. Windows SmartScreen may warn because the installer isn't code-signed: choose **More info**, then **Run anyway**.

To update, open **Settings**: the **Updates** card at the top checks this repository's releases.
**Update** downloads the new installer inside the app, checks it against the release's SHA-256 and
installs it over the old version (your settings stay), then Harbor starts again. A build older than
this card: download the newest installer and run it once. To remove Harbor, use Windows
Settings → Apps.

Each release lists the installer's SHA-256, so you can check the file you downloaded
(`Get-FileHash harbor-windows-setup.exe` in PowerShell).

### التثبيت

1. حمّل [`harbor-windows-setup.exe`](https://github.com/Sultan-it-1/harbor-/releases/latest/download/harbor-windows-setup.exe).
2. شغّله. يتثبّت لمستخدم ويندوز الحالي فقط، وما يحتاج صلاحيات مسؤول.
3. إذا طلع تحذير SmartScreen (لأن المثبّت غير موقّع): اضغط **More info** ثم **Run anyway**.

للتحديث افتح **الإعدادات**: بطاقة **التحديثات** فوق تفحص إصدارات هذا الريبو. زر **تحديث** ينزّل
المثبّت الجديد داخل البرنامج، ويطابقه مع SHA-256 حق الإصدار، ويثبّته فوق النسخة القديمة (إعداداتك
تبقى)، وبعدها يفتح Harbor من جديد. النسخ الأقدم اللي ما فيها البطاقة: حمّل المثبّت الأحدث وشغّله مرة
وحدة.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/). Releases are signed once this is set up; until then
the installer is unsigned. Who builds, reviews and approves releases, and Harbor's privacy policy:
[CODE_SIGNING_POLICY.md](./CODE_SIGNING_POLICY.md).

## Development

Needs Node.js 22, pnpm 9, Rust (stable, `x86_64-pc-windows-msvc`) and 7-Zip on Windows.

```bash
pnpm install
pnpm dev                      # the interface alone, at http://localhost:1420

pnpm run setup:libmpv         # libmpv-2.dll (the player), pinned by checksum
pnpm run setup:mpv            # mpv.exe (thumbnails, recordings)
pnpm tauri dev                # the Windows app
```

The app also bundles `yt-dlp`, `ffmpeg` and `ffprobe`: put them in `src-tauri/binaries/` as
`yt-dlp-x86_64-pc-windows-msvc.exe`, `ffmpeg-x86_64-pc-windows-msvc.exe` and
`ffprobe-x86_64-pc-windows-msvc.exe` (the build workflow shows where each comes from), then:

```bash
pnpm tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

Checks:

```bash
pnpm run check:i18n                         # every text has Arabic
pnpm build && pnpm run test:desktop         # every screen and Settings section, English and Arabic
```

| Path | What |
| --- | --- |
| `src/` | React interface (the same as the Android app's) |
| `src-tauri/` | Windows app: window, mpv player, downloads, installer |
| `harbor-core/` | Shared Rust code: stream parsing, filtering, scoring |
| `relay/` | Optional Watch Together relay (Settings → Watch Together relay) |
| `tests/` | Desktop smoke test |

### Releases

Run **tauri-build** from the Actions tab on `main`. It builds the installer on Windows, installs,
updates and uninstalls it to check it, and publishes it as the latest release. A build of any other
branch is published as a pre-release. Once SignPath is set up ([`.signpath/README.md`](.signpath/README.md)),
each build waits for its signing request to be approved on SignPath and publishes the signed installer.

## Credits

Harbor App is based on [Harbor](https://github.com/Harborofficial/Harbor) by its original developers, used under the MIT license.

## Disclaimer

Harbor hosts no media and ships no content addons. You choose which addons and sources to use and are responsible for complying with the laws where you live. Not affiliated with Stremio.

## License

[MIT](./LICENSE)
