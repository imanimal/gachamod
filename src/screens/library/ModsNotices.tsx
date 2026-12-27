// The rows over the mods, the same ones on the roster and on All mods: names an import didn't match, details another mod
// manager saved, mods split into parts. What each one shows is kept outside the page, so closing a row on one page closes
// it on the other. A new notice goes in ModsNotices, never on one of the pages alone. A character's or a type's screen
// shows only what is about its own mods (SplitNote with `character`). Owner: LIBRARY area.
import { useState } from "react";
import type { GameId } from "../../lib/api";
import { charNoun } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { useProgress } from "../../lib/progress";
import { emitApp } from "../../lib/store";
import { Icon } from "../../ui/Icon";
import { Button, IconButton } from "../../ui/kit";
import { Popover } from "../../ui/Popover";
import { dismissForeign, forgetUnrecognised, importForeign, useForeign, useUnrecognised } from "../characters/owned";
import { ByHandNote } from "./ByHand";
import { LooseFixNote } from "./LooseFixes";
import { SplitNote } from "./SplitMods";

/** `ready`: the game's mods have been read. */
export function ModsNotices({ game, ready }: { game: GameId; ready: boolean }) {
  return <>
    <Unrecognised game={game} />
    {ready && <OtherManagers game={game} />}
    <SplitNote game={game} ready={ready} />
    <LooseFixNote game={game} ready={ready} />
    <ByHandNote game={game} ready={ready} />
  </>;
}

/** "3 not recognised": the names the last import couldn't match, behind a small link. */
function Unrecognised({ game }: { game: GameId }) {
  const u = useUnrecognised(game);
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  if (!u?.names.length) return null;
  return (
    <div className="char-note">
      <button type="button" className="char-note-link" onClick={(e) => setAnchor(anchor ? null : e.currentTarget)}
        title={t("Names in the import that matched no character")}>
        {t("{n} not recognised", { n: u.names.length })}
      </button>
      <IconButton icon="x" size="sm" label={t("Forget these")} onClick={() => forgetUnrecognised(game)} />
      {anchor && (
        <Popover anchor={anchor} onClose={() => setAnchor(null)} label={t("Not recognised")} align="start" width="22em">
          <div className="own-unknown">
            <p className="hint">{t("Read as {format}. These matched no {noun}: new ones show up once GameBanana lists them. Mark the rest by hand with O.", { format: u.format, noun: charNoun(game, true).toLowerCase() })}</p>
            <ul>{u.names.map((n) => <li key={n}>{n}</li>)}</ul>
          </div>
        </Popover>
      )}
    </div>
  );
}

/** A quiet row when another mod manager (JASM, XXMM ...) saved names, characters or links gachamod hasn't read. */
function OtherManagers({ game }: { game: GameId }) {
  const f = useForeign(game, true);
  const [busy, setBusy] = useState(false);
  const filled = useProgress("foreign_import");
  if (!f?.fillable) return null;
  const names = f.managers.map((m) => m.manager);
  const who = names.length ? oxford(names) : t("another mod manager");
  return (
    <div className="char-note">
      <Icon name="import" />
      <span>{tn(f.fillable, "{n} mod has a name, {noun}, or link saved by {who}.", "{n} mods have a name, {noun}, or link saved by {who}.", { noun: charNoun(game, true).toLowerCase(), who })}</span>
      <Button size="sm" busy={busy} progress={filled} title={t("Reads their files and fills in what each mod is missing. Their files stay as they are")}
        onClick={() => { setBusy(true); void importForeign(game, () => emitApp({ type: "library-refresh", game })).finally(() => setBusy(false)); }}>
        {t("Import mods")}
      </Button>
      <IconButton icon="x" size="sm" label={t("Not now")} onClick={() => dismissForeign(game)} />
    </div>
  );
}
