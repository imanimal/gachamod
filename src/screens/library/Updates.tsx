// Mods' Updates tab: every mod of the game with a newer version on GameBanana, in one list. A row has the mod's
// picture, name and character, the copy you have against the newer file, and a box to select it; every row starts
// selected. Update selected gets the selected ones, Update all every one, and a row's Update button that one. The files
// go through Downloads and the new copy replaces the old one, as everywhere else, so a row leaves the list once the
// update is in. Keys: arrows move between rows, Space selects, Enter opens the details, Ctrl+A selects all or none. On
// a controller, A opens the details and X the mod's menu. The tab shows in the header's switch while any mod has an
// update, and stays while it is open. Owner: LIBRARY area (docs/spec.md, "Library").
import { useMemo, useRef, useState, type ReactNode } from "react";
import { useSelectAllKey } from "../../ui/selectAll";
import { errorText, type GameId, type GameState, type ModEntry } from "../../lib/api";
import { UPDATE_CHECK, newerFile, updatable, updatesAskedAt } from "../../lib/gamebanana";
import { lang, t, tn } from "../../lib/i18n";
import { withoutKeys } from "../../lib/menuHints";
import { useAdult } from "../../lib/adult";
import { useProgress } from "../../lib/progress";
import { go } from "../../lib/store";
import { menuFor, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Button, Checkbox, Empty, IconButton, PageHeader, SearchField, Waiting, timeAgo } from "../../ui/kit";
import { CharLink } from "../../ui/Links";
import { useQueuedMods, useQueueStep } from "../browse/cardQueue";
import { checkForUpdates, getUpdate, openDetails, updateDue, updateInQueue, useUpdating } from "./actions";
import { partlyChecked, searchWords, useCheckingUpdates, useLastCheck } from "./data";
import { getUpdates } from "./menus";
import { KindLink } from "./ModCard";
import { modAdult } from "./Preview";
import { nameOrder } from "./modFilters";
import { ThumbList, ViewSwitch, matchesSearch, useListView, type ThumbItem } from "./ThumbList";

/** The mods the tab lists: GameBanana has a newer version. */
export const withUpdates = (mods: ModEntry[]) => mods.filter((m) => m.updateAvailable && !!m.source);

const byName = (a: ModEntry, b: ModEntry) => nameOrder.compare(a.name, b.name);
const day = (secs: number) => new Date(secs * 1000).toLocaleDateString(lang, { dateStyle: "medium" });

export function Updates({ game, mods, loaded, failure, tabs }: {
  game: GameState; mods: ModEntry[]; loaded: boolean;
  /** Why the mods can't be listed (no Mods folder ...), shown in place of them. */
  failure: ReactNode | null;
  /** The Mods page switch, first in the header. */
  tabs: ReactNode;
}) {
  const gid = game.id;
  const adult = useAdult();
  const queued = useQueuedMods(gid);
  const checking = useCheckingUpdates(gid);
  const checkFill = useProgress(checking && UPDATE_CHECK);
  const every_ = useMemo(() => withUpdates(mods).sort(byName), [mods]);
  const [q, setQ] = useState("");
  const [view, setView] = useListView("mods.updates");
  // a search narrows the list, and Update selected and Update all act on what it shows
  const words = searchWords(q);
  const list = every_.filter((m) => matchesSearch(words, m.name, m.character));
  // every row starts selected, so only the ones taken off are kept (a row that comes later is selected too)
  const [off, setOff] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<"picked" | "all" | null>(null);
  // how many of the mods asked about are done, for the fill on the busy button
  const [done, setDone] = useState<number | null>(null);
  const due = list.filter((m) => updateDue(m, queued));
  const picked = due.filter((m) => !off.has(m.id));
  const going = list.length - due.length;
  const every = due.length > 0 && picked.length === due.length;
  const asked = updatesAskedAt(mods);
  const last = useLastCheck(gid);
  const tracked = useMemo(() => mods.filter(updatable).length, [mods]);
  const checkedText = checking ? t("Checking for mod updates") : asked ? t("Checked {when}", { when: timeAgo(asked / 1000) }) : "";

  const flip = (id: string) => setOff((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const flipAll = () => setOff(every ? new Set(due.map((m) => m.id)) : new Set());
  const run = async (which: "picked" | "all") => {
    setBusy(which);
    try { await getUpdates(gid, which === "all" ? due : picked, (n, of) => setDone(n / of)); } finally { setBusy(null); setDone(null); }
  };
  const check = () => void checkForUpdates(gid, mods);

  // Ctrl+A from anywhere on the page selects them all, or none when all are (ui/selectAll.ts)
  const listBox = useRef<HTMLDivElement>(null);
  useSelectAllKey(listBox, due.length ? flipAll : null);

  /** The mod's menu with selecting first. Enter opens the details here too, so that key hint stays. */
  const menu = (m: ModEntry): MenuEntry[] => {
    const can = updateDue(m, queued), on = can && !off.has(m.id);
    return [
      can && { label: on ? t("Unselect") : t("Select"), icon: "select", keys: "Space", onClick: () => flip(m.id) },
      due.length > 1 && { label: every ? t("Select none") : t("Select all"), icon: "select", keys: "Ctrl+A", onClick: flipAll },
      { label: t("Open mod page"), icon: "browse", title: t("The mod's page in Browse, with the update posts"), onClick: () => go({ view: "browse", modId: m.source!.modId }) },
      "-",
      ...withoutKeys(menuFor("mod", { game: gid, mod: m }), ["Enter"]),
    ];
  };

  /** One mod with an update. A click on it (not on one of its buttons) opens the details, like Enter. */
  const itemOf = (m: ModEntry): ThumbItem => {
    const can = updateDue(m, queued), on = can && !off.has(m.id);
    return {
      key: m.id,
      title: m.name,
      tip: t("{mod}. Space selects it, Enter opens the details", { mod: m.name }),
      on,
      open: () => openDetails(m),
      keys: (e) => { if (e.key !== " ") return false; e.preventDefault(); if (can) flip(m.id); return true; },
      menu: () => menu(m),
      lead: <Checkbox checked={on} disabled={!can} onChange={() => flip(m.id)}
        title={can ? (on ? t("Selected. Click to leave it out of Update selected") : t("Click to include it in Update selected")) : t("The update is downloading already")} />,
      picture: { src: m.preview, thumb: m.thumb, blur: adult(modAdult(m)) !== "show" },
      sub: m.character ? <CharLink game={gid} name={m.character} /> : <KindLink mod={m} />,
      meta: <Versions mod={m} />,
      actions: <>
        <UpdateButton game={gid} mod={m} />
        <IconButton icon="browse" size="sm" label={t("Open mod page in Browse")}
          onClick={() => go({ view: "browse", modId: m.source!.modId })} />
      </>,
    };
  };

  const checkTip = t("Looks on GameBanana for newer versions of every mod from there");
  const header = (
    <PageHeader title={t("Mods")} icon="mods"
      sub={failure ? undefined : every_.length ? tn(every_.length, "{n} mod has an update", "{n} mods have an update") : t("Mods with a newer version on GameBanana")}
      actions={<>
        {tabs}
        {/* the empty page has the same button in the middle */}
        {every_.length > 0 && (
          <Button size="sm" variant="ghost" icon="refresh" busy={checking} progress={checkFill} onClick={check} title={checkTip}>
            {checking ? t("Checking for mod updates") : t("Check for updates")}
          </Button>
        )}
        {every_.length > 0 && <SearchField value={q} onChange={setQ} placeholder={t("Search updates")} className="library-search" />}
        {every_.length > 0 && <ViewSwitch value={view} onChange={setView} />}
      </>} />
  );

  if (failure) return <>{header}{failure}</>;
  if (!loaded && !mods.length) return <>{header}<Waiting what={t("Reading the Mods folder")} /></>;
  if (!every_.length) {
    const checkButton = (label: string) => (
      <Button icon="refresh" busy={checking} progress={checkFill} disabled={!loaded} onClick={check} title={checkTip}>{checking ? t("Checking for mod updates") : label}</Button>
    );
    // "up to date" only after a check GameBanana answered for every mod
    const empty = !tracked
      ? <Empty icon="update" title={t("None of your mods are from GameBanana")}>{t("Mods from GameBanana with a newer version show here.")}</Empty>
      : checking
        ? <Waiting what={tn(tracked, "Checking {n} mod on GameBanana", "Checking {n} mods on GameBanana")} />
      : last && last.tracked && last.failed >= last.tracked
        ? <Empty icon="warn" title={t("Couldn't check for updates")} actions={checkButton(t("Try again"))}>{errorText(last.error)}</Empty>
      : last?.failed
        ? <Empty icon="update" title={t("No updates found yet")} actions={checkButton(t("Check for updates"))}>{partlyChecked(last)}</Empty>
      : asked
        ? <Empty icon="check" title={t("Every mod is up to date")} actions={checkButton(t("Check for updates"))}>
            {t("Checked {when}", { when: timeAgo(asked / 1000) })}
          </Empty>
        : <Empty icon="update" title={t("No updates found yet")} actions={checkButton(t("Check for updates"))}>{t("Mods from GameBanana with a newer version show here.")}</Empty>;
    return <>{header}{empty}</>;
  }

  return (
    <>
      {header}
      <div className={view === "grid" ? "upd is-grid" : "upd"}>
        <div className="mod-listbar upd-bar" role="toolbar" aria-label={t("Updates")}>
          <button type="button" role="checkbox" aria-checked={every ? true : picked.length ? "mixed" : false} disabled={!due.length}
            className={`check mod-listbar-all${picked.length ? " on" : ""}`}
            title={every ? t("Select none (Ctrl+A)") : t("Select every mod with an update (Ctrl+A)")} onClick={flipAll}>
            <span className="check-box" aria-hidden="true"><Icon name={picked.length && !every ? "minus" : "check"} /></span>
            <span className="check-t">{picked.length ? t("{n} selected", { n: picked.length }) : t("Select all")}</span>
          </button>
          <Button size="sm" variant="primary" icon="downloads" busy={busy === "picked"} progress={done} disabled={!picked.length || !!busy}
            title={t("Download the newest version of each selected mod")}
            onClick={() => void run("picked")}>{busy === "picked" ? t("Finding files") : t("Update selected ({n})", { n: picked.length })}</Button>
          <Button size="sm" icon="downloads" busy={busy === "all"} progress={done} disabled={!due.length || !!busy}
            title={t("Download the newest version of every mod with an update")}
            onClick={() => void run("all")}>{busy === "all" ? t("Finding files") : t("Update all ({n})", { n: due.length })}</Button>
          {going > 0 && (
            <Button size="sm" variant="ghost" icon="downloads" onClick={() => go("downloads")} title={t("Getting the new versions. Click to see them in Downloads")}>
              {tn(going, "Downloading {n} update", "Downloading {n} updates")}
            </Button>
          )}
          {checkedText && <span className="hint mod-listbar-n">{checkedText}</span>}
        </div>
        {list.length
          ? <div ref={listBox}><ThumbList items={list.map(itemOf)} view={view} label={t("Mods with an update")} min="13rem" /></div>
          : <p className="hint">{t("No mod matches the search.")}</p>}
      </div>
    </>
  );
}

/** The copy you have (version and the date of its file) against the newer file the update check found. */
function Versions({ mod }: { mod: ModEntry }) {
  const ver = mod.version ? `v${mod.version.replace(/^v/i, "")}` : null;
  const uploaded = mod.source?.remoteUpdated || null;
  const mine = day(uploaded ?? mod.installedAt);
  const mineTip = uploaded
    ? (ver ? t("You have {version}, uploaded {date}", { version: ver, date: mine }) : t("You have the file uploaded {date}", { date: mine }))
    : (ver ? t("You have {version}, installed {date}", { version: ver, date: mine }) : t("You installed it {date}", { date: mine }));
  const newer = newerFile(mod);
  const newTip = !newer ? t("GameBanana has a newer file")
    : newer.name ? t("Newer file on GameBanana: {file}, uploaded {date}", { file: newer.name, date: day(newer.added) })
    : t("Newer file on GameBanana, uploaded {date}", { date: day(newer.added) });
  return (
    <span className="upd-ver">
      <span className="upd-mine" title={mineTip}>{ver && <span className="upd-v">{ver}</span>}{mine}</span>
      <Icon name="right" />
      <span className="upd-new" title={newTip}>{newer ? day(newer.added) : t("Newer file")}</span>
    </span>
  );
}

/** A row's Update button, or what the download queue is doing with the update once it's going. */
function UpdateButton({ game, mod }: { game: GameId; mod: ModEntry }) {
  const step = useQueueStep(game, mod.source?.modId ?? 0);
  const finding = useUpdating(mod.id);
  if (step) {
    const q = updateInQueue(step);
    return <Button size="sm" variant="ghost" icon={q.icon} onClick={q.run} title={q.title}>{q.label}</Button>;
  }
  return (
    <Button size="sm" icon="downloads" busy={finding} onClick={() => void getUpdate(game, mod)}
      title={finding ? t("Finding the newer file on GameBanana") : t("Download the newest version")}>{finding ? t("Finding file") : t("Update")}</Button>
  );
}
