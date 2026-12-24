// MODTOOLS panels: conflicts and key clashes for Mods' Problems tab (library/Problems.tsx, which also shows the
// Problems panel exported here), and hash lookup and .gmod files for Settings. The tab's search and filters
// (problemFilter.ts) narrow the conflicts and clashes shown; the red count on Mods still counts them all. Owner:
// MODTOOLS area.
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { inTauri } from "../../lib/tauri";
import { useProgress } from "../../lib/progress";
import { currentGame, emitApp, onApp, useGame, useGames } from "../../lib/store";
import {
  dialogs, errorKind, errorText, library, modKeys, modtools, PACK_EXTS, shell, type ConflictGroup, type HashHit, type KeyClash, type KeyEdit,
  type ModSkip, type OnScreenMod,
} from "../../lib/api";
import { aiShown, askAi, useAiShow } from "../../lib/ai";
import { gameShort } from "../../lib/games";
import { t, tb, tn } from "../../lib/i18n";
import { Badge, Button, Empty, Panel, Skeleton, TextField, Waiting } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { KeyChip, keysChanged, onKeysChanged, recordBackups, recordEdit } from "../../ui/KeyEditor";
import { toast } from "../../ui/toast";
import { oxford } from "../../lib/notes";
import { jsonPref } from "../../lib/prefs";
import { conflictKey, dropShared, ignoreConflict, ignoreConflicts, setProblemsCount, turnOff } from "./toolsBadge";
import { SharedParts } from "./ModInsides";
import "./modtools.css";
import { ModLink } from "./ModLink";
import { filtering, filterWords, showsPanel, textMatches, useProblemFilter } from "./problemFilter";
import { clashLineKeys } from "./clashKeys";

/** Skipped mods grouped by why, so one reason is said once. */
function byReason(list: ModSkip[]): Array<[string, string[]]> {
  const m = new Map<string, string[]>();
  for (const s of list) m.set(s.reason, [...(m.get(s.reason) ?? []), s.name]);
  return [...m];
}

function useMounted() {
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  return live;
}

/** Load a list for the current game; Todo (a part not built yet) quietly gives an empty list. A load that fails keeps
 *  the last list for this game and says why in `error`, so a failed check never reads as "nothing found". */
/** `loading` is true until the latest load (the first, or one asked for by `reload`) answers. */
function useGameList<T>(load: (game: string) => Promise<T[]>): { game: string | null; list: T[] | null; error: string | null; loading: boolean; reload: () => void; change: (f: (list: T[]) => T[]) => void } {
  const game = useGame()?.id ?? null;
  const [tick, setTick] = useState(0);
  // the load that answered last, so a reload still running shows while the old list stays up
  const [state, setState] = useState<{ game: string | null; list: T[] | null; error: string | null; tick: number }>({ game: null, list: null, error: null, tick: -1 });
  const loadRef = useRef(load);
  loadRef.current = load;
  useEffect(() => {
    if (!game) return;
    let live = true;
    loadRef.current(game)
      .then((list) => { if (live) setState({ game, list, error: null, tick }); })
      .catch((e) => {
        if (!live) return;
        if (errorKind(e) === "todo") setState({ game, list: [], error: null, tick });
        else setState((s) => ({ game, list: s.game === game ? s.list : null, error: errorText(e), tick }));
      });
    return () => { live = false; };
  }, [game, tick]);
  const reload = useCallback(() => setTick((n) => n + 1), []);
  // what a click did shows at once; the load after it says the rest
  const change = useCallback((f: (list: T[]) => T[]) => setState((s) => (s.list ? { ...s, list: f(s.list) } : s)), []);
  const mine = state.game === game;
  return { game, list: mine ? state.list : null, error: mine ? state.error : null, loading: !!game && (!mine || state.tick !== tick), reload, change };
}

/** A check that failed: why, and a way to run it again. With a list from an earlier check, a line above that list. */
function Failed({ error, stale, busy, progress, retry }: { error: string; stale: boolean; busy: boolean; progress?: number | null; retry: () => void }) {
  return stale
    ? <p className="hint tp-error">{t("Couldn't check the mods again: {error}. This list is from the last check.", { error })}</p>
    : <Empty icon="warn" title={t("Couldn't check the mods")} actions={<Button icon="refresh" busy={busy} progress={progress} onClick={retry}>{t("Try again")}</Button>}>{error}</Empty>;
}

/** "Couldn't read it" -> "couldn't read it", for a reason after a colon. */
const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
/** How many mods a key clash has. */
const modCount = (c: KeyClash) => { const n = new Set(c.keys.map((k) => k.modId)).size; return tn(n, "{n} mod", "{n} mods"); };

const Loading = ({ what }: { what: string }) => <Waiting what={what} className="tp-loading"><Skeleton h="2.6rem" /><Skeleton h="2.6rem" /></Waiting>;

// ── conflicts ──

const sameMods = (a: ConflictGroup, b: ConflictGroup) => a.mods.length === b.mods.length && a.mods.every((m, i) => m.modId === b.mods[i]!.modId);

export function ConflictsPanel() {
  const { game, list, error, loading, reload, change } = useGameList<ConflictGroup>(modtools.conflicts);
  const checked = useProgress("conflicts_scan");
  const [busy, setBusy] = useState<string | null>(null);
  const live = useMounted();
  const filter = useProblemFilter();
  const all = list?.filter((g) => !g.ignored) ?? null;
  useEffect(() => { if (game && all) setProblemsCount(game, "conflicts", all.map(conflictKey)); }, [game, list]); // eslint-disable-line react-hooks/exhaustive-deps
  // what the tab's search keeps: a character, a mod's name, or a shared part's name
  const words = filterWords(filter);
  const hit = (g: ConflictGroup) => textMatches(words, [g.character, ...g.mods.map((m) => m.name), ...(g.mods[0]?.parts ?? [])]);
  const shown = all?.filter(hit) ?? null;
  const ignored = filtering(filter) ? [] : list?.filter((g) => g.ignored) ?? [];
  // Undo and changes made elsewhere (a mod's details) show here too
  useEffect(() => onApp((e) => { if (e.type === "library-refresh" && e.game === game) reload(); }), [game, reload]);

  /** `then`: what the list says once it is done. */
  const act = (tag: string, job: () => Promise<unknown>, then?: (list: ConflictGroup[]) => ConflictGroup[]) => {
    setBusy(tag);
    job()
      .then(() => { if (live.current) { if (then) change(then); reload(); } })
      .catch((e) => toast(errorText(e), true))
      .finally(() => { if (live.current) setBusy(null); });
  };
  const keep = (g: ConflictGroup, keepId: string) => {
    if (!game) return;
    const others = g.mods.filter((m) => m.modId !== keepId);
    act(keepId, () => turnOff(game, others.map((m) => m.modId), others.map((m) => m.name)).then(() => emitApp({ type: "library-refresh", game })), (l) => l.filter((x) => !sameMods(x, g)));
  };
  const ids = (g: ConflictGroup) => g.mods.map((m) => m.modId);
  const names = (g: ConflictGroup) => g.mods.map((m) => m.name);

  if (!showsPanel(filter, "conflicts")) return null;
  return (
    <Panel id="conflicts" title={t("Conflicts")} icon="conflict" className="tp tp-conflicts" count={shown ? shown.length : undefined}
      actions={<>
        {shown && shown.length > 1 && (
          <Button size="sm" variant="ghost" icon="hide" busy={busy === "i:all"} disabled={!!busy}
            title={t("Stop listing every conflict here. Nothing in the mods changes, and they move to Ignored below")}
            onClick={() => game && act("i:all", () => ignoreConflicts(game, shown.map(ids)), (l) => l.map((x) => (shown.some((g) => sameMods(x, g)) ? { ...x, ignored: true } : x)))}>{t("Ignore all")}</Button>
        )}
        <Button size="sm" variant="ghost" icon="refresh" onClick={reload} busy={loading} progress={checked} disabled={!list && !error}
          title={loading ? t("Looking for mods that clash") : t("Look for conflicts again")}>{loading ? t("Checking…") : t("Check again")}</Button>
      </>}>
      {error && <Failed error={error} stale={!!list} busy={loading} progress={checked} retry={reload} />}
      {!shown ? !error && <Loading what={t("Looking for mods that clash")} /> : shown.length === 0 && filtering(filter) ? (
        <p className="tp-none muted">{t("Nothing here matches the search and filters.")}</p>
      ) : shown.length === 0 ? (
        <p className="tp-none muted">{ignored.length ? t("No conflicts between the mods that are on, apart from the ones you ignore.") : t("No conflicts between the mods that are on.")}</p>
      ) : (
        <ul className="tp-list tp-conflict-list">
          {shown.map((g) => {
            const key = ids(g).join(",");
            return (
              <li key={key} className="tp-conflict">
                <div className="tp-conflict-h row">
                  {g.character && <span className="tp-conflict-char">{g.character}</span>}
                  <span className="grow"><SharedParts n={g.hashes.length} parts={g.mods[0]?.parts ?? g.hashes} /></span>
                  <Button size="sm" variant="ghost" icon="hide" busy={busy === `i:${key}`} disabled={!!busy}
                    title={t("Stop listing this conflict. Nothing in the mods changes, and it moves to Ignored below")}
                    onClick={() => game && act(`i:${key}`, () => ignoreConflict(game, ids(g), names(g)), (l) => l.map((x) => (sameMods(x, g) ? { ...x, ignored: true } : x)))}>{t("Ignore")}</Button>
                </div>
                <ul className="tp-conflict-mods">
                  {g.mods.map((m) => {
                    const others = oxford(g.mods.filter((o) => o.modId !== m.modId).map((o) => o.name));
                    return (
                      <li key={m.modId} className="tp-conflict-mod row">
                        <ModLink game={game} modId={m.modId} name={m.name} className="grow" />
                        <Button size="sm" variant="ghost" busy={busy === `d:${m.modId}`} disabled={!!busy}
                          title={tn(g.hashes.length, "Take the {n} shared part out of {mod}'s files, so {others} shows it and {mod} keeps the rest. Undo puts it back",
                            "Take the {n} shared parts out of {mod}'s files, so {others} shows them and {mod} keeps the rest. Undo puts them back", { mod: m.name, others })}
                          onClick={() => game && act(`d:${m.modId}`, () => dropShared(game, m.modId, g.hashes))}>{t("Remove from this mod")}</Button>
                        <Button size="sm" busy={busy === m.modId} disabled={!!busy} title={t("Keep {name} on and turn {others} off", { name: m.name, others })}
                          onClick={() => keep(g, m.modId)}>{t("Keep this one")}</Button>
                      </li>
                    );
                  })}
                </ul>
              </li>
            );
          })}
        </ul>
      )}
      {ignored.length > 0 && (
        <details className="tp-ignored">
          <summary className="hint">{t("Ignored ({n})", { n: ignored.length })}</summary>
          <ul className="tp-list">
            {ignored.map((g) => {
              const key = ids(g).join(",");
              return (
                <li key={key} className="tp-conflict-mod row">
                  <span className="grow">{oxford(names(g))} <span className="hint">({tn(g.hashes.length, "{n} shared part", "{n} shared parts")})</span></span>
                  <Button size="sm" variant="ghost" busy={busy === `u:${key}`} disabled={!!busy} title={t("Warn about these mods again")}
                    onClick={() => game && act(`u:${key}`, () => ignoreConflict(game, ids(g), names(g), false), (l) => l.map((x) => (sameMods(x, g) ? { ...x, ignored: false } : x)))}>{t("Stop ignoring")}</Button>
                </li>
              );
            })}
          </ul>
        </details>
      )}
    </Panel>
  );
}

// ── key clashes ──

/** Key clashes the user chose to ignore, by game. A clash is its key plus the mods sharing it, so another mod joining
 *  it shows it again. */
const ignoredClashesPref = jsonPref<Record<string, string[]>>("keyClashes.ignored", {});
const clashKey = (c: KeyClash) => `${c.label}|${[...new Set(c.keys.map((k) => k.modId))].sort().join("+")}`;
const clashNames = (c: KeyClash) => oxford([...new Set(c.keys.map((k) => k.name))]);
function ignoreClash(game: string, c: KeyClash, on: boolean) {
  const all = { ...ignoredClashesPref.get() };
  const k = clashKey(c);
  const now = (all[game] ?? []).filter((x) => x !== k);
  all[game] = on ? [...now, k] : now;
  if (!all[game]!.length) delete all[game];
  // the clash moves between the list and Ignored, so the toast with Undo stays
  void ignoredClashesPref.set(all, on ? t("Ignored the {key} clash", { key: c.label }) : t("Showing the {key} clash again", { key: c.label }), true);
}
/** Ignore every clash listed, as one Undo step. */
function ignoreClashes(game: string, list: KeyClash[]) {
  const all = { ...ignoredClashesPref.get() };
  all[game] = [...new Set([...(all[game] ?? []), ...list.map(clashKey)])];
  void ignoredClashesPref.set(all, tn(list.length, "Ignored {n} key clash", "Ignored {n} key clashes"), true);
}

export function KeyClashesPanel() {
  const { game, list, error, loading, reload } = useGameList<KeyClash>(modKeys.clashes);
  const checked = useProgress("keys_clashes");
  const changing = useProgress("keys_on_screen_all");
  const gated = useGameList<OnScreenMod>(modKeys.onScreenMods);
  const reloadGated = gated.reload;
  const [gatedOpen, setGatedOpen] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [skipped, setSkipped] = useState<ModSkip[]>([]);
  const live = useMounted();
  const ignoredKeys = ignoredClashesPref.use();
  const filter = useProblemFilter();
  const ign = new Set(game ? ignoredKeys[game] ?? [] : []);
  // what the tab's search keeps: the key, a mod's name or character, or what the key does
  const words = filterWords(filter);
  const hit = (c: KeyClash) => textMatches(words, [c.label, ...c.keys.flatMap((k) => [k.name, k.character, k.what])]);
  const shown = list?.filter((c) => !ign.has(clashKey(c)) && hit(c)) ?? null;
  const ignored = filtering(filter) ? [] : list?.filter((c) => ign.has(clashKey(c))) ?? [];
  useAiShow();
  useEffect(() => onKeysChanged((g) => { if (g === game && live.current) { reload(); reloadGated(); } }), [game, reload, reloadGated, live]);
  useEffect(() => { setSkipped([]); setGatedOpen(false); }, [game]);

  const edit = async (what: string, modId: string, job: () => Promise<KeyEdit>, fallback: string, brief: string) => {
    if (!game) return;
    setBusy(what);
    try { recordEdit(game, modId, await job(), fallback, brief); } catch (e) { toast(errorText(e), true); } finally { if (live.current) setBusy(null); }
  };
  const all = async (on: boolean) => {
    if (!game) return;
    setBusy(on ? "all-on" : "all-off");
    try {
      const r = await modKeys.onScreenAll(game, on);
      if (r.changed.length) {
        const n = r.changed.length;
        recordBackups(on ? tn(n, "Toggles of {n} mod work only while on screen", "Toggles of {n} mods work only while on screen")
          : tn(n, "Toggles of {n} mod work any time again", "Toggles of {n} mods work any time again"), r.changed.map((c) => ({ game, modId: c.modId, backup: c.backup })));
        r.changed.forEach((c) => keysChanged(game, c.modId));
        // show which mods got it, so the check can come out of one that misbehaves
        if (on && live.current) setGatedOpen(true);
      } else if (on && r.skipped.length) {
        toast(tn(r.skipped.length, "Couldn't change {n} mod. Why is listed below", "Couldn't change {n} mods. Why is listed below"), true);
      } else {
        toast(on ? t("Every mod with toggles already works this way") : t("No mod has the on-screen check"));
      }
      if (live.current) setSkipped(on ? r.skipped : []);
    } catch (e) {
      toast(errorText(e), true);
    } finally {
      if (live.current) setBusy(null);
    }
  };

  if (!showsPanel(filter, "key-clashes")) return null;
  return (
    <Panel id="key-clashes" title={t("Key clashes")} icon="keyboard" className="tp tp-keys" count={shown ? shown.length : undefined}
      actions={<>
        {shown && shown.length > 1 && (
          <Button size="sm" variant="ghost" icon="hide" disabled={!game || !!busy}
            title={t("Stop listing every clash here. Nothing in the mods changes, and they move to Ignored below")}
            onClick={() => game && ignoreClashes(game, shown)}>{t("Ignore all")}</Button>
        )}
        <Button size="sm" variant="ghost" icon="refresh" onClick={reload} busy={loading} progress={checked} disabled={!list && !error}
          title={loading ? t("Reading mod keys") : t("Look for key clashes again")}>{loading ? t("Checking…") : t("Check again")}</Button>
      </>}>
      {error && <Failed error={error} stale={!!list} busy={loading} progress={checked} retry={reload} />}
      {!shown ? !error && <Loading what={t("Reading mod keys")} /> : shown.length === 0 && filtering(filter) ? (
        <p className="tp-none muted">{t("Nothing here matches the search and filters.")}</p>
      ) : shown.length === 0 ? (
        <p className="tp-none muted">{ignored.length ? t("No two mods that are on react to the same key, apart from the clashes you ignore.") : t("No two mods that are on react to the same key.")}</p>
      ) : (
        <ul className="kc-list">
          {shown.map((c) => { const lineKeys = clashLineKeys(c.keys); return (
            <li key={lineKeys.join(",")} className="kc-item">
              <div className="kc-h row">
                <span className="kbd">{c.label}</span>
                <span className="hint grow">{modCount(c)}</span>
                <Button size="sm" variant="ghost" icon="hide" disabled={!game || !!busy}
                  title={t("Stop listing this clash. Nothing in the mods changes, and it moves to Ignored below")}
                  onClick={() => game && ignoreClash(game, c, true)}>{t("Ignore")}</Button>
              </div>
              <ul className="kc-mods">
                {c.keys.map((k, i) => (
                  <li key={lineKeys[i]} className="kc-mod">
                    <span className="kc-name">
                      <ModLink game={game} modId={k.modId} name={k.name} />
                      <span className="hint">{k.onScreen ? t("{what}, only while on screen", { what: k.what }) : t("{what}, any time", { what: k.what })}</span>
                    </span>
                    <span className="kc-acts">
                      {k.fixable && !k.onScreen && (
                        <Button size="sm" busy={busy === `os${k.modId}`} disabled={!!busy && busy !== `os${k.modId}`}
                          title={t("Make {name}'s keys work only while {character} is on screen. Ends the clash unless the other mod is for the same character", { name: k.name, character: k.character ?? t("the character") })}
                          onClick={() => edit(`os${k.modId}`, k.modId, () => modKeys.onScreen(game!, k.modId, true), t("The toggles already work only while on screen"),
                            t("Made the mod's toggles work only while on screen"))}>{t("Only while on screen")}</Button>
                      )}
                      <KeyChip line={{ label: k.label, field: k.field, original: null, originalLabel: null, off: false }} disabled={!!busy}
                        title={t("Change this key in {name}: click, then press the new key, combination, or controller buttons", { name: k.name })}
                        onBinding={(b) => edit(`k${k.modId}`, k.modId, () => modKeys.rebind(game!, k.modId, { ini: k.ini, section: k.section, field: k.field, index: k.index }, b), t("That's already the key"), t("Changed the key"))} />
                    </span>
                  </li>
                ))}
              </ul>
            </li>
          ); })}
        </ul>
      )}
      {ignored.length > 0 && (
        <details className="tp-ignored">
          <summary className="hint">{t("Ignored ({n})", { n: ignored.length })}</summary>
          <ul className="tp-list">
            {ignored.map((c) => (
              <li key={clashKey(c)} className="tp-conflict-mod row">
                <span className="grow"><span className="kbd">{c.label}</span> {clashNames(c)}</span>
                <Button size="sm" variant="ghost" disabled={!game} title={t("Warn about this key clash again")}
                  onClick={() => game && ignoreClash(game, c, false)}>{t("Stop ignoring")}</Button>
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="kc-foot">
        <Button size="sm" icon="keyboard" busy={busy === "all-on"} progress={changing} disabled={!game || (!!busy && busy !== "all-on")}
          title={t("Make every mod's toggles work only while the character is on screen")}
          onClick={() => all(true)}>{t("Limit all toggles to on screen")}</Button>
        <Button size="sm" variant="ghost" busy={busy === "all-off"} progress={changing} disabled={!game || (!!busy && busy !== "all-off")}
          title={t("Let every mod's toggles work any time again")}
          onClick={() => all(false)}>{t("Remove on-screen check from all")}</Button>
      </div>
      {gated.list && gated.list.length > 0 && (
        <div className="kc-gated">
          <button type="button" className="kc-gated-t" aria-expanded={gatedOpen} onClick={() => setGatedOpen((o) => !o)}
            title={t("Take the check out of a mod whose toggles stop working in game")}>
            <Icon name={gatedOpen ? "down" : "chevron"} /><span>{t("Mods with the on-screen check")}</span><span className="muted">{gated.list.length}</span>
          </button>
          {gatedOpen && (
            <>
              <ul className="kc-gated-list">
                {gated.list.map((g) => (
                  <li key={g.modId} className="kc-mod">
                    <span className="kc-name">
                      <ModLink game={game} modId={g.modId} name={g.name} />
                      {(g.character || g.partial || !g.enabled) && (
                        <span className="hint">{[g.character, g.partial ? t("some of the files") : null, g.enabled ? null : t("turned off")].filter(Boolean).join(", ")}</span>
                      )}
                    </span>
                    <span className="kc-acts">
                      <Button size="sm" variant="ghost" icon="undo" busy={busy === `out${g.modId}`} disabled={!!busy && busy !== `out${g.modId}`}
                        title={t("Take the check out of {name}, so the toggles work any time again. Undo puts it back", { name: g.name })}
                        onClick={() => edit(`out${g.modId}`, g.modId, () => modKeys.onScreen(game!, g.modId, false), t("Nothing to take out"), t("Took the on-screen check out of the mod"))}>{t("Take it out")}</Button>
                    </span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
      {skipped.length > 0 && (
        <div className="kc-skip">
          <p className="hint">{tn(skipped.length, "{n} mod stayed as it was:", "{n} mods stayed as they were:")}</p>
          <ul className="kc-skipped hint">
            {byReason(skipped).map(([reason, names]) => (
              <li key={reason}>{t("{names}: {reason}", { names: oxford(names, 12), reason: lowerFirst(tb(reason)) })}</li>
            ))}
          </ul>
          {aiShown("useful") && game && (
            <Button size="sm" variant="ghost" icon="ai" title={t("Ask the AI helper which part of these mods draws the character, then apply the answer. Takes a strong chatbot, like the newest Claude Opus")}
              onClick={() => askAi({ kind: "keys-offscreen", game, modIds: skipped.slice(0, 8).map((s) => s.modId) })}>{t("Ask the AI helper")}</Button>
          )}
        </div>
      )}
    </Panel>
  );
}

// ── problems (ProblemsPanel.tsx) ──

export { ProblemsPanel } from "./ProblemsPanel";

// ── hash lookup ──

export function HashLookupPanel() {
  const game = useGame()?.id ?? null;
  const [hash, setHash] = useState("");
  const [hits, setHits] = useState<{ hash: string; list: HashHit[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const found = useProgress("hash_lookup");
  const live = useMounted();
  // results name the last game's mods: a game switch clears them
  useEffect(() => setHits(null), [game]);

  const find = (e: FormEvent) => {
    e.preventDefault();
    const h = hash.trim();
    if (!game || !h) return;
    setBusy(true);
    modtools.hashLookup(game, h)
      .then((list) => { if (live.current && currentGame()?.id === game) setHits({ hash: h, list }); })
      .catch((err) => toast(errorText(err), true))
      .finally(() => { if (live.current) setBusy(false); });
  };

  return (
    <Panel id="hash" title={t("Find a hash")} icon="search" className="tp tp-hash">
      <form className="tp-hash-form row" onSubmit={find}>
        <div className="grow">
          <TextField value={hash} onChange={setHash} mono placeholder="7a8b9c0d" label={t("Hash")} />
        </div>
        <Button type="submit" variant="primary" icon="search" busy={busy} progress={found} disabled={!hash.trim()} title={hash.trim() ? undefined : t("Write something first")}>{t("Find")}</Button>
      </form>
      {hits && (hits.list.length === 0 ? (
        <p className="tp-none muted">{t("No mod uses {hash}.", { hash: hits.hash })}</p>
      ) : (
        <ul className="tp-list tp-hash-list">
          {hits.list.map((h, i) => (
            <li key={`${h.modId}-${h.ini}-${h.section}-${i}`} className="tp-hash-hit row">
              <ModLink game={game} modId={h.modId} name={h.name} />
              <span className="grow"><button type="button" className="tp-link hint mono" title={t("Open {file}", { file: h.ini })}
                onClick={() => void openIni(game, h)}>{h.ini}</button> <span className="hint mono">[{h.section}]</span></span>
              <Badge tone={h.enabled ? "ok" : "muted"}>{h.enabled ? t("On") : t("Off")}</Badge>
            </li>
          ))}
        </ul>
      ))}
    </Panel>
  );
}

/** Open the ini a hash result names, in the app Windows uses for .ini files. */
async function openIni(game: string | null, h: HashHit) {
  if (!game) return;
  try {
    const m = await library.get(game, h.modId);
    // joined the way the mod's own path is written: with / on Linux
    const sep = m.path.includes("\\") ? "\\" : "/";
    await shell.openPath(`${m.path.replace(/[\\/]+$/, "")}${sep}${h.ini.replace(/[\\/]/g, sep)}`);
  } catch (e) { toast(errorText(e), true); }
}

// ── packs ──

/** Sharing mods and profiles as one .gmod file, and importing one. On Settings › Sharing with its id, and on Mods as
 *  a `copy` without it. */
export function PacksPanel({ copy }: { copy?: boolean }) {
  const g = useGame();
  const games = useGames();
  const withMods = games.filter((x) => x.modsDir && x.modCount > 0);

  const share = (scope: "game" | "all") => {
    if (!g) return;
    if (scope === "game" && g.modCount === 0) { toast(t("This game has no mods to share yet")); return; }
    if (scope === "all" && withMods.length === 0) { toast(t("There are no mods to share yet")); return; }
    emitApp({ type: "export-pack", game: g.id, scope });
  };

  const importOne = async () => {
    try {
      const files = await dialogs.pickFiles({ title: t("Open a .gmod file"), extensions: PACK_EXTS });
      const path = files?.[0] ?? (inTauri() ? null : "C:\Users\Player\Downloads\Ellen skins.gmod");
      if (path) emitApp({ type: "open-pack", path });
    } catch (e) { toast(errorText(e), true); }
  };

  return (
    <Panel id={copy ? undefined : "packs"} title={t(".gmod files")} icon="package" className="tp tp-packs">
      <div className="tp-packs-a row">
        <Button icon="share" disabled={!g} onClick={() => share("game")}
          title={g ? t("Every {game} mod and profile in one file", { game: gameShort(g) }) : undefined}>{g ? t("Share {game} library", { game: gameShort(g) }) : t("Share library")}</Button>
        {withMods.length > 1 && (
          <Button icon="share" onClick={() => share("all")} title={t("Mods and profiles for {games}", { games: withMods.map((x) => gameShort(x)).join(", ") })}>{t("Share every game")}</Button>
        )}
        <Button icon="import" onClick={() => void importOne()} title={t("Add the mods and profiles from a .gmod file someone shared")}>{t("Import a .gmod")}</Button>
      </div>
    </Panel>
  );
}
