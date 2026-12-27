import { afterEach, describe, expect, it, vi } from "vitest";
import { emitApp } from "../../lib/store";
import type { Profile } from "../../lib/api";
import { fullOrder, onProfilesChanged, profilesChanged, shownProfiles } from "./data";

describe("hidden profiles", () => {
  const p = (id: number, hidden = false, active = false) => ({ id, hidden, active }) as Profile;

  it("are left out of the short lists, but for the one in use", () => {
    expect(shownProfiles([p(1), p(2, true), p(3, true, true)])!.map((x) => x.id)).toEqual([1, 3]);
    expect(shownProfiles(null)).toBeNull();
  });

  it("keep their places when the ones that show are dragged", () => {
    expect(fullOrder([1, 2, 3, 4], [4, 1, 3])).toEqual([4, 2, 1, 3]);
    expect(fullOrder([1, 2, 3], [3, 2, 1])).toEqual([3, 2, 1]);
    expect(fullOrder([1, 2, 3], [9, 3, 1])).toEqual([3, 2, 1]);
  });
});

describe("a game's profile list", () => {
  afterEach(() => { vi.unstubAllGlobals(); });

  it("is read again when a bring-in, or its Undo or Redo, changed the game", () => {
    // app events go to the window
    vi.stubGlobal("window", new EventTarget());
    const reload = vi.fn();
    const off = onProfilesChanged("zzz", reload);
    emitApp({ type: "library-refresh", game: "zzz" });
    expect(reload).toHaveBeenCalledTimes(1);
    emitApp({ type: "library-refresh", game: "gi" });
    expect(reload).toHaveBeenCalledTimes(1);
    profilesChanged("zzz");
    expect(reload).toHaveBeenCalledTimes(2);
    off();
    emitApp({ type: "library-refresh", game: "zzz" });
    profilesChanged("zzz");
    expect(reload).toHaveBeenCalledTimes(2);
  });
});
