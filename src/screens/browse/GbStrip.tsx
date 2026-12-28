// A section of GameBanana mods on Home ("For you", "Trending new mods"). The mods sit in a grid that wraps and
// shows its first rows (one, or two for a big section), with Show more under it (ui/GridRows.tsx); nothing scrolls
// sideways. Arrow keys and a controller's D-pad move between the cards. "See all" opens Browse with the same filters and
// no others, or For you's own page.
// Owner: BROWSE area.
import { useEffect, useMemo, useRef, useState } from "react";
import { errorText, type GameId } from "../../lib/api";
import { creatorPages, filterHq, inOrder, isAbort, listMods, modCards, useCharacterListOrNull, type GbCard, type GbSort } from "../../lib/gamebanana";
import { useCreators, useHiddenMods, useNsfw } from "../../lib/prefs";
import { clearFirst, useAdult } from "../../lib/adult";
import { allowedPicks, dislikesNow, gatherPicks, rankPicks } from "../../lib/recommend";
import { isNew, useModSubs } from "../../lib/subscriptions";
import { go, useGames } from "../../lib/store";
import { Button, Waiting } from "../../ui/kit";
import { ShowMore, gridKeys, useGridRows } from "../../ui/GridRows";
import { CardSkeleton, ModCard } from "./ModCard";
import { openBrowse, openForYou, useLibIndex } from "./state";
import "./browse.css";
import "./gb-inline.css";
import { t, tn } from "../../lib/i18n";
import { placeFor } from "../../lib/places";

export interface GbStripQuery {
  /** "foryou": mods that suit the library (lib/recommend.ts). */
  sort?: "new" | "updated" | "popular" | "liked" | "foryou";
  /** Only mods that pass the Trending filter, leaving out the ones the user has. */
  hq?: boolean;
  /** Only creators the user follows. */
  followed?: boolean;
  /** The mods the user subscribed to, the ones with an update first (lib/subscriptions.ts). */
  subscribed?: boolean;
  character?: string;
}

const SORT: Record<NonNullable<GbStripQuery["sort"]>, GbSort | "foryou"> = { new: "newest", updated: "updated", popular: "popular", liked: "likes", foryou: "foryou" };
/** How many mods a section loads: enough for Show more to go on for a while in a big one. */
const MANY = 60, SOME = 24;
/** Pages of 40 a section reads past its usual two (four with Trending) when the settings leave out most of what came. */
const EXTRA_PAGES = 3;

/** What each section showed last, by what it asked for. */
const lastItems = new Map<string, GbCard[]>();

/** `big` is a main section: a larger heading and bigger cards, two rows to start. */
export function GbStrip({ game, title, query, more, big }: { game: GameId; title: string; query: GbStripQuery; more?: () => void; big?: boolean }) {
  const gs = useGames().find((g) => g.id === game);
  // null while the character list loads (a few seconds at most); then a name it lacks is searched for instead
  const chars = useCharacterListOrNull(game);
  const creators = useCreators();
  const hidden = useHiddenMods();
  const nsfw = useNsfw();
  const view = useAdult();
  const lib = useLibIndex(game);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const sort = SORT[query.sort ?? "new"];
  const want = big ? MANY : SOME;
  const charId = query.character ? chars?.find((c) => c.name.toLowerCase() === query.character!.toLowerCase())?.id ?? null : null;
  const waitChars = !!query.character && chars === null;
  const subIds = useMemo(() => Object.values(creators).filter((c) => (c.sub || c.prio) && !c.blocked).map((c) => c.id).sort((a, b) => a - b), [creators]);
  const prio = useMemo(() => new Set(Object.values(creators).filter((c) => c.prio).map((c) => c.id)), [creators]);
  const subKey = query.followed ? subIds.join(",") : "";
  const modSubs = useModSubs();
  const mine = useMemo(() => Object.values(modSubs).filter((s) => s.game === null || s.game === gs?.gamebananaId)
    .sort((a, b) => Number(isNew(b)) - Number(isNew(a)) || b.updated - a.updated), [modSubs, gs?.gamebananaId]);
  const modKey = query.subscribed ? mine.map((s) => s.id).join(",") : "";
  // coming back to Home shows the section as it was at once; what it asks GameBanana for meanwhile takes its place only
  // when it differs
  const key = JSON.stringify([gs?.gamebananaId, sort, charId, query.character, query.followed, query.hq, query.subscribed, subKey, modKey, want]);
  const [items, setItems] = useState<GbCard[] | null>(() => lastItems.get(key) ?? null);

  /** Why the settings leave a mod out, or null when it shows. */
  const reason = (m: GbCard): "have" | "blocked" | "hid" | "adults" | null =>
    query.hq && lib.byMod.has(m.id) ? "have"
    : m.submitter && creators[String(m.submitter.id)]?.blocked ? "blocked"
    : hidden.includes(m.id) ? "hid"
    : view(m) === "hide" ? "adults"
    : null;
  // the loading below counts what's left with the latest settings, without loading again when they change
  const reasonRef = useRef(reason);
  reasonRef.current = reason;

  useEffect(() => {
    // a game without a GameBanana page (Petit Planet before launch): id 0 would ask for every game's mods
    if (!gs || !gs.gamebananaId || waitChars) return;
    const c = new AbortController();
    const signal = c.signal;
    setItems(lastItems.get(key) ?? null); setError(null);
    (async () => {
      const base = { gbGameId: gs.gamebananaId, sort: sort === "foryou" ? "newest" as const : sort, categoryId: charId, search: query.character && !charId ? query.character : undefined, signal };
      let out: GbCard[] = [], missed = false;
      if (query.subscribed) {
        out = (await modCards(mine.map((s) => s.id), signal)).filter((m) => !m.game || m.game.id === gs.gamebananaId);
      } else if (sort === "foryou") {
        const all = await gatherPicks(game, signal), pool = all && allowedPicks(all), no = dislikesNow(gs.gamebananaId);
        out = pool ? rankPicks(pool, no, { limit: want }) : [];
        // the rest behind them: with mods for adults blurred, the ones that show come up from there (clearFirst)
        if (pool) out.push(...rankPicks(pool, no, { limit: pool.cards.length }).filter((m) => !out.includes(m)));
        if (query.character) out = out.filter((m) => m.character?.toLowerCase() === query.character!.toLowerCase());
        if (query.followed) out = out.filter((m) => m.submitter && subIds.includes(m.submitter.id));
        if (query.hq) out = await filterHq(out, gs.gamebananaId, prio, signal);
      } else if (query.followed) {
        if (!subIds.length) { setItems([]); return; }
        for await (const p of creatorPages(subIds, base)) {
          out = inOrder([...out, ...(query.hq ? await filterHq(p.items, gs.gamebananaId, prio, signal) : p.items)], base.sort);
          if (signal.aborted) return;
          if (p.failed) { missed = true; setError(errorText(p.failed)); }
          if (!lastItems.has(key)) setItems(out);
        }
      } else {
        // counted after every filter; when the settings leave out most of what came (GameBanana has a lot of mods for
        // adults), a few more pages fill the section
        const pages = query.hq ? 4 : 2;
        const left = () => out.filter((m) => !reasonRef.current(m)).length;
        for (let p = 1; left() < want; p++) {
          if (p > pages && (p > pages + EXTRA_PAGES || left() * 2 > out.length)) break;
          const r = await listMods({ ...base, page: p, perPage: 40 });
          out.push(...(query.hq ? await filterHq(r.items, gs.gamebananaId, prio, signal) : r.items));
          if (r.complete) break;
        }
      }
      if (signal.aborted) return;
      const had = lastItems.get(key);
      if (missed && (had?.length ?? 0) >= out.length) return;
      if (had && had.length === out.length && had.every((m, i) => m === out[i])) return;
      lastItems.delete(key);
      lastItems.set(key, out);
      if (lastItems.size > 24) lastItems.delete(lastItems.keys().next().value!);
      setItems(out);
    })().catch((e) => { if (!signal.aborted && !isAbort(e)) setError(errorText(e)); });
    return () => c.abort();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gs?.gamebananaId, sort, charId, query.character, query.followed, query.hq, query.subscribed, subKey, modKey, waitChars, attempt, want]);

  // pictures somebody can choose from go before the blurred ones. Ratings read while it's on screen move no card
  const order = useMemo(() => (query.subscribed ? items : clearFirst(items ?? [], view)), [items, nsfw]); // eslint-disable-line react-hooks/exhaustive-deps

  // what the settings leave out, counted by reason
  const out = { blocked: 0, hid: 0, adults: 0 };
  const kept = (order ?? []).filter((m) => {
    const r = reason(m);
    if (r && r !== "have") out[r]++;
    return !r;
  });
  // someone who picked Hide isn't told about mods for adults every time; an empty section still says so
  const adults = nsfw === "hide" ? 0 : out.adults;
  // every subscribed mod shows; the other sections stop at what they loaded for
  const shown = query.subscribed ? kept : kept.slice(0, want);
  const grid = useGridRows(big ? 2 : 1, shown.length, big ? "strip-big" : "strip");
  const leftOut = out.blocked + out.hid + adults;
  const why = leftOut > 0 && (
    <>
      {tn(leftOut, "{n} mod is left out:", "{n} mods are left out:")}{" "}
      {[
        out.blocked > 0 && <span key="b">{tn(out.blocked, "{n} from creators you blocked", "{n} from creators you blocked")} <button type="button" className="link-btn" title={t("Settings, Creators")} onClick={() => go({ view: "settings", section: "set-creators-blocked" })}>{t("Blocked creators")}</button></span>,
        out.hid > 0 && <span key="h">{tn(out.hid, "{n} you hid", "{n} you hid")} <button type="button" className="link-btn" title={t("Opens the list of mods you hid")} onClick={() => go({ view: "browse", filters: "hidden" })}>{t("View hidden mods")}</button></span>,
        adults > 0 && <span key="a">{tn(adults, "{n} for adults", "{n} for adults")} <button type="button" className="link-btn" title={t("Settings, GameBanana")} onClick={() => go({ view: "settings", section: "set-nsfw" })}>{t("Mods for adults")}</button></span>,
      ].filter(Boolean).flatMap((x, i) => (i ? [", ", x] : [x]))}
    </>
  );
  if (!gs || !gs.gamebananaId) return null;
  // the error's own button: signed out of GameBanana opens its settings (lib/places.ts)
  const fix = placeFor(error);

  const wrong = (
    <div className="gb-strip-msg hint">
      {error}{" "}<button type="button" className="link-btn" onClick={() => setAttempt((a) => a + 1)}>{t("Try again")}</button>
      {fix && <>{" "}<button type="button" className="link-btn" onClick={fix.run}>{fix.label}</button></>}
    </div>
  );

  const seeAll = more ?? (() => {
    if (sort === "foryou") openForYou();
    else openBrowse(game, { sort, hq: !!query.hq, followed: !!query.followed, character: query.character ?? null });
  });

  return (
    <section className={`gb-strip${big ? " is-big" : ""}`} aria-label={title}>
      <header className="gb-strip-h">
        {big ? <h2 className="sub-h">{title}</h2> : <h3 className="sub-h">{title}</h3>}
        <span className="grow" />
        {!query.subscribed && <Button size="sm" variant="ghost" iconRight="chevron" onClick={seeAll} title={sort === "foryou" ? t("Shows every pick for you") : t("Open these in Browse")}>{t("See all")}</Button>}
      </header>
      {error && !shown.length ? wrong : items && !shown.length ? (
        <div className="gb-strip-msg hint">
          {query.followed && !subIds.length ? t("Follow creators (right-click a creator's name) and their new mods show here.") : t("Nothing new here right now.")}
          {why && <> {why}</>}
          {nsfw === "hide" && out.adults > 0 && <> {t("Mods for adults are hidden.")} <button type="button" className="link-btn" title={t("Settings, GameBanana")} onClick={() => go({ view: "settings", section: "set-nsfw" })}>{t("Mods for adults")}</button></>}
        </div>
      ) : !items ? (
        <Waiting what={t("Asking GameBanana for mods")}>
          <div ref={grid.ref} className="cards gb-grid gb-strip-grid" aria-hidden="true">{Array.from({ length: grid.limit }, (_, i) => <CardSkeleton key={i} />)}</div>
        </Waiting>
      ) : (
        <>
          <div ref={grid.ref} className="cards gb-grid gb-strip-grid" onKeyDown={(e) => gridKeys(e, ".gb-card")}>
            {shown.slice(0, grid.limit).map((m) => <ModCard key={m.id} game={game} mod={m} lib={lib} nsfw={view(m)} prio={!!(m.submitter && prio.has(m.submitter.id))} dismiss={sort === "foryou"} />)}
          </div>
          <ShowMore grid={grid} items=".gb-card" />
        </>
      )}
      {error && shown.length > 0 && wrong}
      {why && !error && shown.length > 0 && <div className="gb-strip-msg hint">{why}</div>}
    </section>
  );
}
