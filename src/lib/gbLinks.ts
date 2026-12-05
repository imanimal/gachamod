// What a GameBanana or gachamod link does in the app (a 1-click install, a pasted link, one the app was started
// with): which game it is for, whether its file is already in Mods, and whether it points at a tool rather than a
// mod. parseGbLink (lib/gamebanana.ts) reads the mod and file ids; screens/browse/OnlineOverlays.tsx acts on the plan.
import type { GameState, ModEntry } from "./api";
import { bestFile, type GbFile, type GbMod } from "./gamebanana";

/** The link with gachamod's prefix, percent-encoding, query and fragment taken off. */
function bare(url: string): string {
  let s = (url ?? "").trim();
  try { if (/%[0-9a-f]{2}/i.test(s)) s = decodeURIComponent(s); } catch { /* keep as is */ }
  return s.replace(/^gachamod:(\/\/)?/i, "").split("#")[0]!.split("?")[0]!;
}

const HOST = String.raw`^(?:https?:\/\/)?(?:www\.)?gamebanana\.com`;

/** A tool's id from a GameBanana tool page link or a 1-click link for a tool
 *  ("gachamod:https://gamebanana.com/mmdl/1857996,Tool,24821", "gachamod://gb/Tool/24821/<archive URL>"), else null. */
export function toolIdFromLink(url: string): number | null {
  const s = bare(url);
  const m = new RegExp(`${HOST}\\/mmdl\\/\\d+,Tool,(\\d+)`, "i").exec(s) ?? new RegExp(`${HOST}\\/tools\\/(\\d+)(?:[\\/,]|$)`, "i").exec(s)
    ?? /^gb\/Tool\/(\d+)(?:\/|$)/i.exec(s);
  const id = m ? Number(m[1]) : 0;
  return id > 0 ? id : null;
}

/** The game a mod's link installs into: the mod's own game when gachamod knows it (set up or not), else the game on
 *  screen when GameBanana didn't say. `other` names a game gachamod doesn't have. */
export type LinkGame = { kind: "game"; game: GameState } | { kind: "other"; name: string | null } | { kind: "none" };

export function linkGame(mod: Pick<GbMod, "game">, games: GameState[], here: GameState | null): LinkGame {
  if (mod.game) {
    const g = games.find((x) => x.gamebananaId === mod.game!.id);
    return g ? { kind: "game", game: g } : { kind: "other", name: mod.game.name.trim() || null };
  }
  return here ? { kind: "game", game: here } : { kind: "none" };
}

/** What to do with a link once the mod's page is read:
 *  - page: a link to the mod without a file opens its page
 *  - gone: the linked file isn't on the page anymore
 *  - setup: the game has no Mods folder yet, so nothing is downloaded until it has one
 *  - installed: that exact file is already in Mods (a second click on the same 1-click link)
 *  - download: queue the file; `replaces` when it is the newest file and the copy in Mods has an update waiting, the
 *    same as the mod page's Update button. Another file of a mod already in Mods installs beside it (often a
 *    different look of the same mod). */
export type LinkPlan =
  | { kind: "page" }
  | { kind: "gone" }
  | { kind: "setup" }
  | { kind: "installed"; mod: ModEntry }
  | { kind: "download"; file: GbFile; replaces?: ModEntry };

/** `library`: the target game's mods (only read for a link with a file). */
export function planLink(link: { modId: number; fileId?: number }, mod: GbMod, game: GameState, library: ModEntry[]): LinkPlan {
  if (!link.fileId) return { kind: "page" };
  const file = mod.files.find((f) => f.id === link.fileId);
  if (!file) return { kind: "gone" };
  if (!game.modsDir || game.modsMissing) return { kind: "setup" };
  const mine = library.filter((m) => m.source?.site === "gamebanana" && m.source.modId === mod.id);
  const same = mine.find((m) => m.source?.fileId === file.id);
  if (same) return { kind: "installed", mod: same };
  const old = mine.find((m) => m.updateAvailable);
  if (old && bestFile(mod)?.id === file.id) return { kind: "download", file, replaces: old };
  return { kind: "download", file };
}
