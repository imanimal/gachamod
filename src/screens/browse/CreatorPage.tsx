// A GameBanana member's page inside the app ({ view: "browse", user: id }): who they are, their Patreon, Ko-fi and other
// support pages, follow / favourite / prioritize / block, their mods for this game (newest or most downloaded first),
// then their mods for other games. Right-click anywhere but a card gives their menu, Copy link to this creator first;
// a click on their name shows the page's link, where another GameBanana link can be pasted (LinkTitle.tsx).
// Owner: BROWSE area.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { errorText, type GameState } from "../../lib/api";
import { describedSupport, isAbort, isNotFound, listMods, memberProfile, memberUberstyle, type GbCard, type GbMember } from "../../lib/gamebanana";
import { setCreatorFlag, useCreatorStyles, useCreators, useNsfw, useHiddenMods, useSupportLinks, useUberstyles } from "../../lib/prefs";
import { pickSupport, type SupportLink } from "../../lib/creatorSupport";
import { useAdult } from "../../lib/adult";
import { SupportRow } from "./SupportLinks";
import { go, useGames } from "../../lib/store";
import { tokenHex, useTheme } from "../../lib/theme";
import { nameStyleProps, themeBg } from "../../lib/nameStyle";
import { uberScheme, uberSheetFonts, uberTheme, uberVars, type UberFont, type UberFontSheet } from "../../lib/uberstyle";
import { CreatorCard } from "./CreatorCard";
import { Cubeatar } from "../../ui/Cubeatar";
import "./uberstyle.css";
import { Avatar, Badge, Button, Empty, Segmented, Skeleton, Waiting, formatCount } from "../../ui/kit";
import { creatorItems } from "./menus";
import { openExternal } from "./actions";
import { pageMenu } from "./links";
import { LinkTitle } from "./LinkTitle";
import { CardSkeleton, ModCard } from "./ModCard";
import { useLibIndex } from "./state";
import { moveInGrid } from "../library/gridNav";
import { gameName, gameShort } from "../../lib/games";
import { t, tn, tx } from "../../lib/i18n";

/** Mark everything inside a page in the member's Uberstyle, now and as it comes, so no theme rule styles it
 *  (styles/themeScope.ts). Before anything is painted: the first time as the page mounts, later right after a render. */
function markUber(page: HTMLElement): () => void {
  const mark = (el: Element) => {
    el.setAttribute("data-uber", "");
    for (const c of el.querySelectorAll("*")) c.setAttribute("data-uber", "");
  };
  for (const c of page.children) mark(c);
  const watch = new MutationObserver((list) => { for (const m of list) for (const n of m.addedNodes) if (n instanceof Element) mark(n); });
  watch.observe(page, { childList: true, subtree: true });
  return () => { watch.disconnect(); for (const el of page.querySelectorAll("[data-uber]")) el.removeAttribute("data-uber"); };
}

export function CreatorPage({ id, game }: { id: number; game: GameState }) {
  const [member, setMember] = useState<GbMember | null>(null);
  const [error, setError] = useState<string | null>(null);
  // GameBanana has no such member (removed or never there): following them would do nothing
  const [gone, setGone] = useState(false);
  const [attempt, setAttempt] = useState(0);
  // their name as their mods give it, for when the member page didn't load
  const [seenName, setSeenName] = useState<string | null>(null);
  const creators = useCreators();
  const flags = creators[String(id)];

  useEffect(() => {
    const c = new AbortController();
    setMember(null); setError(null); setGone(false);
    memberProfile(id, c.signal)
      .then((m) => { if (!c.signal.aborted) { if (m) setMember(m); else setError(t("GameBanana didn't send this member's page.")); } })
      .catch((e) => {
        if (c.signal.aborted || isAbort(e)) return;
        setGone(isNotFound(e));
        setError(isNotFound(e) ? t("GameBanana doesn't have this member. Their account may have been removed.") : errorText(e));
      });
    return () => c.abort();
  }, [id, attempt]);

  const name = member?.name ?? flags?.name ?? seenName ?? t("Creator");
  const known = !!(member || flags || error);
  const ref = { id, name, avatar: member?.avatar ?? flags?.avatar ?? null };
  const flag = (k: "sub" | "fav" | "prio" | "blocked") => setCreatorFlag(ref, k, !flags?.[k]);
  const url = member?.url ?? `https://gamebanana.com/members/${id}`;
  // their Uberstyle (the CSS they made for their GameBanana profile), read into this page's tokens and never
  // injected. The theme around the page goes in as the palette, so every colour is checked against what's on screen.
  const showUber = useUberstyles();
  const theme = useTheme();
  const [uberCss, setUberCss] = useState<{ id: number; css: string } | null>(null);
  useEffect(() => {
    if (!showUber) return;
    const c = new AbortController();
    memberUberstyle(id, c.signal).then((css) => { if (!c.signal.aborted && css) setUberCss({ id, css }); }).catch(() => {});
    return () => c.abort();
  }, [id, showUber]);
  const uberRead = useMemo(() => (uberCss && uberCss.id === id ? uberTheme(uberCss.css) : null), [uberCss, id]);
  useEffect(() => {
    if (!showUber || !uberRead) return;
    loadUberFonts(uberRead.fonts);
    for (const sheet of uberRead.fontSheets) loadFontSheet(sheet);
  }, [showUber, uberRead]);
  const uber = useMemo(() => {
    if (!showUber || !uberRead) return null;
    const palette = { bg: tokenHex("--bg"), surface: tokenHex("--surface"), text: tokenHex("--text"), accent: tokenHex("--accent") };
    return { vars: uberVars(uberRead, theme.scheme, palette), scheme: uberScheme(uberRead, theme.scheme, palette) };
  }, [showUber, uberRead, theme]);
  const openUberSetting = () => go({ view: "settings", section: "set-uberstyles" });

  // their support pages: what their profile lists, then links in the descriptions of their newest mods (the mod list
  // below hands its cards up, and Settings, Creators turns the whole thing off)
  const showSupport = useSupportLinks();
  const [cards, setCards] = useState<{ id: number; list: GbCard[] } | null>(null);
  const [described, setDescribed] = useState<{ id: number; found: Array<{ links: SupportLink[] }> } | null>(null);
  const scan = showSupport && cards?.id === id ? cards.list : null;
  useEffect(() => {
    if (!scan?.length) return;
    const c = new AbortController();
    describedSupport(id, scan, c.signal).then((found) => { if (!c.signal.aborted) setDescribed({ id, found }); }).catch(() => {});
    return () => c.abort();
  }, [id, scan]);
  const support = useMemo(
    () => (showSupport && (member || error) ? pickSupport(member?.support ?? [], described?.id === id ? described.found : [], member?.name ?? name) : []),
    [showSupport, member, error, described, id, name],
  );

  // the menu matches the buttons: for a removed member, Follow and Prioritize only show to turn them off
  const menu = () => creatorItems(ref, { gone, uber: !!uber, page: true, support });

  // what they set on GameBanana: name style (colour moved just far enough to read here, on their Uberstyle's page
  // when it has one), upic, hover avatar, Cubeatar, hover card style, signature. Settings, Creators turns it all off.
  const showStyles = useCreatorStyles();
  const style = showStyles ? member?.style ?? null : null;
  const own = style ? nameStyleProps(style, uber?.vars["--bg"] ?? themeBg(), 3) : null;
  const hoverAvatar = showStyles ? member?.hoverAvatar ?? null : null;
  // a Cubeatar takes the avatar's place; if its picture doesn't load, the flat avatar comes back
  const [cubeFailed, setCubeFailed] = useState<string | null>(null);
  const cube = showStyles && member?.cube && member.cube.src !== cubeFailed ? member.cube : null;

  const page = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => (uber && page.current ? markUber(page.current) : undefined), [!!uber]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div ref={page} className={`page gb-creator${uber ? " uber" : ""}`} style={uber ? ({ ...uber.vars, colorScheme: uber.scheme } as CSSProperties) : undefined}
      onContextMenu={(e) => pageMenu(e, ".gb-creator", menu)}>
      <header className="gb-creator-h">
        {known ? cube ? (
          <span className="gb-creator-av is-cube">
            <Cubeatar src={cube.src} speed={cube.speed} axes={cube.axes} size={88} title={name} onError={() => setCubeFailed(cube.src)} />
          </span>
        ) : (
          <span className="gb-creator-av">
            <Avatar src={ref.avatar} name={name} size={88} ring={!!flags?.prio} />
            {hoverAvatar && <img key={hoverAvatar} className="gb-creator-av-alt" src={hoverAvatar} alt="" onError={(e) => { e.currentTarget.hidden = true; }} />}
          </span>
        ) : <Skeleton w={88} h={88} round />}
        <div className="gb-creator-who">
          {known ? <h1 className={`gb-creator-name${own ? ` ${own.className}` : ""}`} style={own?.style}><LinkTitle url={url}>{name}</LinkTitle></h1> : (
            <Waiting what={t("Asking GameBanana about this creator")}>
              <Skeleton w="12rem" h="1.6rem" />
            </Waiting>
          )}
          {style?.upic && (
            <img key={style.upic} className="gb-creator-upic" src={style.upic} alt="" title={t("The picture {name} uses as their name on GameBanana", { name })}
              onError={(e) => { e.currentTarget.hidden = true; }} />
          )}
          {member && (
            <div className="gb-creator-stats">
              <span title={member.rank ? t("Rank {rank} by points on GameBanana", { rank: member.rank }) : undefined}>{tx("{n} points", { n: <strong>{formatCount(member.points)}</strong> })}</span>
              <span>{tx("{n} subscribers", { n: <strong>{formatCount(member.subs)}</strong> })}</span>
              {member.submissions !== null && <span>{tx("{n} submissions", { n: <strong>{formatCount(member.submissions)}</strong> })}</span>}
              {member.title && <Badge>{member.title}</Badge>}
              {member.honorary && <span title={t("A title from GameBanana's staff")}><Badge tone="accent">{member.honorary}</Badge></span>}
              {uber && <Badge icon="palette" onClick={openUberSetting} title={t("The colours and fonts here come from {name}'s Uberstyle on GameBanana. Click for the setting", { name })}>{t("Uberstyle")}</Badge>}
            </div>
          )}
          {error && <p className="hint">{error} {!gone && <button type="button" className="link-btn" onClick={() => setAttempt((a) => a + 1)}>{t("Try again")}</button>}</p>}
          <SupportRow links={support} name={name} />
          <div className="gb-creator-act">
            {(!gone || flags?.sub) && (
              <Button variant={flags?.sub ? "secondary" : "primary"} icon={flags?.sub ? "check" : "feed"} onClick={() => flag("sub")}
                title={flags?.sub ? t("Stop following") : t("Their new mods show on Home")}>{flags?.sub ? t("Following") : t("Follow")}</Button>
            )}
            <Button icon="star" className={flags?.fav ? "is-on" : undefined} aria-pressed={!!flags?.fav} onClick={() => flag("fav")}
              title={flags?.fav ? t("Remove from favourite creators") : t("Listed first among your creators")}>{t("Favourite")}</Button>
            {(!gone || flags?.prio) && (
              <Button icon="crown" className={flags?.prio ? "is-on" : undefined} aria-pressed={!!flags?.prio} onClick={() => flag("prio")}
                title={flags?.prio ? t("Stop prioritizing") : t("Their mods come first in Browse and always count as trending")}>{t("Prioritize")}</Button>
            )}
            <Button variant={flags?.blocked ? "secondary" : "ghost"} icon="block" onClick={() => flag("blocked")}
              title={flags?.blocked ? t("Show their mods again") : t("Hide their mods everywhere (Undo in the toast)")}>{flags?.blocked ? t("Unblock") : t("Block")}</Button>
            <Button variant="ghost" icon="external" onClick={() => openExternal(url)}>{t("Open on GameBanana")}</Button>
          </div>
          {member && <CreatorCard member={member} styled={showStyles} />}
          {showStyles && member?.sig && (
            <img key={member.sig} className="gb-sig" src={member.sig} alt="" title={t("{name}'s signature on GameBanana", { name })}
              onError={(e) => { e.currentTarget.hidden = true; }} />
          )}
        </div>
      </header>

      <CreatorMods id={id} game={game} name={name} onName={setSeenName} onCards={(list) => setCards({ id, list })} />
    </div>
  );
}

const uberFaces = new Set<string>();

/** Adds an Uberstyle's web fonts to the page under gachamod's own family names (`face`), once each, so they can't
 *  replace a font the app uses. Text shows in the fallback until a font arrives; one that fails stays the fallback. */
function loadUberFonts(fonts: UberFont[]) {
  if (typeof FontFace === "undefined") return;
  for (const f of fonts) {
    const key = `${f.face}|${f.src}|${f.weight}|${f.style}`;
    if (uberFaces.has(key)) continue;
    uberFaces.add(key);
    try {
      const face = new FontFace(f.face, f.src, { weight: f.weight, style: f.style, display: "swap", ...(f.unicodeRange ? { unicodeRange: f.unicodeRange } : {}) });
      document.fonts.add(face);
      face.load().catch(() => {});
    } catch { /* a source the browser won't parse */ }
  }
}

const uberSheets = new Set<string>();

/** Reads a Google Fonts stylesheet an Uberstyle imports and adds its faces for the families the page uses. Only
 *  @font-face rules are read from it, the same way as the Uberstyle's own; a sheet that fails leaves the fallback. */
function loadFontSheet(sheet: UberFontSheet) {
  if (uberSheets.has(sheet.url)) return;
  uberSheets.add(sheet.url);
  fetch(sheet.url, { signal: AbortSignal.timeout(15000) })
    .then((r) => (r.ok ? r.text() : Promise.reject(new Error(String(r.status)))))
    .then((css) => loadUberFonts(uberSheetFonts(css, sheet.families)))
    .catch(() => { uberSheets.delete(sheet.url); });
}

/** Their mods for another game: installable when that game is set up here. */
function OtherGame({ name, list, fallback }: { name: string; list: GbCard[]; fallback: GameState["id"] }) {
  const games = useGames();
  const view = useAdult();
  const target = games.find((g) => g.gamebananaId === list[0]?.game?.id);
  const lib = useLibIndex(target?.id ?? null);
  return (
    <section className="gb-creator-sec">
      <h2 className="sub-h">{name} <span className="muted">{list.length}</span></h2>
      <div className="cards gb-grid gb-grid-other" onKeyDown={(e) => moveInGrid(e, e.currentTarget, ".gb-card")}>
        {list.map((m) => <ModCard key={m.id} game={target?.id ?? fallback} mod={m} lib={lib} nsfw={view(m)} noInstall={!target} />)}
      </div>
    </section>
  );
}

type CreatorSort = "popular" | "newest";
/** The sort for creators' lists, newest first until changed, kept while the app runs. */
let creatorSort: CreatorSort = "newest";

/** `onCards`: their mods in every game (up to 50 most downloaded), for finding their support links. */
function CreatorMods({ id, game, name, onName, onCards }: { id: number; game: GameState; name: string; onName: (name: string | null) => void; onCards: (list: GbCard[]) => void }) {
  const nsfw = useNsfw();
  const view = useAdult();
  const hidden = useHiddenMods();
  const lib = useLibIndex(game.id);
  const [here, setHere] = useState<GbCard[] | null>(null);
  // the page loaded last, and how many pages in a row loaded by themselves because the settings left them empty
  const [fresh, setFresh] = useState<GbCard[] | null>(null);
  const autoLoads = useRef(0);
  // the Load more in flight, dropped when the sort changes so its page doesn't land on the new list
  const more = useRef<AbortController | null>(null);
  const [herePage, setHerePage] = useState(1);
  const [hereDone, setHereDone] = useState(false);
  const [busy, setBusy] = useState(false);
  const [elsewhere, setElsewhere] = useState<GbCard[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [sort, setSort] = useState<CreatorSort>(creatorSort);
  const [attempt, setAttempt] = useState(0);
  // mods hidden with Not interested show again while this is on
  const [showHidden, setShowHidden] = useState(false);
  const pickSort = (s: CreatorSort) => { creatorSort = s; setSort(s); };
  const nameFrom = (list: GbCard[]) => { const n = list.find((m) => m.submitter?.id === id)?.submitter?.name; if (n) onName(n); };

  useEffect(() => {
    more.current?.abort();
    const c = new AbortController();
    setHere(null); setFresh(null); setError(null); setHerePage(1);
    autoLoads.current = 0;
    listMods({ gbGameId: game.gamebananaId, submitterId: id, page: 1, perPage: 30, sort, signal: c.signal })
      .then((r) => { if (!c.signal.aborted) { setHere(r.items); setFresh(r.items); setHereDone(r.complete); nameFrom(r.items); } })
      .catch((e) => { if (!c.signal.aborted && !isAbort(e)) setError(errorText(e)); });
    return () => c.abort();
  }, [id, game.gamebananaId, sort, attempt]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const c = new AbortController();
    setElsewhere(null);
    listMods({ gbGameId: 0, submitterId: id, page: 1, perPage: 50, sort: "popular", signal: c.signal })
      .then((r) => { if (!c.signal.aborted) { setElsewhere(r.items.filter((m) => m.game && m.game.id !== game.gamebananaId)); nameFrom(r.items); onCards(r.items); } })
      .catch(() => { if (!c.signal.aborted) setElsewhere([]); });
    return () => c.abort();
  }, [id, game.gamebananaId, attempt]); // eslint-disable-line react-hooks/exhaustive-deps

  const loadMore = async () => {
    setBusy(true); setError(null);
    const c = new AbortController();
    more.current = c;
    try {
      const r = await listMods({ gbGameId: game.gamebananaId, submitterId: id, page: herePage + 1, perPage: 30, sort, signal: c.signal });
      if (c.signal.aborted) return;
      setHere((h) => { const seen = new Set(h?.map((m) => m.id)); return [...(h ?? []), ...r.items.filter((m) => !seen.has(m.id))]; });
      setFresh(r.items);
      setHerePage((p) => p + 1);
      setHereDone(r.complete);
    } catch (e) { if (!c.signal.aborted && !isAbort(e)) setError(errorText(e)); } finally { if (more.current === c) setBusy(false); }
  };

  const youHid = (m: GbCard) => !showHidden && hidden.includes(m.id);
  const adult = (m: GbCard) => view(m) === "hide";
  const keep = (m: GbCard) => !youHid(m) && !adult(m);
  const groups = useMemo(() => {
    const by = new Map<string, GbCard[]>();
    for (const m of elsewhere ?? []) if (keep(m)) { const g = m.game?.name || t("Other games"); by.set(g, [...(by.get(g) ?? []), m]); }
    return [...by.entries()].sort((a, b) => b[1].length - a[1].length);
  }, [elsewhere, hidden, showHidden, view]); // eslint-disable-line react-hooks/exhaustive-deps
  const mine = (here ?? []).filter(keep);
  // a page the settings leave empty loads the next one by itself instead of showing nothing new, up to five in a row
  useEffect(() => {
    if (!fresh || hereDone || busy || error || fresh.some(keep)) { if (fresh?.some(keep)) autoLoads.current = 0; return; }
    if (autoLoads.current >= 5) return;
    autoLoads.current++;
    void loadMore();
  }, [fresh, hereDone, busy, error, hidden, showHidden, view]); // eslint-disable-line react-hooks/exhaustive-deps
  // what the list leaves out, and why: mods the user hid, and mods for adults. Someone who picked Hide isn't told about
  // mods for adults every time; a list they leave empty still says so
  const all = [...(here ?? []), ...(elsewhere ?? [])];
  const hid = all.filter(youHid).length;
  const adults = nsfw === "hide" ? 0 : all.filter((m) => !youHid(m) && adult(m)).length;
  const adultsOnly = nsfw === "hide" && !!here?.length && !mine.length && here.some((m) => !youHid(m) && adult(m));

  return (
    <>
      <section className="gb-creator-sec">
        <div className="row gb-creator-sec-h" style={{ justifyContent: "space-between", flexWrap: "wrap" }}>
          <h2 className="sub-h">{t("{name}'s mods for {game}", { name, game: gameName(game) })}</h2>
          <Segmented<CreatorSort> label={t("Sort")} size="sm" value={sort} onChange={pickSort} options={[
            { value: "newest", label: t("New"), title: t("Newest first") },
            { value: "popular", label: t("Most downloaded"), title: t("Most downloaded of all time") },
          ]} />
        </div>
        {error && !here ? <Empty icon="warn" title={t("Couldn't load their mods")} actions={<Button icon="refresh" onClick={() => setAttempt((a) => a + 1)}>{t("Try again")}</Button>}>{error}</Empty>
          : !here || (!mine.length && busy) ? (
            <Waiting what={t("Asking GameBanana for mods")}>
              <div className="cards gb-grid" aria-hidden="true">{Array.from({ length: 8 }, (_, i) => <CardSkeleton key={i} />)}</div>
            </Waiting>
          )
          : !mine.length ? (
            <p className="muted">
              {here.length ? t("Every mod for {game} is left out.", { game: gameShort(game) }) : t("No mods for {game} yet.", { game: gameShort(game) })}
              {adultsOnly && <> {t("Mods for adults are hidden.")} <button type="button" className="link-btn" title={t("Settings, GameBanana")} onClick={() => go({ view: "settings", section: "set-nsfw" })}>{t("Mods for adults")}</button></>}
            </p>
          )
          : (
            <div className="cards gb-grid" onKeyDown={(e) => moveInGrid(e, e.currentTarget, ".gb-card")}>
              {mine.map((m) => <ModCard key={m.id} game={game.id} mod={m} lib={lib} nsfw={view(m)} />)}
            </div>
          )}
        {(hid > 0 || adults > 0) && (
          <p className="hint">
            {tn(hid + adults, "{n} mod is left out:", "{n} mods are left out:")}{" "}
            {hid > 0 && <>{tn(hid, "{n} you hid", "{n} you hid")} <button type="button" className="link-btn" title={t("Show the mods you picked Not interested on")} onClick={() => setShowHidden(true)}>{t("Show them")}</button></>}
            {hid > 0 && adults > 0 && ", "}
            {adults > 0 && <>{tn(adults, "{n} for adults", "{n} for adults")} <button type="button" className="link-btn" title={t("Settings, GameBanana")} onClick={() => go({ view: "settings", section: "set-nsfw" })}>{t("Mods for adults")}</button></>}
          </p>
        )}
        {showHidden && (
          <p className="hint">{t("Showing the mods you hid.")} <button type="button" className="link-btn" title={t("Hide the mods you picked Not interested on again")} onClick={() => setShowHidden(false)}>{t("Hide them again")}</button></p>
        )}
        {here && !hereDone && (
          <div className="gb-more">
            {error && !busy ? <Button icon="refresh" title={error} onClick={() => void loadMore()}>{t("Couldn't load more. Try again")}</Button>
              : <Button variant="ghost" busy={busy} onClick={() => void loadMore()}>{t("Load more")}</Button>}
          </div>
        )}
      </section>
      {groups.map(([g, list]) => <OtherGame key={g} name={g} list={list} fallback={game.id} />)}
    </>
  );
}
