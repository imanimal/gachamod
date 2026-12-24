// Bringing in everything other mod managers left on this PC in one click, for every game with a Mods folder. Used
// by the first start (settings/Onboarding.tsx); Settings > Mods, "Mods from other managers" (MovePanel.tsx) does one
// manager at a time. IMM's and No Reload Mod Manager's mods move into Mods, since the game can't load them where
// those managers keep them. Every other manager's mods, presets and details come in the way "Bring in" does: copies,
// so the other manager keeps working, and its presets become profiles. Owner: MODTOOLS area.
import { errorText, imm, migrate, nrmm, type GameId, type GameState, type MigrateUndo, type QueueRequest } from "./api";
import { gameShort } from "./games";
import { record, type Entry } from "./history";
import { t, tb, tn } from "./i18n";
import { notesText, oxford } from "./notes";
import { allGames, emitApp } from "./store";
import { showDownloads } from "./toastGo";
import { formatBytes } from "../ui/kit";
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
  /** Mods here it knows more about than gachamod, when that is all it has. */
  details: number;
  /** Disk space the copies take. */
  bytes: number;
  /** Open now: the import would refuse, so it's left for later. */
  running: boolean;
}

/** Every manager with mods, presets or details for the games that have a Mods folder. Only reads. */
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
    if (ig) out.push({ game: g.id, kind: "imm", id: "imm", name: t("Integrated Mod Manager"), mods: ig.mods, presets: 0, details: 0, bytes: 0, running: !!i?.running });
    const ng = n?.found ? n.games.find((x) => x.game === g.id && x.mods > 0) : undefined;
    if (ng) out.push({ game: g.id, kind: "nrmm", id: "nrmm", name: t("No Reload Mod Manager"), mods: ng.mods, presets: 0, details: 0, bytes: 0, running: !!n?.running });
    for (const m of others[at] ?? []) {
      // moving IMM's mods makes its profiles too; without mods to move, its presets come in here
      if (m.id === "imm" && ig) continue;
      if (!m.outside && !m.presets && !m.details) continue;
      out.push({ game: g.id, kind: "other", id: m.id, name: m.name, mods: m.outside, presets: m.presets, details: m.details, bytes: m.outsideBytes, running: m.running });
    }
  });
  return out;
}

/** The managers' names, each once ("JASM", "Integrated Mod Manager"). */
export const foundNames = (found: Found[]) => [...new Set(found.map((f) => f.name))];

export interface BroughtIn {
  mods: number;
  profiles: number;
  /** Mods already here that got details from a manager that had nothing else. */
  details: number;
  /** What went wrong, one line each, with the manager's name. */
  problems: string[];
  /** Managers that were open, left for later. */
  open: string[];
  /** Preset mods not on this PC that GameBanana has (migrate.download queues them). */
  downloads: QueueRequest[];
  /** Undo for the copies, the profiles and what changed in mods already here (moves out of IMM and NRMM have none). */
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
  const r: BroughtIn = { mods: 0, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [], games: [] };
  const bad = (notes: string[], name: string) => {
    for (const n of notes) if (/couldn't|can't/i.test(n)) r.problems.push(t("{name}: {problem}", { name, problem: tb(n) }));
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
        // mods already here can have got details or option values, or gone off: Undo takes that back too
        const u = x.undo;
        if (!x.added.length && !x.profiles.length) r.details += u.sidecars.length;
        if (x.added.length || x.profiles.length || u.sidecars.length || u.turnedOff.length || u.valued?.length || u.pictures?.length) r.undo.push(u);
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

/** "JASM and Integrated Mod Manager: 140 mods and 5 presets on this PC. Copies take 2.1 GB, and JASM keeps
 *  working. Integrated Mod Manager's mods move into Mods." */
export function foundText(found: Found[]): string {
  const names = oxford(foundNames(found.filter((f) => f.mods + f.presets > 0)));
  const mods = found.reduce((n, f) => n + f.mods, 0), presets = found.reduce((n, f) => n + f.presets, 0);
  const counts = mods && presets ? t("{managers}: {mods} and {presets} on this PC.", { managers: names, mods: tn(mods, "{n} mod", "{n} mods"), presets: tn(presets, "{n} preset", "{n} presets") })
    : presets ? t("{managers}: {presets} on this PC.", { managers: names, presets: tn(presets, "{n} preset", "{n} presets") })
    : t("{managers}: {mods} on this PC.", { managers: names, mods: tn(mods, "{n} mod", "{n} mods") });
  const copied = found.filter((f) => f.kind === "other"), moved = found.filter((f) => f.kind !== "other");
  const bytes = copied.reduce((n, f) => n + f.bytes, 0);
  const parts = mods + presets ? [counts] : [];
  // only the managers whose mods get copied keep working beside gachamod
  const keep = foundNames(copied.filter((f) => f.bytes > 0));
  if (bytes > 0) parts.push(tn(keep.length, "Copies take {size}, and {managers} keeps working.", "Copies take {size}, and {managers} keep working.", { size: formatBytes(bytes), managers: oxford(keep) }));
  if (moved.length) parts.push(t("Mods from {managers} move into Mods.", { managers: oxford(foundNames(moved)) }));
  if (presets) parts.push(t("Presets become profiles."));
  const wise = found.filter((f) => f.details > 0), known = wise.reduce((n, f) => n + f.details, 0);
  if (known) parts.push(tn(foundNames(wise).length, "{managers} knows more about {mods} here: names, characters or links.", "{managers} know more about {mods} here: names, characters or links.", { managers: oxford(foundNames(wise)), mods: tn(known, "{n} mod", "{n} mods") }));
  return parts.join(" ");
}

/** "Brought in 12 mods and made 3 profiles." Or null when nothing came in. */
export function resultText({ mods, profiles, details }: Pick<BroughtIn, "mods" | "profiles" | "details">): string | null {
  if (!mods && !profiles) return details ? t("Brought in details for {mods}.", { mods: tn(details, "{n} mod", "{n} mods") }) : null;
  const m = tn(mods, "{n} mod", "{n} mods"), p = tn(profiles, "{n} profile", "{n} profiles");
  if (mods && profiles) return t("Brought in {mods} and made {profiles}.", { mods: m, profiles: p });
  return mods ? t("Brought in {mods}.", { mods: m }) : t("Made {profiles}.", { profiles: p });
}

const changed = new Set<() => void>();
/** What other managers still have to bring in is different now: an Undo or a Redo took mods back or brought them in. */
export function bringInChanged() { changed.forEach((f) => f()); }
/** Hears that, from wherever the Undo or Redo was pressed (the page that offers a bring-in looks again). */
export function onBringInChanged(f: () => void): () => void { changed.add(f); return () => { changed.delete(f); }; }

/** Puts a `bringInAll` in the Undo history (Ctrl+Z, the title bar's list) and returns its entry for an Undo button,
 *  or null when there is nothing Undo can take back. Undo removes the copies and profiles and puts the mods that were
 *  here back as they were; mods moved out of IMM and No Reload Mod Manager stay in Mods. Redo brings in `found` again. */
export function recordBringIn(r: BroughtIn, found: Found[]): Entry | null {
  if (!r.undo.length) return null;
  const undos = r.undo;
  const again = found.filter((f) => f.kind === "other" && !f.running);
  return record({
    label: t("Brought in mods from other managers"),
    undo: async () => {
      // each one leaves the list once it's back, so Undo pressed again after a game was open goes on from there
      while (undos.length) {
        const u = undos[0]!, left = await migrate.undo(u);
        undos.shift();
        if (left.length) toast(notesText(left));
        emitApp({ type: "library-refresh", game: u.game });
      }
      bringInChanged();
    },
    redo: async () => {
      const x = await bringInAll(again);
      undos.splice(0, undos.length, ...x.undo);
      for (const g of x.games) emitApp({ type: "library-refresh", game: g });
      bringInChanged();
    },
  }, true);
}
