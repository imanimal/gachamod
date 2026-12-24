// The button that makes one fix from modtools.lint, in the Problems panel (Mods > Problems) and a mod's drawer. A fix
// nobody checked on a real mod is a quieter button with a line under it that says so. Owner: MODTOOLS area.
import { useState } from "react";
import type { GameId, ModProblems, ProblemFix } from "../../lib/api";
import { t } from "../../lib/i18n";
import { Button, IconButton, Menu } from "../../ui/kit";
import { Popover } from "../../ui/Popover";
import { possibleFixNote } from "../../lib/fixes";
import { applyFix, fixHint, fixLabel, isPossibleFix } from "./problems";

const icon = (f: ProblemFix, m: ModProblems) =>
  f.kind === "on" ? "power" as const : f.kind === "loader" ? "external" as const : f.kind === "find" || (f.kind === "page" && !m.source) ? "search" as const : f.kind === "page" ? "browse" as const : "wand" as const;

/** One fix. "keep" makes the first variant the default and lists the others in a menu. */
export function FixButton({ game, m, fix, busyKey, busy, run, onDone }: {
  game: GameId; m: ModProblems; fix: ProblemFix; busyKey: string; busy: string | null;
  run: (key: string, job: () => Promise<unknown>) => Promise<void>; onDone?: () => void;
}) {
  const [menu, setMenu] = useState<HTMLElement | null>(null);
  // a fix that failed may have found the mod already changed, so the list reloads either way
  const make = (f: ProblemFix) => void run(busyKey, async () => { await applyFix(game, m, f); onDone?.(); });
  const others = fix.kind === "keep" ? fix.inis.filter((i) => i !== fix.ini) : [];
  const possible = isPossibleFix(fix);
  return (
    <span className={possible ? "tp-fix tp-fix-possible" : "tp-fix row"}>
      <Button size="sm" variant={possible ? "secondary" : fix.kind === "find" || fix.kind === "page" ? undefined : "primary"} icon={icon(fix, m)} busy={busy === busyKey} disabled={!!busy} title={fixHint(fix, m)} onClick={() => make(fix)}>{fixLabel(fix, m)}</Button>
      {others.length > 0 && (
        <IconButton icon="more" size="sm" label={t("Keep a different one on")} disabled={!!busy} aria-haspopup="menu" aria-expanded={!!menu}
          onClick={(e) => setMenu(menu ? null : e.currentTarget)} />
      )}
      {menu && (
        <Popover anchor={menu} onClose={() => setMenu(null)} label={t("Keep which one on")} width="18em">
          <Menu items={others.map((ini) => ({ label: t("Keep {ini} on", { ini }), icon: "check" as const, onClick: () => { setMenu(null); make({ ...fix, ini }); } }))} />
        </Popover>
      )}
      {possible && <span className="hint fx-possible">{possibleFixNote()}</span>}
    </span>
  );
}
