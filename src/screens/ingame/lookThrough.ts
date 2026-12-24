// The menu clears the side that lies over the character for a moment when a toggle changes them, so the player sees
// what changed. The side with the toggles stays as it is and can be clicked on. One mask on the menu's root does it
// (overlay.css, .ov.look): nothing is laid out again and nothing moves. Owner: INGAME area.
import { useCallback, useEffect, useRef, useState } from "react";

/** How long the character stays in view after the last change reached the game. */
const CLEAR_MS = 1650;
/** A change whose answer never comes doesn't leave the menu half gone. */
const MOST_MS = 5000;

/** How long the menu takes to come back (overlay.css, .ov.back). */
const BACK_MS = 350;

export interface LookThrough {
  /** The side is clear now, or on its way. */
  on: boolean;
  /** The class for the menu's root: clear, coming back, or nothing (no mask at all then). */
  cls: "" | " look" | " back";
  /** A change starts: clear the side, and count once it has reached the game (`shown`). */
  start: () => void;
  shown: () => void;
  /** Bring the menu back at once. */
  end: () => void;
}

/** `may`: the menu lies over the character and the tab with the toggles shows. */
export function useLookThrough(may: boolean): LookThrough {
  const [cls, setCls] = useState<LookThrough["cls"]>("");
  const on = cls === " look";
  const timer = useRef(0);
  /** The mouse button is held (on a toggle): it stays clear until it's let go. */
  const held = useRef(false);
  const due = useRef(false);
  const end = useCallback(() => { window.clearTimeout(timer.current); due.current = false; setCls((c) => (c === " look" ? " back" : c)); }, []);
  useEffect(() => {
    if (cls !== " back") return;
    const over = window.setTimeout(() => setCls(""), BACK_MS + 50);
    return () => window.clearTimeout(over);
  }, [cls]);
  const wait = useCallback((ms: number) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => { if (held.current) due.current = true; else end(); }, ms);
  }, [end]);
  useEffect(() => { if (!may) end(); }, [may, end]);
  useEffect(() => {
    if (!on) return;
    const down = () => { held.current = true; };
    const up = () => { held.current = false; if (due.current) { due.current = false; wait(CLEAR_MS / 2); } };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
    return () => { window.removeEventListener("pointerdown", down, true); window.removeEventListener("pointerup", up, true); window.removeEventListener("pointercancel", up, true); };
  }, [on, wait]);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return {
    on, cls,
    start: () => { if (!may) return; setCls(" look"); wait(MOST_MS); },
    shown: () => { if (may) wait(CLEAR_MS); },
    end,
  };
}
