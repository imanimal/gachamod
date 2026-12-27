// The Mods layout for people who come from another manager: the one that looks like theirs is picked already, and the
// others are one press away. Nobody else sees this line. Owner: SETTINGS/AI area.
import { useEffect, useState } from "react";
import { Button } from "../../ui/kit";
import { imm, otherManagers, type GameState } from "../../lib/api";
import { findOtherManagers } from "../../lib/otherManagers";
import { layoutPick, setModsFormat, type ModsFormat } from "../../lib/theme";
import { FormatPicker } from "../settings/FormatPicker";
import { t } from "../../lib/i18n";

/** Managers whose look a layout copies, by the name managers.rs gives them. */
const MANAGER_FORMAT: Record<string, ModsFormat> = { JASM: "chars", "XX Mod Manager": "panes" };

/** The layout that looks like a manager on this PC: Integrated Mod Manager's folders, or JASM's or XX Mod Manager's
 *  files next to the mods of a game that has a Mods folder. */
async function managerFormat(list: GameState[]): Promise<{ format: ModsFormat; manager: string } | null> {
  const info = await imm.detect().catch(() => null);
  if (info?.found) return { format: "panes", manager: "Integrated Mod Manager" };
  for (const g of list.filter((x) => x.modsDir)) {
    const found = await otherManagers.detect(g.id).catch(() => null);
    const hit = found?.managers.find((m) => MANAGER_FORMAT[m.manager]);
    if (hit) return { format: MANAGER_FORMAT[hit.manager]!, manager: hit.manager };
  }
  return null;
}

export function LayoutLine({ games }: { games: GameState[] }) {
  const [say, setSay] = useState<{ manager: string | null } | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let on = true;
    void (async () => {
      const hit = await managerFormat(games);
      // a layout picked before (settings brought from another PC) stays
      if (hit && layoutPick().format === "cards") setModsFormat(hit.format);
      if (hit || (await findOtherManagers(games).catch(() => [])).length) { if (on) setSay({ manager: hit?.manager ?? null }); }
    })();
    return () => { on = false; };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!say) return null;
  return (
    <>
      <p className="hint">{say.manager ? t("The Mods page is laid out like {manager}.", { manager: say.manager }) : t("If you used another mod manager, pick the layout you know.")}
        <Button size="sm" variant="ghost" icon="layout" aria-expanded={open} onClick={() => setOpen(!open)}>{t("Change layout")}</Button></p>
      {open && <FormatPicker className="is-small" />}
    </>
  );
}
