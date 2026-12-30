// Home: what people do most, in the fewest clicks. A stack of widgets the user can hide and reorder (Customise). Play
// with the profiles and quick actions comes first, then the two main sections, For you and From creators you follow,
// with larger headings and bigger cards. Below them: updates, subscribed mods, trending new mods, your characters,
// recent installs, a small GameBanana browser, and last the mods on now that you haven't liked. Each section is a grid that wraps and shows its first rows (two for
// the main ones, one for the rest) with Show more under it (ui/GridRows.tsx), so nothing scrolls sideways and the
// wheel always scrolls the page. The profile chips show what fits on one line and a +N chip for the rest. A widget
// with nothing to show is left out (in Customise it says so instead), except From creators you follow, which says how
// to follow someone. Owner: HOME/PROFILES area.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { dialogs, errorText, fileUrl, PACK_EXTS, type GameState, type ModEntry, type Profile } from "../../lib/api";
import { record } from "../../lib/history";
import { place } from "../../lib/where";
import { placeFor } from "../../lib/places";
import { adultPresetOf, ratingChoicesPref, useCreators, useNsfw } from "../../lib/prefs";
import { useAdult } from "../../lib/adult";
import { useModSubs } from "../../lib/subscriptions";
import { surpriseMe } from "../../lib/recommend";
import { usePortraitBatch } from "../../lib/portraits";
import { charNoun, gameName, gameShort, loadsItself, needsPakLoader } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { emitApp, go, useGame } from "../../lib/store";
import { askToInstall, lackOf } from "../../lib/needs";
import { gameInfo, gbToolId } from "../../lib/gamebanana";
import { checkLiked, toggleLike, useAccount, useLiked, useLikedIds } from "../../lib/account";
import { Badge, Button, Fill, IconButton, Skeleton, timeAgo, Hint } from "../../ui/kit";
import { useProgress } from "../../lib/progress";
import { Icon } from "../../ui/Icon";
import { Portrait } from "../../ui/Portrait";
import { menuFor, menuHandler, openMenu } from "../../ui/ContextMenu";
import { withoutKeys } from "../../lib/menuHints";
import { stillBusy } from "../../lib/clickWait";
import { toast } from "../../ui/toast";
import { checkModUpdates, openModsFolder, rescan } from "../../shell/commands";
import { GbBrowser } from "../browse/GbBrowser";
import { AdultSwitch } from "../browse/AdultSwitch";
import { GbStrip } from "../browse/GbStrip";
import { usePull } from "../browse/Pull";
import { ShowMore, gridKeys, useGridRows } from "../../ui/GridRows";
import { useCheckingUpdates, useMods, useScanning } from "../library/data";
import { getUpdate, getUpdates, updateInQueue, useUpdating } from "../library/actions";
import { pictureOf } from "../library/Preview";
import { useQueuedMods, useQueueStep } from "../browse/cardQueue";
import { useRoster } from "../characters/roster";
import { pickProfile, quickNewProfile } from "../profiles/actions";
import { shownProfiles, useProfiles, useSwitching } from "../profiles/data";
import { newProfileMenu } from "../profiles/menus";
import { ProfileThumb } from "../profiles/ProfileThumb";
import "../profiles/menus";
import { PlayButton } from "./PlayButton";
import { DEFAULT_LAYOUT, WIDGETS, homeLayoutPref, move, normalize, setHomeEditing, setShown, useHomeEditing, type HomeLayout, type WidgetId } from "./layout";
import "./commands";
import "./home.css";
import { LazyImg } from "../../ui/LazyImg";
import { useRest } from "../../ui/firstFrame";
import { pasteShareCode } from "../modtools/shareCode";

const FIRST_WIDGETS = 2;

export function Home() {
  const game = useGame();
  if (!game) return null;
  return <HomeFor key={game.id} game={game} />;
}

function HomeFor({ game }: { game: GameState }) {
  const layout = normalize(homeLayoutPref.use());
  const editing = useHomeEditing();
  const lib = useMods(game.id);
  const creators = useCreators();
  const following = Object.values(creators).some((c) => (c.sub || c.prio) && !c.blocked);
  const subs = useModSubs();
  const subscribed = Object.values(subs).some((s) => s.game === null || s.game === game.gamebananaId);
  const before = useRef<HomeLayout | null>(null);

  // leaving Home ends Customise; the layout so far stays, with one Undo for all of it
  useEffect(() => () => finish(), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!editing) return;
    if (!before.current) before.current = layout;
    // Esc ends Customise (not while typing in a field)
    const esc = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || (e.target as HTMLElement | null)?.closest?.("input, textarea, select, [contenteditable]")) return;
      e.preventDefault();
      finish();
    };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [editing]); // eslint-disable-line react-hooks/exhaustive-deps

  function finish() {
    const from = before.current;
    before.current = null;
    setHomeEditing(false);
    const to = normalize(homeLayoutPref.get());
    // Home shows the new layout: Ctrl+Z still puts the old one back
    if (from && JSON.stringify(from) !== JSON.stringify(to)) {
      record({ label: t("Changed what Home shows"), undo: () => homeLayoutPref.set(from), redo: () => homeLayoutPref.set(to) }, true);
    }
  }
  const put = (l: HomeLayout) => void homeLayoutPref.set(l);
  // the characters widget is named with the game's word ("Your resonators"), here and in Customise
  const noun = charNoun(game.id);
  const titleOf = (id: WidgetId) => id === "characters" ? t("Your {noun}", { noun: noun.toLowerCase() }) : WIDGETS[id].title;
  const tipOf = (id: WidgetId) => id === "characters" ? t("{noun} you have mods for", { noun }) : WIDGETS[id].tip;

  // right-click on a widget's header: hide it, with Undo
  const headerMenu = (id: WidgetId) => (e: MouseEvent) => {
    if (!(e.target as Element | null)?.closest?.("header")) return;
    menuHandler(() => [
      { label: t("Hide from Home"), icon: "hide", onClick: () => {
        const from = normalize(homeLayoutPref.get());
        const to = setShown(from, id, false);
        put(to);
        record({ label: t("Hid {widget} from Home", { widget: titleOf(id) }), undo: async () => homeLayoutPref.set(from), redo: async () => homeLayoutPref.set(to),
          place: place(t("Home › Customise Home"), () => { go("home"); setHomeEditing(true); }, t("Show, hide, and reorder what's on Home")) });
      } },
      // customising already: the way out of it
      editing
        ? { label: t("Done"), icon: "check", title: t("Done (Esc)"), onClick: finish }
        : { label: t("Customise Home"), icon: "layout", onClick: () => setHomeEditing(true) },
    ])(e);
  };

  const body = (id: WidgetId) => {
    switch (id) {
      case "start": return <QuickBar game={game} mods={lib.mods} />;
      case "updates": return <Updates game={game} mods={lib.mods} editing={editing} />;
      case "subscribed": return subscribed ? <GbStrip game={game.id} title={WIDGETS.subscribed.title} query={{ subscribed: true }} />
        : editing ? <Nothing title={WIDGETS.subscribed.title}>{t("Click the bell on a mod's page and gachamod tells you when it updates. Those mods show here.")}</Nothing> : null;
      case "hq": return <GbStrip game={game.id} title={WIDGETS.hq.title} query={{ hq: true, sort: "new" }} />;
      case "foryou": return <GbStrip game={game.id} title={WIDGETS.foryou.title} query={{ sort: "foryou" }} big />;
      // a main section, so it says how to fill it while nobody is followed
      case "followed": return following ? <GbStrip game={game.id} title={WIDGETS.followed.title} query={{ followed: true }} big />
        : <Nothing title={WIDGETS.followed.title} big>{t("Follow a creator (right-click their name) and their new mods show here.")}</Nothing>;
      case "characters": return <Characters game={game} mods={lib.mods} loaded={lib.loaded} editing={editing} />;
      case "recent": return <Recent game={game} mods={lib.mods} loaded={lib.loaded} editing={editing} lib={lib} />;
      case "browser": return <section className="home-w-browser" aria-label="GameBanana"><GbBrowser game={game.id} embedded onExpand={() => go("browse")} /></section>;
      case "likes": return <LikeThese game={game} mods={lib.mods} loaded={lib.loaded} editing={editing} />;
    }
  };

  const rest = useRest();
  const shown = layout.order.filter((id) => editing || !layout.hidden.includes(id));
  // no mods yet: the getting-started prompt (in Recently installed) goes right after Play
  if (!editing && lib.loaded && !lib.mods.length && shown.includes("recent")) {
    shown.splice(shown.indexOf("recent"), 1);
    shown.splice(shown.indexOf("start") + 1, 0, "recent");
  }
  return (
    <div className={`page home${editing ? " is-editing" : ""}`}>
      {editing && (
        <div className="home-edit-bar" role="toolbar" aria-label={t("Customise Home")}>
          <Icon name="layout" />
          <span className="home-edit-t">{t("Customise Home")}</span>
          <span className="grow" />
          <Button size="sm" variant="ghost" icon="undo" onClick={() => put(DEFAULT_LAYOUT)} title={t("Every widget, in the order Home started with")}>{t("Reset")}</Button>
          <Button size="sm" variant="primary" icon="check" onClick={finish} title={t("Done (Esc)")}>{t("Done")}</Button>
        </div>
      )}
      {/* the first frame has Play and the section under it, which fill the window */}
      {(rest || editing ? shown : shown.slice(0, FIRST_WIDGETS)).map((id, i) => {
        const hidden = layout.hidden.includes(id);
        if (!editing) return <div key={id} className={`home-w home-w-${id}`} onContextMenu={headerMenu(id)}>{body(id)}</div>;
        const onKey = (e: KeyboardEvent) => {
          if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
          e.preventDefault();
          put(move(layout, id, e.key === "ArrowUp" ? -1 : 1));
        };
        return (
          <div key={id} className={`home-w home-w-${id} is-edit${hidden ? " is-hidden" : ""}`} onKeyDown={onKey}>
            <div className="home-w-edit">
              <Icon name={WIDGETS[id].icon} />
              <Hint tip={tipOf(id)}>{titleOf(id)}</Hint>
              {hidden && <Badge tone="muted">{t("Hidden")}</Badge>}
              <span className="grow" />
              <IconButton size="sm" icon="up" label={t("Move {widget} up", { widget: titleOf(id) })} title={i === 0 ? t("Already at the top") : t("Move up (Alt+Up)")} disabled={i === 0} onClick={() => put(move(layout, id, -1))} />
              <IconButton size="sm" icon="down" label={t("Move {widget} down", { widget: titleOf(id) })} title={i === shown.length - 1 ? t("Already at the bottom") : t("Move down (Alt+Down)")} disabled={i === shown.length - 1} onClick={() => put(move(layout, id, 1))} />
              <Button size="sm" variant={hidden ? "primary" : "secondary"} icon={hidden ? "eye" : "hide"} onClick={() => put(setShown(layout, id, hidden))}
                title={hidden ? t("Show it on Home") : t("Hide it from Home")}>{hidden ? t("Show") : t("Hide")}</Button>
            </div>
            {!hidden && <div className="home-w-body">{body(id)}</div>}
          </div>
        );
      })}
      {!editing && rest && (
        <div className="home-foot">
          <Button size="sm" variant="ghost" icon="layout" onClick={() => setHomeEditing(true)} title={t("Show, hide, and reorder what's on Home")}>{t("Customise Home")}</Button>
        </div>
      )}
    </div>
  );
}

/** What a widget says when it has nothing to show. `big` is a main section's larger heading. */
function Nothing({ title, big, children }: { title: string; big?: boolean; children: ReactNode }) {
  return (
    <section className={`home-section${big ? " is-big" : ""}`}>
      <header className="home-section-h">{big ? <h2 className="sub-h">{title}</h2> : <h3 className="sub-h">{title}</h3>}</header>
      <p className="hint home-nothing">{children}</p>
    </section>
  );
}

// ── Play, profiles and quick actions ──

function QuickBar({ game, mods }: { game: GameState; mods: ModEntry[] }) {
  const nsfw = useNsfw();
  const [banner, setBanner] = useState<string | null>(null);
  const [bannerOk, setBannerOk] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const pull = usePull(game);
  const scanning = useScanning(game.id);
  const checking = useCheckingUpdates(game.id);
  // Under Hide the switch is left out, so nothing here brings up mods for adults (Settings still has it). Picking
  // Hide on it keeps it in place until Home closes, so the choice shows and can be changed back.
  const hideAdult = adultPresetOf(nsfw, ratingChoicesPref.use()) === "hide";
  const [adultSwitch, setAdultSwitch] = useState(!hideAdult);
  if (!hideAdult && !adultSwitch) setAdultSwitch(true);

  useEffect(() => {
    if (!game.gamebananaId) { setBanner(null); return; }
    let live = true;
    gameInfo(game.gamebananaId).then((g) => { if (live) setBanner(g?.banner ?? null); }).catch(() => {});
    return () => { live = false; };
  }, [game.gamebananaId]);

  const on = mods.length ? mods.filter((m) => m.enabled).length : game.enabledCount;
  const total = mods.length || game.modCount;
  const importerUpdate = !!(game.importerLatest && game.importerVersion && game.importerLatest !== game.importerVersion);
  const status = unready(game) ? t("Not set up for mods yet") : game.viaXxmi
    ? t("{loader} via XXMI", { loader: `${game.importer}${game.importerVersion ? ` ${game.importerVersion}` : ""}` })
    : needsPakLoader(game) && game.gameDir ? (game.loaderSeen ?? t("No mod loader found")) : loadsItself(game) && game.gameDir ? t("Needs no mod loader") : game.importerDir ? t("{loader} loader", { loader: game.importer ?? "" }) : game.gameDir ? t("No mod loader set") : t("Not set up yet");

  const job = (id: string, f: () => Promise<unknown>) => async () => {
    setBusy(id);
    try { await f(); } catch (e) { toast(errorText(e), true); } finally { setBusy(null); }
  };
  const importPack = async () => {
    const r = await dialogs.pickFiles({ title: t("Import a .gachamod"), extensions: PACK_EXTS });
    if (r?.[0]) emitApp({ type: "open-pack", path: r[0] });
  };

  return (
    <section className="home-quick" style={{ "--g-accent": game.accent } as CSSProperties} aria-label={t("Play and profiles")}>
      {banner && bannerOk && <LazyImg className="home-quick-img" src={banner} alt="" decoding="async" onError={() => setBannerOk(false)} />}
      <div className="home-quick-top">
        <div className="home-quick-game">
          <h1 className="home-quick-name">{gameName(game)}</h1>
          <p className="home-quick-status">
            <span>{status}</span>
            {total
              ? <button type="button" className="home-quick-count" onClick={() => go("library")} title={t("Open your mods (Ctrl+3)")}>{tn(total, "{on} of {n} mod on", "{on} of {n} mods on", { on })}</button>
              : !unready(game) && <button type="button" className="home-quick-count" onClick={() => go("browse")} title={t("Find mods on GameBanana (Ctrl+2)")}>{t("No mods yet")}</button>}
            {importerUpdate && <Badge tone="info" icon="update" title={game.importerUpdates ? t("{loader} {version} is out. Play installs it before the game starts. Click for the settings", { loader: game.importer ?? "", version: game.importerLatest ?? "" }) : t("{loader} {version} is out. XXMI Launcher doesn't install updates by itself here. Click for the settings", { loader: game.importer ?? "", version: game.importerLatest ?? "" })}
              onClick={() => go({ view: "settings", section: "xxmi" })}>{game.importerUpdates ? t("Updates at the next Play") : t("{version} available", { version: game.importerLatest ?? "" })}</Badge>}
          </p>
        </div>
        <PlayButton big />
      </div>
      <div className="home-quick-bar">
        <ProfileRow game={game} />
        <div className="home-quick-acts" role="toolbar" aria-label={t("Quick actions")}>
          <IconButton icon="refresh" className={scanning ? "lib-scanning" : undefined} label={scanning ? t("Reading the Mods folder") : t("Rescan")}
            title={scanning ? t("Reading the Mods folder") : t("Reads the Mods folder again, then checks every mod for updates on GameBanana")} disabled={!game.modsDir || scanning} onClick={() => void rescan(game)} />
          <IconButton icon="update" className={checking ? "lib-scanning" : undefined} label={checking ? t("Checking for mod updates") : t("Check for updates")}
            title={checking ? t("Checking for mod updates") : t("Check your mods for updates on GameBanana")} disabled={checking} onClick={() => void checkModUpdates(game)} />
          <IconButton icon="folder" label={t("Open the Mods folder")} title={game.modsDir ? t("Open the Mods folder ({path})", { path: game.modsDir }) : t("No Mods folder yet")} disabled={!game.modsDir} onClick={() => openModsFolder(game)} />
          <IconButton icon="import" label={t("Import .gmod")} title={t("Add mods from a .gmod file")} onClick={() => void job("imp", importPack)()} />
          <IconButton icon="paste" label={t("Paste share code")} title={t("Add the mods and profiles from a share code you copied")} onClick={() => void pasteShareCode()} />
          {pull.on
            ? <IconButton icon="gem" label={pull.word} title={pull.tip} disabled={pull.busy} onClick={pull.run} />
            : <IconButton icon="dice" label={t("Surprise me")} title={t("Open a random mod you might like")} disabled={busy === "dice"} onClick={() => void job("dice", () => surpriseMe(game.id))()} />}
          {adultSwitch && <AdultSwitch />}
        </div>
      </div>
    </section>
  );
}

/** The profile chips: the ones that fit on one line, then a +N chip that shows the rest on more lines (and puts them
 *  away again), then the new-profile chip. The profile that's on always keeps its chip on the first line. */
let lastFit: { sizes: string; width: number; fit: Set<Profile["id"]> } | null = null;
function ProfileRow({ game }: { game: GameState }) {
  const { list: every } = useProfiles(game.id);
  const list = useMemo(() => shownProfiles(every), [every]);
  // a switch started anywhere (here, the sidebar, a menu, search) shows on its chip
  const busy = useSwitching(game.id)?.id ?? null;
  // how far the switch is: its chip fills as the mods are renamed
  const filled = useProgress(busy !== null && "profile_activate");
  const box = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  // the profiles whose chips fit on the first line; null while the chips are measured
  const all = list ?? [];
  // what changes how wide the chips are
  const sizes = `${all.map((p) => `${p.id}:${p.name}:${p.active ? 1 : 0}`).join("|")}|${busy ?? ""}`;
  // the last answer, so Home opens with its chips as they were instead of measuring them again
  const [fit, setFit] = useState<Set<Profile["id"]> | null>(() => (lastFit?.sizes === sizes ? lastFit.fit : null));
  const [width, setWidth] = useState(() => lastFit?.width ?? 0);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    // the first answer comes with the page's own layout, before it is painted
    const ro = new ResizeObserver(() => flushSync(() => setWidth(el.clientWidth)));
    ro.observe(el);
    // a font that loads late changes how wide the chips are
    if (document.fonts?.status === "loading") void document.fonts.ready.then(() => setFit(null));
    return () => ro.disconnect();
  }, []);
  const measured = useRef(`${sizes}${width}`);
  useLayoutEffect(() => {
    if (measured.current === `${sizes}${width}`) return;
    measured.current = `${sizes}${width}`;
    setFit(null);
  }, [sizes, width]);
  useLayoutEffect(() => { if (fit && list && width) lastFit = { sizes, width, fit }; }, [fit, list, sizes, width]);
  useLayoutEffect(() => {
    const el = box.current;
    if (fit !== null || open || !list || !el || !width) return;
    // every chip is drawn for this pass, so each can be measured
    const w = (x: Element | null) => (x ? x.getBoundingClientRect().width : 0);
    const gap = parseFloat(getComputedStyle(el).columnGap) || 0;
    const room = el.clientWidth + 0.5;
    const chip = new Map([...el.querySelectorAll<HTMLElement>(".home-pchip[data-pid]")].map((c) => [c.dataset.pid, w(c)]));
    // the new-profile chip and the arrow beside it
    const add = [...el.querySelectorAll(".home-pchip.add")].reduce((n, x, i) => n + w(x) + (i ? gap : 0), 0);
    const span = (p: Profile) => (chip.get(String(p.id)) ?? 0) + gap;
    if (list.reduce((s, p) => s + span(p), add) <= room) { setFit(new Set(list.map((p) => p.id))); return; }
    const on = list.find((p) => p.active);
    let used = w(el.querySelector(".home-pchip.is-more")) + gap + add + (on ? span(on) : 0);
    const keep = new Set(on ? [on.id] : []);
    for (const p of list) {
      if (p === on) continue;
      if (used + span(p) > room) break;
      used += span(p);
      keep.add(p.id);
    }
    setFit(keep);
  }, [fit, open, list, width]);

  const measuring = fit === null && !open;
  const shown = open || fit === null ? all : all.filter((p) => fit.has(p.id));
  const rest = measuring ? all.length : all.length - shown.length;
  const moreTip = tn(rest, "Show {n} more profile", "Show {n} more profiles");
  return (
    <div ref={box} className="home-profiles" role="group" aria-label={t("Profiles")} onKeyDown={(e) => gridKeys(e, ".home-pchip")}>
      {list === null && <Skeleton className="home-pchip-skel" />}
      {shown.map((p) => (
        <button key={p.id} type="button" data-pid={p.id} className={`home-pchip${p.active ? " on" : ""}`} aria-pressed={p.active}
          style={p.color ? ({ "--p-color": p.color } as CSSProperties) : undefined}
          title={busy === p.id ? t("Switching to {profile}", { profile: p.name })
            : p.active ? (p.hotkey ? t("{profile} is on ({key} in game). Click to see the mods", { profile: p.name, key: p.hotkey }) : t("{profile} is on. Click to see the mods", { profile: p.name }))
            : p.hotkey ? t("Switch to {profile} ({key} in game)", { profile: p.name, key: p.hotkey }) : t("Switch to {profile}", { profile: p.name })}
          onClick={() => pickProfile(game.id, p, list)} onContextMenu={menuHandler(() => withoutKeys(menuFor("profile", { game: game.id, id: p.id })))}>
          <ProfileThumb game={game.id} profileId={p.id} profile={p} size="mini" px={26} />
          <span className="home-pchip-t">{p.name}</span>
          {busy === p.id ? <span className="spin" aria-hidden="true" /> : p.active ? <Icon name="check" className="home-pchip-on" /> : null}
          <Fill value={busy === p.id ? filled : null} />
        </button>
      ))}
      {open
        ? <button type="button" className="home-pchip is-more" aria-expanded onClick={() => setOpen(false)}>{t("Show less")}</button>
        : rest > 0 && (
          <button type="button" className="home-pchip is-more" aria-expanded={false} onClick={() => setOpen(true)} title={moreTip} aria-label={moreTip}>
            +{rest}
          </button>
        )}
      <button type="button" className="home-pchip add" onClick={() => void quickNewProfile(game.id)} onContextMenu={menuHandler(() => newProfileMenu(game.id))}
        title={t("Save the mods on now as a new profile")} aria-label={t("New profile")}>
        <Icon name="plus" />
      </button>
      <button type="button" className="home-pchip add is-menu" aria-haspopup="menu" aria-label={t("More ways to make a profile")}
        title={t("More ways to make a profile: one with no mods, or with the name and icon picked first")}
        onClick={(e) => openMenu(e.currentTarget, newProfileMenu(game.id))}>
        <Icon name="down" />
      </button>
    </div>
  );
}

// ── a section of tiles with its own header (updates, characters, recent installs) ──

/** One row of tiles that wraps, with Show more under it. Each item is a list item with a key; its button has the
 *  class home-item, which the arrow keys move between. */
function Row({ title, count, items, kind, actions, more, moreLabel, moreTip }: {
  title: string; count?: number; items: ReactNode[];
  /** "chars" lays out the smaller character tiles. */
  kind?: "chars";
  /** Buttons in the header, before the one that opens the full page. */
  actions?: ReactNode;
  more?: () => void; moreLabel?: string; moreTip?: string;
}) {
  const grid = useGridRows(1, items.length, kind ?? "tiles");
  return (
    <section className="home-section" aria-label={title}>
      <header className="home-section-h">
        <h3 className="sub-h">{title}{count !== undefined && <span className="home-n">{count}</span>}</h3>
        <span className="grow" />
        {actions}
        {more && <Button size="sm" variant="ghost" iconRight="chevron" onClick={more} title={moreTip}>{moreLabel ?? t("See all")}</Button>}
      </header>
      <div ref={grid.ref} className={`home-row${kind ? ` is-${kind}` : ""}`} role="list" onKeyDown={(e) => gridKeys(e, ".home-item")}>{items.slice(0, grid.limit)}</div>
      <ShowMore grid={grid} items=".home-item" />
    </section>
  );
}

function ModThumb({ mod }: { mod: ModEntry }) {
  const pic = pictureOf(mod, useAdult());
  const src = fileUrl(pic.thumb ?? pic.src);
  const [broken, setBroken] = useState(false);
  useEffect(() => setBroken(false), [src]);
  return (
    <span className={`home-tile-img${pic.blur ? " nsfw-blur" : ""}`}>
      {src && !broken ? <LazyImg src={src} alt="" decoding="async" draggable={false} onError={() => setBroken(true)} /> : <Icon name="image" className="thumb-ph" />}
    </span>
  );
}

/** A tile's Update button, or what the download queue is doing with that update once it's going. */
function UpdateTileButton({ game, mod }: { game: GameState["id"]; mod: ModEntry }) {
  const step = useQueueStep(game, mod.source?.modId ?? 0);
  const finding = useUpdating(mod.id);
  if (step) {
    const q = updateInQueue(step);
    return <Button size="sm" variant="ghost" icon={q.icon} className="home-tile-btn" onClick={q.run} title={q.title}>{q.label}</Button>;
  }
  return (
    <Button size="sm" icon="downloads" className="home-tile-btn" busy={finding} onClick={() => void getUpdate(game, mod)}
      title={finding ? t("Finding the newer file on GameBanana") : t("Download the newest version")}>{finding ? t("Finding file") : t("Update")}</Button>
  );
}

function Updates({ game, mods, editing }: { game: GameState; mods: ModEntry[]; editing: boolean }) {
  const [busy, setBusy] = useState(false);
  // how many of the updates being fetched are done, of how many
  const [done, setDone] = useState<[number, number]>([0, 0]);
  const queued = useQueuedMods(game.id);
  const list = mods.filter((m) => m.updateAvailable && m.source);
  // the ones the download queue isn't getting already
  const due = list.filter((m) => !queued.has(m.source!.modId));
  if (!list.length) return editing ? <Nothing title={WIDGETS.updates.title}>{t("Every mod is up to date.")}</Nothing> : null;
  const all = async () => {
    const todo = [...due];
    setBusy(true);
    setDone([0, todo.length]);
    try { await getUpdates(game.id, todo, (n, of) => setDone([n, of])); } finally { setBusy(false); }
  };
  return (
    <Row title={WIDGETS.updates.title} count={list.length}
      actions={(due.length > 1 || busy) && (
        <Button size="sm" icon="downloads" busy={busy} progress={done[1] ? done[0] / done[1] : null} onClick={() => void all()} title={t("Download every update listed here")}>
          {busy ? t("Finding files") : t("Update all {n}", { n: due.length })}
        </Button>
      )}
      more={() => go({ view: "library", tab: "updates" })} moreLabel={t("View updates")} moreTip={t("Every mod with an update in one list, to pick which to update")}
      items={list.map((m) => (
        <div key={m.id} role="listitem" className="home-tile" onContextMenu={menuHandler(() => withoutKeys(menuFor("mod", { game: game.id, mod: m }), ["Enter"]))}>
          <button type="button" className="home-item home-tile-main" onClick={() => go({ view: "library", modId: m.id })} title={t("{mod}. Click for details", { mod: m.name })}>
            <ModThumb mod={m} />
            <span className="home-tile-name">{m.name}</span>
          </button>
          <UpdateTileButton game={game.id} mod={m} />
        </div>
      ))} />
  );
}

function Characters({ game, mods, loaded, editing }: { game: GameState; mods: ModEntry[]; loaded: boolean; editing: boolean }) {
  const roster = useRoster(game.id, mods);
  const withMods = (roster ?? []).filter((c) => c.mods.length > 0 && !c.hidden)
    .sort((a, b) => b.mods.length - a.mods.length || b.last - a.last).slice(0, 40);
  usePortraitBatch(game.id, withMods.map((c) => c.name));
  const noun = charNoun(game.id);
  const title = t("Your {noun}", { noun: noun.toLowerCase() });
  if (!loaded) return null;
  if (!withMods.length) return editing ? <Nothing title={title}>{t("{noun} you have mods for show here.", { noun })}</Nothing> : null;
  return (
    <Row title={title} count={withMods.length} kind="chars" more={() => go({ view: "library", tab: "roster" })} moreLabel={t("All {noun}", { noun: noun.toLowerCase() })}
      items={withMods.map((c) => (
        <div key={c.name} role="listitem" className="home-cell">
          <button type="button" className="home-item home-char" onClick={() => go({ view: "library", character: c.name })}
            title={tn(c.mods.length, "{name}: {n} mod, {on} on. Click for their mods", "{name}: {n} mods, {on} on. Click for their mods", { name: c.name, on: c.on })}
            onContextMenu={menuHandler(() => withoutKeys(menuFor("character", { game: game.id, name: c.name })))}>
            <Portrait game={game.id} name={c.name} icon={c.icon} size={64} />
            <span className="home-char-t">{c.name}</span>
            <span className="home-char-n">{c.on ? t("{on} of {n} on", { on: c.on, n: c.mods.length }) : tn(c.mods.length, "{n} mod", "{n} mods")}</span>
          </button>
        </div>
      ))} />
  );
}

/** Mods can't work in the game yet. A Mods folder that is gone for now was set up. */
const unready = (g: GameState) => { const lack = lackOf(g); return !!lack && lack !== "gone"; };

function Recent({ game, mods, loaded, editing, lib }: { game: GameState; mods: ModEntry[]; loaded: boolean; editing: boolean;
  /** The list's read: a failed one is said with Try again, never as "No mods yet". */
  lib: Pick<ReturnType<typeof useMods>, "error" | "scanning" | "rescan"> }) {
  const scanFill = useProgress(lib.scanning && "library_scan");
  const recent = [...mods].sort((a, b) => b.installedAt - a.installedAt).slice(0, 16);
  if (!loaded) return null;
  if (!mods.length && !editing && unready(game)) {
    return (
      <section className="home-section home-first">
        <header className="home-section-h"><h3 className="sub-h">{t("{game} isn't set up for mods yet", { game: gameName(game) })}</h3></header>
        <p className="hint">{t("Mods you download meanwhile are kept.")}</p>
        <span className="row">
          <Button variant="primary" icon="zap" onClick={() => askToInstall(game.id)}>{t("Set up {game}", { game: gameShort(game) })}</Button>
          <Button icon="browse" onClick={() => go("browse")}>{t("Browse mods")}</Button>
        </span>
      </section>
    );
  }
  if (lib.error && !mods.length) {
    const fix = placeFor(lib.error.text);
    return (
      <section className="home-section home-first">
        <header className="home-section-h"><h3 className="sub-h">{t("Couldn't read your mods")}</h3></header>
        <p className="hint">{lib.error.text}</p>
        <span className="row">
          <Button icon="refresh" busy={lib.scanning} progress={scanFill} onClick={() => void lib.rescan(true)} title={t("Reads the Mods folder again")}>{t("Try again")}</Button>
          {fix && <Button onClick={fix.run}>{fix.label}</Button>}
        </span>
      </section>
    );
  }
  if (!recent.length) {
    return editing ? <Nothing title={WIDGETS.recent.title}>{t("Mods you install show here.")}</Nothing> : mods.length ? null : (
      <section className="home-section home-first">
        <header className="home-section-h"><h3 className="sub-h">{t("No mods yet")}</h3></header>
        <p className="hint">{t("Pick one in Browse and press Install. A mod file you downloaded yourself can be dropped anywhere on this window.")}</p>
        <span><Button variant="primary" icon="browse" onClick={() => go("browse")}>{t("Browse mods")}</Button></span>
      </section>
    );
  }
  return (
    <Row title={WIDGETS.recent.title} more={() => go("library")} moreLabel={t("All mods")}
      items={recent.map((m) => (
        <div key={m.id} role="listitem" className="home-cell">
          <button type="button" className={`home-item home-tile${m.enabled ? "" : " off"}`} onClick={() => go({ view: "library", modId: m.id })}
            title={m.enabled ? m.name : t("{mod} (off)", { mod: m.name })} onContextMenu={menuHandler(() => withoutKeys(menuFor("mod", { game: game.id, mod: m }), ["Enter"]))}>
            <ModThumb mod={m} />
            <span className="home-tile-name">{m.name}</span>
            <span className="hint home-tile-sub">{t("{character}, {when}", { character: m.character ?? t("No character"), when: timeAgo(m.installedAt) })}</span>
          </button>
        </div>
      ))} />
  );
}

// ── the mods in use without a like ──

/** The mods on now that came from GameBanana and that the member hasn't liked there, the ones in use longest first.
 *  A mod liked here stays (as Liked, to take back) until Home opens again. */
function LikeThese({ game, mods, loaded, editing }: { game: GameState; mods: ModEntry[]; loaded: boolean; editing: boolean }) {
  const acc = useAccount();
  const liked = useLikedIds();
  const [kept, setKept] = useState<ReadonlySet<number>>(() => new Set());
  if (!loaded) return null;
  const seen = new Set<number>();
  const since = (m: ModEntry) => m.installedAt || Number.MAX_SAFE_INTEGER;
  const list = mods
    .filter((m) => (m.enabled || m.standby) && m.source?.site === "gamebanana" && m.source.modId > 0 && !gbToolId(m.source.url)
      // GameBanana has no like on the member's own mod
      && !(acc.user && m.source.submitter === acc.user.name))
    .sort((a, b) => since(a) - since(b))
    .filter((m) => {
      const id = m.source!.modId;
      if (seen.has(id)) return false;
      seen.add(id);
      return kept.has(id) || !liked.includes(id);
    });
  if (!list.length) return editing ? <Nothing title={WIDGETS.likes.title}>{t("Mods you have on that you haven't liked on GameBanana show here.")}</Nothing> : null;
  return (
    <Row title={WIDGETS.likes.title} count={list.filter((m) => !liked.includes(m.source!.modId)).length}
      items={list.map((m) => <LikeTile key={m.id} game={game.id} mod={m} onLike={(id) => setKept((k) => new Set(k).add(id))} />)} />
  );
}

/** One mod with a Like button. Signed in, it asks GameBanana once a session whether the member liked it there
 *  already; signed out, Like signs in first and sends the like after. */
function LikeTile({ game, mod, onLike }: { game: GameState["id"]; mod: ModEntry; onLike: (modId: number) => void }) {
  const id = mod.source!.modId;
  const acc = useAccount();
  const signedIn = acc.available && !!acc.user;
  const liked = useLiked(id);
  const [busy, setBusy] = useState(false);
  useEffect(() => { if (signedIn) checkLiked(id); }, [id, signedIn]);
  const creator = mod.source?.submitter;
  const like = () => {
    if (busy) { stillBusy(); return; }
    setBusy(true);
    if (!liked) onLike(id);
    // a short pause before the same button sends again
    void toggleLike(id, mod.name).finally(() => window.setTimeout(() => setBusy(false), 400));
  };
  return (
    <div role="listitem" className="home-tile" onContextMenu={menuHandler(() => withoutKeys(menuFor("mod", { game, mod }), ["Enter"]))}>
      <button type="button" className="home-item home-tile-main" onClick={() => go({ view: "library", modId: mod.id })} title={t("{mod}. Click for details", { mod: mod.name })}>
        <ModThumb mod={mod} />
        <span className="home-tile-name">{mod.name}</span>
        {creator && <span className="hint home-tile-sub">{t("by {creator}", { creator })}</span>}
      </button>
      <Button size="sm" variant="ghost" icon="heart" className={`home-tile-btn${liked ? " is-liked" : ""}`} aria-pressed={liked} onClick={like}
        title={liked ? t("You liked it on GameBanana. Click to take the like back")
          : !signedIn ? t("Sign in to GameBanana and like it")
          : creator ? t("Likes show {creator} that people use it", { creator }) : t("Like on GameBanana")}>
        {liked ? t("Liked") : t("Like")}
      </Button>
    </div>
  );
}
