// The rows to choose one of several that stand for the same thing in a mod: .pak versions, of which one is in the game, and
// .ini files that are all on and draw over each other. The same in a card's details in Mods > Problems and in a mod's own.
// Owner: MODTOOLS area.
import { useState } from "react";
import { errorText, type GameId, type ModProblems, type Problem, type ProblemFix } from "../../lib/api";
import { t } from "../../lib/i18n";
import { Badge, Button } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { pickVersion, versionName } from "../browse/versions";
import { applyFix } from "./problems";
import "../fixes/fixes.css";

interface Row { key: string; name: string; small?: string; now?: string; label: string; strong: boolean }
function Rows({ rows, onPick }: { rows: Row[]; onPick: (key: string) => Promise<unknown> }) {
  const [busy, setBusy] = useState<string | null>(null);
  const use = async (key: string) => { setBusy(key); try { await onPick(key); } catch (e) { toast(errorText(e), true); } finally { setBusy(null); } };
  return (
    <ul className="fix-versions">
      {rows.map((r) => (
        <li key={r.key}>
          <span className="grow" title={r.key}>{r.name}{r.now && <Badge tone="muted">{r.now}</Badge>}{r.small && <span className="hint fix-version-f">{r.small}</span>}</span>
          <Button size="sm" variant={r.strong ? "primary" : "secondary"} busy={busy === r.key} disabled={!!busy} onClick={() => void use(r.key)}>{r.label}</Button>
        </li>
      ))}
    </ul>
  );
}

/** The versions of one thing in a mod, each with its button. */
export const VersionRows = ({ game, m, fix }: { game: GameId; m: ModProblems; fix: ProblemFix }) => (
  <Rows onPick={(key) => pickVersion({ game, modId: m.modId, name: m.name, all: fix.inis, now: fix.ini ?? "" }, key)}
    rows={fix.inis.map((key) => (key === fix.ini ? { key, name: versionName(key), now: t("In the game now"), label: t("Keep this one"), strong: false } : { key, name: versionName(key), label: t("Use this one"), strong: true }))} />
);

/** What tells these files of one mod apart: "1" for 1/Variant.ini, the file's own name where no folder does. */
export function iniNames(inis: readonly string[]): string[] {
  const paths = inis.map((i) => i.replace(/\\/g, "/").replace(/\.ini$/i, "").split("/"));
  let shared = 0;
  while (paths.every((p) => p.length > shared + 1 && p[shared] === paths[0]![shared])) shared++;
  const folders = paths.map((p) => p.slice(shared, -1).join("/"));
  return paths.map((p, i) => (folders[i] && folders.indexOf(folders[i]!) === folders.lastIndexOf(folders[i]!) ? folders[i]! : p.slice(shared).join("/")));
}

/** The .ini files that draw over each other. One that switches between the others itself is the one to keep (its line says so). */
export function KeepRows({ game, m, p }: { game: GameId; m: ModProblems; p: Problem }) {
  const fix = p.fix!, names = iniNames(fix.inis), merged = / Keep only /.test(p.detail);
  return <>
    <Rows onPick={(ini) => applyFix(game, m, { ...fix, ini })} rows={fix.inis.map((ini, i) => ({ key: ini, name: names[i]!, small: ini, now: t("On now"), label: t("Use this one"), strong: !merged || ini === fix.ini }))} />
    <p className="hint">{merged ? t("The others go off. Undo brings them back") : t("Any of them is fine. The others go off, and Undo brings them back")}</p>
  </>;
}
