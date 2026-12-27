// Which one somebody means: an id, a name, or a part of it. A name that fits several is never guessed. Owner: SYSTEM area.
import { No } from "./answer";

export interface Thing { id: string; name: string; /** more words it can go by (its character, its folder) */ more?: string }

const fold = (s: string) => s.normalize("NFKC").toLowerCase().replace(/[\s_\-.,:;'"()[\]]+/g, " ").trim();

/** Everything `asked` fits, the surest way of reading it first: the id, the whole name, words of the name, words of the rest. */
export function fits<T>(list: T[], asked: string, of: (x: T) => Thing): T[] {
  const id = asked.trim().toLowerCase(), name = fold(asked), words = name.split(" ").filter(Boolean);
  const every = (text: string) => words.every((w) => text.includes(w));
  const ways: Array<(t: Thing) => boolean> = [
    (t) => t.id.toLowerCase() === id,
    (t) => t.name.trim().toLowerCase() === id,
    (t) => !!name && fold(t.name) === name,
    (t) => !!name && every(fold(t.name)),
    (t) => !!name && every(fold(`${t.name} ${t.more ?? ""}`)),
  ];
  for (const way of ways) { const hit = list.filter((x) => way(of(x))); if (hit.length) return hit; }
  return [];
}

/** The one `asked` means. `what`: "mod". `show`: a row of the list of all it fits. `where`: how to see what there is. */
export function oneOf<T>(list: T[], asked: string, of: (x: T) => Thing, o: { what: string; show: (x: T) => string; where: string }): T {
  const hit = fits(list, asked, of);
  if (hit.length === 1) return hit[0]!;
  if (!hit.length) throw new No(`No ${o.what} goes by "${asked}". ${o.where}`, "not_found", { asked });
  const shown = hit.slice(0, 40);
  throw new No([`"${asked}" fits ${hit.length} ${o.what}s, so nothing was changed. Use the id of the one you mean:`, ...shown.map((x) => `  ${o.show(x)}`),
    ...(hit.length > shown.length ? [`  and ${hit.length - shown.length} more`] : [])].join("\n"), "several", { asked, fits: hit.map((x) => { const t = of(x); return { id: t.id, name: t.name }; }) });
}
