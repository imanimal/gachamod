// Mods' Problems tab: what's wrong with the current game's mods, as a grid of cards under the same header as Updates. Its
// views stand at the top with their counts: To fix (a press can help), No fix (nothing here can), Ignored (while something
// is) and History (every fix that was made, with Undo). A card opens its details in the drawer, or in the pane beside the
// grid in the Three panes layout. A search (mod name, character, what is wrong) and the kind of problem narrow every view.
// The cards are built in screens/fixes/cards.ts, their buttons work in screens/fixes/run.ts. The route holds where to look:
// { view: "library", tab: "problems", section } opens a view, a kind of problem or the drawer with the fixers, then clears the
// section (problemsPlace.ts builds these routes). Looking at the tab turns the red number on Mods and on the tab quiet
// (modtools/toolsBadge.ts). Owner: LIBRARY area; FIXES owns the cards.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { settleFailed } from "../../lib/failedFixes";
import { fixWarningsPref, gameFixer, useCheckingHealth, useHealthError } from "../../lib/fixes";
import { gameName, loadsItself } from "../../lib/games";
import { settleHolds } from "../../lib/holds";
import { lang, stops, t, tb, tn } from "../../lib/i18n";
import { withoutKeys } from "../../lib/menuHints";
import { checkForNewFixes, usePatches } from "../../lib/patches";
import { usePortraitBatch } from "../../lib/portraits";
import { useProgress } from "../../lib/progress";
import { consumeRoute, goIn, keepOnPage, keptOnPage, useNav, useRoute, useShownGames } from "../../lib/store";
import { menuFor, type MenuEntry } from "../../ui/ContextMenu";
import type { GridPick } from "../../ui/gridPick";
import { Icon } from "../../ui/Icon";
import { Button, Empty, IconButton, PageHeader, SearchField, Segmented, Select, Skeleton, Waiting, timeAgo } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { buildCards, jobCount, jobsOf, similar, type Card, type FixView } from "../fixes/cards";
import { clashList, conflictList, madeStore, runsPref, useMinute } from "../fixes/data";
import { useFound } from "../fixes/found";
import { filtering, filterWords, NO_FILTER, textMatches, type ProblemFilter, type ProblemKind } from "../fixes/filter";
import { FixCard, MadeCard } from "../fixes/FixCard";
import { FixDetails, MadeDetails, ignoreLikeTip } from "../fixes/FixDetails";
import { FixTools } from "../fixes/FixTools";
import { canRedo, canSay, canUndo, madeList, madeText, partsOf, saidOf, undoChain, type Made } from "../fixes/made";
import { PickGrid } from "../fixes/PickGrid";
import { fixCards, freeKeys, gateKeys, ignoreCards, runAgain, showCards, turnMade } from "../fixes/run";
import { lookAt, useRun } from "../fixes/steps";
import { useStill } from "../fixes/still";
import { sayVote } from "../fixes/votes";
import { StillWrong } from "../fixes/StillWrong";
import { actWords, goOf } from "../fixes/words";
import { WrongDialog } from "../fixes/WrongDialog";
import "../fixes/fixes.css";
import { openGbMod } from "../browse/state";
import { applyFix, downloadAgain, loadLint, useLintError } from "../modtools/problems";
import { muteDeadEnds } from "../tools/deadEnds";
import { getUpdate, openDetails } from "./actions";
import { LooseFixNote } from "./LooseFixes";
import { noteLibrary } from "./menus";
import { useExcluded } from "./noAutoFix";
import { pictureOf } from "./Preview";
import { MOD_CARD, type ProblemsSection } from "./problemsPlace";

/** What the tab lists, for its hover tip and the page's subtitle. */
export const problemsTip = () => t("Broken files, mods a game update broke, conflicts, and key clashes");

/** Where a route's section leads. */
const SECTIONS: Record<ProblemsSection, { view?: FixView; kind?: ProblemKind; tools?: true }> = {
  problems: { view: "fix" }, fixes: { view: "fix", kind: "update" }, conflicts: { view: "fix", kind: "conflicts" }, "key-clashes": { view: "fix", kind: "keys" },
  "no-fix": { view: "none" }, ignored: { view: "ignored" }, "fixes-muted": { view: "ignored" }, history: { view: "history" }, fixers: { tools: true }, "fixes-dismissed": { tools: true },
};

/** "Today", "Yesterday", "The last 7 days" or the month: few headings, since each card has its own time. */
function daysOf(secs: number): string {
  const d = new Date(secs * 1000), now = new Date(), days = Math.round((new Date(now.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86_400_000);
  return days <= 0 ? t("Today") : days === 1 ? t("Yesterday") : days < 7 ? t("The last 7 days") : d.toLocaleDateString(lang, { month: "long", year: "numeric" });
}

/** `menu`: in the menu over a running game (ingame/Overlay.tsx), which has a header of its own and no other games. The fixers' own programs
 *  stay with gachamod's window. */
export function Problems({ game, mods, tabs, docked = false, menu }: { game: GameId; mods: ModEntry[]; tabs?: ReactNode; docked?: boolean; menu?: boolean }) {
  const itself = loadsItself(game);
  // the view and the filters go with this step of the history, so Back from a mod's page finds them
  const [filter, setFilter] = useState<ProblemFilter>(() => keptOnPage<ProblemFilter>("problems.filter") ?? NO_FILTER);
  const [asked, setView] = useState<FixView>(() => keptOnPage<FixView>("problems.view") ?? "fix");
  const [open, setOpen] = useState<string | null>(null);
  const [tools, setTools] = useState<"fixers" | "dismissed" | null>(null);
  const [wrong, setWrong] = useState<Made | null>(null);
  const { n: page } = useNav();
  useEffect(() => { keepOnPage("problems.filter", filter); keepOnPage("problems.view", asked); }, [page, filter, asked]);
  const route = useRoute(), section = route.section, search = route.search ?? "";
  /** The mod whose details to open once the lists are there. */
  const [want, setWant] = useState<string | null>(null);
  useEffect(() => {
    if (!section) return;
    consumeRoute(["section", "search"]);
    if (section.startsWith(MOD_CARD)) { setFilter(NO_FILTER); setWant(`m:${section.slice(MOD_CARD.length)}`); return; }
    const to = SECTIONS[section as ProblemsSection];
    if (!to) return;
    if (to.tools && !menu) setTools(section === "fixes-dismissed" ? "dismissed" : "fixers");
    if (to.view) { setView(to.view); setFilter({ search, kind: to.kind ?? "all" }); setOpen(null); }
  }, [section]);

  // ── what's wrong ──
  const lintError = useLintError(game), healthError = useHealthError(game);
  const conflicts = conflictList.use(game), clashes = clashList.use(game), made = madeStore.use(game);
  useEffect(() => { void loadLint(game); }, [game]);
  useEffect(() => { noteLibrary(game, mods); void settleHolds(game, mods); void settleFailed(game, mods); }, [game, mods]);
  const { found, aside, didntHelp, byId, lint, health, warn, failed } = useFound(game, mods, conflicts.list, clashes.list), excluded = useExcluded(game);
  const adult = useAdult();
  const words = useMemo(() => filterWords(filter), [filter]);
  const cards = useMemo(() => buildCards(found, aside, filter, words, didntHelp, tb), [found, aside, filter, words, didntHelp]);
  const history = useMemo(() => madeList(made.list ?? [], byId, new Map((health ?? []).map((r) => [r.modId, r])), failed), [made.list, byId, health, failed]);
  const runs = runsPref.use(), day = useMinute();
  const parts = useMemo(() => partsOf(history.filter((m) => textMatches(words, madeText(m))), runs[game] ?? [], daysOf), [history, words, runs, game, day]); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = useMemo(() => parts.flatMap((p) => p.list.map((m) => ({ id: `made:${m.id}`, m }))), [parts]);

  const counts = { fix: cards.fix.length, none: cards.none.length, ignored: cards.ignored.length, history: shown.length };
  // Ignored is there while something is in it
  const view: FixView = asked === "ignored" && !counts.ignored && !filtering(filter) ? "fix" : asked;
  useEffect(() => { lookAt(view); return () => lookAt(null); }, [view]);
  const list = view === "history" ? [] : cards[view];
  // (the History has cards of its own)
  const { list: standing, gone, hold } = useStill(list, `${view}|${filter.kind}|${filter.search}`);
  const chars = useMemo(() => [...new Set((view === "history" ? shown.map((x) => x.m.mod) : list.flatMap((c) => (c.type === "mod" ? [c.mod] : c.mods.map((m) => m.mod))))
    .filter((m): m is ModEntry => !!m?.character && !pictureOf(m, adult).src).map((m) => m.character!))], [view, shown, list, adult]);
  usePortraitBatch(game, chars);

  // ── the checks ──
  const [checking, setChecking] = useState(false);
  const { at: lookedAt } = usePatches();
  const checkingHealth = useCheckingHealth(game);
  const checked = useProgress(["lint_scan", "fixes_health", "conflicts_scan", "keys_clashes"]);
  const check = async () => {
    setChecking(true);
    try {
      // (the mods are read meanwhile, so a slow GitHub holds nothing up)
      const [look] = await Promise.all([checkForNewFixes(game), loadLint(game, true), conflictList.read(game), clashList.read(game), madeStore.read(game)]);
      if (look === "new") await loadLint(game, true);
      toast(look === "new" ? t("gachamod knows new fixes now. Every mod was checked with them") : look === "offline" ? t("Every mod was checked. GitHub didn't answer, so newer fixes may be missing") : t("Every mod was checked. There are no newer fixes"), look === "offline" ? "info" : false);
    } finally { setChecking(false); }
  };
  const errors = [...new Set([lintError, healthError, conflicts.error, itself ? null : clashes.error, view === "history" ? made.error : null].filter((x): x is string => !!x))];
  const waiting = view === "history" ? !made.list && !made.error : (!lint && !lintError) || (!health && !healthError) || (!conflicts.list && !conflicts.error) || (!itself && !clashes.list && !clashes.error);
  useEffect(() => {
    if (!want) return;
    const at = (["fix", "none", "ignored"] as const).find((v) => cards[v].some((c) => c.id === want));
    if (at) { setView(at); setOpen(want); }
    if (at || !waiting) setWant(null);
  }, [want, cards, waiting]);

  // ── what the buttons do ──
  const press = useCallback(async (c: Card): Promise<unknown> => {
    if (c.type === "keys" && c.act === "gate") return gateKeys(game, c);
    if (c.type === "keys" && c.act === "free") return freeKeys(game, c);
    if (c.type !== "mod") { setOpen(c.id); return; }
    const m = c.lint;
    switch (c.act) {
      case "fix": case "back": return fixCards(game, [c], "fix", didntHelp);
      case "try": return fixCards(game, [c], "try", didntHelp);
      case "again": return runAgain(game, [c], didntHelp);
      case "update": return c.mod && getUpdate(game, c.mod);
      case "wait": return c.health && muteDeadEnds(game, [c.health]);
      case "download": return m && downloadAgain(game, m, m.problems);
      case "go": { const p = goOf(c); return p && m && applyFix(game, m, p.fix!); }
      // the details have each choice with its versions side by side
      default: setOpen(c.id);
    }
  }, [game, didntHelp]);
  const act = useCallback((c: Card, at: Element) => hold(press(c), at), [hold, press]);
  const again = useCallback((c: Card, at: Element) => hold(showCards(game, [c]), at), [hold, game]);
  const all = useRef(history);
  all.current = history;
  const undoMade = useCallback((m: Made) => turnMade(game, [m], all.current), [game]);
  const redoMade = useCallback((m: Made) => void turnMade(game, [m], all.current, true), [game]);
  const sayWorks = useCallback((m: Made) => void sayVote(game, m, saidOf(m) ? null : true), [game]);
  const sayWrong = useCallback((m: Made) => { if (saidOf(m) === false) void sayVote(game, m, null); else setWrong(m); }, [game]);

  // ── the grids ──
  const run = useRun();
  const progress = run && run.of ? run.done / run.of : null;
  const fixable = jobCount(jobsOf(cards.fix, "fix", didntHelp, excluded)), tryable = jobCount(jobsOf(cards.fix, "try", didntHelp, excluded));
  const leave = (picked: Card[]) => (picked.length > 1 ? excluded : undefined);
  const cardBar = (all: Card[], pick: GridPick<Card>) => {
    const picked = all.filter((c) => !gone.has(c.id)), n = picked.length;
    const from = n ? picked : cards.fix;
    const fixN = n ? jobCount(jobsOf(picked, "fix", didntHelp, leave(picked))) : fixable, tryN = n ? jobCount(jobsOf(picked, "try", didntHelp, leave(picked))) : tryable;
    // what neither Fix all nor Try all takes: the player picks a version, a newer file or a key there
    const rest = n ? 0 : cards.fix.length - fixable - tryable;
    const dead = list.filter((c) => c.type === "mod" && c.act === "wait" && (!n || picked.includes(c)));
    const againN = view === "none" && n ? jobCount(jobsOf(picked, "again", didntHelp, leave(picked))) : 0;
    if (view === "ignored") return n ? <><Button size="sm" icon="eye" title={t("List them under To fix again")} onClick={() => void showCards(game, picked)}>{t("Show {n} again", { n })}</Button><Unselect pick={pick} /></> : null;
    return <>
      {view === "fix" && (fixN > 0 || run?.what === "fix") && (
        <Button size="sm" variant="primary" icon="wand" busy={run?.what === "fix"} progress={progress} title={stops([tn(fixN, "Makes the checked fix on {n} mod. Undo puts the files back", "Makes the checked fixes on {n} mods, as one step you can undo"),
            ...(rest > 0 ? [tn(rest, "The other one needs you to choose", "The other {n} need you to choose")] : [])])}
          onClick={() => void hold(fixCards(game, from, "fix", didntHelp))}>{run?.what === "fix" ? t("Fixing {n} of {total}", { n: Math.min(run.done + 1, run.of), total: run.of }) : n ? t("Fix {n}", { n: fixN }) : t("Fix all ({n})", { n: fixN })}</Button>
      )}
      {view === "fix" && (tryN > 0 || run?.what === "try") && (
        <Button size="sm" icon="wand" busy={run?.what === "try"} progress={progress} title={tn(tryN, "Makes a fix nobody has checked on {n} mod. Look at it in game after. Undo puts the files back", "Makes fixes nobody has checked on {n} mods, as one step you can undo. Look at them in game after")}
          onClick={() => void hold(fixCards(game, from, "try", didntHelp))}>{run?.what === "try" ? t("Trying {n} of {total}", { n: Math.min(run.done + 1, run.of), total: run.of }) : n ? t("Try {n}", { n: tryN }) : t("Try all ({n})", { n: tryN })}</Button>
      )}
      {(againN > 0 || (view === "none" && run?.what === "try")) && (
        <Button size="sm" icon="wand" busy={run?.what === "try"} progress={progress} title={t("Makes these fixes again")}
          onClick={() => void hold(runAgain(game, picked, didntHelp))}>{run?.what === "try" ? t("Trying {n} of {total}", { n: Math.min(run.done + 1, run.of), total: run.of }) : t("Try {n}", { n: againN })}</Button>
      )}
      {view === "none" && dead.length > 0 && (
        <Button size="sm" icon="bell-off" title={t("Turns the mods off that only their author can repair, and hides them here until they get an update. Undo turns them back on")}
          onClick={() => void muteDeadEnds(game, dead.flatMap((c) => (c.type === "mod" && c.health ? [c.health] : [])))}>{t("Turn off and wait ({n})", { n: dead.length })}</Button>
      )}
      {n > 0 && <>
        <Button size="sm" variant="ghost" icon="hide" title={t("Stop listing these. Nothing in the mods changes, and they move to Ignored")} onClick={() => void ignoreCards(game, picked)}>{t("Ignore {n}", { n })}</Button>
        <Unselect pick={pick} />
      </>}
    </>;
  };
  const like = (c: Card) => similar(c, list);
  /** What the mod's own menu has. Its windows (renaming, sharing, deleting) are gachamod's, so the menu over the game only leads to the mod. */
  const modItems = (mod: ModEntry): MenuEntry[] => (menu ? [
    { label: t("Details"), icon: "mods", onClick: () => openDetails(mod) },
    !!mod.source?.modId && { label: t("Open mod page"), icon: "browse", onClick: () => openGbMod(mod.source!.modId) },
  ] : withoutKeys(menuFor("mod", { game, mod })));
  const cardMenu = (c: Card, all: Card[]): MenuEntry[] => {
    if (gone.has(c.id)) return c.type === "mod" && c.mod ? modItems(c.mod) : [];
    const picked = all.filter((x) => !gone.has(x.id)), many = picked.length > 1, w = actWords(game, c), mod = c.type === "mod" ? c.mod : undefined;
    const n = jobCount(jobsOf(picked, "fix", didntHelp, leave(picked))), u = jobCount(jobsOf(picked, "try", didntHelp, leave(picked))), a = jobCount(jobsOf(picked, "again", didntHelp, leave(picked)));
    return [
      { label: t("What's wrong"), icon: "info", keys: "Enter", onClick: () => setOpen(c.id) },
      many && view === "fix" && n > 0 && { label: t("Fix {n}", { n }), icon: "wand", onClick: () => void fixCards(game, picked, "fix", didntHelp) },
      many && view === "fix" && u > 0 && { label: t("Try {n}", { n: u }), icon: "wand", onClick: () => void fixCards(game, picked, "try", didntHelp) },
      many && view === "none" && a > 0 && { label: t("Try {n}", { n: a }), icon: "wand", onClick: () => void runAgain(game, picked, didntHelp) },
      !many && view !== "ignored" && c.act !== "open" && { label: w.label, icon: w.icon, title: w.title, onClick: () => void act(c, document.activeElement ?? document.body) },
      view === "ignored" ? { label: many ? t("Show {n} again", { n: picked.length }) : t("Show again"), icon: "eye", onClick: () => void showCards(game, picked) }
        : { label: many ? t("Ignore {n}", { n: picked.length }) : t("Ignore"), icon: "hide", onClick: () => void ignoreCards(game, picked) },
      !many && view !== "ignored" && like(c).length > 1 && { label: t("Ignore all {n} similar", { n: like(c).length }), icon: "hide", title: ignoreLikeTip(), onClick: () => void ignoreCards(game, like(c)) },
      !many && mod && "-",
      // the grid's keys select here, so the ones of the mod list stay out
      ...(!many && mod ? modItems(mod) : []),
    ];
  };
  const madeMenu = (x: { m: Made }, picked: Array<{ m: Made }>): MenuEntry[] => {
    const l = picked.map((p) => p.m), undoN = undoChain(l, history).length, redoN = l.filter(canRedo).length, m = x.m;
    return [
      { label: t("Details"), icon: "info", keys: "Enter", onClick: () => setOpen(`made:${m.id}`) },
      undoN > 0 && { label: undoN > 1 ? t("Undo {n}", { n: undoN }) : t("Undo"), icon: "undo", onClick: () => void turnMade(game, l, history) },
      redoN > 0 && { label: redoN > 1 ? t("Redo {n}", { n: redoN }) : t("Redo"), icon: "redo", onClick: () => void turnMade(game, l, history, true) },
      l.length === 1 && canSay(m) && !!m.backup && !m.undone && saidOf(m) !== true && { label: t("Works"), icon: "thumb", onClick: () => sayWorks(m) },
      l.length === 1 && canSay(m) && saidOf(m) !== false && { label: t("Doesn't work"), icon: "flag", onClick: () => sayWrong(m) },
      l.length === 1 && canSay(m) && saidOf(m) !== null && { label: t("Take back what you said"), icon: "undo", onClick: () => void sayVote(game, m, null) },
      m.mod && { label: t("Open mod"), icon: "mods", onClick: () => openDetails(m.mod!) },
    ];
  };
  const madeBar = (picked: Array<{ m: Made }>, pick: GridPick<{ id: string; m: Made }>) => {
    const l = picked.map((p) => p.m), undoN = undoChain(l, history).length, redoN = l.filter(canRedo).length, busy = run?.what === "undo";
    if (!l.length) return busy ? <Button size="sm" icon="undo" busy progress={progress}>{t("Putting files back")}</Button> : null;
    return <>
      {(undoN > 0 || busy) && <Button size="sm" icon="undo" busy={busy} progress={progress} title={t("Puts the files back as they were before these fixes, with the later fixes of the same files")} onClick={() => void turnMade(game, l, history)}>{t("Undo {n}", { n: undoN })}</Button>}
      {redoN > 0 && <Button size="sm" variant="ghost" icon="redo" disabled={busy} title={t("Makes these fixes again")} onClick={() => void turnMade(game, l, history, true)}>{t("Redo {n}", { n: redoN })}</Button>}
      <Unselect pick={pick} />
    </>;
  };
  // a run over several mods has a heading of its own, which undoes it as one
  const starts = useMemo(() => { const at = new Map<number, (typeof parts)[number]>(); let i = 0; for (const p of parts) { at.set(i, p); i += p.list.length; } return at; }, [parts]);
  const head = (i: number) => {
    const p = starts.get(i);
    if (!p) return null;
    const back = p.run ? p.list.filter(canUndo) : [], redo = p.run ? p.list.filter(canRedo) : [];
    return (
      <div className="fix-part">
        <h2 title={p.run ? new Date(p.at * 1000).toLocaleString() : undefined}>{p.title}{p.run && <span className="hint">{timeAgo(p.at)}</span>}</h2>
        {back.length > 0 && <Button size="sm" variant="ghost" icon="undo" title={t("Puts the files of all of them back as they were")} onClick={() => void turnMade(game, back, history)}>{t("Undo all {n}", { n: back.length })}</Button>}
        {!back.length && redo.length > 0 && <Button size="sm" variant="ghost" icon="redo" title={t("Makes these fixes again")} onClick={() => void turnMade(game, redo, history, true)}>{t("Redo all {n}", { n: redo.length })}</Button>}
      </div>
    );
  };

  // ── the card that is open ──
  const openCard = open && view !== "history" ? list.find((c) => c.id === open) : undefined;
  const openMade = open && view === "history" ? history.find((m) => `made:${m.id}` === open) : undefined;
  const close = useCallback(() => setOpen(null), []);
  // a fix made in the details can take the card away, and the details with it: the card now in that place gets the focus
  const openAt = openCard ? standing.findIndex((c) => c.id === openCard.id) : -1, lastAt = useRef(-1);
  useEffect(() => {
    if (openAt >= 0) lastAt.current = openAt;
    else if (open && !openMade) {
      setOpen(null);
      const hits = document.querySelectorAll<HTMLElement>(".fix-grid .mod-card-hit"), next = hits[Math.min(lastAt.current, hits.length - 1)];
      requestAnimationFrame(() => { if (document.activeElement === document.body) next?.focus({ preventScroll: true }); });
    }
  }, [openAt, open, openMade]);
  const past = openCard?.type === "mod" ? history.filter((m) => m.modId === openCard.modId).length : 0;
  const fixer = gameFixer(game);
  const details = openCard ? (
    <FixDetails key={openCard.id} game={game} card={openCard} adult={adult} docked={docked} ignored={view === "ignored"} onClose={close} onAct={view === "ignored" ? again : act}
      onIgnore={(c) => { close(); void ignoreCards(game, [c]); }} alike={view === "ignored" ? 0 : like(openCard).length} onIgnoreAlike={(c) => { close(); void ignoreCards(game, like(c)); }}
      history={openCard.type === "mod" && past > 0 && <Button size="sm" variant="ghost" icon="history" onClick={() => { close(); setFilter({ search: openCard.name, kind: "all" }); setView("history"); }}>{tn(past, "{n} earlier fix on this mod", "{n} earlier fixes on this mod")}</Button>} />
  ) : openMade ? (
    <MadeDetails key={openMade.id} game={game} m={openMade} adult={adult} docked={docked} onClose={close} onUndo={(m) => void undoMade(m)} onRedo={redoMade} onWorks={sayWorks} onWrong={sayWrong}
      tool={openMade.tool && fixer && openMade.tool.toLowerCase().startsWith(fixer.name.toLowerCase().replace(/\s*\(.*$/, "")) ? fixer : null} credits={openMade.tool ? undefined : health?.find((r) => r.modId === openMade.modId)?.credits}
      onUnsay={(m) => void sayVote(game, m, null)} />
  ) : null;

  const empty = () => {
    if (filtering(filter)) return <Empty icon="search" title={t("Nothing here matches the search and filters.")} actions={<Button icon="x" onClick={() => setFilter(NO_FILTER)}>{t("Clear filters")}</Button>} />;
    if (view === "history") return <Empty icon="history" title={t("No fixes made yet")}>{t("Every fix gachamod or a fixer makes on these mods shows here, with a way to undo it.")}</Empty>;
    if (view === "none") return <Empty icon="check" title={t("Nothing here")}>{t("Mods that only their author can repair would show here.")}</Empty>;
    return <Empty icon="check" title={counts.none ? t("Nothing left that can be fixed here") : t("No problems found.")}
      actions={counts.none ? <Button onClick={() => setView("none")}>{t("See the ones without a fix")}</Button> : <StillWrong game={game} mods={mods} menu={menu} />} />;
  };
  const content = <>
    <div className="mods-tools fix-tools" role="search">
      <Segmented<FixView> label={t("Show")} value={view} onChange={(v) => { setView(v); setOpen(null); }} options={[
        { value: "fix", label: <>{t("To fix")}<span className="fix-n">{counts.fix}</span></>, title: t("Mods a press here can help") },
        { value: "none", label: <>{t("No fix")}<span className="fix-n">{counts.none}</span></>, title: t("Mods nothing here can repair: they need their author, or something small is missing") },
        ...(counts.ignored || view === "ignored" ? [{ value: "ignored" as const, label: <>{t("Ignored")}<span className="fix-n">{counts.ignored}</span></>, title: t("What you set aside") }] : []),
        { value: "history", icon: "history", label: <>{t("History")}<span className="fix-n">{counts.history}</span></>, title: t("Every fix that was made or tried, with Undo") },
      ]} />
      <SearchField value={filter.search} onChange={(search) => setFilter({ ...filter, search })} className="library-search" placeholder={view === "history" ? t("Search history") : t("Search problems")}
        title={t("Finds problems by mod name, character, or what is wrong. Arrow down or Enter goes to the first match")} onEnter={() => document.querySelector<HTMLElement>(".fix-grid .mod-card-hit")?.focus()} />
      {view !== "history" && (
        <Select<ProblemKind> value={filter.kind} onChange={(kind) => setFilter({ ...filter, kind })} title={t("Kind of problem")} options={[
          { value: "all", label: t("Every kind") }, { value: "broken", label: t("Broken files") }, { value: "warnings", label: t("Warnings") },
          ...(itself ? [] : [{ value: "update" as const, label: t("Broken by a game update") }]), { value: "conflicts", label: t("Conflicts") },
          ...(itself ? [] : [{ value: "keys" as const, label: t("Key clashes") }]),
        ]} />
      )}
      {!menu && <GamePick game={game} />}
      <span className="mods-tools-end">
        <IconButton icon="refresh" busy={checking || checkingHealth || conflicts.loading} progress={checked} label={checking ? t("Checking") : lookedAt ? t("Look for new fixes and check every mod. Last looked {when}", { when: timeAgo(lookedAt) }) : t("Look for new fixes and check every mod")} onClick={() => void check()} />
        {!itself && !menu && <Button size="sm" variant="ghost" icon="tools" title={t("The fixers, where the fixes come from, and toggles that only work on screen")} onClick={() => setTools("fixers")}>{t("Tools")}</Button>}
      </span>
    </div>
    <LooseFixNote game={game} ready={!!lint} />
    {!warn && !itself && view === "fix" && (
      <div className="char-note"><Icon name="bell-off" /><span>{t("Mods a game update broke aren't listed, because their warnings are off.")}</span>
        <Button size="sm" onClick={() => void fixWarningsPref.set(true, t("Showing the broken mod warnings again"))}>{t("Show them")}</Button></div>
    )}
    {errors.map((error) => (
      <div key={error} className="char-note"><Icon name="warn" /><span>{t("Couldn't check the mods: {error}", { error })}</span>
        <Button size="sm" icon="refresh" busy={checking} progress={checked} onClick={() => void check()}>{t("Try again")}</Button></div>
    ))}
    {view === "history"
      ? shown.length ? <PickGrid key="history" items={shown} resetKey={`${game}:history`} label={t("Fixes that were made")} bar={madeBar} head={head} menu={madeMenu} onOpen={(x) => setOpen(x.id)}
          card={(x, at, selected, on) => <MadeCard game={game} m={x.m} at={at} selected={selected} adult={adult} on={on} onUndo={undoMade} onRedo={redoMade} onWorks={sayWorks} onWrong={sayWrong} />} />
        : waiting ? <Loading what={t("Reading which fixes were made")} /> : !errors.length && empty()
      : standing.length ? <PickGrid key={view} items={standing} resetKey={`${game}:${view}`} label={view === "fix" ? t("To fix") : view === "none" ? t("No fix") : t("Ignored")} bar={cardBar} menu={cardMenu} onOpen={(c) => (!gone.has(c.id) ? setOpen(c.id) : c.type === "mod" && c.mod && openDetails(c.mod))}
          count={waiting ? t("Still checking") : undefined}
          card={(c, at, selected, on) => <FixCard game={game} card={c} at={at} selected={selected} adult={adult} ignored={view === "ignored"} gone={gone.has(c.id)} on={on} onAct={view === "ignored" ? again : act} />} />
        : waiting ? <Loading what={t("Checking mods for problems")} /> : !errors.length && empty()}
    {(view === "fix" || view === "none") && !waiting && !filtering(filter) && (standing.length > 0 || counts.none > 0) && <StillWrong game={game} mods={mods} menu={menu} quiet />}
  </>;
  return (
    <>
      {!menu && <PageHeader title={t("Mods")} icon="mods" sub={itself ? t("Broken files and conflicts") : problemsTip()} actions={tabs} />}
      {docked ? <>
        <div className="lib-main fix-page" data-keep-scroll="mods">{content}</div>
        {details ?? <aside className="drawer is-docked mod-pane is-empty" aria-label={t("Details")}><Icon name="wand" /><p className="hint">{t("Pick a card to see what's wrong")}</p></aside>}
      </> : <><div className="fix-page">{content}</div>{details}</>}
      {tools && <FixTools game={game} dismissed={tools === "dismissed"} onClose={() => setTools(null)} />}
      {wrong && <WrongDialog game={game} m={wrong} onUndo={undoMade} onClose={() => setWrong(null)} />}
    </>
  );
}

const Unselect = ({ pick }: { pick: { clear: () => void } }) => <IconButton size="sm" icon="x" className="pick-clear" label={t("Clear the selection (Esc)")} onClick={pick.clear} />;

const Loading = ({ what }: { what: string }) => (
  <Waiting what={what}><div className="mod-grid cards fix-grid is-loading">{Array.from({ length: 8 }, (_, i) => <Skeleton key={i} className="mod-card-skel fix-skel" />)}</div></Waiting>
);

/** Each game's mods have their own problems: the picker switches the tab's game. */
function GamePick({ game }: { game: GameId }) {
  const games = useShownGames();
  if (games.length < 2) return null;
  return <Select<GameId> value={game} title={t("Game")} onChange={(id) => goIn(id, { view: "library", tab: "problems" })} options={games.map((g) => ({ value: g.id, label: gameName(g) }))} />;
}
