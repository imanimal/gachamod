// A press on Install that comes to nothing says why, by name, and has the button that helps.
import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => ({ answer: null as unknown, page: null as { name: string } | null, asked: 0, open: null as number | null, went: [] as unknown[], said: [] as Array<{ text: string; button?: string; run?: () => unknown }> }));
vi.mock("../../lib/gamebanana", () => ({
  SeePage: class extends Error {}, OnlyElsewhere: class extends Error {}, findMember: async () => null, isNotFound: (e: { notFound?: boolean }) => !!e.notFound, isAbort: (e: Error) => e.name === "AbortError",
  modPage: async () => fake.page,
  queueLatest: async () => { fake.asked++; if (fake.answer instanceof Error) throw fake.answer; return fake.answer; },
}));
vi.mock("../../lib/api", () => ({ errorText: (e: Error) => e.message, shell: {} }));
vi.mock("../../lib/prefs", () => ({ setCreatorFlag: () => {} }));
vi.mock("../../lib/blockedMods", () => ({ isBlockedLink: () => false }));
vi.mock("../../lib/toastGo", () => ({ showDownloads: () => undefined }));
vi.mock("../../lib/store", () => ({ currentRoute: () => ({ view: "browse" }), go: (r: unknown) => { fake.went.push(r); } }));
vi.mock("../../ui/toast", () => ({ toast: (text: string, _: unknown, a?: { label: string; run: () => unknown }) => { fake.said.push({ text, button: a?.label, run: a?.run }); } }));
vi.mock("./state", () => ({ gbModOfRoute: () => fake.open, openGbMod: (id: number) => { fake.went.push(id); } }));

import { OnlyElsewhere, SeePage } from "../../lib/gamebanana";
import { installLatest, takeWantFiles } from "./actions";

describe("an install that comes to nothing", () => {
  beforeEach(() => Object.assign(fake, { answer: null, page: null, asked: 0, open: null, went: [], said: [] }));

  it("leads to the page's files where another one can be picked", async () => {
    fake.answer = new SeePage("Pick another file on its page");
    await installLatest("zzz", 7, undefined, false, false);
    expect(fake.said).toMatchObject([{ button: "Open mod page" }]);
    fake.said[0]!.run!();
    expect([fake.went, takeWantFiles()]).toEqual([[7], true]);
    // on that page already
    fake.open = 7;
    await installLatest("zzz", 7, undefined, false, false);
    expect(fake.said[1]!.button).toBeUndefined();
  });

  it("names a mod without a file", async () => {
    fake.page = { name: "Coat" };
    await installLatest("zzz", 7, undefined, false, false);
    expect(fake.said).toMatchObject([{ text: "Coat has no file on GameBanana. The mod's page may say where to get it", button: "Open mod page" }]);
  });

  it("can be tried again when GameBanana didn't answer", async () => {
    fake.answer = new Error("GameBanana didn't answer");
    await installLatest("zzz", 7, undefined, false, false);
    expect(fake.said).toMatchObject([{ text: "GameBanana didn't answer", button: "Try again" }]);
    fake.answer = { id: 1 };
    await fake.said[0]!.run!();
    expect([fake.asked, fake.said.length]).toEqual([2, 1]);
  });

  it("says nothing when the player closed the question which edition they want", async () => {
    fake.answer = new DOMException("Aborted", "AbortError");
    await installLatest("sp", 7, undefined, false, false);
    expect([fake.said, fake.went]).toEqual([[], []]);
  });

  it("opens the page of a mod that is only somewhere else", async () => {
    fake.answer = new OnlyElsewhere("Coat isn't on GameBanana itself");
    await installLatest("zzz", 7, undefined, false, false);
    expect([fake.said[0]!.button, fake.went]).toEqual([undefined, [{ view: "browse", modId: 7 }]]);
  });
});
