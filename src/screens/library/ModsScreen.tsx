// The screen for one character's mods in Mods, or one type of mod without a character (UI, Tools and fixes ...). The
// top bar says which (a character's portrait, name and Installed/Online tabs), has one button back to the roster, and
// holds every control for the mods under it (ModTools.tsx): search, All/On/Off, Updates and Favourites, sort, grid or
// list, Rescan, Shuffle, Problems and Trash. The list of the others (the types, then the characters as the roster is
// set up) runs down the left in the Character list and Three panes layouts and across under the top bar in the others.
// Picking one, or [ and ], swaps the page in place, so Back still goes to where you came from. A search narrows the list
// (charSearch.ts; / or Ctrl+F from the list, Enter opens the first match), and mods dropped on a character, an outfit
// tab or Trash go there (drops.ts). Every mod at once is
// All mods (AllMods.tsx), a page of its own. The route holds it: { view: "library", tab: "all", kind } or
// { view: "library", character, tab?: "online" | "ext:<id>" }, plus modId for the details. A type has Installed and
// Online too ({ tab: "online", kind } for Online), and Online lists that type on GameBanana. O marks a character as
// owned. Owner: LIBRARY area (docs/spec.md, "Library").
import { openCharacterFolder } from "./actions";
import { memo, useCallback, useEffect, useMemo, useRef, useState, type Dispatch, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, type SetStateAction } from "react";
import { errorText, type GameId, type GameState, type ModEntry } from "../../lib/api";
import { characterTabs, useExtensions } from "../../lib/extensions";
import { charNoun, gameName } from "../../lib/games";
import { stops, t, tn } from "../../lib/i18n";
import { takeBumpers } from "../../lib/pad";
import { modsStartPref } from "../../lib/prefs";
import { useProgress } from "../../lib/progress";
import { back, go, patchRoute, previousRoute, replaceRoute, useRoute } from "../../lib/store";
import { useModsFormat } from "../../lib/theme";
import { menuFor, menuHandler } from "../../ui/ContextMenu";
import { Icon, type IconName } from "../../ui/Icon";
import { Badge, Button, Empty, IconButton, Tabs, formatBytes } from "../../ui/kit";
import { Portrait } from "../../ui/Portrait";
import { ShowAll, useRowOpen } from "../../ui/ShowAll";
import { SideRow } from "../../ui/SideRow";
import { inWindow, useRest } from "../../ui/firstFrame";
import { WaitTip } from "../../ui/WaitTip";
import { toast } from "../../ui/toast";
import { GbBrowser } from "../browse/GbBrowser";
import { reveal, rowKeys, useRovingTab, useSideScroll } from "../browse/sideScroll";
import { toggleOwned } from "../characters/owned";
import type { RosterChar } from "../characters/roster";
import { rememberOpened } from "../characters/RosterView";
import { ExtensionFrame, NeedsNote } from "../extensions/ExtensionFrame";
import { useToFix } from "../fixes/found";
import { changeStates } from "./data";
import { moveInGrid } from "./gridNav";
import { LIB_KINDS, type LibKind } from "./kinds";
import { ModGrid } from "./ModGrid";
import { charPick, typePick, useModsView, useVisible } from "./modFilters";
import { SplitNote } from "./SplitMods";
import { ModTools, ModToolsEnd, NoMatch } from "./ModTools";
import { SkinTabs } from "./OutfitTag";
import { USUAL_LOOK, findOutfit, pickedSkin, skinOf, skinTabsOf } from "../../lib/outfits";
import { problemsTip } from "./Problems";
import { openProblems } from "./problemsPlace";
import { SideSearch, isFindKey, upToField, useNarrow } from "./SideSearch";
import { placeMatcher, searchNames } from "./charSearch";
import { useCharacterDrop, useTrashDrop } from "./drops";

/** What the screen shows: one type of mod without a character, or one character's. */
export type Group = { kind: "type"; type: LibKind } | { kind: "char"; name: string };

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
const keyOf = (g: Group) => (g.kind === "type" ? `type:${g.type}` : `char:${g.name.toLowerCase()}`);

/** One place in the list: a type or a character. */
interface Place { key: string; group: Group; label: string; n: number; title?: string; icon?: IconName; portrait?: { icon: string | null } }

export function ModsScreen({ game, group, roster, order, mods, setMods, loaded, failure, scanning, rescan }: {
  game: GameState; group: Group; roster: RosterChar[] | null;
  /** The characters as the roster is set up (sort, only with mods, owned). */
  order: RosterChar[];
  mods: ModEntry[]; setMods: Dispatch<SetStateAction<ModEntry[]>>; loaded: boolean;
  /** Why the mods can't be listed (no Mods folder ...), shown in place of them. */
  failure: ReactNode | null;
  scanning: boolean; rescan: (quiet?: boolean) => Promise<void>;
}) {
  const gid = game.id;
  const route = useRoute();
  const format = useModsFormat();
  // the Character list and Three panes layouts (Settings, Appearance) put the list down the left
  const side = format === "chars" || format === "panes";
  const one = charNoun(gid, true), many = charNoun(gid);
  const char = group.kind === "char" ? group.name : null;
  const type = group.kind === "type" ? LIB_KINDS.find((k) => k.value === group.type)! : null;
  const c = char ? roster?.find((x) => same(x.name, char)) : undefined;
  const display = c?.name ?? char ?? type!.label;

  // the tabs: Installed, Online, and on a character's page the ones extensions add
  const extTabs = characterTabs(useExtensions(), gid);
  const extTab = char ? extTabs.find((e) => `ext:${e.id}` === route.tab) : undefined;
  const tab = route.tab === "online" ? "online" : extTab ? route.tab! : "installed";

  // ── what is shown: the group's mods, then the filters (modFilters.ts) ──
  const { visible, kinds } = useVisible(mods);
  const base = useMemo(() => visible.filter((m) => (group.kind === "type" ? kinds.get(m.id) === group.type : !!m.character && same(m.character, group.name))),
    [visible, kinds, group]);
  const v = useModsView(gid, base, kinds, group.kind === "type" ? typePick(group.type) : charPick(group.name));
  const own = v.own;
  // a character with official outfits has a tab for each (OutfitTag.tsx SkinTabs), the usual one first; the route's outfit
  // says which is picked, so Back comes back to it, and a mod for the usual outfit and another is under the usual one
  const skinTabs = useMemo(() => (char ? skinTabsOf(gid, display, own) : []), [gid, char, display, own]);
  const skin = pickedSkin(route.outfit, skinTabs);
  const skinned = skinTabs.length > 0 && own.length > 0;
  const shown = useMemo(() => (skinned ? v.shown.filter((m) => skinOf(m, skinTabs) === skin) : v.shown), [v.shown, skinned, skinTabs, skin]);
  const skinCounts = useMemo(() => {
    const n = new Map<string, number>();
    for (const m of v.shown) { const k = skinOf(m, skinTabs); n.set(k, (n.get(k) ?? 0) + 1); }
    return n;
  }, [v.shown, skinTabs]);
  const pickSkin = (id: string) => patchRoute({ outfit: id === USUAL_LOOK ? undefined : id });
  const icons = useMemo(() => new Map((roster ?? []).map((x) => [x.name.toLowerCase(), x.icon])), [roster]);

  // ── the list: the types with mods, then the characters as the roster is set up ──
  const places = useMemo<Place[]>(() => {
    const types = LIB_KINDS.map((k) => ({ ...k, n: [...kinds.values()].filter((v) => v === k.value).length }))
      .filter((k) => k.n > 0 || (group.kind === "type" && group.type === k.value));
    // the one shown keeps a place even where the roster leaves it out
    const chars = !c || order.some((x) => same(x.name, c.name)) ? order : [c, ...order];
    return [
      ...types.map((k): Place => ({ key: `type:${k.value}`, group: { kind: "type", type: k.value }, label: k.label, n: k.n, icon: k.icon, title: k.title })),
      ...chars.map((x): Place => ({ key: `char:${x.name.toLowerCase()}`, group: { kind: "char", name: x.name }, label: x.name, n: x.mods.length, portrait: { icon: x.icon } })),
    ];
  }, [kinds, order, c, group]);
  const cur = keyOf(group);
  const at = places.findIndex((p) => p.key === cur);
  const prev = places.length > 1 ? places[(at <= 0 ? places.length : at) - 1] : undefined;
  const next = places.length > 1 ? places[(at + 1) % places.length] : undefined;

  const hop = (to: Place | undefined) => {
    if (!to) return;
    const g = to.group;
    // Online stays Online, and a character keeps the tab another character was on
    const online = route.tab === "online";
    replaceRoute(g.kind === "char" ? { view: "library", character: g.name, tab: online ? "online" : char ? route.tab : undefined }
      : { view: "library", tab: online ? "online" : "all", kind: g.type });
    document.querySelector(".app .view")?.scrollTo({ top: 0 });
    document.querySelector(".library .lib-main")?.scrollTo({ top: 0 });
    // the list folded out to search folds back
    if (rail && finding) { setFinding(false); setFind(""); }
  };
  const hopRef = useRef(hop);
  hopRef.current = hop;
  const pickPlace = useCallback((to: Place) => hopRef.current(to), []);
  const sides = useRef({ prev, next });
  sides.current = { prev, next };
  const ownedRef = useRef<(() => void) | null>(null);
  ownedRef.current = char ? () => void toggleOwned(gid, display) : null;
  // Q and E, and the controller's bumpers, step through the outfit tabs
  const skinStep = useRef<((by: 1 | -1) => void) | null>(null);
  skinStep.current = skinned && tab === "installed" && !failure ? (by) => {
    const ids = [USUAL_LOOK, ...skinTabs.map((o) => o.id)];
    pickSkin(ids[(ids.indexOf(skin) + by + ids.length) % ids.length]!);
  } : null;
  const steps = !!skinStep.current;
  useEffect(() => (steps ? takeBumpers() : undefined), [steps]);
  // the roster gives this character's tile focus back
  useEffect(() => { if (char) rememberOpened(gid, display); }, [gid, char, display]);

  // [ and ] go to the previous and next place, O marks a character as owned, Q and E pick the previous and next outfit
  // tab, unless typing or a window is open
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase();
      if (!["[", "]", "o", "q", "e"].includes(key) || e.ctrlKey || e.altKey || e.metaKey) return;
      const el = e.target as HTMLElement | null;
      if (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable)) return;
      if (document.querySelector(".overlay, .ctx, .popover, .lightbox")) return;
      if (key === "o") { if (!ownedRef.current) return; e.preventDefault(); ownedRef.current(); return; }
      if (key === "q" || key === "e") { if (!skinStep.current) return; e.preventDefault(); skinStep.current(key === "q" ? -1 : 1); return; }
      e.preventDefault();
      hopRef.current(key === "[" ? sides.current.prev : sides.current.next);
    };
    // the controller's bumpers ask first (App.tsx), and go to the next page when nothing takes them
    const pad = (e: Event) => {
      if (!skinStep.current || document.querySelector(".overlay, .ctx, .popover, .lightbox")) return;
      e.preventDefault();
      skinStep.current((e as CustomEvent<number>).detail < 0 ? -1 : 1);
    };
    window.addEventListener("keydown", h);
    window.addEventListener("padtabs", pad);
    return () => { window.removeEventListener("keydown", h); window.removeEventListener("padtabs", pad); };
  }, []);

  // the way back: to All mods when it was the page before (a card's character link), else to the roster: Back when it
  // was the page before, else the roster in place, which then becomes the page Mods opens on, like its switch
  const before = previousRoute();
  const fromAll = before?.view === "library" && !before.character && !before.kind && before.tab === "all";
  const backs = fromAll || (before?.view === "library" && !before.character && before.tab === "roster");
  const backTo = fromAll ? t("All mods") : many;
  const leave = () => {
    if (fromAll) { back(); return; }
    void modsStartPref.set("roster");
    if (backs) back(); else replaceRoute({ view: "library", tab: "roster" });
  };

  // the list across scrolls sideways with the mouse wheel like the other rows of chips, and is one Tab stop
  const stripRef = useRef<HTMLDivElement>(null);
  const [stripAll, toggleStripAll] = useRowOpen("character.strip");
  useRovingTab(stripRef, ".pchip");
  // a search narrows the list to the names typed (charSearch.ts: other names and groups count). Down the left it is a
  // field over the list; where the list keeps only pictures (a narrow window) and in the row across, it is a button
  // that opens the field: down the left the list then folds out over the page with the names (.is-peek), and folds
  // back once a character is picked or focus leaves it. / and Ctrl+F from the list open it too
  const wrapRef = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const narrow = useNarrow(wrapRef, side);
  const rail = side && narrow;
  const [find, setFind] = useState("");
  const [finding, setFinding] = useState(false);
  const fieldShown = (side && !rail) || finding || (!side && !!find);
  const listed = useMemo(() => {
    const fits = placeMatcher(find);
    return fits ? places.filter((p) => fits(p.group.kind === "char" ? searchNames(gid, p.label) : [p.label, p.title ?? ""])) : places;
  }, [places, find, gid]);
  const filtered = !!find.trim();
  // where the list keeps only pictures the search shows only while open, so a search left from the wider list goes
  useEffect(() => { if (rail && !finding) setFind(""); }, [rail]); // eslint-disable-line react-hooks/exhaustive-deps
  // the first frame has the places in view, up to the one shown and a few past it
  const rest = useRest();
  const near = rest ? listed : listed.slice(0, Math.max(inWindow(60, 260, 24), listed.findIndex((p) => p.key === cur) + 12));
  // the arrows at the row's ends follow what the search leaves
  const stripEdges = useSideScroll(stripRef, [near.length, stripAll]);
  const findButton = () => wrapRef.current?.querySelector<HTMLElement>(".char-find") ?? null;
  const openFind = () => {
    setFinding(true);
    requestAnimationFrame(() => { field.current?.focus(); field.current?.select(); });
  };
  const closeFind = (refocus: boolean) => {
    setFinding(false);
    if (rail) setFind("");
    if (refocus) requestAnimationFrame(() => findButton()?.focus());
  };
  // Enter in the field opens the first match; down the left with only pictures the list folds back onto it
  const openFirst = () => {
    const first = listed[0];
    if (!first) return;
    hop(first);
    if (rail) requestAnimationFrame(() => stripRef.current?.querySelector<HTMLElement>(".pchip.on")?.focus());
  };
  const listKeys = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (!isFindKey(e) || e.target instanceof HTMLInputElement) return;
    e.preventDefault();
    e.stopPropagation();
    openFind();
  };
  // keep the current one in view
  useEffect(() => {
    const raf = requestAnimationFrame(() => {
      const row = stripRef.current, on = row?.querySelector<HTMLElement>(".pchip.on");
      if (row && on) { if (side) on.scrollIntoView({ block: "nearest" }); else reveal(row, on, "center"); }
    });
    return () => cancelAnimationFrame(raf);
  }, [cur, places.length, side, listed.length]);

  const on = own.filter((m) => m.enabled);
  const allOff = async () => {
    try { await changeStates(gid, t("Turned off {name}'s mods", { name: display }), [], on.map((m) => m.id), mods, tn(on.length, "Turned off {n} mod", "Turned off {n} mods")); }
    catch (e) { toast(errorText(e), true); }
  };
  const owned = !!c?.owned;
  const size = useMemo(() => own.reduce((n, m) => n + m.sizeBytes, 0), [own]);
  // only the empty list's Rescan button draws the fill
  const scanFill = useProgress(scanning && !own.length && "library_scan");
  // the mods couldn't be read: `failure` says so below, so no count or "No mods installed yet" here
  const sub = failure ? null : !loaded && !mods.length ? t("Reading the Mods folder")
    : char ? (!own.length ? t("No mods installed yet") : on.length ? tn(own.length, "{n} mod, {on} on", "{n} mods, {on} on", { on: on.length }) : tn(own.length, "{n} mod, off", "{n} mods, all off"))
    : tn(own.length, "{n} mod, {on} on, {size}", "{n} mods, {on} on, {size}", { on: on.length, size: formatBytes(size) });

  const skinName = findOutfit(gid, display, skin)?.name;
  const empty = !own.length ? (
    char ? (
      <Empty icon="mods" title={t("No mods for {name} yet", { name: display })}
        actions={<Button variant="primary" icon="browse" onClick={() => patchRoute({ tab: "online" })} title={t("Look for {name} mods on GameBanana", { name: display })}>{t("Find mods online")}</Button>} />
    ) : <>
      <Empty icon="mods" title={t("No mods yet")}
        actions={<>
          <Button variant="primary" icon="browse" onClick={() => patchRoute({ tab: "online" })} title={t("Look for {type} mods on GameBanana", { type: display })}>{t("Find mods online")}</Button>
          <Button icon="refresh" busy={scanning} progress={scanFill} onClick={() => void rescan()} title={scanning ? undefined : t("Reads the Mods folder again, for mods put there outside gachamod")}>{scanning ? t("Reading the Mods folder") : t("Rescan")}</Button>
        </>}>
        {t("Get mods from Browse, or drop a .zip, .7z, or .rar anywhere on this window. If {game}'s Mods folder already has mods, Rescan picks them up.", { game: gameName(game) })}
      </Empty>
      {scanning && <WaitTip />}
    </>
  ) : skinned && !own.some((m) => skinOf(m, skinTabs) === skin) ? (
    <Empty icon="shirt" title={skinName ? t("No mods for {outfit} yet", { outfit: skinName }) : t("No mods for {name}'s usual outfit yet", { name: display })}
      actions={<Button variant="primary" icon="browse" onClick={() => patchRoute({ tab: "online" })} title={t("Look for {name} mods on GameBanana", { name: display })}>{t("Find mods online")}</Button>}>
      {skinName ? t("A mod for {outfit} only shows while {name} wears it in game.", { outfit: skinName, name: display }) : undefined}
    </Empty>
  ) : <NoMatch v={v} />;

  const content = extTab
    ? <div className="char-ext"><NeedsNote ext={extTab} /><ExtensionFrame ext={extTab} slot="characterTab" game={game} character={{ name: display, owned }} /></div>
    : tab === "online"
      ? <GbBrowser game={gid} character={char ? display : undefined} kind={type?.value} />
      : failure ?? (() => {
        const tabsRow = skinned && <SkinTabs game={gid} character={display} icon={c?.icon} tabs={skinTabs} value={skin} counts={skinCounts} onPick={pickSkin} />;
        const grid = <ModGrid game={gid} mods={shown} all={mods} setMods={setMods} view={v.prefs.view} loading={!loaded && !mods.length} icons={icons} showCharacter={!char} empty={empty} />;
        return <>{char && <SplitNote game={gid} ready={loaded} character={display} />}{tabsRow}{grid}</>;
      })();

  return (
    <>
      <header className="char-hero" onContextMenu={char ? menuHandler(() => menuFor("character", { game: gid, name: display })) : undefined}>
        {char
          // a new one per character, so the last one's portrait never stands beside this name while this one loads
          ? <Portrait key={display} game={gid} name={display} icon={c?.icon} size="7.5rem" ring className="char-hero-pic" wait={t("Loading the portrait")} />
          : <span className="char-hero-pic char-hero-icon" aria-hidden="true"><Icon name={type?.icon ?? "mods"} /></span>}
        <div className="char-hero-t">
          <Button size="sm" icon="left" className="char-hero-back" onClick={leave}
            title={fromAll ? t("Back to All mods (Alt+Left)")
              : backs ? t("Back to all {noun} (Alt+Left)", { noun: many.toLowerCase() }) : t("Back to all {noun}", { noun: many.toLowerCase() })}>
            {backTo}
          </Button>
          <h1 className="char-hero-name" title={type?.title}>{display}</h1>
          <span className="hint">{sub}</span>
            <div className="char-hero-a">
              <Tabs value={tab} onChange={(v) => patchRoute({ tab: v === "installed" ? (char ? undefined : "all") : v, modId: undefined })}
                tabs={[{ value: "installed", label: t("Installed"), icon: "mods", count: failure ? undefined : own.length }, { value: "online", label: t("Online"), icon: "browse", title: char ? t("{name} mods on GameBanana", { name: display }) : t("{type} mods on GameBanana", { type: display }) },
                  ...(char ? extTabs : []).map((e) => ({ value: `ext:${e.id}`, label: e.manifest!.characterTab!.title, icon: "puzzle" as const, title: t("From the {name} extension", { name: e.manifest!.name }) }))]} />
              {char && on.length > 0 && <Button size="sm" variant="ghost" icon="power" onClick={() => void allOff()} title={t("Turns off every mod for {name}", { name: display })}>{t("Turn all off")}</Button>}
              {char && <Button size="sm" variant="ghost" icon="folder" disabled={!own.length} title={own.length ? t("Opens {name}'s mods in File Explorer", { name: display }) : t("No mods for {name} yet", { name: display })}
                onClick={() => openCharacterFolder(mods, display)}>{t("Open folder")}</Button>}
              {char && <Button size="sm" variant="ghost" icon={owned ? "check" : "plus"} className={owned ? "char-owned on" : "char-owned"} aria-pressed={owned}
                onClick={() => void toggleOwned(gid, display)}
                title={owned ? t("You own {name}. Click to mark as not owned (O)", { name: display }) : t("Mark {name} as owned, for the Owned filter on {page} (O)", { name: display, page: many })}>
                {owned ? t("Owned") : t("Mark as owned")}
              </Button>}
            </div>
        </div>
        <div className="char-hero-nav">
          <IconButton icon="left" label={prev ? t("Previous: {name} ([)", { name: prev.label }) : t("Previous {noun} ([)", { noun: one.toLowerCase() })} disabled={!prev} onClick={() => hop(prev)} />
          <IconButton icon="right" label={next ? t("Next: {name} (])", { name: next.label }) : t("Next {noun} (])", { noun: one.toLowerCase() })} disabled={!next} onClick={() => hop(next)} />
        </div>

        {tab === "installed" && (
          <div className="mods-tools">
            <ModTools v={v} placeholder={char ? t("Search {name}'s mods", { name: display }) : t("Search {type}", { type: display })} />
            <ModToolsEnd v={v} scanning={scanning} rescan={rescan} end={<>
              <ProblemsKey game={gid} />
              <TrashKey game={gid} />
            </>} />
          </div>
        )}
      </header>

      <div ref={wrapRef} className={`char-strip-wrap${stripAll ? " is-all" : ""}${rail && finding ? " is-peek" : ""}${filtered ? " is-found" : ""}`} onKeyDown={listKeys}
        onBlur={(e) => { if (rail && finding && !e.currentTarget.contains(e.relatedTarget as Node | null)) closeFind(false); }}>
        {fieldShown
          ? <SideSearch ref={field} value={find} onChange={setFind} list={stripRef} selector=".pchip" className={side ? undefined : "char-find-field"}
              placeholder={t("Search {noun}", { noun: many.toLowerCase() })}
              tip={t("Finds {noun} by name, other names and groups. Enter opens the first one, arrow down goes into the list, Esc clears", { noun: many.toLowerCase() })}
              onEnter={openFirst} onEscape={side && !rail ? undefined : () => closeFind(true)}
              onBlur={() => { if (!side && !find) setFinding(false); }} />
          : <IconButton icon="search" variant="secondary" className="char-find" label={t("Search {noun} (/)", { noun: many.toLowerCase() })} onClick={openFind}
              onKeyDown={(e) => {
                if (e.key !== (side ? "ArrowDown" : "ArrowRight")) return;
                e.preventDefault();
                stripRef.current?.querySelector<HTMLElement>(".pchip")?.focus();
              }} />}
        <SideRow scroll={stripEdges}>
          <div ref={stripRef} className={`pchips char-strip bar-quiet${stripAll ? " is-all" : ""}`} role="list" aria-label={t("Types and {noun}", { noun: many.toLowerCase() })} data-keep-scroll="mods-side"
            onKeyDown={(e) => {
              const back = field.current ?? findButton();
              if (!side) { if (!upToField(e, stripRef.current, ".pchip", back, "ArrowLeft")) rowKeys(e, ".pchip"); }
              else if (!upToField(e, stripRef.current, ".pchip", back)) moveInGrid(e, stripRef.current, ".pchip");
            }}>
            {near.map((p, i) => {
              const here = p.key === cur;
              // a line where the types end
              const sep = i > 0 && !!listed[i - 1]!.icon && !!p.portrait;
              return [
                sep && <span key={`sep:${p.key}`} className="library-chars-sep" aria-hidden="true" />,
                <div key={p.key} role="listitem" className="char-strip-item">
                  <PlaceChip game={gid} p={p} here={here} onPick={pickPlace} />
                </div>,
              ];
            })}
            {filtered && !listed.length && <p className="hint lib-side-none">{t("Nothing matches")}</p>}
          </div>
        </SideRow>
        {!side && <ShowAll open={stripAll} onToggle={toggleStripAll} fits={!stripEdges.left && !stripEdges.right} label={t("Show all {n}", { n: places.length })} />}
      </div>

      {side ? <div className="lib-main" data-keep-scroll="mods">{content}</div> : content}
    </>
  );
}

/** A type or a character in the list. Mods dropped on a character become theirs (drops.ts). */
const PlaceChip = memo(function PlaceChip({ game, p, here, onPick }: { game: GameId; p: Place; here: boolean; onPick: (p: Place) => void }) {
  const drop = useCharacterDrop(game, p.label, p.group.kind !== "char");
  return (
    <button ref={drop.ref} type="button" className={`pchip${p.portrait ? "" : " pchip-icon"}${here ? " on" : ""}${drop.over ? " dnd-over" : ""}`}
      title={p.title ? `${p.label}: ${p.title}` : p.label} aria-current={here ? "page" : undefined} onClick={() => onPick(p)}
      onContextMenu={p.group.kind === "char" ? menuHandler(() => menuFor("character", { game, name: p.label })) : undefined}>
      <span className="pchip-img">{p.portrait ? <Portrait game={game} name={p.label} icon={p.portrait.icon} size="3rem" /> : <Icon name={p.icon!} />}</span>
      <span className="pchip-t">{p.label}</span>
      {p.n > 0 && <span className="pchip-n">{p.n}</span>}
    </button>
  );
});

/** Trash: the page of removed mods, and mods dropped on it go there. */
function TrashKey({ game }: { game: GameId }) {
  const drop = useTrashDrop(game);
  return (
    <span ref={drop.ref} className={drop.over ? "lib-trash-drop dnd-over" : "lib-trash-drop"}>
      <IconButton icon="trash" label={t("Trash: mods you removed")} onClick={() => go({ view: "library", tab: "archive" })} />
    </span>
  );
}

/** Problems, with the number Mods has in the sidebar. */
function ProblemsKey({ game }: { game: GameId }) {
  const { left, fresh } = useToFix(game);
  const open = () => openProblems();
  return left > 0
    ? <Button size="sm" variant="ghost" icon="warn" onClick={open}
        title={t("Problems: {tip}", { tip: fresh ? stops([problemsTip(), t("{n} to fix, {fresh} new", { n: left, fresh })]) : t("{tip}. {n} to fix", { tip: problemsTip(), n: left }) })}>
        <Badge tone={fresh ? "bad" : "muted"}>{left}</Badge>
      </Button>
    : <IconButton icon="warn" label={t("Problems: {tip}", { tip: problemsTip() })} onClick={open} />;
}
