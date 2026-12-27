// Three mods to pick from while the mod loader comes in (picks.ts), for the game that is picked: For you when it has mods already,
// else a first one. "See all" opens the same in Browse. Install works at once:
// the download starts, and what is here before its game is ready waits and goes in by itself (lib/needs.ts). While other
// managers' mods come in a pick waits for those, since one of them can be the same mod (run.ts). Once one is picked the cards
// stay the ones they are, so the player sees it go on. Owner: BROWSE area.
import { useEffect, useRef, useState, useSyncExternalStore, type CSSProperties } from "react";
import { Button, Skeleton, Spinner } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { LazyImg } from "../../ui/LazyImg";
import { isKept } from "../../lib/needs";
import type { Route } from "../../lib/store";
import type { GameId, GameState } from "../../lib/api";
import { openVariantPicker, useQueueItem } from "../browse/cardQueue";
import { useLibIndex } from "../browse/state";
import { getQueue, subscribeQueue } from "../browse/useQueue";
import { STARTERS, starters, type Offer } from "./picks";
import { pickMod, useRun } from "./run";
import { t } from "../../lib/i18n";

interface Cards { mine: boolean; mods: Offer[] }

export function Starters({ game, ready, onAll }: { game: GameState; ready: boolean; onAll: (to: Route) => void }) {
  const [loaded, setLoaded] = useState<Cards | null>(null);
  /** The cards somebody picked from, by game, and which of them: they stay, whatever comes in. */
  const [picked, setPicked] = useState<Partial<Record<GameId, Cards & { ids: number[] }>>>({});
  const held = picked[game.id], got = held ?? loaded;
  /** The last one that went on: the line over the cards says so. */
  const [on, setOn] = useState<{ game: GameId; name: string } | null>(null);
  // mods that come in while the page works count once all of them are here, so the cards change at most once
  const has = game.modCount > 0, began = useRef({ id: game.id, has });
  if (began.current.id !== game.id) began.current = { id: game.id, has };
  const mine = has && (ready || began.current.has);
  const pick = (id: number) => {
    if (got) setPicked((p) => ({ ...p, [game.id]: { ...got, ids: [...(p[game.id]?.ids ?? []), id] } }));
    pickMod(game.id, id);
  };
  useEffect(() => {
    if (held) return;
    const stop = new AbortController();
    setLoaded(null);
    void starters(game.id, mine, stop.signal).catch(() => ({ mine: false, mods: [] })).then((o) => { if (!stop.signal.aborted) setLoaded(o); });
    return () => stop.abort();
  }, [game.id, mine]); // eslint-disable-line react-hooks/exhaustive-deps
  if (got && !got.mods.length) return null;
  const forYou = got?.mine ?? mine;
  const say = on?.game === game.id ? (ready ? t("{name} is on. Press Continue, then Play to see it", { name: on.name }) : t("{name} is on", { name: on.name })) : forYou ? t("For you") : has ? t("Mods people like") : ready ? t("Pick a first mod") : t("Pick a first mod meanwhile");
  return (
    <section className="first-mods" aria-label={forYou ? t("For you") : t("Mods people like")}>
      <div className="first-mods-h"><h2 role="status">{say}</h2>
        <Button size="sm" variant="ghost" iconRight="chevron" onClick={() => onAll(forYou ? { view: "browse", tab: "foryou" } : { view: "browse" })}>{t("See all")}</Button></div>
      <div className="first-mods-row">
        {got ? got.mods.map((mod) => <Starter key={mod.id} game={game} mod={mod} asked={!!held?.ids.includes(mod.id)} onPick={() => pick(mod.id)} onOn={() => setOn({ game: game.id, name: mod.name })} />)
          : Array.from({ length: STARTERS }, (_, i) => <div key={i} className="first-mod is-wait"><Skeleton h="100%" /></div>)}
      </div>
    </section>
  );
}

function Starter({ game, mod, asked, onPick, onOn }: { game: GameState; mod: Offer; asked: boolean; onPick: () => void; onOn: () => void }) {
  const row = useQueueItem(game.id, mod.id);
  const run = useRun();
  const kept = useSyncExternalStore(subscribeQueue, () => getQueue().items.some((i) => i.req.game === game.id && i.req.gbModId === mod.id && isKept(i)));
  const here = useLibIndex(game.id).byMod.get(mod.id), on = !!here?.some((m) => m.enabled);
  useEffect(() => { if (asked && on) onOn(); }, [asked, on]); // eslint-disable-line react-hooks/exhaustive-deps
  const next = kept || run.next.some((n) => n.game === game.id && n.mod === mod.id);
  const got = row?.state === "downloading" && row.total ? row.received / row.total : row?.state === "installing" ? 1 : null;
  return (
    <article className={`first-mod${here ? " is-in" : ""}`}>
      <LazyImg src={mod.pic} alt="" decoding="async" />
      <div className="first-mod-t"><b title={mod.name}>{mod.name}</b><span>{mod.by}</span></div>
      {!here && got !== null && <span className="first-mod-far" aria-hidden="true" style={{ "--far": got } as CSSProperties} />}
      {here ? <span className="first-mod-in" role="status"><Icon name="check" />{on ? t("On") : t("Installed")}</span>
        : row?.state === "needsChoice" ? <Button size="sm" variant="primary" icon="layers" onClick={() => openVariantPicker(row.id)}>{t("Pick parts")}</Button>
        : row ? <span className="first-mod-in is-next"><Spinner size={16} value={got} />{row.state === "installing" ? t("Installing") : t("Downloading")}{got !== null && got < 1 && <span className="first-pct">{Math.floor(got * 100)}%</span>}</span>
        : next ? <span className="first-mod-in is-next" role="status" title={t("Goes in as soon as the game is ready")}><Icon name="clock" />{t("Up next")}</span>
        : <Button size="sm" icon="install" aria-label={t("Install {name}", { name: mod.name })} onClick={onPick}>{t("Install")}</Button>}
    </article>
  );
}
