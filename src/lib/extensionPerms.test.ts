// What a package asks for: the keys, which the backend makes the same way (gacha-core extensions.rs `keys`), and the words.
import { expect, it } from "vitest";
import type { NeededApp } from "./api/extensions";
import { appKey, permKeys, permsOf } from "./extensionPerms";

const none = { library: false, player: false, net: [], files: [], manage: [] };
const app = (more: Partial<NeededApp>): NeededApp => ({ name: "Companion", paths: [], required: true, ...more });

it("names permissions as the backend does", () => {
  const permissions = { library: true, player: true, net: ["https://api.example.com"], files: ["%LOCALAPPDATA%/Some App\\exports\\"], manage: ["mods" as const, "menu" as const] };
  expect(permKeys({ permissions, needs: [] }).sort())
    .toEqual(["files:%localappdata%\\some app\\exports", "library", "manage:menu", "manage:mods", "net:https://api.example.com", "player"]);
});

it("names an app with everything it starts, as the backend does", () => {
  // extensions/tests.rs an_app_key_holds_what_it_starts has the same one
  expect(appKey(app({ name: "My \"app\" é", open: "x-y://a", paths: ["%APPDATA%\\a.exe", "%PUBLIC%/b.exe"] })))
    .toBe(String.raw`app:["My \"app\" é","x-y://a","","","%APPDATA%\\a.exe","%PUBLIC%/b.exe"]`);
});

it.each([
  ["its programs", { paths: ["%APPDATA%\\a.json", "%APPDATA%\\a.exe", "%PUBLIC%\\B.EXE/"] }, "Can start Companion: %APPDATA%\\a.exe, %PUBLIC%\\B.EXE/"],
  ["its link, which goes first", { open: "companion://", paths: ["%APPDATA%\\a.exe"], uninstallName: "Comp" }, "Can start Companion: companion://"],
  ["what Windows lists", { paths: ["%APPDATA%\\a.exe"], uninstallName: "Comp" }, "Can start Companion: %APPDATA%\\a.exe, \"Comp\" in Windows' installed apps"],
  ["where to get it", { open: "companion://", url: "https://example.com/get" }, "Can start Companion: companion:// (download page: https://example.com/get)"],
  ["nothing to start", { paths: ["%APPDATA%\\a.json"] }, "Looks for Companion on this PC"],
])("says what an app starts: %s", (_, more, text) => expect(permsOf({ permissions: none, needs: [app(more)] }).map((p) => p.text)).toEqual([text]));
