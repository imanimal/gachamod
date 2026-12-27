// Which message a window shows for an install, and that only the window it belongs to turns the mod on.
import { beforeEach, describe, expect, it, vi } from "vitest";

const at = vi.hoisted(() => ({ said: [] as unknown[], done: [] as unknown[], needs: false }));
vi.mock("./afterInstall", () => ({
  afterInstall: async (...a: unknown[]) => { at.done.push(["on", ...a.slice(1, 3)]); },
  sayNowUsing: async () => { at.done.push(["using"]); },
  installAction: () => undefined,
}));
vi.mock("../downloads/nextStep", () => ({ putBack: () => ({ label: "Undo", run: () => {} }), withUndo: (s: string) => s, installAgain: () => ({ label: "Install it again", run: () => {} }) }));
vi.mock("../../lib/i18n", () => ({ t: (s: string) => s, tb: (s: string) => s }));
vi.mock("../../lib/toastGo", () => ({ viewMod: () => ({ label: "View mod", run: () => {} }) }));
vi.mock("../../lib/reload", () => ({ stillNeeds: async () => (at.needs ? { say: (s: string) => `${s}. Loading it in the game`, act: { label: "Load it now" }, tick: { label: "Always load" } } : null) }));
vi.mock("../../ui/toast", () => ({ toast: (text: string, _: boolean, a?: { label: string }, b?: { label: string }, more?: { tick?: { label: string } }) => { at.said.push([text, a?.label, b?.label, more?.tick?.label]); } }));

import { sayInstall, sayOthers } from "./installSays";

const open = { game: "ef", modId: "m1" }, after = () => new Promise((done) => setTimeout(done));
beforeEach(() => { at.said = []; at.done = []; at.needs = false; });

describe("a message about a mod that went in", () => {
  it("turns a new mod on in the window it belongs to", () => {
    expect(sayInstall({ text: "Installed Coat", open, installed: ["m1"], menu: true })).toBe(true);
    expect(at.done).toEqual([["on", "ef", ["m1"]]]);
  });
  it("only says it in the other one, with the tickbox", async () => {
    at.needs = true;
    sayOthers({ text: "Installed Coat", open, installed: ["m1"] });
    await after();
    expect([at.done, at.said]).toEqual([[], [["Installed Coat. Loading it in the game", "Load it now", "View mod", "Always load"]]]);
  });
  it("offers to undo files that went into a mod", async () => {
    expect(sayInstall({ text: "Added to Coat", open, undo: "b1" })).toBe(true);
    await after();
    expect(at.said).toEqual([["Added to Coat", "Undo", "View mod", undefined]]);
  });
  it("shows the mod that has the same files, and installs them again when asked", async () => {
    at.needs = true;
    expect(sayInstall({ text: "Coat is in Mods already, with the same files", open, installed: [], here: 4 })).toBe(true);
    await after();
    expect([at.done, at.said]).toEqual([[], [["Coat is in Mods already, with the same files", "View mod", "Install it again", undefined]]]);
  });
  it("leaves the rest to the window", () => {
    expect(sayInstall({ text: "Couldn't install Coat", bad: true })).toBe(false);
    expect(sayInstall({ text: "Nothing to do" })).toBe(false);
  });
});
