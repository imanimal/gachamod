// The theme's colours for an intro that isn't the theme's own: its background, text and own colour, read off the theme
// in use, so New Eridu's TV turns on in Teyvat's cream and gold when Teyvat is the theme. splash.ts hands them to the
// intro as IntroCtx.tint; the theme's own intro never gets them. On unless turned off in Settings, General
// ("gm.introTint" "0"; index.html reads it too). Owner: SHELL area.
import { contrastOf, rgb } from "../lib/theme-info";
import type { IntroTint } from "./types";

const KEY = "gm.introTint";
/** Intros from other themes take the theme's colours. */
export function introTintOn(): boolean {
  try { return localStorage.getItem(KEY) !== "0"; } catch { return true; }
}
export function setIntroTintOn(on: boolean) {
  try { if (on) localStorage.removeItem(KEY); else localStorage.setItem(KEY, "0"); } catch { /* no storage */ }
  window.dispatchEvent(new Event("gm-intro"));
}

/** Below this the theme's colour barely shows on its background (Endfield's yellow on a light sheet). */
const FAINT = 1.6;

const hex2 = (n: number) => Math.round(Math.max(0, Math.min(255, n))).toString(16).padStart(2, "0");

/** A theme token as "#rrggbb" (any alpha dropped), or null when the theme doesn't set it. */
function token(name: string): string | null {
  const r = document.documentElement;
  if (!getComputedStyle(r).getPropertyValue(name).trim()) return null;
  const el = document.createElement("span");
  el.style.color = `var(${name})`;
  (document.body ?? r).append(el);
  const c = getComputedStyle(el).color;
  el.remove();
  const m = /rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)/.exec(c);
  if (m) return `#${hex2(+m[1]!)}${hex2(+m[2]!)}${hex2(+m[3]!)}`;
  const s = /color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)/.exec(c);
  if (s) return `#${hex2(+s[1]! * 255)}${hex2(+s[2]! * 255)}${hex2(+s[3]! * 255)}`;
  return null;
}

/** The theme in use as an intro's colours: its background, its text, and its own colour (Default's and Dot Matrix's
    signal, else the accent; the darker accent text when that barely shows on the background). */
export function readTint(): IntroTint {
  const bg = token("--bg") ?? "#0c0e13";
  const ink = token("--text") ?? "#eef0f5";
  let mark = token("--sig") ?? token("--accent") ?? "#8b7cff";
  if (contrastOf(mark, bg) < FAINT) {
    const alt = token("--accent-ink");
    if (alt && contrastOf(alt, bg) > contrastOf(mark, bg)) mark = alt;
  }
  return { bg, ink, mark, light: contrastOf(bg, "#000000") > contrastOf(bg, "#ffffff") };
}

/** "#rrggbb" as [r, g, b] (0-255). */
export function rgbOf(hex: string): [number, number, number] {
  return rgb(hex) ?? [128, 128, 128];
}

/** `a` mixed toward `b` by `t` (0 is `a`, 1 is `b`), as "#rrggbb". */
export function mixHex(a: string, b: string, t: number): string {
  const x = rgbOf(a), y = rgbOf(b);
  return `#${x.map((v, i) => hex2(v + (y[i]! - v) * t)).join("")}`;
}
