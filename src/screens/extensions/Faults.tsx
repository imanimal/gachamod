// What went wrong in the page of a package someone is making: script errors, files that didn't load, and calls gachamod
// refused, above the page. One made here goes back to the chatbot with one press. Owner: EXTENSIONS area.
import type { InstalledExt } from "../../lib/api";
import { askAi } from "../../lib/ai";
import { t, tb, tn } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Button, IconButton } from "../../ui/kit";
import { toast } from "../../ui/toast";

/** `where`: "page.js:12" or the call ("gachamod.setMods"). */
export interface Fault { text: string; where: string }
export const faultText = (list: Fault[]) => list.map((f) => (f.where ? `${f.text} (${f.where})` : f.text)).join("\n");

export function Faults({ ext, faults, onClear }: { ext: InstalledExt; faults: Fault[]; onClear: () => void }) {
  const copy = async () => {
    try { await navigator.clipboard.writeText(faultText(faults)); toast(t("Copied the problems")); }
    catch { toast(t("Couldn't copy. Select the text and press Ctrl+C"), true); }
  };
  return (
    <div className="note t-warn ext-faults" role="status">
      <Icon name="warn" />
      <div>
        <b>{tn(faults.length, "The page had a problem", "The page had {n} problems")}</b>
        <ul className="selectable">{faults.slice(0, 5).map((f) => <li key={f.text}>{tb(f.text)}{f.where && <span className="hint"> {f.where}</span>}</li>)}</ul>
        {faults.length > 5 && <p className="hint">{t("and {n} more", { n: faults.length - 5 })}</p>}
        <div className="row">
          {ext.made && <Button size="sm" variant="primary" icon="wand" title={t("Sends the problems and the extension's files back to the chatbot")}
            onClick={() => askAi({ kind: "extension", ext: ext.id, problem: faultText(faults) })}>{t("Fix this")}</Button>}
          <Button size="sm" variant="ghost" icon="copy" onClick={() => void copy()}>{t("Copy")}</Button>
        </div>
      </div>
      <IconButton icon="x" size="sm" label={t("Hide the problems")} onClick={onClear} />
    </div>
  );
}
