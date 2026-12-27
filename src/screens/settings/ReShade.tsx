// Settings › ReShade: filters over the picture (ReShade) and sharper upscaling (OptiScaler) for the game picked in the sidebar, set up by
// gachamod (gacha-core reshade.rs). A switch each, without a warning (owner, 2026-12-24). Games that start through XXMI need one step the player does in
// XXMI Launcher: it signs its list of files to load, so nobody else can add to it. Owner: SETTINGS area.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Badge, Button, Panel, Select, Toggle, Waiting } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { dialogs, errorText, games, graphics, shell, type EffectPack, type GameState, type GraphicsStatus, type GraphicsTool } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { useGame } from "../../lib/store";
import { t, tn } from "../../lib/i18n";
import { restartWithMods } from "../home/PlayButton";
import { openXxmi, SetRow } from "./parts";
import { copyText } from "../browse/actions";

const PAGE = { reshade: "https://reshade.me", optiscaler: "https://github.com/optiscaler/OptiScaler" };
const open = (url: string) => void shell.openUrl(url).catch((e) => toast(errorText(e), true));
const Note = ({ tone, children }: { tone: "bad" | "ok"; children: ReactNode }) => <div className={`note t-${tone}`} role="status"><Icon name={tone === "ok" ? "check" : "warn"} /><span>{children}</span></div>;

/** What is on for a game, read again when the game starts or closes and when the window comes back (from XXMI Launcher). */
function useGraphics(game: GameState | null) {
  const id = game?.id;
  const [st, setSt] = useState<GraphicsStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const look = useCallback(() => (id ? graphics.status(id).then((s) => { setSt(s); setError(null); }, (e) => setError(errorText(e))) : Promise.resolve()), [id]);
  useEffect(() => {
    setSt(null);
    void look();
    const off = games.onState(() => void look()), back = () => void look();
    window.addEventListener("focus", back);
    return () => { window.removeEventListener("focus", back); void off.then((f) => f()); };
  }, [look]);
  return { st, setSt, look, error };
}

export function ReShadeSection() {
  const game = useGame();
  return game ? <ReShadePanel key={game.id} game={game} /> : null;
}

function ReShadePanel({ game }: { game: GameState }) {
  const { st, setSt, look, error } = useGraphics(game), name = gameShort(game);
  if (!st && error) return <Panel title={t("ReShade")} icon="palette" id="reshade"><p className="hint row"><span>{t("Couldn't read {name}: {error}", { name: t("ReShade"), error })}</span><Button size="sm" icon="refresh" onClick={() => look()}>{t("Try again")}</Button></p></Panel>;
  if (!st) return <Panel title={t("ReShade")} icon="palette" id="reshade"><Waiting what={t("Reading what {game} has", { game: name })} /></Panel>;
  if (!st.way) return <Panel title={t("ReShade")} icon="palette" id="reshade"><p className="hint">{t("gachamod can't set ReShade up in {game}.", { game: name })}</p></Panel>;
  const pick = (p: string) => void graphics.preset(game.id, { name: p }).then(look, (e) => toast(errorText(e), true));
  const add = async () => {
    const f = await dialogs.pickFiles({ title: t("Pick a ReShade preset"), extensions: ["ini"] });
    if (!f?.length) return;
    try { const n = await graphics.preset(game.id, { file: f[0]! }); toast(t("{preset} is the preset now", { preset: n })); void look(); } catch (e) { toast(errorText(e), true); }
  };
  const works = st.reshade && (st.way === "folder" || st.listed);
  return (
    <Panel title={t("ReShade")} icon="palette" id="reshade">
      <div className="set-rows">
        <Switch tool="reshade" game={game} st={st} onDone={setSt} id="set-reshade" label={t("Filters over the picture")}
          hint={!st.reshade ? t("Change colours, light, and sharpness in {game} while you play.", { game: name })
            : !works ? t("One step is left.") : st.running ? t("Press Home in the game to open it.") : t("Works from the next start. Press Home in the game to open it.")} />
        {st.reshade && (
          <SetRow id="set-reshade-preset" label={t("Preset")} hint={t("A look someone made, or your own. Changes you make in the game are saved in it.")}>
            <span className="row">
              <Select value={st.presets.find((p) => p.on)?.name ?? ""} options={[...(st.presets.some((p) => p.on) ? [] : [{ value: "", label: t("Picked in the game") }]), ...st.presets.map((p) => ({ value: p.name, label: p.name }))]}
                disabled={st.running} onChange={(v) => { if (v) pick(v); }} title={st.running ? t("While the game runs, change it in the ReShade window (Home)") : undefined} />
              <Button size="sm" icon="plus" onClick={() => void add()}>{t("Add a preset")}</Button>
              <Button size="sm" variant="ghost" icon="folder" onClick={() => void shell.openPath(st.home).catch((e) => toast(errorText(e), true))}>{t("Open folder")}</Button>
            </span>
          </SetRow>
        )}
      </div>
      {st.reshade && st.way === "xxmi" && (st.listed ? <Note tone="ok">{t("XXMI Launcher loads ReShade with {game}.", { game: name })}</Note> : <XxmiStep file={st.file!} name={name} importer={game.importer ?? ""} />)}
      {works && st.running && st.loaded === false && <Note tone="bad">{t("ReShade didn't start with {game}.", { game: name })} <Button size="sm" icon="refresh" onClick={() => void restartWithMods(game.id)}>{t("Close it and play")}</Button></Note>}
      {st.reshade && <Effects />}
      <From tool="reshade" on={st.reshade} way={st.way} />
    </Panel>
  );
}

/** The one thing only the player can do: XXMI signs its list. */
function XxmiStep({ file, name, importer }: { file: string; name: string; importer: string }) {
  return (
    <div className="rs-step">
      <h3 className="sub-h">{t("One step in XXMI Launcher")}</h3>
      <p>{t("XXMI only loads extra files that you add to the list there yourself. gachamod has the file ready.")}</p>
      <ol>
        <li>{t("Open XXMI Launcher and pick {importer}. Then open Settings there, and the Advanced tab.", { importer: importer || name })}</li>
        <li>{t("Turn on Inject Libraries and paste this line into the box under that:")}
          <span className="row rs-path"><code className="selectable">{file}</code><Button size="sm" icon="copy" onClick={() => copyText(file, t("Copied. Paste it into Inject Libraries"))}>{t("Copy")}</Button></span></li>
        <li>{t("Close XXMI Launcher and come back. gachamod sees it by itself.")}</li>
      </ol>
      <Button size="sm" variant="primary" icon="external" onClick={openXxmi}>{t("Open XXMI Launcher")}</Button>
    </div>
  );
}

/** The effects ReShade's own installer offers. They are for every game at once. */
function Effects() {
  const [packs, setPacks] = useState<EffectPack[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const read = useCallback(() => { setError(null); void graphics.packs().then(setPacks, (e) => setError(errorText(e))); }, []);
  useEffect(read, [read]);
  const flip = async (p: EffectPack, on: boolean) => {
    setBusy(p.id);
    try { await graphics.pack(p.id, on); setPacks((l) => l?.map((x) => (x.id === p.id ? { ...x, have: on } : x)) ?? l); } catch (e) { toast(errorText(e), true); } finally { setBusy(null); }
  };
  const shown = packs?.filter((p) => all || p.have || p.standard) ?? [];
  return (
    <div className="rs-effects" id="set-reshade-effects">
      <h3 className="sub-h">{t("Effects")}</h3>
      <p className="hint">{t("ReShade shows only the effects you have. A preset needs the ones it was made with.")}</p>
      {error ? <p className="hint row"><span>{error}</span><Button size="sm" icon="refresh" onClick={read}>{t("Try again")}</Button></p>
        : !packs ? <Waiting what={t("Reading ReShade's list")} />
        : shown.map((p) => (
          <div key={p.id} className="rs-pack">
            <Toggle checked={p.have} disabled={!!busy} onChange={(v) => void flip(p, v)} label={p.name} hint={p.about || undefined} />
            {busy === p.id ? <Badge tone="info" icon="downloads">{p.have ? t("Removing") : t("Downloading")}</Badge> : <span className="hint">{tn(p.effects, "{n} effect", "{n} effects")}</span>}
            {p.page && <button type="button" className="qlink" onClick={() => open(p.page)}>{t("Page")}</button>}
          </div>
        ))}
      {packs && !all && packs.length > shown.length && <Button size="sm" variant="ghost" icon="chevron" onClick={() => setAll(true)}>{t("Show all {n}", { n: packs.length })}</Button>}
    </div>
  );
}

export function OptiScalerSection() {
  const game = useGame();
  return game ? <OptiPanel key={game.id} game={game} /> : null;
}
function OptiPanel({ game }: { game: GameState }) {
  const { st, setSt } = useGraphics(game), name = gameShort(game);
  if (!st?.scales) return null;
  return (
    <Panel title={t("OptiScaler")} icon="expand" id="optiscaler">
      <div className="set-rows">
        <Switch tool="optiscaler" game={game} st={st} onDone={setSt} id="set-optiscaler" label={t("Use another upscaler")}
          hint={!st.optiscaler ? t("Swaps {game}'s upscaling for a newer DLSS, FSR, or XeSS, for a sharper picture or more frames.", { game: name })
            : st.running ? t("Press Insert in the game to open the menu.") : t("Works from the next start. Turn on DLSS or FSR in the game, then press Insert to open the menu.")} />
      </div>
      <From tool="optiscaler" on={st.optiscaler} way={st.way!} />
    </Panel>
  );
}

/** Whose program it is, and what to do when an update of the game trips over it. */
const From = ({ tool, on, way }: { tool: GraphicsTool; on: boolean; way: "folder" | "xxmi" }) => (
  <p className="hint">
    {on && way === "folder" && <>{t("If the game doesn't start after an update, turn this off.")}{" "}</>}
    <button type="button" className="qlink" onClick={() => open(PAGE[tool])}>{tool === "reshade" ? t("{what} by {creator}", { what: "ReShade", creator: "crosire" }) : t("{what} by {creator}", { what: "OptiScaler", creator: "OptiScaler Team" })}</button>
  </p>
);

function Switch({ tool, game, st, onDone, id, label, hint }: { tool: GraphicsTool; game: GameState; st: GraphicsStatus; onDone: (s: GraphicsStatus) => void; id: string; label: string; hint: string }) {
  const [part, setPart] = useState<number | null>(null);
  const on = tool === "reshade" ? st.reshade : st.optiscaler, held = st.way === "folder" && st.running;
  useEffect(() => { const off = graphics.onProgress((p) => setPart((cur) => (cur === null ? cur : p.part ?? cur))); return () => { void off.then((f) => f()); }; }, []);
  const flip = async (v: boolean) => {
    if (part !== null) return;
    if (v) setPart(0);
    try {
      const s = await graphics.set(game.id, tool, v);
      onDone(s);
      if (!v && tool === "reshade" && s.listed) toast(t("Take the ReShade line out of Inject Libraries in XXMI Launcher too"), "info", { label: t("Open XXMI Launcher"), run: openXxmi });
    } catch (e) { toast(errorText(e), true); } finally { setPart(null); }
  };
  return (
    <SetRow id={id} label={label} hint={part === null ? hint : t("Loading the files, {pct}%", { pct: Math.round(part * 100) })}>
      <Toggle checked={on || part !== null} disabled={held} title={held ? t("Close the game first") : undefined} onChange={(v) => void flip(v)} />
    </SetRow>
  );
}
