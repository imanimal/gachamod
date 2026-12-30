// The title bar: Back and Forward (right-click lists recent pages), a breadcrumb you can click (game, view, then the
// open character, mod, creator or section; the chevrons between them open a menu), the search box in the middle
// (it opens the palette, and grows in when the app opens to show it's there), Undo and Redo (right-click lists the
// history), Reload in game while a running game hasn't loaded changes (shell/ReloadWaiting.tsx), what gachamod is
// waiting on (shell/Activity.tsx), Help (shortcuts, feedback, and Testing where lib/testing.ts allows it) and the window keys. The empty parts drag the window. Owner: SHELL area.
import { useCallback, useRef, useState, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent } from "react";
import { Icon } from "../ui/Icon";
import { menuFor, menuIsOpen, openMenu, type MenuEntry } from "../ui/ContextMenu";
import { Glyphs } from "../ui/Deco";
import { useMaximized, inTauri, windowAction } from "../lib/tauri";
import { redo, undo, useHistory } from "../lib/history";
import { allGames, back, currentGame, forward, go, goIndex, recentPages, useGame, useNav, useRoute, VIEWS, type Route } from "../lib/store";
import { pageName, subCrumbs, useNamesVersion, VIEW_INFO, viewLabel } from "./names";
import { GamesPanel } from "./GamesPanel";
import { openNotShowing, openPalette, toggleHelp, useSearchIntro } from "./state";
import { openKofi } from "../lib/support";
import { openFeedback, openGameCheck } from "../lib/feedback";
import { openTesting } from "../screens/testing/state";
import { menuTestShown } from "../screens/ingame/data";
import { Activity } from "./Activity";
import { ReloadWaiting } from "./ReloadWaiting";
import { Tr } from "../ui/Tr";
import { PadHint, useYGoesTo } from "../ui/Pad";
import { t } from "../lib/i18n";
import { gameName, gameShort } from "../lib/games";
import { CAN_TEST, useTesting } from "../lib/testing";

const at = (e: ReactMouseEvent) => ({ x: e.clientX, y: e.clientY });
const below = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.left, y: r.bottom + 4 }; };

/** How long a key is held until its menu comes. */
const HOLD_MS = 450;
/** A press held on a key opens the same menu as a right-click, as in a browser, and lets go without a click. */
function useHold(menu: () => MenuEntry[]) {
  const timer = useRef(0), opened = useRef(false);
  const stop = () => window.clearTimeout(timer.current);
  return {
    onPointerDown: (e: ReactPointerEvent<HTMLElement>) => {
      opened.current = false;
      stop();
      const el = e.currentTarget;
      if (e.button === 0) timer.current = window.setTimeout(() => { opened.current = true; openMenu(below(el), menu()); }, HOLD_MS);
    },
    onPointerUp: stop, onPointerLeave: stop, onPointerCancel: stop,
    onClickCapture: (e: ReactMouseEvent) => { if (opened.current && e.detail > 0) { opened.current = false; e.preventDefault(); e.stopPropagation(); } },
  };
}

function historyMenu(dir: -1 | 1): MenuEntry[] {
  const list = recentPages(dir, 40);
  if (!list.length) return [];
  const here = currentGame()?.id ?? null;
  const items: MenuEntry[] = [];
  let last = "";
  for (const p of list) {
    const g = allGames().find((x) => x.id === p.game);
    // Settings' page isn't in the route, so the page the step kept names it ("Settings, Games")
    const part = p.route.view === "settings" ? (p.keep?.settings as { page?: string } | undefined)?.page : undefined;
    const name = pageName(part && !p.route.section ? { ...p.route, section: part } : p.route, p.game);
    const label = g && p.game !== here ? t("{page}, {game}", { page: name, game: gameShort(g) }) : name;
    // A run of the same page in the same game is one entry: it jumps to the nearest of them.
    const key = `${p.game ?? ""}|${name}`;
    if (key === last) continue;
    last = key;
    items.push({ label, icon: VIEW_INFO[p.route.view].icon, title: g ? gameName(g) : undefined, onClick: () => goIndex(p.index) });
    if (items.length >= 12) break;
  }
  return [{ header: dir < 0 ? t("Back to") : t("Forward to") }, ...items];
}

export function Titlebar() {
  const nav = useNav();
  const game = useGame();
  const route = useRoute();
  const hist = useHistory();
  const introN = useSearchIntro();
  const testing = useTesting();
  // a controller's Y searches everything only on a page without a search of its own
  const y = useYGoesTo(null);
  useNamesVersion();
  const gameBtn = useRef<HTMLButtonElement>(null);
  const [games, setGamesAt] = useState<HTMLElement | null>(null);
  const closeGames = useCallback(() => setGamesAt(null), []);
  // which button's menu is open, for aria-expanded
  const [menuOf, setMenuOf] = useState<string | null>(null);
  const openFrom = (which: string, el: Element, items: MenuEntry[]) => {
    openMenu(below(el), items, () => setMenuOf((m) => (m === which ? null : m)));
    if (menuIsOpen()) setMenuOf(which);
  };
  const gid = game?.id ?? null;
  const subs = subCrumbs(route, gid);

  const viewMenu = (): MenuEntry[] => VIEWS.map((v) => ({ label: viewLabel(v, gid), icon: VIEW_INFO[v].icon, checked: route.view === v, onClick: () => go(v) }));
  const undoMenu = (): MenuEntry[] => {
    const done = hist.entries.filter((e) => e.state === "done").slice(0, 15);
    return done.length ? [{ header: t("Undo back to") }, ...done.map((e) => ({ label: e.label, icon: "undo" as const, onClick: () => void undo(e) }))] : [];
  };
  const redoMenu = (): MenuEntry[] => {
    const und = hist.entries.filter((e) => e.state === "undone").reverse().slice(0, 15);
    return und.length ? [{ header: t("Redo up to") }, ...und.map((e) => ({ label: e.label, icon: "redo" as const, onClick: () => void redo(e) }))] : [];
  };
  // both ways in one list, on a button of its own: nobody finds a right-click
  const stepsMenu = (): MenuEntry[] => {
    const older = (e: MenuEntry, i: number): MenuEntry => (e && e !== "-" && "label" in e && i > 1 ? { ...e, title: t("Undoes everything newer, too") } : e);
    return [...undoMenu().map(older), "-", ...redoMenu()];
  };
  const holdBack = useHold(() => historyMenu(-1)), holdForward = useHold(() => historyMenu(1));
  const nextUndo = hist.entries.find((e) => e.state === "done");
  const nextRedo = [...hist.entries].reverse().find((e) => e.state === "undone");

  const crumbs: Array<{ key: string; label: string; route: Route; menu?: () => MenuEntry[]; title?: string }> = [
    { key: "view", label: viewLabel(route.view, gid), route: { view: route.view }, menu: viewMenu, title: t("Go to {page}", { page: viewLabel(route.view, gid) }) },
    ...subs.map((c, i) => ({ key: `s${i}`, label: c.label, route: c.route, title: c.title })),
  ];

  const helpMenu = (): MenuEntry[] => [
    { label: t("Find and install mods"), icon: "browse", onClick: () => go("browse") },
    game && { label: t("A mod doesn't show in the game"), icon: "hide", onClick: () => openNotShowing() },
    "-",
    { label: t("Keyboard and controller shortcuts"), icon: "keyboard", keys: "F1", onClick: toggleHelp },
    { label: t("Search anything"), icon: "search", keys: "Ctrl+K", onClick: () => openPalette() },
    "-",
    { label: t("Send feedback"), icon: "help", title: t("Tell me about a problem or an idea, straight from here"), onClick: () => openFeedback() },
    ...(CAN_TEST && testing ? [{ label: t("Testing"), icon: "bug" as const, title: t("Try gachamod as a new player or as if moving from another manager, without touching your setup, and the release checklist"), onClick: openTesting }] : []),
    // only with tester options on, in a game whose in-game menu I haven't confirmed
    ...(CAN_TEST && menuTestShown(currentGame()?.id) ? [{ label: t("Test the in-game menu"), icon: "check" as const, title: t("I can't test every game myself. Walks you through trying the in-game menu, then sends me what worked and what didn't. About ten minutes"), onClick: openGameCheck }] : []),
    { label: t("Tip on Ko-fi"), icon: "coffee", title: t("gachamod is free. Tips go to me (ko-fi.com/aanimal)"), onClick: openKofi },
  ];

  return (
    <header className="titlebar" data-tauri-drag-region onDoubleClick={(e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).matches(".tb-side, .sp")) void windowAction("toggleMaximize"); }}>
      <div className="tb-side tb-l" data-tauri-drag-region>
        <span className="brand" data-tauri-drag-region title="gachamod"><span className="brand-mark" aria-hidden="true" /></span>
        <span className="tb-nav">
          <button type="button" className="tb-k" disabled={!nav.back} aria-label={t("Back")} title={nav.back ? t("Back (Alt+Left, mouse button 4). Hold or right-click for recent pages") : t("Nothing to go back to")} {...holdBack}
            onClick={() => back()} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), historyMenu(-1)); }}><Icon name="left" />{nav.back && <PadHint keys={[["b"]]} />}</button>
          <button type="button" className="tb-k" disabled={!nav.forward} aria-label={t("Forward")} title={nav.forward ? t("Forward (Alt+Right, mouse button 5). Hold or right-click for recent pages") : t("Nothing to go forward to")} {...holdForward}
            onClick={() => forward()} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), historyMenu(1)); }}><Icon name="right" /></button>
        </span>

        <nav className="crumb" aria-label={t("Where you are")} data-tauri-drag-region>
          {game && (
            <>
              <button ref={gameBtn} type="button" className="crumb-b crumb-game" title={t("{game}. Click for all your games (Ctrl+Tab switches), right-click for more", { game: gameName(game) })}
                aria-haspopup="dialog" aria-expanded={!!games} onClick={(e) => { const el = e.currentTarget; setGamesAt((o) => (o ? null : el)); }}
                onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), menuFor("game", { id: game.id })); }}>
                <span className="crumb-t">{gameShort(game)}</span><Icon name="caretDown" className="crumb-dd" />
              </button>
              <Icon name="chevron" className="crumb-sep" />
              {games && <GamesPanel anchor={games} onClose={closeGames} />}
            </>
          )}
          {crumbs.map((c, i) => {
            const last = i === crumbs.length - 1;
            return (
              <span key={c.key} className="crumb-part">
                <button type="button" className={`crumb-b${last ? " crumb-view" : ""}`} aria-current={last ? "page" : undefined} title={c.title ?? (last ? c.label : t("Go to {page}", { page: c.label }))}
                  onClick={() => go(c.route)}
                  onContextMenu={c.menu ? (e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), c.menu!()); } : undefined}>
                  <span className="crumb-t" title={c.label}><Tr text={c.label} /></span>
                </button>
                {c.menu && (
                  <button type="button" className="crumb-sep crumb-sep-b" aria-label={t("Other pages")} title={t("Other pages")}
                    aria-haspopup="menu" aria-expanded={menuOf === `crumb:${c.key}`}
                    onClick={(e) => openFrom(`crumb:${c.key}`, e.currentTarget, c.menu!())}><Icon name={last ? "down" : "chevron"} /></button>
                )}
                {!c.menu && !last && <Icon name="chevron" className="crumb-sep" />}
              </span>
            );
          })}
        </nav>
        <span className="sp" data-tauri-drag-region><Glyphs run /></span>
      </div>

      <button key={introN} type="button" className="tb-search intro" onClick={() => openPalette()} title={t("Search pages, mods, characters, settings, and actions (Ctrl+K, or just start typing)")}>
        <Icon name="search" /><span className="tb-search-t">{t("Search anything")}</span><kbd className="kbd">Ctrl K</kbd>{y && <PadHint keys={[["y"]]} />}
      </button>

      <div className="tb-side tb-r" data-tauri-drag-region>
        {/* these come and go: they get the room that is free here and never move the search box or the path */}
        <span className="tb-now" data-tauri-drag-region><ReloadWaiting /><Activity /></span>
        <span className="tb-nav">
          <button type="button" className="tb-k" disabled={!hist.canUndo} aria-label={t("Undo")}
            title={nextUndo ? t("Undo: {what} (Ctrl+Z). Right-click for more", { what: nextUndo.label }) : t("Nothing to undo (Ctrl+Z)")}
            onClick={() => void undo()} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), undoMenu()); }}><Icon name="undo" /></button>
          <button type="button" className="tb-k" disabled={!hist.canRedo} aria-label={t("Redo")}
            title={nextRedo ? t("Redo: {what} (Ctrl+Y). Right-click for more", { what: nextRedo.label }) : t("Nothing to redo (Ctrl+Y)")}
            onClick={() => void redo()} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); openMenu(at(e), redoMenu()); }}><Icon name="redo" /></button>
          <button type="button" className="tb-k tb-steps" disabled={!hist.canUndo && !hist.canRedo} aria-label={t("Undo history")} title={t("Undo history")}
            aria-haspopup="menu" aria-expanded={menuOf === "steps"} onClick={(e) => openFrom("steps", e.currentTarget, stepsMenu())}><Icon name="down" /></button>
        </span>
        <button type="button" className="tb-k tb-help" aria-label={t("Help")} title={t("Help: shortcuts and feedback (? for shortcuts)")}
          aria-haspopup="menu" aria-expanded={menuOf === "help"}
          onClick={(e) => openFrom("help", e.currentTarget, helpMenu())}><Icon name="help" /></button>

        <WinKeys />
      </div>
    </header>
  );
}

/** Minimise, maximise and close, for the bars that drag the window. */
export function WinKeys() {
  const big = useMaximized();
  return (
    <span className="winkeys">
      <button type="button" className="wk" aria-label={t("Minimise")} onClick={() => void windowAction("minimize")}><Icon name="minus" /></button>
      <button type="button" className="wk" aria-label={big ? t("Restore down") : t("Maximise")} title={big ? t("Restore down") : t("Maximise")} onClick={() => void windowAction("toggleMaximize")}><Icon name={big ? "copy" : "max"} /></button>
      <button type="button" className="wk wk-x" aria-label={t("Close")} onClick={() => { if (inTauri()) void windowAction("close"); }}><Icon name="x" /></button>
    </span>
  );
}
