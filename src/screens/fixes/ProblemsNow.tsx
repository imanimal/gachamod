// Keeps what is wrong with a game's mods for everything in this window that shows it (found.ts): the cards, the marks on the mods and
// the number on Problems. gachamod's own window has one for the current game (modtools/ModtoolsOverlays.tsx), and so has the menu over
// a game (ingame/Overlay.tsx), so both say the same. Owner: FIXES area.
import { useEffect, useMemo, useState } from "react";
import { library, type GameId, type ModEntry } from "../../lib/api";
import { reloadHealth, useBrokenOn } from "../../lib/fixes";
import { tb } from "../../lib/i18n";
import { onApp, useRoute } from "../../lib/store";
import { held, isMenuWindow } from "../../lib/tauri";
import { onKeysChanged } from "../../ui/KeyEditor";
import { onList } from "../library/data";
import { badgeKeys, loadLint, useIgnored, useLint } from "../modtools/problems";
import { conflictKey, fixSeenKey, markModSeen, markProblemsSeen, setProblemsCount } from "../modtools/toolsBadge";
import { buildCards } from "./cards";
import { clashList, conflictList } from "./data";
import { NO_FILTER } from "./filter";
import { foundNow, useFound } from "./found";

/** The menu over a game reads nothing from the disk while it is closed and somebody plays: what changed waits until it opens. */
const resting = () => isMenuWindow() && !document.hasFocus();

export function ProblemsNow({ game }: { game: GameId }) {
  const [mods, setMods] = useState<ModEntry[]>([]);
  useEffect(() => {
    let live = true, timer = 0, keys = 0, wrote = false, waits: "all" | "files" | null = null;
    const read = () => { library.list(game).then((l) => { if (live) setMods(l); }).catch(() => {}); };
    const count = () => {
      void conflictList.read(game);
      // (the keys are in the same files, read by then)
      void loadLint(game).then(() => { if (live) return clashList.read(game); });
    };
    const again = (files: boolean) => {
      if (resting()) { waits = files || waits === "files" ? "files" : "all"; return; }
      waits = null;
      count();
      if (files) void reloadHealth(game, true);
    };
    const soon = (files: boolean) => { wrote ||= files; clearTimeout(timer); timer = window.setTimeout(() => { read(); again(wrote); wrote = false; }, 1500); };
    read();
    count();
    // the list on screen is the newest there is
    const offList = onList((g, l) => { if (g === game) setMods(l); });
    const offApp = onApp((e) => { if (e.type === "library-refresh" && e.game === game) soon(false); });
    // something wrote into the Mods folder: an old hash in an ini shows up with what else is wrong
    const offLib = held(library.onChanged((p) => { if (p.game === game) soon(true); }));
    const offKeys = onKeysChanged((g) => { if (g === game) { clearTimeout(keys); keys = window.setTimeout(() => void clashList.read(game), 500); } });
    const back = () => { if (waits) again(waits === "files"); };
    window.addEventListener("focus", back);
    return () => { live = false; clearTimeout(timer); clearTimeout(keys); offList(); offApp(); offLib(); offKeys(); window.removeEventListener("focus", back); };
  }, [game]);

  // what makes the number on Mods red: conflicts plus broken parts of mods that are on (not warnings, not ignored), once per game
  // and after library changes
  const lint = useLint(game), ignored = useIgnored();
  useEffect(() => { if (lint) setProblemsCount(game, "problems", badgeKeys(lint, ignored, game)); }, [game, lint, ignored]);
  // and mods a game update broke that only a fixer or the author can repair (not the warnings gachamod fixes itself),
  // that are on and not set aside, while the warnings aren't muted
  const broken = useBrokenOn(game);
  useEffect(() => { if (broken) setProblemsCount(game, "fixes", broken.map(fixSeenKey)); }, [game, broken]);
  const conflicts = conflictList.seen(game).list;
  useEffect(() => { if (conflicts) setProblemsCount(game, "conflicts", conflicts.filter((x) => !x.ignored).map(conflictKey)); }, [game, conflicts]);
  // looking at Mods' Problems tab or a mod clears what it shows from the count
  const route = useRoute(), seenView = route.view === "library" && route.tab === "problems" ? "tab:problems"
    : "modId" in route && typeof route.modId === "string" ? route.modId : null;
  useEffect(() => {
    if (!seenView) return;
    if (seenView === "tab:problems") markProblemsSeen(game); else markModSeen(game, seenView);
  }, [game, seenView]);

  const { found, aside, didntHelp, health, warn } = useFound(game, mods, conflicts, clashList.seen(game).list);
  const cards = useMemo(() => buildCards(found, aside, NO_FILTER, [], didntHelp, tb), [found, aside, didntHelp]);
  const ready = !!lint && (!!health || !warn) && !!conflicts;
  useEffect(() => { foundNow(game, cards, ready); }, [game, cards, ready]);
  return null;
}
