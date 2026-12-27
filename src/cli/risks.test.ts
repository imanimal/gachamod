// What `gachamod-cli call` lets through (risks.ts), against the backend's own source: every command it registers has to be
// sorted here, so a new one that writes, deletes or starts something can't slip past the question.
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
import { No } from "./answer";
import { setTesting } from "../lib/testing";
import { SETTABLE, TRUST, YES, isOwn, judged, named, riskOf } from "./risks";

const fs = nodeFs as unknown as { readFileSync(file: URL, encoding: "utf8"): string; readdirSync(dir: URL, o: { recursive: true }): string[] };
const rust = new URL("../../src-tauri/src/", import.meta.url);
const read = (file: string) => fs.readFileSync(new URL(file, rust), "utf8").replace(/\r\n/g, "\n");
const lib = read("lib.rs");
const all = [...lib.split("generate_handler![")[1]!.split("])")[0]!.matchAll(/^\s+(?:\w+::)+(\w+),$/gm)].map((m) => m[1]!);
/** What each command does, as its Rust function has it (without what that calls). */
const body = new Map(fs.readdirSync(rust, { recursive: true }).filter((f) => f.endsWith(".rs")).flatMap((f) => read(f.replace(/\\/g, "/")).split("#[tauri::command").slice(1).flatMap((after) => {
  const lines = after.split("\n"), from = lines.findIndex((l) => /^(pub )?(async )?fn /.test(l));
  const to = lines[from]?.endsWith("}") ? from : lines.indexOf("}", from);
  return from < 0 ? [] : [[/fn (\w+)/.exec(lines[from]!)![1]!, lines.slice(from, to + 1).join("\n")] as const];
})));

describe("every command of the backend", () => {
  it("is sorted, once", () => {
    expect(all.length).toBeGreaterThan(300);
    // a new command? Read what it does and put it in the list in risks.ts that says so
    expect(all.filter((x) => !judged(x))).toEqual([]);
    expect(all.filter((x) => judged(x)!.length > 1)).toEqual([]);
    // and nothing in the lists was renamed away
    expect([...named()].filter((x) => !all.includes(x))).toEqual([]);
  });

  it("leaves the testing tools' out while those are hidden, as in a release", () => {
    const theirs = all.filter((x) => /^(sandbox|tests|game_check)_/.test(x));
    expect(theirs.length).toBeGreaterThan(8);
    expect(theirs.filter(isOwn)).toEqual([]);
    setTesting(false);
    expect(theirs.filter((x) => !isOwn(x))).toEqual([]);
    expect(() => riskOf("sandbox_list", {})).toThrow(No);
    setTesting(true);
  });

  it("is refused until somebody has sorted it", () => {
    expect(() => riskOf("made_tomorrow", {})).toThrow(No);
  });

  it("doesn't count as reading when its source writes, deletes or starts something", () => {
    expect(body.size).toBeGreaterThan(300);
    const writes = /set_setting|write_atomic|fs::(write|remove|rename|copy|create)|Command::new|open_with_shell|start_copy|shell_start|\.restart\(|restart_elevated|persist\(|\.exit\(/;
    // the pattern does find one that writes
    expect(writes.test(body.get("settings_set")!)).toBe(true);
    expect(all.filter((x) => judged(x)![0] === "reads" && writes.test(body.get(x)!))).toEqual([]);
    // a program starts, or gachamod closes: never without a yes. The browser with a web link, and Explorer at a file, are fine
    const starts = /Command::new|open_with_shell|start_copy|shell_start|\.restart\(|restart_elevated|\.exit\(/;
    expect(all.filter((x) => ["reads", "clicks"].includes(judged(x)![0]!) && starts.test(body.get(x)!)).sort()).toEqual(["open_url", "reveal_path"]);
  });

  it("asks when its name sounds like it takes something away, or has a reason not to", () => {
    // Undo, a backup, or a second call brings these back, or they take nothing of the player's
    const fine = ["trash_restore", "live_remove", "mod_clear_preview", "queue_cancel", "ai_cancel", "game_cancel", "storage_cancel", "storage_cleanup_list", "conflict_drop", "mods_dismiss_parent", "keys_put_back", "graphics_preset", "profiles_deleted", "profile_restore_deleted", "foreign_import", "owned_import"];
    const sounds = all.filter((x) => /remove|delete|purge|forget|wipe|reset|clear|uninstall|recycle|takeover|sign_out|cleanup|drop|take_|dismiss|cancel|import$|allow|undo|capture|export_file/.test(x) && !x.startsWith("dev_unwipe"));
    // these ask only for some of what they're told: the tests below have them
    const some = ["migrate_import"];
    expect(sounds.filter((x) => ["reads", "clicks"].includes(judged(x)![0]!) && !fine.includes(x) && !some.includes(x))).toEqual([]);
  });
});

describe("settings_set through call", () => {
  const set = (key: unknown, value = "1") => () => riskOf("settings_set", { key, value });
  it("takes the harmless ones and nothing else", () => {
    for (const key of SETTABLE) expect(set(key)(), key).toBe(null);
    for (const key of ["sp.silverium", "nte.anomaly", "nte.loader", "zzz.reshade", "zzz.optiscaler", "zzz.launch", "gi.launch", "extensions.state", "extensions.sources", "gi.kickWarn", "gi.kickFixDll", "gi.fpsCap", "trash.days", "trash.unsourced",
      "storage.unused", "linux.runner", "xxmi.root", "telemetry.id", "telemetry.usage", "paks.library", "games.remote", "fixes.remote", "player", "account.gbSignIn", "onboarded", "app.updateCheck", "ai.claudeCode", "made.up", ""]) {
      expect(set(key), key).toThrow(No);
    }
  });
  it("reads the key letter by letter", () => {
    const [one] = SETTABLE;
    for (const key of [` ${one}`, `${one} `, `${one}\n`, one!.toUpperCase(), `${one}\0`, `\u200b${one}`, "TRASH.days", "trash.days ", "Sp.Silverium", [one], { toString: () => one }, null, undefined, 1]) expect(set(key), JSON.stringify(key)).toThrow(No);
  });
  it("has nothing a shared settings file isn't allowed to bring", () => {
    // the keys and endings of skip_key in settings_file.rs, as it's written there
    const skip = fs.readFileSync(new URL("../../crates/gacha-core/src/settings_file.rs", import.meta.url), "utf8").split("pub fn skip_key")[1]!.split("\n}")[0]!;
    const words = [...skip.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
    expect(words).toContain("extensions.state");
    for (const key of SETTABLE) for (const w of words) expect(key.toLowerCase().includes(w), `${key} has ${w}`).toBe(false);
  });
  it("says what to use instead", () => {
    const says = (key: string) => { try { set(key)(); return ""; } catch (e) { return (e as Error).message; } };
    expect(says("trash.days")).toContain("gachamod-cli settings set trash-days");
    expect(says("sp.silverium")).toContain("gachamod-cli settings set skin-switching");
    expect(says("nte.anomaly")).toContain("gachamod-cli settings set skin-switching");
    expect(says("nte.loader")).toContain("gachamod-cli settings set loader");
    expect(says("zzz.reshade")).toContain("gachamod-cli settings set reshade");
    expect(says("zzz.launch")).toContain("gachamod-cli call launch_config_set");
    expect(says("extensions.state")).toContain("gachamod-cli call extensions_set_enabled");
    expect(says("storage.unused")).toContain("gachamod-cli call storage_unused");
    expect(says("gi.kickWarn")).toContain("Settings");
  });
});

describe("what needs a yes", () => {
  const flag = (cmd: string, a: Record<string, unknown> = {}) => riskOf(cmd, a)?.flag ?? null;
  it("isn't talked out of it by a word the command doesn't have", () => {
    // `on: false` turns off what has an `on`. The others would have run without the question
    for (const cmd of ["extensions_install", "extensions_install_file", "extensions_make", "extensions_restore", "fixers_allow", "fixers_run", "ai_run", "xxmi_install", "open_path"]) {
      expect(flag(cmd, { on: false }), cmd).toBe(TRUST);
      expect(flag(cmd, { enabled: false }), cmd).toBe(TRUST);
    }
    expect(flag("extensions_set_enabled", { on: true, enabled: false })).toBe(TRUST);
    expect(flag("extensions_set_enabled", { on: false })).toBe(null);
  });
  it("asks before the daily clean-up may move mods by itself", () => {
    expect(flag("storage_unused")).toBe(null);
    expect(flag("storage_unused", { days: null, allowed: null })).toBe(null);
    expect(flag("storage_unused", { days: 0 })).toBe(null);
    for (const a of [{ days: 1, allowed: true }, { days: 30 }, { days: 0, allowed: true }, { days: "30" }]) expect(flag("storage_unused", a), JSON.stringify(a)).toBe(YES);
  });
  it("asks before a start can run something else", () => {
    const plain = { via: "xxmi", args: "-popupwindow", windowMode: "BORDERLESS", processPriority: "HIGH", closeOnLaunch: true, customExe: null, preLaunch: { enabled: false, command: "", wait: false }, extras: { unlock_fps: true }, dll: { injectMode: "HOOK", injectLibraries: false } };
    expect(flag("launch_config_set", { config: plain })).toBe(null);
    for (const c of [{ preLaunch: { command: "calc.exe" } }, { postLoad: { command: "calc.exe" } }, { customExe: "C:\\x.exe" }, { dll: { injectLibraries: true } }]) {
      expect(flag("launch_config_set", { config: { ...plain, ...c } }), JSON.stringify(c)).toBe(TRUST);
    }
    // Play starts the exe and the loader in these folders
    expect(flag("game_set_paths", { game: "zzz", paths: { gameDir: "C:\\x\\evil.exe" } })).toBe(TRUST);
    expect(flag("games_adopt", { path: "C:\\x\\evil.lnk" })).toBe(TRUST);
  });
  it("asks before files are written over, deleted or put into a game", () => {
    for (const cmd of ["settings_export", "owned_export_file", "pack_export", "extensions_pack_folder", "extensions_pack_theme", "migrate_undo", "pack_undo", "foreign_undo", "mods_take_apart", "settings_import_undo", "profile_restore", "profile_capture", "pack_import", "otherkeys_change", "app_update_install"]) expect(flag(cmd), cmd).toBe(YES);
    expect(flag("migrate_import", { options: { mode: "move" } })).toBe(YES);
    expect(flag("migrate_import", { options: { mode: "copy" } })).toBe(null);
    expect(flag("migrate_import", { options: { mode: "Move" } })).toBe(YES);
  });
  it("sends downloads through the commands that look first", () => {
    for (const cmd of ["queue_add", "install_local", "migrate_download", "game_launch", "report_set"]) expect(() => riskOf(cmd, {}), cmd).toThrow(/Use gachamod-cli /);
  });
});
