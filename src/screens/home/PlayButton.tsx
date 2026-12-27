// The big Play button at the bottom of the sidebar (and on Home). Owner: HOME/PROFILES area.
// The button is always the way out (playState.ts): Play, Cancel while the game starts (under it what goes on: Starting until the game-state
// event says it runs, from 10 s with the time and what can hold it, at 60 s it gives up with a toast; Updating while the game's own launcher
// loads an update first, and gachamod presses Start after it), Stop while it runs (with the time; asks the game to close), End task when it
// doesn't respond or stays after Stop (always in the menu beside Play and on a right-click too), and the sheet of lib/needs.ts when the game
// lacks its loader or its folder: Play goes on once it's set up. Ctrl+Enter and the controller's Menu button press `.side .play-btn`, and only
// while it's Play: a key never ends a game.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Button, Menu } from "../../ui/kit";
import { RunLine } from "./RunLine";
import { playFix } from "./playFix";
import { PadHint } from "../../ui/Pad";
import { Popover } from "../../ui/Popover";
import { menuHandler } from "../../ui/ContextMenu";
import { ask, forgetNo, lackOf, saidNo, useSaidNo } from "../../lib/needs";
import { useFitText } from "../../ui/fitText";
import { dismissToast, toast } from "../../ui/toast";
import { app as appApi, errorEnglish, errorText, games, launchConfig, library, settings, xxmi, type ApiError, type GameId, type GameState } from "../../lib/api";
import { allGames, go, patchGame, useGame, useRoute } from "../../lib/store";
import { restartAsAdmin } from "../../lib/elevation";
import { showsPage } from "../../lib/here";
import { HOLD, STUCK_MS } from "../../lib/activity";
import { shuffleBeforePlay } from "../library/shuffle";
import { openProblems } from "../library/problemsPlace";
import { gameName, loadsItself, needsPakLoader } from "../../lib/games";
import { runsHere } from "../../lib/platform";
import { askPakLoader } from "../settings/PakLoader";
import { offerSkinKey } from "../settings/SkinKey";
import { runningOf } from "../../lib/running";
import { english, t, tn } from "../../lib/i18n";
import { note as noteUsage } from "../../lib/telemetry";
import { ICON, doingOf, pressCounts, sinceWhen, wordOf, type Doing, type Since } from "./playState";
import "./home.css";

// shared by every Play button, so the sidebar's and Home's agree
const starting = new Map<string, number>();
const startedAt = new Map<string, number>();
/** Starts that go through the game's own launcher, where gachamod presses the button, and how far an update there is (0 to 1; -1: not known). */
const inLauncher = new Map<string, number | null>();
/** Starts the player cancelled, by their stamp. */
const cancelled = new Set<number>();
/** The backend's part of each start that is still at it. */
const going = new Map<string, Promise<unknown>>();
/** Games being stopped now. */
const stopping = new Set<string>();
/** Games that were asked to close and stayed, and the timer that ends that. */
const stays = new Map<string, number>();
/** Games that start again as soon as they are closed, until when, and how. */
const thenPlay = new Map<string, { until: number; vanilla: boolean }>();
/** What the backend said about a start: something to do for the player goes under the button until the game runs, and what gachamod changed for
 *  it waits until then, so nothing pops up between Play and the game. */
const notes = new Map<string, { text: string; news: boolean }>();
export const noteOf = (id: string) => { const n = notes.get(id); return n && !n.news ? n.text : null; };
const isNews = (en: string) => /FPS limit was |now starts .+ through Steam|^Steam restarted first/.test(en);
const subs = new Set<() => void>();
let version = 0;
const changed = () => { version++; subs.forEach((f) => f()); };
/** Starting gives up after this long without the game running. */
const GIVE_UP_MS = 60_000;
/** XXMI Launcher closes by itself once the game runs. Closed for this long without one, none is coming. */
const XXMI_GONE_MS = 8_000;
let listening = false;
/** What the game and its own launcher do, for every Play button at once. */
function followLauncher() {
  if (listening) return;
  listening = true;
  void games.onState((p) => {
    const said = notes.get(p.game);
    if (p.running) { if (notes.delete(p.game)) changed(); if (said?.news) toast(said.text, "info"); return; }
    // (while Stop or End task is still at it, `ending` goes on)
    if (!stopping.has(p.game)) goOn(p.game);
  });
  void games.onLauncher(({ game, step, percent }) => {
    // Cancel cleared up already, and Play may be under way again
    if (step === "stopped") return;
    const g = allGames().find((x) => x.id === game), name = g ? gameName(g) : game;
    if (step === "opened") inLauncher.set(game, null);
    else if (step === "updating") inLauncher.set(game, percent === null ? -1 : percent / 100);
    else {
      inLauncher.delete(game);
      if (step !== "started") starting.delete(game);
      if (step === "needs-you") toast(t("{game}'s launcher needs you. gachamod goes on once you've answered it", { game: name }), true);
      if (step === "closed") toast(t("{game}'s launcher closed before the game started", { game: name }), true, g && { label: t("Try again"), run: () => void play(g) });
    }
    changed();
  });
}
const useLaunchState = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => version);

/** What the button is for this game now. */
export const doingNow = (g: GameState): Doing => doingOf({ running: g.running, hung: !!g.hung, launching: starting.has(g.id), stopping: stopping.has(g.id), stays: stays.has(g.id) });
/** Do what the button or menu entry said: `shown` is what it was as it was drawn. Nothing when the game has moved on since. */
export function press(game: GameState, shown: Doing): void {
  const g = allGames().find((x) => x.id === game.id) ?? game;
  if (doingNow(g) !== shown) return;
  if (shown === "play") void play(g); else if (shown === "launching") void cancelStart(g); else if (shown === "running") void stopGame(g); else if (shown === "hung") void endTask(g);
}

/** Folders are in place to start this game. */
export const canPlay = (g: GameState) => g.viaXxmi || !!g.gameDir;

/** "1:05:09" or "12:34". */
function elapsed(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(sec)}` : `${m}:${two(sec)}`;
}

let asking = false;
/** A mod with .pak files is on. One that only brings a program has a loader of its own (library/CodeAsk.tsx). */
export const hasPaks = (game: GameId) => library.list(game).then((l) => l.some((m) => m.enabled && !m.codeOnly), () => true);

/** Start a game (with or without mods). Errors become toasts; the button shows Starting until it runs. A game
 *  that only reads its mods when it starts offers F7 in the running game once (settings/SkinKey.tsx), and one that needs a loader for
 *  its mods and has none asks to set one up, once (settings/PakLoader.tsx).
 *  `needsYou` runs before anything the player has to see: that question, an error, a game that didn't start
 *  (quickstart shows its hidden window then). `asked`: both questions were answered already (src/cli/games.ts). Resolves with what the
 *  backend said about the start. */
export async function play(game: GameState, vanilla = false, needsYou?: () => void, asked = false): Promise<string | void> {
  if (starting.has(game.id) || stopping.has(game.id) || game.running || asking) return;
  if (!vanilla && !asked && lackOf(game)) {
    // "Play without mods" stays the answer until mods are set up for the game
    if (canPlay(game) && saidNo(game.id, "play")) vanilla = true;
    else {
      needsYou?.();
      ask({ game: game.id, place: "play", then: (g) => void play(g), without: canPlay(game) ? () => void play(game, true) : undefined });
      return;
    }
  }
  if (!vanilla && !asked) {
    asking = true;
    try { if (!(await offerSkinKey(game, needsYou))) return; } finally { asking = false; }
  }
  // what switches skins there loads the mods too
  const loaderSeen = (allGames().find((g) => g.id === game.id) ?? game).loaderSeen;
  if (!vanilla && !asked && needsPakLoader(game) && !loaderSeen && game.enabledCount > 0 && runsHere("set-pak-loader")) {
    asking = true;
    try {
      if (await hasPaks(game.id)) {
        needsYou?.();
        const a = await askPakLoader(game, true);
        if (!a) return;
        vanilla = a === "without";
      }
    } finally { asking = false; }
  }
  followLauncher();
  const stamp = Date.now();
  starting.set(game.id, stamp);
  notes.delete(game.id);
  changed();
  // still Starting a minute after the launch went out (this same press): stop waiting and say so, once for every
  // Play button. A Steam copy can spend a while inside games.launch first, so the minute starts after it
  const stop = () => {
    // the launcher says itself how it ends
    if (starting.get(game.id) !== stamp || inLauncher.has(game.id)) return;
    starting.delete(game.id);
    notes.delete(game.id);
    changed();
    void gaveUp(game, vanilla, needsYou);
  };
  // the game's own launcher opened: the player presses Start in there whenever they like, maybe after an update
  const giveUp = (byHand: boolean) => {
    window.setTimeout(byHand ? () => { if (starting.get(game.id) === stamp) { starting.delete(game.id); changed(); } } : stop, GIVE_UP_MS);
    if (byHand) { const said = notes.get(game.id); window.setTimeout(() => { if (notes.get(game.id) === said && notes.delete(game.id)) changed(); }, 5 * GIVE_UP_MS); }
    if (game.viaXxmi && !vanilla) void xxmiGone(() => starting.get(game.id) === stamp).then((gone) => { if (gone) stop(); });
  };
  try {
    if (!vanilla) await shuffleBeforePlay(game.id);
    if (cancelled.has(stamp)) return;
    const launch = games.launch(game.id, vanilla);
    going.set(game.id, launch.catch(() => {}));
    const note = await launch;
    if (cancelled.has(stamp)) return;
    noteUsage("game launched", { game: game.id, mode: vanilla ? "vanilla" : "modded" });
    const news = isNews(english(note ?? "")), up = allGames().some((g) => g.id === game.id && g.running);
    if (note && !up) { notes.set(game.id, { text: note, news }); changed(); } else if (note && news) toast(note, "info");
    giveUp(/launcher\. Press Start there/.test(english(note ?? "")));
    const close = await settings.get(`${game.id}.closeOnLaunch`).catch(() => null);
    // to the background, or quit when the player chose that (Keep running in the background)
    if (close === "1") window.setTimeout(() => { if (!cancelled.has(stamp)) appApi.close(true).catch(() => {}); }, 1500);
    return note ?? undefined;
  } catch (e) {
    if (cancelled.has(stamp)) return;
    starting.delete(game.id);
    changed();
    needsYou?.();
    const again = () => { const g = allGames().find((x) => x.id === game.id); if (g) void play(g, vanilla); };
    toast(errorText(e), true, playFix(game, errorEnglish(e), (e as Partial<ApiError> | null)?.detail, again, () => restart(game.id, vanilla)));
  }
}

/** Whether XXMI Launcher opened and closed again without the game, watched for as long as `waiting` says. */
async function xxmiGone(waiting: () => boolean): Promise<boolean> {
  let seen = false, closed = 0;
  while (waiting()) {
    await new Promise((r) => window.setTimeout(r, 1500));
    const open = (await xxmi.status().catch(() => null))?.running;
    if (open) { seen = true; closed = 0; } else if (open === false && seen) {
      closed ||= Date.now();
      if (Date.now() - closed >= XXMI_GONE_MS) return waiting();
    }
  }
  return false;
}

/** The game still isn't running a minute after Play: say so in one line, with what can hold it behind the toast's
 *  expand. A start through XXMI Launcher says whether XXMI Launcher is still open (maybe asking something) or closed. */
async function gaveUp(game: GameState, vanilla: boolean, needsYou?: () => void) {
  const again = { label: t("Try again"), run: () => { const g = allGames().find((x) => x.id === game.id); if (g) void play(g, vanilla); } };
  const cfg = game.xxmi && !vanilla ? await launchConfig.get(game.id).catch(() => null) : null;
  const viaXxmi = !!cfg?.xxmiAvailable && cfg.via === "xxmi";
  const open = viaXxmi ? (await xxmi.status().catch(() => null))?.running : undefined;
  const name = gameName(game);
  const text = open === true ? t("{game} didn't start. XXMI Launcher is still open and may be waiting for an answer", { game: name })
    : open === false ? t("{game} didn't start, and XXMI Launcher has closed", { game: name })
    : t("{game} didn't start. A launcher may be waiting for an answer", { game: name });
  const detail = open === false ? t("XXMI Launcher closes when it can't start the game. If trying again doesn't help, open XXMI Launcher and press Start there. That window says why.") : t("Nothing ran the game within a minute of pressing Play. A window waiting for an answer (an update, a login, an error) can hold it, so check the taskbar for one.");
  const launcher = { label: t("Open XXMI Launcher"), run: () => { xxmi.open().catch((e) => toast(errorText(e), true)); } };
  needsYou?.();
  toast(text, true, open ? launcher : again, open ? again : viaXxmi ? launcher : undefined, { detail });
}

/** The one way through Stop, End task and Cancel: one at a time for a game, `Stopping` meanwhile, and why it didn't work. `job` says whether
 *  the game is closed. False when it didn't work, so a message with this button stays. */
async function ending(game: GameState, job: () => Promise<boolean>): Promise<void | false> {
  if (stopping.has(game.id)) return false;
  stopping.add(game.id);
  changed();
  let closed = false;
  try {
    closed = await job();
    if (!closed) return;
    startedAt.delete(game.id);
    left(game.id);
    patchGame(game.id, { running: false, hung: false, now: null });
    hungGone(game.id);
  } catch (e) {
    const en = english(errorText(e));
    toast(errorText(e), true, /Restart gachamod as administrator/.test(en) ? { label: t("Restart as administrator"), run: restartAsAdmin } : undefined);
    return false;
  } finally { stopping.delete(game.id); changed(); if (closed) goOn(game.id); }
}
/** The game is closed: start it again where that was asked for. */
function goOn(id: string) {
  const g = allGames().find((x) => x.id === id), next = thenPlay.get(id);
  thenPlay.delete(id);
  if (g && next && next.until > Date.now()) void play({ ...g, running: false }, next.vanilla);
}

/** It isn't asked to close any more. */
function left(id: string) { window.clearTimeout(stays.get(id)); stays.delete(id); }
/** End task stays this long after a Stop that didn't close the game. After that the player answered its question with No, and plays on. */
const STAYS_MS = 60_000;
/** Ask the game to close, as the X of its window does. */
const stopGame = (game: GameState) => ending(game, async () => {
  if (await games.close(game.id)) return true;
  left(game.id);
  stays.set(game.id, window.setTimeout(() => { stays.delete(game.id); changed(); }, STAYS_MS));
  return false;
});
/** Close a running game from a message: the way Stop does, or at once when it hangs. */
export const closeGame = (game: GameState) => { const now = doingNow(game); if (now === "running" || now === "hung") press(game, now); };
/** Close the game the way Stop does, then start it. One that asks the player something first starts once it has closed. */
async function restart(id: GameId, vanilla = false) {
  const g = allGames().find((x) => x.id === id);
  if (!g) return;
  followLauncher();
  thenPlay.set(id, { until: Date.now() + STAYS_MS, vanilla });
  if (await stopGame(g) === false) thenPlay.delete(id);
}
/** "Restart with mods", for a game that runs without them. */
export const restartWithMods = (id: GameId) => restart(id);
/** End the game at once. */
const endTask = (game: GameState) => ending(game, async () => { await games.stop(game.id); return true; });
/** Give the start up: nothing of gachamod's starts the game after this, and a game it brought up already is closed. */
function cancelStart(game: GameState) {
  const stamp = starting.get(game.id);
  if (stamp === undefined || stopping.has(game.id)) return;
  cancelled.add(stamp);
  starting.delete(game.id);
  notes.delete(game.id);
  inLauncher.delete(game.id);
  return ending(game, async () => {
    await Promise.all([games.cancel(game.id), going.get(game.id)]);
    // the press on Play is over with this, and its ring shows no tick while the button says something else
    await new Promise((r) => window.setTimeout(r, 150));
    return false;
  });
}

/** The message that a game hangs, by game: gone when it isn't so any more. */
const hungToast = new Map<string, number>();
export function hungGone(id: string) { const n = hungToast.get(id); if (n) dismissToast(n); hungToast.delete(id); }

/** Its window doesn't answer, or a crash at the start left the game's process behind, and then everything says the game runs. */
export function sayHung(id: string) {
  const g = allGames().find((x) => x.id === id);
  if (g) hungToast.set(id, toast(t("{game} isn't responding. End it, then press Play again", { game: gameName(g) }), true, { label: t("End task"), run: () => endTask(g) }, undefined, { keep: true, onEnd: () => hungToast.delete(id) }));
}

export function PlayButton({ big = false }: { big?: boolean }) {
  const game = useGame(), { view } = useRoute();
  useLaunchState();
  const [, tick] = useState(0);
  const [menu, setMenu] = useState(false);
  const since = useRef<Since | null>(null);
  const more = useRef<HTMLSpanElement>(null);
  const root = useRef<HTMLDivElement>(null);
  useFitText(root, ".play-btn > .btn-t");
  const id = game?.id;
  const isRunning = !!game?.running;
  const noMods = useSaidNo(id ?? "", "play");

  // running: note when it started; stopped: forget it
  useEffect(() => {
    if (!id) return;
    if (isRunning) {
      if (!startedAt.has(id)) startedAt.set(id, Date.now());
      if (starting.delete(id)) changed();
    } else if (startedAt.delete(id)) changed();
  }, [id, isRunning]);

  // the game-state event also clears Starting for games that aren't current
  useEffect(() => {
    let live = true;
    const off = games.onState((p) => {
      if (!live) return;
      if (p.running) { starting.delete(p.game); startedAt.set(p.game, Date.now()); } else { startedAt.delete(p.game); left(p.game); }
      changed();
    });
    return () => { live = false; off.then((f) => f()).catch(() => {}); };
  }, []);

  const startTime = id ? starting.get(id) : undefined;
  // tick each second while starting or running (play() gives up on Starting after a minute)
  useEffect(() => {
    if (!id || (!isRunning && startTime === undefined)) return;
    // not while the window is hidden: a game can run for hours with gachamod in the tray
    const timer = window.setInterval(() => { if (!document.hidden) tick((n) => n + 1); }, 1000);
    return () => window.clearInterval(timer);
  }, [id, isRunning, startTime]);

  if (!game) return null;
  const cls = `play${big ? " play-big" : ""}`;

  const doing = doingNow(game), isStarting = doing === "launching", hangs = doing === "hung";
  // the player said no to setting mods up once, so Play starts without them
  const bare = doing === "play" && noMods && canPlay(game) && !!lackOf(game);
  // Home shows "Set up" big for a game without mods that isn't set up: that is the thing to press there, so Play steps back
  const lack = lackOf(game), quiet = doing === "play" && view === "home" && !game.modCount && !!lack && lack !== "gone";
  since.current = sinceWhen(since.current, game.id, doing, Date.now());
  const ranMs = isRunning ? Date.now() - (startedAt.get(game.id) ?? Date.now()) : 0;
  // Starting for 10 s or more: say what can hold it
  const update = isStarting ? inLauncher.get(game.id) ?? null : null;
  const waitMs = isStarting && update === null ? Date.now() - (startTime ?? Date.now()) : 0;
  const slow = waitMs >= STUCK_MS;
  const name = gameName(game);
  // what goes on, under the word for what a press does. The sidebar's button is too narrow for more than the time
  const goesOn = update !== null ? t("Updating") : isStarting ? (slow ? `${t("Starting")} ${elapsed(waitMs)}` : t("Starting")) : doing === "running" || hangs ? (big ? t("Running {time}", { time: elapsed(ranMs) }) : elapsed(ranMs)) : null;
  const under = goesOn ?? (bare ? t("without mods") : null);
  const label = under ? <span className="play-run"><b>{wordOf(doing)}</b><span>{under}</span></span> : wordOf(doing);
  const setUp = () => { forgetNo(game.id, "play"); ask({ game: game.id, place: "play", then: (g) => void play(g) }); };
  const without = isRunning ? runningOf(game)?.without ?? null : null;
  const tip = hangs ? (game.hung ? t("{game} isn't responding. This ends it at once", { game: name }) : t("{game} is still open and may be asking you something. This ends it at once", { game: name })) : isRunning && ranMs >= 4 * 3600_000 ? tn(Math.floor(ranMs / 3600_000), "Running for {n} hour. Maybe drink some water", "Running for {n} hours. Maybe drink some water")
    : isRunning ? (without ? t("{game} is running without mods ({time})", { game: name, time: elapsed(ranMs) }) : t("{game} is running ({time})", { game: name, time: elapsed(ranMs) }))
    : update !== null ? t("{game} is updating first and starts by itself after that", { game: name })
    // Home's big button shows HOLD.game under it, so the tip doesn't repeat it
    : isStarting && (big || !slow) ? t("Starting {game} ({time})", { game: name, time: elapsed(waitMs) })
    : slow ? t("Starting {game} ({time}). {hold}", { game: name, time: elapsed(waitMs), hold: HOLD.game })
    : bare ? t("Start {game} without mods (Ctrl+Enter)", { game: name })
    : game.viaXxmi ? t("Start {game} with mods through XXMI (Ctrl+Enter)", { game: name }) : loadsItself(game) ? t("Start {game} with the mods that are on (Ctrl+Enter)", { game: name }) : t("Start {game} (Ctrl+Enter)", { game: name });
  // the same entries for the More button and a right-click on Play
  const startItems = (close: () => void) => [
    ...(lackOf(game) ? [{ label: t("Set up mods"), icon: "zap" as const, onClick: () => { close(); setUp(); } }] : []),
    ...(without && without !== "old" ? [{ label: t("Restart with mods"), icon: "refresh" as const, onClick: () => { close(); void restartWithMods(game.id); } }] : []),
    { label: t("Play without mods"), icon: "play" as const, disabled: doing !== "play", hint: t("Starts the game with no mods"),
      onClick: () => { close(); void play(game, true); } },
    { label: t("End task"), icon: "stop" as const, danger: true, disabled: doing === "stopping" || !(isRunning || isStarting), hint: isRunning || isStarting ? t("Closes {game} at once", { game: name }) : t("{game} isn't running", { game: name }),
      onClick: () => { close(); void (starting.has(game.id) ? cancelStart(game) : endTask(game)); } },
    ...(game.xxmi ? [{ label: t("Open XXMI Launcher"), icon: "external" as const, onClick: () => {
      close(); xxmi.open().catch((e) => toast(errorText(e), true));
    } }] : []),
    // on Settings' Launch page already: what else can keep mods from showing, Mods' Problems tab
    showsPage("settings", "launch")
      ? { label: t("View problems"), icon: "warn" as const, hint: t("Broken mods, conflicts, and key clashes in Mods › Problems"), onClick: () => { close(); openProblems(); } }
      : { label: t("Launch options"), icon: "play" as const, onClick: () => { close(); go({ view: "settings", section: "launch" }); } },
  ];

  const parts = <>
    <div ref={root} className={`${cls}${isRunning ? " running" : ""}${isStarting || (doing === "stopping" && !isRunning) ? " starting" : ""}${bare ? " bare" : ""}`} style={big && slow ? { flexWrap: "wrap" } : undefined}
      onContextMenu={menuHandler(() => startItems(() => {}).map(({ hint, ...it }) => ({ ...it, title: hint })))}>
      <Button className={`play-btn${doing === "running" ? " is-on" : ""}`} variant={quiet ? "secondary" : "primary"} size="lg" icon={ICON[doing]} busy={doing === "stopping"} works={isStarting} progress={update !== null && update >= 0 ? update : undefined}
        data-doing={doing} title={tip} onKeyDown={(e) => { if (e.repeat) e.preventDefault(); }} onClick={() => { if (pressCounts(since.current, Date.now())) press(game, doing); }}>{label}</Button>
      {!big && doing === "play" && <PadHint keys={[["menu"]]} />}
      <span ref={more} className="play-more-w">
        {/* three lines that turn into an arrow while the list is open (shell.css, .play-morph) */}
        <button type="button" className={`ibtn btn-${quiet ? "secondary" : "primary"} btn-lg play-more${menu ? " on" : ""}`} aria-label={t("More ways to start")} title={game.xxmi ? t("More ways to start: without mods, XXMI Launcher, launch options") : t("More ways to start: without mods, launch options")}
          aria-haspopup="menu" aria-expanded={menu} onClick={() => setMenu((m) => !m)}>
          <svg className="i play-morph" viewBox="0 0 24 24" aria-hidden="true"><path d="M4.5 6.5 L19.5 6.5" /><path d="M4.5 12 L19.5 12" /><path d="M4.5 17.5 L19.5 17.5" /></svg>
        </button>
      </span>
      {big && slow && <p className="run-line" role="status" style={{ flexBasis: "100%", maxWidth: "18rem", margin: 0 }}>{HOLD.game}</p>}
      {menu && (
        <Popover anchor={more.current} onClose={() => setMenu(false)} width="15em" label={t("Start options")}>
          <Menu items={startItems(() => setMenu(false))} />
        </Popover>
      )}
    </div>
    <RunLine game={game} running={doing === "running"} note={isRunning ? null : noteOf(game.id)} setUp={bare ? setUp : undefined} />
  </>;
  return big ? <div className="play-w">{parts}</div> : parts;
}
