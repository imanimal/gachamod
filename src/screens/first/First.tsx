// The first start: a page of its own over the whole window, with one question and one button. The games on this PC stand
// there picked, "Set up" does everything they need in one go (run.ts), and it ends in Play. The page wears the game that is
// picked (turn.ts, looks.ts), over a still, blurred gachamod (Behind.tsx). "Skip, just look around" is always there, and any other way into the app (a
// key, a link, search) leaves the page too. App.tsx decides when it shows; Settings, About opens it again.
// Owner: SETTINGS/AI area.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { Button, Checkbox, Dialog, formatBytes } from "../../ui/kit";
import { GameBadge } from "../../ui/GameBadge";
import { Icon, type IconName } from "../../ui/Icon";
import { LanguagePicker } from "../../ui/LanguagePicker";
import { useFitText } from "../../ui/fitText";
import { settings, type GameId, type GameState, type SetupProgress } from "../../lib/api";
import { findAll, keyOf, type Found } from "../../lib/bringIn";
import { background } from "../../lib/clickWait";
import { undo as undoOp, useHistory } from "../../lib/history";
import { artUrl, useGameArt } from "../../lib/gameArt";
import { gameMeta, gameName, gameShort, loadsItself } from "../../lib/games";
import { oxford } from "../../lib/notes";
import { hasMods, useSetup } from "../../lib/setup";
import { currentGame, useGames, type Route } from "../../lib/store";
import { applyGameTheme } from "../../lib/theme";
import { windowAction } from "../../lib/tauri";
import { useProgress } from "../../lib/progress";
import { WinKeys } from "../../shell/Titlebar";
import { AdultSwitch } from "../browse/AdultSwitch";
import { openExternal } from "../browse/actions";
import { moveInGrid } from "../library/gridNav";
import { PrivacySection } from "../settings/Feedback";
import { ArgsTick } from "../modtools/ArgsTick";
import { Behind } from "./Behind";
import { Bring, BringLate } from "./Bring";
import { Catch, useGameDrop } from "./Catch";
import { LayoutLine } from "./LayoutLine";
import { FACES, TILE, lookOf } from "./looks";
import { Starters } from "./Starters";
import { bringLate, resetRun, setUp, useRun, type Run } from "./run";
import { splashOver } from "../../splash/splash";
import { leaveFirst, useFirstPage, watchWays } from "./state";
import { step as softly, turnTo } from "./turn";
import { What } from "./What";
import { t, tb, tn, tx } from "../../lib/i18n";
import "../settings/settings.css";
import "./first.css";

/** Looking for other managers' mods holds the button back this long at most. */
const PATIENCE_MS = 2500;

const known = (g: GameState) => !!g.gameDir || hasMods(g);
/** A loader XXMI doesn't have: the player gets it. */
const ownLoader = (g: GameState) => !g.xxmi && !loadsItself(g) && !hasMods(g);

/** `looking`: the first search for games hasn't finished. */
export function First({ looking }: { looking: boolean }) {
  const page = useFirstPage()!;
  const all = useGames();
  const run = useRun();
  const root = useRef<HTMLDivElement>(null);
  const main = useRef<HTMLElement>(null);

  // the tiles: what setup asked for, else what is here, else every game with a look of its own to say which one is played
  const here = all.filter(known);
  const rest = all.filter((g) => !known(g) && g.theme !== "default");
  // the others too, asked for with "Add another game"
  const [more, setMore] = useState(false);
  const tiles = page.picked.length ? all.filter((g) => page.picked.includes(g.id)) : here.length ? (more ? [...here, ...rest] : here) : looking ? [] : rest;
  const nothing = !looking && !tiles.some(known);
  // unticked: for someone who has been here, the games they keep out of the sidebar
  const [off, setOff] = useState<ReadonlySet<GameId>>(() => new Set(page.again ? here.filter((g) => !g.shown).map((g) => g.id) : []));
  const chosen = tiles.filter((g) => known(g) && !off.has(g.id));
  const chosenKey = chosen.map((g) => g.id).join();

  // ── the look ──
  // it starts in the look the opening just had: the game setup handed over, or the one gachamod was on
  const [worn, setWorn] = useState<GameId | null>(() => {
    const now = currentGame();
    return page.picked[0] ?? (now && (page.again || known(now)) ? now.id : null);
  });
  const game = all.find((g) => g.id === worn) ?? null;
  const look = lookOf(game?.theme);
  const wornNow = useRef<GameId | null>(worn);
  useLayoutEffect(() => { applyGameTheme(game); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const wear = useCallback((g: GameState | null) => {
    if (wornNow.current === (g?.id ?? null)) return;
    wornNow.current = g?.id ?? null;
    turnTo(() => { setWorn(g?.id ?? null); applyGameTheme(g); });
  }, []);
  // the first game found is put on as soon as its tile stands there
  const firstId = (chosen[0] ?? (page.picked.length ? tiles[0] : undefined))?.id ?? null;
  useEffect(() => {
    if (!firstId || (wornNow.current && tiles.some((g) => g.id === wornNow.current && (nothing || known(g))))) return;
    const timer = window.setTimeout(() => wear(tiles.find((g) => g.id === firstId) ?? null), 420);
    return () => window.clearTimeout(timer);
  }, [firstId, nothing]); // eslint-disable-line react-hooks/exhaustive-deps
  // the letters of each look are here before the page turns into it
  const looks = [...new Set(tiles.map((g) => lookOf(g.theme)))].join();
  useEffect(() => {
    void splashOver.then(() => { for (const l of looks.split(",").filter(Boolean)) for (const f of FACES[lookOf(l)]) document.fonts.load(f, "Aa").catch(() => {}); });
  }, [looks]);
  // ── other managers' mods ──
  const [found, setFound] = useState<Found[] | null>(null);
  const [bring, setBring] = useState(true);
  const [args, setArgs] = useState(false); // the launch arguments they start the games with come along
  const [skip, setSkip] = useState<ReadonlySet<string>>(() => new Set());
  const [late, setLate] = useState(false);
  const withFolder = here.filter(hasMods).map((g) => g.id).join();
  const fresh = run.state === "idle" && !run.error;
  useEffect(() => {
    if (looking || !fresh) return;
    let on = true;
    const timer = window.setTimeout(() => setLate(true), PATIENCE_MS);
    void findAll(all, true).catch(() => []).then((f) => { if (on) { setFound(f); window.clearTimeout(timer); } });
    return () => { on = false; window.clearTimeout(timer); };
  }, [looking, withFolder, fresh]); // eslint-disable-line react-hooks/exhaustive-deps
  const settled = !looking && (found !== null || late || nothing);
  const mine = useMemo(() => (found ?? []).filter((f) => chosenKey.split(",").includes(f.game)), [found, chosenKey]);
  const coming = mine.filter((f) => !skip.has(keyOf(f)));

  // everything is there already and nobody else has mods to bring: the page has nothing to ask
  const [idleReady, setIdleReady] = useState<boolean | null>(null);
  useEffect(() => { if (settled && idleReady === null && chosen.length) setIdleReady(!page.again && !mine.length && chosen.every(hasMods)); }, [settled, idleReady, chosen.length]); // eslint-disable-line react-hooks/exhaustive-deps
  const goalStep = run.state === "loader" || run.state === "mods" ? "going" : run.state === "done" || (idleReady && fresh) ? "ready" : "pick";
  // the page moves on in a glide (turn.ts step), a moment after the work does
  const [stepNow, setStepNow] = useState<"pick" | "going" | "ready">("pick");
  // a glide draws the page a little later: by then the work can be a step further
  const goal = useRef<typeof goalStep>(goalStep);
  goal.current = goalStep;
  useEffect(() => { if (goalStep !== stepNow) softly(() => setStepNow(goal.current)); }, [goalStep, stepNow]);
  // the second press of a double-click on "Set up" isn't one on the Continue that stands there a moment later
  const since = useRef(0);
  useLayoutEffect(() => { since.current = performance.now(); }, [stepNow]);

  // ── leaving ──
  const lead = game && (nothing || chosen.some((g) => g.id === game.id)) ? game : chosen[0] ?? game;
  const leaving = useRef<GameId | null>(null);
  leaving.current = lead?.id ?? null;
  const showing = useRef<GameId[]>([]);
  showing.current = chosen.map((g) => g.id);
  const leave = (view?: Route["view"]) => leaveFirst(leaving.current, view && { view }, showing.current);
  useEffect(() => watchWays(() => [leaving.current, showing.current]), []);
  // opened from Settings, it closes like any other page there
  useEffect(() => {
    if (!page.again) return;
    const esc = (e: globalThis.KeyboardEvent) => { if (e.key === "Escape" && !e.defaultPrevented && !document.querySelector(".overlay")) leaveFirst(null); };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [page.again]);
  useEffect(() => { resetRun(); }, []);

  // the page itself says how far it is, so the work is in no press's turn (lib/clickWait.ts), or a pill would say it again
  const start = () => {
    const out = page.picked.length ? [] : here.filter((g) => off.has(g.id)).map((g) => g.id);
    background(() => window.setTimeout(() => void setUp(chosen.map((g) => g.id), out, bring && (coming.length || !mine.length) ? coming : null, args, found ?? [])));
  };
  const press = (g: GameState) => {
    wear(g);
    setSeek(known(g) ? null : g.id);
    if (stepNow === "pick" && known(g) && tiles.length > 1) setOff((s) => { const n = new Set(s); if (!n.delete(g.id)) n.add(g.id); return n; });
  };

  // one that setup asked for and that isn't here: pressing its tile says how to find it
  const [seek, setSeek] = useState<GameId | null>(null);
  const sought = nothing ? (page.picked.length === 1 || seek ? tiles.find((g) => g.id === (seek ?? tiles[0]?.id)) : null) : tiles.find((g) => g.id === seek && !known(g));
  const over = useGameDrop(root);

  // the one big button: it stays the same one from "Set up" to "Continue"
  const far = useFar(run);
  const big: { icon: IconName; words: ReactNode; busy?: boolean; run?: () => void } | null =
    stepNow === "ready" ? (lead ? { icon: "right", words: chosen.length > 1 ? t("Continue with {game}", { game: gameShort(lead) }) : t("Continue"), run: () => { if (performance.now() - since.current < 500) return; void leave(lead.modCount ? "library" : "browse"); } } : null)
    : !settled && !chosen.length ? null
    : stepNow === "going" ? { icon: "zap", busy: true, words: <>{run.of ? t("Bringing in mods") : t("Setting up")}<span className="first-pct">{Math.floor(far * 100)}%</span></> }
    : nothing || (settled && !chosen.length) ? { icon: "browse", words: nothing && game ? t("Skip, and look at {game} mods", { game: gameShort(game) }) : t("Skip, just look around"), run: () => leave("browse") }
    : { icon: run.error ? "refresh" : "zap", busy: !settled, words: run.error ? t("Try again") : chosen.length === 1 ? t("Set up {game}", { game: gameName(chosen[0]) }) : tn(chosen.length, "Set up {n} game", "Set up {n} games"), run: start };
  const art = useGameArt(game?.gamebananaId);
  const [privacy, setPrivacy] = useState(false);
  const say = headline({ looking: !settled, nothing, step: stepNow, chosen, picked: page.picked.length > 0, tiles });
  useFitText(main, ".first-go > .btn-t");

  return (
    <>
    <div ref={root} className={`first is-${stepNow}`} data-look={look}>
      <Behind art={art} />
      <header className="first-bar" data-tauri-drag-region onDoubleClick={(e) => { if (e.target === e.currentTarget) void windowAction("toggleMaximize"); }}>
        <span className="brand" data-tauri-drag-region><span className="brand-mark" aria-hidden="true" /><b>gachamod</b></span>
        <span className="first-lang"><Icon name="web" /><LanguagePicker save={(v) => settings.set("ui.lang", v)} /></span>
        <WinKeys />
      </header>

      <main ref={main} className="first-main">
        <div className="first-col">
          <h1 className={`first-h${say.length > 26 ? " is-long" : ""}`} aria-live="polite">{say}</h1>
          {stepNow === "ready" && chosen.length > 1 && <p className="first-which">{t("Which one do you want to open first?")}</p>}
          <Tiles tiles={tiles} looking={looking} step={stepNow} nothing={nothing} off={off} lead={worn} onPress={press} />
          {stepNow === "pick" && !nothing && !looking && !more && !page.picked.length && rest.length > 0 && (
            <p className="first-more">{here.length === 1 && <span>{t("This is the only game found on this PC.")}</span>}
              <Button size="sm" variant="ghost" icon="plus" onClick={() => setMore(true)}>{t("Add another game")}</Button></p>
          )}

          {stepNow === "pick" && (nothing || sought) && <Catch game={sought ?? null} over={over} />}

          {stepNow === "pick" && !nothing && mine.length > 0 && <>
            <Bring found={mine} skip={skip} onSkip={(k) => { setSkip((s) => { const n = new Set(s); if (!n.delete(k)) n.add(k); return n; }); setBring(true); }}
            head={(say) => <Checkbox checked={bring && coming.length > 0} onChange={(v) => { setBring(v); if (v && !coming.length) setSkip(new Set()); }} label={say} />} />
            {bring && <ArgsTick found={coming} on={args} onChange={setArgs} />}
          </>}
          {stepNow === "ready" && <After run={run} chosen={chosen} />}

          <div className="first-acts">
            {big && <Button className="first-go" variant="primary" size="lg" icon={big.icon} autoFocus busy={big.busy} progress={stepNow === "going" ? far : undefined} style={{ "--far": far } as CSSProperties} onClick={big.run}>{big.words}</Button>}
            {stepNow !== "ready" && !nothing && <p className="first-note" role={stepNow === "going" ? undefined : "status"}>{stepNow === "going" ? <Steps run={run} /> : run.error ? <span className="first-err">{run.error}</span> : settled && <What chosen={chosen} />}</p>}
          </div>

          {(stepNow === "going" || stepNow === "ready") && lead && !ownLoader(lead) && <Starters game={lead} ready={stepNow === "ready"} onAll={(to) => void leaveFirst(leaving.current, to, showing.current)} />}
        </div>
      </main>

      <footer className="first-foot">
        {/* out of the part that scrolls, at the same place in every step */}
        <span className="first-way">{page.again ? <button type="button" className="qlink first-skip" onClick={() => leaveFirst(null)}>{t("Close")}</button>
          : stepNow !== "ready" && !nothing && <button type="button" className="qlink first-skip" onClick={() => leave("browse")}>{stepNow === "going" ? t("Look around while this finishes") : t("Skip, just look around")}</button>}</span>
        <span className="first-adult"><b>{t("Mods for adults")}</b><AdultSwitch /></span>
        <span className="hint">{tx("gachamod sends me, the developer, anonymous usage counts and crash reports, never your mods or their files. {link} any time.", {
          link: <button type="button" className="qlink" onClick={() => setPrivacy(true)}>{t("Turn them off")}</button>,
        })}</span>
      </footer>
      {privacy && <Dialog icon="eye" title={t("Usage counts and crash reports")} onClose={() => setPrivacy(false)} className="first-privacy"><PrivacySection /></Dialog>}
    </div>
    </>
  );
}

function headline({ looking, nothing, step, chosen, picked, tiles }: { looking: boolean; nothing: boolean; step: "pick" | "going" | "ready"; chosen: GameState[]; picked: boolean; tiles: GameState[] }): string {
  const one = chosen.length === 1 ? gameName(chosen[0]) : null;
  if (step === "ready") return one ? (ownLoader(chosen[0]!) ? t("{game} needs a separate mod loader", { game: one }) : t("{game} is ready", { game: one })) : tn(chosen.length, "{n} game is ready", "{n} games are ready");
  if (step === "going") return one ? t("Setting up {game}", { game: one }) : tn(chosen.length, "Setting up {n} game", "Setting up {n} games");
  if (looking) return t("Looking for your games");
  if (nothing) return picked ? (tiles.length === 1 ? t("Where is {game}?", { game: gameName(tiles[0]) }) : t("Where are your games?")) : t("Which game do you play?");
  if ((picked || tiles.length === 1) && chosen.length) return one ? t("Found {game}", { game: one }) : tn(chosen.length, "Found {n} game", "Found {n} games");
  return t("Which games do you want mods for?");
}

/** The games as cards with their own art. Before the setup each has a tick, since any number of them can be set up. Afterwards one
 *  of them is picked, the one gachamod opens on, so only that one stands out and none has a tick. */
function Tiles({ tiles, looking, step, nothing, off, lead, onPress }: {
  tiles: GameState[]; looking: boolean; step: "pick" | "going" | "ready"; nothing: boolean; off: ReadonlySet<GameId>; lead: GameId | null; onPress: (g: GameState) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const ticks = step === "pick" && !nothing && tiles.length > 1;
  return (
    <div ref={box} className={`first-tiles${nothing ? " is-guess" : ""}`} data-n={Math.min(tiles.length, 9)} role={tiles.length === 1 ? undefined : ticks ? "group" : "radiogroup"} aria-label={t("Games")}
      onKeyDown={(e: KeyboardEvent) => moveInGrid(e, box.current, ".first-tile")}>
      {looking && !tiles.length && [0, 1, 2].map((i) => <span key={i} className="first-tile is-ghost" aria-hidden="true" />)}
      {tiles.map((g) => <Tile key={g.id} g={g} alone={tiles.length === 1} ticks={ticks} step={step} on={known(g) && !off.has(g.id)} lead={lead === g.id} onPress={onPress} />)}
    </div>
  );
}
function Tile({ g, alone, ticks, step, on, lead, onPress }: { g: GameState; alone: boolean; ticks: boolean; step: "pick" | "going" | "ready"; on: boolean; lead: boolean; onPress: (g: GameState) => void }) {
  const look = lookOf(g.theme), c = TILE[look], art = useGameArt(g.gamebananaId);
  const style = { "--t-bg": c.bg, "--lit": look === "default" ? g.accent : c.mark, "--art": artUrl(art), viewTransitionName: `first-tile-${g.id}` } as CSSProperties;
  const inside = <>
    <span className={`first-art${art ? " is-in" : ""}`} aria-hidden="true" />
    <span className="first-who"><GameBadge game={g} size={alone && step === "pick" ? 52 : 40} /><b className="first-tile-t">{gameName(g)}
      {step === "ready" && g.modCount > 0 && <small>{tn(g.modCount, "{n} mod", "{n} mods")}</small>}</b></span>
  </>;
  // the only one there is nothing to pick between
  if (alone) return <div className="first-tile is-one is-on is-lead" role="img" aria-label={gameName(g)} style={style}>{inside}</div>;
  return (
    <button type="button" className={`first-tile${on && step !== "ready" ? " is-on" : ""}${lead ? " is-lead" : ""}${known(g) ? "" : " is-away"}`} role={ticks ? "checkbox" : "radio"} aria-checked={ticks ? on : lead} aria-label={gameName(g)}
      style={style} onClick={() => onPress(g)}>
      {inside}
      {on && ticks && <span className="first-tick" aria-hidden="true"><Icon name="check" /></span>}
      {ticks && !on && <span className="first-tick is-off" aria-hidden="true" />}
    </button>
  );
}

/** What the install did last. It stays until the page moves on: the install clears its own before the run goes on, and the run is over a
 *  moment before the page turns. */
function useStep(run: Run): SetupProgress | null {
  const { step } = useSetup();
  const last = useRef<{ state: Run["state"]; step: SetupProgress | null }>({ state: run.state, step: null });
  if (run.state === "loader" && last.current.state !== "loader") last.current.step = null;
  if (run.state === "loader" && step) last.current.step = step;
  last.current.state = run.state;
  return last.current.step;
}
/** How far all of it is, on the button that was pressed. The mods that come in after an install take the second half. */
function useFar(run: Run): number {
  const step = useStep(run);
  const part = useProgress(run.state === "mods" && "migrate_import");
  if (run.state === "done") return 1;
  const half = step && run.brings ? 0.5 : 1;
  return Math.max(0.02, run.state === "mods" ? 1 - half + half * (Math.max(0, run.at) + (part ?? 0)) / (run.of || 1) : half * (step?.overall ?? 0));
}
function Steps({ run }: { run: Run }) {
  const step = useStep(run);
  if (run.state === "mods" || (run.state === "done" && run.of)) return <span role="status">{run.what ?? t("Bringing in mods")}</span>;
  if (!step) return <>{t("Starting the install")}</>;
  // read out once per step, not with every megabyte
  return <><span className="sr-only" role="status">{tb(step.step)}</span>{step.total ? t("{step} ({done} of {total})", { step: tb(step.step), done: formatBytes(step.done), total: formatBytes(step.total) }) : tb(step.step)}</>;
}

/** What came of it: the mods brought in, with a way back, what waits for the player, and the layout they know. */
function After({ run, chosen }: { run: Run; chosen: GameState[] }) {
  useHistory();
  const b = run.brought, own = chosen.filter(ownLoader);
  const undone = b?.undo?.state !== "done";
  return (
    <div className="first-after">
      {b && <p>{b.undo && undone ? (b.moved.length ? t("Taken back out. The mods from {managers} moved here, so they stay.", { managers: oxford(b.moved) }) : t("Taken back out.")) : b.text}{b.undo && !undone && <Button size="sm" variant="ghost" icon="undo" onClick={() => void undoOp(b.undo!)}
        title={b.moved.length ? t("Takes the copies and profiles back out. The mods from {managers} moved here, so they stay", { managers: oxford(b.moved) }) : t("Takes the copies and profiles back out")}>{t("Take them back out")}</Button>}</p>}
      {b && b.open.length > 0 && <p className="hint">{tn(b.open.length, "{managers} was open, so nothing came from it. Close it, then bring the mods in from Other managers.", "{managers} were open, so nothing came from them. Close them, then bring the mods in from Other managers.", { managers: oxford(b.open) })}</p>}
      {b?.problems && <p className="hint">{b.problems}</p>}
      {run.late.length > 0 && <BringLate found={run.late} onBring={() => void bringLate()} />}
      {own.map((g) => { const url = g.loaderUrl ?? gameMeta(g.id).loader?.url; return url ? <p key={g.id}>{gameName(g)} <Button size="sm" icon="external" onClick={() => openExternal(url)}>{gameMeta(g.id).loader?.label ?? t("Get the mod loader")}</Button></p> : null; })}
      <LayoutLine games={chosen} />
    </div>
  );
}
