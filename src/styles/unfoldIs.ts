// Build step (vite.config.ts), before themeScope: `.page :is(.a, .b):hover` becomes `.page .a:hover, .page .b:hover`. The
// browser files a rule by the class, tag or id of the element it styles and tries it only on elements that have it; an
// element named only by :is() has none, so the rule was tried on every element of the page. The two mean the same as long
// as every choice in the :is() weighs the same (it counts as its heaviest one), so only those are written out.
// Owner: THEME area.

/** Splits at `sep` outside brackets, parentheses and strings. */
function splitTop(s: string, isSep: (c: string) => boolean): string[] {
  const out: string[] = [];
  let depth = 0, quote = "", from = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i]!;
    if (quote) { if (c === "\\") i++; else if (c === quote) quote = ""; continue; }
    if (c === '"' || c === "'") quote = c;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (c === "\\") i++;
    else if (!depth && isSep(c)) { out.push(s.slice(from, i)); from = i + 1; }
  }
  out.push(s.slice(from));
  return out;
}

/** How much a plain compound (`button.x[y]:hover`) weighs: [classes, tags]. Null for anything with parentheses, a
 *  combinator, an id, a pseudo-element or a `&`, which is left alone. */
function weight(sel: string): [number, number] | null {
  if (!/^(?:[a-z][\w-]*|\*)?(?:\.[\w-]+|\[[^\]"']*(?:"[^"]*"|'[^']*')?[^\]"']*\]|:[a-z-]+)*$/i.test(sel) || !sel) return null;
  if (/:(?:before|after|first-line|first-letter)$/i.test(sel)) return null;
  const bare = sel.replace(/\[[^\]]*\]/g, ".x");
  return [(bare.match(/[.:]/g) ?? []).length, /^[a-z]/i.test(sel) ? 1 : 0];
}

function unfoldOne(sel: string): string[] {
  const s = sel.trim();
  // the subject is what comes after the last combinator
  let cut = 0, depth = 0, quote = "";
  for (let i = 0; i < s.length; i++) {
    const c = s[i]!;
    if (quote) { if (c === "\\") i++; else if (c === quote) quote = ""; continue; }
    if (c === '"' || c === "'") quote = c;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (!depth && /[\s>+~]/.test(c)) cut = i + 1;
  }
  const subject = s.slice(cut);
  // only a subject that starts with the :is(), so nothing before it files the rule already
  if (!subject.startsWith(":is(")) return [s];
  let end = 4;
  for (depth = 1; end < subject.length && depth; end++) { if (subject[end] === "(") depth++; else if (subject[end] === ")") depth--; }
  const rest = subject.slice(end);
  if (/^[\w*]/.test(rest) || /^\.|^\[|^#/.test(rest)) return [s];
  const choices = splitTop(subject.slice(4, end - 1), (c) => c === ",").map((x) => x.trim());
  const weights = choices.map(weight);
  if (choices.length < 2 || weights.some((w) => !w || w[0] !== weights[0]![0] || w[1] !== weights[0]![1])) return [s];
  return choices.map((c) => s.slice(0, cut) + c + rest);
}

/** Every selector of a list, with the :is() its subject starts with written out. */
export const unfoldIs = (list: string): string => splitTop(list, (c) => c === ",").flatMap(unfoldOne).join(", ");

// The few PostCSS node fields this reads, so the config needs no postcss import.
interface CssNode { type: string; name?: string; selector?: string; parent?: CssNode }
interface CssRoot { walkRules(f: (rule: CssNode) => void): void; source?: { input?: { file?: string } } }

/** The PostCSS plugin, over the app's own stylesheets. */
export function unfoldIsSubjects() {
  return {
    postcssPlugin: "unfold-is",
    Once(root: CssRoot) {
      const file = (root.source?.input?.file ?? "").replace(/\\/g, "/");
      if (!file.includes("/src/") || file.includes("/node_modules/")) return;
      root.walkRules((rule) => {
        if (rule.parent?.type === "atrule" && /keyframes$/i.test(rule.parent.name ?? "")) return;
        if (rule.selector?.includes(":is(")) { const to = unfoldIs(rule.selector); if (to !== rule.selector) rule.selector = to; }
      });
    },
  };
}
