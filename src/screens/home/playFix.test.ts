import { beforeEach, expect, test, vi } from "vitest";

const done = vi.hoisted(() => ({ log: [] as string[], loaders: true }));
vi.mock("../../lib/setup", () => ({ installLoaders: async (ids: string[]) => { done.log.push(`install ${ids.join()}`); return done.loaders ? [] : null; }, setupError: () => "offline", pickGameFolder: async () => { done.log.push("pick"); } }));
vi.mock("../../lib/api", () => ({ errorText: (e: unknown) => String(e), switcher: { set: async (g: string, on: boolean) => { done.log.push(`switcher ${g} ${on}`); } } }));
vi.mock("../../ui/toast", () => ({ toast: (text: string, _: unknown, a?: { label: string }) => { done.log.push(`toast ${text} [${a?.label}]`); } }));
vi.mock("./gameNews", () => ({ showFolder: (path: string) => ({ label: "Show folder", run: () => { done.log.push(`folder ${path}`); } }) }));

import type { GameState } from "../../lib/api";
import { playFix } from "./playFix";

const zzz = { id: "zzz", name: "Zenless Zone Zero", short: "Zenless" } as GameState;
const fix = (en: string, detail?: string) => playFix(zzz, en, detail, () => { done.log.push("again"); }, () => { done.log.push("restart"); });
beforeEach(() => { done.log = []; done.loaders = true; });

/** Each message a start can end with (gacha-core launch.rs, xxmi.rs, xxmi_setup.rs, paks/), its button, and what a press does. */
test.each([
  ["Can't find Zenless Zone Zero on this PC. If it's installed, pick the game folder", "Pick the game folder", ["pick"]],
  ["XXMI Launcher.exe isn't there anymore. An antivirus may have taken it (C:\\XXMI\\XXMI Launcher.exe)", "Install it again", ["install zzz", "again"]],
  ["Windows couldn't find XXMI Launcher.exe. An antivirus may have taken it (C:\\x)", "Install it again", ["install zzz", "again"]],
  ["Zenless Zone Zero's mod loader is missing d3d11.dll. An antivirus may have taken it (C:\\x\\d3d11.dll)", "Install it again", ["install zzz", "again"]],
  ["Zenless Zone Zero's mod loader isn't installed", "Set up Zenless", ["install zzz", "again"]],
  ["Silverium's files are gone. An antivirus may have taken them", "Install it again", ["switcher zzz true", "again"]],
  ["Zenless Zone Zero is already running. Close it, then press Play", "Close it and play", ["restart"]],
  ["XXMI Launcher is open. Close it, then press Play again", "Try again", ["again"]],
  ["Windows couldn't start XXMI Launcher.exe. Try again, or restart the PC (C:\\x (Windows error 31))", "Try again", ["again"]],
  ["Windows didn't start XXMI Launcher.exe. If an admin prompt came up, allow it and try again", "Try again", ["again"]],
  ["The mod loader's files aren't here anymore. An antivirus may have taken them. Press Play to load them again", "Try again", ["again"]],
])("%s", async (en, label, does) => {
  const f = fix(en);
  expect(f?.label).toBe(label);
  await f!.run();
  expect(done.log).toEqual(does);
});

test("the folder with the other mod loader in it", async () => {
  await fix("Another mod loader is in the game's folder already (Aurora). Take it out with the app that put it there, then try again (D:\\SP\\Win64)", "D:\\SP\\Win64")!.run();
  expect(done.log).toEqual(["folder D:\\SP\\Win64"]);
});

test("a loader that doesn't come back says why, and nothing starts", async () => {
  done.loaders = false;
  await fix("Zenless Zone Zero's mod loader isn't installed")!.run();
  expect(done.log).toEqual(["install zzz", "toast Couldn't install the mod loaders: offline [Try again]"]);
});

test("one that names a page gets the button for that page", () => {
  expect(fix("The pre-launch command in Launch options didn't start")).toBeUndefined();
});
