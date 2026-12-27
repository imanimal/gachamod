// The one answer to "is there a controller, what are its buttons called, and is it what the player uses now", for both
// windows (gachamod's own and the menu over the game). lib/gamepad.ts reads the presses and says so here; ui/Pad.tsx
// draws the buttons. A page hears of a controller at its first press (the browser's rule), so that is when it connects.
//   connected   the button pictures beside what they press are there
//   used        and show: the last input was the controller's. A key, a click, the wheel or the mouse moved a little way
//               fades them, the next press on the controller brings them back
// Owner: SHELL area.
import { useSyncExternalStore } from "react";
import { t } from "./i18n";

export type PadKind = "xbox" | "ps";
/** ls and rs are the sticks moved, l3 and r3 the sticks pressed in, dpad all of it. */
export type PadButton = "a" | "b" | "x" | "y" | "lb" | "rb" | "lt" | "rt" | "ls" | "rs" | "l3" | "r3" | "view" | "menu" | "guide" | "dpad" | "up" | "down" | "left" | "right";
/** Buttons held together. */
export type PadCombo = readonly PadButton[];
/** One way or another to do the same thing. */
export type PadKeys = readonly PadCombo[];

/** Whose names a controller's buttons have, by its Gamepad id: Sony's get PlayStation's, any other Xbox's. */
export const padKindOf = (id: string): PadKind =>
  (!/xbox|045e/i.test(id) && /054c|dualsense|dualshock|^\s*wireless controller/i.test(id) ? "ps" : "xbox");

export interface PadState { connected: boolean; used: boolean; kind: PadKind }
let state: PadState = { connected: false, used: true, kind: "xbox" };
const subs = new Set<() => void>();
const set = (next: Partial<PadState>) => {
  if ((Object.keys(next) as Array<keyof PadState>).every((k) => state[k] === next[k])) return;
  state = { ...state, ...next };
  subs.forEach((f) => f());
};
const watch = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
/** Hear of every change, until the returned function runs. */
export const onPad = watch;
export const padNow = () => state;
export const usePad = () => useSyncExternalStore(watch, padNow);
/** A controller is connected and the player's hands are on it. */
export const usePadHints = () => { const p = usePad(); return p.connected && p.used; };

const connectedPad = () => [...(navigator.getGamepads?.() ?? [])].find((p) => p && p.connected) ?? null;

/** How far the mouse goes before it counts, so a nudged desk or a rumbling controller doesn't. */
const NUDGE = 12;
let moved = 0;
/** A press, or a stick pushed, on this controller. */
export function padUsed(id: string) { moved = 0; set({ connected: true, used: true, kind: padKindOf(id) }); }
/** The page comes up anew (the menu over the game opens): a connected controller counts as in use until something else is. */
export function padFresh() { moved = 0; const p = connectedPad(); if (p) padUsed(p.id); }

/** Follow the controllers and what the player uses, until the returned function runs. */
export function watchPad(): () => void {
  const came = (e: GamepadEvent) => padUsed(e.gamepad.id);
  const left = () => { const p = connectedPad(); if (p) set({ kind: padKindOf(p.id) }); else set({ connected: false }); };
  const other = (e: Event) => { if (e.isTrusted && state.connected) set({ used: false }); };
  const mouse = (e: MouseEvent) => {
    if (!state.connected || !state.used) return;
    moved += Math.abs(e.movementX) + Math.abs(e.movementY);
    if (moved > NUDGE) set({ used: false });
  };
  window.addEventListener("gamepadconnected", came);
  window.addEventListener("gamepaddisconnected", left);
  for (const k of ["keydown", "pointerdown", "wheel"]) window.addEventListener(k, other, { capture: true, passive: true });
  window.addEventListener("mousemove", mouse, { capture: true, passive: true });
  padFresh();
  return () => {
    window.removeEventListener("gamepadconnected", came);
    window.removeEventListener("gamepaddisconnected", left);
    for (const k of ["keydown", "pointerdown", "wheel"]) window.removeEventListener(k, other, true);
    window.removeEventListener("mousemove", mouse, true);
  };
}

// ── LB and RB ──
// They turn the page in the sidebar unless something on the page takes them (a character's outfit tabs): that says so
// here, and the pictures go to where the press does.
let takers = 0;
/** The bumpers belong to the page now, until the returned function runs. */
export function takeBumpers(): () => void {
  takers++;
  subs.forEach((f) => f());
  return () => { takers--; subs.forEach((f) => f()); };
}
export const useBumpersTaken = () => useSyncExternalStore(watch, () => takers > 0);

// ── the buttons in words, for screen readers ──

const PS: Partial<Record<PadButton, string>> = {
  a: t("Cross"), b: t("Circle"), x: t("Square"), y: t("Triangle"), lb: "L1", rb: "R1", lt: "L2", rt: "R2", l3: "L3", r3: "R3", view: "Create", menu: "Options", guide: "PS",
};
const XBOX: Record<PadButton, string> = {
  a: "A", b: "B", x: "X", y: "Y", lb: "LB", rb: "RB", lt: "LT", rt: "RT", view: "View", menu: "Menu", guide: "Guide",
  ls: t("Left stick"), rs: t("Right stick"), l3: t("Left stick pressed in"), r3: t("Right stick pressed in"),
  dpad: t("D-pad"), up: t("D-pad up"), down: t("D-pad down"), left: t("D-pad left"), right: t("D-pad right"),
};
export const isSticks = (c: PadCombo) => c.length === 2 && c.includes("l3") && c.includes("r3");
const comboWords = (c: PadCombo, kind: PadKind) => (isSticks(c) ? t("Both sticks pressed in") : c.map((b) => (kind === "ps" ? PS[b] : undefined) ?? XBOX[b]).join(" + "));
/** "View + X", "LT, RT, Right stick". */
export const padWords = (keys: PadKeys, kind: PadKind = state.kind) => keys.map((c) => comboWords(c, kind)).join(", ");

// ── the buttons as files and other texts write them ──

const NAMES: Record<string, PadButton> = {
  A: "a", B: "b", X: "x", Y: "y", LB: "lb", RB: "rb", LT: "lt", RT: "rt", LS: "l3", RS: "r3", BACK: "view", START: "menu", GUIDE: "guide", UP: "up", DOWN: "down", LEFT: "left", RIGHT: "right",
  "D-PAD UP": "up", "D-PAD DOWN": "down", "D-PAD LEFT": "left", "D-PAD RIGHT": "right",
  LEFT_SHOULDER: "lb", RIGHT_SHOULDER: "rb", LEFT_TRIGGER: "lt", RIGHT_TRIGGER: "rt", LEFT_THUMB: "l3", RIGHT_THUMB: "r3",
  DPAD_UP: "up", DPAD_DOWN: "down", DPAD_LEFT: "left", DPAD_RIGHT: "right",
};
/** A 3DMigoto binding of controller buttons ("XB_LEFT_THUMB XB_RIGHT_THUMB") as buttons, or null for any other. */
export function padOfBinding(binding: string): PadCombo | null {
  const out = binding.split(/\s+/).filter((k) => k && !/^no_/i.test(k)).map((k) => (/^XB_/i.test(k) ? NAMES[k.slice(3).toUpperCase()] : undefined));
  return out.length && out.every((b) => b) ? (out as PadButton[]) : null;
}
/** The same for a readable key ("Pad LB+Pad A", or "Pad LB+RB+A" as a mod's page has it). */
export function padOfLabel(label: string): PadCombo | null {
  if (!label.startsWith("Pad ")) return null;
  const out = label.split("+").map((k) => NAMES[k.trim().replace(/^Pad /, "").toUpperCase()]);
  return out.every((b) => b) ? (out as PadButton[]) : null;
}
