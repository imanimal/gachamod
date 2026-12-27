// Build step (vite.config.ts), after themeScope: rules that can't match now are left out by the browser instead of tried
// and refused. The app ships every theme's CSS in one sheet, and each rule was tried on every element it could style:
// about 280 tries an element, half of them for the seven themes that aren't on, which was half the time of every page
// switch. So each top-level rule that needs one theme on <html> goes in a media query of its own that is always true,
// `@media (min-width: 3px)`, 3 being the theme's place in GATES; the rules for animations turned off get one the same
// way. lib/themeSheets.ts turns the queries that <html> doesn't call for into `not all`. Without that script everything
// works as written. A rule for several themes, or for all but some, stays outside. Owner: THEME area.

/** What a gate needs on <html>, by its place here from 1, which is its query's px: every theme with a file in
 *  styles/themes, then the animation switches turned off (Interface, Backgrounds, Smooth scrolling). */
export const GATES = ["default", "zzz", "gi", "hsr", "ww", "ef", "pp", "hi3", "sp", "nte", "dot", "clay", "motion-off", "bg-off", "scroll-off"];
const SWITCHES: Array<[gate: string, root: RegExp]> = [
  ["motion-off", /^html:is\(\[data-motion=["']?reduced["']?\],\s*\[data-motion=["']?0["']?\]\)[\s>]/],
  ["bg-off", /^html\[data-motion-bg=["']?off["']?\][\s>]/],
  ["scroll-off", /^html\[data-motion-scroll=["']?off["']?\][\s>]/],
];

/** The gate a media query stands for, as the browser writes it back, or null for any other query. */
export function gateOf(query: string): string | null {
  const m = /^\(\s*(?:min-width\s*:|width\s*>=)\s*(\d+)px\s*\)$/.exec(query.trim());
  return m ? GATES[Number(m[1]) - 1] ?? null : null;
}

/** The text of a selector's first compound outside any parentheses, up to its first combinator. */
function rootCompound(sel: string): string {
  let out = "", depth = 0, quote = "", bracket = false;
  for (let i = 0; i < sel.length; i++) {
    const c = sel[i]!;
    if (quote) { if (c === quote) quote = ""; if (!depth) out += c; continue; }
    if (c === '"' || c === "'") quote = c;
    else if (c === "(") depth++;
    else if (c === ")") { depth--; continue; }
    else if (c === "[") bracket = true;
    else if (c === "]") bracket = false;
    else if (!depth && !bracket && /[\s>+~]/.test(c)) break;
    if (!depth) out += c;
  }
  return out;
}

/** The one gate every selector in the list needs on the root, or null. */
export function selectorGate(list: string): string | null {
  let depth = 0, quote = "", from = 0;
  const parts: string[] = [];
  for (let i = 0; i < list.length; i++) {
    const c = list[i]!;
    if (quote) { if (c === quote) quote = ""; continue; }
    if (c === '"' || c === "'") quote = c;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (c === "," && depth === 0) { parts.push(list.slice(from, i)); from = i + 1; }
  }
  parts.push(list.slice(from));
  let gate: string | null = null;
  for (const p of parts) {
    const sel = p.trim();
    const mine = /\[data-theme=["']?(\w+)["']?\]/.exec(rootCompound(sel))?.[1] ?? SWITCHES.find(([, root]) => root.test(sel))?.[0];
    if (!mine || !GATES.includes(mine) || (gate && gate !== mine)) return null;
    gate = mine;
  }
  return gate;
}

// The few PostCSS node fields this uses, so the config needs no postcss import.
interface CssNode { type: string; name?: string; selector?: string; nodes?: CssNode[]; append?(n: CssNode): void; source?: { input?: { file?: string } } }
interface CssRoot { nodes: CssNode[]; source?: { input?: { file?: string } }; insertBefore(at: CssNode, n: CssNode): void }

function nodeGate(n: CssNode): string | null {
  if (n.type === "rule") return selectorGate(n.selector ?? "");
  // a window-size rule around rules of one theme
  if (n.type === "atrule" && /^(container|media|supports)$/.test(n.name ?? "")) {
    const inner = (n.nodes ?? []).filter((c) => c.type !== "comment").map(nodeGate);
    return inner.length && inner.every((x) => x && x === inner[0]) ? inner[0]! : null;
  }
  return null;
}

/** The PostCSS plugin: runs of rules with the same gate go in its query, in place, so their order stays. */
export function themeGate() {
  return {
    postcssPlugin: "theme-gate",
    // PostCSS's own node types want more than the few fields above
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    OnceExit(cssRoot: any, { AtRule }: any) {
      const root = cssRoot as CssRoot;
      const file = (root.source?.input?.file ?? "").replace(/\\/g, "/");
      if (!file.includes("/src/") || file.includes("/node_modules/")) return;
      let query: CssNode | null = null, on: string | null = null;
      for (const n of [...root.nodes]) {
        if (n.type === "comment") continue;
        const gate = nodeGate(n);
        if (!gate) { query = null; on = null; continue; }
        if (!query || on !== gate) {
          query = new (AtRule as new (o: object) => CssNode)({ name: "media", params: `(min-width: ${GATES.indexOf(gate) + 1}px)`, source: n.source });
          on = gate;
          root.insertBefore(n, query);
        }
        query!.append!(n);
      }
    },
  };
}
