// The one question about mods that bring a program or a Lua script (gacha-core paks/code.rs): the loader they need in the game's folder. It
// comes with the first such mod that is on, however it came there, once the player is in that game, and never again after an answer. Problems and
// Settings, Games open it later.
// Mounted once by App. Owner: LIBRARY area.
import { useCallback, useEffect, useState } from "react";
import { codeMods, errorText, pakLoader, shell, type CodeState, type GameId } from "../../lib/api";
import { gameShort, loadsItself } from "../../lib/games";
import { oxford } from "../../lib/notes";
import { t } from "../../lib/i18n";
import { background } from "../../lib/clickWait";
import { allGames, currentGame, emitApp, useGameId } from "../../lib/store";
import { Button, Dialog } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { loadLint } from "../modtools/problems";
import { onCodeAskOpen } from "./codeAskOpen";

const open = (url: string) => void shell.openUrl(url).catch((e) => toast(errorText(e), true));

export function CodeAskHost() {
  const [now, setNow] = useState<{ game: GameId; state: CodeState; asked: boolean } | null>(null);
  const look = useCallback((game: GameId, asked = false) => background(() => codeMods.state(game)).then((s) => {
    setNow((cur) => {
      const ask = asked || (cur?.game === game && cur.asked);
      return s.waiting.length && (ask || !s.saidNo) ? { game, state: s, asked: ask } : cur?.game === game ? null : cur;
    });
  }).catch(() => {}), []);
  useEffect(() => {
    onCodeAskOpen((g) => void look(g, true));
    // Problems says why a mod isn't in the game, so its list is read again too
    const off = codeMods.onLook((p) => { void look(p.game); emitApp({ type: "library-refresh", game: p.game }); if (currentGame()?.id === p.game) void background(() => loadLint(p.game, true)); });
    return () => { onCodeAskOpen(null); void off.then((f) => f()); };
  }, [look]);
  const here = useGameId();
  useEffect(() => { if (here && loadsItself(here)) void look(here); }, [here, look]);
  return now && (now.asked || now.game === here) ? <Ask key={now.game} game={now.game} state={now.state} onDone={() => setNow(null)} /> : null;
}

function Ask({ game, state, onDone }: { game: GameId; state: CodeState; onDone: () => void }) {
  const [part, setPart] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const g = allGames().find((x) => x.id === game), name = g ? gameShort(g) : game, busy = part !== null;
  useEffect(() => { const off = pakLoader.onProgress((p) => setPart((cur) => (cur === null ? cur : p.part))); return () => { void off.then((f) => f()); }; }, []);
  const yes = async () => {
    setPart(0); setError(null);
    try { await codeMods.set(game, true); onDone(); } catch (e) { setError(errorText(e)); setPart(null); }
  };
  const no = () => { onDone(); void codeMods.set(game, false).catch((e) => toast(errorText(e), true)); };
  return (
    <Dialog title={t("Set up the loader for these mods")} size="md" className="pak-ask" onClose={no} locked={busy ? t("Setting up the mod loader") : undefined} footer={<>
      <Button variant="ghost" autoFocus disabled={busy} onClick={no}>{t("Not now")}</Button>
      <Button variant="primary" disabled={busy} busy={busy} progress={part ?? undefined} onClick={() => void yes()}>
        {busy ? t("Loading the files, {pct}%", { pct: Math.round(part * 100) }) : t("Set it up")}</Button>
    </>}>
      <p>{t("Mods that run inside {game}, like {mods}, need a loader in the game's folder. gachamod sets it up once for all of them, and takes it out when none is on.", { mods: oxford(state.waiting.map((m) => m.name), 3), game: name })}</p>
      <p className="hint">{t("Antivirus or Smart App Control may block the files. After a game update, mods may not show until the loader is updated.")}</p>
      <p className="hint">
        {state.needs.includes("ue4ss") && <><button type="button" className="qlink" onClick={() => open("https://github.com/UE4SS-RE/RE-UE4SS")}>{t("UE4SS by {creator}", { creator: "UE4SS-RE" })}</button>{", "}</>}
        <button type="button" className="qlink" onClick={() => open("https://github.com/ThirteenAG/Ultimate-ASI-Loader")}>{t("Ultimate ASI Loader by {creator}", { creator: "ThirteenAG" })}</button>
      </p>
      {error && <div className="note t-bad" role="status"><Icon name="warn" /><span>{error}</span></div>}
    </Dialog>
  );
}
