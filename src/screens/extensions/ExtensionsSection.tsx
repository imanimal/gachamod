// Settings, Extensions: how many are installed with a way in, and the repo lists for tinkerers. Owner: EXTENSIONS
// area. Settings.tsx shows it after Custom themes.
import { useEffect, useMemo, useState } from "react";
import { DEFAULT_EXT_SOURCE } from "../../lib/api/extensions";
import { extraSources, linkFolder, listedPackages, setExtraSources, sharePackage, updateFor, useExtJobs, useExtensions, useRepos } from "../../lib/extensions";
import { go } from "../../lib/store";
import { shell } from "../../lib/api";
import { Button, IconButton, Panel, TextField, Hint } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { SetRow } from "../settings/parts";
import { ExtensionListsRow } from "../settings/OnlineLookups";
import { DOCS_URL, makeOne } from "./Extensions";
import { t } from "../../lib/i18n";

export function ExtensionsSection() {
  const list = useExtensions();
  const { repos } = useRepos();
  const { zipping } = useExtJobs();
  const listed = useMemo(() => listedPackages(repos), [repos]);
  const n = list?.length ?? 0;
  const updates = (list ?? []).filter((e) => updateFor(e, listed)).length;
  const summary = !n ? undefined
    : updates ? t("{installed} installed, {updates} with an update", { installed: n, updates }) : t("{installed} installed", { installed: n });
  return (
    <Panel title={t("Extensions")} icon="puzzle" id="extensions">
      <div className="set-rows">
        <SetRow id="set-extensions" label={t("Extensions and themes")} hint={summary}>
          <span className="set-btns">
            {n > 0 && <Button variant="ghost" onClick={() => go({ view: "extensions", tab: "installed" })}>{t("Manage")}</Button>}
            <Button icon="puzzle" onClick={() => go({ view: "extensions" })} title={t("Themes and extensions you can install")}>{t("Browse extensions")}</Button>
          </span>
        </SetRow>
        <Sources />
        <ExtensionListsRow id="set-ext-auto" />
        <SetRow id="set-ext-make" label={t("Make your own")} tip={t("A folder with extension.json and an HTML page")}>
          <span className="set-btns">
            <Button icon="wand" onClick={makeOne} title={t("Say what it should do. The chatbot writes it and gachamod checks it")}>{t("Make one")}</Button>
            <Button variant="ghost" icon="help" onClick={() => void shell.openUrl(DOCS_URL)}>{t("How to")}</Button>
            <Button variant="ghost" icon="link" onClick={() => void linkFolder()} title={t("Uses the folder where it is")}>{t("Link a folder")}</Button>
            <Button variant="ghost" icon="upload" busy={zipping} onClick={() => void sharePackage(repos)}
              title={zipping ? t("Zipping the package folder") : t("Zips a package folder and opens the page where you send it in")}>{zipping ? t("Zipping") : t("Share")}</Button>
          </span>
        </SetRow>
      </div>
    </Panel>
  );
}

/** Other repos to list packages from (an index.json each). gachamod's own is always first. */
function Sources() {
  const [list, setList] = useState<string[] | null>(null);
  const [adding, setAdding] = useState("");
  useEffect(() => { void extraSources().then(setList); }, []);
  const save = async (next: string[]) => { setList(next); await setExtraSources(next); };
  const add = async () => {
    const url = adding.trim();
    if (!/^https:\/\/\S+$/.test(url)) { toast(t("Use the https link to the list's index.json"), true); return; }
    setAdding("");
    await save([...(list ?? []), url]);
  };
  return (
    <div className="set-row set-row-col" id="set-ext-sources">
      <span><b><Hint tip={t("Where Extensions finds packages. Add another repo's index.json link to list the packages too")}>{t("Extension lists")}</Hint></b></span>
      <div className="ext-sources">
        <p className="ext-src" title={DEFAULT_EXT_SOURCE}><span>{t("gachamod's list")}</span></p>
        {(list ?? []).map((u) => (
          <p key={u} className="ext-src" title={u}>
            <span>{u}</span>
            <IconButton icon="x" size="sm" label={t("Stop using {url}", { url: u })} onClick={() => void save((list ?? []).filter((x) => x !== u))} />
          </p>
        ))}
        <form className="ext-src-add" onSubmit={(e) => { e.preventDefault(); void add(); }}>
          <TextField value={adding} onChange={setAdding} placeholder="https://.../index.json" mono />
          <Button type="submit" icon="plus" disabled={!adding.trim()} title={adding.trim() ? undefined : t("Write something first")}>{t("Add")}</Button>
        </form>
      </div>
    </div>
  );
}
