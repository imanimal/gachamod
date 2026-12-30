// MODTOOLS panels for Settings: hash lookup and .gmod files. Owner: MODTOOLS area.
import { useEffect, useRef, useState, type FormEvent } from "react";
import { inTauri } from "../../lib/tauri";
import { useProgress } from "../../lib/progress";
import { currentGame, emitApp, useGame, useGames } from "../../lib/store";
import { dialogs, errorText, library, modtools, PACK_EXTS, shell, type HashHit } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { t } from "../../lib/i18n";
import { Badge, Button, Panel, TextField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import "./modtools.css";
import { ModLink } from "./ModLink";
import { copyShareCode, pasteShareCode } from "./shareCode";

function useMounted() {
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  return live;
}

// ── hash lookup ──

export function HashLookupPanel() {
  const game = useGame()?.id ?? null;
  const [hash, setHash] = useState("");
  const [hits, setHits] = useState<{ hash: string; list: HashHit[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const found = useProgress("hash_lookup");
  const live = useMounted();
  // results name the last game's mods: a game switch clears them
  useEffect(() => setHits(null), [game]);

  const find = (e: FormEvent) => {
    e.preventDefault();
    const h = hash.trim();
    if (!game || !h) return;
    setBusy(true);
    modtools.hashLookup(game, h)
      .then((list) => { if (live.current && currentGame()?.id === game) setHits({ hash: h, list }); })
      .catch((err) => toast(errorText(err), true))
      .finally(() => { if (live.current) setBusy(false); });
  };

  return (
    <Panel id="hash" title={t("Find a hash")} icon="search" className="tp tp-hash">
      <form className="tp-hash-form row" onSubmit={find}>
        <div className="grow">
          <TextField value={hash} onChange={setHash} mono placeholder="7a8b9c0d" label={t("Hash")} />
        </div>
        <Button type="submit" variant="primary" icon="search" busy={busy} progress={found} disabled={!hash.trim()} title={hash.trim() ? undefined : t("Write something first")}>{t("Find")}</Button>
      </form>
      {hits && (hits.list.length === 0 ? (
        <p className="tp-none muted">{t("No mod uses {hash}.", { hash: hits.hash })}</p>
      ) : (
        <ul className="tp-list tp-hash-list">
          {hits.list.map((h, i) => (
            <li key={`${h.modId}-${h.ini}-${h.section}-${i}`} className="tp-hash-hit row">
              <ModLink game={game} modId={h.modId} name={h.name} />
              <span className="grow"><button type="button" className="tp-link hint mono" title={t("Open {file}", { file: h.ini })}
                onClick={() => void openIni(game, h)}>{h.ini}</button> <span className="hint mono">[{h.section}]</span></span>
              <Badge tone={h.enabled ? "ok" : "muted"}>{h.enabled ? t("On") : t("Off")}</Badge>
            </li>
          ))}
        </ul>
      ))}
    </Panel>
  );
}

/** Open the ini a hash result names, in the app Windows uses for .ini files. */
async function openIni(game: string | null, h: HashHit) {
  if (!game) return;
  try {
    const m = await library.get(game, h.modId);
    // joined the way the mod's own path is written: with / on Linux
    const sep = m.path.includes("\\") ? "\\" : "/";
    await shell.openPath(`${m.path.replace(/[\\/]+$/, "")}${sep}${h.ini.replace(/[\\/]/g, sep)}`);
  } catch (e) { toast(errorText(e), true); }
}

// ── packs ──

/** Sharing mods and profiles as one .gmod file, and importing one. On Settings › Sharing with its id, and on Mods as
 *  a `copy` without it. */
export function PacksPanel({ copy }: { copy?: boolean }) {
  const g = useGame();
  const games = useGames();
  const withMods = games.filter((x) => x.modsDir && x.modCount > 0);

  const share = (scope: "game" | "all") => {
    if (!g) return;
    if (scope === "game" && g.modCount === 0) { toast(t("This game has no mods to share yet")); return; }
    if (scope === "all" && withMods.length === 0) { toast(t("There are no mods to share yet")); return; }
    emitApp({ type: "export-pack", game: g.id, scope });
  };

  const importOne = async () => {
    try {
      const files = await dialogs.pickFiles({ title: t("Open a .gmod file"), extensions: PACK_EXTS });
      const path = files?.[0] ?? (inTauri() ? null : "C:\Users\Player\Downloads\Ellen skins.gmod");
      if (path) emitApp({ type: "open-pack", path });
    } catch (e) { toast(errorText(e), true); }
  };

  return (
    <Panel id={copy ? undefined : "packs"} title={t(".gmod files")} icon="package" className="tp tp-packs">
      <div className="tp-packs-a row">
        <Button icon="share" disabled={!g} onClick={() => share("game")}
          title={g ? t("Every {game} mod and profile in one file", { game: gameShort(g) }) : undefined}>{g ? t("Share {game} library", { game: gameShort(g) }) : t("Share library")}</Button>
        {withMods.length > 1 && (
          <Button icon="share" onClick={() => share("all")} title={t("Mods and profiles for {games}", { games: withMods.map((x) => gameShort(x)).join(", ") })}>{t("Share every game")}</Button>
        )}
        <Button icon="link" disabled={!g?.modCount} onClick={() => { if (g) void copyShareCode({ game: g.id, scope: "game" }); }}
          title={g?.modCount ? t("A line of text with links and your settings, to paste in a chat") : t("This game has no mods to share yet")}>{t("Copy share code")}</Button>
        <Button icon="paste" onClick={() => void pasteShareCode()} title={t("Add the mods and profiles from a share code you copied")}>{t("Paste share code")}</Button>
        <Button icon="import" onClick={() => void importOne()} title={t("Add the mods and profiles from a .gmod file someone shared")}>{t("Import a .gmod")}</Button>
      </div>
    </Panel>
  );
}
