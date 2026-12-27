// In a mod's details: switch it in game without a reload. A live mod shows its group and a button to show it; a mod
// whose character has other mods offers to make all of them live. Owner: INGAME area.
import { useState } from "react";
import type { GameId } from "../../lib/api";
import { t } from "../../lib/i18n";
import { loadsItself } from "../../lib/games";
import { autoReloadPref } from "../../lib/reload";
import { go, reloadKeyOf } from "../../lib/store";
import { Button, Panel } from "../../ui/kit";
import { makeLive, pickLive, stopLive, useLive } from "./data";
import { notLoadedTip } from "./reloadLine";
import "./ingame.css";

export function InGameOptions({ game, modId }: { game: GameId; modId: string }) {
  const info = useLive(game);
  const auto = autoReloadPref(game).use();
  const [busy, setBusy] = useState(false);
  const run = async (job: () => Promise<unknown>) => { setBusy(true); try { await job(); } finally { setBusy(false); } };
  if (!info || loadsItself(game)) return null;
  const g = info.groups.find((x) => x.mods.some((m) => m.modId === modId));
  const me = g?.mods.find((m) => m.modId === modId);
  if (g && me) {
    const showing = g.active === me.slot;
    return (
      <Panel title={t("In game")} icon="swap" className="mi-panel mi-ingame">
        <div className="row live-opts">
          <Button size="sm" variant={showing ? "secondary" : "primary"} icon={showing ? "check" : "swap"} disabled={busy || showing} busy={busy}
            title={me.needsReload && me.enabled && !showing ? notLoadedTip(me.name, reloadKeyOf(game), auto && !info.blocked) : info.running ? t("The game comes to the front for a moment to switch it") : t("Shows next time you start the game")}
            onClick={() => void run(() => pickLive(game, g, me.slot, true))}>{showing ? t("Showing") : t("Show in game")}</Button>
          <Button size="sm" variant="ghost" icon="settings" onClick={() => go({ view: "settings", section: "ingame" })}
            title={t("Opens Settings › In game, with every live character")}>{t("View live skins")}</Button>
          <span className="grow" />
          <Button size="sm" variant="ghost" icon="x" disabled={busy} onClick={() => void run(() => stopLive(game, [modId], me.name))}
            title={showing ? t("The mod stays on and always shows") : t("The mod is turned off")}>{t("Stop switching")}</Button>
        </div>
      </Panel>
    );
  }
  // with the switch in Settings, In game off, nothing switches in game, so there's nothing to offer one mod at a time
  const ready = info.ready.find((r) => r.mods.some((m) => m.modId === modId));
  if (!ready || !info.all) return null;
  const grouped = info.groups.find((x) => x.character.toLowerCase() === ready.character.toLowerCase());
  return (
    <Panel title={t("In game")} icon="swap" className="mi-panel mi-ingame">
      <div className="row live-opts">
        <Button size="sm" icon="swap" busy={busy} disabled={busy}
          title={grouped ? t("Pick it in game along with {character}'s other skins", { character: ready.character })
            : t("Pick which {character} mod shows while you play. The game reloads once to start", { character: ready.character })}
          onClick={() => void run(() => grouped ? makeLive(game, [modId], ready.mods.find((m) => m.modId === modId)?.name ?? t("This mod")) : makeLive(game, ready.mods.map((m) => m.modId), ready.character))}>
          {grouped ? t("Add to live skins") : t("Switch {character} in game", { character: ready.character })}
        </Button>
      </div>
    </Panel>
  );
}
