import { afterEach, describe, expect, it, vi } from "vitest";
import { emitApp } from "../../lib/store";
import { onProfilesChanged, profilesChanged } from "./data";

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
