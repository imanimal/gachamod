import { expect, test, vi } from "vitest";

const went = vi.hoisted(() => ({ to: [] as unknown[] }));
vi.mock("./api", () => ({ errorText: (e: unknown) => String(e), shell: { openUrl: async () => {} }, xxmi: { open: async () => {} }, settings: { get: async () => null, set: async () => {} } }));
vi.mock("./here", () => ({ showsPage: () => false }));
vi.mock("./store", () => ({ currentGame: () => null, currentRoute: () => ({ view: "home" }), go: (r: unknown) => { went.to.push(r); } }));
vi.mock("../ui/toast", () => ({ toast: () => {}, toastHelper: () => {} }));
vi.mock("../screens/settings/settingsSearch", () => ({ sectionOf: (s: string) => s }));

import { placeFor } from "./places";

/** Messages of the core that end with a page in Settings, word for word. */
test.each([
  ["Silverium may not know this version of the game yet. If this happens again, turn off switching skins in Settings, In game", "Switch skins in game", "ingame"],
  ["Pick the game folder first in Settings, Games", "Game folders", "games"],
  ["Neverness to Everness only loads mods with a mod loader, and there is none in the game's folder. gachamod can set one up in Settings, Games", "Game folders", "games"],
  ["The pre-launch command in Launch options didn't start", "Launch options", "launch"],
  ["Zenless Zone Zero only starts from Steam, so XXMI Launcher may not start it. Turn on Restart Steam when Play needs it in Launch options", "Launch options", "launch"],
])("%s", (text, label, section) => {
  const b = placeFor(text);
  expect(b?.label).toBe(label);
  void b!.run();
  expect(went.to.pop()).toEqual({ view: "settings", section });
});
