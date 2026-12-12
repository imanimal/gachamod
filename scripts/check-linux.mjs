// Type-checks the Rust code for Linux on a Windows PC: `node scripts/check-linux.mjs` (extra arguments go to cargo).
// It finds compile errors only. Nothing is linked or run, so the tests still need the Linux workflow
// (.github/workflows/linux.yml).
//
// Needs, once: `rustup target add x86_64-unknown-linux-gnu`, gcc and g++ on PATH (MinGW's do), and `npm run build`
// (the app embeds dist/ when it compiles).
//
// How it gets past the parts that need Linux: cargo's build scripts for the bundled C libraries (SQLite, unrar, zstd)
// compile them with the Windows gcc, which is enough because a check never links them, and scripts/linux/pkg-config.cmd
// answers for GTK and WebKit, which aren't installed here.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const TARGET = "x86_64-unknown-linux-gnu";
const env = {
  ...process.env,
  CC_x86_64_unknown_linux_gnu: "gcc",
  CXX_x86_64_unknown_linux_gnu: "g++",
  AR_x86_64_unknown_linux_gnu: "ar",
  PKG_CONFIG_ALLOW_CROSS: "1",
  PKG_CONFIG: fileURLToPath(new URL("./linux/pkg-config.cmd", import.meta.url)),
};
// gachamod-setup is the Windows installer and has no Linux build
const args = ["check", "--workspace", "--exclude", "gachamod-setup", "--tests", "--target", TARGET, ...process.argv.slice(2)];
const run = spawnSync("cargo", args, { stdio: "inherit", env });
process.exit(run.status ?? 1);
