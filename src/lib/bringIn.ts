// Bringing in everything other mod managers left on this PC in one click, for every game with a Mods folder. Used
// by the first start (settings/Onboarding.tsx); Settings > Mods, "Mods from other managers" (MovePanel.tsx) does one
// manager at a time. IMM's and No Reload Mod Manager's mods move into Mods, since the game can't load them where
// those managers keep them. Every other manager's mods, presets and details come in the way "Bring in" does: copies,
// so the other manager keeps working, and its presets become profiles. Owner: MODTOOLS area.
import { errorText, imm, migrate, nrmm, type GameId, type GameState, type MigrateUndo, type QueueRequest } from "./api";
import { gameShort } from "./games";
import { t, tn } from "./i18n";
import { notesText } from "./notes";
import { allGames } from "./store";
import { showDownloads } from "./toastGo";
import { toast } from "../ui/toast";

/** One manager with something to bring in for one game. */
export interface Found {
  game: GameId;
  /** "imm" and "nrmm" move their mods; "other" goes through migrate.import. */
  kind: "imm" | "nrmm" | "other";
  /** migrate's id ("jasm", "xxmm" ...), or "imm" / "nrmm". */
  id: string;
  name: string;
  /** Mods it brings in that gachamod can't see yet, and presets that become profiles. */
  mods: number;
  presets: number;
  /** Disk space the copies take. */
  bytes: number;
  /** Open now: the import would refuse, so it's left for later. */
  running: boolean;
}

/** Every manager with mods or presets for the games that have a Mods folder. Only reads. */
export async function findAll(list: GameState[]): Promise<Found[]> {
  const games = list.filter((g) => g.modsDir);
  if (!games.length) return [];
  const [i, n, others] = await Promise.all([
    imm.detect().catch(() => null),
    nrmm.detect().catch(() => null),
    Promise.all(games.map((g) => migrate.detect(g.id).catch(() => []))),
  ]);
  const out: Found[] = [];
  games.forEach((g, at) => {
    const ig = i?.found ? i.games.find((x) => x.game === g.id && x.mods > 0) : undefined;
    if (ig) out.push({ game: g.id, kind: "imm", id: "imm", name: t("Integrated Mod Manager"), mods: ig.mods, presets: 0, bytes: 0, running: !!i?.running });
    const ng = n?.found ? n.games.find((x) => x.game === g.id && x.mods > 0) : undefined;
    if (ng) out.push({ game: g.id, kind: "nrmm", id: "nrmm", name: t("No Reload Mod Manager"), mods: ng.mods, presets: 0, bytes: 0, running: !!n?.running });
    for (const m of others[at] ?? []) {
      // moving IMM's mods makes its profiles too; without mods to move, its presets come in here
      if (m.id === "imm" && ig) continue;
      if (m.outside + m.presets === 0) continue;
      out.push({ game: g.id, kind: "other", id: m.id, name: m.name, mods: m.outside, presets: m.presets, bytes: m.outsideBytes, running: m.running });
    }
  });
  return out;
}

/** The managers' names, each once ("JASM", "Integrated Mod Manager"). */
export const foundNames = (found: Found[]) => [...new Set(found.map((f) => f.name))];

export interface BroughtIn {
  mods: number;
  profiles: number;
  /** What went wrong, one line each, with the manager's name. */
  problems: string[];
  /** Managers that were open, left for later. */
  open: string[];
  /** Preset mods not on this PC that GameBanana has (migrate.download queues them). */
  downloads: QueueRequest[];
  /** Undo for the copies and profiles (moves out of IMM and NRMM have none). */
  undo: MigrateUndo[];
  games: GameId[];
}

/** The presets named mods that aren't on this PC but are on GameBanana: say so, with a button that downloads them
 *  into their profiles. Nothing downloads without the click. */
export function offerDownloads(reqs: QueueRequest[]) {
  if (!reqs.length) return;
  toast(tn(reqs.length, "{n} mod in the presets isn't on this PC. GameBanana has it", "{n} mods in the presets aren't on this PC. GameBanana has them"), "info", {
    label: t("Download them"),
    run: async () => {
      try {
        const q = await migrate.download(reqs);
        if (q.queued) toast(tn(q.queued, "Downloading {n} mod. It joins the profiles once it's in", "Downloading {n} mods. They join their profiles once they're in"), false, showDownloads());
        if (q.notes.length) toast(notesText(q.notes), true);
      } catch (e) { toast(errorText(e), true); }
    },
  });
}

/** Bring in each found manager in turn. `step` hears what runs now ("JASM for Genshin"). */
export async function bringInAll(found: Found[], step?: (what: string) => void): Promise<BroughtIn> {
  const r: BroughtIn = { mods: 0, profiles: 0, problems: [], open: [], downloads: [], undo: [], games: [] };
  const bad = (notes: string[], name: string) => {
    for (const n of notes) if (/couldn't|can't/i.test(n)) r.problems.push(t("{name}: {problem}", { name, problem: n }));
  };
  for (const f of found) {
    if (f.running) { if (!r.open.includes(f.name)) r.open.push(f.name); continue; }
    step?.(t("{name} for {game}", { name: f.name, game: gameShort(allGames().find((g) => g.id === f.game)) || f.game }));
    try {
      if (f.kind === "other") {
        const x = await migrate.import(f.game, f.id, { mode: "copy" });
        r.mods += x.added.length;
        r.profiles += x.profiles.length;
        r.downloads.push(...x.downloads);
        if (x.added.length || x.profiles.length) r.undo.push(x.undo);
        bad(x.notes, f.name);
      } else {
        const x = await (f.kind === "imm" ? imm : nrmm).takeover(f.game);
        r.mods += x.added.length;
        r.profiles += x.profiles.length;
        bad(x.notes, f.name);
      }
      if (!r.games.includes(f.game)) r.games.push(f.game);
    } catch (e) {
      r.problems.push(t("{name}: {problem}", { name: f.name, problem: errorText(e) }));
    }
  }
  return r;
}
