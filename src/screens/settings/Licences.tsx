// Settings › About › Licences: what in gachamod other people made, each with the text of its licence, and the tools it
// downloads. Reads THIRD-PARTY-NOTICES.md, which scripts/notices.mjs writes. Owner: SETTINGS area.
import { useEffect, useRef, useState } from "react";
import { Button, Dialog, SearchField, Waiting } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { errorText, shell } from "../../lib/api";
import { t } from "../../lib/i18n";
import { SetRow } from "./parts";
import { findNotices, parseNotices, type Notice, type NoticeSection } from "./notices";

/** The file's sections, and what it says in place of a licence, in the app's language. */
const LABELS: Record<string, string> = {
  "Fix data": t("Fix data"), Fonts: t("Fonts"), Icons: t("Icons"), Translator: t("Translator"), Libraries: t("Libraries"), "Downloaded when used": t("Downloaded when used"),
  "none stated": t("none stated"), "public domain": t("public domain"), "on each fixer's page": t("on each fixer's page"),
};
const label = (s: string) => LABELS[s] ?? s;

export function LicencesRow() {
  const [open, setOpen] = useState(false);
  return (
    <SetRow id="set-licences" label={t("Licences")} hint={t("Data, fonts, icons, and code in gachamod that other people made")}>
      <Button size="sm" icon="file" onClick={() => setOpen(true)}>{t("View")}</Button>
      {open && <Licences onClose={() => setOpen(false)} />}
    </SetRow>
  );
}

function Licences({ onClose }: { onClose: () => void }) {
  const [all, setAll] = useState<NoticeSection[] | null>(null);
  const [query, setQuery] = useState("");
  const [shown, setShown] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    import("../../../THIRD-PARTY-NOTICES.md?raw").then((m) => setAll(parseNotices(m.default))).catch((e) => { toast(errorText(e), true); onClose(); });
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const found = all && findNotices(all, query, label);
  return (
    <Dialog title={t("Licences")} icon="file" size="lg" className="lic" onClose={onClose}>
      <SearchField value={query} onChange={(v) => { setQuery(v); list.current?.scrollTo(0, 0); }} placeholder={t("Search by name or licence")} autoFocus />
      <div className="lic-list" ref={list}>
        {!found && <Waiting what={t("Loading the licences")} />}
        {found?.length === 0 && <p className="hint">{t("Nothing matches")}</p>}
        {found?.map((s) => (
          <section key={s.title}>
            <h3 className="sub-h">{label(s.title)} <span className="muted num">{s.entries.length}</span></h3>
            {s.title === "Downloaded when used" && <p className="hint">{t("These aren't in gachamod's download. gachamod gets them from their makers' pages when you turn them on or a mod needs them.")}</p>}
            <ul>
              {s.entries.map((e) => {
                const key = `${s.title}:${e.name}`;
                return <Entry key={key} notice={e} open={shown === key} onToggle={() => setShown(shown === key ? null : key)} />;
              })}
            </ul>
          </section>
        ))}
      </div>
    </Dialog>
  );
}

function Entry({ notice: e, open, onToggle }: { notice: Notice; open: boolean; onToggle: () => void }) {
  return (
    <li>
      <button type="button" className={`lic-row${open ? " open" : ""}`} aria-expanded={open} onClick={onToggle}>
        <span>{e.name}</span><span className="muted">{label(e.licence)}</span><Icon name="down" />
      </button>
      {open && (
        <div className="lic-more">
          {e.note && <p>{e.note}</p>}
          <Button size="sm" icon="external" onClick={() => void shell.openUrl(e.url).catch((x) => toast(errorText(x), true))} title={t("Opens {url} in your browser", { url: e.url })}>{t("Open page")}</Button>
          {e.texts.map((x) => <pre key={x} className="mono">{x}</pre>)}
        </div>
      )}
    </li>
  );
}
