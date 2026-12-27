// "Which one do you want?" before the download, for a page whose files are editions of one mod (lib/editions.ts). Closing it installs
// nothing. Owner: BROWSE area.
import { useEffect, useState } from "react";
import { banLine } from "../../lib/banReports";
import { onAskEdition, type EditionFile } from "../../lib/editions";
import type { GbFile, GbMod } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Button, Dialog, formatBytes } from "../../ui/kit";
import "./edition-ask.css";

interface Asked { mod: GbMod; of: EditionFile[]; pick: (f: GbFile) => void; drop: () => void }

export function EditionAsk() {
  const [asked, setAsked] = useState<Asked | null>(null);
  useEffect(() => {
    onAskEdition((mod, of) => new Promise((pick, no) => {
      const drop = () => no(new DOMException("Aborted", "AbortError"));
      // one question at a time: the one before counts as closed
      setAsked((was) => { was?.drop(); return { mod, of, pick, drop }; });
    }));
    return () => onAskEdition(null);
  }, []);
  if (!asked) return null;
  return <Ask key={asked.mod.id} {...asked} onDone={() => setAsked(null)} />;
}

function Ask({ mod, of, pick, drop, onDone }: Asked & { onDone: () => void }) {
  const [at, setAt] = useState(0);
  const ban = banLine({ gbId: mod.id, name: mod.name, program: false });
  const close = () => { drop(); onDone(); };
  return (
    <Dialog icon="layers" title={t("Which one of {name}?", { name: mod.name })} onClose={close} footer={<>
      <span className="sp" />
      <Button variant="ghost" onClick={close}>{t("Cancel")}</Button>
      <Button variant="primary" icon="install" onClick={() => { pick(of[at]!.file); onDone(); }}>{t("Install this one")}</Button>
    </>}>
      <div className="gb-ed" role="radiogroup" aria-label={t("Which one of {name}?", { name: mod.name })}>
        {of.map((e, i) => (
          <button key={e.file.id} type="button" role="radio" aria-checked={i === at} className={`card gb-ed-o${i === at ? " sel" : ""}`} onClick={() => setAt(i)}>
            <span className="gb-ed-mark" aria-hidden="true">{i === at && <Icon name="check" />}</span>
            <span className="gb-ed-t">
              <b>{e.name}</b>
              <span>{e.about}</span>
              <span className="hint mono">{e.file.name}, {formatBytes(e.file.size)}</span>
            </span>
          </button>
        ))}
      </div>
      {ban && <p className="hint gb-ed-ban"><Icon name="warn" /> {ban}</p>}
    </Dialog>
  );
}
