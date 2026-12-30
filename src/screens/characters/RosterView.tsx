// The roster in Mods: a tile per character (Agents in ZZZ ...) with a sharp portrait, how many mods they have and,
// behind it, the skin they wear now. Clicking one opens their mods (library/ModsScreen.tsx). Before the characters come
// tiles for the mods without one (UI, Tools and fixes ...), which open the same screen for that type. The roster grows on
// its own from GameBanana's character list, the mods you install and the characters you mark as owned (by hand, or
// imported from an optimizer export dropped on the page). "Only with mods", "Owned" and the sort are remembered. The
// search finds characters by name and by their mods, and a tile that stays only for its mods opens with the search on,
// so they are what shows; when no tile is left, it offers the matching mods in All mods.
// The page stays as bare as the roster always was: anything new goes to All mods, not here. Mods (or files from
// Explorer, or a Browse mod) dropped on a tile become that character's (library/drops.ts).
// Owner: LIBRARY area (docs/spec.md, "Library").
import { memo, useDeferredValue, useEffect, useMemo, useRef, useState, type CSSProperties, type DragEvent, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { dialogs, errorText, fileUrl, PACK_EXTS, type GameId, type ModEntry } from "../../lib/api";
import { charCount, charNoun, gameShort } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { toneOf, usePortrait, usePortraitBatch } from "../../lib/portraits";
import { useAdult } from "../../lib/adult";
import { consumeRoute, emitApp, go, keepOnPage, keptOnPage, useGames, useNav, useRoute, type Route } from "../../lib/store";
import { inTauri } from "../../lib/tauri";
import { menuHandler, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { addDropTarget } from "../../ui/DropZone";
import { Icon } from "../../ui/Icon";
import { Button, Chip, Empty, IconButton, PageHeader, SearchField, Select, Skeleton, TextField, Toggle, Waiting } from "../../ui/kit";
import { LazyImg } from "../../ui/LazyImg";
import { Popover } from "../../ui/Popover";
import { inWindow, useRest } from "../../ui/firstFrame";
import { WaitTip } from "../../ui/WaitTip";
import { toast } from "../../ui/toast";
import { modMatches, searchWords } from "../library/data";
import { moveInGrid } from "../library/gridNav";
import { KindIcon } from "../library/KindIcon";
import { LIB_KINDS, libKind, type LibKind } from "../library/kinds";
import { characterMenu } from "../library/menus";
import { charPick, forgetSearch, typePick } from "../library/modFilters";
import { useCharacterDrop } from "../library/drops";
import { useNotWorking } from "../fixes/found";
import { modAdult } from "../library/Preview";
import { modsPlaceOf } from "../library/reveal";
import { ModsNotices } from "../library/ModsNotices";
import { byUid, forgetUid, importOwned, looksLikeExport, saveOwned, savedUid, setOwned, toggleOwned, useOwned, type OwnedSource } from "./owned";
import { TILE_SIZES, rosterOrder, rosterViewPref, useCharacterListState, type RosterChar, type RosterSort } from "./roster";
import { copyShareCode, pasteShareCode } from "../modtools/shareCode";
import "./characters.css";

// the search box keeps its text when you come back from a character's page, or with Back from another screen
const searches = new Map<GameId, string>();
const stepKey = (game: GameId) => `roster.search:${game}`;
/** Mods was left: the next visit starts on every character. */
export const forgetRosterSearch = () => searches.clear();
// and focus goes back to the tile you opened
const opened = new Map<GameId, string>();
/** A character's page says it was open, so the roster gives its tile focus back. */
export const rememberOpened = (game: GameId, name: string) => { opened.set(game, name); };

type KindTileData = (typeof LIB_KINDS)[number] & { mods: ModEntry[] };

export function Roster({ game, roster, mods, loading, ready, notice, unread, tabs }: {
  game: GameId; roster: RosterChar[] | null; mods: ModEntry[]; loading: boolean; ready: boolean;
  /** Shown over the tiles: the Mods folder is missing, or couldn't be read. */
  notice?: ReactNode;
  /** The mods couldn't be read and there's no list from before: `notice` says so, and no tile or count shows. */
  unread?: boolean;
  /** The Mods page switch, first in the header. */
  tabs: ReactNode;
}) {
  const view = rosterViewPref.use();
  const [search, setSearchState] = useState(() => keptOnPage<string>(stepKey(game)) ?? searches.get(game) ?? "");
  const { n: navN } = useNav();
  useEffect(() => { keepOnPage(stepKey(game), search); }, [navN, game, search]);
  const [showHidden, setShowHidden] = useState(false);
  // the route's one-shot flag "hidden" (an Undo toast's link) turns the Hidden chip on
  const flag = useRoute().flag;
  useEffect(() => {
    if (flag !== "hidden") return;
    setShowHidden(true);
    consumeRoute(["flag"]);
  }, [flag]);
  const ref = useRef<HTMLDivElement>(null);
  // Enter while the tiles are still catching up waits for them, so focus never lands on a tile about to go
  const wantFirst = useRef(false);
  // typing again drops a pending Enter
  const setSearch = (s: string) => { searches.set(game, s); setSearchState(s); wantFirst.current = false; };
  const setView = (p: Partial<typeof view>) => void rosterViewPref.set({ ...view, ...p });
  const size = TILE_SIZES.includes(view.size ?? 1) ? view.size ?? 1 : 1, step = TILE_SIZES.indexOf(size);
  const tiles = { "--roster-size": size, "--roster-text": size < 1 ? size ** -.5 : 1 } as CSSProperties;

  const noun = charNoun(game), one = charNoun(game, true).toLowerCase();
  const hiddenCount = roster?.filter((c) => c.hidden).length ?? 0;
  const withMods = roster?.filter((c) => c.mods.length > 0).length ?? 0;
  const ownedCount = roster?.filter((c) => c.owned).length ?? 0;
  // the tiles follow the search a moment behind the typing, so the field stays quick on a big library
  const dSearch = useDeferredValue(search);
  const words = useMemo(() => searchWords(dSearch), [dSearch]);
  const named = (name: string) => { const n = name.toLowerCase(); return words.every((w) => n.includes(w)); };
  // mods for adults are listed like the rest whatever "Mods for adults" says: it only leaves them out of Browse,
  // and here their pictures blur or are left out
  const visible = mods;
  // a character stays when the search names them or any of their mods
  const shown = useMemo(() => {
    const list = roster ? rosterOrder(roster, view, showHidden) : [];
    return words.length ? list.filter((c) => named(c.name) || c.mods.some((m) => modMatches(m, words))) : list;
  }, [roster, view, showHidden, words]); // eslint-disable-line react-hooks/exhaustive-deps
  // the mods without a character, by type; left out while only owned characters show
  const kinds = useMemo<KindTileData[]>(() => {
    if (view.owned) return [];
    const by = new Map<string, ModEntry[]>();
    for (const m of visible) if (!m.character) { const k = libKind(m); by.set(k, [...(by.get(k) ?? []), m]); }
    return LIB_KINDS.map((k) => ({ ...k, mods: by.get(k.value) ?? [] }))
      .filter((k) => k.mods.length && (!words.length || named(k.label) || k.mods.some((m) => modMatches(m, words))));
  }, [visible, view.owned, words]); // eslint-disable-line react-hooks/exhaustive-deps
  const hits = useMemo(() => (words.length ? visible.filter((m) => modMatches(m, words)).length : 0), [visible, words]);
  const bad = useNotWorking(game), brokenIn = (list: ModEntry[]) => (bad.size ? list.filter((m) => m.enabled && bad.has(m.id)).length : 0);
  usePortraitBatch(game, shown.map((c) => c.name));
  // the first frame has a window's worth of tiles
  const rest = useRest();
  useEffect(() => {
    const want = opened.get(game), a = document.activeElement;
    if (!want || (a && a !== document.body && !a.matches(".app > .view"))) return;
    const tile = [...(ref.current?.querySelectorAll<HTMLElement>(".roster-tile") ?? [])].find((el) => el.dataset.name === want);
    if (!tile) return;
    opened.delete(game);
    tile.focus({ preventScroll: true });
  }, [game, shown, rest]);

  const chars = useCharacterListState(game);
  // somebody new: the faces alone don't say what to do with them
  const none = ready && !notice && !mods.length;
  // nobody to show yet while GameBanana's list loads, or when it couldn't be had: said, never "No agents yet"
  const noList = !!roster && !roster.length && chars.state !== "ready";
  const sub = unread || none ? undefined : roster === null ? t("Loading the roster")
    : ownedCount ? t("{n} of {total} have mods installed, you own {owned}", { n: withMods, total: roster.length, owned: ownedCount })
    : t("{n} of {total} have mods installed", { n: withMods, total: roster.length });
  // the empty state names the search the tiles were drawn for
  const q = dSearch.trim();
  const focusFirst = () => ref.current?.querySelector<HTMLElement>(".roster-tile")?.focus();
  useEffect(() => {
    if (!wantFirst.current || dSearch !== search) return;
    wantFirst.current = false;
    focusFirst();
  }, [dSearch, search]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <>
      <PageHeader title={t("Mods")} icon="mods" sub={sub}
        end={<>
          <RosterSizes step={step} onStep={(i) => setView({ size: TILE_SIZES[i] })} />
          <RosterMore game={game} ownedOnly={!!view.owned} setOwnedOnly={(v) => setView({ owned: v })} />
        </>}
        actions={<>
          {tabs}
          <SearchField value={search} onChange={setSearch} className="library-search" placeholder={t("Search {noun} or mods", { noun: noun.toLowerCase() })}
            title={t("Finds {noun} by name, and by their mods' names, tags, and creators. Enter goes to the first one", { noun: noun.toLowerCase() })}
            onEnter={() => { if (search === dSearch) focusFirst(); else wantFirst.current = true; }} />
          <Toggle checked={view.onlyWithMods} onChange={(v) => setView({ onlyWithMods: v })} label={t("Only with mods")}
            title={t("Leave out {noun} with no mods installed", { noun: noun.toLowerCase() })} />
          {view.owned && (
            <Chip on icon="check" count={ownedCount} onClick={() => setView({ owned: false })} title={t("Show every {noun}", { noun: one })}>{t("Owned")}</Chip>
          )}
          <Select<RosterSort> value={view.sort} onChange={(v) => setView({ sort: v })} title={t("Sort the roster")}
            options={[{ value: "mods", label: t("Most mods") }, { value: "recent", label: t("Recently modded") }, { value: "name", label: t("Name") }]} />
          {hiddenCount > 0 && (
            <Chip on={showHidden} icon="hide" count={hiddenCount} onClick={() => setShowHidden((v) => !v)}
              title={showHidden ? t("Leave out the ones you hid") : t("Show the ones you hid. To bring one back for good, right-click and pick Show in the roster")}>{t("Hidden")}</Chip>
          )}
        </>} />

      {notice}
      <ModsNotices game={game} ready={ready} />

      {unread ? null : roster === null || loading || (noList && chars.state === "loading") ? (
        <Waiting what={roster === null || noList ? t("Reading the character list") : t("Reading your mods")}>
          <WaitTip />
          <div className="portraits roster" style={tiles}>{Array.from({ length: Math.ceil(14 / size ** 2) }, (_, i) => <Skeleton key={i} className="roster-skel" />)}</div>
        </Waiting>
      ) : noList ? (
        <Empty icon="warn" title={t("Couldn't get the {noun} list from GameBanana", { noun: one })}
          actions={<Button icon="refresh" onClick={chars.retry} title={t("Asks GameBanana for the list again")}>{t("Try again")}</Button>}>
          {t("Check your connection, then try again.")}
        </Empty>
      ) : !shown.length && !kinds.length ? (
        view.owned && !q && !ownedCount ? (
          <Empty icon="characters" title={t("No owned {noun} yet", { noun: noun.toLowerCase() })} actions={<ImportOwnedButton game={game} />}>
            {t("Import them from an optimizer or scanner export (drop the file here), or press O on one to mark it.")}
          </Empty>
        ) : (
          <Empty icon="characters" title={q ? t("No {noun} by that name", { noun: one }) : view.onlyWithMods ? t("No {noun} with mods yet", { noun: noun.toLowerCase() }) : t("No {noun} yet", { noun: noun.toLowerCase() })}
            actions={hits > 0 && (
              <Button variant="primary" icon="mods" onClick={() => go({ view: "library", tab: "all", search: q })}
                title={t("Opens All mods with this search")}>{tn(hits, "Show {n} matching mod", "Show {n} matching mods")}</Button>
            )}>
            {!q && view.onlyWithMods ? t("Turn off \"Only with mods\" to see everyone.") : null}
          </Empty>
        )
      ) : (
        <>
        {none && !q && (
          <Empty icon="mods" title={t("No mods yet")} actions={<Button variant="primary" icon="browse" onClick={() => go("browse")}>{t("Browse mods")}</Button>}>
            {t("Pick a character to find skins for them.")}
          </Empty>
        )}
        <div ref={ref} className="portraits roster" style={tiles} role="group" aria-label={noun} onKeyDown={(e) => moveInGrid(e, ref.current, ".portrait")}>
          {kinds.map((k) => <KindTile key={k.value} game={game} k={k} broken={brokenIn(k.mods)} find={q && !named(k.label) ? q : undefined} />)}
          {(rest ? shown : shown.slice(0, inWindow(130 * size, 180 * size, 40))).map((c) => <Tile key={c.name} game={game} c={c} broken={brokenIn(c.mods)} find={q && !named(c.name) ? q : undefined} />)}
        </div>
        </>
      )}
    </>
  );
}

/** A tile's page. `find`: the search the tile stays for only by its mods, which the page then opens with, on the first
 *  one's outfit tab. */
function openTile(game: GameId, page: Route, mods: ModEntry[], find: string | undefined) {
  forgetSearch(game, page.character ? charPick(page.character) : typePick(page.kind as LibKind));
  const hit = find ? mods.find((m) => modMatches(m, searchWords(find))) : undefined;
  go(hit ? { ...page, outfit: modsPlaceOf(hit).outfit, search: find } : page);
}

/** `broken`: how many mods that are on there don't work. */
const Tile = memo(function Tile({ game, c, broken: bad, find }: { game: GameId; c: RosterChar; broken: number; find?: string }) {
  const adult = useAdult();
  const best = usePortrait(game, c.name, c.icon, true);
  const drop = useCharacterDrop(game, c.name);
  const [broken, setBroken] = useState<ReadonlySet<string>>(new Set());
  let p = best;
  while (p.src && broken.has(p.src) && p.next) p = p.next;
  const wearing = c.mods.find((m) => m.enabled && m.preview && adult(modAdult(m)) === "show");
  const n = c.mods.length;
  const initials = c.name.split(/[\s:()]+/).filter(Boolean).slice(0, 2).map((w) => w[0]!.toUpperCase()).join("");
  const onKey = (e: KeyboardEvent) => {
    if (e.key.toLowerCase() !== "o" || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    // on a roster of owned ones only, the tile goes away: that toasts with Undo
    void toggleOwned(game, c.name, !!rosterViewPref.get().owned && c.owned);
  };
  const mods = !n ? t("no mods yet") : bad ? brokenTip(n, c.on, bad) : c.on ? tn(n, "{n} mod, {on} on", "{n} mods, {on} on", { on: c.on }) : tn(n, "{n} mod, off", "{n} mods, all off");
  return (
    <button ref={drop.ref} type="button" className={`portrait roster-tile${n ? "" : " dim"}${c.hidden ? " is-hidden" : ""}${c.owned ? " is-owned" : ""}${drop.over ? " dnd-over" : ""}`}
      title={c.owned ? t("{name}: {mods}, owned", { name: c.name, mods }) : t("{name}: {mods}", { name: c.name, mods })}
      data-name={c.name} data-tone={toneOf(c.name)} data-on={c.on || undefined} onClick={() => openTile(game, { view: "library", character: c.name }, c.mods, find)} onKeyDown={onKey}
      onContextMenu={menuHandler(() => characterMenu(game, c.name, true))}>
      {wearing && <span className="portrait-bg"><LazyImg src={fileUrl(wearing.thumb ?? wearing.preview)} alt="" decoding="async" /></span>}
      <span className={`portrait-img${p.sharp ? "" : " is-soft"}`}>
        {p.src && !broken.has(p.src)
          ? <LazyImg src={p.src} alt="" decoding="async" draggable={false} onError={() => setBroken((b) => new Set(b).add(p.src!))} style={p.style} />
          : <span className="roster-tile-initials">{initials}</span>}
      </span>
      {bad > 0 && <BrokenMark />}
      {c.owned && <span className="roster-owned" aria-label={t("Owned")}><Icon name="check" /></span>}
      {n > 0 && <span className="portrait-c"><span>{n}</span></span>}
      <span className="portrait-n">{c.name}</span>
    </button>
  );
});

const brokenTip = (n: number, on: number, broken: number) => tn(n, "{n} mod, {on} on, {broken} broken", "{n} mods, {on} on, {broken} broken", { on, broken });
const BrokenMark = () => <span className="roster-broken" aria-hidden="true"><Icon name="warn" /></span>;

/** A type of mod without a character (UI, Weapons ...): its icon, and behind it a mod of that type that's on. */
function KindTile({ game, k, broken, find }: { game: GameId; k: KindTileData; broken: number; find?: string }) {
  const adult = useAdult();
  const showing = k.mods.find((m) => m.enabled && m.preview && adult(modAdult(m)) === "show");
  const n = k.mods.length, on = k.mods.filter((m) => m.enabled).length;
  const mods = broken ? brokenTip(n, on, broken) : on ? tn(n, "{n} mod, {on} on", "{n} mods, {on} on", { on }) : tn(n, "{n} mod", "{n} mods");
  return (
    <button type="button" className="portrait roster-tile roster-kind" data-kind={k.value} data-tone={toneOf(k.value)} data-on={on || undefined}
      title={t("{name}: {mods}. {what}", { name: k.label, mods, what: k.title })}
      onClick={() => openTile(game, { view: "library", tab: "all", kind: k.value }, k.mods, find)}>
      {showing && <span className="portrait-bg"><LazyImg src={fileUrl(showing.thumb ?? showing.preview)} alt="" decoding="async" /></span>}
      <span className="portrait-img is-soft"><span className="roster-tile-initials"><KindIcon kind={k.value} /></span></span>
      {broken > 0 && <BrokenMark />}
      <span className="portrait-c"><span>{n}</span></span>
      <span className="portrait-n">{k.label}</span>
    </button>
  );
}

/** Dropping an export anywhere on the page marks its characters as owned. Tauri gives paths; in a plain browser (the
 *  demo) the file's text comes with the drop. */
export function useOwnedDrop(game: GameId, page: RefObject<HTMLElement | null>, on: boolean) {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!on) { setOver(false); return; }
    return addDropTarget({
      el: () => page.current,
      accepts: (paths) => paths.length === 1 && looksLikeExport(paths[0]!),
      onOver: setOver,
      onDrop: (paths) => void importOwned(game, { path: paths[0]! }),
    });
  }, [game, on, page]);
  const props = !on || inTauri() ? {} : {
    onDragOver: (e: DragEvent) => { if (e.dataTransfer.types.includes("Files")) { e.preventDefault(); setOver(true); } },
    onDragLeave: (e: DragEvent) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false); },
    onDrop: (e: DragEvent) => {
      const f = e.dataTransfer.files[0];
      setOver(false);
      if (!f || !looksLikeExport(f.name)) return;
      e.preventDefault();
      void f.text().then((text) => importOwned(game, { text }));
    },
  };
  return { over: on && over, props };
}

/** What shows over the page while an export is dragged onto it. */
export function OwnedDropNote({ game }: { game: GameId }) {
  return (
    <div className="char-drop" aria-hidden="true"><Icon name="import" /><strong>{t("Drop to mark these {noun} as owned", { noun: charNoun(game).toLowerCase() })}</strong></div>
  );
}

/** Smaller tiles show more characters at once. */
function RosterSizes({ step, onStep }: { step: number; onStep: (step: number) => void }) {
  return (
    <span className="roster-sizes" role="group" aria-label={t("Tile size")}>
      <IconButton icon="minus" label={t("Smaller tiles")} disabled={step === 0} onClick={() => onStep(step - 1)} />
      <Icon name="grid" />
      <IconButton icon="plus" label={t("Bigger tiles")} disabled={step === TILE_SIZES.length - 1} onClick={() => onStep(step + 1)} />
    </span>
  );
}

/** The header's Share & import menu: sharing and importing .gmod files, and the owned list, which few people need, so it
 *  stays in here. */
function RosterMore({ game, ownedOnly, setOwnedOnly }: { game: GameId; ownedOnly: boolean; setOwnedOnly: (v: boolean) => void }) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const games = useGames();
  const owned = useOwned(game);
  const g = games.find((x) => x.id === game);
  const withMods = games.filter((x) => x.modsDir && x.modCount > 0);
  const noun = charNoun(game).toLowerCase();
  const n = owned?.size ?? 0;
  const importPack = async () => {
    try {
      const files = await dialogs.pickFiles({ title: t("Open a .gachamod file"), extensions: PACK_EXTS });
      if (files?.[0]) emitApp({ type: "open-pack", path: files[0] });
    } catch (e) { toast(errorText(e), true); }
  };
  const items = (btn: HTMLElement): MenuEntry[] => [
    g && { label: t("Share {game} library", { game: gameShort(g) }), icon: "share", disabled: !g.modCount,
      title: g.modCount ? t("Every {game} mod and profile in one .gmod file", { game: gameShort(g) }) : t("This game has no mods to share yet"),
      onClick: () => emitApp({ type: "export-pack", game, scope: "game" }) },
    withMods.length > 1 && { label: t("Share every game"), icon: "share", title: t("Mods and profiles for {games}", { games: withMods.map((x) => gameShort(x)).join(", ") }),
      onClick: () => emitApp({ type: "export-pack", game, scope: "all" }) },
    g && { label: t("Copy share code"), icon: "link", disabled: !g.modCount,
      title: g.modCount ? t("A line of text with links and your settings, to paste in a chat") : t("This game has no mods to share yet"),
      onClick: () => void copyShareCode({ game, scope: "game" }) },
    { label: t("Paste share code"), icon: "paste", title: t("Add the mods and profiles from a share code you copied"), onClick: () => void pasteShareCode() },
    { label: t("Import a .gmod"), icon: "import", title: t("Add the mods and profiles from a .gmod file someone shared"), onClick: () => void importPack() },
    "-",
    { label: t("Show only owned {noun}", { noun }), checked: ownedOnly, title: t("Mark one as owned with O or the right-click menu"), onClick: () => setOwnedOnly(!ownedOnly) },
    { label: t("Import owned {noun}", { noun }), icon: "file", title: t("From an optimizer or scanner export (GOOD, SROD, ZOD, Enka.Network), any JSON that lists them, or pasted names. Dropping the file on this page works too"),
      onClick: () => setAnchor(btn) },
    { label: t("Save owned list as a file"), icon: "export", disabled: !n,
      title: n ? t("Saves the {count} you own as a JSON file. Import it here to get them back, on this PC or another", { count: charCount(game, n) }) : t("Mark some {noun} as owned first", { noun }),
      onClick: () => void saveOwned(game) },
    { label: t("Clear owned list"), icon: "x", disabled: !n,
      title: n ? t("Marks all {count} as not owned. Undo brings them back", { count: charCount(game, n) }) : t("Mark some {noun} as owned first", { noun }),
      onClick: () => void setOwned(game, [...(owned?.values() ?? [])], false, true) },
  ];
  return (
    <>
      <IconButton icon="share" variant="secondary" label={t("Share your mods as a .gmod file, import one, or import the {noun} you own", { noun })} aria-haspopup="menu"
        onClick={(e) => { if (anchor) { setAnchor(null); return; } openMenu(e.currentTarget, items(e.currentTarget)); }} />
      {anchor && <OwnedImport game={game} anchor={anchor} onClose={() => setAnchor(null)} />}
    </>
  );
}

/** The Import owned button on the empty "No owned agents yet" page. */
function ImportOwnedButton({ game }: { game: GameId }) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  return (
    <>
      <Button variant="primary" icon="import" onClick={(e) => setAnchor(anchor ? null : e.currentTarget)} aria-haspopup="dialog" aria-expanded={!!anchor}
        title={t("From an optimizer or scanner export (GOOD, SROD, ZOD, Enka.Network), any JSON that lists them, or pasted names. Dropping the file on this page works too")}>
        {t("Import owned")}
      </Button>
      {anchor && <OwnedImport game={game} anchor={anchor} onClose={() => setAnchor(null)} />}
    </>
  );
}

/** Importing owned characters: pick an export file, read the player's profile by UID, or paste an export or a list
 *  of names. */
function OwnedImport({ game, anchor, onClose }: { game: GameId; anchor: HTMLElement; onClose: () => void }) {
  const [text, setText] = useState("");
  const [uid, setUid] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState<"file" | "uid" | "text" | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const noun = charNoun(game).toLowerCase();
  const enka = byUid(game);
  useEffect(() => { if (enka) void savedUid(game).then((v) => { setSaved(!!v); setUid((u) => u || v); }); }, [enka, game]);
  const run = async (from: OwnedSource) => {
    setBusy("uid" in from ? "uid" : "text" in from ? "text" : "file");
    const r = await importOwned(game, from);
    setBusy(null);
    if (r) onClose();
  };
  const uidOk = /^\d{6,10}$/.test(uid.trim());
  const pick = async () => {
    if (!inTauri()) { file.current?.click(); return; }
    const paths = await dialogs.pickFiles({ title: t("Pick an export that lists your {noun}", { noun }), extensions: ["json", "txt", "csv"] });
    if (paths?.[0]) await run({ path: paths[0] });
  };
  return (
    <>
      <input ref={file} type="file" accept=".json,.txt,.csv,application/json,text/plain" hidden
        onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void f.text().then((txt) => run({ text: txt })); }} />
      <Popover anchor={anchor} onClose={onClose} label={t("Import owned {noun}", { noun })} width="24em">
        <div className="own-import" onKeyDown={(e) => {
          if (e.key !== "Enter" || busy) return;
          if ((e.target as HTMLElement).closest(".own-uid")) { e.preventDefault(); if (uidOk) void run({ uid }); }
          else if (e.ctrlKey && text.trim()) { e.preventDefault(); void run({ text }); }
        }}>
          <Button variant="primary" icon="file" busy={busy === "file"} onClick={() => void pick()} title={t("Genshin Optimizer (GOOD), Star Rail Optimizer (SROD), Zenless Optimizer (ZOD), Enka.Network, HSR scanners, Fribbels, Inventory Kamera, wuwatracker, a file gachamod saved, or any JSON that lists them.")}>{t("Choose an export file")}</Button>
          {enka && (
            <div className="own-uid">
              <TextField label={t("Or read your profile by UID")} value={uid} onChange={(v) => setUid(v.replace(/\D/g, ""))} placeholder={t("9 or 10 digits")} />
              <Button busy={busy === "uid"} disabled={!uidOk || !!busy} onClick={() => void run({ uid })}
                title={t("Reads your public profile on Enka.Network (no sign-in). Enter")}>{t("Read profile")}</Button>
              <span className="hint">{t("Marks the {noun} on your in-game showcase, so put the ones you have there first.", { noun })}</span>
              {saved && <Button size="sm" variant="ghost" onClick={() => { void forgetUid(game); setSaved(false); setUid(""); }}
                title={t("gachamod keeps the UID you read last to fill this field. This removes it")}>{t("Forget my UID")}</Button>}
            </div>
          )}
          <TextField multiline rows={4} value={text} onChange={setText} placeholder={t("Or paste names, one per line, or the text of an export")} />
          <Button busy={busy === "text"} disabled={!text.trim() || !!busy} onClick={() => void run({ text })} title={text.trim() ? "Ctrl+Enter" : t("Write something first")}>{t("Mark as owned")}</Button>
        </div>
      </Popover>
    </>
  );
}

