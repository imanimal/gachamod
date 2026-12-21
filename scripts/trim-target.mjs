// Keeps Rust's build folder (target/) from growing without end. Runs before `npm run app`, `installer` and `release`.
// Cargo never deletes anything by itself: every change of features, profile or Rust version leaves a new copy of the
// incremental cache and of the compiled dependencies next to the old ones, which reached 200+ GB here.
//
// 1. Incremental caches (target/<profile>/incremental/<crate>-<hash>) nobody has built in 3 days go. The ones in use
//    get a new session on every build, so they're always recent.
// 2. If target/ is still over LIMIT_GB, compiled dependencies and build-script output untouched for 7 days go too.
//    Anything still needed is rebuilt on the next build, which takes a little longer once.
// 3. In each target/release/bundle folder only the newest installer of each kind stays, with its .sig.
// Skipped while cargo is running, so a build in another window never loses files under it.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const TARGET = fileURLToPath(new URL("../target/", import.meta.url));
const LIMIT_GB = 10;
const DAY = 24 * 60 * 60 * 1000;
const now = Date.now();

function cargoRunning() {
  try {
    if (process.platform === "win32") return /cargo\.exe/i.test(execSync('tasklist /FI "IMAGENAME eq cargo.exe" /NH', { encoding: "utf8" }));
    return execSync("pgrep -x cargo || true", { encoding: "utf8" }).trim() !== "";
  } catch { return false; }
}

/** Bytes in a file or folder, and its newest change. */
function measure(path) {
  let bytes = 0;
  let newest = 0;
  const walk = (p) => {
    let st;
    try { st = statSync(p); } catch { return; }
    newest = Math.max(newest, st.mtimeMs);
    if (!st.isDirectory()) { bytes += st.size; return; }
    let names = [];
    try { names = readdirSync(p); } catch { return; }
    for (const n of names) walk(join(p, n));
  };
  walk(path);
  return { bytes, newest };
}

const entries = (dir) => { try { return readdirSync(dir).map((n) => join(dir, n)); } catch { return []; } };
let freed = 0;
const remove = (path, bytes) => { try { rmSync(path, { recursive: true, force: true }); freed += bytes; } catch { /* locked: next time */ } };

if (existsSync(TARGET) && !cargoRunning()) {
  const profiles = entries(TARGET).filter((p) => { try { return statSync(p).isDirectory(); } catch { return false; } });
  for (const profile of profiles) {
    for (const crate of entries(join(profile, "incremental"))) {
      const m = measure(crate);
      if (now - m.newest > 3 * DAY) remove(crate, m.bytes);
    }
  }
  if (measure(TARGET).bytes > LIMIT_GB * 1e9) {
    for (const profile of profiles) {
      for (const sub of ["deps", "build", ".fingerprint"]) {
        for (const item of entries(join(profile, sub))) {
          const m = measure(item);
          if (now - m.newest > 7 * DAY) remove(item, m.bytes);
        }
      }
    }
  }
  for (const kind of entries(join(TARGET, "release", "bundle"))) {
    const byExt = new Map();
    for (const file of entries(kind)) {
      if (file.endsWith(".sig")) continue;
      let st;
      try { st = statSync(file); } catch { continue; }
      if (!st.isFile()) continue;
      const ext = file.slice(file.lastIndexOf("."));
      byExt.set(ext, [...(byExt.get(ext) ?? []), { file, time: st.mtimeMs, bytes: st.size }]);
    }
    for (const files of byExt.values()) {
      for (const old of files.sort((a, b) => b.time - a.time).slice(1)) {
        remove(old.file, old.bytes);
        if (existsSync(`${old.file}.sig`)) remove(`${old.file}.sig`, 0);
      }
    }
  }
  if (freed > 1e8) console.log(`Deleted ${(freed / 1e9).toFixed(1)} GB of old build files from target/`);
}
