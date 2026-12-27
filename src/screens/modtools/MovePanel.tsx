// "Mods from other managers", at the top of Settings > Mods: every other mod manager found for the current game, each
// with one button that brings its mods, on/off state, presets and details into gachamod. Owner: MODTOOLS area.
// IMM and No Reload Mod Manager rewrite or hide mods, so taking over moves them (after a question). The rest keep
// mods gachamod can already see, or a folder outside Mods: those are copied in by default (one click, Undo in the
// toast and in the Undo history, Ctrl+Z), and moving instead is an option, also one click with Undo. While the game
// or that manager is open the buttons are off, with a tip saying what to close (the move would refuse anyway).
import { useEffect, useRef, useState } from "react";
import { dialogs, errorKind, errorText, imm, migrate, nrmm, shell, type ImmInfo, type MigrateMode, type NrmmInfo, type OtherManager } from "../../lib/api";
import { allGames, emitApp, useGame } from "../../lib/store";
import { useProgress } from "../../lib/progress";
import { record, toastUndo, type Entry } from "../../lib/history";
import { gameShort } from "../../lib/games";
import { notesText, oxford } from "../../lib/notes";
import { bringInAll, bringInChanged, findAll, foundNames, foundText, offerDownloads, onBringInChanged, recordBringIn, resultText, type Found } from "../../lib/bringIn";
import { importFrom, leftText, openHere, settingsDone, settingsText, undoImport } from "../../lib/bringSettings";
import { sentences, stops, t, tb, tn } from "../../lib/i18n";
import { Button, Confirm, Panel, formatBytes } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { ArgsTick } from "./ArgsTick";

type Ask = { title: string; body: string; yes: string; run: () => Promise<void> };

const quiet = (e: unknown) => errorKind(e) === "todo";

/** What to call where mods come from: a manager's name, or the game's folder for ones put there by hand. */
const nameOf = (m: OtherManager) => (m.id === "byhand" ? t("the game's folder") : m.name);
/** Nobody's list says these are there, so they stay where they are: copies only. */
const byHand = (m: OtherManager) => m.id === "byhand" || !!m.folder;

export function MovePanel() {
  const g = useGame();
  const game = g?.id ?? null;
  const [immInfo, setImm] = useState<ImmInfo | null>(null);
  const [nrmmInfo, setNrmm] = useState<NrmmInfo | null>(null);
  const [others, setOthers] = useState<OtherManager[] | null>(null);
  // every manager for every game, for the one button that brings them all in
  const [everywhere, setEverywhere] = useState<Found[]>([]);
  const [allStep, setAllStep] = useState<string | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  // the managers whose launch arguments the player ticked, and "all" for the button that brings everything in
  const [ticked, setTicked] = useState<string[]>([]);
  const tick1 = (id: string) => (v: boolean) => setTicked((l) => (v ? [...l, id] : l.filter((x) => x !== id)));
  const [tick, setTick] = useState(0);
  // why a look failed, shown in the panel: a toast would come back every time the window gets focus
  const [failed, setFailed] = useState<string | null>(null);
  // how far each move is, per mod
  const immMoved = useProgress("imm_takeover");
  const nrmmMoved = useProgress("nrmm_takeover");
  const brought = useProgress("migrate_import");
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);

  useEffect(() => {
    if (!game) return;
    let on = true;
    void Promise.allSettled([
      imm.detect().then((i) => { if (on) setImm(i); }),
      nrmm.detect().then((i) => { if (on) setNrmm(i); }),
      migrate.detect(game, picked).then((l) => { if (on) setOthers(l); }),
      findAll(allGames()).then((f) => { if (on) setEverywhere(f); }),
    ]).then((all) => {
      if (!on) return;
      const bad = all.find((r): r is PromiseRejectedResult => r.status === "rejected" && !quiet(r.reason));
      setFailed(bad ? errorText(bad.reason) : null);
    });
    return () => { on = false; };
  }, [game, picked, tick]);

  // an Undo or Redo of a bring-in, and coming back to the window (IMM, NRMM or another manager opening or closing sends
  // no event), look again
  useEffect(() => {
    const back = () => setTick((n) => n + 1);
    window.addEventListener("focus", back);
    const off = onBringInChanged(back);
    return () => { window.removeEventListener("focus", back); off(); };
  }, []);

  if (!g || !game) return null;
  const again = () => { if (live.current) setTick((n) => n + 1); };
  /** `entry`: the step the message offers Undo for. `openMods`: it also has a button that opens the game's Mods folder,
   *  where moved mods went. */
  const done = (notes: string[], fallback: string, entry?: Entry, openMods = false, more = "") => {
    const bad = notes.filter((n) => /couldn't|can't/i.test(n));
    const good = notes.filter((n) => !bad.includes(n));
    const dir = g.modsDir;
    const open = openMods && dir ? { label: t("Open folder"), run: () => { void shell.openPath(dir).catch((e) => toast(errorText(e), true)); } } : undefined;
    const said = good.length ? notesText(good) : fallback;
    const text = more ? sentences([stops([tb(said)], true), more]) : said;
    if (entry) toastUndo(entry, text, open); else toast(text, false, open);
    if (bad.length) toast(notesText(bad), true);
    emitApp({ type: "library-refresh", game });
    again();
  };
  const job = async (key: string, run: () => Promise<void>) => {
    setBusy(key);
    try { await run(); } catch (e) { toast(errorText(e), true); } finally { if (live.current) setBusy(null); }
  };

  const immGame = immInfo?.found ? immInfo.games.find((x) => x.game === game && x.mods > 0) : undefined;
  const nrmmGame = nrmmInfo?.found ? nrmmInfo.games.find((x) => x.game === game && x.mods > 0) : undefined;
  // moving IMM's mods makes its profiles too; once its mods are out of its folders (or IMM put them back itself),
  // its presets come in through migrate like any other manager's
  const immSettings = openHere(others?.find((m) => m.id === "imm")?.settings);
  const list = (others ?? []).filter((m) => !(m.id === "imm" && immGame) && m.inside + m.outside + m.presets + openHere(m.settings).length > 0);
  // what has to close before a move can start, in the order the backend checks
  const gameOpen = g.running ? t("Close the game first") : null;
  const immWait = immInfo?.running ? t("Close Integrated Mod Manager first") : gameOpen;
  const nrmmWait = nrmmInfo?.running ? t("Close No Reload Mod Manager first") : gameOpen;

  const bringIn = (m: OtherManager, mode: MigrateMode) => job(m.id, async () => {
    const options = { mode, picked, args: ticked.includes(m.id) };
    let r = await importFrom(game, m.id, options);
    const fallback = r.profiles.length
      ? tn(r.profiles.length, "Brought in the mods from {name} and made {n} profile from the presets", "Brought in the mods from {name} and made {n} profiles from the presets", { name: nameOf(m) })
      : t("Brought in the mods from {name}", { name: nameOf(m) });
    // recorded for Ctrl+Z and the title bar's list too, so Undo is still there after the message closes
    const entry = record({
      label: t("Brought in the mods from {name}", { name: nameOf(m) }),
      undo: async () => {
        const left = await undoImport(r.undo);
        if (left.length) toast(notesText(left));
        emitApp({ type: "library-refresh", game });
        bringInChanged();
      },
      redo: async () => {
        r = await importFrom(game, m.id, options);
        emitApp({ type: "library-refresh", game });
        bringInChanged();
      },
    }, true);
    done(r.notes, fallback, entry, false, settingsDone(r.settings ?? []));
    offerDownloads(r.downloads);
  });

  /** IMM's mods move first, then what it is set to comes along, which Undo can take back. */
  const moveImm = () => job("imm", async () => {
    const r = await imm.takeover(game);
    let s = immSettings.length ? await importFrom(game, "imm", { mode: "copy" }) : null;
    const entry = s?.settings?.length ? record({
      label: t("Brought in the settings from {name}", { name: t("Integrated Mod Manager") }),
      undo: async () => { if (s) await undoImport(s.undo); bringInChanged(); },
      redo: async () => { s = await importFrom(game, "imm", { mode: "copy" }); bringInChanged(); },
    }, true) : undefined;
    done(r.notes, t("Moved the mods from Integrated Mod Manager"), entry, true, settingsDone(s?.settings ?? []));
  });

  const choose = (file: boolean) => job("pick", async () => {
    const p = file
      ? (await dialogs.pickFiles({ title: t("Choose the other manager's backup file"), extensions: ["json"] }))?.[0] ?? null
      : await dialogs.pickFolder(t("Choose the other manager's folder"));
    if (p) setPicked(p);
  });

  const summary = (m: OtherManager) => {
    const parts: string[] = [];
    if (m.inside) parts.push(tn(m.inside, "{n} mod in Mods", "{n} mods in Mods"));
    if (m.outside) parts.push(tn(m.outside, "{n} mod in a separate folder ({size})", "{n} mods in a separate folder ({size})", { size: formatBytes(m.outsideBytes) }));
    if (m.presets) parts.push(tn(m.presets, "{n} preset", "{n} presets"));
    return parts.join(", ");
  };
  /** What comes along besides, and what stays behind: a line of its own under the counts. */
  const besides = (m: OtherManager) => sentences([settingsText(openHere(m.settings)), leftText(m.left)].filter(Boolean));

  const empty = !immGame && !nrmmGame && list.length === 0;
  // worth one button when there is more than one manager, or managers for another game too
  const ready = everywhere.filter((f) => !f.running);
  const offerAll = ready.length > 1 || ready.some((f) => f.game !== game);

  const bringAll = () => job("all", async () => {
    setAllStep(t("Bringing in mods"));
    try {
      const args = ticked.includes("all");
      const r = await bringInAll(ready, (what) => { if (live.current) setAllStep(t("Bringing in {what}", { what })); }, args);
      for (const g of r.games) emitApp({ type: "library-refresh", game: g });
      const entry = recordBringIn(r, ready, args);
      const head = resultText(r) ?? (r.problems.length ? t("Nothing came in.") : t("Everything was already here."));
      if (entry) toastUndo(entry, head); else toast(head);
      if (r.problems.length) toast(notesText(r.problems), true);
      if (r.open.length) toast(tn(r.open.length, "{managers} was open, so nothing came from it. Close it, then bring the mods in here.", "{managers} were open, so nothing came from them. Close them, then bring the mods in here.", { managers: oxford(r.open) }), true);
      offerDownloads(r.downloads);
      again();
    } finally { if (live.current) setAllStep(null); }
  });

  return (
    <Panel id="others" title={t("Mods from other managers")} icon="swap" className="tp tp-imm">
      {failed ? (
        <p className="hint tp-error row">
          <span className="grow">{t("Couldn't look for other mod managers: {error}", { error: failed })}</span>
          <Button size="sm" variant="ghost" icon="refresh" onClick={again}>{t("Try again")}</Button>
        </p>
      ) : others === null && immInfo === null
        ? <p className="hint">{t("Looking for other mod managers")}</p>
        : empty && <p className="hint">{t("No other mod manager has {game} mods on this PC.", { game: gameShort(g) })}</p>}
      <ul className="tp-list tp-imm-list">
        {offerAll && (
          <li className="tp-imm-game row tp-imm-all">
            <span className="tp-imm-name grow">
              <strong>{t("Every manager and game at once")}</strong>
              <span className="hint"> {allStep ?? foundText(ready)}</span>
              <ArgsTick found={ready} on={ticked.includes("all")} onChange={tick1("all")} disabled={!!busy} />
            </span>
            <Button icon="swap" variant="primary" busy={busy === "all"} disabled={!!busy || !!gameOpen} onClick={() => {
              const moving = foundNames(ready.filter((f) => f.kind !== "other"));
              if (!moving.length) { void bringAll(); return; }
              setAsk({
                title: t("Bring in everything?"),
                body: t("Mods from {managers} move into the Mods folder, so those managers won't list them any more, and Undo can't move them back. Nothing is deleted. Every other manager's mods are copied.", { managers: oxford(moving) }),
                yes: t("Bring them in"),
                run: bringAll,
              });
            }}
              title={gameOpen ?? t("Brings in every manager below for every game, one after another. Undo takes the copies and profiles back")}>{t("Bring in everything")}</Button>
          </li>
        )}
        {immGame && (
          <li className="tp-imm-game row">
            <span className="tp-imm-name grow">
              <strong>{t("Integrated Mod Manager")}</strong>
              <span className="hint"> {immGame.withSource
                ? tn(immGame.mods, "{n} mod, {on} on, {linked} linked to GameBanana", "{n} mods, {on} on, {linked} linked to GameBanana", { on: immGame.enabled, linked: immGame.withSource })
                : tn(immGame.mods, "{n} mod, {on} on", "{n} mods, {on} on", { on: immGame.enabled })}</span>
              {immSettings.length > 0 && <span className="hint tp-imm-more">{settingsText(immSettings)}</span>}
            </span>
            <Button icon="swap" busy={busy === "imm"} progress={immMoved} disabled={!!immWait} onClick={() => setAsk({
              title: tn(immGame.mods, "Move {n} mod from IMM?", "Move {n} mods from IMM?"),
              body: t("The mods move out of IMM's folders into the Mods folder, so IMM won't list them any more. Nothing is deleted."),
              yes: t("Move them"),
              run: moveImm,
            })} title={immWait ?? t("Move them into the normal Mods folder, keeping their options and GameBanana links")}>{t("Move mods")}</Button>
          </li>
        )}
        {nrmmGame && (
          <li className="tp-imm-game row">
            <span className="tp-imm-name grow">
              <strong>{t("No Reload Mod Manager")}</strong>
              <span className="hint"> {tn(nrmmGame.mods, "{n} mod in {groups} groups", "{n} mods in {groups} groups", { groups: nrmmGame.groups })}</span>
            </span>
            <Button icon="swap" busy={busy === "nrmm"} progress={nrmmMoved} disabled={!!nrmmWait} onClick={() => setAsk({
              title: tn(nrmmGame.mods, "Move {n} mod from No Reload Mod Manager?", "Move {n} mods from No Reload Mod Manager?"),
              body: t("Each mod gets a separate ini again and moves to Mods/Character/Mod name. The mod showing in each group stays on. NRMM's files go to gachamod's trash."),
              yes: t("Move them"),
              run: () => job("nrmm", async () => { const r = await nrmm.takeover(game); done(r.notes, t("Moved the mods from No Reload Mod Manager"), undefined, true); }),
            })} title={nrmmWait ?? t("Key changes made in No Reload Mod Manager carry over")}>{t("Move mods")}</Button>
          </li>
        )}
        {list.map((m) => (
          <li key={m.id} className="tp-imm-game row">
            <span className="tp-imm-name grow" title={m.place}>
              <strong>{m.id === "byhand" ? nameOf(m).replace(/^./, (c) => c.toUpperCase()) : m.folder ? t("Mods in {folder}", { folder: m.name }) : m.name}</strong>
              <span className="hint"> {summary(m)}</span>
              {m.notes.length > 0 && <span className="hint tp-imm-note"> {tb(notesText(m.notes))}</span>}
              {besides(m) && <span className="hint tp-imm-more">{besides(m)}</span>}
              <ArgsTick found={[{ game, args: m.args }]} on={ticked.includes(m.id)} onChange={tick1(m.id)} disabled={!!busy || m.running} />
            </span>
            {m.running
              ? <Button icon="refresh" onClick={again} title={t("{name} is open. Close it, then check again", { name: nameOf(m) })}>{t("Check again")}</Button>
              : <>
                <Button icon="swap" busy={busy === m.id} progress={brought} disabled={!!gameOpen} onClick={() => void bringIn(m, "copy")}
                  title={gameOpen ?? (m.folder ? t("Copies the mods into Mods. The folder stays as it is. Undo with Ctrl+Z") : m.outside && m.id !== "byhand" ? t("Copies the mods into Mods, so {name} keeps working. Presets become profiles. Undo with Ctrl+Z", { name: nameOf(m) }) : t("Brings in each mod's on or off state, options, link, and picture. Presets become profiles. Undo with Ctrl+Z"))}>{t("Bring in")}</Button>
                {m.outside > 0 && !byHand(m) && (
                  <Button variant="ghost" size="sm" disabled={busy === m.id || !!gameOpen} onClick={() => void bringIn(m, "move")}
                    title={gameOpen ?? t("Moves the mods instead of copying them, which saves {size}. {name} won't list them any more. Undo with Ctrl+Z", { name: nameOf(m), size: formatBytes(m.outsideBytes) })}>{t("Move instead")}</Button>
                )}
              </>}
          </li>
        ))}
      </ul>
      <div className="row tp-imm-pick">
        <span className="hint grow">{picked ? t("Also looking in {path}", { path: picked }) : null}</span>
        <Button variant="ghost" size="sm" icon="folder" disabled={busy === "pick"} onClick={() => void choose(false)}
          title={t("SkinSelectImpact's folder, or any manager gachamod didn't find by itself")}>{t("Choose a folder")}</Button>
        <Button variant="ghost" size="sm" icon="file" disabled={busy === "pick"} onClick={() => void choose(true)}
          title={t("The file Fairy's Secret Folder writes in Settings, Backup")}>{t("Choose a backup file")}</Button>
      </div>
      {ask && (
        <Confirm title={ask.title} yes={ask.yes} onClose={() => setAsk(null)} onYes={() => { const a = ask; setAsk(null); void a.run(); }}>
          <p>{ask.body}</p>
        </Confirm>
      )}
    </Panel>
  );
}
