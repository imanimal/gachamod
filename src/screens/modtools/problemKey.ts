// What an ignored problem is remembered by. Owner: FIXES area.
import type { Problem } from "../../lib/api";

/** What a problem's sentence names: files, hashes, keys, versions, libraries. The words around them change with gachamod, and an ignored
 *  problem has to stay ignored then. */
const named = (s: string) => (s.replace(/[.,:;!?]+(?=\s|$)/g, "").match(/"[^"]+"|[^\s,;()"]*[\d._/\\$][^\s,;()"]*|\b\w*[A-Z]\w*[A-Z]\w*\b/g) ?? []).sort().join(" ");

export const problemKey = (p: Pick<Problem, "kind" | "ini" | "detail">) => `${p.kind}|${p.ini ?? ""}|${named(p.detail)}`;

/** One that was kept with its whole sentence, as until 2026-12-26, reads the same. */
export function keptAs(kept: string): string {
  const [kind, ini, ...rest] = kept.split("|");
  return `${kind}|${ini ?? ""}|${named(rest.join("|"))}`;
}
