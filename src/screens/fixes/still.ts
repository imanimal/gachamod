// The cards of Mods > Problems stand still while somebody works on them, so a second press never lands on another card: from
// a press on until what it does is done and the pointer has left the cards. A card that is solved meanwhile stays in its
// place and says Done, then the list sorts itself. Owner: FIXES area.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSteps } from "./steps";

const NONE: ReadonlySet<string> = new Set();

/** The cards of `was` in their places with what they say now, new ones after them. One that is being worked on says what
 *  it said before. `gone`: the ones that aren't in the list any more, as they were. */
export function inPlace<T extends { id: string }>(was: readonly T[], now: readonly T[], working: { has: (id: string) => boolean } = NONE): { list: T[]; gone: ReadonlySet<string> } {
  const by = new Map(now.map((x) => [x.id, x])), had = new Set(was.map((x) => x.id));
  return { list: [...was.map((x) => (working.has(x.id) ? x : by.get(x.id) ?? x)), ...now.filter((x) => !had.has(x.id))], gone: new Set(was.filter((x) => !by.has(x.id)).map((x) => x.id)) };
}

/** How long Done is there at least, and how long the pointer has to be off the cards. */
const DONE_MS = 1200, AWAY_MS = 300;
const onCard = () => !!document.querySelector(".fix-grid .fix-card:hover");

/** `now`, or the cards in their old order while something `hold` was given works. `at`: what was pressed, whose card keeps
 *  its size too, so the button stays under the pointer. Another `key` (view, search) always sorts. */
export function useStill<T extends { id: string }>(now: T[], key: string): { list: T[]; gone: ReadonlySet<string>; hold: <R>(job: Promise<R>, at?: Element) => Promise<R> } {
  const [held, setHeld] = useState<string | null>(null);
  const shown = useRef(now), keyNow = useRef(key), jobs = useRef(0), until = useRef(0), look = useRef(() => {}), pinned = useRef(new Set<HTMLElement>());
  const steps = useSteps();
  keyNow.current = key;
  const still = useMemo(() => (held === key ? inPlace(shown.current, now, steps) : { list: now, gone: NONE }), [held, key, now, steps]);
  shown.current = still.list;
  const hold = useCallback(<R,>(job: Promise<R>, at?: Element): Promise<R> => {
    const card = at?.closest<HTMLElement>(".fix-card");
    if (card) { card.style.minHeight = `${card.offsetHeight}px`; pinned.current.add(card); }
    jobs.current++;
    setHeld(keyNow.current);
    const over = () => { jobs.current--; until.current = Date.now() + DONE_MS; look.current(); };
    void job.then(over, over);
    return job;
  }, []);
  useEffect(() => {
    if (held === null) return;
    let timer = 0;
    look.current = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => { if (!jobs.current && !onCard()) setHeld(null); }, Math.max(AWAY_MS, until.current - Date.now()));
    };
    const moved = () => look.current();
    // (the pointer leaves a card that is scrolled away under it too)
    document.addEventListener("pointerout", moved);
    document.addEventListener("scroll", moved, true);
    moved();
    const pins = pinned.current;
    return () => { for (const el of pins) el.style.minHeight = ""; pins.clear(); window.clearTimeout(timer); look.current = () => {}; document.removeEventListener("pointerout", moved); document.removeEventListener("scroll", moved, true); };
  }, [held]);
  return { ...still, hold };
}
