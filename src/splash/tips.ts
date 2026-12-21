// One tip on each opening screen (splash/splash.ts), only for things even a power user could miss: a key, a gesture,
// something nothing on screen shows. Never a control that's drawn where it works (a switch, a button) or a key every
// app has (Ctrl+Z, right-click). The list stays short so each one comes back often. [Ctrl+K] in a tip shows as a key;
// the icon sits above it. The one tip that isn't a shortcut asks for a tip on Ko-fi, with a link that opens the page,
// on about one start in five. Owner: SHELL area.
import { ICONS, type IconName } from "../ui/icons";
import { t } from "../lib/i18n";
import { openKofi } from "../lib/support";

export interface Tip {
  id: string; text: string; icon: IconName; weight: number;
  /** ms the tip stays at least (longer to read) */
  hold?: number;
  /** What {link} in the text is: a word that opens a page when clicked (splash.ts lets that click through). */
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

/** Rare: one start in twenty. The code works on the keyboard and on a controller (lib/fun.ts). */
const KONAMI: Tip = { id: "konami", icon: "gamepad", weight: 0, hold: 2880, text: t("Try the Konami code [↑] [↑] [↓] [↓] [←] [→] [←] [→] [B] [A]") };

/** About one start in five, never two in a row. Held a little longer, so there's time to click the link. */
const KOFI: Tip = { id: "kofi", icon: "coffee", weight: 0, hold: 2080, text: t("Help I'm poor: {link}"), link: { label: "Ko-fi", open: openKofi } };

const LAST = "gm.tip";

/** This start's tip: the Konami one 5% of the time, Ko-fi's a quarter of the rest (one start in five, since it never
 *  shows twice running), else a weighted pick. Never the last one shown. */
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

/** The tip as DOM: an icon over a line of text, [keys] as <kbd> (a translation keeps the brackets), {link} as a
 *  button.splash-tip-link. */
export function tipNodes(tip: Tip): Node[] {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 256 256");
  svg.setAttribute("class", "splash-tip-i");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", ICONS[tip.icon]);
  path.setAttribute("vector-effect", "non-scaling-stroke");
  svg.append(path);
  const line = document.createElement("span");
  line.className = "splash-tip-t";
  line.append(...tip.text.split(/(\[[^\]]+\]|\{link\})/).filter(Boolean).map((part) => {
    if (part === "{link}" && tip.link) {
      const a = document.createElement("button");
      a.type = "button";
      a.className = "splash-tip-link";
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
