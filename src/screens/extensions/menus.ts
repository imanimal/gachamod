// The entries extensions add to the menus of mods and characters. They come from the installed list alone, so no
// extension code runs to draw a menu and none can hold one up. Picking one opens the extension's page, or a small panel
// with the page the entry names, and hands it what the menu was opened on. Owner: EXTENSIONS area.
import type { InstalledExt, ModEntry } from "../../lib/api";
import { extensionsNow, extName, menuEntries } from "../../lib/extensions";
import { t } from "../../lib/i18n";
import { isOwned } from "../characters/owned";
import { go } from "../../lib/store";
import type { MenuEntry } from "../../ui/ContextMenu";
import { hiddenFromExt } from "./acts";
import { extIcon } from "./extIcon";
import type { MenuContext } from "./ExtensionFrame";
import { openExtPanel } from "./ExtPanel";

export interface Opened { menu: MenuContext; character: { name: string; owned: boolean } | null }
/** What each extension's page was opened on from a menu, until that page is left. */
const openedOn = new Map<string, Opened>();
export const openedFor = (id: string): Opened | null => openedOn.get(id) ?? null;
export const forgetOpened = (id: string) => { openedOn.delete(id); };

function open(ext: InstalledExt, entry: { id: string; title: string; icon?: string | null; entry?: string | null }, game: string, on: { mods: ModEntry[]; character: string | null }) {
  const it: Opened = {
    menu: { id: entry.id, entry: entry.entry, mods: on.mods.map((m) => ({ id: m.id, name: m.name, character: m.character, enabled: m.enabled })) },
    character: on.character ? { name: on.character, owned: isOwned(game, on.character) } : null,
  };
  if (entry.entry) { openExtPanel({ id: ext.id, title: entry.title, icon: extIcon(entry.icon), on: it }); return; }
  openedOn.set(ext.id, it);
  go({ view: "extensions", ext: ext.id });
}

/** More than this many go in a submenu of their own. */
const INLINE = 3;
function items(list: MenuEntry[]): MenuEntry[] {
  if (!list.length) return [];
  return list.length > INLINE ? ["-", { label: t("Extensions"), icon: "puzzle", items: list }] : ["-", ...list];
}

export function modMenuItems(game: string, mods: ModEntry[]): MenuEntry[] {
  const seen = mods.filter((m) => !hiddenFromExt(m));
  if (!seen.length) return [];
  const who = seen.every((m) => m.character === seen[0]!.character) ? seen[0]!.character : null;
  return items(menuEntries(extensionsNow(), game, "mod").map(({ ext, menu }) => ({
    label: menu.title, icon: extIcon(menu.icon), title: t("From the extension {name}", { name: extName(ext) }), onClick: () => open(ext, menu, game, { mods: seen, character: who }) })));
}

export function characterMenuItems(game: string, name: string, mods: ModEntry[]): MenuEntry[] {
  return items(menuEntries(extensionsNow(), game, "character").map(({ ext, menu }) => ({
    label: menu.title, icon: extIcon(menu.icon), title: t("From the extension {name}", { name: extName(ext) }),
    onClick: () => open(ext, menu, game, { mods: mods.filter((m) => !hiddenFromExt(m)), character: name }) })));
}
