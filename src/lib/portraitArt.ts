// Large pictures of characters for the games whose wiki has only small icons (Silver Palace 115 px, Star Rail 160 px): the piece of the
// wiki's large art that shows the same face, cut by the wiki's image server. portraitArt.json says which part of which file; it's made by
// work/build/portraits/generate.mjs, and someone it doesn't know yet keeps the small icon. Endfield's wiki answers no lookup from an app, but its
// files have fixed names, so their addresses are made here. Used by portraits.ts. Owner: skeleton.
import type { GameId } from "./api";
import table from "./portraitArt.json";

const ART: Partial<Record<GameId, { base: string; of: Record<string, string> }>> = table;
const EF = "https://endfield.wiki.gg/images/";
/** The two forms of Endfield's lead are written out in its files. */
const EF_AS: Record<string, string> = { "Endministrator (F)": "Endministrator (Female)", "Endministrator (M)": "Endministrator (Male)" };

/** `big`: three wide, four tall, the face in its upper half (Endfield: a wide picture with the face in its middle). `small`: an icon, where
 *  the wiki can't be asked for one. */
export function artOf(game: GameId, name: string): { big: string; small?: string } | null {
  if (game === "ef") {
    const file = (kind: string) => EF + encodeURIComponent(`${EF_AS[name] ?? name} ${kind}.png`.replaceAll(" ", "_"));
    return { big: file("Banner"), small: file("icon") };
  }
  const row = ART[game]?.of[name.trim().toLowerCase()];
  if (!row) return null;
  const [file, uploaded, x, y, w, h] = row.split("|");
  return { big: `${ART[game]!.base}${file}/revision/latest/window-crop/width/${Math.min(390, Number(w))}/x-offset/${x}/y-offset/${y}/window-width/${w}/window-height/${h}?cb=${uploaded}` };
}
