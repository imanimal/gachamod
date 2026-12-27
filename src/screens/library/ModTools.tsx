// The row of controls for the mods on All mods and on a character's or a type's screen, and the empty grid when the
// filters leave nothing. What they set lives in modFilters.ts. Owner: LIBRARY area (docs/spec.md, "Library").
import type { ReactNode } from "react";
import { errorText } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { useProgress } from "../../lib/progress";
import { go } from "../../lib/store";
import { useModsFormat } from "../../lib/theme";
import { openPalette } from "../../shell/state";
import { menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { Button, Chip, Empty, IconButton, Segmented, Select, SearchField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import type { ModsView, Sort } from "./modFilters";
import { shuffleOutfits, shuffleWhenPref, type ShuffleWhen } from "./shuffle";

// right-click on Shuffle: when it shuffles by itself, the same choice as in Settings. The menu closes and the button
// doesn't show the choice, so it toasts with Undo
const SHUFFLE_WHEN: Array<[ShuffleWhen, string, string]> = [
  ["off", t("Only when I click Shuffle"), t("Stopped shuffling outfits")],
  ["play", t("At each Play"), t("Shuffling outfits at each Play")],
  ["day", t("Once a day"), t("Shuffling outfits once a day")],
];
const shuffleMenu = (): MenuEntry[] => {
  const cur = shuffleWhenPref.get();
  return [
    { header: t("Shuffle outfits") },
    ...SHUFFLE_WHEN.map(([v, label, done]): MenuEntry => ({ label, checked: cur === v, onClick: () => void shuffleWhenPref.set(v, done, true) })),
    "-",
    { label: t("Shuffle settings"), icon: "settings", onClick: () => go({ view: "settings", section: "set-shuffle" }) },
  ];
};

/** What narrows the mods, in one row: search, then `after` (All mods' filter), All/On/Off, Updates and Favourites while
 *  they have a count, and Update all. */
export function ModTools({ v, placeholder, after }: { v: ModsView; placeholder: string; after?: ReactNode }) {
  const { counts, has, flag, setFlag, due, going, updating } = v;
  // shown while the group has something to show, or while it is the filter that is on
  const flagChips = ([
    { id: "updates", label: t("Updates"), icon: "update", title: t("Mods with a newer version on GameBanana") },
    { id: "favourites", label: t("Favourites"), icon: "star", title: t("Mods you starred") },
  ] as const).filter((f) => has[f.id] || flag === f.id);
  return (
    <>
      <SearchField value={v.search} onChange={v.setSearch} className="library-search" placeholder={placeholder}
        title={t("Finds mods by name, character, tag, or creator. Arrow down or Enter goes to the first match")}
        onEnter={() => document.querySelector<HTMLElement>(".library .mod-grid .mod-card-hit")?.focus()} />
      {v.only && <Chip on icon="x" className="only-chip" count={v.own.length} title={t("Click to show every mod again")} onClick={v.showEvery}>{v.only.name}</Chip>}
      {after}
      <Segmented size="sm" label={t("Show")} value={v.show} onChange={v.setShow}
        options={[
          { value: "all", label: t("All"), title: t("Every mod") },
          { value: "on", label: t("On"), title: t("Mods that are on ({n})", { n: counts.on }) },
          { value: "off", label: t("Off"), title: t("Mods that are off ({n})", { n: counts.off }) },
        ]} />
      {flagChips.map((f) => (
        <Chip key={f.id} className={`flag-chip${f.id === "updates" && due.length ? " news" : ""}`} icon={f.icon} count={counts[f.id]} on={flag === f.id}
          title={flag === f.id ? t("{tip}. Click again for every mod", { tip: f.title }) : f.title}
          onClick={() => setFlag(flag === f.id ? null : f.id)}>{f.label}</Chip>
      ))}
      {flag === "updates" && (due.length > 0 || updating
        ? <Button size="sm" icon="downloads" className="lib-update-all" busy={updating} progress={v.updated} onClick={() => void v.updateAll()}
            title={t("Download the newest version of every mod with an update")}>{t("Update all ({n})", { n: due.length })}</Button>
        : going > 0 && <Button size="sm" variant="ghost" icon="downloads" className="lib-update-all" onClick={() => go("downloads")}
            title={t("Getting the new versions. Click to see them in Downloads")}>{tn(going, "Downloading {n} update", "Downloading {n} updates")}</Button>)}
    </>
  );
}

/** What orders and draws them: sort, grid or list, then Rescan, Shuffle and `end`. Beside the title in All mods, at the
 *  end of the row on a character's or a type's screen. */
export function ModToolsEnd({ v, end, scanning, rescan }: {
  v: ModsView; end?: ReactNode; scanning: boolean; rescan: (quiet?: boolean) => Promise<void>;
}) {
  const format = useModsFormat();
  const { prefs, setPrefs } = v;
  return (
    <>
      <Select<Sort> value={prefs.sort} onChange={(s) => setPrefs({ sort: s })} title={t("Sort mods")}
        options={[{ value: "added", label: t("Recently added") }, { value: "name", label: t("Name") }, { value: "character", label: t("Character") }, { value: "size", label: t("Size") }]} />
      {format !== "rows" && <Segmented size="sm" label={t("Layout")} value={prefs.view} onChange={(view) => setPrefs({ view })}
        options={[{ value: "grid", label: "", icon: "grid", title: t("Grid") }, { value: "list", label: "", icon: "list", title: t("List") }]} />}
      <span className="mods-tools-end">
        <Rescan scanning={scanning} rescan={rescan} />
        <IconButton icon="dice" label={t("Shuffle outfits: turn on one random mod for each character. Right-click to shuffle at each Play")}
          onClick={() => void shuffleOutfits(v.gid).catch((e) => toast(errorText(e), true))} onContextMenu={menuHandler(shuffleMenu)} />
        {end}
      </span>
    </>
  );
}

/** On its own, so a scan's steps draw only this button again. */
function Rescan({ scanning, rescan }: { scanning: boolean; rescan: (quiet?: boolean) => Promise<void> }) {
  const scanFill = useProgress(scanning && "library_scan");
  return (
    <IconButton icon="refresh" className={scanning ? "lib-scanning" : undefined} disabled={scanning} progress={scanFill} onClick={() => void rescan()}
      label={scanning ? t("Reading the Mods folder") : t("Rescan: read the Mods folder again and check for updates")} />
  );
}

/** The empty grid when the filters leave nothing: what clears them, and where else to look. */
export function NoMatch({ v }: { v: ModsView }) {
  const q = v.search.trim();
  return (
    <Empty icon="search" title={t("Nothing matches")}
      actions={<>
        {v.filtersOn && <Button onClick={v.clearFilters}>{t("Clear filters")}</Button>}
        {q && <Button variant="ghost" icon="search" onClick={() => openPalette(q)} title={t("Search pages, settings, GameBanana, and the rest (Ctrl+K)")}>{t("Search everywhere")}</Button>}
      </>} />
  );
}
