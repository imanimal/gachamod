// Demo handlers for live switching (lib/api/ingame.ts): groups kept in memory, picks just remembered.
// Owner: INGAME area.
import { MENU_BINDS, type GameId, type LiveChange, type LiveGroup, type LiveInfo, type LiveMod, type MenuSettings, type ModChange, type ModEntry, type Picked } from "../api";
import { call, registerDemo } from "../tauri";
import { loadsItself } from "../games";
import { demoDb, demoWait } from "./db";
import { firstGame, firstNamed } from "./scenario";
import { liveHooks, noted, setEnabled, setFolders } from "./library";

interface Group { n: number; character: string; active: number; next: number; slots: Array<{ slot: number; modId: string }> }
const store = new Map<string, Group[]>();
const groupsOf = (game: string) => { let g = store.get(game); if (!g) { g = []; store.set(game, g); } return g; };
const modsOf = (game: string): ModEntry[] => demoDb.mods.get(game) ?? [];
const liveMod = (m: ModEntry | undefined, id: string, slot: number): LiveMod =>
  ({ modId: id, slot, name: m?.name ?? "A mod that's gone", enabled: !!(m?.enabled || m?.standby), preview: m?.preview ?? null });
const fail = (message: string, kind = "invalid") => { throw { kind, message }; };
const alls = new Map<string, boolean>();
const menus = new Map<string, MenuSettings>();
// like live.rs menu_settings: "game" without tester options reads as the window over the game
const menuOf = (game: string): MenuSettings => {
  const m = menus.get(game) ?? { style: "window", key: "F7", pad: true, binds: { ...MENU_BINDS } };
  return m.style === "game" && !allowed(game) ? { ...m, style: "window" } : m;
};
const loaded = (m: ModEntry) => m.enabled || !!m.standby;

/** Library rows of these groups follow the picks: the one showing is on, the others wait on standby. */
function syncRows(game: string, groups: Group[]): ModEntry[] {
  const byId = new Map(modsOf(game).map((m) => [m.id, m]));
  const out: ModEntry[] = [];
  for (const g of groups) {
    for (const s of g.slots) {
      const m = byId.get(s.modId);
      if (!m) continue;
      const was = `${m.enabled}${!!m.standby}`;
      const l = loaded(m);
      m.enabled = l && s.slot === g.active;
      m.standby = l && s.slot !== g.active;
      if (`${m.enabled}${m.standby}` !== was) out.push({ ...m });
    }
  }
  return out;
}

/** Live skins switched from the library (backend live::switch). */
function liveSwitch(game: string, targets: Array<[string, boolean]>): ModChange {
  const change: ModChange = { changed: [], removed: [], notes: [] };
  const want = new Map<Group, number>();
  for (const [id, on] of targets) {
    const g = groupsOf(game).find((x) => x.slots.some((s) => s.modId === id));
    const slot = g?.slots.find((s) => s.modId === id)?.slot;
    if (!g || slot === undefined) continue;
    const now = want.get(g) ?? g.active;
    if (on) want.set(g, slot); else if (now === slot) want.set(g, 0);
  }
  const touched: Group[] = [];
  for (const [g, slot] of want) {
    if (slot === g.active) continue;
    const m = modsOf(game).find((x) => x.id === g.slots.find((s) => s.slot === slot)?.modId);
    if (m && !loaded(m)) setFolders(game, [m.id], true, false);
    g.active = slot;
    touched.push(g);
  }
  change.changed = syncRows(game, touched);
  return change;
}

liveHooks.live = (game) => new Set(groupsOf(game).flatMap((g) => g.slots.map((s) => s.modId)));
liveHooks.switch = liveSwitch;
liveHooks.hide = (game, character) => {
  const g = groupsOf(game).find((x) => x.character.toLowerCase() === character.toLowerCase() && x.active !== 0);
  if (!g) return null;
  g.active = 0;
  return { changed: syncRows(game, [g]), removed: [], notes: [] };
};

// a live skin that has to show next to another (a sub-mod, a part-only mod, Keep both) stops switching and stays
// loaded as a plain mod (backend live::release and live::remove)
liveHooks.release = (game, ids) => {
  const wanted = new Set(ids);
  const out: string[] = [];
  for (const grp of groupsOf(game)) {
    for (const s of grp.slots.filter((x) => wanted.has(x.modId))) { if (grp.active === s.slot) grp.active = 0; out.push(s.modId); }
    grp.slots = grp.slots.filter((x) => !wanted.has(x.modId));
  }
  store.set(game, groupsOf(game).filter((x) => x.slots.length > 0));
  for (const m of modsOf(game)) if (wanted.has(m.id) && m.standby) { m.standby = false; m.enabled = true; }
  return out;
};

// for an Undo or a Redo (backend library/states.rs)
liveHooks.places = (game) => new Map(groupsOf(game).flatMap((g) => g.slots.map((s) => [s.modId, [g.n, s.slot] as [number, number]])));
liveHooks.putIn = (game, places) => { if (places.size) join(game, [...places].sort(([, a], [, b]) => a[0] - b[0] || a[1] - b[1]).map(([id]) => id), places); };
liveHooks.all = (game) => alls.get(game) ?? false;
liveHooks.setAll = (game, on) => { alls.set(game, on); };

/** Put mods into their characters' groups, each in the place `places` says when it's free (backend live::add_some). */
function join(g: string, ids: string[], places?: Map<string, [number, number]>): LiveChange {
  const byId = new Map(modsOf(g).map((m) => [m.id, m]));
  const groups = groupsOf(g);
  const out: LiveChange = { changed: [], skipped: [], backups: [], turnedOn: [], turnedOff: [] };
  for (const id of ids) {
    const m = byId.get(id);
    if (!m || groups.some((x) => x.slots.some((s) => s.modId === id))) continue;
    if (!m.character) { out.skipped.push({ modId: id, name: m.name, reason: "it has no character" }); continue; }
    const had = places?.get(id);
    let grp = groups.find((x) => x.character.toLowerCase() === m.character!.toLowerCase());
    if (!grp) {
      let n = had && !groups.some((x) => x.n === had[0]) ? had[0] : 1;
      while (groups.some((x) => x.n === n)) n++;
      grp = { n, character: m.character, active: 0, next: 1, slots: [] };
      groups.push(grp);
    }
    const slot = had && !grp.slots.some((s) => s.slot === had[1]) ? had[1] : grp.next;
    grp.next = Math.max(grp.next, slot + 1);
    grp.slots.push({ slot, modId: id });
    grp.slots.sort((a, b) => a.slot - b.slot);
    if (loaded(m) && grp.active === 0) grp.active = slot;
    if (!loaded(m)) out.turnedOn.push(id);
    out.changed.push(id);
  }
  if (out.turnedOn.length) setFolders(g, out.turnedOn, true, false);
  syncRows(g, groups);
  return out;
}

function info(game: string): LiveInfo {
  const mods = modsOf(game);
  const byId = new Map(mods.map((m) => [m.id, m]));
  const groups = groupsOf(game);
  const live = new Set(groups.flatMap((g) => g.slots.map((s) => s.modId)));
  const out: LiveGroup[] = groups.map((g) => ({ group: g.n, character: g.character, active: g.active, mods: g.slots.map((s) => liveMod(byId.get(s.modId), s.modId, s.slot)), waiting: false }));
  // the demo's game shows its last two live characters, so the menu has someone on screen to open on
  const onScreen = demoDb.games.find((x) => x.id === game)?.running ? groups.slice(-2).map((g) => g.n) : [];
  const byChar = new Map<string, ModEntry[]>();
  for (const m of mods) {
    if (!m.character || m.iniCount === 0) continue;
    const k = m.character.toLowerCase();
    byChar.set(k, [...(byChar.get(k) ?? []), m]);
  }
  const ready = [...byChar.values()]
    .filter((l) => l.length >= 2 && l.some((m) => !live.has(m.id)))
    .map((l) => ({ character: l[0]!.character!, mods: l.filter((m) => !live.has(m.id)).map((m) => liveMod(m, m.id, 0)) }))
    .sort((a, b) => a.character.localeCompare(b.character));
  const running = !!demoDb.games.find((g) => g.id === game)?.running;
  // with nobody in the groups, somebody without a mod is on screen
  const bare = running && !groups.length ? demoDb.characters.get(game)?.[0]?.name : undefined;
  return { groups: out, ready, running, others: bare ? [bare] : [], menu: menuOf(game), blocked: false, all: alls.get(game) ?? false, allowed: allowed(game), checked: drawnMenuOpen(game), onScreen, onScreenSure: running };
}

/** live.rs CHECKED: the games where switching in game is on by default. */
const CHECKED = ["zzz", "gi"];
/** live.rs SIMILAR: games that draw the way the checked ones do. */
const SIMILAR = ["hsr", "hi3"];
/** live.rs drawn_menu_open: the games where the menu the game draws isn't a tester option. */
const drawnMenuOpen = (game: string) => CHECKED.includes(game) || SIMILAR.includes(game);
/** live.rs allowed: the menu the game draws, in a game it is open in or any game with tester options on. */
const allowed = (game: string) => drawnMenuOpen(game) || (demoDb.settings.get("ui.testerOk") === "1" && demoDb.settings.get("ui.testing") !== "0");
function drawnMenuAllowed(game: string) {
  if (allowed(game)) return;
  const name = demoDb.games.find((g) => g.id === game)?.name ?? "this game";
  fail(`The menu the game draws is a tester option in ${name}. Turn on Tester options in Settings, Feedback and privacy to try it`);
}

export function registerIngameDemo() {
  registerDemo({
    live_info: async ({ game }) => {
      await demoWait(120);
      const g = String(game);
      // on by default where mods can change in the running game (live.rs on_start)
      if (!loadsItself(g as GameId) && !alls.has(g)) await call("live_set_all", { game: g, on: true });
      return info(g);
    },
    live_add: async ({ game, ids }) => {
      await demoWait(300);
      const g = String(game);
      return noted(g, () => {
        const out = join(g, ids as string[]);
        if (!out.changed.length && out.skipped[0]) fail(`${out.skipped[0].name} can't be switched in game: ${out.skipped[0].reason}`);
        return out;
      });
    },
    live_remove: async ({ game, ids }) => noted(String(game), async () => {
      await demoWait(250);
      const g = String(game);
      const byId = new Map(modsOf(g).map((m) => [m.id, m]));
      const wanted = new Set(ids as string[]);
      const out: LiveChange = { changed: [], skipped: [], backups: [], turnedOn: [], turnedOff: [] };
      for (const grp of groupsOf(g)) {
        for (const s of grp.slots.filter((x) => wanted.has(x.modId))) {
          const m = byId.get(s.modId);
          if (m && loaded(m) && grp.active !== s.slot) out.turnedOff.push(s.modId);
          if (grp.active === s.slot) grp.active = 0;
          out.changed.push(s.modId);
        }
        grp.slots = grp.slots.filter((x) => !wanted.has(x.modId));
      }
      store.set(g, groupsOf(g).filter((x) => x.slots.length > 0));
      if (out.turnedOff.length) setFolders(g, out.turnedOff, false, false);
      for (const m of modsOf(g)) if (out.changed.includes(m.id) && m.standby) { m.enabled = true; m.standby = false; }
      return out;
    }),
    live_set_all: async ({ game, on }) => noted(String(game), async () => {
      const g = String(game);
      alls.set(g, !!on);
      const none: LiveChange = { changed: [], skipped: [], backups: [], turnedOn: [], turnedOff: [] };
      // off takes every character out (live.rs set_all)
      if (!on) {
        const ids = groupsOf(g).flatMap((x) => x.slots.map((s) => s.modId));
        return ids.length ? call<LiveChange>("live_remove", { game: g, ids }) : none;
      }
      const live = new Set(groupsOf(g).flatMap((x) => x.slots.map((s) => s.modId)));
      const ids = modsOf(g).filter((m) => m.character && m.iniCount > 0 && !m.parent && !live.has(m.id)).map((m) => m.id);
      if (!ids.length) return none;
      try { return await call<LiveChange>("live_add", { game: g, ids }); } catch { return none; }
    }),
    live_menu_set: async ({ game, menu }) => {
      await demoWait(120);
      const m = menu as MenuSettings;
      if (m.style === "game" && menuOf(String(game)).style !== "game") drawnMenuAllowed(String(game));
      if (!/^((Ctrl|Alt|Shift|Win)\+)*(F\d+|[A-Z0-9]|Num\d|Up|Down|Left|Right|Home|End|PageUp|PageDown|Insert|Delete|Space)$/.test(m.key)) fail(`${m.key} can't open the menu. Try F7`);
      // like live.rs checked_binds: a thing left out keeps its keys, and a key does one thing
      const binds = { ...menuOf(String(game)).binds, ...m.binds };
      const all = Object.values(binds).flat();
      const twice = all.find((k, i) => all.indexOf(k) !== i);
      if (twice) fail(`${twice} already does something else in the menu. Pick another key`);
      menus.set(String(game), { ...m, binds });
      return menuOf(String(game));
    },
    // the menu window: the demo shows it for the first game, with a character made live so there is something to see
    overlay_game: async () => {
      // `?game=nte#overlay`: over that game
      const g = (firstNamed ? firstGame as GameId : null) ?? demoDb.games[0]?.id;
      if (!g || loadsItself(g)) return g ?? null;
      const groups = groupsOf(g);
      const first = info(g).ready[0];
      if (!groups.length && first) {
        groups.push({ n: 1, character: first.character, active: 1, next: first.mods.length + 1, slots: first.mods.map((m, i) => ({ slot: i + 1, modId: m.modId })) });
        setFolders(g, first.mods.map((m) => m.modId), true, false);
        syncRows(g, groups);
      }
      return g;
    },
    overlay_hide: async () => {},
    overlay_seen: async () => {},
    overlay_clicked: async () => {},
    overlay_profile: async ({ id }) => call("profile_activate", { id }),
    // the demo has one window, so there is no other one to bring forward
    overlay_open_app: async () => { fail("That page is in the main gachamod window, which the demo doesn't have"); },
    app_restart_admin: async () => { fail("The demo can't restart as administrator"); },
    // the menu is open, so the game runs
    overlay_pick: async ({ game, group, slot }) => ({ ...await call<Picked>("live_pick", { game, group, slot }), send: true }),
    live_pick: async ({ game, group, slot }) => {
      await demoWait(150);
      const g = String(game);
      const grp = groupsOf(g).find((x) => x.n === Number(group));
      if (!grp) fail("That character doesn't switch in game any more", "gone");
      const s = grp!.slots.find((x) => x.slot === Number(slot));
      const shown = grp!.slots.find((x) => x.slot === grp!.active);
      const m = s ? modsOf(g).find((x) => x.id === s.modId) : undefined;
      if (Number(slot) !== 0 && !m) fail("That mod doesn't switch in game any more", "gone");
      const reload = !!m && !loaded(m);
      // the same as turning that skin on (or the one showing off) in the library
      if (s) setEnabled(g, [s.modId], true, false);
      else if (shown) setEnabled(g, [shown.modId], false, false);
      return { reload, send: !!demoDb.games.find((x) => x.id === g)?.running };
    },
  });
}
