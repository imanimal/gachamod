// A search and the mods it leaves, to pick one of them in a dialog: which mod another goes with (SubmodPicker.tsx), which one a
// fixer should run on (fixes/StillWrong.tsx). The search has the focus; Down goes into the list, Enter picks the first
// match. Owner: LIBRARY area.
import { useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { ModEntry } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { t } from "../../lib/i18n";
import { SearchField } from "../../ui/kit";
import { Preview, pictureOf } from "./Preview";
import "./submod.css";

const norm = (s: string) => s.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "");

/** `mods` in the order to show them, null while they load. `current`: the one picked now, which can't be picked again. */
export function ModPickList({ mods, onPick, none, busy, current, tip, badge }: {
  mods: ModEntry[] | null; onPick: (m: ModEntry) => void; none: string; busy?: boolean; current?: string | null; tip?: (m: ModEntry) => string | undefined; badge?: (m: ModEntry) => ReactNode;
}) {
  const [query, setQuery] = useState("");
  const listRef = useRef<HTMLDivElement>(null);
  const adult = useAdult();
  const shown = useMemo(() => {
    const words = norm(query).split(/\s+/).filter(Boolean);
    if (!words.length) return mods ?? [];
    return (mods ?? []).filter((m) => {
      const hay = norm(`${m.name} ${m.character ?? ""} ${m.tags.join(" ")} ${m.source?.submitter ?? ""} ${m.folder}`);
      return words.every((w) => hay.includes(w));
    });
  }, [mods, query]);
  const rows = () => [...(listRef.current?.querySelectorAll<HTMLElement>(".submod-row:not(:disabled)") ?? [])];
  const onListKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const all = rows();
    const i = all.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    const go = (n: number) => { e.preventDefault(); all[n]?.focus(); };
    if (e.key === "ArrowDown") go(Math.min(all.length - 1, i + 1));
    else if (e.key === "ArrowUp") { if (i === 0) { e.preventDefault(); listRef.current?.closest(".dialog")?.querySelector<HTMLInputElement>("input[type=search]")?.focus(); } else go(i - 1); }
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(all.length - 1);
  };
  return <>
    <SearchField value={query} onChange={setQuery} autoFocus placeholder={t("Search mods")}
      onEnter={() => { const first = shown[0]; if (first && query.trim() && first.id !== current) onPick(first); }} onDown={() => rows()[0]?.focus()} />
    <div ref={listRef} className="submod-list" role="listbox" aria-label={t("Mods")} onKeyDown={onListKey}>
      {!mods ? <p className="hint">{t("Loading mods")}</p>
        : !shown.length ? <p className="hint">{query ? t("No mod matches \"{query}\"", { query }) : none}</p>
        : shown.map((m, n) => {
          const first = n === 0 && !!query.trim();
          return (
            <button key={m.id} type="button" role="option" aria-selected={first} className={`submod-row${first ? " is-first" : ""}${m.id === current ? " is-current" : ""}`}
              disabled={busy || m.id === current} title={tip?.(m) ?? m.name} onClick={() => onPick(m)}>
              <Preview className="submod-img" {...pictureOf(m, adult)} icon="mods" />
              <span className="submod-t">
                <span className="submod-name">{m.name}</span>
                <span className="submod-sub hint">{m.character ?? t("No character")}{" · "}{m.enabled ? t("On") : t("Off")}</span>
              </span>
              {badge?.(m)}
              {first && <kbd className="submod-k">{t("Enter")}</kbd>}
            </button>
          );
        })}
    </div>
  </>;
}
