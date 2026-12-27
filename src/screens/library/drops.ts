// Where installed mods can be dropped in Mods and Profiles (ui/dnd.ts carries the drag): an outfit tab on a character's
// page moves them to that outfit, a character (the list on a character's page, the roster) sets their character, a
// profile card adds them to the profile, the trash removes them. A GameBanana mod dragged from Browse arrives here
// already installed (dnd runs lib/gbDrop.ts first), and so do files dropped from Explorer onto one of these. Every drop
// is one step with one toast and Undo, through the same actions the menus use (Outfit, Character, Profile), which is
// how a keyboard or a controller gets them. A target only lights up for mods it would change. Owner: LIBRARY area.
import { useCallback, useRef, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { errorText, fileUrl, library, profiles, type GameId, type ModEntry, type Profile } from "../../lib/api";
import { adultView } from "../../lib/adult";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { outfitDropPatch as outfitPatch } from "../../lib/outfits";
import { useDragSource, useDropTarget, type DragPayload } from "../../ui/dnd";
import { toast } from "../../ui/toast";
import { profilesChanged } from "../profiles/data";
import { removeWords } from "../settings/automatic";
import { modsName, patchMods, trashMods, warmProfiles, cachedProfiles } from "./actions";
import { takeInstallNote } from "./afterInstall";
import { changeStates, publish, stillHere, undoToast } from "./data";
import { knownMod } from "./menus";
import { modAdult } from "./Preview";

const same = (a: string | null | undefined, b: string | null | undefined) => (a ?? "").toLowerCase() === (b ?? "").toLowerCase();

/** True when a drag of `p` onto a place of `game` would change something there; `changes` says it for one mod (an id
 *  the screens haven't seen yet counts). Files from Explorer come as no ids, and are taken. */
function wouldChange(p: DragPayload, game: GameId, changes: (m: ModEntry) => boolean): boolean {
  if (p.game !== game) return false;
  if (p.kind === "gb" || !p.ids.length) return true;
  return p.ids.some((id) => { const m = knownMod(game, id); return !m || changes(m); });
}

/** The mods as they are now, for their Undo values (a GameBanana drop's are new). */
async function fresh(game: GameId, ids: string[]): Promise<ModEntry[]> {
  const want = new Set(ids);
  return (await library.list(game)).filter((m) => want.has(m.id));
}

// ── the actions ──
// `note`: what installing them said, for a drop that installed them first (a Browse mod, files from Explorer), so the
// drop's toast says both and the install's own toast goes (afterInstall.ts takeInstallNote). Undo and Redo say only
// what the drop did: the install stays.

/** Move mods to one of a character's outfits (`name` null for the default one). */
export async function dropOnOutfit(game: GameId, ids: string[], character: string, outfit: string, name: string | null, note: string | null = null) {
  const list = await fresh(game, ids);
  if (!list.length) return;
  const changing = list.filter((m) => outfitPatch(m, character, outfit));
  if (!changing.length) { toast(note ?? (list.length === 1 ? t("The mod is under that outfit already") : t("They're under that outfit already"))); return; }
  const n = changing.length;
  await patchMods(game, list, (m) => outfitPatch(m, character, outfit),
    name ? t("Moved {mods} to {outfit}", { mods: modsName(changing), outfit: name }) : t("Moved {mods} to {name}'s usual outfit", { mods: modsName(changing), name: character }),
    n === 1 ? t("Moved the mod to another outfit") : tn(n, "Moved {n} mod to another outfit", "Moved {n} mods to another outfit"), note ?? undefined);
}

/** Set the character of mods. */
export async function dropOnCharacter(game: GameId, ids: string[], name: string, note: string | null = null) {
  const list = await fresh(game, ids);
  if (!list.length) return;
  const changing = list.filter((m) => !same(m.character, name));
  if (!changing.length) { toast(note ?? (list.length === 1 ? t("The mod is {name}'s already", { name }) : t("They're {name}'s already", { name }))); return; }
  const n = changing.length;
  await patchMods(game, changing, () => ({ character: name }), t("Set {mods} to {name}", { mods: modsName(changing), name }),
    n === 1 ? t("Changed the mod's character") : tn(n, "Changed the character of {n} mod", "Changed the character of {n} mods"), note ?? undefined);
}

/** Add mods to a profile. The profile in use is the mods that are on, so for it they turn on; another profile only
 *  has its list changed, and no files move until you switch to it. */
export async function dropInProfile(game: GameId, p: Profile, ids: string[], note: string | null = null) {
  const list = await fresh(game, ids);
  if (!list.length) return;
  const label = (going: ModEntry[]) => t("Added {mods} to {profile}", { mods: modsName(going), profile: p.name });
  const brief = (n: number) => (n === 1 ? t("Added the mod to the profile") : tn(n, "Added {n} mod to the profile", "Added {n} mods to the profile"));
  try {
    // `p` is from the drop, and another profile can be in use by the time the mod is installed
    if ((await profiles.list(game)).find((x) => x.id === p.id)?.active ?? p.active) {
      const off = list.filter((m) => !m.enabled);
      if (!off.length) { toast(note ?? t("Already in the profile")); return; }
      await changeStates(game, label(off), off.map((m) => m.id), [], await library.list(game), brief(off.length), undefined, note ?? undefined);
      return;
    }
    const members = new Set(await profiles.members(p.id));
    const going = list.filter((m) => !members.has(m.id));
    if (!going.length) { toast(note ?? t("Already in the profile")); return; }
    const put = async (want: boolean) => {
      const { change } = await profiles.setMods(p.id, (await stillHere(game, going)).map((m) => m.id), want);
      // Undo can come once this profile is in use (its hotkey): the mods turn off then, and the screens show it
      if (change.changed.length) publish(game, change);
      profilesChanged(game);
      warmProfiles(game, true);
    };
    await put(true);
    const e = record({ label: label(going), brief: brief(going.length), undo: () => put(false), redo: () => put(true) }, !!note);
    if (note) undoToast(e, note, brief(going.length));
  } catch (e) { toast(errorText(e), true); }
  finally { profilesChanged(game); warmProfiles(game, true); }
}

/** Move mods to the trash (removeMods asks first where files would be lost for good). */
export async function dropInTrash(game: GameId, ids: string[]) {
  const list = await fresh(game, ids);
  if (list.length) await trashMods(game, list);
}

/** What installing the dropped mods said, when the drop installed them (a Browse mod, files from Explorer, which come
 *  as no ids): it can come a moment after the install is done, so this waits for it up to two seconds. */
const installNote = (p: DragPayload, ids: string[]): Promise<string | null> =>
  (p.kind === "gb" || !p.ids.length ? takeInstallNote(ids, 2000) : Promise.resolve(null));

// ── the source ──

/** A grid of mod cards as a drag source (Mods, a profile's page): a card drags itself, or the selection when it is in
 *  it, its own picture on top. Put `ref` on the grid (with its own ref) and `onPointerDownCapture` on it. */
export function useModsDrag(game: GameId, shown: RefObject<ModEntry[]>, picked: RefObject<ModEntry[]>) {
  const pressed = useRef<string | null>(null);
  const ref = useDragSource(() => {
    const id = pressed.current;
    if (!id) return null;
    const sel = picked.current ?? [];
    const list = sel.length > 1 && sel.some((m) => m.id === id) ? [...sel].sort((a, b) => Number(b.id === id) - Number(a.id === id))
      : (shown.current ?? []).filter((m) => m.id === id);
    if (!list.length) return null;
    // a picture the card blurs stays out of the drag's ghost, as in Browse
    return { kind: "mods", game, ids: list.map((m) => m.id), name: list.length === 1 ? list[0]!.name : undefined,
      pictures: list.slice(0, 3).map((m) => (adultView(modAdult(m)) === "show" && fileUrl(m.thumb ?? m.preview)) || "").filter(Boolean) };
  });
  const onPointerDownCapture = useCallback((e: ReactPointerEvent) => {
    pressed.current = (e.target as HTMLElement).closest<HTMLElement>(".mod-card")?.dataset.mod ?? null;
  }, []);
  return { ref, onPointerDownCapture };
}

// ── the targets ──

/** An outfit tab: `outfit` is USUAL_LOOK for Default, `name` the outfit's name (null for Default). */
export function useOutfitDrop(game: GameId, character: string, outfit: string, name: string | null) {
  return useDropTarget({
    accepts: (p) => wouldChange(p, game, (m) => !!outfitPatch(m, character, outfit)),
    onDrop: async (p, ids) => dropOnOutfit(game, ids, character, outfit, name, await installNote(p, ids)),
    label: name ? t("Move to {outfit}", { outfit: name }) : t("Move to the usual outfit"),
  });
}

/** A character in a list or the roster. */
export function useCharacterDrop(game: GameId, name: string, off = false) {
  return useDropTarget({
    accepts: (p) => !off && wouldChange(p, game, (m) => !same(m.character, name)),
    onDrop: async (p, ids) => dropOnCharacter(game, ids, name, await installNote(p, ids)),
    label: t("Set to {name}", { name }),
  });
}

/** A profile card. */
export function useProfileDrop(game: GameId, p: Profile) {
  return useDropTarget({
    accepts: (d) => {
      const members = cachedProfiles(game)?.members.get(p.id);
      return wouldChange(d, game, (m) => (p.active ? !m.enabled : !members?.has(m.id)));
    },
    onDrop: async (d, ids) => dropInProfile(game, p, ids, await installNote(d, ids)),
    label: t("Add to {profile}", { profile: p.name }),
  });
}

/** The trash button. */
export function useTrashDrop(game: GameId) {
  return useDropTarget({
    accepts: (p) => p.kind === "mods" && p.game === game && p.ids.length > 0,
    onDrop: (_, ids) => dropInTrash(game, ids),
    label: removeWords().label,
  });
}
