// Right after a new mod installs (not an update): with "Turn on new mods" (default), it turns on, and its character's
// other skin goes off unless "<game>.oneSkin" keeps both. One toast says what happened. The first time, the toast
// offers to keep new mods off instead. It asks nothing else: with switching skins in game on, a new skin joins its
// character by itself, and with it off the player chose that. Installs that finish close together share one toast that
// counts up ("Installed 7 of 12 mods"). A mod installed by a drop (a Browse mod dragged onto a character, an outfit tab
// or a profile) says it in the drop's own toast instead (drops.ts takeInstallNote), so a drop gives one toast with
// Undo. Owner: LIBRARY area.
import { errorText, library, queue, settings, type GameId, type ModEntry, type ModStates } from "../../lib/api";
import { record } from "../../lib/history";
import { go } from "../../lib/store";
import { showDownloads, viewMod } from "../../lib/toastGo";
import { dismissToast, retoast, toast, type ToastAction } from "../../ui/toast";
import { enableNewPref } from "../settings/automatic";
import { liveCharacterOf } from "../ingame/data";
import { flips, publish, putStates, takeAwaited } from "./data";
import { overlapping } from "./overlap";
import { fixMods } from "../../lib/fixes";
import { stops, t, tb, tn } from "../../lib/i18n";

const ASKED_KEY = "mods.enableNew.asked";
/** Two installs this close together share a toast. */
const BURST_MS = 10000;

// ── the one-time "Keep new mods off" offer ──
// It shows once, newer toasts never push it out, and it counts as asked only once it has been used, dismissed or has
// timed out. While it shows, every mod turned on by itself joins it, so its button turns them all back off.
type Turned = { game: GameId; was: ModStates | undefined };
let asked: boolean | null = null;
let offer: { id: number; turned: Turned[] } | null = null;
const openOffer = () => offer;
async function wasAsked(): Promise<boolean> {
  if (asked === null) { const v = (await settings.get(ASKED_KEY).catch(() => null)) === "1"; asked ??= v; }
  return asked;
}
function showOffer(text: string, first: Turned) {
  const turned = [first];
  const id = toast(t("{text}. New mods turn on by themselves", { text }), false, {
    label: t("Keep new mods off"),
    run: async () => {
      dismissToast(id);
      await enableNewPref.set(false);
      // every game is tried even after one fails; a failure is shown instead of the "went back off" message
      let err: unknown = null;
      for (const tu of turned) await putStates(tu.game, tu.was).catch((e: unknown) => { err ??= e; });
      if (err) { toast(errorText(err), true); return; }
      toast(turned.length > 1 ? tn(turned.length, "New mods stay off until you turn them on. {n} mod went back off", "New mods stay off until you turn them on. {n} mods went back off") : t("New mods stay off until you turn them on"),
        false, { label: t("Open the setting"), run: () => go({ view: "settings", section: "set-enable-new" }) });
    },
  }, undefined, {
    keep: true,
    onEnd: () => { offer = null; asked = true; void settings.set(ASKED_KEY, "1").catch(() => {}); },
  });
  offer = { id, turned };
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

// ── one toast for a run of installs ──
/** `old`: made for an older game version, and still broken. */
type Result = { on: boolean; prefOff: boolean; off: number; old?: boolean };
let single: ({ id: number; at: number; mod?: string; text: string } & Result) | null = null;
let burst: { id: number; n: number; on: number; prefOff: number; off: number; old: number } | null = null;

async function burstText(b: NonNullable<typeof burst>): Promise<string> {
  const s = (await queue.get().catch(() => null))?.summary;
  const left = s ? s.running + s.waiting : 0;
  const p = { n: b.n, total: b.n + left, on: b.on };
  let text = b.on === b.n
    ? (left ? t("Installed {n} of {total} mods and turned them on", p) : tn(b.n, "Installed {n} mod and turned it on", "Installed {n} mods and turned them on"))
    : b.on
      ? (left ? t("Installed {n} of {total} mods, {on} turned on", p) : t("Installed {n} mods, {on} turned on", p))
      : (left ? t("Installed {n} of {total} mods", p) : tn(b.n, "Installed {n} mod", "Installed {n} mods"));
  if (b.on !== b.n && !b.on && b.prefOff === b.n) text = t("{text}. Turn them on in Mods", { text });
  if (b.off) text = tn(b.off, "{text}. {n} other skin went off", "{text}. {n} other skins went off", { text });
  if (b.old) text = tn(b.old, "{text}. {n} is for an older game version and can look broken", "{text}. {n} are for an older game version and can look broken", { text });
  return text;
}

/** Say one install finished: on its own toast, or counted into the toast of the installs just before it. An install
 *  a drop made (`drop`) gets its own toast, which the drop takes back, or none when the drop came first. */
async function say(text: string, open: ToastAction | undefined, r: Result, mod: ModEntry | undefined, drop: boolean) {
  const waiter = mod && waiting.get(mod.id);
  if (waiter) { waiter(text); return; }
  if (mod && (drop || dropped.has(mod.id))) {
    if (dropped.delete(mod.id)) return;
    notes.set(mod.id, { text, toast: toast(text, false, open) });
    window.setTimeout(() => notes.delete(mod.id), 60_000);
    return;
  }
  const now = Date.now();
  if (burst) {
    const b = burst;
    b.n++; b.on += +r.on; b.prefOff += +r.prefOff; b.off += r.off; b.old += +!!r.old;
    if (retoast(b.id, await burstText(b), showDownloads())) return;
    if (burst === b) burst = null;
  } else if (single && now - single.at < BURST_MS) {
    const s = single;
    single = null;
    const b = { id: s.id, n: 2, on: +s.on + +r.on, prefOff: +s.prefOff + +r.prefOff, off: s.off + r.off, old: +!!s.old + +!!r.old };
    burst = b;
    if (retoast(b.id, await burstText(b), showDownloads())) return;
    if (burst === b) burst = null;
  }
  single = { id: toast(text, false, open), at: now, mod: mod?.id, text, ...r };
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
  return out;
}

/** The backend's "Installed X for Y. Notes" in the user's language, without the names toasts never list: "Installed
 *  the mod. Notes", or "Installed 3 mods" for a bundle or several variants. */
function plainText(raw: string): { text: string; kind: Kind } {
  const dot = raw.indexOf(". ");
  const head = dot < 0 ? raw : raw.slice(0, dot), tail = dot < 0 ? "" : raw.slice(dot + 2);
  const m = /^Installed (\d+) (variants|mods) /.exec(head);
  const n = m ? Number(m[1]) : 1;
  const kind: Kind = !m ? "one" : m[2] === "variants" ? "variants" : "mods";
  const lead = kind === "one" ? t("Installed the mod") : kind === "variants" ? tn(n, "Installed {n} variant", "Installed {n} variants") : tn(n, "Installed {n} mod", "Installed {n} mods");
  return { text: tail ? stops([lead, ...plainNotes(tail)]) : lead, kind };
}

/** "Installed the mod. Turn it on in Mods": them for a bundle, one for variants. */
const turnOnText = (text: string, kind: Kind) => kind === "mods" ? t("{text}. Turn them on in Mods", { text })
  : kind === "variants" ? t("{text}. Turn one on in Mods", { text }) : t("{text}. Turn it on in Mods", { text });

/** The one way an install toast says the mod is on and what went off for it. With several installed, the first one
 *  is turned on. */
const onText = (text: string, off: ModEntry[], several = false) => several
  ? (!off.length ? t("{text}. The first one is on", { text })
    : tn(off.length, "{text}. The first one is on, and {n} other skin went off", "{text}. The first one is on, and {n} other skins went off", { text }))
  : (!off.length ? t("{text}. It's on", { text })
    : tn(off.length, "{text}. It's on, and {n} other skin went off", "{text}. It's on, and {n} other skins went off", { text }));

/** What gacha-core fixes.rs `at_install` says about a mod that is still broken. */
const OLD = /Made for an older game version/;
/** The toast's button when the mod came in broken and there is a fix nobody checked: it is tried right there. */
export const installAction = (rawText: string, game: GameId, modIds: string[]): ToastAction | undefined =>
  /until you try the fix/.test(rawText) ? { label: t("Try the fix"), run: () => void fixMods(game, modIds, modIds.length === 1) } : undefined;

/** `text` is the backend's "Installed X for Y". `modIds[0]` is the mod to turn on (the first of several variants).
 *  `asSent`: they came from a .gmod file, and only a profile or the player turns those on. */
export async function afterInstall(rawText: string, game: GameId, modIds: string[], asSent = false) {
  const old = OLD.test(rawText);
  const open = modIds[0] ? installAction(rawText, game, modIds) ?? viewMod(game, modIds[0]) : undefined;
  // the backend's text in the user's language, without names
  const { text, kind } = plainText(rawText);
  const several = kind !== "one";
  try {
    await enableNewPref.ready;
    const all = await library.list(game);
    const mod = all.find((m) => m.id === modIds[0]);
    // made by a drop (quietInstall): said in the drop's toast
    const drop = !!mod?.source && dropping.delete(mod.source.modId);
    const forDrop = drop || (!!mod && (waiting.has(mod.id) || dropped.has(mod.id)));
    // a removed mod that an Undo downloaded again: on or off as it was, and the character's other skins stay
    const was = await takeAwaited(modIds);
    if (was) {
      await putStates(game, was);
      await say(was.mods.some((m) => m.on) ? onText(text, []) : text, open, { on: false, prefOff: false, off: 0, old }, mod, drop);
      return;
    }
    if (asSent) { await say(mod?.enabled ? text : turnOnText(text, kind), open, { on: !!mod?.enabled, prefOff: !mod?.enabled, off: 0, old }, mod, drop); return; }
    if (!enableNewPref.get() || !modIds.length) { await say(turnOnText(text, kind), open, { on: false, prefOff: true, off: 0, old }, mod, drop); return; }
    if (!mod || mod.enabled) { await say(text, open, { on: false, prefOff: false, off: 0, old }, mod, drop); return; }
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

    // the first time: say it happens by itself, with the way out. Mods turned on while it shows join it
    const turned: Turned = { game, was: change.states?.was };
    if (!forDrop && !openOffer() && !(await wasAsked()) && !openOffer()) { showOffer(onText(text, off, several), turned); return; }
    openOffer()?.turned.push(turned);
    await say(onText(text, off, several), open, { on: true, prefOff: false, off: off.length, old }, mod, drop);
  } catch (e) {
    if (!enableNewPref.get()) toast(turnOnText(text, kind), false, open);
    else toast(t("{text}, but it couldn't be turned on: {error}", { text, error: errorText(e) }), true, open);
  }
}
