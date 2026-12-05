// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";

const fs = nodeFs as unknown as {
  readdirSync(dir: URL): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

/* A custom property fills in its var()s on the element that declares it. When a theme token is built from another
   token that some part changes (Endfield's --brackets reads --br-c, which stage parts and hover states set), that
   change only shows if the token is declared again on the part that draws it. These tests find such tokens in every
   theme and check that each rule drawing one sits on a part the token is declared on. */

const DIR = new URL("../styles/themes/", import.meta.url);

/** `root`: the rule sets the root only; `atRoot`: it sets the root, maybe with other parts (`&, .tabs`). */
type Block = { sel: string; root: boolean; atRoot: boolean; decls: [string, string][] };

/** Splits at commas, spaces or combinators outside brackets and parentheses. */
function split(s: string, at: RegExp): string[] {
  const out: string[] = [];
  let depth = 0, start = 0;
  for (let i = 0; i < s.length; i++) {
    const ch = s[i]!;
    if (ch === "(" || ch === "[") depth++;
    else if (ch === ")" || ch === "]") depth--;
    else if (depth === 0 && at.test(ch)) { out.push(s.slice(start, i)); start = i + 1; }
  }
  out.push(s.slice(start));
  return out.map((p) => p.trim()).filter(Boolean);
}

/** `:root`, `html` or `[data-theme="x"]`, with more attributes or :not()/:is() of them */
const rootPart = (p: string) => /^(:root|html)?((\[\])|:(not|is|where)\(\))*$/.test(p.replace(/\[[^\]]*\]/g, "[]").replace(/\(([^()]|\[\])*\)/g, "()")) && p !== "";
const isRootSel = (sel: string) => split(sel, /,/).every(rootPart);

/** Every style rule with its own declarations. A rule is a root when only at-rules wrap it and it names the root. */
function blocks(source: string): Block[] {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const out: Block[] = [], stack: (Block & { at: boolean; skip: boolean })[] = [];
  let buf = "", quote = "", paren = 0;
  const decl = () => {
    const t = buf.trim(), b = stack[stack.length - 1];
    buf = "";
    const i = t.indexOf(":");
    if (b && !b.at && i > 0) b.decls.push([t.slice(0, i).trim(), t.slice(i + 1).trim()]);
  };
  for (const ch of text) {
    if (quote) { buf += ch; if (ch === quote) quote = ""; continue; }
    if (ch === '"' || ch === "'") { quote = ch; buf += ch; continue; }
    if (ch === "(" || ch === ")") { paren += ch === "(" ? 1 : -1; buf += ch; continue; }
    if (paren > 0) { buf += ch; continue; }
    if (ch === "{") {
      const sel = buf.trim().replace(/\s+/g, " ");
      buf = "";
      const at = sel.startsWith("@"), skip = at && /^@(keyframes|font-face)/.test(sel) || stack.some((b) => b.skip);
      const root = !at && stack.every((p) => p.at) && isRootSel(sel);
      const parent = stack.filter((p) => !p.at).pop();
      const atRoot = root || (!!parent?.root && split(sel, /,/).includes("&"));
      const b = { sel, at, skip, decls: [], root, atRoot };
      stack.push(b);
      if (!at && !skip) out.push(b);
    } else if (ch === ";") decl();
    else if (ch === "}") { decl(); stack.pop(); }
    else buf += ch;
  }
  return out;
}

type Part = { classes: string[]; pseudo: string };
/** The element a selector lands on: the classes of its last compound and its pseudo-element. */
function part(sel: string): Part {
  const last = split(sel, /[\s>+~]/).pop() ?? "";
  const own = last.replace(/:(not|has)\([^)]*\)/g, "");
  return { classes: [...own.matchAll(/\.([\w-]+)/g)].map((m) => m[1]!), pseudo: own.match(/::?(before|after)\b/)?.[1] ?? "" };
}

const themes = new Map<string, Block[]>();
for (const f of fs.readdirSync(DIR).filter((f) => f.endsWith(".css"))) {
  const id = f.split(/[-.]/)[0]!;
  themes.set(id, [...(themes.get(id) ?? []), ...blocks(fs.readFileSync(new URL(f, DIR), "utf8"))]);
}

/** Root tokens built from a token that some part changes without setting them too, with every rule that draws them
 *  and every part they're declared on. */
function lateTokens(list: Block[]) {
  const parts = list.filter((b) => !b.root).map((b) => new Set(b.decls.map(([n]) => n)));
  const tokens = new Map<string, string>();
  for (const b of list.filter((b) => b.atRoot)) for (const [n, v] of b.decls) if (n.startsWith("--")) tokens.set(n, v);
  const late = ([name, v]: [string, string]) =>
    [...v.matchAll(/var\((--[\w-]+)/g)].some((m) => parts.some((p) => p.has(m[1]!) && !p.has(name)));
  return [...tokens].filter(late).map(([name]) => {
    const uses = new RegExp(`var\\(${name}[,)]`);
    const draws = list.filter((b) => b.decls.some(([n, v]) => !n.startsWith("--") && uses.test(v)));
    const declared = list.filter((b) => !b.root && b.decls.some(([n]) => n === name)).flatMap((b) => split(b.sel, /,/).map(part));
    return { name, draws, declared };
  });
}

describe("theme tokens built from other tokens", () => {
  it("finds Endfield's brackets", () => {
    expect(lateTokens(themes.get("ef")!).map((t) => t.name)).toContain("--brackets");
  });

  for (const [id, list] of themes) {
    it(`${id}: each part that draws such a token declares it again`, () => {
      const missing = lateTokens(list).flatMap(({ name, draws, declared }) => draws.flatMap((b) => split(b.sel, /,/)
        .filter((sel) => {
          const u = part(sel);
          return !declared.some((d) => d.classes.length && d.pseudo === u.pseudo && d.classes.every((c) => u.classes.includes(c)));
        })
        .map((sel) => `${name} drawn by ${sel}`)));
      expect(missing).toEqual([]);
    });
  }
});
