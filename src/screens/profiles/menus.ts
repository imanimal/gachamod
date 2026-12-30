// The right-click menu for a profile (the same on the Profiles screen, Home and the sidebar) and the global search's
// profile commands ("Switch to Story mode", found by "loadout" or "preset" too). Imported by Profiles.tsx, which the
// app loads at start. Owner: HOME/PROFILES area.
import type { GameId } from "../../lib/api";
import { t } from "../../lib/i18n";
import { registerCommands, type Command } from "../../lib/search";
import { currentGame, currentRoute, go } from "../../lib/store";
import { copyShareCode } from "../modtools/shareCode";
import { menuFor, rare, registerMenu, type MenuEntry } from "../../ui/ContextMenu";
import { deleteProfile, duplicateProfile, exportProfile, openVersions, quickNewProfile, requestEdit, saveInto, setHidden, startNewProfile, switchTo } from "./actions";
import { askHotkey } from "./HotkeyAsk";
import { hotkeysOn, knownProfiles, loadProfiles, switchingNow } from "./data";

registerMenu("profile", ({ game, id }: { game: GameId; id: number }): MenuEntry[] => {
  const list = knownProfiles(game);
  const p = list?.find((x) => x.id === id);
  if (!list || !p) return [{ label: t("Loading profiles"), disabled: true }];
  const only = list.length <= 1;
  const sw = switchingNow(game);
  return [
    { header: p.name },
    { label: sw?.id === p.id ? t("Switching to {name}", { name: p.name }) : p.active && !sw ? t("On now") : t("Switch to {name}", { name: p.name }), icon: p.active && !sw ? "check" : "swap", disabled: sw ? sw.id === p.id : p.active,
      title: p.active && !sw ? t("This profile is on already") : undefined, onClick: () => void switchTo(game, p, list) },
    // on the profile's page already: the list of every profile
    currentRoute().view === "profiles" && currentRoute().profile === p.id
      ? { label: t("All profiles"), icon: "profiles", keys: "Ctrl+5", onClick: () => go("profiles") }
      : { label: t("View mods"), icon: "mods", title: t("See the mods in this profile, and add or take out mods"), onClick: () => go({ view: "profiles", profile: p.id }) },
    "-",
    { label: t("Copy share code"), icon: "link", title: t("A line of text with links and your settings, to paste in a chat"), onClick: () => void copyShareCode({ game, scope: "profile", profileId: p.id }) },
    { label: t("Edit"), icon: "edit", title: t("Name, icon, colour, banner, and hotkey"), onClick: () => requestEdit(p.id) },
    { label: t("Rename"), icon: "edit", keys: "F2", onClick: () => requestEdit(p.id, "rename") },
    { label: p.hotkey ? t("Hotkey: {key}", { key: p.hotkey }) : t("Set a hotkey"), icon: "keyboard", title: hotkeysOn() ? t("A key combo that switches to it while the game runs, like Ctrl+Alt+1") : t("Profile hotkeys are turned off in Settings, so the key does nothing until you turn them on"),
      onClick: () => askHotkey(game, p) },
    { label: t("Duplicate"), icon: "copy", onClick: () => void duplicateProfile(game, p) },
    p.hidden ? { label: t("Unhide"), icon: "eye", title: t("Shows it in the sidebar, on Home, and in the menu over the game again"), onClick: () => void setHidden(game, [p], false) }
      : { label: t("Hide"), icon: "hide", disabled: p.active, title: p.active ? t("This profile is on now. Switch to another one first") : t("Takes it off the sidebar, Home, and the menu over the game. The Profiles page keeps it"),
        onClick: () => void setHidden(game, [p], true) },
    { label: t("Replace with the mods on now"), icon: "pin", disabled: p.active,
      title: p.active ? t("This profile is on now, so it follows your changes already") : t("Replaces {name}'s mods with the ones on now", { name: p.name }), onClick: () => void saveInto(game, p) },
    ...rare(
      { label: t("Change icon and colour"), icon: "palette", onClick: () => requestEdit(p.id, "icon") },
      { label: t("Restore an earlier version"), icon: "history", title: t("Puts back the mods it had before a change. The last 20 versions are kept"), onClick: () => openVersions(p.id) },
      { label: t("Share as .gmod"), icon: "share", title: t("A small file with links to the mods and your settings, to send to a friend or another PC"), onClick: () => exportProfile(game, p) },
    ),
    "-",
    { label: t("Delete"), icon: "trash", danger: true, keys: "Del", disabled: only,
      title: only ? t("The only profile can't be deleted") : p.active ? t("Switches to the next profile first. Your mods stay installed, and Undo brings it back") : t("Your mods stay installed. Undo brings it back"),
      onClick: () => void deleteProfile(game, p, list) },
  ];
});

/** The ways to make a profile besides the one-click default: right-click on a "New profile" button (sidebar, Home), or
 *  the arrow beside it. */
export const newProfileMenu = (game: GameId): MenuEntry[] => [
  { label: t("New profile from the mods on now"), icon: "plus", onClick: () => void quickNewProfile(game) },
  { label: t("New profile with no mods"), icon: "plus", title: t("Every mod off, for playing without mods"), onClick: () => startNewProfile(game, "empty") },
  { label: t("New profile with options..."), icon: "edit", title: t("Pick the name, icon, colour, and hotkey first"), onClick: () => startNewProfile(game) },
];

registerCommands("profiles", async () => {
  const g = currentGame();
  if (!g) return [];
  const list = knownProfiles(g.id) ?? await loadProfiles(g.id).catch(() => []);
  const out: Command[] = list.map((p) => ({
    id: `profile:${p.id}`,
    title: switchingNow(g.id)?.id === p.id ? t("Switching to {name}", { name: p.name }) : p.active ? t("{name} (on now)", { name: p.name }) : t("Switch to {name}", { name: p.name }),
    section: "Profiles",
    icon: p.active ? "check" : "profiles",
    keywords: `profile loadout preset set outfit switch load use ${p.description ?? ""}`,
    hint: p.hotkey ?? undefined,
    priority: p.active ? 0 : 3,
    run: () => void switchTo(g.id, p, list),
    menu: () => menuFor("profile", { game: g.id, id: p.id }),
  }));
  out.push(
    { id: "profile:new", title: t("New profile from the mods on now"), section: "Profiles", icon: "plus", keywords: "save loadout preset create add snapshot remember current",
      run: () => startNewProfile(g.id) },
    { id: "profile:empty", title: t("New profile with no mods"), section: "Profiles", icon: "plus", keywords: "empty clean vanilla blank loadout preset create",
      run: () => startNewProfile(g.id, "empty") },
  );
  return out;
});
