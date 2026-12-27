// The share window's part for a .zip or a folder: whose mod manager it is for, and the folders it will have, before anything is
// written. The names come from the core's fixed tables (pack/folders.rs). Owner: MODTOOLS area.
import type { FolderPlan } from "../../lib/api";
import { oxford } from "../../lib/notes";
import { t, tn } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Badge, Select, Skeleton } from "../../ui/kit";

export function PackFolders({ plan, to, onTo, stale, disabled }: { plan: FolderPlan | null; to: string; onTo: (id: string) => void; stale: boolean; disabled: boolean }) {
  const name = plan?.managers.find((m) => m.id === to)?.name;
  const goes = plan?.left.filter((l) => l.why === "goes").map((l) => l.name) ?? [];
  const code = plan?.left.filter((l) => l.why === "code").map((l) => l.name) ?? [];
  // what to look at comes first
  const rows = plan ? [...plan.rows.filter((r) => !r.sure), ...plan.rows.filter((r) => r.sure)] : [];
  const flat = rows.length > 0 && rows.every((r) => !r.folder);
  const unsure = rows.filter((r) => !r.sure).length;
  return (
    <div className="pack-files">
      {!plan ? <><Skeleton h="2.4rem" /><Skeleton h="6rem" /></> : (
        <>
          <Select label={t("Made for")} value={to} onChange={onTo} disabled={disabled}
            options={[{ value: "", label: t("Any manager, or by hand") }, ...plan.managers.map((m) => ({ value: m.id, label: m.name }))]}
            hint={name ? t("Goes where {manager} keeps the mods.", { manager: name }) : t("Goes into the Mods folder. Also right for a manager that isn't in the list.")} />
          <span className="field-l">{t("Folders")}</span>
          {flat ? <p className="hint">{t("{manager} takes every folder as one mod, so there are none for characters.", { manager: name ?? "" })}</p> : <ul className="pack-folders" aria-label={t("Folders")} aria-busy={stale || undefined}>
            {rows.map((r) => (
              <li key={`${r.folder}|${r.character}`} title={oxford(r.mods, 12)}>
                <span className="pack-from">{r.character ?? t("No character")}</span>
                <Icon name="right" />
                <span className="pack-to"><span>{r.folder || t("No folder")}</span>{!r.sure && <Badge tone="warn" title={t("{manager} has no folder for {character} that gachamod knows of, so the name stays as it is", { manager: name ?? "", character: r.character ?? "" })}>{t("Not on the list")}</Badge>}</span>
                <span className="hint">{tn(r.mods.length, "{n} mod", "{n} mods")}</span>
              </li>
            ))}
          </ul>}
          {unsure > 0 && <p className="hint pack-skip"><Icon name="warn" /> <span className="grow">{tn(unsure, "{n} folder has gachamod's name. {manager} may not know whose mods those are.", "{n} folders have gachamod's names. {manager} may not know whose mods those are.", { manager: name ?? "" })}</span></p>}
          {goes.length > 0 && <p className="hint pack-skip"><Icon name="warn" /> <span className="grow">{t("Stays out, since only gachamod can put the files in place: {names}.", { names: oxford(goes, 5) })}</span></p>}
          {code.length > 0 && <p className="hint pack-skip"><Icon name="warn" /> <span className="grow">{t("Stays out, since {manager} doesn't show programs: {names}.", { manager: name ?? "", names: oxford(code, 5) })}</span></p>}
        </>
      )}
    </div>
  );
}
