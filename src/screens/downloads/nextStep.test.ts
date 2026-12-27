// What a message about a download offers: the same in gachamod's own window and in the menu over a game (sayDownload), and gachamod's own page
// for what it can show.
import { afterEach, expect, test, vi } from "vitest";
import { shell, type ToastEvent } from "../../lib/api";
import { onToastShown } from "../../ui/toast";
import { nextStep, sayDownload } from "./nextStep";

const went = vi.hoisted(() => [] as Array<{ toolId?: number }>);
vi.mock("../../lib/store", async (real) => ({ ...(await real<object>()), go: (r: { toolId?: number }) => { went.push(r); } }));
afterEach(() => { vi.restoreAllMocks(); });

/** The button a message comes with. */
function button(p: Partial<ToastEvent>): string | undefined {
  let label: string | undefined;
  const off = onToastShown((_t, _en, _bad, action) => { label = action; });
  sayDownload({ text: "x", bad: true, ...p } as ToastEvent);
  off();
  return label;
}

test("a program's page on GameBanana opens in gachamod, any other in the browser", async () => {
  const out = vi.spyOn(shell, "openUrl").mockResolvedValue();
  await nextStep(1, "ef", { do: "open", url: "https://gamebanana.com/tools/24565", name: "Endfield Framework" })!.run();
  expect(went.pop()?.toolId).toBe(24565);
  expect(out).not.toHaveBeenCalled();
  await nextStep(1, "ef", { do: "open", url: "https://mega.nz/file/a", name: "MEGA" })!.run();
  expect(out).toHaveBeenCalledWith("https://mega.nz/file/a");
});

test("a download that needs something says it with the button that gets it", () => {
  expect(button({ elsewhere: { item: 1, game: "zzz", next: { do: "getMod", id: 5, name: "Base" } } })).toBe("Get that mod");
  expect(button({ elsewhere: { item: 1, game: "zzz", file: "C:/a.zip" } })).toBe("Show file");
  expect(button({ failed: { game: "zzz", item: 1, page: "https://gamebanana.com/mods/5" } })).toBe("Open on GameBanana");
  expect(button({ failed: { game: "zzz", item: 1 } })).toBe("Retry");
});
