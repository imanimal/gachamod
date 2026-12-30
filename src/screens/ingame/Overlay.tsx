// The menu shown over a running game (src-tauri overlay.rs): its own window, opened with the menu key or by pressing
// both sticks of a controller. It has four tabs.
// My mods: one narrow column on the left, away from the character in the game, with the characters, a search above them
// and the toggles of what the picked one wears below them. The rest is that character's mods, all in one grid sized so
// they fit (OverlayTiles.tsx), or one mod's details in its place (OverlayDetail.tsx). A click on a mod shows it alone, a click on the one
// that is on turns it off, and Shift+click, Shift+Enter or its right-click menu puts it next to the others. The menu
// closes or stays open by its "Close after picking" setting along the bottom. Everything has a right-click menu.
// Keys: the toggle keys of the mods showing now, each one a button that rebinds it (OverlayKeys.tsx). The key list's
// own key (F8) opens the menu here.
// Browse: the app's own GameBanana browser (browse/GbBrowser.tsx), whole: every sort and filter, the character row,
// more mods as the list scrolls, a mod's page with its files, and creators' pages.
// Downloads: the app's Downloads screen.
// The window has pages of its own (lib/store.ts), so the app's parts work here as they are: a tab is a view, a mod's
// page is a route. A page only the app has (Settings) opens in gachamod's own window.
// In a browser, #overlay shows it with the demo data. Owner: INGAME area.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { app as appApi, errorText, games as gamesApi, hotkeys, library, settings, skinMenu, switcher, type GameId, type GameState, type LiveInfo, type ModEntry, type ModKeyList } from "../../lib/api";
import { installGamepad, moveFocus } from "../../lib/gamepad";
import { padFresh, usePadHints, type PadKeys as PadButtons } from "../../lib/pad";
import { installUndoKeys, record } from "../../lib/history";
import { useModHealth } from "../../lib/fixes";
import { useMarks, useToFix } from "../fixes/found";
import type { Mark } from "../fixes/marks";
import { ProblemsNow } from "../fixes/ProblemsNow";
import { updateLine } from "../fixes/words";
import { Problems } from "../library/Problems";
import { CodeAskHost } from "../library/CodeAsk";
import { FeedbackHost } from "../settings/Feedback";
import { MOD_CARD, problemsRoute } from "../library/problemsPlace";
import { stops, sentences, t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import "../../lib/places";
import { pref } from "../../lib/prefs";
import { useAdult } from "../../lib/adult";
import { sayDownload } from "../downloads/nextStep";
import { sayGameNews } from "../home/gameNews";
import { sayInstall, sayOthers } from "../library/installSays";
import { briefNotes } from "../library/data";
import { modAdult } from "../library/Preview";
import { loadsItself } from "../../lib/games";
import { useGameSwitch } from "../../lib/gameSwitch";
import { useProgress } from "../../lib/progress";
import { back, consumeRoute, currentRoute, go, onApp, patchGame, refreshGames, reloadKeyOf, replaceRoute, setGame, useBadges, useGameId, useGames, useRoute, type Route } from "../../lib/store";
import { held, listen } from "../../lib/tauri";
import { applyGameTheme } from "../../lib/theme";
import { background, opened as pageOpened, stillBusy } from "../../lib/clickWait";
import { ContextMenuHost, menuForFocus, menuHandler, menuIsOpen, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { ErrorBoundary } from "../../ui/ErrorBoundary";
import { Icon } from "../../ui/Icon";
import { Badge, Button, Checkbox, IconButton, SearchField, Confirm, Segmented, Spinner, Waiting } from "../../ui/kit";
import { PadHint, PadKeys } from "../../ui/Pad";
import { Portrait } from "../../ui/Portrait";
import { installQuietBars } from "../../ui/quietBars";
import { Toasts, toast } from "../../ui/toast";
import { CreatorPage } from "../browse/CreatorPage";
import { GbBrowser } from "../browse/GbBrowser";
import { OnlineOverlays } from "../browse/OnlineOverlays";
import { openGbMod, openWithFilters } from "../browse/state";
import { Downloads } from "../downloads/Downloads";
import { ShareFill } from "../downloads/ShareBar";
import { boundAction, isNewSkin, liveNow, markShown, newSkinTip, reloadLive, useLive } from "./data";
import { useKeyList } from "./KeyListParts";
import { ModDetail } from "./OverlayDetail";
import { KeysTab } from "./OverlayKeys";
import { ReportDialog } from "./OverlayReport";
import { TogglePanel } from "./OverlayToggles";
import { NoneTile, Tile, tileOutfit, useFit, type TileState } from "./OverlayTiles";
import { noneOf, NOBODY, onScreenNames, OTHER, pickedBefore, recent, touch, useMods, whoTip, type Seen, type Who } from "./overlayWho";
import { wanted, Wishes, type Wish } from "./wishes";
import { HotkeyAsk } from "../profiles/HotkeyAsk";
import { fieldMenu } from "../../shell/globalInput";
import { autoReloadPref, reloadInGame } from "../../lib/reload";
import { useDescKeys } from "./keyDesc";
import { lastSwitch, noted } from "./lastSwitch";
import { useLookThrough } from "./lookThrough";
import { moveToggles, offStart } from "./toggles";
import { hereBefore, hereNow, keylessOf } from "./keyParts";
import { follow } from "./followScreen";
import { ProfilesTab } from "./OverlayProfiles";
import { notLoadedTip, reloadLine, useModsReload } from "./reloadLine";
import "../characters/characters.css";
import "../library/library.css";
import "./overlay.css";

// Keys has no page of its own in the app: it shows over whatever page the menu is on, until another tab or page opens
type Tab = "mine" | "keys" | "profiles" | "problems" | "browse" | "downloads";
const TABS: Tab[] = ["mine", "keys", "profiles", "problems", "browse", "downloads"];
const ROUTE_OF: Record<Exclude<Tab, "keys" | "profiles">, Route> = { mine: { view: "library" }, problems: problemsRoute(), browse: { view: "browse" }, downloads: { view: "downloads" } };
/** The tab a page shows in, or null for a page only the app's own window has. */
const tabOf = (r: Route): Tab | null => (r.view === "library" ? (r.tab === "problems" ? "problems" : r.tab === "updates" || r.tab === "archive" ? null : "mine") : r.view === "browse" ? "browse" : r.view === "downloads" ? "downloads" : null);

// the settings along the bottom of the menu
/** A skin that shows at once closes the menu and leaves the game in front. */
const closePref = pref<boolean>("overlay.closeAfterPick", true, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));
/** How much the menu's background covers the game, in percent. */
const COVER = ["100", "85", "70"] as const;
type Cover = (typeof COVER)[number];
const coverPref = pref<Cover>("overlay.background", "85", (r) => COVER.find((c) => c === r), (v) => v);

/** The toggles have the whole left column instead of the lower part of it. */
const tallPref = pref<boolean>("overlay.togglesTall", false, (r) => r === "1", (v) => (v ? "1" : "0"));
/** The toggles are down to their title, and the characters have the column. */
const foldedPref = pref<boolean>("overlay.togglesFolded", false, (r) => r === "1", (v) => (v ? "1" : "0"));
/** From this many toggles on, there is a button for that. */
const TALL_FROM = 7;

const NO_MODS: ModEntry[] = [];

/** Tell the backend once the menu is on screen, after the frame that draws it. A window that gets no frames counts too. */
function tellSeen() {
  let told = false;
  const tell = () => { if (!told) { told = true; void skinMenu.seen().catch(() => {}); } };
  requestAnimationFrame(() => requestAnimationFrame(tell));
  window.setTimeout(tell, 400);
}

export function Overlay() {
  const [game, setMenuGame] = useState<GameId | null>(null);
  const [opened, setOpened] = useState(0);
  /** The tab the menu was opened on: the key list's own key opens it on Keys. */
  const [openTab, setOpenTab] = useState<"keys" | null>(null);
  /** The menu lies over the middle of the game, where the character is (overlay.rs `place`). */
  const [covers, setCovers] = useState(true);
  const games = useGames();
  const current = useGameId();
  const state = games.find((g) => g.id === game) ?? null;
  /** The menu was open once. What is wrong with the mods is looked up from then on: before that the game is starting. */
  const [seen, setSeen] = useState(() => document.hasFocus());
  useEffect(() => { const f = () => setSeen(true); window.addEventListener("focus", f); return () => window.removeEventListener("focus", f); }, []);

  useEffect(() => {
    // the window is see-through (overlay.rs); in a browser the demo draws a plain backdrop where the game would be
    document.documentElement.classList.add("ov-window");
    if (!("__TAURI_INTERNALS__" in window)) document.documentElement.classList.add("ov-demo");
    void refreshGames();
    // the first press can come before this page listens
    tellSeen();
    void skinMenu.game().then((g) => { if (g) setMenuGame(g); });
    const offs = [
      held(listen<{ game: GameId; tab?: "keys"; covers?: boolean }>("overlay-open", (p) => {
        // it may be a controller that opened it, and what the hands were on the last time is old
        padFresh();
        void refreshGames();
        setCovers(p.covers ?? true);
        setMenuGame(p.game); setOpenTab(p.tab === "keys" ? "keys" : null); void reloadLive(p.game); setOpened((n) => n + 1);
        tellSeen();
      })),
      // the game saved a change in who is on screen while the menu shows (overlay.rs on_screen_changed)
      held(listen<{ game: GameId }>("overlay-here", (p) => void reloadLive(p.game))),
      // what the backend says. A mod downloaded here, or with gachamod's own window closed, is this window's: it goes on and into the
      // game from here, with the message that window would show. What that window downloaded only shows
      held(appApi.onToast((p) => {
        if (p.news) { sayGameNews(p.text, p.news); return; }
        if (p.menu ? sayInstall(p) : p.open && !p.bad) { if (!p.menu) sayOthers(p); return; }
        sayDownload(p);
      })),
      installUndoKeys(),
      // which games run, and how: what an install still needs goes by it (lib/reload.ts)
      held(gamesApi.onState((p) => patchGame(p.game, { running: p.running, hung: false, now: null }))),
      held(gamesApi.onNow((p) => patchGame(p.game, { now: p.now }))),
    ];
    return () => offs.forEach((f) => f());
  }, []);
  useEffect(() => { applyGameTheme(state); }, [state?.id, state?.theme, state?.accent]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => installQuietBars(), []);
  // the browser, a mod's page and Downloads read the app-wide current game: here it is the game the menu is open for
  useEffect(() => { if (game && current !== game && games.some((g) => g.id === game)) setGame(game); }, [game, current, games]);
  // the AI helper is in the app's own window
  useEffect(() => onApp((e) => { if (e.type === "ai" && game) skinMenu.openInApp(game, null, e.task).catch((err) => toast(errorText(err), true)); }), [game]);

  return (
    <>
      {!game ? <div className="ov"><div className="ov-wait"><Waiting what={t("Finding the game this menu is for")} /></div></div> : <>
      {seen && <ProblemsNow key={`wrong-${game}`} game={game} />}
      <Menu key={game} game={game} state={state} opened={opened} openTab={openTab} covers={covers} />
      {games.length > 0 && <ErrorBoundary where={t("Online")} quiet><OnlineOverlays /></ErrorBoundary>}
      <HotkeyAsk />
      <CodeAskHost />
      <ErrorBoundary where={t("Feedback")} quiet><FeedbackHost /></ErrorBoundary>
      <ContextMenuHost />
      </>}
      {/* also before the menu was ever open: an install that finishes then is said once it is */}
      <Toasts />
    </>
  );
}

function Menu({ game, state, opened, openTab, covers }: { game: GameId; state: GameState | null; opened: number; openTab: "keys" | null; covers: boolean }) {
  const info = useLive(game);
  const [mods, reloadMods, modsError] = useMods(game, opened);
  const health = useModHealth(game), marks = useMarks(game);
  const { left: toFix, fresh: newProblems } = useToFix(game);
  const adult = useAdult();
  const kl = useKeyList(game, opened);
  // a game that loads its mods itself has no key list, and its switcher shows a change without a reload
  const itself = loadsItself(game);
  /** Its mods only change at its next start: nothing in the running game switches them. */
  const [atStart, setAtStart] = useState(itself);
  /** The mods that are on and that the running game won't take, and the ones it's still loading. */
  const [notIn, setNotIn] = useState<ReadonlySet<string>>(new Set());
  const [coming, setComing] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    if (!itself) return;
    // a change takes the game a moment, and the first mods of a run ten seconds or more: asked until none is on its way
    let live = true, timer = 0;
    const look = (n: number) => void switcher.status(game).then((s) => {
      if (!live) return;
      setAtStart(!s.live);
      setNotIn(new Set(s.out.map((m) => m.id)));
      if (n) setComing(new Set(s.coming.map((m) => m.id)));
      if (n < 2 || s.coming.length) timer = window.setTimeout(() => look(n + 1), n < 2 ? 1500 : 2500);
    }, () => {});
    look(0);
    return () => { live = false; window.clearTimeout(timer); };
  }, [game, opened, itself, mods]);
  const keysOn = !itself && (kl.list?.settings.on ?? true);
  const tabList = keysOn ? TABS : TABS.filter((x) => x !== "keys");
  const tabsRef = useRef(tabList);
  tabsRef.current = tabList;
  // the menu's keys as the player picked them (Settings, In game, Switch skins in game)
  // the Keys tab follows the game on its own (keyParts.ts), also after the player moved in the menu
  const onNow = useMemo(() => hereNow(info), [info]);
  const before = useMemo(() => hereBefore(info), [info]);
  const keyless = useMemo(() => keylessOf(mods, kl.list?.mods), [mods, kl.list]);
  const bindsRef = useRef(info?.menu.binds);
  bindsRef.current = info?.menu.binds;
  const route = useRoute();
  /** The page Keys was picked on: Keys shows while that page does, so any page opened after it leaves Keys. */
  const [keysAt, setKeysAt] = useState<Route | null>(null);
  /** The same for Profiles. */
  const [profilesAt, setProfilesAt] = useState<Route | null>(null);
  const tab: Tab = keysOn && keysAt === route ? "keys" : profilesAt === route ? "profiles" : tabOf(route) ?? "mine";
  const tabRef = useRef(tab);
  tabRef.current = tab;
  /** How many downloads are running or waiting, or failed when none are, for the tab's name (OnlineOverlays counts). */
  const dl = useBadges().downloads;
  const downloading = dl?.tone === "run" ? dl.count ?? 0 : 0;
  const failed = dl?.tone === "bad" ? dl.count ?? 0 : 0;
  const [q, setQ] = useState("");
  const [sel, setSel] = useState<string | null>(null);
  const wishes = useRef<Wishes>(null!);
  wishes.current ??= new Wishes();
  const wished = useSyncExternalStore(wishes.current.subscribe, () => wishes.current.version);
  /** The running game loads a change, whoever made it. */
  const going = useGameSwitch(game), goingPart = useProgress(!!going && "switcher_shown");
  const [note, setNote] = useState<{ text: string; bad?: boolean; waits?: boolean } | null>(null);
  const reload = useModsReload(game);
  // what was said about waiting for it is old once it is done
  useEffect(() => { if (reload?.phase === "done") setNote((n) => (n?.waits ? null : n)); }, [reload]);
  /** The question before toggles go back to how the mods start. */
  const [resetting, setResetting] = useState<{ name: string; n: number; mods: Array<{ m: ModKeyList; to: Record<string, number> }> } | null>(null);
  // what was said about waiting for it is old once it is done
  useEffect(() => { if (reload?.phase === "done") setNote((n) => (n?.waits ? null : n)); }, [reload]);
  /** The focused tile can turn on next to the others (Shift+Enter), for the hint along the bottom. */
  const [shiftOk, setShiftOk] = useState(false);
  /** Said along the bottom while a new skin has the pointer or the focus. */
  const [hint, setHint] = useState<string | null>(null);
  const closeAfter = closePref.use();
  const cover = coverPref.use();
  const onPad = usePadHints();
  /** `back`: it was opened on Problems, which Back returns to. */
  const [detail, setDetail] = useState<{ mod: ModEntry; back?: boolean } | null>(null);
  const closeDetail = useCallback(() => { const b = detailRef.current?.back; setDetail(null); if (b) go(problemsRoute()); }, []);
  const root = useRef<HTMLDivElement>(null);
  // while a toggle changes, the side of the menu over the character clears: everything right of the toggles' column
  const look = useLookThrough(covers && (tab === "keys" || tab === "mine"));
  const lookRef = useRef(look);
  lookRef.current = look;
  useLayoutEffect(() => {
    const keep = root.current?.querySelector<HTMLElement>(".ov-keep");
    if (look.on && keep && root.current) root.current.style.setProperty("--keep", `${Math.round(keep.getBoundingClientRect().right - root.current.getBoundingClientRect().left)}px`);
  }, [look.on]);
  useEffect(() => { if (tab !== "keys" && tab !== "mine") look.end(); }, [tab]); // eslint-disable-line react-hooks/exhaustive-deps
  const close = useCallback(() => { wishes.current.hurry(); void skinMenu.hide(game); }, [game]);
  // its key closes the menu without a word to this page
  useEffect(() => { const f = () => wishes.current.hurry(); window.addEventListener("blur", f); return () => window.removeEventListener("blur", f); }, []);
  const detailRef = useRef(detail);
  detailRef.current = detail;
  // a page opened over it (a message's button, Alt+Left) leaves it
  useEffect(() => { if (tab !== "mine") setDetail(null); }, [tab]);
  /** The profile that is open on Profiles. */
  const [editing, setEditing] = useState<number | null>(null);
  const editingRef = useRef(editing);
  editingRef.current = tab === "profiles" ? editing : null;
  // another tab, character, creator or mod: what it loads is its own wait, not the press's
  useLayoutEffect(pageOpened, [tab, route, sel, detail?.mod.id, editing]);
  /** The Keys tab's search when a mod's Toggles tag opened it. */
  const [keysQ, setKeysQ] = useState("");
  const setTab = useCallback((next: Tab) => {
    setDetail(null);
    setKeysQ("");
    if (next === "keys") { setProfilesAt(null); setKeysAt(currentRoute()); return; }
    setKeysAt(null);
    if (next === "profiles") { setProfilesAt(currentRoute()); return; }
    setProfilesAt(null);
    go(ROUTE_OF[next]);
  }, []);
  const openKeySettings = useCallback(() => {
    skinMenu.openInApp(game, { view: "settings", section: "keylist" }).catch((e) => toast(errorText(e), true));
  }, [game]);
  /** A mod's Toggles tag: its keys on the Keys tab, or the key list's settings while the key list is off. */
  const keysOf = (m: ModEntry) => {
    if (!keysOn) { openKeySettings(); return; }
    setTab("keys");
    setKeysQ(m.name);
  };
  /** Esc, B and the Back button: out of a name being typed, a mod's details or a profile, back from a creator's page to the
   *  mods, else close the menu. */
  const leave = useCallback(() => {
    const r = currentRoute(), a = document.activeElement;
    // (Esc in the field itself never gets here)
    if (a?.classList.contains("name-field")) a.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    else if (detailRef.current) closeDetail();
    else if (editingRef.current !== null) setEditing(null);
    // cards picked on Problems: first they are let go
    else if (root.current?.querySelector(".ov-problems .pick-clear")) root.current.querySelector<HTMLElement>(".ov-problems .pick-clear")!.click();
    else if (r.view === "browse" && r.user) { if (!back()) go({ view: "browse" }); }
    else close();
  }, [close, closeDetail]);

  /** The tile the menu put the focus on by itself. While the focus is still there, the player hasn't moved in the menu. */
  const autoFocus = useRef<HTMLElement | null>(null);
  /** The tile the menu opens on: the skin that shows, else the first one. */
  const skinTile = () => [".ov-pane .ov-tile.on", ".ov-pane .ov-grid .ov-tile", ".ov-pane .ov-tile"].map((s) => root.current?.querySelector<HTMLElement>(s)).find((el) => !!el);
  /** The menu is moving the focus itself: a character in the list that gets it that way isn't picked by the player. */
  const byItself = useRef(false);
  const putFocus = (el: HTMLElement | null | undefined) => {
    // nothing to go to (a character without mods has no tiles): the focus stays, and so does whose it is
    if (!el) return;
    byItself.current = true;
    el.focus();
    byItself.current = false;
    autoFocus.current = el;
  };
  /** The player hasn't picked a character, opened a mod, typed or moved the focus since the menu opened. */
  const untouched = () => {
    const a = document.activeElement;
    return selRef.current === null && !detailRef.current && (!a || a === document.body || a === autoFocus.current);
  };
  // Who is on screen each time the menu opens: first what is known, then the game's answers, the first of them about a
  // second later (followScreen.ts says which ones count once the player has moved in the menu).
  const [seenNow, setSeenNow] = useState<Seen>({ here: [], lead: [] });
  const hereAt = useRef<{ opened: number; info: LiveInfo | null; answered: boolean }>({ opened: -1, info: null, answered: false });
  /** The character the game was last sure of: alone on screen, or seen last with nobody on screen as the menu opened. */
  const sure = useRef<string | null>(null);
  useEffect(() => {
    const h = hereAt.current;
    const next = onScreenNames(info);
    const take = () => setSeenNow((was) => (was.here.join("\n") === next.here.join("\n") && was.lead.join("\n") === next.lead.join("\n") ? was : next));
    const alone = next.here.length === 1 ? next.here[0]! : null;
    if (h.opened !== opened) {
      const was = sure.current;
      hereAt.current = { opened, info, answered: false };
      autoFocus.current = null;
      sure.current = alone ?? (next.here.length ? null : next.lead[0] ?? null);
      take();
      // the menu comes back on the character it was left on, unless the player swapped to another one meanwhile
      if (was && sure.current && was !== sure.current && !detail && !q.trim()) setSel(null);
      return;
    }
    if (!info || info === h.info) return;
    const swapped = alone !== null && sure.current !== null && alone !== sure.current;
    if (alone) sure.current = alone;
    const first = !h.answered && !!info.onScreenSure && next.here.length > 0;
    const does = follow({ touched: !untouched(), swapped, first, held: wishes.current.any || !!detail || !!q.trim() });
    if (does === "stay") return;
    h.info = info;
    h.answered ||= first;
    take();
    if (does === "order") return;
    setSel(null);
    // the focus goes along, onto the new character's skin that shows
    window.setTimeout(() => putFocus(skinTile()), 80);
  }, [opened, info]); // eslint-disable-line react-hooks/exhaustive-deps
  const { here, lead } = seenNow;

  // a key without Ctrl or Alt that opens the menu or the key list is a letter while the player types one: Windows would close
  // the menu with it, and the game would get the rest of the word
  const letterKey = [info?.menu.key, kl.list?.settings.key].some((k) => k?.length === 1);
  useEffect(() => {
    if (!letterKey) return;
    let paused = false;
    const put = (on: boolean) => { if (on !== paused) { paused = on; void hotkeys.pause(on).catch(() => {}); } };
    const look = () => put(document.hasFocus() && isTextField(document.activeElement));
    const at = ["focus", "blur", "focusin", "focusout"] as const;
    // (a field that loses the focus still has it during the event)
    const later = () => window.setTimeout(look, 0);
    at.forEach((e) => window.addEventListener(e, later));
    return () => { at.forEach((e) => window.removeEventListener(e, later)); put(false); };
  }, [letterKey]);

  const hereKey = `${here.join("\n")}|${lead.join("\n")}`;

  const known = useMemo<Who[]>(() => {
    if (!info || !mods) return [];
    const byId = new Map(mods.map((m) => [m.id, m]));
    const live = new Set(info.groups.flatMap((g) => g.mods.map((m) => m.modId)));
    const names = new Map<string, Who>();
    // the order stays while the player is in the menu, the mark always says what is true now
    const now = info.onScreenSure ? onScreenNames(info).here : [];
    const at = (name: string) => { let w = names.get(name); if (!w) { w = { name, group: null, mods: [], showing: null, here: now.includes(name) }; names.set(name, w); } return w; };
    for (const g of info.groups) {
      const w = at(g.character);
      w.group = g;
      w.showing = g.mods.find((m) => m.slot === g.active)?.name ?? null;
    }
    for (const m of mods) if (!live.has(m.id)) at(m.character || OTHER).mods.push(m);
    // on screen without any mod
    for (const name of here) if (info.others?.includes(name)) at(name);
    for (const w of names.values()) {
      // by name, not by what is on: a mod stays in its place when it's picked
      w.mods.sort((a, b) => a.name.localeCompare(b.name));
      w.showing ??= w.mods.find((m) => m.enabled && byId.has(m.id))?.name ?? null;
    }
    const order = recent(game);
    const rank = (w: Who) => { const i = order.indexOf(w.name); return i < 0 ? order.length : i; };
    // the characters on screen first (or the one seen last), then the ones played last
    const seen = (w: Who) => { const i = lead.indexOf(w.name); return i < 0 ? lead.length : i; };
    return [...names.values()].sort((a, b) => Number(a.name === OTHER) - Number(b.name === OTHER) || seen(a) - seen(b) || rank(a) - rank(b) || a.name.localeCompare(b.name));
  }, [info, mods, game, opened, hereKey]); // eslint-disable-line react-hooks/exhaustive-deps

  /** The same with what the player just asked for: that shows from the click on, whatever is still on its way. */
  const everyone = useMemo(() => known.map((w) => {
    const asked = wishes.current.of(w.name);
    if (!asked.length) return w;
    const at = (slot: number) => w.group?.mods.find((m) => m.slot === slot);
    const { slot, on, way } = wanted({ slot: w.group?.active ?? 0, on: new Set(w.mods.filter((m) => m.enabled).map((m) => m.id)) }, asked, (s) => at(s)?.modId, wishes.current.clash);
    const same = slot === w.group?.active;
    const list = w.mods.map((m) => (m.enabled === on.has(m.id) ? m : { ...m, enabled: on.has(m.id) }));
    return { ...w, way, mods: list, group: w.group && { ...w.group, active: slot, waiting: same && w.group.waiting, coming: same && w.group.coming }, showing: at(slot)?.name ?? list.find((m) => m.enabled)?.name ?? null };
  }), [known, wished]); // eslint-disable-line react-hooks/exhaustive-deps

  /** The characters on screen (or the one seen last), then the others as they were played last, for the Keys tab (read
   *  again each time the menu opens). */
  const order = useMemo(() => [...lead, ...recent(game)], [game, opened, hereKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const selRef = useRef(sel);
  selRef.current = sel;
  const words = q.trim().toLowerCase();
  const shown = useMemo(() => {
    if (!words) return everyone;
    const hit = (s: string) => s.toLowerCase().includes(words);
    return everyone.filter((w) => hit(w.name) || w.mods.some((m) => hit(m.name) || m.tags.some(hit)) || w.group?.mods.some((m) => hit(m.name)));
  }, [everyone, words]);
  const who = shown.find((w) => w.name === sel) ?? shown[0] ?? null;
  const loading = info === null || mods === null;
  // Which of the character's mods change the same parts, read before it is needed: turning one on takes the mark off those
  // at once, and off no other.
  const clashes = useRef(new Map<string, ReadonlySet<string>>()), oneSkin = useRef(true);
  const ofWho = JSON.stringify([who?.mods.map((m) => m.id) ?? [], who?.group?.mods.map((m) => m.modId) ?? []]);
  useEffect(() => {
    const [mine, skins] = JSON.parse(ofWho) as [string[], string[]], all = [...mine, ...skins];
    if (mine.length && all.length > 1) background(() => {
      settings.get(`${game}.oneSkin`).then((v) => { oneSkin.current = v !== "0"; }).catch(() => {});
      for (const id of mine) library.overlapping(game, [id], all.filter((o) => o !== id)).then((l) => clashes.current.set(id, new Set(l))).catch(() => {});
    });
  }, [game, ofWho]);
  wishes.current.clash = (a, b) => oneSkin.current && (clashes.current.get(a)?.has(b) ?? clashes.current.get(b)?.has(a) ?? true);
  // a pick the backend still holds (the game reads its mods): look again until it is in
  useEffect(() => {
    if (!info?.groups.some((g) => g.coming)) return;
    const timer = window.setTimeout(() => background(() => void reloadLive(game)), 700);
    return () => window.clearTimeout(timer);
  }, [game, info]);
  /** The mods the picked character wears that have toggles, for the list under the characters. A skin that switches in
   *  game counts from the pick on: the key list hears of it a moment later. */
  const worn = !who || !keysOn ? [] : (kl.list?.mods ?? []).filter((m) => (m.character || OTHER).toLowerCase() === who.name.toLowerCase()).flatMap((m) => {
    const slot = who.group?.mods.find((x) => x.modId === m.modId)?.slot;
    return slot === undefined ? (m.showing ? [m] : []) : slot === who.group!.active ? [{ ...m, showing: true }] : [];
  });
  const wornDesc = useDescKeys(worn, game);
  const toggleCount = worn.reduce((n, m) => n + m.rows.length, 0);
  const folded = foldedPref.use();
  const tall = tallPref.use() && toggleCount >= TALL_FROM && !folded;
  /** The character's mods, the ones that switch at once first. */
  const all = who ? [...(who.group?.mods ?? []), ...who.mods].filter((m) => !words || who.name.toLowerCase().includes(words) || m.name.toLowerCase().includes(words)) : [];
  const [pane, fit] = useFit<HTMLElement>(all.length, `${tab}|${loading}|${who?.name}|${detail?.mod.id}`);
  const auto = autoReloadPref(game);
  const autoOn = auto.use();
  const reloadsItself = autoOn && !info?.blocked;

  // It opens as it was left: the tab, the page, where it was scrolled to, a search and a mod's details. The first time
  // that is My mods. The key list's own key opens it on Keys. Only what it said along the bottom is old by then.
  const first = useRef(true);
  useEffect(() => {
    setNote(null);
    setHint(null);
    if (first.current) go({ view: "library" });
    if (openTab === "keys") { setProfilesAt(null); setKeysAt(currentRoute()); }
    if (!first.current && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      root.current?.animate([{ opacity: 0, transform: "translateX(-10px)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: "ease-out" });
    }
    first.current = false;
  }, [opened]); // eslint-disable-line react-hooks/exhaustive-deps
  // a tile that goes away (another character, tab or a mod's details) sends no mouseleave or blur
  useEffect(() => setHint(null), [tab, who?.name, detail]);

  // Pages the app's parts ask for (a card's Installed tag, a character's name, a toast's button). A mod of the
  // library opens its details here. A character opens their skins, or their mods on GameBanana when there are none.
  // A page only the app has opens in gachamod's own window.
  useEffect(() => {
    if (route.view === "library" && typeof route.modId === "string") {
      if (loading) return;
      const id = route.modId;
      const m = mods.find((x) => x.id === id);
      const w = m && everyone.find((x) => x.mods.some((y) => y.id === id) || x.group?.mods.some((y) => y.modId === id));
      const back = route.tab === "problems";
      if (m) { setQ(""); setSel(w?.name ?? null); setDetail({ mod: m, back }); }
      if (back && m) replaceRoute({ view: "library" }); else consumeRoute(["modId", "character"]);
      return;
    }
    if (route.view === "library" && route.character) {
      if (loading) return;
      const name = route.character;
      const w = everyone.find((x) => x.name.toLowerCase() === name.toLowerCase());
      if (w) { setQ(""); setDetail(null); setSel(w.name); replaceRoute({ view: "library" }); }
      else { openWithFilters(game, { character: name }); replaceRoute({ view: "browse" }); }
      return;
    }
    if (tabOf(route)) return;
    skinMenu.openInApp(game, route).catch((e) => toast(errorText(e), true));
    if (!back()) replaceRoute({ view: "library" });
  }, [route, loading, mods, everyone, game]);
  useEffect(() => {
    if (loading) return;
    const timer = window.setTimeout(() => {
      const a = document.activeElement;
      if (a && a !== document.body && root.current?.contains(a)) return;
      putFocus(skinTile() ?? root.current?.querySelector<HTMLElement>(".ov-tile, .ov-who, .ov-empty .btn"));
    }, 80);
    return () => window.clearTimeout(timer);
  }, [opened, loading]); // eslint-disable-line react-hooks/exhaustive-deps
  // Problems, Browse and Downloads: the focus goes to the first card or row once one shows (the tile that had it is gone), unless
  // the player put it somewhere meanwhile
  const pageKey = tab === "browse" ? `browse:${route.user ?? ""}` : tab;
  // the page's DOM changes say when a card arrives, however slow GameBanana is; loading skeletons can't take focus
  useEffect(() => {
    if (tab !== "browse" && tab !== "downloads" && tab !== "problems") return;
    const host = root.current;
    if (!host) return;
    const sel = tab === "browse" ? ".ov-page .gb-card:not(.gb-card-skel)" : tab === "problems" ? ".ov-page .fix-grid .mod-card-hit" : ".ov-page .dl-item button, .ov-page button";
    const tryFocus = () => {
      const a = document.activeElement;
      if (a && a !== document.body && host.contains(a)) return true;
      const el = host.querySelector<HTMLElement>(sel);
      el?.focus({ preventScroll: true });
      return !!el;
    };
    if (tryFocus()) return;
    const mo = new MutationObserver(() => { if (tryFocus()) mo.disconnect(); });
    mo.observe(host, { childList: true, subtree: true });
    return () => mo.disconnect();
  }, [pageKey]); // eslint-disable-line react-hooks/exhaustive-deps
  // the game's answer came in after the menu opened: the focus follows to the character on screen, unless the player
  // moved in the menu meanwhile
  useEffect(() => {
    if (loading || hereKey === "|" || !untouched()) return;
    const timer = window.setTimeout(() => {
      if (untouched()) putFocus(skinTile());
    }, 80);
    return () => window.clearTimeout(timer);
  }, [hereKey]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    // a mod's page, a window or a popover that is open (they close themselves on Esc)
    const layer = () => !!document.querySelector(".lightbox, .overlay, .popover");
    /** The search of the tab showing: the characters' in My mods, GameBanana's in Browse. */
    const search = () => {
      const field = [...(root.current?.querySelectorAll<HTMLInputElement>('input[type="search"]') ?? [])].find((el) => el.offsetParent !== null);
      field?.focus();
      return !!field;
    };
    const turn = (d: 1 | -1) => { const ts = tabsRef.current; setTab(ts[(ts.indexOf(tabRef.current) + d + ts.length) % ts.length]!); };
    const details = () => (document.activeElement?.closest(".ov-cell")?.querySelector<HTMLElement>(".ov-more") ?? null)?.click();
    const onKey = (e: KeyboardEvent) => {
      // a right-click menu that is open takes the keys
      if (menuIsOpen()) return;
      const typing = isTextField(e.target);
      const open = layer();
      // the menu comes back first, a second Esc closes it
      if (e.key === "Escape" && lookRef.current.on) { e.preventDefault(); lookRef.current.end(); return; }
      if (e.key === "Escape") { if (!open && !(typing && e.target.value)) leave(); return; }
      // a key something handled already: a card's I (install), a row of characters' arrows
      if (e.defaultPrevented) return;
      // Shift+F10 and the Menu key: the focused tile's or card's right-click menu
      if (!typing && ((e.shiftKey && e.key === "F10") || e.key === "ContextMenu")) {
        e.preventDefault();
        document.documentElement.classList.add("kbd");
        menuForFocus();
        return;
      }
      // a key the player picked for the menu does here what it does in the menu the game draws
      const bound = typing || open ? null : boundAction(e, bindsRef.current);
      if (bound) {
        e.preventDefault();
        if (bound === "up") moveFocus(0, -1);
        else if (bound === "down") moveFocus(0, 1);
        else if (bound === "show") { if (!e.repeat) (document.activeElement as HTMLElement | null)?.click(); }
        else if (bound === "close") close();
        else if (bound === "keys") { if (tabsRef.current.includes("keys")) setTab("keys"); }
        else if (detailRef.current || editingRef.current !== null || currentRoute().user) leave();
        else {
          // back to the characters: the picked one in the rail, on My mods
          const rail = () => root.current?.querySelector<HTMLElement>(".ov-rail .ov-who.on") ?? root.current?.querySelector<HTMLElement>(".ov-rail .ov-who");
          if (tabRef.current === "mine" && rail()) rail()!.focus();
          else { setTab("mine"); window.setTimeout(() => rail()?.focus(), 80); }
        }
        return;
      }
      if (e.altKey && !e.ctrlKey && e.key === "ArrowLeft" && !typing) { e.preventDefault(); back(); return; }
      const dir: Record<string, [number, number]> = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] };
      const d = dir[e.key];
      if (d && !e.altKey && !(typing && d[0] !== 0)) { e.preventDefault(); moveFocus(d[0], d[1]); return; }
      if (typing || open || e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.key === "Tab") { e.preventDefault(); turn(e.shiftKey ? -1 : 1); return; }
      if ((e.key === "i" || e.key === "I") && tabRef.current === "mine") { e.preventDefault(); details(); return; }
      // "/" and plain typing go to the search field
      if (e.key === "/" || (e.key.length === 1 && e.key !== " ")) {
        if (search() && e.key === "/") e.preventDefault();
      }
    };
    // the mouse's back button: out of what is open, never out of the menu
    const onMouse = (e: MouseEvent) => {
      if (e.button !== 3) return;
      e.preventDefault();
      if (layer()) (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      else if (detailRef.current || editingRef.current !== null || currentRoute().user) leave();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mouseup", onMouse);
    const offPad = installGamepad({ nextView: turn, play: menuForFocus, menu: menuForFocus, back: leave, palette: search });
    return () => { window.removeEventListener("keydown", onKey); window.removeEventListener("mouseup", onMouse); offPad(); };
  }, [game, leave, close, setTab]);

  /** `waits`: the change needs the game's reload, which `reload` tells more about. What a press did takes the place of the pressed
   *  tile's own line, which comes back with the next pointing. */
  const say = (text: string, bad = false, waits = false) => { setHint(null); setNote({ text, bad, waits }); };

  // The menu shows what the player wants from the click on, and `wishes` brings the game there (wishes.ts).
  /** What each character showed before the first of the clicks under way, for one step back. */
  const starts = useRef(new Map<string, number>());
  /** How the last change ended: the menu has more to say, or closed already. */
  const end = useRef({ stays: false, closed: false });
  const closeRef = useRef(closeAfter);
  // (changing a profile is many picks)
  closeRef.current = closeAfter && tab !== "profiles";
  /** Nothing of a click is the press's own work: the tiles show it, no pill and no second ring do. */
  const ask = (wish: Wish, group = 0) => background(() => {
    if (wishes.current.any) void skinMenu.clicked(game, group).catch(() => {});
    setNote(null);
    wishes.current.ask(wish);
  });
  wishes.current.onIdle = (lane, _last, ok) => {
    const was = starts.current.get(lane), g = liveNow(game)?.groups.find((x) => x.character === lane);
    starts.current.delete(lane);
    // Ctrl+Z in the menu puts the skin before the first of these clicks back
    if (was !== undefined && g && g.active !== was) {
      const now = g.active, put = (s: number) => skinMenu.pick(game, g.group, s).then(() => reloadLive(game));
      const what = g.mods.find((m) => m.slot === now)?.name ?? t("That skin");
      record({ named: now === 0, label: now === 0 ? t("{name} shows without a skin", { name: lane }) : t("Switched to {what} in game", { what }), undo: () => put(was), redo: () => put(now) }, true);
    }
    if (closeRef.current && ok && !wishes.current.any && !end.current.stays && !end.current.closed) close();
  };

  /** Show a character's skin (slot 0: none). `at`: the control that was pressed. */
  const pick = (w: Who, slot: number, at?: string) => {
    if (!w.group) return;
    const group = w.group.group, skin = w.group.mods.find((m) => m.slot === slot);
    const fresh = !!info && !!skin && isNewSkin(game, info, w.group, skin.modId);
    if (!starts.current.has(w.name)) starts.current.set(w.name, liveNow(game)?.groups.find((g) => g.group === group)?.active ?? w.group.active);
    ask({
      lane: w.name, at: at ?? skin?.modId ?? noneOf(w), slot, swift: true,
      send: async (is) => {
        // also the one the app thinks shows: the game may show another, picked in its own menu. With "Close after
        // picking" the last click closes the menu, unless the keys didn't reach the game
        const closes = closeRef.current && is.last();
        try {
          const p = await noted({ game, kind: "skin", modId: skin?.modId ?? null }, `${w.name} to ${skin?.name ?? "no skin"}`, () => skinMenu.pick(game, group, slot, closes), (x) => x.note ?? (x.reload ? "shows after a reload" : x.send ? "sent" : "the game doesn't run"));
          if (p.send && skin && is.counts()) markShown(game, skin.modId);
          touch(game, w.name);
          await reloadLive(game);
          if (!is.counts()) return;
          end.current = { stays: !!p.note || (p.reload && !reloadsItself), closed: closes };
          const bare = slot === 0, name = bare ? w.name : skin?.name ?? t("That skin");
          // (picked while the game reads its mods: it goes in right after)
          const held = !!liveNow(game)?.groups.find((g) => g.group === group)?.coming;
          if (p.note) say(t("{note}.", { note: tb(p.note) }), true);
          else if (p.reload || held) say(bare ? t("{name} shows without a skin after the game reloads.", { name }) : t("{name} shows after the game reloads.", { name }), false, true);
          else say(!p.send ? (bare ? t("{name} shows without a skin the next time the game starts.", { name }) : t("{name} shows the next time the game starts.", { name }))
            : bare ? t("{name} shows without a skin.", { name })
            : fresh ? t("{name} is showing. {tip}", { name, tip: newSkinTip(w.name) }) : t("{name} is showing.", { name }));
        } catch (e) {
          await reloadLive(game);
          if (is.counts()) say(errorText(e), true);
          throw e;
        }
      },
    }, group);
  };

  /** A mod of a character on or off beside the skins its page switches: `does` it, then says how it went. */
  const change = (m: ModEntry, wish: Pick<Wish, "on" | "alone">, at: string, does: () => Promise<() => void>) => ask({
    lane: m.character || OTHER, at, mod: m.id, ...wish,
    send: async (is) => {
      try {
        const tell = await does();
        touch(game, m.character || OTHER);
        await Promise.all([reloadMods(), reloadLive(game)]);
        // the click is done once the running game shows it
        const why = itself && !atStart ? await wishes.current.unless(is, switcher.shown(game)) : null;
        if (!is.counts()) return;
        end.current = { stays: !!why, closed: false };
        if (why) say(t("{note}.", { note: tb(why) }), true); else tell();
      } catch (e) {
        await Promise.all([reloadMods(), reloadLive(game)]);
        if (is.counts()) say(errorText(e), true);
        throw e;
      }
    },
  });

  /** Turn a mod that doesn't switch in game on or off. Turning one on turns the character's other mods off, unless
   *  `keep` (Shift) keeps them on. */
  const turn = (m: ModEntry, on: boolean, keep = false, at = m.id) => change(m, { on, alone: on && !!m.character && !keep }, at, async () => {
    const ch = await noted({ game, kind: "skin", modId: m.id }, `${m.name} ${on ? "on" : "off"}`, () => library.setEnabled(game, [m.id], on, on && m.character ? !keep : undefined), (x) => [`${x.changed.length} mods changed`, ...x.notes].join(", "));
    const off = on ? ch.changed.filter((x) => x.id !== m.id && !x.enabled).map((x) => x.name) : [];
    const isNow = off.length ? t("{name} is on, and {mods} went off.", { name: m.name, mods: oxford(off, 3) }) : on ? t("{name} is on.", { name: m.name }) : t("{name} is off.", { name: m.name });
    const p = { name: m.name, character: m.character ?? "" };
    // what isn't on a character isn't drawn again by itself there (gacha-core paks/anomaly.rs)
    const late = game === "nte" && on && !m.character;
    // and textures that only the game's own materials use stay until then
    const left = itself && !atStart && !late ? briefNotes(ch.notes).map((n) => t("{note}.", { note: tb(n) })) : [];
    // something to read, so the menu stays
    if (left.length) return () => { end.current.stays = true; say(sentences([isNow, ...left])); };
    return () => atStart ? say(on ? t("{name} shows the next time the game starts.", p) : t("{name} goes the next time the game starts.", p)) : late ? say(sentences([t("{name} is on.", p), t("Mods for menus, sounds or texts can need a new start of the game to show.")])) : say(on && keep && m.character ? t("{name} is on, next to {character}'s other mods.", p) : isNow, false, !itself);
  });

  /** Shift on a live skin that isn't showing: it leaves in-game switching and goes on next to the one showing. */
  const beside = (m: ModEntry, shown: string) => change(m, { on: true }, m.id, async () => {
    const ch = await noted({ game, kind: "skin", modId: m.id }, `${m.name} next to ${shown}`, () => library.setEnabled(game, [m.id], true, false), (x) => [`${x.changed.length} mods changed`, ...x.notes].join(", ")), key = reloadKeyOf(game);
    return () => say(ch.notes[0] ? t("{note} ({key}).", { note: tb(ch.notes[0]), key })
      : t("{name} is on next to {shown}. The game shows it after it reloads mods ({key}).", { name: m.name, shown, key }));
  });

  /** Right-click menu of a mod tile (also the controller's menu button and Shift+F10). */
  const modMenu = (m: ModEntry): MenuEntry[] => [
    !m.enabled && { label: m.character ? t("Turn on alone") : t("Turn on"), icon: "power", keys: "Enter",
      title: m.character ? t("Turns it on and {character}'s other mods off", { character: m.character }) : undefined, onClick: () => void turn(m, true) },
    !m.enabled && !!m.character && { label: t("Turn on with others"), icon: "layers", keys: "Shift+Enter",
      title: t("Turns it on and keeps {character}'s other mods on, for mods that go together like a hair recolour and an outfit", { character: m.character }),
      onClick: () => void turn(m, true, true) },
    m.enabled && { label: t("Turn off"), icon: "power", keys: "Enter", onClick: () => void turn(m, false) },
    ...moreOf(m),
  ];

  /** A press on a mod of the profile in use, open on Profiles: what its tile on My mods does. */
  const flip = (w: Who, m: ModEntry, keep: boolean) => {
    const slot = w.group?.mods.find((x) => x.modId === m.id)?.slot;
    if (slot === undefined) turn(m, !m.enabled, keep);
    else if (w.group!.active === slot) pick(w, 0, m.id);
    else if (keep && w.showing) beside(m, w.showing);
    else pick(w, slot);
  };

  const modOf = (id: string) => mods?.find((m) => m.id === id) ?? null;
  const inApp = (r: Route) => { skinMenu.openInApp(game, r).catch((e) => toast(errorText(e), true)); };
  const detailWho = detail && everyone.find((w) => w.mods.some((m) => m.id === detail.mod.id) || w.group?.mods.some((m) => m.modId === detail.mod.id));
  const detailMod = detail && (detailWho?.mods.find((m) => m.id === detail.mod.id) ?? modOf(detail.mod.id) ?? detail.mod);
  const detailActive = !!detail && !!detailWho?.group?.active && detailWho.group.mods.some((m) => m.modId === detail.mod.id && m.slot === detailWho.group!.active);
  const detailOn = !!detail && (detailActive || !!detailWho?.way?.has(detail.mod.id) || !!detailWho?.mods.some((m) => m.id === detail.mod.id && m.enabled));
  const openPage = () => { if (tab === "keys") openKeySettings(); else if (tab === "profiles") inApp(editing === null ? { view: "profiles" } : { view: "profiles", profile: editing }); else inApp(route); };
  /** A mod's details, from any tab. */
  const details = (m: ModEntry) => { if (tabRef.current !== "mine") setTab("mine"); setDetail({ mod: m }); };
  /** Something of the character's is on. */
  const isOn = (w: Who) => !!w.group?.active || w.mods.some((m) => m.enabled);
  /** The character without mods: the skin off, then what else is on. */
  const bare = (w: Who) => {
    if (w.group?.active) pick(w, 0, noneOf(w));
    for (const m of w.mods.filter((x) => x.enabled)) turn(m, false, false, noneOf(w));
  };
  /** The form that says something doesn't work: about this mod, else the one switched last, else the one that shows. */
  const [wrong, setWrong] = useState<{ mod: string | null } | null>(null);
  const tellWrong = (id?: string) => setWrong({ mod: id ?? detail?.mod.id ?? lastSwitch(game)?.modId ?? who?.group?.mods.find((m) => m.slot === who.group!.active)?.modId ?? who?.mods.find((m) => m.enabled)?.id ?? null });
  const wrongMods = !wrong ? [] : [...new Set([wrong.mod, ...everyone.flatMap((w) => [...(w.group?.mods.filter((m) => m.slot === w.group!.active).map((m) => m.modId) ?? []), ...w.mods.filter((m) => m.enabled).map((m) => m.id)])])]
    .flatMap((id) => (id && mods?.find((m) => m.id === id)) || []);
  /** The toggles are being moved: a second reset waits for that, a click on a mod doesn't. */
  const moving = useRef(false);
  /** Ask before the toggles of these mods go back to how each mod starts. */
  const reset = async (list: ModKeyList[]) => {
    if (moving.current) { stillBusy(); return; }
    const name = list.length === 1 ? list[0]!.name : who?.name ?? "";
    try {
      const to = await Promise.all(list.map((m) => offStart(game, m)));
      const n = to.reduce((k, x) => k + Object.keys(x).length, 0);
      if (n) setResetting({ name, n, mods: list.map((m, i) => ({ m, to: to[i]! })) });
      else say(t("The toggles of {name} are at the start already.", { name }));
    } catch (e) { say(errorText(e), true); }
  };
  /** Bring them there, with the character in view while they change. Undo brings back the look from before, also of a part
   *  that moved before the game stopped taking them. */
  const moveAll = async (mods: Array<{ m: ModKeyList; to: Record<string, number> }>) => {
    const was: typeof mods = [];
    let why: string | null = null;
    moving.current = true;
    look.start();
    try {
      for (const x of mods) { const r = await moveToggles(game, x.m, x.to); if (Object.keys(r.was).length) was.push({ m: x.m, to: r.was }); why ??= r.why; }
    } finally { if (was.length) look.shown(); else look.end(); moving.current = false; }
    return { was, why };
  };
  const resetNow = async ({ name, mods }: NonNullable<typeof resetting>) => {
    try {
      const { was, why } = await moveAll(mods);
      const go = async (to: typeof mods) => { const r = await moveAll(to); if (r.why) throw new Error(r.why); };
      if (was.length) record({ label: t("Reset the toggles of {name}", { name }), brief: t("Reset the toggles"), undo: () => go(was), redo: () => go(mods) });
      if (why) say(t("{note}.", { note: why }), true);
    } catch (e) { say(errorText(e), true); }
  };
  /** A mod's toggles when it is on: only then the game takes them. */
  const togglesOf = (id: string) => worn.find((m) => m.modId === id) ?? kl.list?.mods.find((m) => m.modId === id && m.showing);
  /** A page, out of what stands over it. */
  const goTo = (r: Route) => { setDetail(null); setKeysAt(null); setProfilesAt(null); go(r); };
  /** What every mod's menu ends with. */
  const moreOf = (m: ModEntry): MenuEntry[] => [
    { label: t("Details"), icon: "info", keys: "I", onClick: () => details(m) },
    troubleOf(m.id) && { label: t("What's wrong"), icon: "warn", title: troubleOf(m.id)!.line, onClick: () => goTo(troubleOf(m.id)!.to) },
    m.hasKeys && { label: t("Show keys"), icon: "keyboard", onClick: () => keysOf(m) },
    !!togglesOf(m.id) && { label: t("Reset toggles"), icon: "undo", title: t("Every toggle back to how the mod starts"), onClick: () => void reset([togglesOf(m.id)!]) },
    "-",
    !!m.source?.modId && { label: t("Open mod page"), icon: "browse", onClick: () => openGbMod(m.source!.modId) },
    { label: t("Open in gachamod"), icon: "expand", onClick: () => inApp({ view: "library", modId: m.id }) },
  ];
  /** The control the ring is on: the last one pressed, or the skin the backend still holds. */
  const ringAt = wishes.current.newest()?.at ?? (who?.group?.coming ? who.group.mods.find((m) => m.slot === who.group!.active)?.modId ?? noneOf(who) : null);
  /** `active`: it is the skin of its character's page. */
  const stateOf = (w: Who, id: string, on: boolean, active = false): TileState =>
    !on ? "off" : w.way?.has(id) || (active && w.group?.coming) ? "way" : info?.notYet?.includes(id) || (active && w.group?.waiting) ? "wait" : "on";
  const stillOn = (m: ModEntry) => !m.enabled && !!info?.stillOn?.includes(m.id);
  /** Whether a listed mod's picture shows, blurs or is left out as a mod for adults; one not read yet counts as marked. */
  /** What is wrong with a mod, for its tile. Until every check has answered, only what a game update broke is known. */
  const troubleOf = (id: string): Mark | null => {
    if (marks) return marks.get(id) ?? null;
    const h = health.get(id);
    return h && ["broken", "unfixable"].includes(h.status) ? { tone: "bad", word: t("Broken"), line: updateLine(h), to: { ...problemsRoute(), section: MOD_CARD + id } } : null;
  };
  /** What is wrong with what a character has on, the worst first, with the mod's name. */
  const badOn = (w: Who): { name: string; mark: Mark } | undefined => {
    const on = [...(w.group?.mods.filter((m) => m.slot === w.group!.active).map((m) => ({ id: m.modId, name: m.name })) ?? []), ...w.mods.filter((m) => m.enabled)];
    const all = on.flatMap((m) => { const mark = troubleOf(m.id); return mark && !mark.quiet ? [{ name: m.name, mark }] : []; });
    return all.find((x) => x.mark.tone === "bad") ?? all[0];
  };
  const viewOf = (id: string, name: string) => { const m = modOf(id); return adult(m ? modAdult(m) : { name, nsfw: true }); };
  /** Right-click menu of a live skin. */
  const skinMenuOf = (w: Who, slot: number, full: ModEntry | null): MenuEntry[] => [
    w.group?.active === slot && { label: t("Turn off"), icon: "power", keys: "Enter", onClick: () => void pick(w, 0) },
    { label: w.group?.active === slot ? t("Show again") : t("Show in game"), icon: "eye", keys: w.group?.active === slot ? undefined : "Enter",
      title: w.group?.active === slot ? t("Sends it to the game once more, for when the game shows something else") : undefined, onClick: () => void pick(w, slot) },
    !!full && !!w.showing && w.group?.active !== slot && { label: t("Show next to {name}", { name: w.showing }), icon: "layers", keys: "Shift+Enter",
      title: t("Turns it on next to {name} instead of replacing it. The game shows it after it reloads mods once", { name: w.showing }),
      onClick: () => void beside(full!, w.showing!) },
    ...(full ? moreOf(full) : []),
  ];
  const key = info?.menu.key ?? t("the menu key");
  /** Enter in the character search: on to the found character's skins. After the key is done, so the same Enter
   *  doesn't also press the tile it lands on. */
  const toSkins = () => window.setTimeout(() =>
    (skinTile() ?? root.current?.querySelector<HTMLElement>(".ov-rail .ov-who"))?.focus(), 0);
  const tipFor = (character: string, fresh: boolean, notLoaded: string | null, trouble?: Mark | null) => (on: boolean) =>
    setHint(!on ? null : trouble ? stops([trouble.line]) : notLoaded ? t("{note}.", { note: notLoaded }) : fresh ? newSkinTip(character) : null);
  const listKey = kl.list?.settings.key;
  /** Right-click menu of a character, and of the empty space beside their mods. */
  const whoMenu = (w: Who): MenuEntry[] => [
    { header: w.name },
    isOn(w) && { label: t("Turn off"), icon: "power", onClick: () => void bare(w) },
    w.name !== OTHER && { label: t("Find mods"), icon: "browse", title: t("Look for {name} mods on GameBanana", { name: w.name }), onClick: () => { openWithFilters(game, { character: w.name }); setTab("browse"); } },
    { label: t("Open in gachamod"), icon: "expand", onClick: () => inApp(w.name === OTHER ? { view: "library" } : { view: "library", character: w.name }) },
  ];
  /** The menu of a mod known by its id only (Keys, the toggles). */
  const menuOfId = (id: string): MenuEntry[] => {
    const full = modOf(id);
    const w = everyone.find((x) => x.group?.mods.some((y) => y.modId === id));
    const slot = w?.group?.mods.find((y) => y.modId === id)?.slot;
    return w && slot !== undefined ? skinMenuOf(w, slot, full) : full ? modMenu(full) : [];
  };
  // anywhere without a menu of its own: never the browser's, which has nothing for a player and can close this one
  const elsewhere = useRef<(e: MouseEvent) => void>(() => {});
  elsewhere.current = (e) => {
    if (e.defaultPrevented) return;
    e.preventDefault();
    openMenu(e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : (e.target as Element), fieldMenu(e.target) ?? [
      ...(itself ? [] : [{ label: t("Reload mods in game"), icon: "refresh" as const, keys: reloadKeyOf(game), onClick: () => void reloadInGame(state) }]),
      { label: t("Open in gachamod"), icon: "expand", onClick: openPage },
      { label: t("Close"), icon: "x", keys: "Esc", onClick: close },
    ]);
  };
  useEffect(() => {
    const f = (e: MouseEvent) => elsewhere.current(e);
    window.addEventListener("contextmenu", f);
    return () => window.removeEventListener("contextmenu", f);
  }, []);
  /** The keys for what has the focus, along the bottom: [keys, what they do, a longer tip, the controller's buttons for
   *  it]. While a controller is in use its buttons stand in the keys' place, and what it has no button for goes. */
  type KeyChip = [keys: string, what: string, tip: string, pad?: PadButtons];
  const tabsChip: KeyChip = ["Tab", t("Tabs"), t("Tab goes to the next of the tabs at the top"), [["lb"], ["rb"]]];
  const inside = !!detail || (tab === "browse" && !!route.user) || (tab === "profiles" && editing !== null);
  const escChip: KeyChip = ["Esc", inside ? t("Back") : t("Close"),
    inside ? (tab === "profiles" ? t("Esc goes back to the profiles") : t("Esc goes back to the mods"))
      : tab === "keys" && listKey ? t("Esc, {key}, or {list} closes the menu", { key, list: listKey }) : t("Esc or {key} closes the menu", { key }), [["b"]]];
  const menuChip: KeyChip = ["Menu", t("More"), t("Right-click, Shift+F10, or the Menu key shows more"), [["menu"]]];
  const chips: KeyChip[] = tab === "keys" ? [["Enter", t("Change"), t("A click or Enter changes a toggle, or the key beside it"), [["a"]]], tabsChip, escChip]
    : tab === "profiles" && editing !== null ? [["Enter", t("Pick"), t("Enter puts the mod in the profile or takes it out"), [["a"]]],
      ...(shiftOk ? [["Shift+Enter", t("With others"), t("Shift+click or Shift+Enter puts it in next to the others")] as KeyChip] : []), menuChip, tabsChip, escChip]
    : tab === "profiles" ? [["Enter", t("Switch"), t("A click or Enter switches to the profile in focus"), [["a"]]], tabsChip, escChip]
    : tab === "mine" && !loading && !all.length ? [tabsChip, escChip]
    : tab === "mine" ? [["Enter", t("Pick"), t("Enter picks"), [["a"]]],
      ...(shiftOk ? [["Shift+Enter", t("With others"), t("Shift+click or Shift+Enter turns it on next to the others")] as KeyChip] : []),
      ["I", t("Details"), t("I shows the details")], menuChip, tabsChip, escChip]
    : tab === "problems" ? [...(toFix ? [["Enter", t("Details"), t("Enter shows what is wrong and what can be done"), [["a"]]] as KeyChip, menuChip] : []), tabsChip, escChip]
    : tab === "browse" ? [["Enter", t("Open"), t("Enter opens a mod's page with the files"), [["a"]]], ["I", t("Install"), t("I installs the mod in focus"), [["x"]]], menuChip, tabsChip, escChip]
    : [tabsChip, escChip];
  const reloadText = note?.bad ? null : reloadLine(reload ?? (note?.waits && !reloadsItself && game ? { game, phase: "manual", names: [], seconds: 0 } : null), reloadKeyOf(game));
  const told = [note?.text, reloadText].filter((s): s is string => !!s);
  const said = hint ?? (told.length ? sentences(told) : null);
  const chipRow = (pads: boolean, room = false) => (
    <span key={room ? "room" : pads ? "pad" : "keys"} className={`ov-kh-all${room ? " is-room" : ""}`} aria-hidden={room || undefined}>
      {chips.filter(([, , , pad]) => !pads || pad).map(([k, what, tip, pad]) => (
        // a click does what the key does, for the thing in focus: the press leaves the focus where it is
        <button key={k} type="button" className="ov-kh" title={tip} data-pad-tip={pad?.map((c) => c.join("+")).join(" ")} tabIndex={-1} onPointerDown={(e) => e.preventDefault()} onMouseDown={(e) => e.preventDefault()} onClick={() => pressChip(k)}>{pads && pad ? <PadKeys keys={pad} quiet /> : <kbd>{k}</kbd>}{what}</button>
      ))}
    </span>
  );

  return (
    <div className={`ov${look.cls}`} ref={root} onFocus={(e) => setShiftOk(!!(e.target as HTMLElement).closest("[data-shift]"))} style={{ "--ov-cover": `${cover}%` } as React.CSSProperties}>
      <header className="ov-top">
        <span className="ov-tabs"><Segmented size="sm" label={t("What to show")} value={tab} onChange={setTab}
          options={[
            { value: "mine", label: t("My mods"), icon: "mods", title: t("Your characters, their skins, and their other mods (Tab switches)") },
            ...(keysOn ? [{ value: "keys" as const, label: t("Keys"), icon: "keyboard" as const,
              title: listKey ? t("The toggle keys of the mods showing now. {key} opens the menu on this tab (Tab switches)", { key: listKey })
                : t("The toggle keys of the mods showing now (Tab switches)") }] : []),
            { value: "profiles", label: t("Profiles"), icon: "profiles", title: t("Switch to another set of mods without leaving the game (Tab switches)") },
            { value: "problems", icon: "warn", label: <>{t("Problems")}{toFix > 0 && <Badge tone={newProblems ? "bad" : "muted"} className="lib-tab-n">{toFix}</Badge>}</>,
              title: toFix ? tn(toFix, "{n} problem to fix (Tab switches)", "{n} problems to fix (Tab switches)") : t("What is wrong with your mods, and how to fix it (Tab switches)") },
            { value: "browse", label: t("Browse"), icon: "browse", title: t("Mods for this game on GameBanana (Tab switches)") },
            { value: "downloads", label: downloading ? t("Downloads ({n})", { n: downloading }) : failed ? t("Downloads ({n} failed)", { n: failed }) : t("Downloads"), icon: "downloads", fill: <ShareFill />,
              title: downloading ? tn(downloading, "{n} download running or waiting (Tab switches)", "{n} downloads running or waiting (Tab switches)")
                : failed ? tn(failed, "{n} download failed. Retry is on this tab (Tab switches)", "{n} downloads failed. Retry is on this tab (Tab switches)")
                : t("What is downloading and what was installed (Tab switches)") },
          ]} /><PadHint keys={[["lb"]]} /><PadHint keys={[["rb"]]} className="ov-next" /></span>
        {tab === "browse" && route.user !== undefined && <Button size="sm" variant="ghost" icon="left" pad="b" onClick={leave} title={t("Back to the mods (Esc)")}>{t("Back")}</Button>}
        <span className="grow" />
        <IconButton icon="expand" label={t("Open in gachamod")} title={t("Open this page in the main gachamod window. The menu closes")}
          onClick={openPage} />
        <IconButton icon="x" label={t("Close")} title={t("Close (Esc or {key})", { key })} onClick={close} pad={inside ? undefined : "b"} />
      </header>

      <div className="ov-body">
        {tab === "mine" ? (
          loading ? <div className="ov-wait"><Waiting what={t("Reading your mods")} /></div>
          : !everyone.length ? (
            <main className="ov-pane ov-scroll">
              {modsError ? (
                <div className="ov-empty bad">
                  <p>{t("Couldn't read your mods: {error}", { error: modsError })}</p>
                  <Button size="sm" icon="refresh" onClick={() => void reloadMods()} title={t("Read the mods again")}>{t("Try again")}</Button>
                </div>
              ) : (
                <div className="ov-empty">
                  <p>{t("You have no mods for this game yet.")}</p>
                  <Button size="sm" icon="browse" onClick={() => setTab("browse")} title={t("Mods for this game on GameBanana (Tab switches)")}>{t("Find mods")}</Button>
                </div>
              )}
            </main>
          ) : (<>
            <div className="ov-side ov-keep">
              {!tall && <SearchField className="ov-find" value={q} onChange={setQ} placeholder={t("Search")} title={t("Find a character or mod")} onEnter={toSkins} />}
              {tall ? null : !shown.length ? <p className="muted ov-none">{t("No character or skin has that name.")}</p> : (
            <nav className="ov-rail bar-quiet" aria-label={t("Characters")}>
              {shown.map((w, i) => { const bad = badOn(w); return (
                <button key={w.name} type="button" className={`ov-who${w === who ? " on" : ""}`} style={{ "--i": Math.min(i, 14) } as React.CSSProperties}
                  aria-current={w === who} onClick={() => { setSel(w.name); setDetail(null); }} onFocus={() => { if (!byItself.current) setSel(w.name); }}
                  onContextMenu={menuHandler(() => whoMenu(w))} title={whoTip(w)}>
                  {w.name === OTHER ? <span className="ov-who-i"><Icon name="mods" /></span> : <Portrait game={game} name={w.name} size={32} />}
                  <span className="ov-who-t">
                    <span className="ov-who-n">{w.name}</span>
                    <span className="ov-who-s">{w.here && <span className="ov-who-here">{t("On screen")}</span>}
                      <span>{w.showing ?? (w.name === OTHER ? tn(w.mods.length, "{n} mod", "{n} mods") : t("No skin"))}</span></span>
                  </span>
                  {bad && <span className={`ov-who-bad${bad.mark.tone === "bad" ? " is-bad" : ""}`} title={`${bad.name}: ${bad.mark.line}`}><Icon name="warn" /></span>}
                  <span className="ov-who-c">{(w.group?.mods.length ?? 0) + w.mods.length || null}</span>
                </button>
              ); })}
            </nav>
              )}
              {who && worn.length > 0 && (
                <aside className={`ov-dock${folded ? " folded" : tall ? " tall" : ""}`} aria-label={t("Toggles")}>
                  <div className="ov-dock-h">
                    <button type="button" className="ov-dock-t" aria-expanded={!folded} title={folded ? t("Show the toggles") : t("Hide the toggles")} onClick={() => void foldedPref.set(!folded)}>
                      {t("Toggles")}{folded && <span className="ov-who-c">{toggleCount}</span>}
                    </button>
                    {!folded && <IconButton size="sm" icon="undo" label={t("Reset toggles")} title={t("Reset toggles: every one back to how the mod starts")} onClick={() => void reset(worn)} />}
                    {!folded && <IconButton size="sm" icon="keyboard" label={t("Change the keys")} title={t("Change the keys, on the Keys tab")} onClick={() => { const m = modOf(worn[0]!.modId); if (m) keysOf(m); else setTab("keys"); }} />}
                    {!folded && <IconButton size="sm" icon="down" label={tall ? t("Show the characters") : t("Hide the toggles")} onClick={() => void (tall ? tallPref.set(false) : foldedPref.set(true))} />}
                    {(folded || (!tall && toggleCount >= TALL_FROM)) && <IconButton size="sm" icon="up" label={folded ? t("Show the toggles") : t("Show more toggles")} onClick={() => void (folded ? foldedPref.set(false) : tallPref.set(true))} />}
                  </div>
                  {!folded && <div className="ov-dock-b ov-scroll">
                    {worn.map((m) => <TogglePanel key={m.modId} dock named={worn.length > 1} game={game} m={m} desc={wornDesc.get(m.modId)} opened={opened} view={viewOf(m.modId, m.name)} look={look} onSay={say} menu={() => menuOfId(m.modId)} />)}
                  </div>}
                </aside>
              )}
            </div>
            {detail ? (
              <main className="ov-pane ov-scroll ov-one" key={`mod-${detail.mod.id}`}>
                <ModDetail mods={mods ?? NO_MODS} game={game} m={detailMod!} group={detailWho?.group?.mods.some((x) => x.modId === detail.mod.id) ? detailWho : null} state={stateOf(detailWho ?? NOBODY, detail.mod.id, detailOn, detailActive)} ring={ringAt === detail.mod.id} onBack={closeDetail} trouble={troubleOf(detail.mod.id)} onTrouble={goTo}
                  onShow={(w, slot) => pick(w, slot, detail.mod.id)} onTurn={(on) => turn(detailMod!, on)} onKeys={() => keysOf(detail.mod)} onWrong={() => tellWrong(detail.mod.id)} onApp={() => inApp({ view: "library", modId: detail.mod.id })}
                  onTag={(tag) => { setQ(tag); setDetail(null); }} />
              </main>
            ) : who && (
              <main className="ov-pane ov-scroll" key={who.name} ref={pane} onContextMenu={menuHandler(() => whoMenu(who))}>
                <div className="ov-bar">
                  <h1>{who.name}</h1>
                  {all.length > 0 && <span className="muted">{who.name !== OTHER && !atStart && !pickedBefore() ? t("Pick a skin to put it on or take it off") : tn(all.length, "{n} mod", "{n} mods")}</span>}
                  {!words && who.name !== OTHER && all.length > 0 && (
                    <NoneTile state={isOn(who) ? "off" : who.way || who.group?.coming ? "way" : "on"} ring={ringAt === noneOf(who)} title={t("{name} without mods", { name: who.name })} onPick={() => bare(who)} />
                  )}
                </div>
                {!all.length && who.name !== OTHER && (
                  <div className="ov-empty">
                    <p>{t("You have no mods for {name} yet.", { name: who.name })}</p>
                    <Button size="sm" icon="browse" onClick={() => { openWithFilters(game, { character: who.name }); setTab("browse"); }} title={t("Look for {name} mods on GameBanana", { name: who.name })}>{t("Find mods")}</Button>
                  </div>
                )}
                <div className="ov-grid" style={fit} role="group" aria-label={t("{name}'s mods", { name: who.name })}>
                  {all.map((x, i) => {
                    if (!("slot" in x)) {
                      const m = x;
                      return (
                        <Tile key={m.id} i={i} state={stateOf(who, m.id, m.enabled)} ring={ringAt === m.id} check shift={!m.enabled && !!m.character} name={m.name} preview={m.preview} thumb={m.thumb} view={adult(modAdult(m))}
                          still={stillOn(m)} trouble={troubleOf(m.id)} onHint={tipFor(who.name, false, null, troubleOf(m.id))} notIn={m.enabled && notIn.has(m.id)} coming={m.enabled && coming.has(m.id)} wait={stateOf(who, m.id, m.enabled) === "wait"} outfit={tileOutfit(m)} title={m.enabled && notIn.has(m.id) ? t("The game can't load {name} while it runs. The mod only works with switching skins turned off (Settings, In game)", { name: m.name }) : m.enabled && coming.has(m.id) ? t("The game is loading {name}", { name: m.name }) : stillOn(m) ? t("Off, but the game shows it until it reloads mods ({key})", { key: reloadKeyOf(game) }) : m.enabled ? t("{name} is on. Click to turn it off", { name: m.name })
                            : m.character ? t("Turn on {name} and {character}'s other mods off. Shift+click keeps them on", { name: m.name, character: m.character })
                            : t("{name} is off. Click to turn it on", { name: m.name })}
                          onPick={(shift) => void turn(m, !m.enabled, shift)} onMore={() => setDetail({ mod: m })} menu={() => modMenu(m)} />
                      );
                    }
                    const m = x, full = modOf(m.modId), active = who.group!.active === m.slot, on = active || !!who.way?.has(m.modId);
                    const state = stateOf(who, m.modId, on, active);
                    const fresh = !!info && isNewSkin(game, info, who.group!, m.modId);
                    // one that is off comes with the pick, not with the next reload
                    const late = m.enabled && !!m.needsReload;
                    const notLoaded = late && !on ? notLoadedTip(m.name, reloadKeyOf(game), reloadsItself) : null;
                    return (
                      <Tile key={m.modId} i={i} state={state} ring={ringAt === m.modId} name={m.name} preview={m.preview} thumb={full?.thumb ?? m.thumb} view={viewOf(m.modId, m.name)}
                        trouble={troubleOf(m.modId)} wait={on ? state === "wait" : late} outfit={tileOutfit(full)} fresh={fresh} onHint={tipFor(who.name, fresh, notLoaded, troubleOf(m.modId))} shift={!!full && !!who.showing && !on}
                        title={on ? t("{name} is on. Click to turn it off", { name: m.name }) : !m.enabled ? t("{name} is off. Picking it turns it on, and it shows after the game reloads", { name: m.name })
                          : notLoaded ? notLoaded
                          : who.showing && full ? t("Show {name}. Shift+click or Shift+Enter shows it next to {showing} instead, after one reload", { name: m.name, showing: who.showing })
                          : t("Show {name}", { name: m.name })}
                        onPick={(shift) => void (on ? pick(who, 0, m.modId) : shift && full && who.showing ? beside(full, who.showing) : pick(who, m.slot))} onMore={full ? () => setDetail({ mod: full }) : undefined} menu={() => skinMenuOf(who, m.slot, full)} />
                    );
                  })}
                </div>
              </main>
            )}
          </>)
        ) : tab === "keys" ? (
          <KeysTab key={keysQ} query={keysQ} game={game} list={kl.list} error={kl.error} order={order} onScreen={before?.names ?? onNow} since={before?.at ?? null} keyless={keyless} opened={opened} look={look} modOf={modOf} onRetry={() => void kl.reload()} onMine={() => setTab("mine")} onSettings={openKeySettings} onSay={say} viewOf={viewOf} menuOf={menuOfId} onReset={(m) => void reset([m])} />
        ) : tab === "profiles" ? (
          <ProfilesTab game={game} everyone={everyone} mods={mods} viewOf={viewOf} troubleOf={troubleOf} editing={editing} onEditing={setEditing} onSay={say} onApp={(id) => inApp(id === null ? { view: "profiles" } : { view: "profiles", profile: id })} onPaste={() => inApp({ view: "profiles", flag: "paste" })}
            inUse={{ ring: ringAt, press: flip, bare, state: (w, m) => { const active = !!w.group?.active && w.group.mods.some((x) => x.modId === m.id && x.slot === w.group!.active); return stateOf(w, m.id, active || !!w.way?.has(m.id) || w.mods.some((x) => x.id === m.id && x.enabled), active); } }} />
        ) : tab === "problems" ? (
          // the app's own page, without its header
          <div className="ov-page ov-scroll ov-problems"><div className="page"><Problems game={game} mods={mods ?? NO_MODS} menu /></div></div>
        ) : tab === "browse" ? (
          // the app's own browser and creator pages, scrolling inside the menu
          <div className="ov-page ov-scroll" key={route.user ?? "mods"}>
            {!state ? <div className="ov-wait"><Waiting what={t("Reading your games")} /></div>
              : !state.gamebananaId ? <p className="muted ov-empty">{t("This game has no page on GameBanana.")}</p>
              : route.user ? <CreatorPage key={route.user} id={route.user} game={state} />
              : <div className="page gb-browse"><GbBrowser game={game} seen={here[0] ?? lead[0] ?? who?.name ?? null} seenNow={!!here[0]} /></div>}
          </div>
        ) : (
          <div className="ov-page ov-scroll"><Downloads /></div>
        )}

      </div>

      {look.on && <div className="ov-shield" aria-hidden="true" onPointerMove={look.end} onPointerDown={(e) => { e.preventDefault(); e.stopPropagation(); look.end(); }} />}
      {wrong && <ReportDialog key={wrong.mod} game={game} mods={wrongMods} first={wrong.mod} keys={kl.list?.mods ?? []} menuKey={info?.menu.key ?? ""} onClose={() => setWrong(null)} />}
      {resetting && (
        <Confirm title={t("Reset the toggles of {name}?", { name: resetting.name })} yes={t("Reset")} onYes={() => { void resetNow(resetting); }} onClose={() => setResetting(null)}>
          <p>{tn(resetting.n, "{n} toggle goes back to how the mod starts. Undo brings back how it is now.", "{n} toggles go back to how the mod starts. Undo brings back how they are now.")}</p>
        </Confirm>
      )}
      <footer className="ov-foot">
        <span className={`ov-say${hint ? " said" : note?.bad ? " bad" : told.length ? " said" : ""}`} role="status">
          {chipRow(onPad)}
          {/* the keys keep their room under a controller's buttons, so the list above stays as high as it was */}
          {onPad && chipRow(false, true)}
          {going ? <span className="ov-say-t"><Spinner value={goingPart} />{going.left ? t("The game is loading the change, about {n} s left", { n: going.left }) : t("The game is loading the change")}</span>
            : said && <span className="ov-say-t" title={said}>{!hint && reloadText && reload?.phase === "loading" && <Spinner />}{said}</span>}
        </span>
        <div className="ov-quick">
          <Checkbox checked={closeAfter} onChange={(v) => void closePref.set(v)} label={t("Close after picking")}
            title={t("Picking a skin or turning a mod on or off closes the menu and puts you back in the game")} />
          {!itself && <Checkbox checked={autoOn} onChange={(v) => void auto.set(v)} label={t("Reload automatically")}
            title={t("Mods that only show after a reload get one by themselves. Turn it off to press {key} yourself", { key: reloadKeyOf(game) })} />}
          <span className="ov-quick-l">{t("Background")}</span>
          <Segmented<Cover> size="sm" label={t("Background")} value={cover} onChange={(v) => void coverPref.set(v)} options={[
            { value: "100", label: t("Solid"), title: t("The game doesn't show through the menu") },
            { value: "85", label: t("{n}%", { n: 85 }), title: t("The game shows through the menu a little") },
            { value: "70", label: t("{n}%", { n: 70 }), title: t("The game shows through the menu more") },
          ]} />
          <IconButton size="sm" icon="flag" label={t("Something doesn't work")} title={t("Something here doesn't work? Tell me. You see everything that's sent first")} onClick={() => tellWrong()} />
        </div>
      </footer>
    </div>
  );
}

/** The player types in it. A switch is an <input> too, with the value "on". */
const isTextField = (el: EventTarget | null): el is HTMLInputElement | HTMLTextAreaElement =>
  el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !["checkbox", "radio", "range", "color", "button", "submit", "file"].includes(el.type));

/** The controls along the bottom as buttons: each does what its key does, on what has the focus. */
const CHIP_KEYS: Record<string, KeyboardEventInit> = { Tab: { key: "Tab" }, Esc: { key: "Escape" }, Menu: { key: "ContextMenu" }, I: { key: "i" }, "Shift+Enter": { key: "Enter", shiftKey: true } };
function pressChip(chip: string) {
  const at = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
  // a browser turns Enter into a click only for a real key press
  if (chip === "Enter") { at?.click(); return; }
  const key = CHIP_KEYS[chip];
  if (key) (at ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { ...key, bubbles: true, cancelable: true }));
}
