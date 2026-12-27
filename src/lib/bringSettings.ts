// The settings, launch arguments and leftovers of another mod manager, in words, and the few settings this window keeps
// itself (localStorage): the backend can't see whether the player has set those, so what is offered and taken of them is
// decided here. Rust: gacha-core migrate/settings.rs. Owner: MODTOOLS area.
import { migrate, type GameId, type MigrateMode, type MigrateResult, type MigrateUndo, type TakenSetting } from "./api";
import { LANGS, lang, sentences, t, tn } from "./i18n";
import { oxford } from "./notes";
import { reloadPrefs } from "./prefs";
import { currentGame } from "./store";
import { setSchemeMode, type SchemeMode } from "./theme";
import { setZoom, zoomLabel } from "./zoom";

const kept = (key: string): string | null => { try { return localStorage.getItem(key); } catch { return ""; } };

/** Another manager's light colours stay there: here Windows' setting decides, and nobody gets a light window from somewhere else. */
const staysThere = (key: string | undefined, value: string | null) => key === "gm.schemeMode" && value === "light";

/** The ones that would change something: this window's own only when the player has none, and never the language on
 *  screen anyway. */
export const openHere = (list: TakenSetting[] | undefined): TakenSetting[] =>
  (list ?? []).filter((s) => (s.key ? kept(s.key) === null && !staysThere(s.key, s.value) : !(s.what === "language" && s.value === lang)));

/** Several managers and games at once: each kind of setting once, the first one's value (that is the one that counts),
 *  and characters, creators and presets added up. */
export function eachOnce(list: TakenSetting[]): TakenSetting[] {
  const out: TakenSetting[] = [];
  for (const s of list) {
    const had = out.find((x) => x.what === s.what);
    if (!had) out.push({ ...s });
    else if (["hidden", "creators", "reshade"].includes(s.what)) had.count += s.count;
  }
  return out;
}

function words(s: TakenSetting): string | null {
  switch (s.what) {
    case "language": return t("the language ({name}, from the next start)", { name: LANGS.find((l) => l.id === s.value)?.name ?? s.value });
    case "scheme": return t("dark colours");
    case "zoom": return t("a zoom of {percent}", { percent: zoomLabel(Number(s.value)) });
    case "hideAdult": return t("mods for adults hidden");
    case "reload": return t("automatic reload off");
    case "newOff": return t("new mods stay off");
    case "keepBoth": return t("several skins on at once");
    case "epicVia": return t("which launcher starts the Epic copy");
    case "hidden": return tn(s.count, "{n} hidden character", "{n} hidden characters");
    case "creators": return tn(s.count, "{n} favourite creator", "{n} favourite creators");
    case "reshade": return tn(s.count, "{n} ReShade preset", "{n} ReShade presets");
    case "optiscaler": return t("OptiScaler's settings");
    case "args": return t("the launch arguments");
    default: return null;
  }
}
const listed = (list: TakenSetting[]) => oxford(eachOnce(list).map(words).filter((w): w is string => !!w), 12);

/** "Settings that come along: the language (日本語, from the next start) and 2 ReShade presets." Empty without any. */
export function settingsText(list: TakenSetting[]): string {
  if (!list.length) return "";
  const parts = [t("Settings that come along: {list}.", { list: listed(list) })];
  if (list.some((s) => s.what === "reshade" || s.what === "optiscaler")) parts.push(t("ReShade and OptiScaler stay off until you turn them on in Settings."));
  return sentences(parts);
}
/** The same once they are here. */
export const settingsDone = (list: TakenSetting[]): string => (list.length ? t("Settings brought in: {list}.", { list: listed(list) }) : "");

const LEFT: Record<string, () => string> = {
  pinned: () => t("pinned characters"),
  ownCharacters: () => t("characters you added"),
  commands: () => t("commands"),
  categories: () => t("your own categories"),
  profileCopies: () => t("profiles that are copies of all mods"),
  launchWords: () => t("Aurora's launch arguments"),
  screenshots: () => t("favourite screenshots"),
  graphics: () => t("the ReShade and OptiScaler switches"),
  tweaks: () => t("changes to the game's own settings"),
};
/** "Not brought over: pinned characters and commands." Empty when nothing stays behind. */
export function leftText(left: string[] | undefined): string {
  const list = (left ?? []).map((l) => LEFT[l]?.()).filter((w): w is string => !!w);
  return list.length ? t("Not brought over: {list}.", { list: oxford(list, 12) }) : "";
}

function keep(key: string, value: string | null) {
  if (key === "gm.zoom") setZoom(Number(value ?? 1));
  else if (key === "gm.schemeMode") setSchemeMode((value ?? "system") as SchemeMode, currentGame());
}

/** `migrate.import`, with the settings this window keeps. What it takes of those is all that stays in the Undo. */
export async function importFrom(game: GameId, id: string, options: { mode: MigrateMode; picked?: string | null; args?: boolean }): Promise<MigrateResult> {
  const r = await migrate.import(game, id, { ...options, lang });
  const back = r.undo.settings, offered = back?.window ?? [];
  if (back && offered.length) {
    back.window = offered.filter(([k, v]) => kept(k) === null && !staysThere(k, v));
    for (const [k, v] of back.window) keep(k, v);
    r.settings = r.settings?.filter((s) => !s.key || back.window.some(([k]) => k === s.key));
  }
  if (r.settings?.length) await reloadPrefs();
  return r;
}

/** `migrate.undo`, with the settings this window keeps: one changed since stays. */
export async function undoImport(undo: MigrateUndo): Promise<string[]> {
  const left = await migrate.undo(undo);
  for (const [k, v] of undo.settings?.window ?? []) if (kept(k) === v) keep(k, null);
  if (undo.settings) await reloadPrefs();
  return left;
}
