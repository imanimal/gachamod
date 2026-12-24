// Mods: the current game's library. Five pages share one header and its switch: the roster of characters
// (characters/RosterView.tsx), All mods (AllMods.tsx, every mod, filtered by any number of characters at once),
// Updates (Updates.tsx, shown while any mod has one), Problems (Problems.tsx) and Trash (Archive.tsx). Mods opens on the roster or All mods, whichever was picked last.
// A character, or a type of mod without one, opens the screen for their mods (ModsScreen.tsx): its own top bar with a
// button back to the roster, and the list of the others beside it. The route holds the page: tab "roster", "all",
// "updates", "problems" or "archive", character (that character's mods), kind with tab "all" (mods without a character of that
// type), modId (the details drawer), section with tab "problems" (a panel or list on it, problemsPlace.ts).
// Owner: LIBRARY area (docs/spec.md, "Library").
import { useEffect, useLayoutEffect, useMemo, useRef } from "react";
import { library, settings, type GameId, type GameState } from "../../lib/api";
import { canInstallLoader, getReady, pickModsFolder, useSetup } from "../../lib/setup";
import { modsStartPref } from "../../lib/prefs";
import { useProgress } from "../../lib/progress";
import { currentRoute, fillRoute, patchRoute, recountMods, useGame, useRoute, type Route } from "../../lib/store";
import { Badge, Button, Empty, Segmented } from "../../ui/kit";
import { rosterOrder, rosterViewPref, useRoster } from "../characters/roster";
import { OwnedDropNote, Roster, useOwnedDrop } from "../characters/RosterView";
import { Archive } from "./Archive";
import { Problems, problemsTip } from "./Problems";
import { useProblemsCount } from "../modtools/toolsBadge";
import { findUpdates, updateCheck, useMods, type ModsError } from "./data";
import { LIB_KINDS, type LibKind } from "./kinds";
import { ModDrawerHost } from "./ModDrawer";
import { ModsScreen, type Group } from "./ModsScreen";
import { AllMods } from "./AllMods";
import { Updates, withUpdates } from "./Updates";
import { forgetFilters } from "./modFilters";
import { noteLibrary } from "./menus";
import { useModsFormat } from "../../lib/theme";
import "./library.css";
import { t, tn } from "../../lib/i18n";
import { charNoun, gameName, gameShort } from "../../lib/games";

const UPDATE_EVERY = 30 * 60 * 1000;

type LibTab = "roster" | "all" | "updates" | "problems" | "archive";
const LIB_TABS: LibTab[] = ["roster", "all", "updates", "problems", "archive"];

// which of the roster and All mods Mods opens on: the one picked last, saved in the app's settings (lib/prefs)
let startRead = false;

/** The page a Mods route shows. A search, filter or type to show needs All mods; otherwise the one picked last. */
function libTab(r: Route): LibTab {
  if (LIB_TABS.includes(r.tab as LibTab)) return r.tab as LibTab;
  return r.kind || r.flag || r.search ? "all" : modsStartPref.get();
}

export function Library() {
  const game = useGame()!;
  const gid = game.id;
  const route = useRoute();
  const { mods, setMods, loaded, error, scanning, rescan } = useMods(gid, { showsErrors: true });
  modsStartPref.use();
  const tab = libTab(route);
  const character = route.character ?? null;
  // a Mods route without a tab gets the one it shows, before any part of the page reads the route (a search to fill
  // in), so the page stays put when that part clears what it used. The saved pick is read first, so the first visit
  // doesn't lock in the default
  useLayoutEffect(() => {
    let live = true;
    const lock = () => {
      startRead = true;
      const r = currentRoute();
      if (live && r.view === "library" && !r.character && !r.tab) fillRoute({ tab: libTab(r) });
    };
    if (startRead) lock(); else void modsStartPref.ready.then(lock);
    return () => { live = false; };
  }, [route]);
  // leaving Mods resets the search and filters
  useEffect(() => () => forgetFilters(), []);
  // the Mods folder came back (found by the setup watch, picked in Settings): read it again by itself
  const found = !!game.modsDir && !game.modsMissing;
  const notSetUp = error?.kind === "not_set_up";
  useEffect(() => { if (found && notSetUp) void rescan(true); }, [found, notSetUp, game.modsDir, rescan]);
  // the folder is missing, or nothing could be read and there is no list to fall back on. The game's own state counts
  // too, so a folder that went missing hides the old cards before any scan runs
  const failure = notSetUp || !game.modsDir || game.modsMissing || (error && !mods.length)
    ? <Failure game={game} error={error} scanning={scanning} rescan={rescan} /> : null;

  // update check: on open and every 30 minutes while Mods is open
  const modsRef = useRef(mods);
  modsRef.current = mods;
  useEffect(() => {
    if (!loaded) return;
    let live = true;
    // joins a check started by hand (Check for updates, Rescan) instead of running a second one beside it
    const run = () => updateCheck(gid, async () => {
      try {
        if ((await settings.get("updates.check")) === "0") return;
        // a check GameBanana didn't answer is shown on the Updates tab (useLastCheck), and the marks stay as they were
        const r = await findUpdates(gid, modsRef.current);
        if (!live || r.failed >= r.tracked) return;
        await library.markUpdates(gid, r.ids);
        if (!live) return;
        const want = new Set(r.ids);
        setMods((l) => l.map((m) => (m.updateAvailable === want.has(m.id) ? m : { ...m, updateAvailable: want.has(m.id) })));
        recountMods(gid);
      } catch { /* offline: try again next time */ }
    });
    void run();
    const timer = window.setInterval(() => void run(), UPDATE_EVERY);
    return () => { live = false; window.clearInterval(timer); };
  }, [loaded, gid, setMods]);

  const roster = useRoster(gid, mods);
  const rosterView = rosterViewPref.use();
  const order = useMemo(() => (roster ? rosterOrder(roster, rosterView) : []), [roster, rosterView]);
  const characters = !!character || tab === "roster";
  useEffect(() => { if (loaded && characters) noteLibrary(gid, mods); }, [gid, mods, loaded, characters]);
  const ref = useRef<HTMLDivElement>(null);
  const drop = useOwnedDrop(gid, ref, characters);

  // a character or a type: its own screen. The layout picked in Settings, Appearance puts its list on the left (chars)
  // and the details docked on the right (panes, in All mods too); the roster, Problems and Trash keep their pages
  const kind = tab === "all" && LIB_KINDS.some((k) => k.value === route.kind) ? route.kind as LibKind : null;
  const group = useMemo<Group | null>(() => (character ? { kind: "char", name: character } : kind ? { kind: "type", type: kind } : null), [character, kind]);
  const all = !group && tab === "all";
  const format = useModsFormat();
  const side = !!group && (format === "chars" || format === "panes");
  const docked = format === "panes" && (group ? !(route.tab === "online" || (character && route.tab)) : all);
  const updates = useMemo(() => withUpdates(mods).length, [mods]);
  const tabs = <LibTabs tab={tab} game={gid} updates={updates} />;
  return (
    <div ref={ref} className={`page library${characters ? " characters" : ""}${side ? " has-side" : ""}${docked ? " has-pane" : ""}${drop.over ? " is-drop" : ""}`} {...drop.props}>
      {group
        ? <ModsScreen game={game} group={group} roster={roster} order={order} mods={mods} setMods={setMods} loaded={loaded} failure={failure} scanning={scanning} rescan={rescan} />
        : all
          ? <AllMods game={game} roster={roster} mods={mods} setMods={setMods} loaded={loaded} failure={failure} scanning={scanning} rescan={rescan} tabs={tabs} docked={docked} />
          : tab === "updates"
            ? <Updates game={game} mods={mods} loaded={loaded} failure={failure} tabs={tabs} />
          : tab === "roster"
            ? <Roster game={gid} roster={roster} mods={mods} loading={!loaded && !mods.length} ready={loaded && !!game.modsDir} notice={failure}
                unread={!!error && error.kind !== "not_set_up" && !mods.length} tabs={tabs} />
            : tab === "problems"
              ? <Problems game={gid} tabs={tabs} />
              : <Archive game={gid} tabs={tabs} />}
      <ModDrawerHost game={gid} mods={mods} loaded={loaded} docked={docked} />
      {drop.over && <OwnedDropNote game={gid} />}
    </div>
  );
}

/** The roster, All mods, Updates, Problems or Trash: a switch, always first in the header's action row (library.css
 *  gives that row its own line), so it stays in the same place on every page. Updates shows while any mod has one
 *  (`updates`), with the count, and stays while it is open. Problems and Trash are icons only, to keep the roster's
 *  header small. Picking the roster or All mods makes it the one Mods opens on. Problems shows the red count Mods has
 *  in the sidebar (modtools/toolsBadge.ts): new broken things only, never warnings, gone once the tab has been seen. */
function LibTabs({ tab, game, updates }: { tab: LibTab; game: GameId; updates: number }) {
  const fresh = useProblemsCount();
  const noun = charNoun(game);
  return (
    <Segmented size="sm" label={t("Show")} value={tab}
      onChange={(v) => { if (v === "roster" || v === "all") void modsStartPref.set(v); patchRoute({ tab: v, modId: undefined, character: undefined, kind: undefined, only: undefined }); }}
      options={[
        { value: "roster", label: noun, icon: "characters", title: t("Every {noun} with their mods and the skin each one wears", { noun: noun.toLowerCase() }) },
        { value: "all", label: t("All mods"), icon: "mods", title: t("Every mod in one list") },
        ...(updates > 0 || tab === "updates" ? [{ value: "updates" as const, icon: "update" as const,
          label: <>{t("Updates")}{updates > 0 && <Badge tone="accent" className="lib-tab-n">{updates}</Badge>}</>,
          title: updates ? tn(updates, "{n} mod has a newer version on GameBanana", "{n} mods have a newer version on GameBanana") : t("Mods with a newer version on GameBanana") }] : []),
        { value: "problems", icon: "warn", label: fresh > 0 ? <Badge tone="bad" className="lib-tab-n">{fresh}</Badge> : "",
          title: fresh ? t("Problems: {tip}. {n} new since you last looked", { tip: problemsTip(), n: fresh }) : t("Problems: {tip}", { tip: problemsTip() }) },
        { value: "archive", label: "", icon: "trash", title: t("Trash: mods you removed") },
      ]} />
  );
}

/** Why Mods can't list the game's mods, with what fixes it. */
function Failure({ game, error, scanning, rescan }: { game: GameState; error: ModsError | null; scanning: boolean; rescan: (quiet?: boolean) => Promise<void> }) {
  const setup = useSetup();
  const scanFill = useProgress(scanning && "library_scan");
  // the install's current download, when its size is known
  const setupFill = setup.step?.overall ?? null;
  const gid = game.id, name = gameName(game), short = gameShort(game);
  const gameSaysMissing = !game.modsDir || !!game.modsMissing;
  const notSetUp = error?.kind === "not_set_up" || gameSaysMissing;
  const missingText = error?.kind === "not_set_up" ? error.text : game.modsDir
    ? t("{game} has no Mods folder there right now. If it's on a drive that isn't plugged in, plug it in. Otherwise pick it again, or install the mod loader again", { game: name })
    : t("{game} has no Mods folder yet. Install the mod loader or pick the folder", { game: name });
  const loader = canInstallLoader(game);
  return notSetUp ? (
    <Empty icon="folder" title={game.modsDir ? t("Mods folder not found") : t("No Mods folder yet")}
      actions={<>
        <Button variant="primary" icon={loader ? "install" : "search"} busy={setup.running} progress={setupFill}
          title={loader ? t("Installs XXMI Launcher and {game}'s mod loader, which makes the Mods folder", { game: short }) : t("Looks for {game}'s Mods folder again", { game: short })}
          onClick={() => void getReady(gid).then((ok) => { if (ok) void rescan(true); })}>
          {loader ? t("Install mod loader") : t("Find Mods folder")}
        </Button>
        <Button icon="folder" title={t("Pick {game}'s Mods folder yourself", { game: short })}
          onClick={() => void pickModsFolder(gid).then((ok) => { if (ok) void rescan(true); })}>{t("Pick folder")}</Button>
      </>}>
      {missingText}
    </Empty>
  ) : (
    <Empty icon="warn" title={t("Couldn't read your mods")}
      actions={<Button icon="refresh" busy={scanning} progress={scanFill} onClick={() => void rescan(true)} title={t("Reads the Mods folder again")}>{t("Try again")}</Button>}>
      {error?.text}
    </Empty>
  );
}
