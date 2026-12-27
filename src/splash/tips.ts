// The tips under a wait that takes long (ui/WaitTip.tsx, and splash.ts when the app isn't there by the time its opening
// ends), one at a time, only for things even a power user could miss: a key, a gesture, something nothing on screen shows. Never a control that's drawn where it works (a switch, a button) or a key every
// app has (Ctrl+Z, right-click). The list stays short so each one comes back often. [Ctrl+K] in a tip shows as a key;
// the icon sits beside it. The one tip that isn't a shortcut asks for a tip on Ko-fi, with a link that opens the page,
// about one time in five. Owner: SHELL area.
import { ICONS, type IconName } from "../ui/icons";
import { t } from "../lib/i18n";
import { openKofi } from "../lib/support";

export interface Tip {
  id: string; text: string; icon: IconName; weight: number;
  /** What {link} in the text is: a word that opens a page when clicked. */
  link?: { label: string; open: () => void };
}

const TIPS: Tip[] = [
  { id: "search", icon: "search", weight: 3, text: t("[Ctrl+K] searches the whole app. Or just start typing") },
  { id: "keep-on", icon: "layers", weight: 2, text: t("[Shift]+click a mod's switch to keep the character's other mods on too") },
  { id: "paste", icon: "link", weight: 1, text: t("Paste a GameBanana link anywhere to open it here") },
  { id: "drop", icon: "archive", weight: 1, text: t("Drop a mod's zip or folder onto the window to install it. A zip full of mods installs each one") },
  { id: "games", icon: "swap", weight: 1, text: t("[Ctrl+Tab] switches to your next game") },
  { id: "play", icon: "play", weight: 1, text: t("[Ctrl+Enter] starts the current game") },
  { id: "keys", icon: "keyboard", weight: 1, text: t("Press [F1] to see every shortcut") },
  { id: "pad", icon: "gamepad", weight: 1, text: t("Everything works with a controller too") },
];

/** Rare: one tip in twenty. The code works on the keyboard and on a controller (lib/fun.ts). */
const KONAMI: Tip = { id: "konami", icon: "gamepad", weight: 0, text: t("Try the Konami code [↑] [↑] [↓] [↓] [←] [→] [←] [→] [B] [A]") };

/** About one tip in five, never two in a row. */
const KOFI: Tip = { id: "kofi", icon: "coffee", weight: 0, text: t("Help I'm poor: {link}"), link: { label: "Ko-fi", open: openKofi } };

const LAST = "gm.tip";

const FIRST: Tip = { id: "first", icon: "search", weight: 0, text: t("Looking for your games and mods") };

/** The next tip: the Konami one 5% of the time, Ko-fi's a quarter of the rest (one in five, since it never shows
 *  twice running), else a weighted pick. Never the last one shown. */
export function pickTip(): Tip {
  let last: string | null = null;
  try { last = localStorage.getItem(LAST); } catch { /* no storage */ }
  let tip = KONAMI;
  if (Math.random() >= 0.05 || last === KONAMI.id) tip = KOFI;
  if (tip === KOFI && (Math.random() >= 0.25 || last === KOFI.id)) {
    const pool = TIPS.filter((x) => x.id !== last);
    let r = Math.random() * pool.reduce((a, x) => a + x.weight, 0);
    tip = pool.find((x) => (r -= x.weight) < 0) ?? pool[0]!;
  }
  try { localStorage.setItem(LAST, tip.id); } catch { /* no storage */ }
  return tip;
}

/** Nobody who starts gachamod for the first time knows what a shortcut is for: the line says what is going on. */
function firstEver(): Tip | null {
  try { if (localStorage.getItem(LAST) !== null) return null; localStorage.setItem(LAST, FIRST.id); } catch { return null; }
  return FIRST;
}

let first: Tip | null = null;
/** The tip for this start: the same one before the app is there and in its own first wait. */
export const startTip = () => (first ??= firstEver() ?? pickTip());

/** The tip as DOM: an icon and a line of text, [keys] as <kbd> (a translation keeps the brackets), {link} as a button. */
export function tipNodes(tip: Tip): Node[] {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 256 256");
  svg.setAttribute("class", "i");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("class", "i-o");
  path.setAttribute("d", ICONS[tip.icon]);
  path.setAttribute("vector-effect", "non-scaling-stroke");
  svg.append(path);
  const line = document.createElement("span");
  line.append(...tip.text.split(/(\[[^\]]+\]|\{link\})/).filter(Boolean).map((part) => {
    if (part === "{link}" && tip.link) {
      const a = document.createElement("button");
      a.type = "button";
      a.className = "link-btn";
      a.textContent = tip.link.label;
      a.addEventListener("click", tip.link.open);
      return a;
    }
    if (!/^\[.+\]$/.test(part)) return document.createTextNode(part);
    const k = document.createElement("kbd");
    k.textContent = part.slice(1, -1);
    return k;
  }));
  return [svg, line];
}
