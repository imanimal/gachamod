// Changing a mod's toggles from the menu over the game: what each row offers, which look it shows, and the presses
// that bring it to another (keylist.rs `press`, which presses the mod's own key). Many clicks in a row are one visit:
// a row remembers where the player wants it, and what is missing goes out when the press before it is done.
// Owner: INGAME area.
import { useCallback, useEffect, useRef, useState } from "react";
import { errorText, keyList, skinMenu, type GameId, type KeyRow, type ModKeyList } from "../../lib/api";
import { t, tb } from "../../lib/i18n";
import { logSwitch, noted } from "./lastSwitch";

/** What a row offers. "switch": on or off, and which it is. "steps": one of several looks, and which. "blind": the
 *  same, but the game doesn't save which one shows. "once": it does one thing. "none": it works only while its key is
 *  held, or has no key on the keyboard. */
export type RowKind = "switch" | "steps" | "blind" | "once" | "none";
export function kindOf(r: KeyRow, at: number | null): RowKind {
  if (!r.can || r.kind === "hold") return "none";
  if (r.kind === "activate" || r.options < 2) return "once";
  return at === null ? "blind" : r.options === 2 ? "switch" : "steps";
}

/** How to get from one look to another with the keys a row has: which key, and how often. The shorter way wins; a row
 *  without a key back goes round. */
export function route(from: number, to: number, options: number, canBack: boolean): { back: boolean; times: number } {
  const on = (to - from + options) % options, off = (from - to + options) % options;
  return canBack && off < on ? { back: true, times: off } : { back: false, times: on };
}

export const rowKey = (r: Pick<KeyRow, "ini" | "section">) => `${r.ini}|${r.section}`;

/** When what the game saved is read again after a press: it saves within about a second. */
const READ_AT = [350, 900, 1600, 2600];

/** Sent to the page when a mod's toggles moved by other means than its rows; `detail` is the mod's id. */
const MOVED = "gm-toggles-moved";

type Marks = Record<string, number>;

/** Press a row's key in the game, and note how that went. */
const pressRow = (game: GameId, m: ModKeyList, r: KeyRow, back: boolean, times: number) =>
  noted({ game, kind: "toggle", modId: m.modId, row: rowKey(r) }, `${m.name}, ${r.what} (${r.keys[0] ?? "no key"}), ${times} ${back ? "back" : "on"}`,
    () => skinMenu.toggle(game, m.modId, r, back, times), (out) => (out.took ? "taken" : `not taken${out.why ? `, ${out.why}` : ""}`));

/** Every toggle of a mod that isn't on the look the mod starts with (its own [Constants]), and that look. The ones the game
 *  doesn't save start there at each reload anyway and are left. */
export async function offStart(game: GameId, m: ModKeyList): Promise<Marks> {
  const id = m.modId;
  const [first, now] = await Promise.all([keyList.starts(game, [id]), keyList.values(game, [id])]);
  const to: Marks = {};
  for (const r of m.rows) {
    const start = first[id]?.[rowKey(r)], at = now[id]?.[rowKey(r)];
    if (r.can && start !== undefined && at !== undefined && start !== at) to[rowKey(r)] = start;
  }
  return to;
}

/** Bring a mod's toggles to these looks. `was`: how the ones that moved stood before, for Undo. `why`: what kept one from
 *  moving; the ones before it stay moved. */
export async function moveToggles(game: GameId, m: ModKeyList, to: Marks): Promise<{ was: Marks; why: string | null }> {
  const id = m.modId, now = (await keyList.values(game, [id]))[id] ?? {}, was: Marks = {};
  let why: string | null = null;
  for (const r of m.rows) {
    const want = to[rowKey(r)], at = now[rowKey(r)];
    if (!r.can || want === undefined || at === undefined || at === null || want === at) continue;
    const go = route(at, want, r.options, r.canBack);
    const out = await pressRow(game, m, r, go.back, go.times);
    if (!out.took) { why = out.why ? tb(out.why) : t("The game didn't take it. The character may not be on screen"); break; }
    was[rowKey(r)] = at;
  }
  if (Object.keys(was).length) window.dispatchEvent(new CustomEvent(MOVED, { detail: id }));
  return { was, why };
}
export interface Toggles {
  /** The look a row shows, the player's clicks counted in. Null: the game doesn't save it. */
  at: (r: KeyRow) => number | null;
  /** Bring a row to a look. */
  change: (r: KeyRow, to: number) => void;
  /** Press a row's key once, or its key back: for a row whose look isn't known. */
  step: (r: KeyRow, back: boolean) => void;
}

/** The toggles of one mod over a running game. `tell` hears when a change starts, when it is in the game, and when it
 *  didn't get there (with the reason). */
export function useToggles(game: GameId, m: ModKeyList | null, opened: number, tell: (state: "start" | "shown" | "failed", why?: string) => void): Toggles {
  const id = m?.modId ?? null;
  const [saved, setSaved] = useState<{ id: string | null; at: Marks }>({ id: null, at: {} });
  const [asked, setAsked] = useState<Marks>({});
  const now = useRef({ id, saved: {} as Marks, asked, tell });
  now.current = { id, saved: saved.id === id ? saved.at : {}, asked, tell };
  const read = useCallback(async (): Promise<Marks> => {
    if (!id) return {};
    const at = await keyList.values(game, [id]).then((v) => v[id] ?? {}).catch(() => null);
    if (at && now.current.id === id) setSaved({ id, at });
    return at ?? {};
  }, [game, id]);
  const jobs = useRef(new Map<string, { r: KeyRow; to: number | null; net: number }>());
  const timers = useRef<number[]>([]);
  /** Where each row was sent to and the game hasn't said yet: its next presses start there. */
  const sent = useRef(new Map<string, number>());
  /** The rows changed since the game last agreed: where each stood then, and where the player wants it. */
  const touched = useRef(new Map<string, { before: number | null; to: number | null }>());
  const stopReading = () => { timers.current.forEach((x) => window.clearTimeout(x)); timers.current = []; };
  useEffect(() => {
    setAsked({});
    jobs.current.clear();
    sent.current.clear();
    touched.current.clear();
    void read();
    return stopReading;
  }, [read, opened]);
  // Reset toggles moved them without this row's clicks: read what the game saves until it has
  useEffect(() => {
    const f = (e: Event) => {
      if ((e as CustomEvent<string>).detail !== id) return;
      setAsked({});
      stopReading();
      timers.current = READ_AT.map((ms) => window.setTimeout(() => void read(), ms));
    };
    window.addEventListener(MOVED, f);
    return () => window.removeEventListener(MOVED, f);
  }, [id, read]);

  /** After the presses: the game's own word replaces the clicks. A row it saves that stays where it was didn't move. */
  const check = () => {
    stopReading();
    const mine = timers.current = READ_AT.map((ms, i) => window.setTimeout(() => void read().then((at) => {
      // another click came in while this was read: its own check follows
      if (jobs.current.size || busy.current || timers.current !== mine) return;
      const open = [...touched.current].filter(([k, v]) => v.to !== null && at[k] !== v.to);
      if (open.length && i < READ_AT.length - 1) return;
      setAsked({});
      sent.current.clear();
      touched.current.clear();
      stopReading();
      if (!open.some(([k, v]) => at[k] === v.before)) return;
      logSwitch(game, "warn", `${m?.name}: the game still has the look from before`);
      now.current.tell("failed", t("The game didn't take it. The character may not be on screen"));
    }), ms));
  };

  const busy = useRef(false);
  const pump = async (r0: ModKeyList) => {
    if (busy.current) return;
    busy.current = true;
    stopReading();
    try {
      while (jobs.current.size && now.current.id === r0.modId) {
        const [key, { r, to, net }] = jobs.current.entries().next().value!;
        jobs.current.delete(key);
        const from = sent.current.get(key) ?? now.current.saved[key] ?? null;
        const go = to !== null && from !== null ? route(from, to, r.options, r.canBack) : { back: net < 0, times: Math.abs(net) };
        touched.current.set(key, { before: touched.current.get(key)?.before ?? from, to });
        if (!go.times) continue;
        const out = await pressRow(game, r0, r, go.back, go.times).catch((e) => ({ took: false, why: errorText(e) }));
        if (out.took) { if (to !== null) sent.current.set(key, to); now.current.tell("shown"); continue; }
        touched.current.delete(key);
        sent.current.delete(key);
        setAsked(({ [key]: _, ...rest }) => rest);
        now.current.tell("failed", out.why ? tb(out.why) : undefined);
      }
    } finally { busy.current = false; }
    if (touched.current.size) check();
  };
  const put = (r: KeyRow, to: number | null, net: number) => {
    if (!m) return;
    jobs.current.set(rowKey(r), { r, to, net });
    tell("start");
    void pump(m);
  };
  return {
    at: (r) => asked[rowKey(r)] ?? now.current.saved[rowKey(r)] ?? null,
    change: (r, to) => { setAsked((a) => ({ ...a, [rowKey(r)]: to })); put(r, to, 0); },
    step: (r, back) => put(r, null, (jobs.current.get(rowKey(r))?.net ?? 0) + (back ? -1 : 1)),
  };
}
