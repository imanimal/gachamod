// Settings › Storage › Mods cleanup: mods a person may want gone, each with why (not turned on for a while, a second
// copy, an older version of a mod installed again, broken), with a tick on each, Select all, and one button that moves
// the ticked ones to the app's trash with Undo. It also holds "Clear unused mods after" (Never, 30, 60, 90 or 180
// days): once a day, a minute after start, the window asks gacha-core (storage/cleanup.rs) for that run
// (`cleanupAtStart`). The first time it finds mods, nothing moves: a toast opens this panel with the list and a
// question, and only a yes lets later runs move mods by themselves. Owner: SYSTEM area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { Badge, Button, Checkbox, IconButton, Panel, Select, Waiting, formatBytes, timeAgo } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { modAdult } from "../library/Preview";
import { useAdult } from "../../lib/adult";
import { ThumbList, ViewSwitch, matchesSearch, useListView, type ThumbItem } from "../library/ThumbList";
import { errorText, library, shell, storage, type CleanupAuto, type CleanupCandidate, type CleanupReason, type GameId, type UnusedSetting } from "../../lib/api";
import { record } from "../../lib/history";
import { allGames, go, goIn } from "../../lib/store";
import { publish, removeMods, searchWords } from "../library/data";
import { gameName, gameShort } from "../../lib/games";
import { t, tb, tn } from "../../lib/i18n";
import { SetRow } from "./parts";
import { useTrashDays } from "./automatic";
import { FolderLine, ListBar, sizeFits, sizeOptions, sortList, sortOptions, useListState, type SizePick } from "./ListTools";

const DAYS = [30, 60, 90, 180];
const shortOf = (game: GameId) => gameShort(allGames().find((g) => g.id === game)) || game;
const nameOf = (game: GameId) => gameName(allGames().find((g) => g.id === game)) || game;

// ── what the panel shows, kept for the session ──

/** `list`: the last look, or the daily run's list waiting for a yes (`ask`). */
interface State { setting: UnusedSetting | null; list: CleanupCandidate[] | null; loading: boolean; error: string | null; ask: CleanupAuto | null; picked: Set<string> }
let state: State = { setting: null, list: null, loading: false, error: null, ask: null, picked: new Set() };
const subs = new Set<() => void>();
const setState = (p: Partial<State>) => { state = { ...state, ...p }; subs.forEach((f) => f()); };
const useCleanup = () => useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => state);

const keyOf = (c: { game: GameId; id: string }) => `${c.game}:${c.id}`;
/** Ticked to start with: everything but mods that are on and favourites. */
const startTicks = (list: CleanupCandidate[]) => new Set(list.filter((c) => !c.enabled && !c.favorite).map(keyOf));

async function loadSetting() {
  try { setState({ setting: await storage.unused() }); } catch (e) { toast(errorText(e), true); }
}

async function look(days: number) {
  if (state.loading) return;
  setState({ loading: true, error: null, ask: null });
  try {
    const list = await storage.cleanupList(days, null);
    setState({ list, picked: startTicks(list) });
  } catch (e) { setState({ error: errorText(e) }); }
  finally { setState({ loading: false }); }
}

/** Put mods the daily run moved back from the trash. */
async function putBack(moved: CleanupAuto["moved"]) {
  for (const { game, change } of moved) {
    const trash = await library.trash(game);
    for (const id of change.removed) {
      const tr = trash.find((x) => x.modId === id);
      if (tr) publish(game, await library.trashRestore(tr.id));
    }
  }
}

let started = false;
/** Once after the window starts: the daily run. Moved mods come with Undo; a first list waits here for a yes. */
export function cleanupAtStart() {
  if (started) return;
  started = true;
  window.setTimeout(() => void (async () => {
    let r: CleanupAuto;
    try { r = await storage.cleanupAuto(); } catch (e) { console.warn("Clear unused mods after:", errorText(e)); return; }
    let moved = r.moved.filter((m) => m.change.removed.length);
    for (const m of moved) publish(m.game, m.change);
    const n = moved.reduce((s, m) => s + m.change.removed.length, 0);
    if (n) {
      record({
        label: tn(n, "Moved {n} mod you hadn't turned on in {days} days to the trash", "Moved {n} mods you hadn't turned on in {days} days to the trash", { days: r.days }),
        undo: () => putBack(moved),
        redo: async () => {
          const next: CleanupAuto["moved"] = [];
          for (const m of moved) {
            const change = await library.remove(m.game, m.change.removed);
            publish(m.game, change);
            next.push({ game: m.game, change });
          }
          moved = next;
        },
      });
      return;
    }
    if (!r.ask || !r.candidates.length) return;
    setState({ ask: r, list: r.candidates, picked: new Set(r.candidates.map(keyOf)) });
    toast(tn(r.candidates.length, "{n} mod wasn't turned on in {days} days. See it before it goes to the trash", "{n} mods weren't turned on in {days} days. See them before they go to the trash", { days: r.days }),
      false, { label: t("Review"), run: () => go({ view: "settings", section: "disk-clean" }) });
  })(), 60_000);
}
cleanupAtStart();

// ── words ──

function reasonText(r: CleanupReason): string {
  switch (r.kind) {
    case "unused": return tn(r.days ?? 0, "Not turned on in {n} day", "Not turned on in {n} days");
    case "copy": return r.detail === "download"
      ? t("The same download as {mod}, which stays. The files differ, so one may have been edited", { mod: r.otherName ?? "" })
      : t("The same files as {mod}, which stays", { mod: r.otherName ?? "" });
    case "older": return t("An older version of {mod}", { mod: r.otherName ?? "" });
    case "broken": return r.detail ? t("Broken: {why}", { why: tb(r.detail) }) : t("Broken");
  }
}

const reasonBadge = (r: CleanupReason) => ({ unused: t("Unused"), copy: t("Copy"), older: t("Older version"), broken: t("Broken") })[r.kind];

type Why = "all" | CleanupReason["kind"];

// ── the panel ──

export function CleanupPanel() {
  const { setting, list, loading, error, ask, picked } = useCleanup();
  const adult = useAdult();
  const trashDays = useTrashDays();
  const [view, setView] = useListView("storage.cleanup");
  const [lookDays, setLookDays] = useState(90);
  const [moving, setMoving] = useState(false);
  const ls = useListState("storage.cleanup", { sort: "size-desc", f: { why: "all" as Why, game: "all", size: "any" as SizePick } });
  useEffect(() => { if (!state.setting) void loadSetting(); }, []);
  const days = ask?.days ?? (setting?.days || lookDays);

  const change = async (v: string) => {
    const n = Number(v);
    try { setState({ setting: await storage.unused(n) }); } catch (e) { toast(errorText(e), true); return; }
    toast(n ? t("Mods you don't turn on for {n} days go to the trash. The first time, you see the list first", { n }) : t("Unused mods stay"));
    if (n) setLookDays(n);
  };

  const words = searchWords(ls.q);
  const all = list ?? [];
  const shown = sortList(all.filter((c) => (ls.f.why === "all" || c.reasons.some((r) => r.kind === ls.f.why)) && (ls.f.game === "all" || c.game === ls.f.game)
    && sizeFits(c.bytes, ls.f.size) && matchesSearch(words, c.name, c.character, nameOf(c.game), c.path, ...c.reasons.map(reasonText))),
    ls.sort, { size: (c) => c.bytes, date: (c) => c.lastOn ?? c.installedAt, name: (c) => c.name });
  // a tick hidden by a filter or the search doesn't count: what moves is what the list shows ticked
  const ticked = shown.filter((c) => picked.has(keyOf(c)));
  const flip = (c: CleanupCandidate) => {
    const n = new Set(picked);
    if (n.has(keyOf(c))) n.delete(keyOf(c)); else n.add(keyOf(c));
    setState({ picked: n });
  };
  const allShownTicked = shown.length > 0 && ticked.length === shown.length;
  const tickAll = (on: boolean) => {
    const n = new Set(picked);
    for (const c of shown) { if (on) n.add(keyOf(c)); else n.delete(keyOf(c)); }
    setState({ picked: n });
  };

  /** The ticked ones go to the trash, a game at a time, each with Undo. A yes to the daily run's list lets it move
   *  mods by itself from then on. */
  const move = async () => {
    if (!ticked.length) return;
    setMoving(true);
    const gone = new Set<string>();
    try {
      for (const g of [...new Set(ticked.map((c) => c.game))]) {
        const ids = new Set(ticked.filter((c) => c.game === g).map((c) => c.id));
        const entries = (await library.list(g)).filter((m) => ids.has(m.id));
        if (!entries.length) continue;
        const ch = await removeMods(g, entries);
        for (const id of ch.removed) gone.add(`${g}:${id}`);
      }
      if (ask) setState({ setting: await storage.unused(ask.days, true) });
    } catch (e) { toast(errorText(e), true); }
    finally { setMoving(false); }
    setState({ ask: null, list: (state.list ?? []).filter((c) => !gone.has(keyOf(c))), picked: new Set([...state.picked].filter((k) => !gone.has(k))) });
  };

  const items: ThumbItem[] = shown.map((c) => {
    const on = picked.has(keyOf(c));
    return {
      key: keyOf(c),
      title: c.name,
      lead: <Checkbox checked={on} onChange={() => flip(c)} title={on ? t("Untick it, so it stays") : t("Tick it, so it goes to the trash")} />,
      sub: <>{[c.character ?? t("No character"), shortOf(c.game), ...c.reasons.map(reasonText)].join(" · ")}<FolderLine path={c.path} /></>,
      meta: <>
        <span className="st-size">{formatBytes(c.bytes)}</span>
        <span title={t("When it was last on")}><Icon name="clock" />{c.enabled ? t("On now") : c.lastOn ? t("On {when}", { when: timeAgo(c.lastOn) }) : t("Added {when}", { when: timeAgo(c.installedAt) })}</span>
      </>,
      badge: <span className="st-why">{c.reasons.map((r) => <Badge key={r.kind} tone={r.kind === "broken" ? "bad" : r.kind === "unused" ? "muted" : "warn"}>{reasonBadge(r)}</Badge>)}</span>,
      picture: { src: c.preview, thumb: c.thumb, blur: adult(modAdult(c)) !== "show" },
      on,
      off: !on,
      open: () => flip(c),
      keys: (e) => {
        if (e.key !== " " || e.ctrlKey || e.metaKey) return false;
        e.preventDefault(); flip(c); return true;
      },
      tip: t("{mod}. Enter, Space, or a click ticks it", { mod: c.name }),
      actions: <>
        <IconButton size="sm" icon="mods" label={t("Show in Mods")} onClick={() => goIn(c.game, { view: "library", modId: c.id })} />
        <IconButton size="sm" icon="folder" label={t("Show in Explorer")} onClick={() => shell.revealPath(c.path).catch((e) => toast(errorText(e), true))} />
      </>,
    };
  });

  const dayOptions = [{ value: "0", label: t("Never") }, ...DAYS.map((d) => ({ value: String(d), label: tn(d, "{n} day", "{n} days") }))];
  const games = [...new Set(all.map((c) => c.game))];
  return (
    <Panel title={t("Mods cleanup")} icon="trash" id="disk-clean" count={list?.length || undefined}
      actions={list && list.length > 0 ? <ViewSwitch value={view} onChange={setView} /> : undefined}>
      <div className="set-rows">
        <SetRow id="set-unused" label={t("Clear unused mods after")}
          tip={t("Mods you haven't turned on for this long go to the trash by themselves, once a day when gachamod starts. Favourites, mods on in a profile, and mods that are on stay. The first time, you see the list and choose")}>
          <Select value={String(setting?.days ?? 0)} options={dayOptions} onChange={(v) => void change(v)} title={t("Clear unused mods after")} />
        </SetRow>
      </div>

      {ask ? (
        <div className="st-ask" role="region" aria-label={t("Unused mods")}>
          <p>{tn(ask.candidates.length, "Clear unused mods after {days} days is on, and {n} mod wasn't turned on in that time. Tick what goes and move it to the trash. After this, unused mods go by themselves.",
            "Clear unused mods after {days} days is on, and {n} mods weren't turned on in that time. Tick what goes and move them to the trash. After this, unused mods go by themselves.", { days: ask.days })}</p>
          <Button size="sm" variant="ghost" onClick={() => setState({ ask: null })} title={t("Nothing moves. The list shows again tomorrow")}>{t("Not now")}</Button>
        </div>
      ) : (
        <div className="st-look">
          {!setting?.days && <Select value={String(lookDays)} options={DAYS.map((d) => ({ value: String(d), label: tn(d, "Not turned on in {n} day", "Not turned on in {n} days") }))}
            onChange={(v) => setLookDays(Number(v))} title={t("How long a mod has to be off to count as unused")} />}
          <Button size="sm" variant={list ? "ghost" : "secondary"} icon={list ? "refresh" : "search"} busy={loading} onClick={() => void look(days)}
            title={t("Lists mods not turned on in that time, copies, older versions, and broken mods")}>{list ? t("Look again") : t("Find mods to clean up")}</Button>
        </div>
      )}
      {trashDays === 0 && list && list.length > 0 && (
        <p className="hint row"><span>{t("Keep removed mods' files is off, so mods moved to the trash lose their files at once. Mods from GameBanana can be downloaded again.")}</span>
          <Button size="sm" variant="ghost" icon="settings" onClick={() => go({ view: "settings", section: "set-trash-days" })} title={t("Opens Settings, Trash and removed mods")}>{t("Keep files")}</Button></p>
      )}

      {error && <p className="hint row"><span>{t("Couldn't look for mods to clean up: {error}", { error })}</span>
        <Button size="sm" icon="refresh" onClick={() => void look(days)}>{t("Try again")}</Button></p>}
      {loading && !list && <Waiting what={t("Looking for mods to clean up")} />}
      {list && (list.length === 0
        ? <p className="hint">{t("Nothing to clean up. Mods you haven't turned on show here once gachamod has seen them off for that long.")}</p>
        : <>
          <ListBar q={ls.q} onQ={ls.setQ} placeholder={t("Search mods, characters, or folders")} sort={ls.sort} onSort={ls.setSort}
            sorts={sortOptions(["size", "date", "name"])} filtered={ls.filtered} onClear={ls.clear} filters={[
              { value: ls.f.why, onChange: (v) => ls.setF("why", v as Why), title: t("Why"), options: [
                { value: "all", label: t("Every reason") }, { value: "unused", label: t("Not turned on") }, { value: "copy", label: t("Copies") },
                { value: "older", label: t("Older versions") }, { value: "broken", label: t("Broken") }] },
              games.length > 1 && { value: ls.f.game, onChange: (v) => ls.setF("game", v), title: t("Game"),
                options: [{ value: "all", label: t("All games") }, ...games.map((g) => ({ value: g, label: nameOf(g) }))] },
              { value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Size") },
            ]} />
          <div className="st-ticks">
            <Checkbox checked={allShownTicked} onChange={tickAll} label={t("Select all")} title={allShownTicked ? t("Unticks every mod in the list") : t("Ticks every mod in the list")} />
            <span className="hint">{ticked.length ? tn(ticked.length, "{n} ticked, {size}", "{n} ticked, {size}", { size: formatBytes(ticked.reduce((s, c) => s + c.bytes, 0)) }) : t("None ticked")}</span>
            <Button size="sm" variant="danger" icon="trash" disabled={!ticked.length} busy={moving} onClick={() => void move()}
              title={t("Moves the ticked mods to the trash. Undo puts them back")}>{t("Move to trash")}</Button>
          </div>
          {items.length
            ? <ThumbList items={items} view={view} label={t("Mods to clean up")} page={20} reset={ls.key} min="12rem" />
            : <p className="hint">{t("No mod matches. Clear filters shows them all again.")}</p>}
        </>)}
    </Panel>
  );
}
