import { describe, expect, it, vi } from "vitest";
import conf from "../../src-tauri/tauri.conf.json";
import type { Intro } from "./types";
import { nextWindow, OPENS } from "./nextStart";

// drawn with, never in here
vi.stubGlobal("Path2D", class {});
const intros = import.meta.glob<{ intro: Intro }>("./intros/*.ts");

describe("the first screen for the next start", () => {
  it("is drawn for the window a start opens", () => {
    const { width, height } = conf.app.windows.find((w) => w.label === "main")!;
    expect(OPENS).toEqual([width, height]);
    expect(nextWindow({ availWidth: 1707, availHeight: 1019 }, [900, 700])).toEqual([1400, 880]);
    // too big for this screen, so the window takes all of it, to the pixel it came out at this time
    expect(nextWindow({ availWidth: 1280, availHeight: 672 }, [900, 700])).toEqual([1280, 672]);
    expect(nextWindow({ availWidth: 1463, availHeight: 866 }, [1462, 865])).toEqual([1462, 865]);
  });

  it("has a look of its own for every opening but the plain fade", async () => {
    for (const [file, load] of Object.entries(intros)) expect(typeof (await load()).intro.first, file).toBe(file.endsWith("/plain.ts") ? "undefined" : "function");
  });
});
