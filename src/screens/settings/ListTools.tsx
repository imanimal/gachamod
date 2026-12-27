// The search, filters and sort over the lists in Settings › Storage (disk space, biggest mods, copies, backups, Mods
// cleanup) and Mods › Trash. Each list keeps its choices under its own id while its screen is open. The filters are the
// app's Selects, like the sort in Mods, so the mouse, the keyboard and a controller reach every one. A row names what
// a person recognises (the mod, its character, a picture) with the folder as a quieter line under it.
// Owner: SYSTEM area.
import { useEffect, useState, type ReactNode } from "react";
import { Button, SearchField, Select } from "../../ui/kit";
import { nameOrder } from "../library/modFilters";
import { t } from "../../lib/i18n";
import { keepOnPage, keptOnPage, useNav } from "../../lib/store";
import "./storage.css";

/** A sort and its direction. */
export type SortChoice = "size-desc" | "size-asc" | "date-desc" | "date-asc" | "name-asc" | "name-desc";

/** The sorts a list offers. `date` names what its date is ("Newest first" reads the same for each). */
export function sortOptions(keys: Array<"size" | "date" | "name">): Array<{ value: SortChoice; label: string }> {
  const out: Array<{ value: SortChoice; label: string }> = [];
  if (keys.includes("size")) out.push({ value: "size-desc", label: t("Biggest first") }, { value: "size-asc", label: t("Smallest first") });
  if (keys.includes("date")) out.push({ value: "date-desc", label: t("Newest first") }, { value: "date-asc", label: t("Oldest first") });
  if (keys.includes("name")) out.push({ value: "name-asc", label: t("Name, A to Z") }, { value: "name-desc", label: t("Name, Z to A") });
  return out;
}

/** The list in the order picked. Ties go by name. */
export function sortList<T>(list: T[], choice: SortChoice, get: { size?: (x: T) => number; date?: (x: T) => number; name: (x: T) => string }): T[] {
  const byName = (a: T, b: T) => nameOrder.compare(get.name(a), get.name(b));
  const [key, dir] = choice.split("-") as ["size" | "date" | "name", "asc" | "desc"];
  const sign = dir === "asc" ? 1 : -1;
  const num = key === "size" ? get.size : key === "date" ? get.date : undefined;
  return [...list].sort((a, b) => (num ? sign * (num(a) - num(b)) || byName(a, b) : sign * byName(a, b)));
}

/** A size filter: any, or over 100 MB, 500 MB or 1 GB. */
export type SizePick = "any" | "100" | "500" | "1024";
export const sizeOptions = (): Array<{ value: SizePick; label: string }> => [
  { value: "any", label: t("Any size") }, { value: "100", label: t("Over 100 MB") }, { value: "500", label: t("Over 500 MB") }, { value: "1024", label: t("Over 1 GB") },
];
export const sizeFits = (bytes: number, pick: SizePick) => pick === "any" || bytes > Number(pick) * 1024 * 1024;

/** An age filter: newer than a week or a month, or older than a month, three months or a year. */
export type AgePick = "any" | "lt7" | "lt30" | "gt30" | "gt90" | "gt365";
export const ageOptions = (): Array<{ value: AgePick; label: string }> => [
  { value: "any", label: t("Any time") }, { value: "lt7", label: t("In the last week") }, { value: "lt30", label: t("In the last month") },
  { value: "gt30", label: t("Over a month ago") }, { value: "gt90", label: t("Over 3 months ago") }, { value: "gt365", label: t("Over a year ago") },
];
export function ageFits(unixSecs: number, pick: AgePick, now = Date.now() / 1000): boolean {
  if (pick === "any") return true;
  const days = (now - unixSecs) / 86_400;
  const n = Number(pick.slice(2));
  return pick.startsWith("lt") ? days <= n : days > n;
}

/** One list's search, sort and filters under `id`, kept while its screen is open (`forgetLists`) and with each step of the history, so
 *  Back finds the list as it was. The sort stays for the session. */
export interface ListState<F extends Record<string, string>> { q: string; sort: SortChoice; f: F }
const kept = new Map<string, ListState<Record<string, string>>>();
const starts = new Map<string, Record<string, string>>();
/** The screen with these lists was left: the next visit shows them whole. */
export function forgetLists(prefix: string) {
  for (const [id, s] of kept) if (id.startsWith(prefix)) kept.set(id, { q: "", sort: s.sort, f: starts.get(id) ?? {} });
}

export function useListState<F extends Record<string, string>>(id: string, start: { sort: SortChoice; f: F }) {
  const [s, setS] = useState<ListState<F>>(() => keptOnPage<ListState<F>>(id) ?? (kept.get(id) as ListState<F> | undefined) ?? { q: "", ...start });
  starts.set(id, start.f);
  const { n: step } = useNav();
  useEffect(() => { keepOnPage(id, s); }, [step, id, s]);
  const put = (next: ListState<F>) => { kept.set(id, next); setS(next); };
  const filtered = (Object.keys(start.f) as Array<keyof F>).some((k) => s.f[k] !== start.f[k]);
  return {
    q: s.q, sort: s.sort, f: s.f, filtered,
    setQ: (q: string) => put({ ...s, q }),
    setSort: (sort: SortChoice) => put({ ...s, sort }),
    setF: <K extends keyof F>(k: K, v: F[K]) => put({ ...s, f: { ...s.f, [k]: v } }),
    /** Every filter and the search back to the start; the sort stays. */
    clear: () => put({ ...s, q: "", f: start.f }),
    /** Changes when the list shown changes, so a paged list starts over. */
    key: `${s.q}|${s.sort}|${Object.values(s.f).join("|")}`,
  };
}

export interface FilterDef { value: string; options: Array<{ value: string; label: string }>; onChange: (v: string) => void; title: string }

/** The bar over a list: the search, the filters, the sort and Clear filters while any is on. `extra` goes at the end.
 *  Without `onQ` it has no search of its own: the page's header holds it (Mods › Trash). */
export function ListBar({ q, onQ, placeholder, filters, sort, sorts, onSort, filtered, onClear, extra }:
  { q: string; onQ?: (v: string) => void; placeholder?: string; filters?: Array<FilterDef | false | null | undefined>; sort: SortChoice;
    sorts: Array<{ value: SortChoice; label: string }>; onSort: (v: SortChoice) => void; filtered?: boolean; onClear?: () => void; extra?: ReactNode }) {
  return (
    <div className="tl-bar st-tools" role="search">
      {onQ && <SearchField value={q} onChange={onQ} placeholder={placeholder}
        onDown={() => (document.activeElement?.closest(".st-tools")?.parentElement?.querySelector<HTMLElement>(".tl-item, .st-row-b, .st-item [tabindex], .st-item button"))?.focus()} />}
      {(filters ?? []).filter((x): x is FilterDef => !!x && x.options.length > 1).map((x) => (
        <Select key={x.title} value={x.value} options={x.options} onChange={x.onChange} title={x.title} />
      ))}
      <Select<SortChoice> value={sort} options={sorts} onChange={onSort} title={t("Sort")} />
      {(filtered || !!q.trim()) && onClear && <Button size="sm" variant="ghost" icon="x" onClick={onClear} title={t("Shows the whole list again")}>{t("Clear filters")}</Button>}
      {extra}
    </div>
  );
}

/** A folder as the quiet line under a row: its last two parts, the whole path in the tip. */
export function FolderLine({ path }: { path: string | null | undefined }) {
  if (!path) return null;
  const sep = path.includes("\\") ? "\\" : "/";
  const parts = path.split(/[\\/]+/).filter(Boolean);
  const short = parts.length > 2 ? `…${sep}${parts.slice(-2).join(sep)}` : path;
  return <span className="st-folder" title={path}>{short}</span>;
}
