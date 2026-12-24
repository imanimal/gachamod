// The characters the player owns, per game: kept for the session, changed with Undo, imported from optimizer and
// scanner exports, a pasted list, gachamod's own file or the player's public profile (by UID), and saved as gachamod's
// own file. Also the "other managers" import for the Mods folder. Owner: LIBRARY area.
import { useEffect, useSyncExternalStore } from "react";
import { dialogs, errorText, library, otherManagers, owned as ownedApi, settings, type ForeignImport, type ForeignInfo, type GameId, type ModEntry, type OwnedImport } from "../../lib/api";
import { charCount, charNoun } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { linkToast, record, undo, type Op } from "../../lib/history";
import { currentGame, go, setGame } from "../../lib/store";
import { inTauri } from "../../lib/tauri";
import { openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { toast, type ToastAction } from "../../ui/toast";
import { notesText, oxford } from "../../lib/notes";
import { jsonPref } from "../../lib/prefs";
import { listOnly } from "../library/only";

// lowercased name -> name, per game
const cache = new Map<GameId, Map<string, string>>();
const subs = new Set<() => void>();
let version = 0;
const emit = () => { version++; subs.forEach((f) => f()); };
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

const pending = new Map<GameId, Promise<void>>();
function load(game: GameId, force = false): Promise<void> {
  if (!force && cache.has(game)) return Promise.resolve();
  const p = pending.get(game) ?? ownedApi.list(game)
    .then((l) => { cache.set(game, new Map(l.map((n) => [n.toLowerCase(), n]))); emit(); })
    .catch(() => {})
    .finally(() => pending.delete(game));
  pending.set(game, p);
  return p;
}

/** The owned characters of a game (lowercased name to name), or null while loading. */
export function useOwned(game: GameId): Map<string, string> | null {
  useSyncExternalStore(subscribe, () => version);
  useEffect(() => { void load(game); }, [game]);
  return cache.get(game) ?? null;
}

/** Owned or not, as far as loaded (it starts loading the game's list when it isn't). */
export function isOwned(game: GameId, name: string): boolean {
  if (!cache.has(game)) void load(game);
  return cache.get(game)?.has(name.trim().toLowerCase()) ?? false;
}

function apply(game: GameId, names: string[], on: boolean) {
  const m = new Map(cache.get(game) ?? []);
  for (const n of names) { if (on) m.set(n.toLowerCase(), n); else m.delete(n.toLowerCase()); }
  cache.set(game, m);
  emit();
}

async function change(game: GameId, names: string[], on: boolean): Promise<string[]> {
  const changed = await ownedApi.set(game, names, on);
  apply(game, changed, on);
  return changed;
}

const count = (game: GameId, n: number) => charCount(game, n);

/** Up to this many things changed at once are named in a toast ("Ellen, Lycaon, and Rina"); more are counted, and the
 *  toast gets a button that lists them. */
const NAMED = 3;

/** "Ellen", "Ellen and Lycaon", "Ellen, Lycaon, and Rina". */
const andList = (names: string[]) => oxford(names);

const nameOrder = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
const byName = (a: string, b: string) => nameOrder.compare(a, b);

/** The pressed toast button, to open its list there (the middle of the bottom edge when it can't tell). */
function toastSpot(): Element | { x: number; y: number } {
  const a = document.activeElement;
  return a instanceof HTMLElement && a.closest(".toast") ? a : { x: window.innerWidth / 2, y: window.innerHeight - 24 };
}

/** A toast button that lists what changed, each entry opening its page. */
const listAction = (label: string, items: MenuEntry[]): ToastAction => ({ label, run: () => openMenu(toastSpot(), items) });

/** Record a step and toast it with `view` first and Undo second. Undo works from anywhere as usual (linkToast). */
function recordWithView(op: Omit<Op, "at">, view: ToastAction | null) {
  const entry = record(op, !!view);
  if (!view) return;
  let tid = 0;
  tid = toast(t("{label}.", { label: op.brief ?? op.label }), false, view, { label: t("Undo"), run: () => { void undo(entry, tid); } });
  linkToast(entry, tid);
}

/** Open a game's page, switching to the game first when another one is showing. */
function openIn(game: GameId, route: Parameters<typeof go>[0]) {
  if (currentGame()?.id !== game) setGame(game);
  go(route);
}

/** Mark characters as owned or not, with Undo. The Owned button, menu check or tile mark shows it, so no toast unless
 *  `say`: the caller's tile leaves the roster (it shows only owned ones). */
export async function setOwned(game: GameId, names: string[], on: boolean, say = false) {
  try {
    const changed = await change(game, names, on);
    if (!changed.length) return;
    const what = changed.length <= NAMED ? andList(changed) : count(game, changed.length);
    record({
      label: on ? t("Marked {what} as owned", { what }) : t("Marked {what} as not owned", { what }),
      undo: () => change(game, changed, !on),
      redo: () => change(game, changed, on),
    }, !say);
  } catch (e) { toast(errorText(e), true); }
}

export async function toggleOwned(game: GameId, name: string, say = false) {
  await load(game);
  await setOwned(game, [name], !isOwned(game, name), say);
}

// ── importing ──

/** Names the last import couldn't match, per game, for the "3 not recognised" link. */
const unknown = new Map<GameId, { names: string[]; format: string }>();
export function useUnrecognised(game: GameId) {
  useSyncExternalStore(subscribe, () => version);
  return unknown.get(game) ?? null;
}
export function forgetUnrecognised(game: GameId) { if (unknown.delete(game)) emit(); }

/** The games whose public profiles Enka.Network reads by UID. */
export const byUid = (game: GameId) => game === "gi" || game === "hsr" || game === "zzz";
const uidKey = (game: GameId) => `${game}.uid`;
/** The UID last read for a game, to fill the field next time. */
export const savedUid = (game: GameId) => settings.get(uidKey(game)).then((v) => v ?? "").catch(() => "");

/** Forget the UID last read, so the field starts empty next time. */
export const forgetUid = (game: GameId) => settings.set(uidKey(game), "").catch(() => {});

export type OwnedSource = { text: string } | { path: string } | { uid: string };

/** Read an export file, its text, a pasted list or the player's profile and mark everything in it as owned, with Undo. */
export async function importOwned(game: GameId, from: OwnedSource): Promise<OwnedImport | null> {
  let r: OwnedImport;
  try {
    if ("uid" in from) {
      r = await ownedApi.fetch(game, from.uid);
      void settings.set(uidKey(game), from.uid.trim()).catch(() => {});
    } else r = "path" in from ? await ownedApi.importFile(game, from.path) : await ownedApi.import(game, from.text);
  } catch (e) {
    toast(errorText(e), true);
    return null;
  }
  apply(r.game, r.added, true);
  if (r.unknown.length) unknown.set(r.game, { names: r.unknown, format: r.format }); else unknown.delete(r.game);
  emit();
  // "in another game" when the export was for another game, and how many names matched nothing
  const more = (text: string) => {
    const there = r.game !== game ? t("{text} in another game", { text }) : text;
    return r.unknown.length ? t("{text}, {n} not recognised", { text: there, n: r.unknown.length }) : there;
  };
  if (!r.added.length) {
    // nothing in it matched a character: say that, never "All 0 were already marked"
    toast(r.already ? more(r.already === 1 ? t("That one was already marked as owned") : t("All {n} were already marked as owned", { n: r.already }))
      : r.unknown.length ? tn(r.unknown.length, "Didn't recognise the name in it", "Didn't recognise any of the {n} names in it")
      : t("Found no {noun} in it", { noun: charNoun(r.game).toLowerCase() }), !r.already);
    return r;
  }
  const named = r.added.length <= NAMED;
  const what = named ? andList(r.added) : count(r.game, r.added.length);
  const view = named ? null : listAction(t("View {nouns}", { nouns: charNoun(r.game).toLowerCase() }),
    [...r.added].sort(byName).map((name) => ({ label: name, onClick: () => openIn(r.game, { view: "library", character: name }) })));
  recordWithView({
    label: more(t("Marked {what} as owned", { what })),
    undo: () => change(r.game, r.added, false),
    redo: () => change(r.game, r.added, true),
  }, view);
  return r;
}

/** Save the owned list as gachamod's own JSON, which Import reads back (on another PC, after a reinstall). */
export async function saveOwned(game: GameId) {
  const file = `${game}-owned.json`;
  try {
    if (!inTauri()) {
      // the browser demo: a download
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([await ownedApi.export(game)], { type: "application/json" }));
      a.download = file;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
      return;
    }
    const path = await dialogs.saveFile({ title: t("Save the {noun} you own", { noun: charNoun(game).toLowerCase() }), defaultPath: file, extensions: ["json"] });
    if (!path) return;
    const n = await ownedApi.exportFile(game, path);
    toast(t("Saved {what} to the file", { what: count(game, n) }));
  } catch (e) { toast(errorText(e), true); }
}

/** A file that could be a character export (checked again when read). */
export const looksLikeExport = (path: string) => /\.(json|txt|csv)$/i.test(path);

// ── other managers' details in the Mods folder ──

const foreign = new Map<GameId, ForeignInfo>();
const checked = new Set<GameId>();
/** "Not now" on the roster's row, per game: how many mods it could fill in then. It comes back once that grows. */
const foreignDismissed = jsonPref<Record<string, number>>("characters.foreignDismissed", {});

/** What other managers left in the game's Mods folder, checked once a session (it only reads). Null while it looks,
 *  and after "Not now" until more mods have details to bring in. */
export function useForeign(game: GameId, enabled: boolean): ForeignInfo | null {
  useSyncExternalStore(subscribe, () => version);
  const dismissed = foreignDismissed.use()[game];
  useEffect(() => {
    if (!enabled || checked.has(game)) return;
    checked.add(game);
    // the saved "Not now" is read first, so a row put away doesn't flash in
    Promise.all([otherManagers.detect(game), foreignDismissed.ready]).then(([f]) => { foreign.set(game, f); emit(); }).catch(() => {});
  }, [game, enabled]);
  const f = foreign.get(game) ?? null;
  return f && dismissed !== undefined && f.fillable <= dismissed ? null : f;
}

/** Put the row away until more mods have details to bring in, across restarts. */
export function dismissForeign(game: GameId) {
  void foreignDismissed.set({ ...foreignDismissed.get(), [game]: foreign.get(game)?.fillable ?? 0 }).catch(() => {});
}

/** After an import the next count starts from nothing, so any new details show the row again. */
function forgetDismissed(game: GameId) {
  const { [game]: was, ...rest } = foreignDismissed.get();
  if (was !== undefined) void foreignDismissed.set(rest).catch(() => {});
}

/** The mods an import of other managers' details changed, read from the library before and after it: the ones it kept
 *  a copy of for Undo, new ones (folders it brought in) and any whose details differ. Null when a list couldn't be
 *  read or the count doesn't match what the import says, so the toast counts instead of naming the wrong mods. */
function foreignChanged(before: ModEntry[] | null, after: ModEntry[] | null, r: ForeignImport): ModEntry[] | null {
  if (!before || !after) return null;
  const was = new Map(before.map((m) => [m.id, m]));
  const kept = new Set(r.undo.map((u) => (u.sidecar as { id?: unknown } | null)?.id).filter((x): x is string => typeof x === "string"));
  const details = (m: ModEntry) => JSON.stringify([m.name, m.character, m.source?.modId ?? null, m.preview, m.tags, m.version, m.nsfw, m.favorite, m.installedAt]);
  const out = after.filter((m) => { const old = was.get(m.id); return kept.has(m.id) || !old || details(old) !== details(m); });
  return out.length === r.changed ? out.sort((a, b) => byName(a.name, b.name)) : null;
}

/** Bring in names, characters, links and pictures other managers saved, with Undo. The toast names the mods (a few)
 *  or counts them. View mod opens it, View mods shows them in All mods with the rest left out. */
export async function importForeign(game: GameId, onDone?: () => void) {
  try {
    const before = await library.list(game).catch(() => null);
    const r = await otherManagers.import(game);
    foreign.set(game, { managers: [], fillable: 0 });
    forgetDismissed(game);
    emit();
    onDone?.();
    if (r.notes.length) toast(notesText(r.notes), true);
    if (!r.changed) { toast(t("Nothing new to bring in")); return; }
    const list = before ? foreignChanged(before, await library.list(game).catch(() => null), r) : null;
    const mods = list && list.length <= NAMED ? andList(list.map((m) => m.name)) : tn(r.changed, "{n} mod", "{n} mods");
    const who = andList(r.managers);
    const open = (m: ModEntry) => openIn(game, { view: "library", modId: m.id });
    const view = !list?.length ? null
      : list.length === 1 ? { label: t("View mod"), run: () => open(list[0]!) }
      : { label: t("View mods"), run: () => openIn(game, { view: "library", tab: "all", only: listOnly(who ? t("From {who}", { who }) : t("Brought in"), list.map((m) => m.id)) }) };
    recordWithView({
      label: who ? t("Brought in details for {mods} from {who}", { mods, who }) : t("Brought in details for {mods}", { mods }),
      undo: async () => { await otherManagers.undo(game, r.undo); onDone?.(); },
      redo: async () => { await otherManagers.import(game); onDone?.(); },
    }, view);
  } catch (e) { toast(errorText(e), true); }
}

/** Reload after another screen changed things (a rescan). */
export function reloadOwned(game: GameId) { void load(game, true); }
