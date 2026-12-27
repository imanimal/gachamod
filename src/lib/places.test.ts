import { expect, test, vi } from "vitest";

const went = vi.hoisted(() => ({ to: [] as unknown[], did: [] as string[], open: [] as string[] }));
vi.mock("./api", () => ({ errorText: (e: unknown) => String(e), about: { relaunch: async () => { went.did.push("relaunch"); } }, admin: { restart: async () => { went.did.push("admin"); return true; } }, shell: { openUrl: async () => {} }, xxmi: { open: async () => {} }, settings: { get: async () => null, set: async () => {} } }));
vi.mock("./here", () => ({ showsPage: () => false }));
vi.mock("../screens/home/PlayButton", () => ({ closeGame: (g: { id: string }) => { went.did.push(`close ${g.id}`); } }));
vi.mock("./store", () => ({ allGames: () => went.open.map((id) => ({ id, running: true })), currentGame: () => null, currentRoute: () => ({ view: "home" }), go: (r: unknown) => { went.to.push(r); } }));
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

/** What the message asks for is one press away, not a page about it. */
test.each([
  ["Windows didn't let gachamod change a file. If it's in a protected folder like Program Files, restart gachamod as administrator. Otherwise close any program using it and try again", "Restart as administrator", "admin"],
  ["The local database is stuck after an earlier error. Restart gachamod", "Restart gachamod", "relaunch"],
  ["gachamod's trash folder has no free place right now. Restart gachamod, then try again", "Restart gachamod", "relaunch"],
  ["Close the game first. Mods can't move while it has them open", "Close the game", "close zzz"],
  ["Zenless Zone Zero is running. Close it, then try again", "Close the game", "close zzz"],
  ["A file is in use by another program. Close the game or the tool using it, then try again", "Close the game", "close zzz"],
])("%s", async (text, label, does) => {
  went.open = ["zzz"];
  const b = placeFor(text);
  expect(b?.label).toBe(label);
  await b!.run();
  await vi.waitFor(() => expect(went.did.pop()).toBe(does));
});

test("no button closes a game when it isn't clear which one", () => {
  went.open = ["zzz", "gi"];
  expect(placeFor("Close the game first. Mods can't move while it has them open")).toBeUndefined();
  went.open = [];
  expect(placeFor("Close the game first. Mods can't move while it has them open")).toBeUndefined();
});
