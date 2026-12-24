// Build step (vite.config.ts): a creator page wearing the member's Uberstyle shows the plain kit in their colours, so
// no theme rule reaches inside it. Every rule under [data-theme=...], in any stylesheet, gets a filter on the element
// it styles: `.gb-card` becomes `.gb-card:where(:not([data-uber]))`. CreatorPage marks everything inside such a page
// with data-uber (markUber): asking each element for a mark is much quicker than `:not(.uber *)`, which looked through
// everything around it, for every rule, on every page of the app. :where keeps the specificity the theme
// was written with. Pseudo-elements stay last, `.x::after` becomes `.x:where(...)::after`.

export const UBER_FILTER = ":where(:not([data-uber]))";

/** Splits at `sep` outside brackets, parentheses and strings. */
function splitTop(s: string, isSep: (s: string, i: number) => boolean): number[] {
  const at: number[] = [];
  let depth = 0;
  let quote = "";
  for (let i = 0; i < s.length; i++) {
    const c = s[i]!;
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = "";
      continue;
    }
    if (c === '"' || c === "'") quote = c;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (c === "\\") i++;
    else if (depth === 0 && isSep(s, i)) at.push(i);
  }
  return at;
}

const LEGACY_PSEUDO = /^:(before|after|first-line|first-letter)(?![\w-])/i;

/** One selector with the filter on its subject. */
function scopeOne(sel: string): string {
  const s = sel.trim();
  if (!s) return sel;
  // the subject is the compound after the last combinator
  const combs = splitTop(s, (t, i) => /[\s>+~]/.test(t[i]!));
  const start = combs.length ? combs[combs.length - 1]! + 1 : 0;
  // the theme's root (<html> or a theme preview) is never inside a creator page
  if (/^[\w-]*\[data-theme/.test(s.slice(start)) || s.slice(start) === "&") return s;
  const pseudo = splitTop(s.slice(start), (t, i) => t[i] === ":" && (t[i + 1] === ":" || LEGACY_PSEUDO.test(t.slice(i))) && t[i - 1] !== ":");
  const cut = pseudo.length ? start + pseudo[0]! : s.length;
  return s.slice(0, cut) + UBER_FILTER + s.slice(cut);
}

/** A selector list with the filter on each subject. */
export function scopeSelector(list: string): string {
  const cuts = splitTop(list, (t, i) => t[i] === ",");
  const parts: string[] = [];
  let from = 0;
  for (const c of [...cuts, list.length]) {
    parts.push(scopeOne(list.slice(from, c)));
    from = c + 1;
  }
  return parts.join(", ");
}

// The few PostCSS node fields this reads, so the config needs no postcss import.
interface CssNode { type: string; name?: string; selector?: string; parent?: CssNode; source?: { input?: { file?: string } } }
interface CssRoot { walkRules(f: (rule: CssNode) => void): void; source?: { input?: { file?: string } } }

function themed(rule: CssNode): boolean {
  for (let n: CssNode | undefined = rule; n; n = n.parent) {
    if (n.type === "atrule" && /keyframes$/i.test(n.name ?? "")) return false;
    if (n.type === "rule" && n.selector?.includes("data-theme")) return true;
  }
  return false;
}

/** The PostCSS plugin: themed rules in the app's own stylesheets skip Uberstyle pages. */
export function themeScope() {
  return {
    postcssPlugin: "theme-scope",
    Once(root: CssRoot) {
      const file = (root.source?.input?.file ?? "").replace(/\\/g, "/");
      if (!file.includes("/src/") || file.includes("/node_modules/")) return;
      const todo: CssNode[] = [];
      root.walkRules((rule) => { if (themed(rule)) todo.push(rule); });
      for (const rule of todo) rule.selector = scopeSelector(rule.selector!);
    },
  };
}
