import { afterEach, describe, expect, it, vi } from "vitest";

const hooks = vi.hoisted(() => ({ refs: [] as Array<{ current: unknown }>, at: 0 }));
// one component drawn again and again: its refs stay, everything else is new each time
vi.mock("react", () => ({
  useRef: (v: unknown) => (hooks.refs[hooks.at++] ??= { current: v }),
  useState: (v: unknown) => [v, () => {}],
  useCallback: (f: unknown) => f,
  useEffect: () => {},
  useSyncExternalStore: () => null,
}));
vi.mock("../lib/api", () => ({ drag: {}, errorText: String }));
vi.mock("../lib/tauri", () => ({ inTauri: () => false }));
vi.mock("../lib/platform", () => ({ onWindows: true }));
vi.mock("../lib/i18n", () => ({ t: (s: string) => s, tn: (_: number, one: string) => one }));
vi.mock("./toast", () => ({ toast: () => 1 }));

import { filesTarget, useDropTarget, type DropOpts } from "./dnd";

const draw = (opts: DropOpts) => { hooks.at = 0; return useDropTarget(opts); };

describe("files dropped from Explorer on a target", () => {
  afterEach(() => { vi.unstubAllGlobals(); });

  it("go where they were dropped, even when the tab is another character's once they're installed", async () => {
    const tab = { parentElement: null } as unknown as HTMLElement;
    vi.stubGlobal("document", { elementFromPoint: () => tab });
    const got: string[] = [];
    draw({ accepts: () => true, onDrop: (_, ids) => { got.push(`Ellen ${ids.join()}`); } }).ref(tab);
    const then = filesTarget(1, 1, "zzz");
    draw({ accepts: () => true, onDrop: (_, ids) => { got.push(`Belle ${ids.join()}`); } });
    await then!(["m1"]);
    expect(got).toEqual(["Ellen m1"]);
  });

  it("install as usual where nothing takes them", () => {
    vi.stubGlobal("document", { elementFromPoint: () => null });
    expect(filesTarget(1, 1, "zzz")).toBeNull();
  });
});
