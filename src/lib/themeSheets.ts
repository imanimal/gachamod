// Which rules the browser matches (styles/themeGate.ts puts the rules of each theme, and those for animations turned
// off, in media queries of their own at build time). Only what <html> calls for is on, so a page is styled in about half
// the time; every other query reads `not all` until it is called for. Settings' theme cards draw every theme, so they ask
// for the rest while they show (previewThemes). Stylesheets that load later (a screen's own) are gated as they arrive.
// Owner: THEME area.
import { GATES, gateOf } from "../styles/themeGate";

interface Gate { rule: CSSMediaRule; needs: string; query: string }
const gates = new Map<CSSStyleSheet, Gate[]>();
let on = new Set<string>();
let previews = 0;
let watching = false;

function set(g: Gate) {
  const want = on.has(g.needs) || (previews > 0 && !g.needs.endsWith("-off")) ? g.query : "not all";
  if (g.rule.media.mediaText !== want) g.rule.media.mediaText = want;
}

/** Read a stylesheet's gates, once, and turn off the ones that aren't called for. */
function add(sheet: CSSStyleSheet | null | undefined) {
  if (!sheet || gates.has(sheet)) return;
  let rules: CSSRuleList;
  // a sheet from another site can't be read, and has no gates
  try { rules = sheet.cssRules; } catch { return; }
  const found: Gate[] = [];
  for (const rule of rules) {
    if (!(rule instanceof CSSMediaRule)) continue;
    const needs = gateOf(rule.media.mediaText);
    if (needs) found.push({ rule, needs, query: rule.media.mediaText });
  }
  gates.set(sheet, found);
  found.forEach(set);
}

function scan() {
  const now = new Set<CSSStyleSheet>(document.styleSheets);
  for (const s of gates.keys()) if (!now.has(s)) gates.delete(s);
  now.forEach(add);
}

const refresh = () => { for (const list of gates.values()) list.forEach(set); };

/** Match what <html> calls for now: called right after its theme or animation attributes change. */
export function matchSheets() {
  if (typeof document === "undefined") return;
  const { theme, motion, motionBg, motionScroll } = document.documentElement.dataset;
  on = new Set([theme && GATES.includes(theme) ? theme : "default"]);
  if (motion === "reduced" || motion === "0") on.add("motion-off");
  if (motionBg === "off") on.add("bg-off");
  if (motionScroll === "off") on.add("scroll-off");
  if (!watching) {
    watching = true;
    // a screen's stylesheet comes as a <link> (read once it has loaded), in the dev server as a <style>
    new MutationObserver((list) => {
      for (const m of list) for (const n of m.addedNodes) if (n instanceof HTMLLinkElement) n.addEventListener("load", () => add(n.sheet), { once: true });
      scan();
    }).observe(document.head, { childList: true, subtree: true });
    for (const l of document.querySelectorAll("link")) if (!l.sheet) l.addEventListener("load", () => add(l.sheet), { once: true });
  }
  scan();
  refresh();
}

/** Every theme's CSS matches while something on screen shows other themes inside it (theme.ts themeAttrs). Returns
 *  what ends it. */
export function previewThemes(): () => void {
  previews++;
  if (previews === 1) refresh();
  let ended = false;
  return () => {
    if (ended) return;
    ended = true;
    previews--;
    if (!previews) refresh();
  };
}
