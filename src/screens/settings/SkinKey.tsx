// Silver Palace and Neverness to Everness only read their mods when they start, so the skin menu (F7) needs a program in the game to switch
// them while it runs (gacha-core paks.rs). Asked once per game, at the first Play with a mod on. Later it's a switch in Settings, In game
// (Switcher.tsx). Owner: SETTINGS area.
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Button, Dialog } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { errorText, settings, switcher, type GameState } from "../../lib/api";
import { runsHere } from "../../lib/platform";
import { gameShort, loadsItself } from "../../lib/games";
import { refreshGames } from "../../lib/store";
import { t } from "../../lib/i18n";

const asked = (game: GameState) => `${game.id}.skinKeyAsked`;

/** Asks when it has to. False when the player closed the question: the game doesn't start then. */
export async function offerSkinKey(game: GameState, needsYou?: () => void): Promise<boolean> {
  if (!loadsItself(game) || !game.enabledCount || !runsHere("set-switcher")) return true;
  const [before, now] = await Promise.all([settings.get(asked(game)), switcher.status(game.id)]).catch(() => ["1", null] as const);
  if (before || !now || now.on || now.running || now.other) return true;
  needsYou?.();
  return new Promise((resolve) => {
    const el = document.createElement("div"), root = createRoot(el);
    document.body.appendChild(el);
    root.render(<Ask game={game} answer={(play) => {
      if (play) void settings.set(asked(game), "1").catch(() => {});
      resolve(play);
      window.setTimeout(() => { root.unmount(); el.remove(); }, 0);
    }} />);
  });
}

function Ask({ game, answer }: { game: GameState; answer: (play: boolean) => void }) {
  const [part, setPart] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const name = gameShort(game), busy = part !== null, nte = game.id === "nte";
  useEffect(() => { const off = switcher.onProgress((p) => setPart((cur) => (cur === null ? cur : p.part))); return () => { void off.then((f) => f()); }; }, []);
  const turnOn = async () => {
    setPart(0); setError(null);
    try { await switcher.set(game.id, true); if (nte) await refreshGames(); answer(true); } catch (e) { setError(errorText(e)); setPart(null); }
  };
  return (
    <Dialog title={t("Pick skins with F7 while you play?")} size="md" onClose={() => answer(false)} locked={busy ? t("Loading the files") : undefined} footer={<>
      <Button variant="ghost" disabled={busy} onClick={() => answer(true)}>{t("Play without it")}</Button>
      <Button variant="primary" autoFocus disabled={busy} busy={busy} progress={part ?? undefined} onClick={() => void turnOn()}>
        {busy ? t("Loading the files, {pct}%", { pct: Math.round(part * 100) }) : t("Turn it on and play")}</Button>
    </>}>
      <p>{nte ? t("{game} only reads mods when it starts. Anomaly, a program in the game's folder, lets you switch them while it runs.", { game: name })
        : t("{game} only reads mods when it starts. Silverium, a small program in the game's folder, lets you switch them while it runs.", { game: name })}</p>
      <p>{t("Your mods work without this too: it only adds switching while you play.")}</p>
      {nte && <p>{t("At the first start Anomaly shows some notes in the game. Read and accept them there once.")}</p>}
      <p className="hint">{nte ? t("Anomaly is another program in the game, and the studio's rules forbid third-party tools. You can turn this on or off in Settings › In game.")
        : t("A player reported an account ban with another program in the game. You can turn this on or off in Settings › In game.")}</p>
      {error && <div className="note t-bad" role="status"><Icon name="warn" /><span>{error}</span></div>}
    </Dialog>
  );
}
