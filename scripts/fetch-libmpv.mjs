// libmpv-2.dll (the desktop player) for the Windows build. It comes out of shinchiro's mpv dev
// package, the same release fetch-mpv.mjs takes mpv.exe from, pinned by the archive's SHA-256.
// (The DLL used to be a single file on upstream Harbor's releases, which are gone.) The import
// library it links against (src-tauri/libmpv/mpv.lib) is in the repository.
// HARBOR_LIBMPV_URL may point at a libmpv-2.dll directly instead (no checksum then).
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const RELEASE = "20261010";
const ASSET = "mpv-dev-x86_64-20261010-git-b2c255c13e.7z";
const SHA256 = "394490ed6354c2294b87c63dfa3663b23524b5551aace9cbe35c4085682b14fa";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dest = join(root, "src-tauri", "libmpv", "libmpv-2.dll");

if (process.platform !== "win32" && !process.env.HARBOR_LIBMPV_FORCE) {
  console.log("[libmpv] not Windows, skipping (mac and linux link system libmpv)");
  process.exit(0);
}

if (existsSync(dest) && statSync(dest).size > 0) {
  console.log(`[libmpv] ${dest} already present`);
  process.exit(0);
}

async function download(url) {
  console.log(`[libmpv] fetching ${url}`);
  const res = await fetch(url, { redirect: "follow" });
  if (!res.ok) throw new Error(`[libmpv] download failed (${res.status} ${res.statusText})`);
  return Buffer.from(await res.arrayBuffer());
}

function findFile(dir, name) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      const found = findFile(path, name);
      if (found) return found;
    } else if (entry.name === name) {
      return path;
    }
  }
  return null;
}

mkdirSync(dirname(dest), { recursive: true });

if (process.env.HARBOR_LIBMPV_URL) {
  const buf = await download(process.env.HARBOR_LIBMPV_URL);
  writeFileSync(dest, buf);
  console.log(`[libmpv] wrote ${dest} (${(buf.length / 1048576).toFixed(1)} MB)`);
  process.exit(0);
}

const temp = mkdtempSync(join(tmpdir(), "harbor-libmpv-"));
try {
  const bytes = await download(`https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/${RELEASE}/${ASSET}`);
  const digest = createHash("sha256").update(bytes).digest("hex");
  if (digest !== SHA256) throw new Error(`[libmpv] checksum mismatch (expected ${SHA256}, got ${digest})`);
  const archive = join(temp, ASSET);
  writeFileSync(archive, bytes);

  const extracted = join(temp, "extracted");
  mkdirSync(extracted);
  try {
    execFileSync("7z", ["x", "-y", archive, `-o${extracted}`], { stdio: "inherit" });
  } catch {
    throw new Error("[libmpv] extraction failed; install 7-Zip and ensure `7z` is on PATH");
  }

  const dll = findFile(extracted, "libmpv-2.dll");
  if (!dll || statSync(dll).size === 0) throw new Error("[libmpv] libmpv-2.dll was not found in the archive");
  copyFileSync(dll, dest);
  console.log(`[libmpv] wrote ${dest} (${(statSync(dest).size / 1048576).toFixed(1)} MB)`);
} finally {
  rmSync(temp, { recursive: true, force: true });
}
