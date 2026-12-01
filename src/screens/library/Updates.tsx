// Mods' Updates tab: every mod of the game with a newer version on GameBanana, in one list. A row has the mod's
// picture, name and character, the copy you have against the newer file, and a box to select it; every row starts
// selected. Update selected gets the selected ones, Update all every one, and a row's Update button that one. The files
// go through Downloads and the new copy replaces the old one, as everywhere else, so a row leaves the list once the
// update is in. Keys: arrows move between rows, Space selects, Enter opens the details, Ctrl+A selects all or none. On
// a controller, A opens the details and X the mod's menu. The tab shows in the header's switch while any mod has an
// update, and stays while it is open. Owner: LIBRARY area (docs/spec.md, "Library").
import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import type { GameId, GameState, ModEntry } from "../../lib/api";
import { newerFile, updatesAskedAt } from "../../lib/gamebanana";
import { lang, t, tn } from "../../lib/i18n";
import { withoutKeys } from "../../lib/menuHints";
import { useNsfw } from "../../lib/prefs";
import { go } from "../../lib/store";
import { menuHandler, menuFor, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Button, Checkbox, Empty, IconButton, PageHeader, Waiting, timeAgo } from "../../ui/kit";
import { CharLink } from "../../ui/Links";
import { useQueuedMods, useQueueStep } from "../browse/cardQueue";
import { checkForUpdates, getUpdate, openDetails, updateDue, updateInQueue, useUpdating } from "./actions";
import { useCheckingUpdates } from "./data";
import { getUpdates } from "./menus";
import { KindLink } from "./ModCard";
import { Preview } from "./Preview";

/** The mods the tab lists: GameBanana has a newer version. */
export const withUpdates = (mods: ModEntry[]) => mods.filter((m) => m.updateAvailable && !!m.source);

const byName = (a: ModEntry, b: ModEntry) => a.name.localeCompare(b.name, undefined, { sensitivity: "base", numeric: true });
const day = (secs: number) => new Date(secs * 1000).toLocaleDateString(lang, { dateStyle: "medium" });

export function Updates({ game, mods, loaded, failure, tabs }: {
  game: GameState; mods: ModEntry[]; loaded: boolean;
  /** Why the mods can't be listed (no Mods folder ...), shown in place of them. */
  failure: ReactNode | null;
  /** The Mods page switch, first in the header. */
  tabs: ReactNode;
}) {
  const gid = game.id;
  const nsfw = useNsfw();
  const queued = useQueuedMods(gid);
  const checking = useCheckingUpdates(gid);
  const list = useMemo(() => withUpdates(mods).sort(byName), [mods]);
  // every row starts selected, so only the ones taken off are kept (a row that comes later is selected too)
  const [off, setOff] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<"picked" | "all" | null>(null);
  const due = list.filter((m) => updateDue(m, queued));
  const picked = due.filter((m) => !off.has(m.id));
  const going = list.length - due.length;
  const every = due.length > 0 && picked.length === due.length;
  const asked = updatesAskedAt(mods);
  const checkedText = checking ? t("Checking for mod updates") : asked ? t("Checked {when}", { when: timeAgo(asked / 1000) }) : "";

  const flip = (id: string) => setOff((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const flipAll = () => setOff(every ? new Set(due.map((m) => m.id)) : new Set());
  const run = async (which: "picked" | "all") => {
    setBusy(which);
    try { await getUpdates(gid, which === "all" ? due : picked); } finally { setBusy(null); }
  };
  const check = () => void checkForUpdates(gid, mods);

  // a row that leaves (its update is in) hands focus to the row now in its place, so the arrows keep working
  const listRef = useRef<HTMLDivElement>(null);
  const lastFocus = useRef<{ id: string; at: number } | null>(null);
  const rows = () => [...(listRef.current?.querySelectorAll<HTMLElement>(".upd-row") ?? [])];
  useLayoutEffect(() => {
    const f = lastFocus.current;
    if (!f || list.some((m) => m.id === f.id)) return;
    const a = document.activeElement;
    if (a && a !== document.body) return;
    const all = rows();
    all[Math.min(f.at, all.length - 1)]?.focus();
  }, [list]);

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const el = e.target as HTMLElement;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && (el as HTMLInputElement).type !== "checkbox") return;
    if (e.key.toLowerCase() === "a" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); flipAll(); return; }
    if (!el.classList.contains("upd-row")) return;
    const all = rows();
    const i = all.indexOf(el);
    const m = list[i];
    const move = (to: number) => { e.preventDefault(); all[Math.max(0, Math.min(all.length - 1, to))]?.focus(); };
    if (e.key === "ArrowDown") move(i + 1);
    else if (e.key === "ArrowUp") move(i - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(all.length - 1);
    else if (e.key === " ") { e.preventDefault(); if (m && updateDue(m, queued)) flip(m.id); }
    else if (e.key === "Enter") { e.preventDefault(); if (m) openDetails(m); }
  };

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

  const checkTip = t("Looks on GameBanana for newer versions of every mod from there");
  const header = (
    <PageHeader title={t("Mods")} icon="mods"
      sub={failure ? undefined : list.length ? tn(list.length, "{n} mod has an update", "{n} mods have an update") : t("Mods with a newer version on GameBanana")}
      actions={<>
        {tabs}
        {/* the empty page has the same button in the middle */}
        {list.length > 0 && (
          <Button size="sm" variant="ghost" icon="refresh" busy={checking} onClick={check} title={checkTip}>
            {checking ? t("Checking for mod updates") : t("Check for updates")}
          </Button>
        )}
      </>} />
  );

  if (failure) return <>{header}{failure}</>;
  if (!loaded && !mods.length) return <>{header}<Waiting what={t("Reading the Mods folder")} /></>;
  if (!list.length) {
    return (
      <>
        {header}
        <Empty icon="check" title={t("Every mod is up to date")}
          actions={<Button icon="refresh" busy={checking} disabled={!loaded} onClick={check} title={checkTip}>{checking ? t("Checking for mod updates") : t("Check for updates")}</Button>}>
          {asked ? t("Checked {when}. Mods from GameBanana with a newer version show here.", { when: timeAgo(asked / 1000) }) : t("Mods from GameBanana with a newer version show here.")}
        </Empty>
      </>
    );
  }

  return (
    <>
      {header}
      <div className="upd">
        <div className="mod-listbar upd-bar" role="toolbar" aria-label={t("Updates")}>
          <button type="button" role="checkbox" aria-checked={every ? true : picked.length ? "mixed" : false} disabled={!due.length}
            className={`check mod-listbar-all${picked.length ? " on" : ""}`}
            title={every ? t("Select none (Ctrl+A)") : t("Select every mod with an update (Ctrl+A)")} onClick={flipAll}>
            <span className="check-box" aria-hidden="true"><Icon name={picked.length && !every ? "minus" : "check"} /></span>
            <span className="check-t">{picked.length ? t("{n} selected", { n: picked.length }) : t("Select all")}</span>
          </button>
          <Button size="sm" variant="primary" icon="downloads" busy={busy === "picked"} disabled={!picked.length || !!busy}
            title={t("Download the newest version of each selected mod. Downloads shows them, and each new copy replaces the old one")}
            onClick={() => void run("picked")}>{busy === "picked" ? t("Finding files") : t("Update selected ({n})", { n: picked.length })}</Button>
          <Button size="sm" icon="downloads" busy={busy === "all"} disabled={!due.length || !!busy}
            title={t("Download the newest version of every mod with an update")}
            onClick={() => void run("all")}>{busy === "all" ? t("Finding files") : t("Update all ({n})", { n: due.length })}</Button>
          {going > 0 && (
            <Button size="sm" variant="ghost" icon="downloads" onClick={() => go("downloads")} title={t("Getting the new versions. Click to see them in Downloads")}>
              {tn(going, "Downloading {n} update", "Downloading {n} updates")}
            </Button>
          )}
          {checkedText && <span className="hint mod-listbar-n">{checkedText}</span>}
        </div>
        <div ref={listRef} className="upd-list" role="list" aria-label={t("Mods with an update")} onKeyDown={onKey}>
          {list.map((m, i) => {
            const can = updateDue(m, queued);
            return (
              <Row key={m.id} game={gid} mod={m} blur={m.nsfw && nsfw !== "show"} can={can} on={can && !off.has(m.id)}
                onFlip={() => flip(m.id)} onFocus={() => { lastFocus.current = { id: m.id, at: i }; }} menu={() => menu(m)} />
            );
          })}
        </div>
      </div>
    </>
  );
}

/** One mod with an update. A click on the row (not on one of its buttons) opens the details, like Enter. */
function Row({ game, mod, blur, can, on, onFlip, onFocus, menu }: {
  game: GameId; mod: ModEntry; blur: boolean;
  /** The update can be got now (not downloading already), so the row can be selected. */
  can: boolean; on: boolean;
  onFlip: () => void; onFocus: () => void; menu: () => MenuEntry[];
}) {
  const open = (e: MouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button, a, label, input, [role='link']")) return;
    openDetails(mod);
  };
  return (
    <div role="listitem" tabIndex={0} className={`upd-row${on ? " on" : ""}`} data-pad-x data-mod={mod.id}
      title={t("{mod}. Space selects it, Enter opens the details, arrow keys move between mods", { mod: mod.name })}
      onClick={open} onFocus={onFocus} onContextMenu={menuHandler(menu)}>
      <Checkbox checked={on} disabled={!can} onChange={onFlip}
        title={can ? (on ? t("Selected. Click to leave it out of Update selected") : t("Click to include it in Update selected")) : t("The update is downloading already")} />
      <Preview className="upd-img" src={mod.preview} thumb={mod.thumb} blur={blur} icon="mods" />
      <span className="upd-text">
        <span className="upd-name" title={mod.name}>{mod.name}</span>
        <span className="upd-char">{mod.character ? <CharLink game={game} name={mod.character} /> : <KindLink mod={mod} />}</span>
      </span>
      <Versions mod={mod} />
      <span className="upd-a">
        <UpdateButton game={game} mod={mod} />
        <IconButton icon="browse" size="sm" label={t("Open mod page: the update posts, files and comments in Browse")}
          onClick={() => go({ view: "browse", modId: mod.source!.modId })} />
        <IconButton icon="more" size="sm" label={t("More actions (right-click or Shift+F10, X on a controller)")} data-pad-x-target
          onClick={(e) => openMenu(e.currentTarget, menu())} />
      </span>
    </div>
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
