// Search results for what otherwise takes a right-click, a shortcut or a hover to find. What's open on the page (a mod, a
// character, a creator, a profile) brings its whole right-click menu, so "sub-mod" or "share" finds the entry for it. The
// menu entries that only mods have are found without one open too, and say where they are. What a lost person types ("uninstall
// mod", "help") has a result each. Then the lists behind a filter or
// a menu (mods and profiles you hid, deleted profiles, saved filters, characters left out of the roster, failed downloads), the ways to make a profile, and
// every shortcut, which opens the list of them. Undo steps and past pages are in commands.ts. Owner: SHELL area.
import { errorText, library, profiles, queue, type GameId } from "../lib/api";
import { aiShown, aiShowPref, askAi } from "../lib/ai";
import { modPage } from "../lib/gamebanana";
import { english, t, tn } from "../lib/i18n";
import { MOD_SHORTCUTS, shortcutsNow } from "../lib/keys";
import { creatorOf, hiddenModsPref } from "../lib/prefs";
import { ideasTask } from "../lib/recommend";
import { registerCommands, type Command } from "../lib/search";
import { allGames, currentGame, currentRoute, go } from "../lib/store";
import { removeWords } from "../screens/settings/automatic";
import { menuFor, type MenuEntry } from "../ui/ContextMenu";
import { toast } from "../ui/toast";
import { copyLink, pageLink } from "../screens/browse/links";
import { savedFilters } from "../screens/browse/saved";
import { openBrowse } from "../screens/browse/state";
import { hiddenCharsPref } from "../screens/characters/roster";
import { showDeleted } from "../screens/profiles/actions";
import { newProfileMenu } from "../screens/profiles/menus";
import { pageName } from "./names";
import { openNotShowing, toggleHelp } from "./state";

const findable = (title: string, keywords: string) => (english(title) === title ? keywords : `${english(title)} ${keywords}`);

/** What a menu is of, in the words typed with its entries ("duplicate profile"), by the start of its id. */
const KIND: Record<string, string> = { mod: "mod", gbmod: "mod", char: "character", creator: "creator", profile: "profile", newprofile: "profile", game: "game" };

/** Other words for the entries of a mod that is open, by the entry's name: these go before what is only about mods. */
const OF_THE_MOD: Record<string, string> = { "Move to trash": "uninstall remove delete get rid", Delete: "uninstall remove trash get rid", "Turn on": "enable activate", "Turn off": "disable deactivate" };

/** A right-click menu's entries as results, submenus with the name of theirs in front ("Outfit: Sea Breeze Dandelion").
 *  `danger` false leaves out Delete and the like, for a thing that isn't open. */
function fromMenu(id: string, of: string, menu: MenuEntry[], skip: string[] = [], danger = true): Command[] {
  const out: Command[] = [];
  const add = (list: MenuEntry[], before: string) => {
    for (const it of list) {
      if (!it || it === "-" || "header" in it || it.disabled || (it.danger && !danger) || skip.includes(english(it.label))) continue;
      const title = before ? t("{menu}: {item}", { menu: before, item: it.label }) : it.label;
      if (it.items) { if (!before) add(it.items, it.label); continue; }
      const run = it.onClick, also = id.startsWith("mod:") ? OF_THE_MOD[english(it.label)] : undefined;
      if (run) out.push({ id: `here:${id}:${title}`, title, section: "Actions", icon: it.icon, img: it.img, where: of, hint: it.checked ? t("On now") : it.keys, keywords: findable(it.label, `${it.title ?? ""} ${also ?? ""} ${KIND[id.split(":")[0]!] ?? ""} right click menu`), priority: also ? 16 : -4, run });
    }
  };
  add(menu, "");
  return out;
}

/** The menus of what's open now, the mod or fixer on top first. */
async function openThings(game: GameId): Promise<Command[]> {
  const r = currentRoute(), out: Command[] = [];
  if (typeof r.modId === "string") {
    const mod = await library.get(game, r.modId).catch(() => null);
    if (mod) out.push(...fromMenu(`mod:${mod.id}`, mod.name, menuFor("mod", { game, mod })));
  } else if (r.modId) {
    const card = await modPage(r.modId).catch(() => null);
    if (card) out.push(...fromMenu(`gbmod:${card.id}`, card.name, menuFor("gbmod", { game, card })));
  }
  if (r.view === "library" && r.character) out.push(...fromMenu(`char:${r.character}`, r.character, menuFor("character", { game, name: r.character })));
  if (r.user) { const name = creatorOf(r.user)?.name ?? pageName(r, game); out.push(...fromMenu(`creator:${r.user}`, name, menuFor("creator", { id: r.user, name }))); }
  const list = await profiles.list(game).catch(() => []);
  const p = list.find((x) => x.id === r.profile) ?? list.find((x) => x.active);
  if (p) out.push(...fromMenu(`profile:${p.id}`, p.name, menuFor("profile", { game, id: p.id }), [], p.id === r.profile));
  return out;
}

registerCommands("shell.here", (query) => {
  const g = currentGame();
  return g && query.trim().length >= 2 ? openThings(g.id) : [];
});

/** What only a mod's right-click menu has: what it's found as, the entry's own words, and others people would type. */
const ON_A_MOD: Array<[string, string, string]> = [
  [t("Make one mod a sub-mod of another"), t("Make sub-mod of"), "submod parent child attach belong add on addon group under"],
  [t("Combine several mods into one"), t("Combine into one mod"), "merge join together"],
  [t("Share a mod as .gmod"), t("Share as .gmod"), "send friend export file"],
  [t("Change a mod's character"), t("Set character"), "wrong set assign agent move"],
  [t("Favourite a mod"), t("Favourite"), "favourites favorite star pin best keep"],
  [t("Tag a mod"), t("Tags"), "tags label category organise organize group"],
  [t("Wait for a mod's update"), t("Wait for an update"), "broken hold until author updates mute pause"],
  [t("Keep a mod out of automatic fixes"), t("Exclude from automatic fixes"), "exclude lock leave alone never fix protect"],
];

// The plain questions, each with the place that answers it. One that needs a mod to press on opens Mods and says how there.
registerCommands("shell.howto", (query) => {
  const g = currentGame();
  if (!g || query.trim().length < 2) return [];
  const inMods = (say: string, tab = "all") => () => { go({ view: "library", tab }); if (g.modCount) toast(say, "info"); };
  const how = (id: string, title: string, icon: Command["icon"], keywords: string, priority: number, where: string, run: () => void): Command =>
    ({ id: `how:${id}`, title, section: "Actions", icon, keywords: findable(title, keywords), priority, where, run });
  return [
    how("notshowing", t("A mod doesn't show in the game"), "hide", "mods skin character not isn isnt doesn doesnt don dont won wont aren arent showing working work see visible invisible appear appearing missing loading broken after update patch help problem wrong nothing changed", 12, t("Help"), () => openNotShowing()),
    how("add", t("Find and install mods"), "browse", "how to use add get download new skin skins outfit outfits help guide tutorial start begin", 9, t("Browse"), () => go("browse")),
    how("skin", t("Change a character's skin"), "shirt", "how to swap switch wear put on pick another other different outfit look costume mod", 16, t("Mods"), inMods(t("Pick a character, then turn on the skin they should wear"), "roster")),
    // a mod that is open has both in its own menu, found above
    ...(currentRoute().view === "library" && currentRoute().modId ? [] : [
      how("delete", t("Delete a mod"), "trash", "how to uninstall remove get rid of erase clear mods skin trash", 22, t("Mods"), inMods(t("Right-click a mod and pick {item}, or select it and press Del", { item: removeWords([{ source: null }]).label }))),
      how("toggle", t("Turn a mod on or off"), "power", "how to disable enable deactivate activate switch stop mods skin back to normal", 22, t("Mods"), inMods(t("Press the switch on a mod to turn it on or off"))),
    ]),
  ];
});

registerCommands("shell.hidden", async (query) => {
  if (query.trim().length < 2) return [];
  const g = currentGame(), r = currentRoute(), out: Command[] = [];
  const act = (id: string, title: string, icon: Command["icon"], keywords: string, run: () => void, more: Partial<Command> = {}) =>
    out.push({ id: `hid:${id}`, title, section: "Actions", icon, keywords: findable(title, keywords), run, ...more });
  const link = await pageLink().catch(() => null);
  if (link) act("copylink", t("Copy link to this page"), "link", "copy url address share gamebanana clipboard", () => copyLink(link), { hint: "Ctrl+Shift+C" });
  if (g) {
    const hidden = hiddenModsPref.get().length;
    if (hidden) act("mods", tn(hidden, "The mod you hid", "The {n} mods you hid"), "hide", "hidden mods not interested unhide show again bring back", () => go({ view: "browse", filters: "hidden" }), { where: t("Browse › Filters › Hidden mods") });
    for (const s of savedFilters(g.id)) act(`saved:${s.id}`, s.name, "pin", "saved filters filter set browse", () => openBrowse(g.id, s.f), { where: t("Browse › Filters › Saved filters") });
    const left = hiddenCharsPref.get()[g.id]?.length ?? 0;
    if (left) act("chars", t("Characters you hid from the roster"), "characters", "hidden characters roster unhide show again", () => go({ view: "library", tab: "roster", flag: "hidden" }), { where: t("Mods") });
    const hid = (await profiles.list(g.id).catch(() => [])).filter((p) => p.hidden).length;
    if (hid) act("profiles", tn(hid, "The profile you hid", "The {n} profiles you hid"), "hide", "hidden profiles loadout preset unhide show again bring back", () => go("profiles"), { where: t("Profiles") });
    act("hideprofile", t("Hide a profile"), "hide", "hide profiles loadout preset sidebar home remove from list declutter right click menu", () => { go("profiles"); toast(t("Right-click a profile, and pick {item}", { item: t("Hide") }), "info"); }, { where: t("Profiles"), priority: -6 });
    if ((await profiles.deleted(g.id).catch(() => [])).length) act("deletedprofiles", t("Restore a deleted profile"), "trash", "recently deleted profiles loadout preset undo bring back recover trash recycle bin", showDeleted, { where: t("Profiles") });
    if (aiShown("extra", aiShowPref.get())) act("ideas", t("Ask your chatbot for ideas"), "ai", "suggest recommend mods ai chatgpt claude ideas", () => { void ideasTask(g.id).then(askAi); });
    out.push(...fromMenu("newprofile", t("Profiles"), newProfileMenu(g.id), ["New profile from the mods on now", "New profile with no mods"]));
    out.push(...fromMenu("game", g.name, menuFor("game", { id: g.id }), ["Play", "Play without mods", "Open Mods folder", "Rescan mods", "Game settings", "Launch options"]));
    if (typeof r.modId !== "string") for (const [title, entry, words] of ON_A_MOD) {
      act(`onmod:${entry}`, title, "mods", `${words} right click menu`, () => { go({ view: "library", tab: "all" }); toast(t("Right-click a mod, or several you selected, and pick {item}", { item: entry }), "info"); }, { where: t("In a mod's right-click menu"), priority: -6 });
    }
  }
  const failed = (await queue.get().catch(() => null))?.items.filter((i) => i.state === "failed" && allGames().some((x) => x.id === i.req.game && x.modsDir)) ?? [];
  if (failed.length) act("retry", t("Retry failed ({n})", { n: failed.length }), "refresh", "downloads again failed error", () => void queue.retryMany(failed.map((i) => i.id)).catch((e) => toast(errorText(e), true)), { where: t("Downloads") });
  for (const [keys, what] of [...MOD_SHORTCUTS, ...shortcutsNow()]) {
    if (what) out.push({ id: `key:${keys}`, title: what, section: "Shortcuts", icon: "keyboard", hint: keys, keywords: findable(what, `${keys} shortcut key hotkey${/^Select/.test(english(what)) ? " select several multiple many all mods bulk at once" : ""}`), priority: -30, run: toggleHelp });
  }
  return out;
});
