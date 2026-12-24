// Keys gachamod presses for the game while its menu over the game is in front (gacha-core live/hands.rs). Windows gives
// every key to the window in front, so the menu's page gets them too: a mod's Up key would move the focus, its H would
// land in the search, F5 would load the page again. They aren't the player's, so the page never hears them. Every other
// key stays the player's also while a press is under way: who picks a skin and hits Esc means it. Owner: INGAME area.

/** Keys that are only ever gachamod's: the channel to live.ini, F13 to F24 and Clear (which the number pad's 5 also
 *  sends with Num Lock off; it does nothing in the menu). */
const CHANNEL = /^(?:F(?:1[3-9]|2[0-4])|Clear)$/;
/** F10, which reloads the mods in the loaders as they ship. */
export const RELOAD_CODE = 121;
/** The keys can still be on their way to the page when the call that pressed them has answered. */
const TAIL_MS = 120;

/** The keys being pressed now, each with how many calls press it and until when it may still arrive. */
const pressing = new Map<number, { calls: number; until: number }>();

/** `call` presses these keys (KeyboardEvent.keyCode) in the game: until it has answered, the page doesn't hear them. */
export function pressesKeys<T>(call: Promise<T>, codes: number[]): Promise<T> {
  const mine = [...new Set(codes)].map((c) => {
    let k = pressing.get(c);
    if (!k) { k = { calls: 0, until: 0 }; pressing.set(c, k); }
    k.calls++;
    return k;
  });
  const done = () => { for (const k of mine) { k.calls--; k.until = performance.now() + TAIL_MS; } };
  call.then(done, done);
  return call;
}

/** The page may not hear this key. */
export function isForGame(e: Pick<KeyboardEvent, "key" | "keyCode" | "isTrusted">, now = performance.now()): boolean {
  // the page's own events (the buttons along the bottom) aren't a keyboard's
  if (!e.isTrusted) return false;
  if (CHANNEL.test(e.key)) return true;
  const k = pressing.get(e.keyCode);
  return !!k && (k.calls > 0 || now < k.until);
}

/** Called once in the menu's window, before anything else listens for keys. */
export function installGameKeys() {
  const drop = (e: KeyboardEvent) => { if (isForGame(e)) { e.preventDefault(); e.stopImmediatePropagation(); } };
  for (const type of ["keydown", "keypress", "keyup"] as const) window.addEventListener(type, drop, true);
}
