// Right after a new mod installs (not an update): with "Turn on new mods" (default), it turns on, and its character's
// other skin goes off unless "<game>.oneSkin" keeps both. One toast says what happened. For a game's first mod it says how
// to see it, with Play on it. It asks nothing: with switching skins in game on, a new skin joins its
// character by itself, and with it off the player chose that. Installs that finish close together share one toast that
// counts up ("Installed 7 of 12 mods"). A mod installed by a drop (a Browse mod dragged onto a character, an outfit tab
// or a profile) says it in the drop's own toast instead (drops.ts takeInstallNote), so a drop gives one toast with
// Undo. Owner: LIBRARY area.
import { errorText, library, queue, settings, type GameId, type ModEntry, type ToastEvent } from "../../lib/api";
import { takePickedOf } from "../../lib/gamebanana";
import { Gone, record, toastUndo } from "../../lib/history";
import { lackOf } from "../../lib/needs";
import { currentGame, currentRoute, goIn } from "../../lib/store";
import { showDownloads, viewMod } from "../../lib/toastGo";
import { place, type Place } from "../../lib/where";
import { dismissToast, retoast, toast, type ToastAction } from "../../ui/toast";
import { installLatest, wantFiles } from "../browse/actions";
import { gbModOfRoute, openGbMod } from "../browse/state";
import { firstPage } from "../first/state";
import { canPlay, doingNow, press } from "../home/PlayButton";
import { nextStep } from "../downloads/nextStep";
import { enableNewPref } from "../settings/automatic";
import { liveCharacterOf } from "../ingame/data";
import { flips, publish, putStates, takeAwaited } from "./data";
import { overlapping } from "./overlap";
import { MOD_CARD, problemsRoute } from "./problemsPlace";
import { fixMods } from "../../lib/fixes";
import { leftIn } from "../fixes/left";
import { stillNeeds } from "../../lib/reload";
import { stops, t, tb, tn } from "../../lib/i18n";

/** Two installs this close together share a toast. */
const BURST_MS = 10000;

/** What a game's first mod says once it is on, with the sidebar's Play: how to see it. Null when Play can't start the game now. */
function firstMod(game: GameId, mod: ModEntry): { text: string; play: ToastAction } | null {
  const g = currentGame();
  if (g?.id !== game || lackOf(g) || !canPlay(g) || doingNow(g) !== "play") return null;
  return {
    text: mod.character ? t("Installed {mod} and turned it on. Press Play, then switch to {character} in the game to see it", { mod: mod.name, character: mod.character })
      : t("Installed {mod} and turned it on. Press Play to see it", { mod: mod.name }),
    play: { label: t("Play"), run: () => press(g, "play") },
  };
}

// ── installs made by a drop: their words go into the drop's toast ──
// The drop's action runs once the install is done, and the queue's word that it is done can come a moment before or
// after. Before: the install's toast shows and the drop takes it back. After: the drop waits a moment for the words,
// and the install's toast never shows.
/** GameBanana mods a drop is installing (gbDrop.ts can say so as the download starts), and installed mods the drop
 *  has run for already. */
const dropping = new Set<number>();
const dropped = new Set<string>();
/** What each install made by a drop would have said, and its toast if it showed. */
const notes = new Map<string, { text: string; toast: number | null }>();

/** A drop is installing this GameBanana mod: its install says nothing by itself. */
export function quietInstall(gbModId: number) {
  dropping.add(gbModId);
  window.setTimeout(() => dropping.delete(gbModId), 30 * 60_000);
}

/** Installed mods a drop found here already or updated: no install is about to say anything about them. */
const nothingNew = new Set<string>();
/** A drop installed nothing new for these mods, so its takeInstallNote doesn't wait for words that never come. */
export function noInstallNote(modIds: string[]) { for (const id of modIds) nothingNew.add(id); }

/** Drops waiting for what installing a mod says, by installed mod id. */
const waiting = new Map<string, (text: string) => void>();

/** For a drop's toast: what installing these mods said ("Installed the mod. It's on"), its toast taken away. When the
 *  install hasn't said it yet, waits up to `wait` ms for it; null when it doesn't come, and then it never shows. */
export function takeInstallNote(modIds: string[], wait = 0): Promise<string | null> {
  if (modIds.filter((id) => nothingNew.delete(id)).length === modIds.length) return Promise.resolve(null);
  for (const id of modIds) {
    const n = notes.get(id);
    if (!n) continue;
    notes.delete(id);
    if (n.toast !== null) dismissToast(n.toast);
    if (single?.id === n.toast) single = null;
    return Promise.resolve(n.text);
  }
  // nobody said a drop was installing it: the install's own toast, while it is the newest and says only this mod
  if (single?.mod && modIds.includes(single.mod) && Date.now() - single.at < BURST_MS) {
    const s = single;
    single = null;
    dismissToast(s.id);
    return Promise.resolve(s.text);
  }
  const giveUp = () => { for (const id of modIds) { waiting.delete(id); dropped.add(id); window.setTimeout(() => dropped.delete(id), 60_000); } };
  if (!wait) { giveUp(); return Promise.resolve(null); }
  return new Promise((done) => {
    const timer = window.setTimeout(() => { giveUp(); done(null); }, wait);
    const said = (text: string) => { window.clearTimeout(timer); for (const id of modIds) waiting.delete(id); done(text); };
    for (const id of modIds) waiting.set(id, said);
  });
}

/** Another file is in the place of the one a mod had: an update, or one the player picked. Undo lets the two change places again, with the
 *  files, the state and the options each had. */
export async function sayNowUsing(rawText: string, { game, modId, page }: { game: GameId; modId: string; page?: number | null }, replaced: NonNullable<ToastEvent["replaced"]>) {
  let other = replaced.trash;
  const swap = async () => {
    if (!(await library.trash(game)).some((x) => x.id === other)) throw new Gone(t("The other file isn't in the trash any more"));
    publish(game, await library.trashRestore(other));
    other = (await library.trash(game)).find((x) => x.modId === modId && x.reason === "replaced")?.id ?? 0;
  };
  const name = replaced.how === "swap" ? "" : (await library.list(game)).find((m) => m.id === modId)?.name ?? replaced.file;
  const label = replaced.how === "swap" ? t("Switched to {file}", { file: replaced.file }) : replaced.how === "again" ? t("Downloaded {name} again", { name }) : t("Updated {name}", { name });
  const e = record({ label, undo: swap, redo: swap }, true);
  const needs = await stillNeeds(game), text = tb(rawText);
  toastUndo(e, needs ? needs.say(text) : text, needs?.act ?? viewMod(game, modId, page));
}

// ── one toast for a run of installs ──
/** `off`: the skins that went off for it. `old`: made for an older game version, and still broken. `lacks`: another mod, or something else
 *  that a button on its message gets. */
type Result = { on: boolean; prefOff: boolean; off: string[]; old?: boolean; lacks?: boolean };
let single: ({ id: number; at: number; mod?: string; text: string } & Result) | null = null;
let burst: { id: number; n: number; mods: Set<string>; on: number; prefOff: number; off: Set<string>; old: Set<string>; lacks: Set<string> } | null = null;

/** The words and buttons of the shared toast: with a running game that hasn't loaded them, how they get in. */
async function sayBurst(b: NonNullable<typeof burst>, game: GameId): Promise<boolean> {
  const [text, needs] = await Promise.all([burstText(b), b.on ? stillNeeds(game, true) : null]);
  const [first, second] = [seeIn(game, new Set([...b.old, ...b.lacks])), needs?.act, showDownloads()].filter((x) => !!x);
  return retoast(b.id, needs ? needs.say(text) : text, first, false, second ?? null, undefined, needs?.tick);
}

/** What some mods of a run still need is on their cards in Problems. One that only its page asks for has no card there: the page shows it. */
function seeIn(game: GameId, mods: Set<string>): ToastAction | undefined {
  const [one] = mods;
  if (!one) return undefined;
  if (mods.size > 1) return { label: t("See them"), run: () => goIn(game, problemsRoute()) };
  return { label: t("See it"), run: async () => {
    const page = leftIn(game, one) ? undefined : (await library.list(game)).find((m) => m.id === one)?.source?.modId;
    goIn(game, page ? { view: "browse", modId: page } : { view: "library", tab: "problems", section: MOD_CARD + one });
  } };
}

async function burstText(b: NonNullable<typeof burst>): Promise<string> {
  const s = (await queue.get().catch(() => null))?.summary;
  const left = s ? s.running + s.waiting : 0;
  const p = { n: b.n, total: b.n + left, on: b.on };
  // one of these went off again for a later one of its character
  const own = [...b.off].filter((id) => b.mods.has(id)).length, others = b.off.size - own;
  let text = own ? (left ? t("Installed {n} of {total} mods. A character wears one skin, so the newest of each is on", p)
      : tn(b.n, "Installed {n} mod. A character wears one skin, so the newest of each is on", "Installed {n} mods. A character wears one skin, so the newest of each is on"))
    : b.on === b.n
    ? (left ? t("Installed {n} of {total} mods and turned them on", p) : tn(b.n, "Installed {n} mod and turned it on", "Installed {n} mods and turned them on"))
    : b.on
      ? (left ? t("Installed {n} of {total} mods, {on} turned on", p) : t("Installed {n} mods, {on} turned on", p))
      : (left ? t("Installed {n} of {total} mods", p) : tn(b.n, "Installed {n} mod", "Installed {n} mods"));
  if (b.on !== b.n && !b.on && b.prefOff === b.n) text = t("{text}. Turn them on in Mods", { text });
  if (others) text = tn(others, "{text}. {n} other skin went off", "{text}. {n} other skins went off", { text });
  if (b.lacks.size) text = tn(b.lacks.size, "{text}. {n} needs something else", "{text}. {n} need something else", { text });
  if (b.old.size) text = tn(b.old.size, "{text}. {n} is for an older game version and can look broken", "{text}. {n} are for an older game version and can look broken", { text });
  return text;
}

/** "Other files", which opens the mod's page at them, when gachamod picked the one that went in. Not on that page: it shows them. */
function ofFiles(mod: ModEntry | undefined): Place | undefined {
  const page = mod?.source?.modId, n = page ? takePickedOf(page) : null;
  if (!page || !n || gbModOfRoute(currentRoute()) === page) return undefined;
  return place(t("Other files"), () => { wantFiles(); openGbMod(page); }, t("See the other files on the mod's page"));
}

/** Say one install finished: on its own toast, or counted into the toast of the installs just before it. An install
 *  a drop made (`drop`) gets its own toast, which the drop takes back, or none when the drop came first. */
async function say(game: GameId, text: string, open: ToastAction | undefined, r: Result, mod: ModEntry | undefined, drop: boolean, second?: ToastAction) {
  const files = ofFiles(mod), needs = r.on ? await stillNeeds(game) : null, act = needs?.act ?? open, more = needs?.act ? open : second;
  if (needs) text = needs.say(text);
  const waiter = mod && waiting.get(mod.id);
  if (waiter) { waiter(text); return; }
  if (mod && (drop || dropped.has(mod.id))) {
    if (dropped.delete(mod.id)) return;
    notes.set(mod.id, { text, toast: toast(text, false, act, more, { tick: needs?.tick }) });
    window.setTimeout(() => notes.delete(mod.id), 60_000);
    return;
  }
  const now = Date.now();
  if (burst) {
    const b = burst;
    b.n++; b.on += +r.on; b.prefOff += +r.prefOff;
    if (mod) { b.mods.add(mod.id); if (r.old) b.old.add(mod.id); if (r.lacks) b.lacks.add(mod.id); }
    for (const id of r.off) b.off.add(id);
    if (await sayBurst(b, game)) return;
    if (burst === b) burst = null;
  } else if (single && now - single.at < BURST_MS) {
    const s = single;
    single = null;
    const which = (what: "old" | "lacks") => new Set([s[what] && s.mod, r[what] && mod?.id].filter((x): x is string => !!x));
    const b = { id: s.id, n: 2, mods: new Set([s.mod, mod?.id].filter((x) => x !== undefined)), on: +s.on + +r.on, prefOff: +s.prefOff + +r.prefOff, off: new Set([...s.off, ...r.off]), old: which("old"), lacks: which("lacks") };
    burst = b;
    if (await sayBurst(b, game)) return;
    if (burst === b) burst = null;
  }
  single = { id: toast(files ? stops([text], true) : text, false, act, more, { place: files, tick: needs?.tick }), at: now, mod: mod?.id, text, ...r };
}

/** One mod, a bundle of mods, or variants of one mod (only one of them belongs on). */
type Kind = "one" | "mods" | "variants";

/** An install note that names the mod, said without the name, or null for the others. */
function plainNote(note: string): string | null {
  const n = note.replace(/\.$/, "");
  if (/^.+ came back with the settings$/.test(n)) return t("The mod's settings came back");
  const parts = /^Turned off (\d+) parts? of .+ that change the same things as another part$/.exec(n);
  if (parts) return tn(Number(parts[1]), "Turned off {n} part that changes the same things as another part", "Turned off {n} parts that change the same things as another part");
  if (n === "Switch parts in the mod's details") return t("Switch parts in the mod's details");
  if (/^Toggles of .+ work only while the character is on screen$/.test(n)) return t("The mod's toggles work only while the character is on screen");
  return null;
}

/** The notes after "Installed X": the ones that name the mod said without it, the rest (errors) as they are. */
function plainNotes(tail: string): string[] {
  const out: string[] = [];
  let rest: string[] = [];
  // a run of other notes goes to tb() whole, so a message of several sentences still finds its translation
  const flush = () => { if (rest.length) out.push(tb(rest.join(". "))); rest = []; };
  for (const piece of tail.split(". ")) {
    const said = plainNote(piece);
    if (said === null) { rest.push(piece); continue; }
    flush();
    out.push(said);
  }
  flush();
  // several mods can each have the same to say
  const back = t("The mod's settings came back"), many = out.filter((n) => n === back).length > 1;
  return [...new Set(out)].map((n) => (many && n === back ? t("The mods' settings came back") : n));
}

/** The backend's "Installed X for Y. Notes" in the user's language, without the names toasts never list: "Installed
 *  the mod", or "Installed 3 mods" for a bundle or several variants, and the notes. */
function plainText(raw: string): { lead: string; kind: Kind; notes: string[] } {
  const dot = raw.indexOf(". ");
  const head = dot < 0 ? raw : raw.slice(0, dot), tail = dot < 0 ? "" : raw.slice(dot + 2);
  const m = /^Installed (\d+) (variants|mods) /.exec(head);
  const n = m ? Number(m[1]) : 1;
  const kind: Kind = !m ? "one" : m[2] === "variants" ? "variants" : "mods";
  const lead = kind === "one" ? t("Installed the mod") : kind === "variants" ? tn(n, "Installed {n} variant", "Installed {n} variants") : tn(n, "Installed {n} mod", "Installed {n} mods");
  return { lead, kind, notes: tail ? plainNotes(tail) : [] };
}

/** "Installed the mod. Turn it on in Mods": them for a bundle, one for variants. */
const turnOnText = (text: string, kind: Kind) => kind === "mods" ? t("{text}. Turn them on in Mods", { text })
  : kind === "variants" ? t("{text}. Turn one on in Mods", { text }) : t("{text}. Turn it on in Mods", { text });

/** The one way an install toast says the mod is on and what went off for it. With several installed, the first one
 *  is turned on. */
const onText = (text: string, off: ModEntry[], several = false) => several
  ? (!off.length ? t("{text}. The first one is on", { text })
    : tn(off.length, "{text}. The first one is on, and {n} other skin went off", "{text}. The first one is on, and {n} other skins went off", { text }))
  : (!off.length ? t("{text} and turned it on", { text })
    : tn(off.length, "{text} and turned it on. {n} other skin went off", "{text} and turned it on. {n} other skins went off", { text }));

/** What gacha-core fixes.rs `at_install` says about a mod that is still broken. */
const OLD = /Made for an older game version/;
/** The toast's button when the mod came in broken and there is a fix nobody checked: it is tried right there. */
export const installAction = (rawText: string, game: GameId, modIds: string[]): ToastAction | undefined =>
  /until you try the fix/.test(rawText) ? { label: t("Try the fix"), run: () => void fixMods(game, modIds, modIds.length === 1) } : undefined;

/** What the mod still needs (install.rs `next`, from its row in the queue), as the button that gets it. */
async function stepOf(game: GameId, modIds: string[]): Promise<ToastAction | undefined> {
  const row = (await queue.get().catch(() => null))?.items.find((i) => i.state === "done" && i.modIds.includes(modIds[0] ?? ""));
  const next = row?.next;
  // this one is in already, so the other one is just a download
  if (next?.do === "getMod") return { label: t("Get that mod"), run: () => installLatest(game, next.id) };
  const step = row && nextStep(row.id, game, next, true);
  return step ? { label: step.label, run: () => void step.run() } : undefined;
}

/** New mods this window turns on, by their first mod, for what waits until that is done (downloads/landing.ts). */
const turning = new Map<string, { over: Promise<void>; end: () => void }>();
function turn(id: string) {
  const was = turning.get(id);
  if (was) return was;
  let end = () => {};
  const now = { over: new Promise<void>((done) => { end = done; }), end: () => end() };
  turning.set(id, now);
  return now;
}
/** Once `afterInstall` is done with this mod, also when it hasn't begun yet. */
export const turnedOn = (id: string): Promise<void> => turn(id).over;

/** `text` is the backend's "Installed X for Y". `modIds[0]` is the mod to turn on (the first of several variants).
 *  `asSent`: they came from a .gmod file, and only a profile or the player turns those on. `page`: the mod's on GameBanana. */
export async function afterInstall(rawText: string, game: GameId, modIds: string[], asSent = false, page?: number | null) {
  const id = modIds[0];
  try { await turnOnNew(rawText, game, modIds, asSent, page); }
  finally {
    if (id) { turn(id).end(); setTimeout(() => turning.delete(id), 2000); }
  }
}

async function turnOnNew(rawText: string, game: GameId, modIds: string[], asSent: boolean, page: number | null | undefined) {
  const old = OLD.test(rawText);
  const fix = installAction(rawText, game, modIds), view = modIds[0] ? viewMod(game, modIds[0], page) : undefined, open = modIds[0] ? fix ?? view : undefined;
  // a library that came along for a mod: it is on already, and by its name the player knows it from the mod's own message
  if (/^Got .+, which .+ needs/.test(rawText)) {
    const needs = await stillNeeds(game), said = tb(rawText);
    toast(needs ? needs.say(said) : said, false, needs?.act ?? view, needs?.act ? view : undefined, { tick: needs?.tick });
    return;
  }
  // the backend's text in the user's language, without names
  const { lead, kind, notes: rest } = plainText(rawText);
  let text = lead;
  const whole = (head: string) => (rest.length ? stops([head, ...rest]) : head);
  const several = kind !== "one";
  try {
    await enableNewPref.ready;
    const all = await library.list(game);
    const mod = all.find((m) => m.id === modIds[0]);
    const step = fix ? undefined : await stepOf(game, modIds);
    // made by a drop (quietInstall): said in the drop's toast
    const drop = !!mod?.source && dropping.delete(mod.source.modId);
    const forDrop = drop || (!!mod && (waiting.has(mod.id) || dropped.has(mod.id)));
    // one that still lacks something is named, with the button for it. In a run the shared message counts it
    if (((step && !forDrop) || mod?.library) && mod && !several) text = t("Installed {name}", { name: mod.name });
    const tell = (head: string, r: Result) => (!step || forDrop ? say(game, whole(head), open, r, mod, drop) : say(game, whole(head), step, { ...r, lacks: true }, mod, drop, view));
    // a removed mod that an Undo downloaded again: on or off as it was, and the character's other skins stay
    const was = await takeAwaited(modIds);
    if (was) {
      await putStates(game, was);
      await tell(was.mods.some((m) => m.on) ? onText(text, []) : text, { on: false, prefOff: false, off: [], old });
      return;
    }
    if (asSent) { await tell(mod?.enabled ? text : turnOnText(text, kind), { on: !!mod?.enabled, prefOff: !mod?.enabled, off: [], old }); return; }
    if ((!enableNewPref.get() && !mod?.enabled) || !modIds.length) { await tell(turnOnText(text, kind), { on: false, prefOff: true, off: [], old }); return; }
    if (!mod || mod.enabled) { await tell(text, { on: false, prefOff: false, off: [], old }); return; }
    const others = liveCharacterOf(game, mod.id) ? [] : overlapping(mod, all);
    const keepBoth = others.length > 0 && (await settings.get(`${game}.oneSkin`).catch(() => null)) === "0";
    const change = await library.setEnabled(game, [mod.id], true, others.length ? !keepBoth : undefined);
    publish(game, change);
    const off = change.changed.filter((m) => !m.enabled);
    record({
      label: !off.length ? t("Turned on {mod}", { mod: mod.name })
        : off.length === 1 ? t("Turned on {mod} and turned off {other}", { mod: mod.name, other: off[0]!.name })
        : tn(off.length, "Turned on {mod} and turned off {n} mod", "Turned on {mod} and turned off {n} mods", { mod: mod.name }),
      ...flips(game, change),
    }, true);

    // on the first start the mod's card says it's on
    if (firstPage() && !forDrop && !several && !off.length && !rest.length) return;
    // the first mod in the game, whole and alone in it
    const first = !step && !forDrop && !several && !rest.length && all.length === 1 ? firstMod(game, mod) : null;
    if (first) { await say(game, first.text, first.play, { on: true, prefOff: false, off: [] }, mod, drop, view); return; }
    await tell(onText(text, off, several), { on: true, prefOff: false, off: off.map((m) => m.id), old });
  } catch (e) {
    if (!enableNewPref.get()) toast(whole(turnOnText(text, kind)), false, open);
    else toast(whole(t("{text}, but it couldn't be turned on: {error}", { text, error: errorText(e) })), true, open);
  }
}
