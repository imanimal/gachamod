// Live switching state for Settings > In game and the mod drawer: one store per game, reloaded when the library
// changes, and the actions with their Undo. Owner: INGAME area.
import { useEffect, useSyncExternalStore } from "react";
import { dev, errorText, games, library, live, settings, type GameId, type LiveChange, type LiveGroup, type LiveInfo, type MenuSettings } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tb, tn } from "../../lib/i18n";
import { allGames, emitApp, onApp } from "../../lib/store";
import { toast } from "../../ui/toast";
import { flips, onPublish, orGone } from "../library/data";
import { sayF10Note } from "../../lib/elevation";
import { runningNow } from "../../lib/running";
import { held } from "../../lib/tauri";
import { heldOf, modifierOf, tokenOf } from "../modtools/keyNames";
import { askTesterRisks } from "./TesterConfirm";
import { reloadAfterChangePref } from "../../lib/prefs";
import { CAN_TEST, onTesting, testingOn, useTesting } from "../../lib/testing";

const infos = new Map<GameId, LiveInfo | null>();
/** Why the game's live info couldn't be read, for the panel's "Try again". */
const errors = new Map<GameId, string>();
const subs = new Set<() => void>();
const ping = () => subs.forEach((f) => f());

/** How often each game's live info was asked for, and which of those is on screen. */
const asks = new Map<GameId, { last: number; shown: number }>();

export async function reloadLive(game: GameId) {
  const ask = asks.get(game) ?? { last: 0, shown: 0 }, mine = ++ask.last;
  asks.set(game, ask);
  // an answer that comes after a later question's is older than what shows
  const old = () => mine < ask.shown || !(ask.shown = mine);
  try { const info = await live.info(game); if (old()) return; infos.set(game, info); errors.delete(game); } catch (e) { if (old()) return; errors.set(game, errorText(e)); infos.set(game, infos.get(game) ?? { groups: [], ready: [], running: false, menu: { style: "window", key: "F7", pad: true, binds: {} }, blocked: false, all: false, allowed: false, checked: false }); }
  ping();
}

// ── tester options (live.rs TESTER): the menu the game draws, in the games that do not have it already ──

/** Set only after the player confirmed the risks (TesterConfirm). The older "ui.tester" isn't read any more. */
const TESTER = "ui.testerOk";
let tester: boolean | null = null;
let testerAsked = false;
const testerSubs = new Set<() => void>();

function askTester() {
  if (testerAsked) return;
  testerAsked = true;
  settings.get(TESTER).then((v) => { tester = v === "1"; testerSubs.forEach((f) => f()); }).catch(() => { testerAsked = false; });
}

/** Whether tester options are on, shared by every place that shows the switch (Settings, Test the in-game menu). */
export function useTester(): boolean {
  useEffect(askTester, []);
  return useSyncExternalStore((f) => { testerSubs.add(f); return () => { testerSubs.delete(f); }; }, () => tester ?? false);
}

/** Turn tester options on (after the player confirms the risks) or off. Every game's live info is read again, since
 *  what it allows changes. True when they're on afterwards. */
export async function setTester(on: boolean): Promise<boolean> {
  if (on && !(await askTesterRisks())) return false;
  try {
    await settings.set(TESTER, on ? "1" : "0");
    tester = on;
    testerSubs.forEach((f) => f());
    await Promise.all([...infos.keys()].map((g) => reloadLive(g)));
    return on;
  } catch (e) { toast(errorText(e), true); return !!tester; }
}

/** The game's live info as it was read last. */
export const liveNow = (game: GameId): LiveInfo | null => infos.get(game) ?? null;

/** Whether the game's live info has loaded. */
export const liveReady = (game: GameId): boolean => !!infos.get(game);

let wired = false;
function wire() {
  if (wired) return;
  wired = true;
  // a mod turned on or off (a live skin turned on is a pick), renamed, removed: names and states in the groups follow
  let timer = 0;
  const later = (game: GameId) => {
    if (!infos.has(game)) return;
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void reloadLive(game), 500);
  };
  onApp((e) => { if (e.type === "library-refresh") later(e.game); });
  // the game saved its values (a pick it took at a reload clears "Next reload"), or it started or closed
  held(library.onChanged((p) => later(p.game)));
  held(games.onState((p) => later(p.game)));
  held(games.onNow((p) => later(p.game)));
  // a pick the game didn't take waits for a reload
  held(dev.onReloadWaiting((p) => later(p.game)));
  onPublish((game) => later(game));
  // hidden testing tools take the tester options with them
  if (CAN_TEST) onTesting(() => { for (const g of infos.keys()) void reloadLive(g); });
}

const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
const load = (game: GameId) => { if (!infos.has(game)) { infos.set(game, null); void reloadLive(game); } };

/** The game's live groups, or null while loading. */
export function useLive(game: GameId): LiveInfo | null {
  wire();
  const v = useSyncExternalStore(subscribe, () => infos.get(game) ?? null);
  useEffect(() => load(game), [game]);
  return v;
}

/** Why the game's live info couldn't be read the last time, or null. */
export function useLiveError(game: GameId): string | null {
  wire();
  return useSyncExternalStore(subscribe, () => errors.get(game) ?? null);
}

/** Whether "Test the in-game menu" is offered for the game: only with tester options on, and only while the game's
 *  in-game menu isn't confirmed (LiveInfo.checked, live.rs `drawn_menu_open`). Confirmed games never show it. */
export function useMenuTestShown(game: GameId): boolean {
  const on = useTester(), testing = useTesting();
  const info = useLive(game);
  const failed = useLiveError(game);
  return on && testing && !!info && !failed && !info.checked;
}

/** The same outside React, for the global search: it starts reading what isn't known yet and says no until then. */
export function menuTestShown(game: GameId | undefined): boolean {
  if (!game || !testingOn()) return false;
  askTester();
  load(game);
  const info = infos.get(game);
  return !!tester && !!info && !errors.has(game) && !info.checked;
}

/** The same outside React: null when it isn't a live skin or the game's groups haven't loaded. */
export const liveCharacterOf = (game: GameId, modId: string): string | null =>
  infos.get(game)?.groups.find((g) => g.mods.some((m) => m.modId === modId))?.character ?? null;

/** Where a live skin switches in game (its group and its number there), or null: for an Undo that puts it back. */
export function livePlaceOf(game: GameId, modId: string): [number, number] | null {
  for (const g of infos.get(game)?.groups ?? []) {
    const m = g.mods.find((x) => x.modId === modId);
    if (m) return [g.group, m.slot];
  }
  return null;
}

/** A game that runs without its mods waits for no reload. */
const isBare = (game: GameId) => !!runningNow(game)?.without;
/** The mod is off here, but the running game still draws it until it reloads its mods (LiveInfo.stillOn). */
export function useStillOn(game: GameId, modId: string): boolean {
  wire();
  return useSyncExternalStore(subscribe, () => !isBare(game) && !!infos.get(game)?.stillOn?.includes(modId));
}

/** The live skin is the one its character shows next, but the running game gets it only at its next reload. */
export function useLiveWaiting(game: GameId, modId: string): boolean {
  wire();
  return useSyncExternalStore(subscribe, () => !isBare(game) && !!infos.get(game)?.groups.some((g) => g.waiting && g.mods.some((m) => m.modId === modId && m.slot === g.active)));
}

/** For a live skin that isn't showing: the name of the skin its character shows instead, or null. */
export function liveShownInstead(game: GameId, modId: string): string | null {
  const g = infos.get(game)?.groups.find((x) => x.mods.some((m) => m.modId === modId));
  if (!g || g.active === 0 || g.mods.some((m) => m.modId === modId && m.slot === g.active)) return null;
  return g.mods.find((m) => m.slot === g.active)?.name ?? null;
}

/** The character whose live skins a mod switches with, or null (for its card's tag). */
export function useLiveCharacter(game: GameId, modId: string): string | null {
  wire();
  const v = useSyncExternalStore(subscribe, () => infos.get(game)?.groups.find((g) => g.mods.some((m) => m.modId === modId))?.character ?? null);
  useEffect(() => load(game), [game]);
  return v;
}

const after = (game: GameId) => { emitApp({ type: "library-refresh", game }); void reloadLive(game); };

function skippedNote(c: LiveChange) {
  const s = c.skipped[0];
  if (!s) return;
  const p = { name: s.name, reason: tb(s.reason) };
  toast(c.skipped.length > 1 ? tn(c.skipped.length - 1, "{name} can't be switched in game: {reason} (and {n} more)", "{name} can't be switched in game: {reason} (and {n} more)", p)
    : t("{name} can't be switched in game: {reason}", p), true);
}

/** Two mods that were on changed the same parts: the page shows one of them now. */
function replacedNote(c: LiveChange) {
  const r = c.replaced?.[0];
  if (!r) return;
  toast(c.replaced!.length > 1 ? tn(c.replaced!.length - 1, "{name} is off now. {by} changes the same parts, and only one of them can show (and {n} more)", "{name} is off now. {by} changes the same parts, and only one of them can show (and {n} more)", r)
    : t("{name} is off now. {by} changes the same parts, and only one of them can show", r));
}

/** The toast after mods joined live switching: how many, not which. */
const madeLive = (game: GameId, n: number) => runs(game)
  ? tn(n, "Made {n} mod switch in game. It starts after the game reloads once", "Made {n} mods switch in game. It starts after the game reloads once")
  : tn(n, "Made {n} mod switch in game", "Made {n} mods switch in game");
/** Whether the game runs now: only then is there a reload to wait for. */
const runs = (game: GameId) => !!allGames().find((g) => g.id === game)?.running;

/** The Undo and Redo of a change to what switches in game: each mod is on, off and in its place again (`flips`). */
function liveFlips(game: GameId, c: LiveChange) {
  const { undo, redo } = flips(game, c);
  return { undo: () => undo().then(() => after(game)), redo: () => redo().then(() => after(game)) };
}

/** Make mods live (normally all of one character's). One Undo step takes them out again. */
export async function makeLive(game: GameId, ids: string[], who: string) {
  try {
    const c = await live.add(game, ids);
    after(game);
    skippedNote(c);
    replacedNote(c);
    if (!c.changed.length) return;
    record({
      label: runs(game) ? t("Made {name} switch in game. It starts after the game reloads once", { name: who }) : t("Made {name} switch in game", { name: who }),
      brief: madeLive(game, c.changed.length),
      ...liveFlips(game, c),
    });
  } catch (e) { toast(errorText(e), true); }
}

/** Stop switching mods live. The one showing stays on. */
export async function stopLive(game: GameId, ids: string[], who: string) {
  try {
    const c = await live.remove(game, ids);
    after(game);
    if (!c.changed.length) return;
    record({
      label: t("Stopped switching {name} in game", { name: who }),
      brief: tn(c.changed.length, "Stopped switching {n} mod in game", "Stopped switching {n} mods in game"),
      ...liveFlips(game, c),
    });
  } catch (e) { toast(errorText(e), true); }
}

/** The panel's one switch. On: every mod that has a character switches in game, and new ones join by themselves.
 *  Off: every character stops switching and keeps the skin it shows. Undo flips it back, and leaves the mods that
 *  switched or didn't before as they were. */
export async function setAll(game: GameId, on: boolean) {
  try {
    const c = await live.setAll(game, on);
    after(game);
    skippedNote(c);
    replacedNote(c);
    record({
      label: on ? (runs(game) ? t("Turned on switching skins in game. It starts after the game reloads once") : t("Turned on switching skins in game"))
        : t("Turned off switching skins in game. Each character keeps the skin it showed"),
      ...liveFlips(game, c),
    }, true);
  } catch (e) { toast(errorText(e), true); }
}

/** Change how the skin menu opens while playing. Undo puts the old way back. `label`: what the Undo step says, when
 *  the caller knows better (which key changed). `say`: toast it with Undo, for a change whose control goes away (a
 *  key taken off); the switches, choices and key fields show the new state themselves. */
export async function setMenu(game: GameId, before: MenuSettings, menu: MenuSettings, label?: string, say = false) {
  try {
    await live.setMenu(game, menu);
    await reloadLive(game);
    record({
      label: label ?? (JSON.stringify(before.binds) !== JSON.stringify(menu.binds) ? t("Changed the in-game menu's keys")
        : menu.style === "window" ? t("Set the in-game menu to open over the game with {key}", { key: menu.key })
        : t("Set the in-game menu to be drawn by the game with {key}", { key: menu.key })),
      undo: async () => { await live.setMenu(game, before); await reloadLive(game); },
      redo: async () => { await live.setMenu(game, menu); await reloadLive(game); },
    }, !say);
  } catch (e) { toast(errorText(e), true); }
}

/** Changes waiting to save, per game: each one starts from the one before it, not from what the panel showed when it
 *  was made, so two quick changes both stay. */
const menuQueue = new Map<GameId, { last: MenuSettings; chain: Promise<void> }>();

/** Change part of the menu's settings, after any change still saving. `patch` can read the settings it applies to.
 *  `label` and `say` as in setMenu. */
export function patchMenu(game: GameId, menu: MenuSettings, patch: Partial<MenuSettings> | ((m: MenuSettings) => Partial<MenuSettings>), label?: string, say = false): Promise<void> {
  const q = menuQueue.get(game);
  const before = q?.last ?? menu;
  const next = { ...before, ...(typeof patch === "function" ? patch(before) : patch) };
  const chain = (q?.chain ?? Promise.resolve()).then(() => setMenu(game, before, next, label, say));
  const entry = { last: next, chain };
  menuQueue.set(game, entry);
  void chain.finally(() => { if (menuQueue.get(game) === entry) menuQueue.delete(game); });
  return chain;
}

// ── the menu's own keys in the menu over the game ──

/** Arrow keys and Enter keep what they do in a window; a key bound to them needs no help. */
const WINDOW_KEYS = new Set(["VK_UP", "VK_DOWN", "VK_LEFT", "VK_RIGHT", "VK_RETURN"]);

/** What a key press does in the skin menu by the keys the player picked (`MenuSettings.binds`): "up", "down", "show",
 *  "back", "keys" or "close". Null for a key that isn't bound, a modifier by itself, and the arrow keys and Enter. */
export function boundAction(e: KeyboardEvent, binds: Record<string, string[]> | undefined): string | null {
  if (!binds || modifierOf(e)) return null;
  const key = tokenOf(e);
  if (!key) return null;
  const pressed = [...heldOf(e), key].join(" ");
  if (WINDOW_KEYS.has(pressed)) return null;
  return ["up", "down", "show", "back", "keys", "close"].find((a) => binds[a]?.includes(pressed)) ?? null;
}

// ── skins not shown in game yet ──
// The first time a newly installed skin shows, the game can draw the character wrong until it leaves the screen and
// comes back (switch to another character and back). The menu marks those skins and says so. Kept in this computer's
// browser storage; the first time it's read, every live skin counts as shown, so only skins that join later are new.

const seenKey = (game: GameId) => `ingame.seen.${game}`;
const liveIds = (info: LiveInfo) => info.groups.flatMap((g) => g.mods.map((m) => m.modId));
function seen(game: GameId, info: LiveInfo): Set<string> {
  try {
    const raw = localStorage.getItem(seenKey(game));
    if (raw) return new Set((JSON.parse(raw) as unknown[]).filter((x): x is string => typeof x === "string"));
    const all = liveIds(info);
    localStorage.setItem(seenKey(game), JSON.stringify(all));
    return new Set(all);
  } catch { return new Set(liveIds(info)); }
}

/** A live skin that hasn't been shown in game since it was installed (the one showing now never counts). */
export function isNewSkin(game: GameId, info: LiveInfo, g: LiveGroup, modId: string): boolean {
  if (g.mods.some((m) => m.modId === modId && m.slot === g.active)) return false;
  return !seen(game, info).has(modId);
}

/** Note a skin as shown in game. */
export function markShown(game: GameId, modId: string) {
  try {
    const raw = localStorage.getItem(seenKey(game));
    const list = raw ? (JSON.parse(raw) as string[]) : [];
    if (!list.includes(modId)) localStorage.setItem(seenKey(game), JSON.stringify([...list, modId]));
  } catch { /* it just reads as new again */ }
}

/** What to do when a new skin looks wrong. */
export const newSkinTip = (character: string) =>
  t("The first time a new skin shows, {character} can look wrong. Switch to another character and back to fix it.", { character });

const nameOf = (g: LiveGroup, slot: number) => g.mods.find((m) => m.slot === slot)?.name ?? t("that mod");

/** Show a group's slot (0: none). Sent to the game when it runs. Undo picks the one before. `say`: toast it with Undo,
 *  for a pick made where the group's other skins aren't on screen (a mod's details); Settings > In game shows every chip. */
export async function pickLive(game: GameId, g: LiveGroup, slot: number, say = false) {
  const before = g.active;
  const put = async (s: number) => {
    const p = await live.pick(game, g.group, s);
    // the library shows the picked skin as on and the others as off
    after(game);
    return p;
  };
  const info = infos.get(game);
  const picked = g.mods.find((m) => m.slot === slot);
  const fresh = !!info && !!picked && isNewSkin(game, info, g, picked.modId);
  try {
    // also the one the app thinks shows: the game may show another, picked in its own menu
    const p = await put(slot);
    // the backend's note names the character ("Ellen Joe's skin changes ..."); toasts say "The skin"
    const raw = p.note?.replace(`${g.character}'s skin`, "The skin") ?? null;
    const f10 = sayF10Note(raw);
    if (p.send && picked) markShown(game, picked.modId);
    if (before === slot) { if (raw && !f10) toast(raw); return; }
    const what = slot === 0 ? t("none of {character}'s live skins", { character: g.character }) : nameOf(g, slot);
    // a pick made in gachamod's window waits for the game to be in front again, unless "Reload the game after each
    // change" brings it forward now
    const now = reloadAfterChangePref.get();
    const label = p.reload ? t("Turned on {what}. It shows after the game reloads", { what })
      : p.send && !now ? t("Picked {what}. It switches when you go back to the game", { what })
      : p.send ? (fresh ? t("Switched to {what} in game. If {character} looks wrong, switch to another character and back", { what, character: g.character })
        : t("Switched to {what} in game", { what }))
      : t("Picked {what} for the next start", { what });
    // the picked chip shows the pick: a toast only for what shows nowhere else, the game's note or what to expect in the
    // running game
    const note = raw && !f10 ? tb(raw) : null;
    const tip = !p.send ? null : p.reload ? t("Turned on the skin. It shows after the game reloads")
      : fresh && now ? t("Switched the skin in game. If the character looks wrong, switch to another character and back") : null;
    const said = say ? (!p.send ? t("Picked the skin for the next start") : now ? t("Switched the skin in game")
      : t("Picked the skin. It switches when you go back to the game")) : null;
    // with a note the pick hasn't reached the game yet: the toast says what was done, then the note
    const lead = tip ?? said ?? t("Picked the skin");
    record({
      label: note ? t("{label}. {note}", { label, note }) : label,
      brief: note ? t("{label}. {note}", { label: lead, note }) : tip ?? said ?? undefined,
      undo: () => put(before).catch((e: unknown) => { throw orGone(e); }), redo: () => put(slot),
    }, !note && !tip && !said);
  } catch (e) { toast(errorText(e), true); }
}
