// "This one is only for Tanuki in Broad Daylight", in a mod's details in Mods and in the menu over the game: its page has the mod for
// the character's other looks in files of their own, and one press puts the missing one in beside it. Until 2026-12-23 gachamod took a
// page's newest file, which was the bought outfit's half on some. Owner: LIBRARY area.
import { useEffect, useState } from "react";
import { errorText, type GameId, type ModEntry } from "../../lib/api";
import { modPage, otherLooks, queueLook, type GbMod } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";
import { USUAL_LOOK, findOutfit, outfitsOf } from "../../lib/outfits";
import { Button } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { showDownloads } from "../../lib/toastGo";
import { toast } from "../../ui/toast";
import { useQueueStep } from "../browse/cardQueue";
import "./submod.css";

export function OtherLooks({ game, mod, mods }: { game: GameId; mod: ModEntry; mods: ModEntry[] }) {
  const id = mod.source?.site === "gamebanana" && outfitsOf(game, mod.character).length ? mod.source.modId : 0;
  const [page, setPage] = useState<GbMod | null>(null);
  /** The looks asked for, and the one on its way to the queue. A download that fails or is called off frees its button. */
  const [asked, setAsked] = useState<string[]>([]), [adding, setAdding] = useState<string | null>(null);
  const step = useQueueStep(game, id);
  useEffect(() => {
    setPage(null);
    setAsked([]);
    if (id <= 0) return;
    const stop = new AbortController();
    // no page, no line: the mod works as it is
    modPage(id, stop.signal).then((p) => { if (!stop.signal.aborted) setPage(p); }, () => {});
    return () => stop.abort();
  }, [id, mod.id]);
  if (!page || !mod.source) return null;
  const mine = mod.outfit ?? USUAL_LOOK, file = page.files.find((f) => f.id === mod.source!.fileId) ?? { id: mod.source.fileId ?? 0, name: mod.source.fileName ?? "", description: "" };
  const have = new Set(mods.filter((m) => m.source?.modId === id).map((m) => m.outfit ?? USUAL_LOOK));
  const missing = otherLooks(game, { ...page, character: mod.character }, file, mine).filter((l) => !have.has(l.look));
  const get = async (l: (typeof missing)[number]) => {
    setAdding(l.look);
    setAsked((a) => [...a, l.look]);
    try { await queueLook(game, { ...page, character: mod.character }, l.look, l.file); toast(t("Downloading the mod"), false, showDownloads()); }
    catch (e) { toast(errorText(e), true); } finally { setAdding(null); }
  };
  return missing.map((l) => {
    const other = findOutfit(game, mod.character, l.look)?.name ?? "", own = findOutfit(game, mod.character, mine)?.name;
    return (
      <div key={l.look} className="mod-drawer-family submod-hint look-hint">
        <Icon name="shirt" />
        <span>{l.look === USUAL_LOOK ? t("This one only shows on {outfit}. The mod's page has another for the usual outfit.", { outfit: own ?? "" }) : own ? t("This one only shows on {outfit}. The mod's page has another for {other}.", { outfit: own, other }) : t("The mod's page has another for {other}.", { other })}</span>
        <span className="submod-hint-a">
          <Button size="sm" variant="secondary" icon="install" busy={adding === l.look || (!!step && asked.includes(l.look))} title={t("Puts {file} in beside this one. Both stay on, each for one outfit", { file: l.file.name })}
            onClick={() => void get(l)}>{t("Install")}</Button>
        </span>
      </div>
    );
  });
}
