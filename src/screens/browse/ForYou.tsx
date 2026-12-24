// For you, a page of its own next to Browse ({ view: "browse", tab: "foryou" }): the mods lib/recommend.ts picks from
// what you have and who you follow, with a line saying so. It has none of Browse's filters and changes none of them: a
// type to look at, the mods you hid, and Surprise me. Each card has Not interested, which also teaches the picks: the
// ones on screen stay where they are, and the ones further down are picked again with fewer like it. Undo puts the last
// order back. Owner: BROWSE area.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { errorText, type GameId, type GameState } from "../../lib/api";
import { isAbort, type GbCard, type GbKind } from "../../lib/gamebanana";
import { useAdult } from "../../lib/adult";
import { oxford } from "../../lib/notes";
import { hiddenTraitsPref, useCreators, useHiddenMods, useNsfw } from "../../lib/prefs";
import { allowedPicks, dislikesNow, gatherPicks, rankPicks, surpriseMe, type PickPool } from "../../lib/recommend";
import { closeRoute, keepOnPage, keptOnPage, useNav } from "../../lib/store";
import { Button, Chip, Empty, IconButton, PageHeader, Waiting } from "../../ui/kit";
import { Popover } from "../../ui/Popover";
import { WaitTip } from "../../ui/WaitTip";
import { moveInGrid } from "../library/gridNav";
import { HiddenMods } from "./HiddenMods";
import { CardSkeleton, ModCard } from "./ModCard";
import { KINDS, kindTitle, useLibIndex } from "./state";
import { t, tn } from "../../lib/i18n";
import "./browse.css";

const LIMIT = 80;
/** The picks of a game stay this long, so coming back finds them in the same order. */
const KEEP_MS = 5 * 60_000;
const kept = new Map<GameId, { at: number; pool: PickPool; orders: Map<string, GbCard[]> }>();
const keptFor = (game: GameId) => { const k = kept.get(game); return k && Date.now() - k.at < KEEP_MS ? k : null; };

export function ForYou({ game }: { game: GameState }) {
  const [now, setNow] = useState(() => keptFor(game.id));
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [order, setOrder] = useState<GbCard[] | null>(null);
  const [menu, setMenu] = useState<HTMLElement | null>(null);
  const hidden = useHiddenMods();
  const traits = hiddenTraitsPref.use();
  const creators = useCreators();
  const view = useAdult();
  const nsfw = useNsfw();
  const lib = useLibIndex(game.id);
  const { n: step } = useNav();
  // the type goes with this step of the history, so Back from a creator's page finds it
  const [kind, setKind] = useState<GbKind | null>(() => keptOnPage<GbKind | null>("foryou") ?? null);
  useEffect(() => { keepOnPage("foryou", kind); }, [step, kind]);

  useEffect(() => {
    if (keptFor(game.id)) return;
    const c = new AbortController();
    setError(null);
    gatherPicks(game.id, c.signal).then((pool) => {
      if (c.signal.aborted || !pool) return;
      const k = { at: Date.now(), pool, orders: new Map<string, GbCard[]>() };
      kept.set(game.id, k);
      setNow(k);
    }).catch((e) => { if (!c.signal.aborted && !isAbort(e)) setError(errorText(e)); });
    return () => c.abort();
  }, [game.id, attempt]);

  const allowed = (c: GbCard) => !hidden.includes(c.id) && !(c.submitter && creators[String(c.submitter.id)]?.blocked) && view(c) !== "hide";
  const picks = (order ?? []).filter(allowed);
  const kinds = KINDS.filter((k) => picks.some((c) => (c.kind ?? "outfit") === k.value));
  const only = kind && kinds.some((k) => k.value === kind) ? kind : null;
  const shown = only ? picks.filter((c) => (c.kind ?? "outfit") === only) : picks;

  // hiding or showing a mod picks again below the cards on screen. An order made before for the same hidden mods comes
  // back as it was, which is what Undo does
  const grid = useRef<HTMLDivElement>(null);
  const key = useMemo(() => [...hidden].sort((a, b) => a - b).map((id) => `${id}${traits[String(id)] ? "" : "?"}`).join(), [hidden, traits]);
  useLayoutEffect(() => {
    if (!now) return;
    let next = now.orders.get(key);
    if (!next) {
      const cards = [...(grid.current?.querySelectorAll(".gb-card") ?? [])];
      const last = shown[cards.filter((el) => el.getBoundingClientRect().top < window.innerHeight).length - 1];
      const first = order && last ? order.slice(0, order.indexOf(last) + 1).filter(allowed) : [];
      next = rankPicks(allowedPicks(now.pool), dislikesNow(now.pool.gbGameId), { limit: LIMIT, first });
      now.orders.set(key, next);
    }
    setOrder(next);
  }, [now, key]); // eslint-disable-line react-hooks/exhaustive-deps

  const taught = now ? dislikesNow(now.pool.gbGameId).n : 0;
  const waiting = !now && !error;
  return (
    <div className="page gb-browse gb-foryou">
      <PageHeader title={t("For you")} icon="sparkle" sub={now ? basis(now.pool, taught) : t("Mods you don't have that fit the characters and creators in your library")}
        actions={<>
          <Button icon="left" title={t("Back to Browse")} onClick={() => closeRoute(["tab"])}>{t("Browse")}</Button>
          {hidden.length > 0 && (
            <Button icon="hide" iconRight="down" title={t("See which mods you hid with Not interested, and show them again")} aria-expanded={!!menu}
              onClick={(e) => setMenu(menu ? null : e.currentTarget)}>{t("Mods you hid")}<span className="chip-n">{hidden.length}</span></Button>
          )}
          <IconButton icon="dice" label={t("Surprise me: open a mod you don't have that suits your library")} onClick={() => { void surpriseMe(game.id); }} />
        </>}>
        {kinds.length > 1 && (
          <div className="gb-foryou-kinds" role="group" aria-label={t("Type")}>
            <Chip on={!only} onClick={() => setKind(null)} title={t("Every type of mod")}>{t("All")}</Chip>
            {kinds.map((k) => <Chip key={k.value} on={only === k.value} onClick={() => setKind(only === k.value ? null : k.value)} title={kindTitle(k, game.id)}>{k.label}</Chip>)}
          </div>
        )}
      </PageHeader>

      {error ? (
        <Empty icon="warn" title={t("Couldn't load GameBanana")} actions={<Button icon="refresh" onClick={() => setAttempt((n) => n + 1)}>{t("Try again")}</Button>}>{error}</Empty>
      ) : waiting || !order ? (
        <Waiting what={t("Asking GameBanana for mods")}>
          <WaitTip />
          <div className="cards gb-grid" aria-hidden="true">{Array.from({ length: 12 }, (_, i) => <CardSkeleton key={i} />)}</div>
        </Waiting>
      ) : !shown.length ? (
        <Empty icon="sparkle" title={t("Nothing to pick right now")} actions={<Button icon="browse" onClick={() => closeRoute(["tab"])}>{t("Browse")}</Button>}>
          {order.length > 0 && nsfw === "hide" ? t("Mods for adults are hidden.") : t("You have or hid everything that fits. New mods show here as they come out.")}
        </Empty>
      ) : (
        <>
          <div ref={grid} className="cards gb-grid" onKeyDown={(e) => moveInGrid(e, e.currentTarget, ".gb-card")}>
            {shown.map((m) => <ModCard key={m.id} game={game.id} mod={m} lib={lib} nsfw={view(m)} prio={!!(m.submitter && creators[String(m.submitter.id)]?.prio)} dismiss />)}
          </div>
          <div className="gb-more"><Button variant="ghost" iconRight="chevron" onClick={() => closeRoute(["tab"])}>{t("More in Browse")}</Button></div>
        </>
      )}

      {menu && <Popover anchor={menu} onClose={() => setMenu(null)} label={t("Mods you hid")} align="start" width="24em"><HiddenMods onPick={() => setMenu(null)} /></Popover>}
    </div>
  );
}

/** What the picks go by, in a line: "Based on your mods (mostly Yuzuha and Seed) and the creators you follow." */
function basis(pool: PickPool, taught: number): string {
  const { me } = pool;
  const names = oxford([...me.chars.entries()].sort((a, b) => b[1] - a[1]).slice(0, 3)
    .map(([k]) => me.mods.find((m) => m.character?.toLowerCase() === k)?.character ?? k));
  const from = names ? (pool.liked.length ? t("Based on your mods (mostly {names}) and the creators you follow.", { names }) : t("Based on your mods (mostly {names}).", { names }))
    : pool.liked.length ? t("Based on the creators you follow.")
    : t("The best new mods for now. Install a few or follow creators, and the picks start to fit you.");
  return taught ? `${from} ${tn(taught, "Fewer like the one you weren't interested in.", "Fewer like the {n} you weren't interested in.")}` : from;
}
