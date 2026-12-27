// A button that becomes another one where it stands (Install, then Show in Downloads, then Show in Mods): the second half of a double
// click, or a press meant for what it was, does nothing. One rule for the card, the banner, the mod's page and its files, by mouse, key
// and controller. Owner: BROWSE area.
import { useRef } from "react";

/** How long a press may still mean the button's last action, while the pointer stays on it. */
export const STEADY_MS = 1500;

/** What the button does, since when. */
export interface Since { action: string | null; at: number }
/** A button that just appeared was that all along. */
export const sinceWhen = (was: Since, action: string | null, now: number): Since =>
  (was.action === action ? was : { action, at: was.action === null ? -Infinity : now });
export const pressCounts = (s: Since, now: number) => now - s.at >= STEADY_MS;

/** `action`: what the button does now, null without one. `counts`: whether a press on it is for that. `over` goes on the button: a
 *  pointer that comes to it or leaves it means the next press. */
export function useSteady(action: string | null) {
  const since = useRef<Since>({ action: null, at: -Infinity });
  since.current = sinceWhen(since.current, action, performance.now());
  const anew = () => { since.current = { ...since.current, at: -Infinity }; };
  return { counts: () => pressCounts(since.current, performance.now()), over: { onPointerEnter: anew, onPointerLeave: anew } };
}
