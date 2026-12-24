// What the bottom of the menu over the game says about changes that need the game's reload. The backend tells each step
// once (event `mods-reload`, gacha-core devtools/reloads.rs). Owner: INGAME area.
import { useEffect, useState } from "react";
import { EVENTS, type GameId } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { held, listen } from "../../lib/tauri";

export interface ModsReload { game: GameId; phase: "soon" | "later" | "manual" | "loading" | "done" | "nothing"; names: string[]; seconds: number }

/** How long "loaded" stays. */
const DONE_MS = 6000;

export function reloadLine(r: ModsReload | null, key: string): string | null {
  switch (r?.phase) {
    case "soon": return t("The game reloads in a moment.");
    case "later": return t("The game reloads when you're back in it.");
    case "manual": return t("The change shows after a reload ({key}).", { key });
    case "loading": return tn(Math.max(1, r.seconds), "The game is loading your mods, about {n} second.", "The game is loading your mods, about {n} seconds.");
    case "done": return t("The game has loaded your mods.");
    default: return null;
  }
}

/** The tip of a skin the running game hasn't read yet (LiveMod.needsReload). `auto`: gachamod reloads the game itself. */
export const notLoadedTip = (name: string, key: string, auto: boolean): string => auto
  ? t("The game hasn't loaded {name} yet. Picking it reloads the game", { name })
  : t("The game hasn't loaded {name} yet. Pick it, then press {key} in the game", { name, key });

/** The last step heard for this game, until there is nothing more to say. */
export function useModsReload(game: GameId | null): ModsReload | null {
  const [now, setNow] = useState<ModsReload | null>(null);
  useEffect(() => {
    setNow(null);
    if (!game) return;
    let timer = 0;
    const off = held(listen<ModsReload>(EVENTS.modsReload, (r) => {
      if (r.game !== game) return;
      window.clearTimeout(timer);
      setNow(r.phase === "nothing" ? null : r);
      if (r.phase === "done") timer = window.setTimeout(() => setNow(null), DONE_MS);
    }));
    return () => { window.clearTimeout(timer); off(); };
  }, [game]);
  return now;
}
