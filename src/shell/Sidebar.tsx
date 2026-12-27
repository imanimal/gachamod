// The sidebar: the GameBanana account, the current game with a row of the others under it (GamesPanel.tsx has the list of all), big
// view buttons, the game's profiles one click away, and Play at the bottom. Browse and Downloads carry the soft
// first-time rings (hints.ts). Folds to an icon rail with Ctrl+B or its
// button (remembered). When the window is short the profile list scrolls and the rest stays. The views and the
// profiles can be dragged into another order, or moved with Alt+Up and Alt+Down (ui/dragSort.ts).
// Mods and the profiles take mods dragged in the app (ui/dnd.ts): a Browse mod dropped on Mods installs (or updates),
// mods dropped on a profile go in it (a Browse mod installs first).
// Layout attributes on <html> (set by lib/theme.ts): data-density, data-sidebar, data-nav.
// Owner: SHELL area.
import { useCallback, useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent as ReactMouseEvent } from "react";
import { flushSync } from "react-dom";
import { errorText, queue, type GameState, type Profile } from "../lib/api";
import { gameName, gameShort } from "../lib/games";
import { stops, t, tn } from "../lib/i18n";
import { extensionPages, useExtensions } from "../lib/extensions";
import { allGames, currentGame, currentRoute, go, setGame, useBadges, useDailyGames, useGame, useRoute, type View } from "../lib/store";
import { jsonPref } from "../lib/prefs";
import { Icon } from "../ui/Icon";
import { Fill } from "../ui/kit";
import { PadHint } from "../ui/Pad";
import { useBumpersTaken } from "../lib/pad";
import { useProgress } from "../lib/progress";
import { GameBadge } from "../ui/GameBadge";
import { menuFor, openMenu, type MenuEntry } from "../ui/ContextMenu";
import { moveMenu, useDragSort } from "../ui/dragSort";
import { withoutKeys } from "../lib/menuHints";
import { SideDeco } from "../ui/Deco";
import { toast } from "../ui/toast";
import { useDragging, useDropTarget } from "../ui/dnd";
import { libIndexNow } from "../screens/browse/state";
import { useProfileDrop } from "../screens/library/drops";
import { PlayButton } from "../screens/home/PlayButton";
import { extIcon } from "../screens/extensions/Extensions";
import { pickProfile, profileTip, quickNewProfile, renameProfile, requestEdit } from "../screens/profiles/actions";
import { shownProfiles, useProfileOrder, useProfiles, useSwitching } from "../screens/profiles/data";
import { newProfileMenu } from "../screens/profiles/menus";
import { ProfileThumb } from "../screens/profiles/ProfileThumb";
import { NameField, useRenameClick } from "../ui/Rename";
import type { DragSort } from "../ui/dragSort";
import { downloadsTipText, useDownloadsCounts } from "../screens/browse/downloadsTip";
import { useDownloadShare } from "../screens/downloads/share";
import { ShareBar } from "../screens/downloads/ShareBar";
import { AccountCard, MiniAccount } from "./AccountCard";
import { besideView, KEY_VIEWS, VIEW_INFO } from "./names";
import { toggleSide, useSideCollapsed } from "./state";
import { checkModUpdates, openModsFolder, orderGames, rescan } from "./commands";
import { gameSays, GamesPanel } from "./GamesPanel";
import { checkingUpdates, scanningMods } from "../screens/library/data";
import { updateAll } from "../screens/library/menus";
import { useToFix } from "../screens/fixes/found";

// Profiles has its own list under the views
const NAV: View[] = KEY_VIEWS.filter((v) => v !== "profiles");
/** The order the views were dragged into (empty: the first order). Ctrl+1 to Ctrl+6 stay with their views. */
const navOrder = jsonPref<View[]>("ui.navOrder", []);
/** The saved order, with any view it doesn't name (one added later) at its usual place. */
function orderNav(saved: View[]): View[] {
  const out = (Array.isArray(saved) ? saved : []).filter((v, i, a) => NAV.includes(v) && a.indexOf(v) === i);
  NAV.forEach((v, i) => {
    if (out.includes(v)) return;
    const prev = NAV.slice(0, i).reverse().find((p) => out.includes(p));
    out.splice(prev ? out.indexOf(prev) + 1 : 0, 0, v);
  });
  return out;
}

export function Sidebar() {
  const game = useGame();
  const collapsed = useSideCollapsed();
  return (
    <aside className="side" aria-label={t("Sidebar")} data-collapsed={collapsed ? "" : undefined}>
      <div className="side-top">
        {collapsed ? <MiniAccount /> : <AccountCard />}
        <button type="button" className="side-fold" onClick={toggleSide} aria-label={collapsed ? t("Expand the sidebar") : t("Collapse the sidebar")}
          title={collapsed ? t("Expand the sidebar (Ctrl+B)") : t("Collapse the sidebar (Ctrl+B)")}>
          <Icon name="sidebar" />
        </button>
      </div>
      <GameHeader />
      <Nav disabled={!game} />
      {game?.modsDir && <ProfileList game={game} />}
      <SideDeco game={game} />
      <div className="side-foot">{game && <PlayButton />}</div>
    </aside>
  );
}

// ── the current game, and switching ──

function GameHeader() {
  const game = useGame();
  const daily = useDailyGames();
  const collapsed = useSideCollapsed();
  const [open, setOpen] = useState<HTMLElement | null>(null);
  const close = useCallback(() => setOpen(null), []);
  if (!game) {
    return (
      <div className="side-game">
        <button type="button" className="side-game-add" onClick={() => go({ view: "settings", section: "games" })} title={t("Set up a game in Settings")}>
          <Icon name="plus" /><span className="side-game-t">{t("Set up a game")}</span>
        </button>
      </div>
    );
  }
  const others = daily.filter((g) => g.id !== game.id);
  const next = daily[(daily.findIndex((g) => g.id === game.id) + 1) % daily.length]?.id;
  return (
    <div className="side-game" style={{ "--g-accent": game.accent } as CSSProperties}>
      <button type="button" className="side-game-cur" aria-haspopup="dialog" aria-expanded={!!open} onContextMenu={gameCtx(game)}
        title={others.length ? t("{game}. Click for all your games (Ctrl+Tab switches), right-click for more", { game: gameName(game) }) : t("{game}. Click to add a game, right-click for more", { game: gameName(game) })}
        onClick={(e) => { const el = e.currentTarget; setOpen((o) => (o ? null : el)); }}>
        <GameBadge game={game} size={collapsed ? 40 : 34} />
        <span className="side-game-text">
          <span className="side-game-t">{gameName(game)}</span>
          <span className="side-game-s">{gameSays(game)}</span>
        </span>
        <Icon name="down" className="side-game-dd" />
      </button>
      {others.length > 0 && !collapsed && <GameStrip others={others} next={next} more={setOpen} />}
      {open && <GamesPanel anchor={open} onClose={close} />}
    </div>
  );
}
const gameCtx = (g: GameState) => (e: ReactMouseEvent) => { e.preventDefault(); e.stopPropagation(); openMenu({ x: e.clientX, y: e.clientY }, menuFor("game", { id: g.id })); };

/** The other games as one row of icons, in the player's order: a click switches, dragging sorts. When they don't all fit, the last
 *  place opens the list of all (GamesPanel). `next`: the game Ctrl+Tab goes to, the only icon whose tip names the key. */
function GameStrip({ others, next, more }: { others: GameState[]; next?: string; more: (el: HTMLElement) => void }) {
  const sort = useDragSort<string, HTMLDivElement>(others.map((g) => g.id), orderGames, others.length < 2);
  const ref = sort.ref;
  const [fit, setFit] = useState(others.length);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const cs = getComputedStyle(el);
      const gap = parseFloat(cs.columnGap) || 0;
      const room = el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
      const slot = (el.querySelector(".side-g") as HTMLElement | null)?.offsetWidth || 30;
      setFit(Math.max(1, Math.floor((room + gap) / (slot + gap))));
    };
    const ro = new ResizeObserver(() => flushSync(measure));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const over = others.length > fit;
  const list = over ? others.slice(0, fit - 1) : others;
  const rest = others.length - list.length;
  return (
    <div className="side-games" role="group" aria-label={t("Other games")} ref={ref}>
      {list.map((g) => (
        <button key={g.id} type="button" className={`side-g${g.running ? " running" : ""}`} data-pad-tip={g.id === next ? "view+rb" : undefined} title={g.id === next ? t("Switch to {game} (Ctrl+Tab)", { game: gameName(g) }) : t("Switch to {game}", { game: gameName(g) })} aria-label={t("Switch to {game}", { game: gameName(g) })}
          onClick={() => setGame(g.id)} onContextMenu={gameCtx(g)} {...sort.item(g.id)} style={{ "--g-accent": g.accent } as CSSProperties}>
          <GameBadge game={g} size={26} />
        </button>
      ))}
      {rest > 0 && (
        <button type="button" className="side-g side-g-more" title={t("{n} more: {games}", { n: rest, games: others.slice(list.length).map((g) => gameShort(g)).join(", ") })} aria-label={tn(rest, "{n} more game", "{n} more games")}
          onClick={(e) => more(e.currentTarget)}>+{rest}</button>
      )}
    </div>
  );
}

// ── views ──

/** Right-click on a nav item: the everyday actions for that page, then moving it. */
const navMenu = (v: View, move: () => MenuEntry[], updates = 0, problems = 0) => (e: ReactMouseEvent) => {
  e.preventDefault(); e.stopPropagation();
  const at = { x: e.clientX, y: e.clientY };
  if (v === "library") {
    const g = currentGame();
    openMenu(at, [
      g && problems > 0 && { label: t("View problems ({n})", { n: problems }), icon: "warn", title: t("Broken files, mods a game update broke, conflicts, and key clashes"),
        onClick: () => go({ view: "library", tab: "problems" }) },
      g && updates > 0 && { label: t("View updates ({n})", { n: updates }), icon: "update",
        onClick: () => go({ view: "library", tab: "updates" }) },
      g && updates > 0 && { label: t("Update all ({n})", { n: updates }), icon: "downloads", title: t("Download the newest version of every mod with an update"),
        onClick: () => void updateAll(g.id) },
      g && (checkingUpdates(g.id)
        ? { label: t("Checking for mod updates"), icon: "update", disabled: true }
        : { label: t("Check for updates"), icon: "update", onClick: () => void checkModUpdates(g) }),
      g && (scanningMods(g.id)
        ? { label: t("Reading the Mods folder"), icon: "refresh", disabled: true }
        : { label: t("Rescan mods"), icon: "refresh", title: t("Reads the Mods folder again, then checks every mod for updates on GameBanana"), disabled: !g.modsDir, onClick: () => void rescan(g) }),
      g && { label: t("Open Mods folder"), icon: "folder", disabled: !g.modsDir, title: g.modsDir ?? undefined, onClick: () => openModsFolder(g) },
      g && "-",
      ...move(),
    ]);
    return;
  }
  if (v !== "downloads") { openMenu(at, move()); return; }
  void queue.get().then((s) => {
      const failed = s.items.filter((i) => i.state === "failed" && allGames().find((g) => g.id === i.req.game)?.modsDir);
      openMenu(at, [
        // in Downloads already: Browse, where downloads come from
        currentRoute().view === "downloads"
          ? { label: t("Browse GameBanana"), icon: "browse", keys: `Ctrl+${KEY_VIEWS.indexOf("browse") + 1}`, onClick: () => go("browse") }
          : { label: t("Open Downloads"), icon: "downloads", keys: `Ctrl+${KEY_VIEWS.indexOf("downloads") + 1}`, onClick: () => go("downloads") },
        failed.length > 0 && { label: t("Retry failed ({n})", { n: failed.length }), icon: "refresh", title: t("Try every failed download again"),
          onClick: () => void queue.retryMany(failed.map((i) => i.id)).catch((err) => toast(errorText(err), true)) },
        "-",
        ...move(),
      ]);
  }).catch((err) => toast(errorText(err), true));
};

/** Mods takes a Browse mod that isn't installed or has an update: dropped, it installs or updates like the card's
 *  button. */
function useModsDrop(game: string | null, off: boolean) {
  const state = (gbModId: number) => {
    const have = game ? libIndexNow(game).byMod.get(gbModId) : undefined;
    return !have ? "new" : have.some((m) => m.updateAvailable) ? "update" : "current";
  };
  // what the dragged mod is to the library, read as the drag starts
  const p = useDragging();
  const now = p?.kind === "gb" ? state(p.gbModId) : null;
  return useDropTarget({
    accepts: (d) => !off && !!game && d.kind === "gb" && d.game === game && state(d.gbModId) !== "current",
    // the install or update says so itself (App.tsx)
    onDrop: () => {},
    label: now === "update" ? t("Update") : t("Install"),
    installOnly: true,
  });
}

/** LB on the page a controller's LB opens, RB on RB's, unless the page itself takes them (a character's outfit tabs). */
function BumperHint({ view }: { view: View }) {
  const now = useRoute().view, taken = useBumpersTaken();
  if (taken || view === now) return null;
  return view === besideView(now, -1) ? <PadHint keys={[["lb"]]} /> : view === besideView(now, 1) ? <PadHint keys={[["rb"]]} /> : null;
}

function Nav({ disabled }: { disabled: boolean }) {
  const route = useRoute();
  const badges = useBadges();
  const toFix = useToFix(useGame()?.id);
  const dl = useDownloadsCounts();
  const share = useDownloadShare();
  const game = useGame();
  const pages = extensionPages(useExtensions(), game?.id);
  const order = orderNav(navOrder.use());
  const custom = order.some((v, i) => v !== NAV[i]);
  const labelOf = (v: View) => VIEW_INFO[v].label;
  const sort = useDragSort<View, HTMLElement>(order, (next, v) => void navOrder.set(next, t("Moved {page} in the sidebar", { page: labelOf(v) })), disabled);
  const modsDrop = useModsDrop(game?.id ?? null, disabled);
  const move = (v: View) => (): MenuEntry[] => [...moveMenu(sort, v),
    custom && { label: t("Reset order"), icon: "undo",
      onClick: () => void navOrder.set([], t("Reset the sidebar order")) }];
  return (
    <nav className="side-nav" aria-label={t("Views")} ref={sort.ref}>
      {order.map((v) => {
        // Mods has one number: what is under To fix, in red while some of it is new. Updates have theirs on their own tab
        const { left, fresh } = v === "library" ? toFix : { left: 0, fresh: 0 };
        const b = v !== "library" ? badges[v] : left ? { count: left, tone: fresh ? "bad" : "muted" } : undefined;
        const label = labelOf(v);
        const key = KEY_VIEWS.indexOf(v) + 1;
        // without a game Home is the first-start page, which finds one
        const off = disabled && v !== "settings" && v !== "home";
        const count = v === "downloads" ? (b?.count ? downloadsTipText(dl) : "") : fresh ? stops([t("{n} to fix, {fresh} new", { n: left, fresh }), t("Click the number to see them")])
          : left ? tn(left, "{n} problem to fix. Click the number to see it", "{n} problems to fix. Click the number to see them")
          : b?.count ? t("{n} to look at", { n: b.count }) : "";
        // the number on Mods opens the Problems tab; the rest of the button opens Mods as usual
        const updates = v === "library" ? badges.library?.count ?? 0 : 0;
        // each part is a whole sentence of its own
        const tip = stops([t("{page} (Ctrl+{key})", { page: label, key }), count, updates ? tn(updates, "{n} mod has an update", "{n} mods have an update") : ""]
          .filter(Boolean));
        // Extensions opens from Settings, so Settings stays marked there
        const on = route.view === v || (v === "settings" && route.view === "extensions" && !route.ext);
        return (
          <button key={v} type="button" className={`nv${on ? " on" : ""}${v === "library" && modsDrop.over ? " dnd-over" : ""}`} aria-current={on ? "page" : undefined}
            ref={v === "library" ? modsDrop.ref : undefined}
            onClick={(e) => (!(e.target as Element).closest(".nv-b") ? go(v) : v === "library" ? go({ view: "library", tab: "problems" }) : go(v))}
            title={tip} aria-label={v === "downloads" && share ? t("Downloads, {pct}%", { pct: share.pct }) : undefined} disabled={off} data-view={v} onContextMenu={off ? undefined : navMenu(v, move(v), updates, left)} {...sort.item(v)}>
            <Icon name={VIEW_INFO[v].icon} /><span className="nv-t" title={label}>{label}</span>
            {b && <span className={`nv-b t-${b.tone ?? "accent"}`}>{b.count ? <span>{b.count}</span> : null}</span>}
            {v === "downloads" && share && <ShareBar key={share.batch} share={share} />}
            <span className="nv-fill" aria-hidden="true" />
            {!off && <BumperHint view={v} />}
          </button>
        );
      })}
      {pages.map((e) => {
        const p = e.manifest!.page!;
        const on = route.view === "extensions" && route.ext === e.id;
        return (
          <button key={e.id} type="button" className={`nv nv-ext${on ? " on" : ""}`} aria-current={on ? "page" : undefined} disabled={disabled}
            onClick={() => go({ view: "extensions", ext: e.id })} title={p.title === e.manifest!.name ? p.title : t("{page}, from {extension}", { page: p.title, extension: e.manifest!.name })} data-view="extensions">
            <Icon name={extIcon(p.icon)} /><span className="nv-t" title={p.title}>{p.title}</span>
            <span className="nv-fill" aria-hidden="true" />
          </button>
        );
      })}
    </nav>
  );
}

// ── profiles ──

function ProfileList({ game }: { game: GameState }) {
  const { list: all, move } = useProfileOrder(game.id, useProfiles(game.id).list);
  const list = shownProfiles(all);
  const [renaming, setRenaming] = useState<number | null>(null);
  const sort = useDragSort<number>((list ?? []).map((p) => p.id), move, list === null || renaming !== null);
  const collapsed = useSideCollapsed();
  const route = useRoute();
  // a switch started anywhere (this list, Home, a menu, search) shows here
  const busy = useSwitching(game.id)?.id ?? null;
  // how far the switch is: its button fills as the mods are renamed
  const filled = useProgress(busy !== null && "profile_activate");

  const create = () => void quickNewProfile(game.id);
  const createMenu = (e: ReactMouseEvent) => { e.preventDefault(); e.stopPropagation(); openMenu({ x: e.clientX, y: e.clientY }, newProfileMenu(game.id)); };
  // the folded sidebar shows no names, so a rename there opens the profile's own place for it
  const rename = (p: Profile) => (collapsed ? requestEdit(p.id, "rename") : setRenaming(p.id));

  const ctx = (p: Profile) => (e: ReactMouseEvent) => {
    const items = withoutKeys(menuFor("profile", { game: game.id, id: p.id }), ["F2"]);
    const fallback: MenuEntry[] = [
      { label: p.active ? t("Active") : t("Switch to {name}", { name: p.name }), icon: "swap", disabled: p.active, onClick: () => pickProfile(game.id, p, list) },
      currentRoute().view === "profiles" && currentRoute().profile === undefined
        ? { label: t("View mods"), icon: "mods", title: t("See the mods in this profile, and add or take out mods"), onClick: () => go({ view: "profiles", profile: p.id }) }
        : { label: t("Manage profiles"), icon: "profiles", onClick: () => go("profiles") },
    ];
    e.preventDefault(); e.stopPropagation();
    const many = (list?.length ?? 0) > 1;
    // Rename turns the name here into a field, like F2
    const here = items.map((x) => (x && typeof x === "object" && "keys" in x && x.keys === "F2" ? { ...x, onClick: () => rename(p) } : x));
    openMenu({ x: e.clientX, y: e.clientY }, [...(here.length ? here : fallback), many && "-", ...(many ? moveMenu(sort, p.id) : [])]);
  };

  return (
    <section className="side-prof" aria-label={t("Profiles")}>
      <div className="side-prof-h">
        {/* the heading opens the profiles page too; the button beside it is the keyboard and controller way there */}
        <button type="button" className="side-h" tabIndex={-1} onClick={() => go("profiles")} title={stops([profileTip(), t("Manage profiles (Ctrl+5)")])}>{t("Profiles")}</button>
        <button type="button" className="side-hk" onClick={() => go("profiles")} aria-label={t("Manage profiles")} title={t("Manage profiles (Ctrl+5)")}><Icon name="sliders" /><BumperHint view="profiles" /></button>
      </div>
      <div className="side-prof-list bar-quiet" role="list" ref={sort.ref}>
        {list === null && <span className="side-prof-wait" aria-hidden="true" />}
        {(list ?? []).map((p) => (
          // the list item adds no box, so the button stays the list's flex item
          <div key={p.id} role="listitem" style={{ display: "contents" }}>
            <SideProfile game={game} p={p} busy={busy === p.id} filled={busy === p.id ? filled : null} collapsed={collapsed} sort={sort}
              // Windows: a slow second click on the name of the one that's on, with its page open, renames it
              selected={p.active && busy === null && route.view === "profiles" && route.profile === p.id}
              renaming={renaming === p.id && !collapsed} onPick={() => pickProfile(game.id, p, list)} onMenu={ctx(p)} onRename={() => rename(p)}
              onRenamed={(name) => { setRenaming(null); if (name) void renameProfile(game.id, p, name); }} />
          </div>
        ))}
        {list !== null && (
          <div role="listitem" className="side-p-split">
            <button type="button" className="side-p side-p-add" onClick={create} onContextMenu={createMenu}
              title={t("New profile from the mods on now")}>
              <span className="side-p-plus"><Icon name="plus" /></span>
              <span className="side-p-t">{t("New profile")}</span>
            </button>
            <button type="button" className="side-p-more" aria-haspopup="menu" aria-label={t("More ways to make a profile")}
              title={t("More ways to make a profile: one with no mods, or with the name and icon picked first")}
              onClick={(e) => openMenu(e.currentTarget, newProfileMenu(game.id))}>
              <Icon name="down" />
            </button>
          </div>
        )}
      </div>
    </section>
  );
}

/** One profile in the sidebar's list. Its name turns into a field to rename it (F2, a double-click on the one that's
 *  on, or a slow second click while its page is open); Enter saves, Esc puts the old name back. */
function SideProfile({ game, p, busy, filled, collapsed, sort, selected, renaming, onPick, onMenu, onRename, onRenamed }: {
  game: GameState; p: Profile; busy: boolean; filled: number | null; collapsed: boolean; sort: DragSort<number, HTMLDivElement>; selected: boolean; renaming: boolean;
  onPick: () => void; onMenu: (e: ReactMouseEvent) => void; onRename: () => void; onRenamed: (name: string | null) => void;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  const renameClick = useRenameClick(selected, onRename);
  // mods dropped here go in the profile
  const drop = useProfileDrop(game.id, p);
  const dropRef = drop.ref;
  const button = useCallback((n: HTMLButtonElement | null) => { ref.current = n; dropRef(n); }, [dropRef]);
  const style = p.color ? ({ "--p-color": p.color } as CSSProperties) : undefined;
  const thumb = <ProfileThumb game={game.id} profileId={p.id} profile={p} size="mini" px={collapsed ? 34 : 28} />;
  if (renaming) {
    return (
      <div className={`side-p is-renaming${p.active ? " on" : ""}`} style={style}>
        {thumb}
        <NameField value={p.name} label={t("Profile name")} maxLength={60} className="side-p-t"
          onDone={(name) => { onRenamed(name); window.setTimeout(() => ref.current?.focus(), 0); }} />
      </div>
    );
  }
  const item = sort.item(p.id);
  return (
    <button ref={button} type="button" className={`side-p${p.active ? " on" : ""}${drop.over ? " dnd-over" : ""}`} aria-current={p.active ? "true" : undefined} style={style}
      title={busy ? t("Switching to {name}", { name: p.name })
        : p.active ? (p.hotkey ? t("{name} is on ({key} in game). Click to see the mods, F2 renames", { name: p.name, key: p.hotkey }) : t("{name} is on. Click to see the mods, F2 renames", { name: p.name }))
        : p.hotkey ? t("Switch to {name} ({key} in game)", { name: p.name, key: p.hotkey }) : t("Switch to {name}", { name: p.name })}
      onClick={onPick} onContextMenu={onMenu} {...item}
      onKeyDown={(e) => { if (e.key === "F2" && !e.altKey && !e.ctrlKey) { e.preventDefault(); onRename(); return; } item.onKeyDown(e); }}>
      {thumb}
      <span className="side-p-t" title={p.name} {...(p.active ? renameClick : {})}>{p.name}</span>
      {busy ? <span className="spin" aria-hidden="true" /> : p.active ? <Icon name="check" className="side-p-on" /> : p.hotkey ? <kbd className="side-p-k">{p.hotkey}</kbd> : null}
      <Fill value={filled} />
    </button>
  );
}
