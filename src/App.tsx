// The shell: title bar, sidebar, the current screen, and the app-wide layers (each area's overlays, the right-click
// menu, the command palette, the AI helper, drop zone, toasts, shortcuts). Owner: SHELL area. Areas own the
// components it imports from screens/* (docs/spec.md, "Areas").
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Dialog, useBusy, Waiting } from "./ui/kit";
import { Toasts, toast } from "./ui/toast";
import { viewMod } from "./lib/toastGo";
import { DropZone } from "./ui/DropZone";
import { ErrorBoundary } from "./ui/ErrorBoundary";
import { Backdrop } from "./ui/Deco";
import { ContextMenuHost, menuForFocus } from "./ui/ContextMenu";
import { about as aboutApi, app as appApi, appUpdate, errorText, games as gamesApi, isPackFile, queue as queueApi, settings as settingsApi, shell as shellApi, type GoEvent, type Opened } from "./lib/api";
import { held } from "./lib/tauri";
import { nextStep } from "./screens/downloads/nextStep";
import { allGames, currentGame, emitApp, go, currentRoute, patchGame, refreshGames, setGame, setOnlyGame, takeRestoreScroll, useDailyGames, useGame, useGames, useNav, useRoute, type View } from "./lib/store";
import { applyGameTheme, setThemePick, themePick, watchSystemScheme } from "./lib/theme";
import { chillPref, HIDDEN_THEME, onKonami, watchKonamiKeys } from "./lib/fun";
import { Seasonal } from "./ui/Seasonal";
import { rememberScreen, screenKey, warmScreens, warmUp } from "./lib/warmup";
import { watchPatches } from "./lib/patches";
import { installKeys, refuse } from "./lib/keys";
import { installGamepad } from "./lib/gamepad";
import { installUndoKeys } from "./lib/history";
import { opened, pressed } from "./lib/clickWait";
import { applyTextSize, applyZoom, installZoomKeys } from "./lib/zoom";
import { Titlebar } from "./shell/Titlebar";
import { Sidebar } from "./shell/Sidebar";
import { CommandPalette } from "./shell/CommandPalette";
import { trayTip } from "./shell/trayTip";
import { watchDownloadNews } from "./screens/downloads/news";
import { ShortcutGroups } from "./shell/Shortcuts";
import { goBack, goForward, installGlobalInput } from "./shell/globalInput";
import { introSearch, openPalette, setHelpOpen, toggleHelp, toggleSide, useHelpOpen, useSideCollapsed } from "./shell/state";
import { getQueue } from "./screens/browse/useQueue";
import { besideView, KEY_VIEWS, viewLabel } from "./shell/names";
import "./shell/commands";
import "./shell/hiddenCommands";
import { AiHost } from "./screens/ai/AiHost";
import { Home } from "./screens/home/Home";
import { Library } from "./screens/library/Library";
import { Browse } from "./screens/browse/Browse";
import { Downloads } from "./screens/downloads/Downloads";
import { OnlineOverlays } from "./screens/browse/OnlineOverlays";
import { HotkeyAsk } from "./screens/profiles/HotkeyAsk";
import { Profiles } from "./screens/profiles/Profiles";
import { NewProfileHost } from "./screens/profiles/ProfileEditor";
import { Settings } from "./screens/settings/Settings";
import { Extensions } from "./screens/extensions/Extensions";
import { First } from "./screens/first/First";
import { firstPage, markOnboarded, openFirst, useFirstPage } from "./screens/first/state";
import { NeedSheet } from "./shell/NeedSheet";
import { NotShowing } from "./shell/NotShowing";
import { askedFor, askToInstall, installKept, wasTold } from "./lib/needs";
import { hasMods, recheck, watchSetup } from "./lib/setup";
import { FeedbackHost } from "./screens/settings/Feedback";
import "./lib/elevation";
import "./lib/places";
import { CodeAskHost } from "./screens/library/CodeAsk";
import { ModtoolsOverlays } from "./screens/modtools/ModtoolsOverlays";
import { sayInstall } from "./screens/library/installSays";
import { watchKeyClashes } from "./screens/ingame/otherKeys";
import { installKeyNames } from "./screens/ingame/keyDesc";
import { watchMenuPad } from "./screens/ingame/menuPad";
import { saveMenuWords } from "./screens/ingame/menuWords";
import { installSmoothScroll } from "./lib/smoothScroll";
import { installQuietBars } from "./ui/quietBars";
import { installModSubWatch } from "./lib/subscriptions";
import { followGame, isPlayLink, quickstart } from "./screens/home/quickstart";
import { hungGone, sayHung } from "./screens/home/PlayButton";
import { newsGone, sayGameNews } from "./screens/home/gameNews";
import { WaitTip } from "./ui/WaitTip";
import { appReady, splashOver } from "./splash/splash";
import { gameName, gameShort } from "./lib/games";
import { t } from "./lib/i18n";
import { CAN_TEST, useTesting } from "./lib/testing";

const TestingTools = CAN_TEST ? lazy(() => import("./screens/testing/Tools").then((m) => ({ default: m.TestingTools }))) : null;

export function App() {
  const games = useGames();
  const shown = useDailyGames();
  const game = useGame();
  const route = useRoute();
  const nav = useNav();
  const help = useHelpOpen();
  const collapsed = useSideCollapsed();
  const [loaded, setLoaded] = useState(false);
  // the first look for games is done (on a first start, or while no game is ready)
  const [looked, setLooked] = useState(false);
  const first = useFirstPage();
  const testing = useTesting();
  // reading the saved games failed at start
  const [startError, setStartError] = useState<string | null>(null);
  const readyGames = games.filter(hasMods).map((g) => g.id).join();
  const viewRef = useRef<HTMLElement>(null);
  // a page is the answer to the press that opened it: what it reads as it draws shows on the page, not on that press
  useLayoutEffect(opened, [route, game?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  // the overlays that take links and files (OnlineOverlays, ModtoolsOverlays) mount once the games are read: what the
  // app was started with waits for them, or a 1-click link that started gachamod would go to no one
  const overlaysUp = useRef<{ promise: Promise<void>; done: () => void } | null>(null);
  if (!overlaysUp.current) { let done = () => {}; const promise = new Promise<void>((r) => { done = r; }); overlaysUp.current = { promise, done }; }

  // games: the saved list at once, then a detection pass on first start and whenever nothing is ready. A first start
  // gets its own page (screens/first); someone whose mods gachamod knows already never does
  const start = useRef(async () => {
    let list: Awaited<ReturnType<typeof refreshGames>>;
    try { list = await refreshGames(); }
    catch (e) { setStartError(errorText(e)); setLoaded(true); setLooked(true); return; }
    setStartError(null);
    const first = (await settingsApi.get("onboarded").catch(() => null)) !== "1";
    const mine = first && list.some((g) => g.modCount > 0);
    if (mine) markOnboarded();
    if (first && !mine) openFirst();
    setLoaded(true);
    // the games picked in setup, when boot.tsx didn't take them: one is one-game mode, two or more are the sidebar
    // (the backend showed them, so the list is read again), and gachamod opens on the first
    const picked = await aboutApi.setupGames().catch(() => []);
    const named = picked[0];
    if (first && named) {
      if (picked.length === 1) setOnlyGame(named);
      else list = await refreshGames().catch(() => list);
      if (!mine) openFirst({ picked });
      else if (list.some((g) => g.id === named && g.shown)) setGame(named);
    }
    if (!first && list.some((g) => g.modsDir)) { setLooked(true); return; }
    await recheck(true);
    setLooked(true);
    if (!first || mine) introSearch();
  }).current;
  useEffect(() => { void start(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // the first page is there: the opening can play over it
  useEffect(() => { if (loaded) appReady(); }, [loaded]);
  // a later read that worked (Look again, the first start's own checks) sets a new list: nothing is failing any more,
  // even when that list is empty
  useEffect(() => { setStartError(null); }, [games]);
  // children's effects run first, so the overlays are listening by now (a failed start lets them through too)
  const overlaysShown = games.length > 0;
  useEffect(() => { if (overlaysShown || startError !== null) overlaysUp.current?.done(); }, [overlaysShown, startError]);
  // a game that can take mods now gets the ones that were kept for it (lib/needs.ts)
  useEffect(() => { if (loaded && readyGames) void installKept().catch(() => {}); }, [loaded, readyGames]);
  // what game updates changed, from GitHub (lib/patches.ts)
  useEffect(() => { let off = () => {}, gone = false; if (loaded) void splashOver.then(() => { if (!gone) off = watchPatches(); }); return () => { gone = true; off(); }; }, [loaded]);
  // a game in the sidebar without its Mods folder (or none ready): look again now and then (lib/setup.ts)
  useEffect(() => watchSetup(), []);

  // the mouse wheel: which box a gesture scrolls, and notches that glide (lib/smoothScroll.ts)
  useEffect(() => installSmoothScroll(), []);
  useEffect(() => installQuietBars(), []);
  useEffect(() => installModSubWatch(), []);

  // Settings, Fun extras: chill mode, and the Konami code, which reveals a hidden theme (lib/fun.ts)
  const chill = chillPref.use();
  useEffect(() => { if (chill) document.documentElement.dataset.chill = ""; else delete document.documentElement.dataset.chill; }, [chill]);
  useEffect(() => {
    onKonami((first) => {
      const g = currentGame();
      const use = g && themePick(g.id) !== HIDDEN_THEME ? { label: t("Use it"), run: () => setThemePick(g, HIDDEN_THEME) } : undefined;
      toast(first ? t("You found a hidden theme. It's in Settings, Appearance now") : t("Still there, in Settings, Appearance"), false, use);
    });
    return watchKonamiKeys();
  }, []);

  // the current game's theme
  // (the first start wears the game its player points at)
  useEffect(() => { if (!first) applyGameTheme(game); }, [first, game?.id, game?.theme, game?.accent]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => watchSystemScheme(currentGame), []);

  // first open of a game this session: its character list and a scan, and each screen's pictures fetched and decoded,
  // all in the background
  useEffect(() => { if (game && !first) { void warmUp(game); warmScreens(game.id, currentRoute()); } }, [first, game?.id, game?.modsDir]); // eslint-disable-line react-hooks/exhaustive-deps
  // what each screen shows in view, for the next start's warmScreens
  const screenNow = screenKey(route);
  useEffect(() => (loaded && game ? rememberScreen(game.id, currentRoute()) : undefined), [loaded, game?.id, screenNow]); // eslint-disable-line react-hooks/exhaustive-deps

  // a game starting or stopping
  useEffect(() => held(gamesApi.onState((p) => { patchGame(p.game, { running: p.running, hung: false, now: null }); newsGone(p.game); if (!p.running) hungGone(p.game); })), []);
  useEffect(() => held(gamesApi.onNow((p) => { patchGame(p.game, { now: p.now }); if (p.now && !p.now.without) newsGone(p.game); })), []);
  useEffect(() => held(gamesApi.onHung((p) => { patchGame(p.game, { hung: p.hung }); if (p.hung) sayHung(p.game); else hungGone(p.game); })), []);
  // another app's key that is also gachamod's (Medal's screenshot key and the skin menu's): ask in a toast
  useEffect(() => (loaded ? watchKeyClashes() : undefined), [loaded]);
  // the key list the game draws says what the mods' descriptions call their keys (screens/ingame/keyDesc.ts)
  useEffect(() => (loaded ? installKeyNames() : undefined), [loaded]);

  // the tray icon's menu and tip, in this language (src-tauri background.rs)
  useEffect(() => {
    settingsApi.set("tray.labels", JSON.stringify({ open: t("Open gachamod"), play: t("Quickstart"), quit: t("Quit gachamod"),
      stays: t("gachamod is here for the skin menu in {game}, and closes with the game"), names: Object.fromEntries(allGames().map((g) => [g.id, gameName(g)])) })).then(() => appApi.trayWords()).catch(() => {});
  }, [overlaysShown]);
  // and the words of the menu the game draws
  useEffect(() => { void saveMenuWords(); }, []);
  useEffect(() => watchMenuPad(), []);

  // the quickstart shortcut starts the game open now, so its icon becomes that game's
  useEffect(() => { if (game) followGame(game.id); }, [game?.id]);

  // links and files the app was started with or handed later, and pages the menu over a game handed over
  useEffect(() => {
    const goTo = (p: GoEvent) => {
      if (currentGame()?.id !== p.game && allGames().some((g) => g.id === p.game)) setGame(p.game);
      if (p.route) go(p.route);
      if (p.ai) emitApp({ type: "ai", task: p.ai });
    };
    const open = (o: Opened) => {
      if (o.kind === "go") goTo(o);
      else if (o.kind === "note") void splashOver.then(() => toast(o.text, true, { label: t("Show file"), run: () => { shellApi.revealPath(o.file).catch((e) => toast(errorText(e), true)); } }, undefined, { keep: true, stays: true }));
      else if (o.kind === "link" && isPlayLink(o.url)) void quickstart(o.url);
      else if (o.kind === "link") emitApp({ type: "open-gb-link", url: o.url });
      else if (isPackFile(o.path)) emitApp({ type: "open-pack", path: o.path });
      else emitApp({ type: "install-paths", paths: [o.path] });
    };
    // asked once the listeners are in place: from then on the backend sends events instead of keeping them
    const listening = [
      appApi.onDeepLink((p) => pressed("link", () => open({ kind: "link", url: p.url }))),
      appApi.onOpenFile((p) => pressed("file", () => open({ kind: "file", path: p.path }))),
      // the menu over a game handed a page or an AI job to this window, which is in front now (overlay.rs)
      appApi.onGo(goTo),
    ];
    void Promise.allSettled([...listening, overlaysUp.current!.promise]).then(() => appApi.startupOpened()).then((list) => list.forEach(open)).catch(() => {});
    // a forced update installed this version without asking: say so once
    appUpdate.done().then((n) => {
      if (!n) return;
      toast(n.kind === "revert" ? t("gachamod went back to {version}", { version: n.version }) : t("gachamod updated to {version}", { version: n.version }), "info",
        { label: t("Release notes"), run: () => { shellApi.openUrl(`https://github.com/imanimal/gachamod/releases/tag/v${n.version}`).catch((e) => toast(errorText(e), true)); } });
    }).catch(() => {});
    const offs = [
      ...listening.map(held),
      held(appApi.onToast((p) => {
        const o = p.open;
        if (p.news) { sayGameNews(p.text, p.news); return; }
        // not a mod for the game's loader: what gachamod can do with it, and the file
        const e = p.elsewhere;
        if (e) {
          const file = e.file, showFile = file ? { label: t("Show file"), run: () => { shellApi.revealPath(file).catch((x) => toast(errorText(x), true)); } } : undefined;
          const step = nextStep(e.item, e.game, e.next);
          if (step) toast(p.text, true, { label: step.label, run: () => void step.run() }, showFile); else toast(p.text, true, showFile);
          return;
        }
        // the menu over the game does it, and says so there
        if (p.menu || sayInstall(p)) return;
        // nowhere to install yet: the download is kept and goes in by itself once the game is set up (lib/needs.ts)
        const f = p.failed, fg = f && allGames().find((g) => g.id === f.game);
        if (f && fg && !hasMods(fg)) {
          // (the first start shows it on the mod itself, and the sheet says it, open or as it closes)
          if (firstPage() || askedFor() === fg.id || wasTold(f.item)) return;
          const name = getQueue().items.find((i) => i.id === f.item)?.req.meta.name;
          toast(name ? t("{name} is downloaded and goes in once {game} is set up", { name, game: gameName(fg) }) : t("The download goes in once {game} is set up", { game: gameName(fg) }), "info",
            { label: t("Set up {game}", { game: gameShort(fg) }), run: () => askToInstall(fg.id) });
          return;
        }
        // a failed download or install can be tried again from the toast, as from its row in Downloads
        const retry = f ? { label: t("Retry"), run: () => { queueApi.retry(f.item).catch((e) => toast(errorText(e), true)); } } : undefined;
        const show = f?.file ?? p.reveal;
        if (!o && show) {
          toast(p.text, !!p.bad, { label: f?.file ? t("Show file") : t("Show folder"), run: () => { shellApi.revealPath(show).catch((e) => toast(errorText(e), true)); } }, retry);
          return;
        }
        // refused there: the file comes through the browser
        const page = f?.page;
        if (page) { toast(p.text, true, { label: page.includes("gamebanana.com") ? t("Open on GameBanana") : t("Open the page"), run: () => { shellApi.openUrl(page).catch((e) => toast(errorText(e), true)); } }, retry); return; }
        toast(p.text, !!p.bad, o ? viewMod(o.game, o.modId, o.page) : retry);
      })),
      // an update downloaded in the background (commands/app.rs); a revert goes back to an earlier version
      held(appUpdate.onReady((p) => {
        toast(p.kind === "revert" ? t("gachamod goes back to {version} when you close it", { version: p.version })
          : t("gachamod {version} is ready. It installs when you close gachamod", { version: p.version }), "info",
          { label: t("Restart now"), run: () => { appUpdate.install().catch((e) => toast(errorText(e), true)); } });
      })),
      // updates set to only tell: an update is out, nothing downloaded
      held(appUpdate.onFound((p) => {
        toast(p.kind === "revert" ? t("gachamod is going back to {version}", { version: p.version })
          : p.kind === "fix" ? t("gachamod {version} is out with fixes", { version: p.version })
          : t("gachamod {version} is out", { version: p.version }), "info",
          { label: p.kind === "revert" ? t("Go back now") : t("Update now"), run: () => { appUpdate.install().catch((e) => toast(errorText(e), true)); } },
          { label: t("View details"), run: () => go({ view: "settings", section: "updates" }) });
      })),
    ];
    return () => offs.forEach((f) => f());
  }, []);

  // what's typed into gachamod-cli (src-tauri cli.rs) is done here, seen or not
  useEffect(() => { void trayTip(); }, []);
  useEffect(() => watchDownloadNews(), []);
  useEffect(() => { void import("./cli/serve").then((m) => m.serve()).catch((e: unknown) => console.error("command line:", e)); }, []);

  // a GameBanana link pasted anywhere outside a field opens it in Browse
  useEffect(() => {
    const h = (e: ClipboardEvent) => {
      const tg = e.target as HTMLElement | null;
      if (tg && (/^(INPUT|TEXTAREA)$/.test(tg.tagName) || tg.isContentEditable)) return;
      const text = e.clipboardData?.getData("text") ?? "";
      if (/gamebanana\.com\/(mods|mmdl|dl)\//i.test(text)) { e.preventDefault(); emitApp({ type: "open-gb-link", url: text.trim() }); }
    };
    window.addEventListener("paste", h);
    return () => window.removeEventListener("paste", h);
  }, []);

  // keys, controller, mouse, undo, text size
  useEffect(() => {
    const nextGame = (d: number) => {
      const list = shownRef.current;
      const i = list.findIndex((g) => g.id === currentGame()?.id);
      const n = list[(i + d + list.length) % list.length];
      if (n && n.id !== currentGame()?.id) setGame(n.id); else toast(t("There's no other game to switch to"), "info");
    };
    const play = () => {
      const b = document.querySelector<HTMLButtonElement>(".side .play-btn");
      // a key only ever starts: while the button is Cancel, Stop or End task it says why nothing happens
      if (!b) toast(t("Set up a game first"), "info"); else if (b.dataset.doing !== "play") refuse(b); else b.click();
    };
    const offKeys = installKeys({
      views: KEY_VIEWS, go: (v) => go(v as View), help: toggleHelp, back: goBack, forward: goForward, nextGame, play,
      palette: (typed) => openPalette(typed, !!typed), sidebar: toggleSide, menu: menuForFocus,
    });
    const offPad = installGamepad({
      // the sidebar's order, the same as Ctrl+1 to Ctrl+6, unless the page takes the bumpers itself (a character's
      // outfit tabs in Mods cancel "padtabs")
      nextView: (d) => {
        if (!window.dispatchEvent(new CustomEvent("padtabs", { detail: d, cancelable: true }))) return;
        go(besideView(routeRef.current, d));
      },
      nextGame, back: goBack, play, menu: menuForFocus, palette: () => openPalette(),
    });
    const offMouse = installGlobalInput();
    const offUndo = installUndoKeys();
    applyTextSize();
    applyZoom();
    const offZoom = installZoomKeys();
    return () => { offKeys(); offPad(); offMouse(); offUndo(); offZoom(); };
  }, []);
  const shownRef = useLatest(shown);
  const routeRef = useLatest(route.view);

  // Back and Forward bring the page back where it was scrolled, panes that scroll by themselves too (data-keep-scroll).
  // Screens load in steps and Settings turns to its page first, so try for a moment
  const pageNow = `${game?.id}|${screenKey(route)}|${route.ext ?? ""}`;
  const pageWas = useRef(pageNow);
  useLayoutEffect(() => {
    const want = takeRestoreScroll();
    const el = viewRef.current;
    const other = pageWas.current !== pageNow;
    // another page of the same screen (a creator's from Browse, a character's from Mods) starts at its top
    if (!want && other && el && el.scrollTop > 0) el.scrollTo({ top: 0, behavior: "instant" });
    if (!want || !el) return;
    let raf = 0;
    const until = performance.now() + 1200;
    const put = (box: HTMLElement | null, top: number) => {
      if (!box) return false;
      if (Math.abs(box.scrollTop - top) > 2) {
        box.style.scrollBehavior = "auto";
        box.scrollTop = top;
        box.style.scrollBehavior = "";
      }
      return Math.abs(box.scrollTop - top) <= 2;
    };
    const step = () => {
      let done = put(el, want.top);
      for (const [name, top] of Object.entries(want.parts)) {
        if (!put(el.querySelector<HTMLElement>(`[data-keep-scroll="${CSS.escape(name)}"]`), top)) done = false;
      }
      if (!done && performance.now() < until) raf = requestAnimationFrame(step);
    };
    step();
    const stop = () => cancelAnimationFrame(raf);
    el.addEventListener("wheel", stop, { once: true, passive: true });
    return () => { stop(); el.removeEventListener("wheel", stop); };
  }, [nav.n]);
  // after it: a page that fills in its own tab is still the same page
  useLayoutEffect(() => { pageWas.current = pageNow; }, [pageNow]);

  // focus never drops to the page body: a new screen takes it (Tab starts there), and a focused control that goes away
  // (Fix, Play anyway) hands it to the nearest one left
  const mainKey = `${game?.id}-${route.view}${route.ext ? `-${route.ext}` : ""}`;
  // (in the next frame: focusing lays the page out, which its first frame does anyway once everything has mounted)
  useLayoutEffect(() => {
    const raf = requestAnimationFrame(() => {
      const a = document.activeElement;
      if (!a || a === document.body || !a.isConnected) viewRef.current?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(raf);
  }, [mainKey, route.character, nav.n]);
  useEffect(() => keepFocus(), []);

  const view = route.view;
  const screen = !loaded ? <Waiting className="nogame" what={t("Reading your games")}><WaitTip start /></Waiting>
    : startError && !games.length && view !== "settings" ? <CouldntRead error={startError} retry={start} />
    : view === "home" ? <Home />
    : view === "library" ? <Library />
    : view === "browse" ? <Browse />
    : view === "downloads" ? <Downloads />
    : view === "profiles" ? <Profiles />
    : view === "extensions" ? <Extensions />
    : <Settings />;

  // quiet parts that failed come back when the page changes
  const navKey = `${mainKey}-${nav.n}`;
  // the last resort: the feedback form and toasts go down with the window, so its page brings its own
  const lastResort = <><ErrorBoundary where={t("Feedback")} quiet><FeedbackHost /></ErrorBoundary><Toasts /></>;

  return (
    <ErrorBoundary where="gachamod" whole extra={lastResort}>
    <div className={`app${first ? " is-first" : ""}`} data-side={collapsed ? "rail" : "full"}>
      {first ? <ErrorBoundary where={t("First start")}><First looking={!looked} /></ErrorBoundary> : <>
      <Backdrop game={game} />
      <ErrorBoundary where={t("Title bar")} slot="titlebar" windowKeys resetKey={navKey}><Titlebar /></ErrorBoundary>
      <ErrorBoundary where={t("Sidebar")} slot="side" resetKey={navKey}><Sidebar /></ErrorBoundary>

      <main ref={viewRef} className="view" key={mainKey} tabIndex={-1} style={{ outline: "none" }}>
        <ErrorBoundary where={viewLabel(view, game?.id)}>{screen}</ErrorBoundary>
      </main>
      </>}

      {games.length > 0 && <ErrorBoundary where={t("Online")} quiet resetKey={navKey}><OnlineOverlays /></ErrorBoundary>}
      {games.length > 0 && <ErrorBoundary where={t("Mod tools")} quiet resetKey={navKey}><ModtoolsOverlays /></ErrorBoundary>}
      {games.length > 0 && <ErrorBoundary where={t("Mods")} quiet resetKey={navKey}><CodeAskHost /></ErrorBoundary>}
      {games.length > 0 && <ErrorBoundary where={t("Profiles")} quiet resetKey={navKey}><NewProfileHost /></ErrorBoundary>}
      <ErrorBoundary where={t("Feedback")} quiet resetKey={navKey}><FeedbackHost /></ErrorBoundary>
      {CAN_TEST && testing && TestingTools && <Suspense fallback={null}><TestingTools resetKey={navKey} /></Suspense>}
      <DropZone />
      <ErrorBoundary where={t("AI helper")} quiet resetKey={navKey}><AiHost /></ErrorBoundary>
      <ErrorBoundary where={t("Help")} quiet resetKey={navKey}><NotShowing /></ErrorBoundary>
      <ErrorBoundary where={t("Set up")} quiet resetKey={navKey}><NeedSheet /></ErrorBoundary>
      <CommandPalette />
      {help && (
        <Dialog icon="keyboard" title={t("Shortcuts")} onClose={() => setHelpOpen(false)}>
          <ShortcutGroups game={game?.id} />
        </Dialog>
      )}
      {!first && <Seasonal />}
      <HotkeyAsk />
      <ContextMenuHost />
      <Toasts />
    </div>
    </ErrorBoundary>
  );
}

/** Reading the saved games failed at start, so there is nothing to show yet. */
function CouldntRead({ error, retry }: { error: string; retry: () => Promise<void> }) {
  const [busy, run] = useBusy();
  return (
    <div className="nogame" role="alert">
      <h1>{t("Couldn't read your games")}</h1>
      <p>{t("Your mods and files weren't touched.")}</p>
      <pre className="crash-msg">{error}</pre>
      <Button variant="primary" size="lg" icon="refresh" busy={busy} autoFocus onClick={() => void run(retry)}>{t("Try again")}</Button>
    </div>
  );
}

const FOCUSABLE = "button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])";
const REGIONS = ".app > .view, .app > .side, .app > .titlebar";

/** When a focused control in the screen, sidebar or title bar is removed, focus the nearest control in the same place,
 *  preferring the one below it. Windows and menus hand focus back on their own, so they're left alone. */
function keepFocus() {
  let last: HTMLElement | null = null, region = "", at = { x: 0, y: 0 };
  const onIn = (e: FocusEvent) => {
    const tg = e.target as HTMLElement | null;
    const r = tg?.closest?.(REGIONS);
    if (!tg || !r || tg === r || tg.closest(".overlay, .popover, .ctx, [role='dialog']")) { last = null; return; }
    const b = tg.getBoundingClientRect();
    last = tg; region = r.classList.contains("view") ? ".app > .view" : r.classList.contains("side") ? ".app > .side" : ".app > .titlebar";
    at = { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  };
  let raf = 0;
  // in the next frame: this measures every control in the region, and the page may still be drawing
  const check = () => {
    if (!last || last.isConnected) return;
    last = null;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(place);
  };
  const place = () => {
    const a = document.activeElement;
    if (a && a !== document.body) return;
    const root = document.querySelector<HTMLElement>(region);
    if (!root) return;
    let best: HTMLElement | null = null, score = Infinity;
    for (const el of root.querySelectorAll<HTMLElement>(FOCUSABLE)) {
      const b = el.getBoundingClientRect();
      if (b.width < 2 || b.height < 2) continue;
      const dx = b.left + b.width / 2 - at.x, dy = b.top + b.height / 2 - at.y;
      const s = Math.abs(dx) + Math.abs(dy) * 2 + (dy < -4 ? 400 : 0);
      if (s < score) { score = s; best = el; }
    }
    (best ?? (region === ".app > .view" ? root : null))?.focus({ preventScroll: true });
  };
  const obs = new MutationObserver(check);
  const app = document.querySelector(".app");
  if (app) obs.observe(app, { childList: true, subtree: true });
  document.addEventListener("focusin", onIn);
  return () => { cancelAnimationFrame(raf); obs.disconnect(); document.removeEventListener("focusin", onIn); };
}

function useLatest<T>(v: T) { const r = useRef(v); r.current = v; return r; }
