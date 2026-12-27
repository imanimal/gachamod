// The mod loader gachamod sets up for a game that turns .pak mods away without one (gacha-core paks/sigcheck.rs): the question
// before anything is loaded, asked once, from Play with a mod on or from Settings, Games. askPakLoader mounts itself on first
// use. Owner: SETTINGS area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { Button, Dialog } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { errorText, pakLoader, shell, type GameState } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { setGames } from "../../lib/store";
import { t } from "../../lib/i18n";

const SOURCES = { check: "https://github.com/rm-NoobInCoding/UniversalSigBypasser", loader: "https://github.com/ThirteenAG/Ultimate-ASI-Loader" };
const open = (url: string) => void shell.openUrl(url).catch((e) => toast(errorText(e), true));

/** "ready": set up. "without": play without mods this time. */
export type PakLoaderAnswer = "ready" | "without" | null;
interface Asked { game: GameState; toPlay: boolean; answer: (a: PakLoaderAnswer) => void }
let asked: Asked | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
let mounted = false;

/** Ask, and set it up on a yes. `toPlay`: the game starts right after. */
export function askPakLoader(game: GameState, toPlay: boolean): Promise<PakLoaderAnswer> {
  if (!mounted) {
    mounted = true;
    const el = document.createElement("div");
    document.body.appendChild(el);
    createRoot(el).render(<Host />);
  }
  asked?.answer(null);
  return new Promise((resolve) => { asked = { game, toPlay, answer: resolve }; emit(); });
}

const done = (a: PakLoaderAnswer) => { const was = asked; asked = null; emit(); was?.answer(a); };

function Host() {
  const now = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => asked);
  return now ? <Ask key={now.game.id} game={now.game} toPlay={now.toPlay} /> : null;
}

function Ask({ game, toPlay }: { game: GameState; toPlay: boolean }) {
  const [part, setPart] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const name = gameShort(game), busy = part !== null;
  useEffect(() => { const off = pakLoader.onProgress((p) => setPart((cur) => (cur === null ? cur : p.part))); return () => { void off.then((f) => f()); }; }, []);
  const setUp = async () => {
    setPart(0); setError(null);
    try { setGames(await pakLoader.set(game.id, true)); done("ready"); } catch (e) { setError(errorText(e)); setPart(null); }
  };
  return (
    <Dialog title={t("Set up the mod loader")} size="md" className="pak-ask" onClose={() => done(null)} locked={busy ? t("Setting up the mod loader") : undefined} footer={<>
      <Button variant="ghost" autoFocus disabled={busy} onClick={() => done(toPlay ? "without" : null)}>{toPlay ? t("Play without mods") : t("Cancel")}</Button>
      <Button variant="primary" disabled={busy} busy={busy} progress={part ?? undefined} onClick={() => void setUp()}>
        {busy ? t("Loading the files, {pct}%", { pct: Math.round(part * 100) }) : toPlay ? t("Set it up and play") : t("Set it up")}</Button>
    </>}>
      <p>{t("{game} only loads mods with a mod loader. gachamod sets one up: two files that are in the game's folder while a mod is on.", { game: name })}</p>
      <p className="hint">{t("Antivirus or Smart App Control may block the files. After a game update, mods may not show until the loader is updated.")}</p>
      <p className="hint">
        <button type="button" className="qlink" onClick={() => open(SOURCES.check)}>{t("UniversalSigBypasser by {creator}", { creator: "rm-NoobInCoding" })}</button>{", "}
        <button type="button" className="qlink" onClick={() => open(SOURCES.loader)}>{t("Ultimate ASI Loader by {creator}", { creator: "ThirteenAG" })}</button>
      </p>
      {error && <div className="note t-bad" role="status"><Icon name="warn" /><span>{error}</span></div>}
    </Dialog>
  );
}
