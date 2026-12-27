// Slows the demo down like a busy PC on a bad line, to see what every click shows while it waits: each fake backend call
// and web request takes this long before it answers. Off until `slow 2500` in the console, ?slow=2500 in the address or
// gmDemo.slow(2500) from a script (work/build/tools/click-sweep.mjs). gmDemo.slow(0) turns it off and lets whatever waits
// go on at once, and gmDemo.slow(300, true) makes the calls fail after their wait. Nothing here runs in the app.
// Owner: skeleton.
import { drawRing } from "../../ui/ring";
import { pressNow, pressesNow } from "../clickWait";
import { currentGame, currentRoute, go, setGame } from "../store";
import { demoDb } from "./db";
import { firstScenario } from "./scenario";
import { onCallDone, paceDemo } from "../tauri";

let ms = 0;
let fails = false;
/** What waits now, and what it is: a command, or a web request's address. */
const waiting = new Map<() => void, string>();
/** How many calls and web requests are under way, slowed or not. */
let running = 0;
/** What a press started and the demo failed since `setSlow`. */
let failed: string[] = [];

/** What a slowed call does first: it waits, then fails when asked to. */
async function held(what: string): Promise<void> {
  const refused = fails, pressed = pressNow() !== null;
  await new Promise<void>((done) => {
    const on = () => { clearTimeout(timer); waiting.delete(on); done(); };
    const timer = setTimeout(on, ms);
    waiting.set(on, what);
  });
  if (!refused) return;
  if (pressed) failed.push(what);
  throw { kind: "io", message: "The demo was told to fail this", detail: "C:\\Games\\Demo\\file.ini: Access is denied. (os error 5)" };
}

export function setSlow(every: number, fail = false) {
  ms = Math.max(0, every);
  fails = ms > 0 && fail;
  failed = [];
  if (!ms) for (const on of [...waiting.keys()]) on();
}
export const slowNow = () => ms;

const urlOf = (r: RequestInfo | URL) => (r instanceof Request ? r.url : String(r));

export function installSlow() {
  if (typeof window === "undefined") return;
  paceDemo((cmd) => { running++; return ms ? held(cmd) : null; });
  onCallDone(() => { running--; });
  // the "nothing" PC has no connection either (scenario.ts)
  const real = firstScenario === "nothing" ? () => Promise.reject(new TypeError("Failed to fetch")) : window.fetch.bind(window);
  window.fetch = (r, init) => {
    running++;
    const answer = ms ? held(urlOf(r)).catch(() => { throw new TypeError("Failed to fetch"); }).then(() => real(r, init)) : real(r, init);
    return answer.finally(() => { running--; });
  };
  Object.assign(window, { gmDemo: { slow: setSlow, waiting: () => [...waiting.values()], running: () => running, go, route: currentRoute, game: () => currentGame()?.id ?? null, setGame, db: demoDb, ring: drawRing, presses: pressesNow, failed: () => failed } });
  const asked = Number(new URLSearchParams(window.location.search).get("slow"));
  if (asked) setSlow(asked);
}
