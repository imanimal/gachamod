// "A mod doesn't show in the game": asks which mod, then says what gachamod knows that keeps it from showing, each with the button
// that solves it (whyNotShowing.ts). What is fine isn't said. The ? menu, the search and an empty Problems open it. Owner: SHELL area.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { xxmi, type GameState, type ModEntry } from "../lib/api";
import { useAdult } from "../lib/adult";
import { opened } from "../lib/clickWait";
import { openFeedback } from "../lib/feedback";
import { useHealthError, useHealthRows } from "../lib/fixes";
import { useHolds } from "../lib/holds";
import { t, tx } from "../lib/i18n";
import { lackOf } from "../lib/needs";
import { useReloadWaiting } from "../lib/reload";
import { useGame } from "../lib/store";
import { Icon } from "../ui/Icon";
import { Button, Dialog, SearchField, Waiting } from "../ui/kit";
import { buildCards } from "../screens/fixes/cards";
import { conflictList } from "../screens/fixes/data";
import { NO_FILTER } from "../screens/fixes/filter";
import { press } from "../screens/home/PlayButton";
import { useLive } from "../screens/ingame/data";
import { onScreenNames } from "../screens/ingame/overlayWho";
import { useMods, searchWords, modMatches } from "../screens/library/data";
import { askLib } from "../screens/library/LibDialogs";
import { Preview, pictureOf } from "../screens/library/Preview";
import { loadLint, useLint, useLintError } from "../screens/modtools/problems";
import { allFine, answers, OF_THE_GAME, OF_THE_MOD, toPick, type Answer, type Facts, type ModFacts } from "./whyNotShowing";
import { closeNotShowing, useNotShowing } from "./state";
import "../screens/library/submod.css";
import "./notShowing.css";

/** Rows in the list: the search finds the rest. */
const ROWS = 40;

export function NotShowing() {
  const open = useNotShowing(), game = useGame();
  return open && game ? <Ask key={game.id} game={game} first={open.mod} /> : null;
}

function Ask({ game, first }: { game: GameState; first: string | null }) {
  const { mods, loaded } = useMods(game.id);
  const [id, setId] = useState(first);
  const [query, setQuery] = useState("");
  const adult = useAdult(), live = useLive(game.id), waits = useReloadWaiting().some((g) => g.id === game.id);
  const [xxmiFolder, setXxmiFolder] = useState<string | null>(null);
  useEffect(() => {
    if (game.xxmi && !game.viaXxmi) void xxmi.status().then((s) => setXxmiFolder(s.importers.find((i) => i.game === game.id)?.importerDir ?? null)).catch(() => {});
  }, [game.id, game.xxmi, game.viaXxmi]);
  const facts: Facts = { game, mods, xxmiFolder, waits, onScreen: game.running && live?.onScreenSure ? onScreenNames(live).here : null };
  const ofGame = loaded ? answers(OF_THE_GAME, facts) : [];
  // the only mod there is needs no question
  const mod = mods.find((m) => m.id === id) ?? (mods.length === 1 ? mods[0] : undefined);
  const found = useMemo(() => {
    const words = searchWords(query);
    return toPick(mods).filter((m) => modMatches(m, words));
  }, [mods, query]);
  const list = found.slice(0, ROWS);
  const box = useRef<HTMLDivElement>(null);
  const row = (m: ModEntry) => <>
    <Preview className="submod-img" {...pictureOf(m, adult)} icon="mods" />
    <span className="submod-t"><span className="submod-name">{m.name}</span>
      <span className="submod-sub hint">{m.character ?? t("No character")}{" · "}{m.enabled ? t("On") : t("Off")}</span></span>
  </>;
  return (
    <Dialog icon="hide" title={t("A mod doesn't show in the game")} className="submod-dialog not-showing" onClose={closeNotShowing} footer={<>
      {mod && mods.length > 1 && !lackOf(game) && <Button variant="ghost" icon="left" onClick={() => { setId(null); setQuery(""); }}>{t("Another mod")}</Button>}
      <span className="grow" />
      <Button variant="ghost" icon="flag" onClick={() => { closeNotShowing(); openFeedback({ kind: "problem", text: mod ? `${t("{mod} doesn't show in the game.", { mod: mod.name })}\n\n` : "" }); }}>{t("Report it")}</Button>
    </>}>
      {ofGame.map((a) => <Said key={a.say} a={a} />)}
      {!loaded ? <Waiting what={t("Reading your mods")} /> : !mods.length || lackOf(game) ? null : mod ? <>
        <div className="submod-row is-first">{row(mod)}</div>
        <Why key={mod.id} facts={{ ...facts, mod }} quiet={ofGame.length > 0}>
          {mod.character && <p className="hint">{tx("{mod} is filed under {character}. {link}", { mod: mod.name, character: mod.character,
            link: <button type="button" className="qlink" onClick={() => askLib({ kind: "character", game: game.id, mods: [mod] })}>{t("Change it")}</button> })}</p>}
        </Why>
      </> : <>
        <h3 className="sub-h">{t("Which mod doesn't show?")}</h3>
        <SearchField value={query} onChange={setQuery} autoFocus placeholder={t("Search mods")} onEnter={() => { if (list[0]) setId(list[0].id); }}
          onDown={() => box.current?.querySelector<HTMLElement>(".submod-row")?.focus()} />
        <div ref={box} className="submod-list" role="listbox" aria-label={t("Mods")} onKeyDown={(e) => {
          const step = e.key === "ArrowDown" ? "nextElementSibling" : e.key === "ArrowUp" ? "previousElementSibling" : null;
          if (step) { e.preventDefault(); (document.activeElement?.[step] as HTMLElement | null)?.focus(); }
        }}>
          {list.length ? list.map((m) => <button key={m.id} type="button" role="option" aria-selected={false} className="submod-row" onClick={() => setId(m.id)}>{row(m)}</button>)
            : <p className="hint">{t("No mod matches \"{query}\"", { query })}</p>}
          {found.length > ROWS && <p className="hint">{t("and {n} more", { n: found.length - ROWS })}</p>}
        </div>
      </>}
    </Dialog>
  );
}

/** What is known about the one picked, once its files and the game updates were checked. `quiet`: the game itself is the reason.
 *  `children`: what only the player can tell, when nothing else is wrong. */
function Why({ facts, quiet, children }: { facts: Omit<ModFacts, "cards" | "aside">; quiet: boolean; children: ReactNode }) {
  const { game, mod, mods } = facts;
  const lint = useLint(game.id), health = useHealthRows(game.id), conflicts = conflictList.use(game.id), holds = useHolds(game.id);
  const lintError = useLintError(game.id), healthError = useHealthError(game.id);
  // the window says that it checks
  useLayoutEffect(() => { opened(); }, []);
  useEffect(() => { void loadLint(game.id); }, [game.id]);
  const cards = useMemo(() => {
    if ((!lint && !lintError) || (!health && !healthError) || (!conflicts.list && !conflicts.error)) return null;
    const c = buildCards({ mods: new Map(mods.map((m) => [m.id, m])), lint: (lint ?? []).filter((x) => x.modId === mod.id), health: (health ?? []).filter((x) => x.modId === mod.id),
      conflicts: (conflicts.list ?? []).filter((g) => g.mods.some((m) => m.modId === mod.id)).map((g) => ({ ...g, ignored: false })), clashes: [] },
    { holds: {}, file: () => false, clash: () => false }, NO_FILTER, [], () => false, (x) => x);
    return [...c.fix, ...c.none];
  }, [lint, lintError, health, healthError, conflicts.list, conflicts.error, mods, mod.id]);
  if (!cards) return <Waiting what={t("Checking {name}", { name: mod.name })} />;
  const all: ModFacts = { ...facts, cards, aside: !!holds[mod.id] }, why = answers(OF_THE_MOD, all);
  if (why.length || quiet) return <>{why.map((a) => <Said key={a.say} a={a} />)}</>;
  return <><Said ok a={{ say: allFine(all), button: game.running ? undefined : { label: t("Play"), icon: "play", run: () => press(game, "play"), leaves: true } }} />{children}</>;
}

function Said({ a, ok }: { a: Answer; ok?: boolean }) {
  const { button } = a;
  return (
    <div className={`note ${ok ? "t-ok" : "t-warn"}`} role="status"><Icon name={ok ? "check" : "warn"} /><span className="grow">{a.say}</span>
      {button && <Button size="sm" icon={button.icon} onClick={() => { if (button.leaves) closeNotShowing(); button.run(); }}>{button.label}</Button>}</div>
  );
}
