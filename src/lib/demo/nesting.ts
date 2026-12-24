// Demo handlers for sub-mod suggestions (lib/api/library.ts suggestParents, dismissParent). The name rule of
// library/nesting.rs over the demo's mods, plus one pair the demo's seed names don't show by name (a hair mod
// that only changes a few of an outfit's parts), and the dismissed pairs kept in the demo settings. Owner: LIBRARY area.
import { registerDemo } from "../tauri";
import type { ParentSuggestion } from "../api/library";
import { demoDb, demoWait } from "./db";

const ADDON_WORDS = new Set(["hair", "recolor", "recolour", "recolors", "recolours", "color", "colour", "addon", "addons", "patch", "fix", "part", "parts", "extra", "extras", "accessory", "accessories"]);
const words = (s: string) => s.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const key = (game: string) => `${game}.subModDismissed`;
const dismissed = (game: string): Array<[string, string]> => { try { return JSON.parse(demoDb.settings.get(key(game)) ?? "[]"); } catch { return []; } };

export function registerNestingDemo() {
  registerDemo({
    mods_suggest_parents: async ({ game }) => {
      await demoWait(80);
      const g = String(game);
      const mods = demoDb.mods.get(g) ?? [];
      const off = new Set(dismissed(g).map(([m, p]) => `${m}>${p}`));
      const kids = new Set(mods.map((m) => m.parent).filter(Boolean));
      const roots = mods.filter((m) => !m.parent).map((p) => ({ p, theirs: words(p.name) }));
      const out: ParentSuggestion[] = [];
      for (const m of mods) {
        if (m.parent || kids.has(m.id)) continue;
        const mine = words(m.name);
        if (!mine.some((w) => ADDON_WORDS.has(w))) continue;
        const best = roots.filter(({ p }) => p.id !== m.id && !off.has(`${m.id}>${p.id}`) && (!m.character || !p.character || m.character === p.character))
          .filter(({ theirs }) => theirs.length < mine.length && mine.join(" ").includes(theirs.join(" ")) && mine.some((w) => !theirs.includes(w) && ADDON_WORDS.has(w)))
          .sort((a, b) => b.theirs.length - a.theirs.length)[0];
        if (best) out.push({ modId: m.id, parentId: best.p.id, reason: "name" });
      }
      const hairMod = mods.find((m) => m.name === "Ellen pink hair"), outfit = mods.find((m) => m.name === "The troubles of a shark");
      if (hairMod && outfit && !hairMod.parent && !outfit.parent && !kids.has(hairMod.id) && !off.has(`${hairMod.id}>${outfit.id}`) && !out.some((s) => s.modId === hairMod.id)) {
        out.push({ modId: hairMod.id, parentId: outfit.id, reason: "hashes" });
      }
      return out;
    },
    mods_dismiss_parent: ({ game, modId, parentId }) => {
      const g = String(game), all = dismissed(g);
      if (!all.some(([m, p]) => m === modId && p === parentId)) all.push([String(modId), String(parentId)]);
      demoDb.settings.set(key(g), JSON.stringify(all));
    },
  });
}
