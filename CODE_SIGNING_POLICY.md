# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

## What is signed

Only the Windows installer, `harbor-windows-setup.exe`, as published on this repository's
[releases page](https://github.com/Sultan-it-1/harbor-/releases). It is built from this repository's
source by the [tauri-build](.github/workflows/tauri-build.yml) GitHub Actions workflow, and each
signing request is approved by hand before the release is published.

The installer also carries unsigned binaries from other open source projects, which are not signed
with this project's certificate: [mpv](https://mpv.io/) (`libmpv-2.dll`, `mpv.exe`),
[FFmpeg](https://ffmpeg.org/) (`ffmpeg.exe`, `ffprobe.exe`, built by
[BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds)) and
[yt-dlp](https://github.com/yt-dlp/yt-dlp) (`yt-dlp.exe`). The workflow downloads each of them from
its project's releases and checks it against a pinned or published checksum.

## Team roles

- Committers and reviewers: [Sultan-it-1](https://github.com/Sultan-it-1)
- Approvers: [Sultan-it-1](https://github.com/Sultan-it-1)

Changes proposed by anyone else (pull requests) are reviewed by a committer before they are merged.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it.

Harbor has no telemetry or analytics of its own. It connects to other systems only to do what you
use it for:

- the addons you install, and the accounts you sign in to (Stremio, Trakt, Simkl, debrid services);
- the public catalog and artwork services that show titles, posters and ratings;
- other peers, when you play a torrent source (they can see your IP address, as with any torrent);
- the Watch Together relay you set up on your own Cloudflare account, when you join a room.

Each of these services has its own privacy policy.
