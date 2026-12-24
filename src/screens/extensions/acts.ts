// What an extension's page may do to the library, once gate.ts let the call through: turn mods on and off, set a mod's
// option, switch to a profile or make one, add a mod from GameBanana. Each goes to a backend command that checks the
// extension again and then runs the app's own code, reaches every screen the way the app's own changes do, and is one Undo
// step that says which extension did it. One at a time, in the order they came. Owner: EXTENSIONS area.
import { characters as charsApi, extensions as api, library, modtools, owned as ownedApi, profiles as profilesApi, queue, settings, type GameState, type InstalledExt, type ModEntry, type ProfileSnapshot } from "../../lib/api";
import { accountState } from "../../lib/account";
import { adultView, isAdult } from "../../lib/adult";
import { sayF10 } from "../../lib/elevation";
import { bestFile, buildRequest, modPage } from "../../lib/gamebanana";
import { record } from "../../lib/history";
import { t, tb, tn } from "../../lib/i18n";
import { notesText } from "../../lib/notes";
import { keysChanged } from "../../ui/KeyEditor";
import { modAdult } from "../library/Preview";
import { noteSwap } from "../library/actions";
import { briefNotes, flips, nameOf, othersText, publish } from "../library/data";
import { loadProfiles, profilesChanged, switchingNow, switchProfile } from "../profiles/data";
import { askAddMod } from "./AskExtension";
import { idNumber, idsOf, mayUse } from "./gate";

/** A mod the player hides (Mods for adults) is in no list an extension gets, and no extension can change it. */
export const hiddenFromExt = (m: ModEntry) => { const a = modAdult(m); return isAdult(a) && adultView(a) === "hide"; };
const modsOf = async (game: string) => (await library.list(game)).filter((m) => !hiddenFromExt(m));

const named = (all: ModEntry[], ids: string[]) => ids.map((id) => {
  const m = all.find((x) => x.id === id);
  if (!m) throw new Error(`There's no mod "${id.slice(0, 40)}" in this game's library`);
  return m;
});

let last: Promise<unknown> = Promise.resolve();
let waiting = 0;
/** One change after the other, a few in line at most. */
function inTurn<T>(job: () => Promise<T>): Promise<T> {
  if (waiting >= 8) return Promise.reject(new Error("Too many changes at once. Wait a second, then try again"));
  waiting++;
  const p = last.then(job).finally(() => { waiting--; });
  last = p.catch(() => {});
  return p;
}
const notSwitching = () => { if (switchingNow()) throw new Error("gachamod is switching profiles. Try again when it's done"); };

// ── reading ──

export async function readCharacters(game: string) {
  const [list, own] = await Promise.all([charsApi.list(game), ownedApi.list(game).catch(() => [] as string[])]);
  const owned = new Set(own.map((n) => n.toLowerCase()));
  return list.map((c) => ({ name: c.name, icon: c.icon, mods: c.modCount, on: c.enabledCount, owned: owned.has(c.name.toLowerCase()) }));
}

export async function readMods(game: string, character: unknown) {
  const who = typeof character === "string" ? character.toLowerCase() : null;
  return (await modsOf(game)).filter((x) => !who || x.character?.toLowerCase() === who).map((x) => ({
    id: x.id, name: x.name, character: x.character, enabled: x.enabled, tags: x.tags, version: x.version, favorite: x.favorite,
    nsfw: isAdult(modAdult(x)), installedAt: x.installedAt, gamebanana: x.source?.modId ?? null, url: x.source?.url ?? null, parent: x.parent ?? null,
  }));
}

/** The GameBanana name now that the player card is gone; older versions kept a name, title and UID. */
export async function readPlayer() {
  const pl = await settings.getJson<{ name?: string; title?: string; uid?: string }>("player", {});
  return { name: accountState().user?.name ?? pl.name ?? "", title: pl.title ?? "", uid: pl.uid ?? "" };
}

export async function readOptions(ext: InstalledExt, game: string, modId: unknown) {
  mayUse(ext, "options");
  named(await modsOf(game), [String(modId ?? "")]);
  return api.options(ext.id, game, String(modId));
}

export async function readProfiles(ext: InstalledExt, game: string) {
  mayUse(ext, "profiles");
  return (await api.profiles(ext.id, game)).map((p) => ({ id: p.id, name: p.name, active: p.active, mods: p.modCount }));
}

// ── changing ──

export const setMods = (ext: InstalledExt, game: string, rawIds: unknown, on: boolean) => {
  const ids = idsOf(rawIds);
  return inTurn(async () => {
    notSwitching();
    const prior = await library.list(game);
    named(prior.filter((m) => !hiddenFromExt(m)), ids);
    const change = await api.setMods(ext.id, game, ids, on);
    publish(game, change);
    noteSwap(game, ids, on, prior, change);
    const was = new Map(prior.map((m) => [m.id, m.enabled])), asked = new Set(ids);
    const moved = change.changed.filter((m) => was.get(m.id) !== m.enabled);
    const those = moved.filter((m) => asked.has(m.id)), mine = those.length ? those : moved;
    const rest = sayF10(change.notes);
    if (moved.length) {
      const name = ext.manifest!.name, n = mine.length;
      const say = (mods: string) => (on ? t("{name} turned on {mods}", { name, mods }) : t("{name} turned off {mods}", { name, mods }));
      record({ named: true,
        label: notesText([say(nameOf(mine)), ...rest]),
        brief: notesText([on ? tn(n, "{name} turned on {n} mod", "{name} turned on {n} mods", { name }) : tn(n, "{name} turned off {n} mod", "{name} turned off {n} mods", { name }),
          ...othersText(change, asked, was, prior), ...briefNotes(rest)]),
        ...flips(game, change),
      });
    }
    return { changed: moved.map((m) => ({ id: m.id, name: m.name, enabled: m.enabled })), notes: rest.map(tb) };
  });
};

/** Set some of a mod's options as one step: `values` has each option's id and its new value. */
export const setOptions = (ext: InstalledExt, game: string, modId: unknown, values: unknown) => inTurn(async () => {
  if (!values || typeof values !== "object" || Array.isArray(values)) throw new Error("setOptions takes an object with an option's id and its value, like { \"mod.ini:hat\": \"1\" }");
  const [mod] = named(await modsOf(game), [String(modId ?? "")]);
  const all = await api.setOptions(ext.id, game, mod!.id, Object.fromEntries(Object.entries(values).map(([k, v]) => [k, v === true ? "1" : v === false ? "0" : String(v)])));
  keysChanged(game, mod!.id);
  const moved = all.filter((c) => c.was.value !== c.now.value);
  if (moved.length) {
    const name = ext.manifest!.name, n = moved.length;
    const put = async (side: "was" | "now") => { try { for (const c of moved) await modtools.setVar(game, mod!.id, c[side]); } finally { keysChanged(game, mod!.id); } };
    record({ named: true,
      label: n === 1 ? t("{name} set {option} of {mod} to {value}", { name, option: moved[0]!.label, mod: mod!.name, value: moved[0]!.now.value }) : t("{name} changed {n} options of {mod}", { name, n, mod: mod!.name }),
      brief: tn(n, "{name} changed {n} option of a mod", "{name} changed {n} options of a mod", { name }),
      undo: () => put("was"), redo: () => put("now"),
    });
  }
  return all.map((c) => ({ id: c.id, was: c.was.value, value: c.now.value }));
});
export const setOption = async (ext: InstalledExt, game: string, modId: unknown, option: unknown, value: unknown) =>
  (await setOptions(ext, game, modId, { [String(option ?? "")]: value }))[0];

export const useProfile = (ext: InstalledExt, game: string, rawId: unknown) => {
  const id = idNumber(rawId, "useProfile's id");
  return inTurn(async () => {
    notSwitching();
    const list = await loadProfiles(game);
    const to = list.find((p) => p.id === id);
    if (!to) throw new Error("There's no such profile for this game");
    let changed = 0;
    if (!to.active) {
      await switchProfile(game, to, list.find((p) => p.active) ?? null, { name: ext.manifest!.name,
        activate: async (x) => { const r = await api.useProfile(ext.id, game, x); changed = r.change.changed.length; return r; } });
    }
    return { id: to.id, name: to.name, changed };
  });
};

export const saveProfile = (ext: InstalledExt, game: string, rawName: unknown) => inTurn(async () => {
  notSwitching();
  const was = (await loadProfiles(game)).find((p) => p.active) ?? null;
  const r = await api.saveProfile(ext.id, game, String(rawName ?? ""));
  publish(game, r.change);
  profilesChanged(game);
  let id = r.profile.id;
  let snap: ProfileSnapshot | null = null;
  const activate = async (to: number) => publish(game, (await profilesApi.activate(to)).change);
  const name = ext.manifest!.name;
  record({ named: true,
    label: t("{name} made the profile {profile} from the mods on now", { name, profile: r.profile.name }), brief: t("{name} made a profile from the mods on now", { name }),
    undo: async () => { if (was) await activate(was.id); snap = await profilesApi.snapshot(id); await profilesApi.remove(id); profilesChanged(game); },
    redo: async () => { if (!snap) return; id = (await profilesApi.restore(snap)).id; await activate(id); profilesChanged(game); },
  });
  return { id: r.profile.id, name: r.profile.name };
});

let asking = false;
/** Add a mod from its GameBanana page: gachamod reads the page itself, shows its own window and only downloads after a
 *  yes there. */
export async function install(ext: InstalledExt, game: GameState, p: Record<string, unknown>) {
  const page = idNumber(p.page, "page"), wanted = p.file === undefined || p.file === null ? null : idNumber(p.file, "file");
  if (asking) throw new Error("gachamod is asking about another mod already");
  asking = true;
  try {
    const mod = await modPage(page);
    if (!mod || mod.tool) throw new Error(`There's no mod ${page} on GameBanana`);
    if (mod.game?.id !== game.gamebananaId) throw new Error("That mod is for another game");
    if (adultView(mod) === "hide") throw new Error("The player hides mods like that one (Settings, GameBanana, Mods for adults)");
    const file = wanted === null ? bestFile(mod) : mod.files.find((f) => f.id === wanted) ?? null;
    if (!file) throw new Error(wanted === null ? "That page has no file to install" : `That page has no file ${wanted}`);
    if (!(await askAddMod({ ext, mod, file }))) return { queued: false };
    const req = buildRequest(game.id, mod, file);
    const row = await api.queue(ext.id, game.id, req);
    const name = ext.manifest!.name;
    let id = row.id;
    record({ named: true,
      label: t("{name} added {mod} to Downloads", { name, mod: mod.name }), brief: t("{name} added a mod to Downloads", { name }),
      undo: async () => {
        const now = (await queue.get()).items.find((i) => i.id === id);
        if (now?.state === "done") { publish(game.id, await library.remove(game.id, now.modIds)); return; }
        if (now && now.state !== "failed" && now.state !== "cancelled") await queue.cancel(id);
      },
      redo: async () => { id = (await queue.add(req)).id; },
    });
    return { queued: true };
  } finally { asking = false; }
}
