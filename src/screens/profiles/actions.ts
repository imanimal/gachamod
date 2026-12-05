// Everything you can do to a profile (an on/off list of the game's mods), each with Undo: make one (from the mods on
// now, or every mod off, through the new-profile dialog any screen can open), duplicate, rename, change, copy the mods
// on now into it, put an earlier version back, delete. Deleting keeps a snapshot, so Undo puts it back with its mods,
// options and hotkey; deleting the one in use switches to the next, and Undo switches back. Also the
// "open the editor" and "show the earlier versions" requests that menus anywhere use (the Profiles screen answers them).
// Owner: HOME/PROFILES area.
import { useSyncExternalStore } from "react";
import { errorText, hotkeys, profiles, type GameId, type Profile, type ProfilePatch, type ProfileSnapshot, type ProfileVersion, type SwitchReport } from "../../lib/api";
import { record, undo } from "../../lib/history";
import { stops, t, tb } from "../../lib/i18n";
import { currentRoute, emitApp, go } from "../../lib/store";
import { toast } from "../../ui/toast";
import { briefNotes, publish, summarize } from "../library/data";
import { sayF10 } from "../../lib/elevation";
import { knownProfiles, loadProfiles, profilesChanged, switchingNow, switchProfile } from "./data";
import { note as noteUsage } from "../../lib/telemetry";

const fail = (e: unknown) => toast(errorText(e), true);
const syncKeys = () => void hotkeys.sync().catch(() => {});

/** Switch with errors as toasts. */
export async function switchTo(game: GameId, to: Profile, list: Profile[] | null) {
  if (to.active || switchingNow()) return;
  try { await switchProfile(game, to, list?.find((p) => p.active) ?? null); } catch (e) { fail(e); }
}

/** A made profile's Undo step: take it away with a snapshot, which Redo restores (then remember the new id). Quiet:
 *  the new card shows it. */
function undoable(game: GameId, label: string, made: Profile) {
  let id = made.id;
  let snap: ProfileSnapshot | null = null;
  record({
    label,
    undo: async () => { snap = await profiles.snapshot(id); await profiles.remove(id); profilesChanged(game); if (snap.profile.hotkey) syncKeys(); },
    redo: async () => { if (!snap) return; id = (await profiles.restore(snap)).id; profilesChanged(game); if (snap.profile.hotkey) syncKeys(); },
  }, true);
}

/** What a new profile starts with: the mods on now, or none (switching to it turns every mod off, like a clean game). */
export type NewStart = "now" | "empty";

/** The other profile of the game that holds `combo` now, if any. Giving the combo to `id` takes it from that one. */
export async function hotkeyHolder(game: GameId, combo: string | undefined, id: number | null): Promise<Profile | undefined> {
  if (!combo) return undefined;
  const list = knownProfiles(game) ?? await loadProfiles(game).catch(() => [] as Profile[]);
  return list.find((x) => x.id !== id && x.hotkey === combo);
}

/** Make a profile from the new-profile dialog. `extra` is the rest of what was filled in (icon, hotkey...). One made
 *  from the mods on now becomes the profile in use (it matches them, so no files change). Undo takes it away, gives a
 *  moved hotkey back, and puts the old profile back in use. */
export async function makeProfile(game: GameId, start: NewStart, name: string, extra: ProfilePatch): Promise<Profile | null> {
  const list = knownProfiles(game) ?? await loadProfiles(game).catch(() => [] as Profile[]);
  const was = list.find((x) => x.active) ?? null;
  const holder = await hotkeyHolder(game, extra.hotkey, null);
  const activate = async (to: number) => { const r = await profiles.activate(to); publish(game, r.change); return r.profile; };
  let p: Profile;
  let switched = false;
  try {
    if (start === "empty") {
      const now = Math.floor(Date.now() / 1000);
      const blank: Profile = { id: 0, game, name, icon: null, color: null, banner: null, description: null, active: false, modCount: 0, createdAt: now, updatedAt: now, hotkey: null };
      p = await profiles.restore({ profile: blank, mods: [], vars: [] });
    } else {
      p = await profiles.create(game, name, null);
      try { p = await activate(p.id); switched = true; } catch (e) { fail(e); }
    }
    noteUsage("profile made", { game, from: start });
    profilesChanged(game);
  } catch (e) { fail(e); return null; }
  // the profile is made either way, so a bad field is a toast, not a second try that would make another
  if (Object.keys(extra).length) {
    try { p = await profiles.update(p.id, extra); } catch (e) { fail(e); }
    profilesChanged(game);
  }

  const moved = holder && p.hotkey === extra.hotkey ? holder : undefined;
  let id = p.id;
  let snap: ProfileSnapshot | null = null;
  const made = start === "empty" ? t("Made {name}, with no mods on", { name: p.name })
    : switched ? t("Made {name} from the mods on now and switched to it", { name: p.name }) : t("Made {name} from the mods on now", { name: p.name });
  const label = moved ? t("{label}. Moved {key} from {name}", { label: made, key: moved.hotkey ?? "", name: moved.name }) : made;
  const madeBrief = start === "empty" ? t("Made a profile with no mods on")
    : switched ? t("Made a profile from the mods on now and switched to it") : t("Made a profile from the mods on now");
  const brief = moved ? t("{label}. Moved {key} from another profile", { label: madeBrief, key: moved.hotkey ?? "" }) : madeBrief;
  const e = record({
    label,
    brief,
    undo: async () => {
      if (switched && was) await activate(was.id);
      snap = await profiles.snapshot(id);
      await profiles.remove(id);
      if (moved?.hotkey) await profiles.update(moved.id, { hotkey: moved.hotkey });
      profilesChanged(game);
      if (snap.profile.hotkey) syncKeys();
    },
    redo: async () => {
      if (!snap) return;
      id = (await profiles.restore(snap)).id;
      if (switched) await activate(id);
      profilesChanged(game);
      if (snap.profile.hotkey) syncKeys();
    },
  }, start === "empty");
  if (start === "empty") {
    // switching turns every mod off, so it waits for a click
    const id0: number = toast(t("{label}.", { label: brief }), false, { label: t("Undo"), run: () => void undo(e, id0) }, {
      label: t("Switch to it"),
      run: async () => {
        const now = await loadProfiles(game).catch(() => null);
        const to = now?.find((x) => x.id === id);
        if (to) await switchTo(game, to, now);
      },
    });
  }
  return p;
}

/** One click: make a profile from the mods on now ("New profile 2"), switch to it, and start renaming it. The
 *  toast's Undo takes it away. The dialog (startNewProfile) is there for the extras. */
export async function quickNewProfile(game: GameId): Promise<Profile | null> {
  const list = knownProfiles(game) ?? await loadProfiles(game).catch(() => [] as Profile[]);
  const taken = new Set(list.map((x) => x.name.toLowerCase()));
  let name = t("New profile");
  for (let n = 2; taken.has(name.toLowerCase()); n++) name = t("New profile {n}", { n });
  const p = await makeProfile(game, "now", name, {});
  if (p) requestEdit(p.id, "rename");
  return p;
}

/** Copy a profile, then name the copy: its card (or the editor, on a profile's page) opens with the name selected. */
export async function duplicateProfile(game: GameId, p: Profile): Promise<Profile | null> {
  try {
    const c = await profiles.create(game, t("{name} copy", { name: p.name }), p.id);
    noteUsage("profile made", { game, from: "copy" });
    profilesChanged(game);
    undoable(game, t("Made {name}", { name: c.name }), c);
    requestEdit(c.id, "rename");
    return c;
  } catch (e) { fail(e); return null; }
}

/** Change a profile's fields, with Undo back to what they were. A hotkey taken from another profile goes back to it
 *  on Undo too. The card shows the change, so only taking another profile's hotkey toasts. */
export async function patchProfile(game: GameId, p: Profile, patch: ProfilePatch, label: string): Promise<boolean> {
  const before: ProfilePatch = {};
  for (const k of Object.keys(patch) as Array<keyof ProfilePatch>) (before as Record<string, string>)[k] = p[k] ?? "";
  const keysChanged = "hotkey" in patch && (patch.hotkey ?? "") !== (p.hotkey ?? "");
  const holder = keysChanged ? await hotkeyHolder(game, patch.hotkey, p.id) : undefined;
  const put = async (x: ProfilePatch, back = false) => {
    await profiles.update(p.id, x);
    if (back && holder?.hotkey) await profiles.update(holder.id, { hotkey: holder.hotkey });
    profilesChanged(game);
    if (keysChanged) syncKeys();
  };
  try {
    await put(patch);
    record({
      label: holder ? t("{label}. Moved {key} from {name}", { label, key: holder.hotkey ?? "", name: holder.name }) : label,
      brief: holder ? t("Moved {key} from another profile", { key: holder.hotkey ?? "" }) : undefined,
      undo: () => put(before, true), redo: () => put(patch),
    }, !holder);
    return true;
  } catch (e) { fail(e); return false; }
}

export function renameProfile(game: GameId, p: Profile, name: string) {
  const n = name.trim();
  if (!n || n === p.name) return Promise.resolve(false);
  return patchProfile(game, p, { name: n }, t("Renamed {old} to {name}", { old: p.name, name: n }));
}

/** Replace a profile's mods with the ones on now. Undo puts its old list back. */
export async function saveInto(game: GameId, p: Profile) {
  if (p.active) { toast(t("That profile is on now, so it follows your changes already")); return; }
  try {
    let id = p.id;
    let before = await profiles.snapshot(id);
    await profiles.capture(id);
    profilesChanged(game);
    const swap = async () => {
      const prior = await profiles.snapshot(id);
      await profiles.remove(id);
      id = (await profiles.restore(before)).id;
      before = prior;
      profilesChanged(game);
    };
    record({ label: t("Saved the mods on now into {name}", { name: p.name }), brief: t("Saved the mods on now into the profile"), undo: swap, redo: swap });
  } catch (e) { fail(e); }
}

/** What deleting the profile in use switched to: "Switched to Story mode. Turned on 3 mods and off 2". */
function switchedParts(r: SwitchReport, names: boolean): string[] {
  const notes = sayF10(r.change.notes);
  return [
    names ? t("Switched to {name}", { name: r.profile.name }) : t("Switched to the next profile"),
    ...(r.change.changed.length ? [summarize(r.change, names)] : []),
    ...(r.varsPending ? [t("Mod options apply after you close the game")] : []),
    ...(names ? notes : briefNotes(notes)).map(tb),
  ];
}

/** Take profiles away by id (snapshots first, the one in use last so the one that takes over is one that stays).
 *  Returns the snapshots and the switch, if deleting the one in use made one. */
async function takeAway(game: GameId, ids: number[]) {
  const snaps: ProfileSnapshot[] = [];
  let switched: SwitchReport | null = null;
  for (const id of ids) {
    snaps.push(await profiles.snapshot(id));
    const r = await profiles.remove(id);
    if (r) { publish(game, r.change); switched = r; }
  }
  profilesChanged(game);
  if (snaps.some((s) => s.profile.hotkey)) syncKeys();
  return { snaps, switched };
}

/** Put deleted profiles back from their snapshots, in the reverse order they went, and switch back to the one that
 *  was in use. Returns the new ids in the snapshots' order. */
async function putBack(game: GameId, snaps: ProfileSnapshot[]): Promise<number[]> {
  const ids: number[] = [];
  let was: number | null = null;
  for (const s of [...snaps].reverse()) {
    const id = (await profiles.restore(s)).id;
    ids.unshift(id);
    if (s.profile.active) was = id;
  }
  if (was !== null) publish(game, (await profiles.activate(was)).change);
  profilesChanged(game);
  if (snaps.some((s) => s.profile.hotkey)) syncKeys();
  return ids;
}

/** Delete with Undo (no question first: the toast's Undo brings it back whole). Deleting the profile in use switches
 *  to the next one, so mods turn on and off to match it; Undo switches back. True when it was deleted. */
export async function deleteProfile(game: GameId, p: Profile, list: Profile[] | null): Promise<boolean> {
  return deleteProfiles(game, [p], list);
}

/** Delete profiles as one step, with Undo that brings them all back. One has to stay. True when deleted. */
export async function deleteProfiles(game: GameId, gone: Profile[], list: Profile[] | null): Promise<boolean> {
  if (!gone.length) return false;
  if ((list?.length ?? gone.length + 1) <= gone.length) {
    toast(gone.length === 1 ? t("The only profile can't be deleted") : t("One profile has to stay. Leave one out of the selection"), true);
    return false;
  }
  let ids = [...gone].sort((a, b) => Number(a.active) - Number(b.active)).map((p) => p.id);
  try {
    const first = await takeAway(game, ids);
    let snaps = first.snaps;
    const one = gone.length === 1 ? gone[0]! : null;
    const what = one ? t("Deleted {name}", { name: one.name }) : t("Deleted {n} profiles", { n: gone.length });
    const whatBrief = one ? t("Deleted the profile") : t("Deleted {n} profiles", { n: gone.length });
    const sw = first.switched;
    record({
      label: stops(sw ? [what, ...switchedParts(sw, true)] : [what]),
      brief: stops(sw ? [whatBrief, ...switchedParts(sw, false)] : [whatBrief]),
      undo: async () => { ids = await putBack(game, snaps); },
      redo: async () => { snaps = (await takeAway(game, ids)).snaps; },
    });
    return true;
  } catch (e) { profilesChanged(game); fail(e); return false; }
}

export const exportProfile = (game: GameId, p: Profile) => emitApp({ type: "export-profile", game, profileId: p.id });

/** Put an earlier version of a profile back. Undo puts back what it replaced (the backend keeps that as a version
 *  too). On the profile in use mods turn on and off, so the toast says what changed. True when it was restored. */
export async function restoreVersion(game: GameId, p: Profile, v: ProfileVersion): Promise<boolean> {
  const put = async (versionId: number) => {
    const r = await profiles.restoreVersion(versionId);
    if (r.change.changed.length) publish(game, r.change);
    profilesChanged(game);
    return r;
  };
  try {
    const known = new Set((await profiles.versions(p.id)).map((x) => x.id));
    const r = await put(v.id);
    // what it replaced, kept as the newest version; none when nothing differed. The list may not read again (the
    // restore still worked): then there's no Undo, and the toast says it was restored
    const later = await profiles.versions(p.id).catch(() => null);
    const back = later?.find((x) => !known.has(x.id) && x.why === "restore");
    const notes = sayF10(r.change.notes);
    const after = r.varsPending ? [t("Mod options apply after you close the game")] : [];
    const changed = (names: boolean) => (p.active ? [r.change.changed.length ? summarize(r.change, names) : t("No mods needed changing")] : []);
    const label = stops([t("Restored an earlier version of {name}", { name: p.name }), ...changed(true), ...after, ...notes.map(tb)]);
    const brief = stops([t("Restored an earlier version of the profile"), ...changed(false), ...after, ...briefNotes(notes).map(tb)]);
    if (back) {
      let redoId = v.id;
      let undoId = back.id;
      record({
        label, brief,
        undo: async () => {
          const seen = new Set((await profiles.versions(p.id)).map((x) => x.id));
          await put(undoId);
          // the version this undo replaced is what Redo puts back
          redoId = (await profiles.versions(p.id)).find((x) => !seen.has(x.id))?.id ?? redoId;
        },
        redo: async () => {
          const seen = new Set((await profiles.versions(p.id)).map((x) => x.id));
          await put(redoId);
          undoId = (await profiles.versions(p.id)).find((x) => !seen.has(x.id))?.id ?? undoId;
        },
      });
    } else if (later) {
      toast(t("{name} already has those mods", { name: p.name }));
    } else {
      toast(brief);
    }
    return true;
  } catch (e) { fail(e); return false; }
}

// ── the new-profile dialog: any screen opens it, NewProfileHost (in App) draws it ──

let newReq: { game: GameId; start: NewStart; n: number } | null = null;
let newCount = 0;
const newSubs = new Set<() => void>();
const setNewReq = (r: typeof newReq) => { newReq = r; newSubs.forEach((f) => f()); };

/** Open the new-profile dialog. Its defaults make the profile in one more click (or Enter). */
export const startNewProfile = (game: GameId, start: NewStart = "now") => setNewReq({ game, start, n: ++newCount });
export const closeNewProfile = () => setNewReq(null);
export const useNewProfileRequest = () => useSyncExternalStore((f) => { newSubs.add(f); return () => { newSubs.delete(f); }; }, () => newReq);

// ── asking a profile's page to show its earlier versions (from a menu anywhere) ──

let versionsFor: number | null = null;
const versionSubs = new Set<() => void>();
/** Open a profile's page with its earlier versions showing. */
export function openVersions(id: number) {
  versionsFor = id;
  versionSubs.forEach((f) => f());
  const r = currentRoute();
  if (r.view !== "profiles" || r.profile !== id) go({ view: "profiles", profile: id });
}
export const useVersionsRequest = () => useSyncExternalStore((f) => { versionSubs.add(f); return () => { versionSubs.delete(f); }; }, () => versionsFor);
export function takeVersionsRequest() { versionsFor = null; versionSubs.forEach((f) => f()); }

// ── asking the Profiles screen to open its editor (from a menu anywhere) ──

export type EditFocus = "all" | "rename" | "hotkey" | "icon" | "banner";
let pending: { id: number; focus: EditFocus } | null = null;
const editSubs = new Set<() => void>();

/** Open a profile's editor ("rename" edits the name on its card, or in the editor on a profile's page). Goes to
 *  Profiles first when elsewhere. The request waits until the profile is in the list, so a new one can be named. */
export function requestEdit(id: number, focus: EditFocus = "all") {
  pending = { id, focus };
  editSubs.forEach((f) => f());
  if (currentRoute().view !== "profiles") go("profiles");
}
export const useEditRequest = () => useSyncExternalStore((f) => { editSubs.add(f); return () => { editSubs.delete(f); }; }, () => pending);
export function takeEditRequest() { const p = pending; pending = null; editSubs.forEach((f) => f()); return p; }
