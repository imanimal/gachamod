// An installed mod's keys, editable: rebind a key (press the new keys with the keyboard, mouse or a controller), turn
// one off, make all of them work only while the mod's character is on screen (so mods for characters not in the
// party stop taking keys), or put back the author's files. Every change is written to the mod's .ini with a backup
// and an Undo step (lib/history.ts), and the author's copy of each ini is kept from before the first change. The
// Rust side is crates/gacha-core/src/keys.rs. Owner: KEYBINDS area.
import { useCallback, useEffect, useRef, useState } from "react";
import { aiShown, askAi, useAiShow } from "../lib/ai";
import { backups, errorText, library, modKeys, type Backup, type GameId, type KeyEdit, type KeyEntry, type KeyLine, type ModEntry, type ModKeys, type NumpadMove } from "../lib/api";
import { modPage } from "../lib/gamebanana";
import { record } from "../lib/history";
import { detectKeybinds, type DescKey } from "../lib/keybinds";
import { MOUSE_TOKEN, PAD_TOKEN, bindingLabel, heldOf, modifierOf, sameKeys, tokenOf, type Modifier } from "../screens/modtools/keyNames";
import { Icon } from "./Icon";
import { Button, Panel, Skeleton, Toggle } from "./kit";
import { KeyCap } from "./Pad";
import { toast } from "./toast";
import { Tr } from "./Tr";
import "./key-editor.css";
import { t, tn } from "../lib/i18n";

// ── keys changed: the editor and the clashes list stay in step ──

type Changed = (game: string, modId: string) => void;
const changedSubs = new Set<Changed>();
/** Say a mod's keys changed (after an edit, an undo or a redo). */
export function keysChanged(game: string, modId: string) { changedSubs.forEach((f) => f(game, modId)); }
export function onKeysChanged(f: Changed): () => void { changedSubs.add(f); return () => { changedSubs.delete(f); }; }

/** Record an edit that took backups: Undo restores them, and restoring hands back the backups that redo it. `brief`
 *  is the toast's words when the label names mods; `quiet` records it without a toast, for a switch that shows the
 *  change itself. */
export function recordBackups(label: string, taken: Array<{ game: string; modId: string; backup: Backup }>, opts?: { brief?: string; quiet?: boolean }) {
  let next = taken.slice();
  const flip = async () => {
    const out: typeof next = [];
    let failed: unknown = null;
    for (const tk of next) {
      try { out.push({ ...tk, backup: await backups.restore(tk.backup.id) }); } catch (e) { failed ??= e; out.push(tk); }
    }
    next = out;
    for (const tk of next) keysChanged(tk.game, tk.modId);
    if (failed) throw failed;
  };
  record({ label, brief: opts?.brief, undo: flip, redo: flip }, opts?.quiet);
}

/** Apply a KeyEdit's result: Undo with its backup. `brief` is the toast's words, and Undo's and Redo's (the backend's
 *  label names the mod). `quiet` records it without an Undo toast, for a switch that shows the change itself. A note
 *  from the backend (a key clash, "Press F10 in game") always shows, in a plain toast when quiet. */
export function recordEdit(game: GameId, modId: string, edit: KeyEdit, fallback: string, brief: string = t("Changed the mod's keys"), quiet = false) {
  keysChanged(game, modId);
  if (!edit.backup) { toast(edit.note ?? fallback); return; }
  recordBackups(edit.note ? `${edit.backup.label}. ${edit.note}` : edit.backup.label, [{ game, modId, backup: edit.backup }],
    { brief: !quiet && edit.note ? `${brief}. ${edit.note}` : brief, quiet });
  if (quiet && edit.note) toast(edit.note);
}

// ── press-to-capture ──

const PAD_MODS: Modifier[] = ["ctrl", "alt", "shift", "windows"];
let stopActive: (() => void) | null = null;

/** Read the next key combination from the keyboard, mouse or a controller. `live` gets what is held so far. Resolves
 *  to a binding ("ctrl VK_F6", "XB_LEFT_SHOULDER XB_A") or null when cancelled: Esc, B alone, a plain click
 *  elsewhere, leaving the window, or 10 seconds without a press. While it runs, the app's own keys, clicks and
 *  controller handling get nothing. */
export function captureKeys(live: (label: string) => void): { done: Promise<string | null>; cancel: () => void } {
  stopActive?.();
  let resolve: (v: string | null) => void = () => {};
  const done = new Promise<string | null>((r) => { resolve = r; });
  const held = new Set<Modifier>();
  const used = new Set<Modifier>();
  const keys: string[] = [];
  const down = new Set<string>();
  const pads: string[] = [];
  const padDown = new Set<number>();
  let padIgnore: Set<number> | null = null;
  let over = false;
  let raf = 0;
  let timer = 0;

  const realPads = (): Gamepad[] => {
    try { return [...(Navigator.prototype.getGamepads?.call(navigator) ?? [])].filter((p): p is Gamepad => !!p && p.connected); } catch { return []; }
  };
  const pressedNow = () => {
    const s = new Set<number>();
    for (const p of realPads()) p.buttons.forEach((b, i) => { if (b.pressed) s.add(i); });
    return s;
  };
  // the app's controller handling reads navigator.getGamepads each frame: it sees no pads until we're done
  const hidePads = "getGamepads" in navigator;
  if (hidePads) { try { Object.defineProperty(navigator, "getGamepads", { configurable: true, value: () => [] }); } catch { /* read-only: the app still sees the pad */ } }
  const showPads = () => { if (hidePads) { try { delete (navigator as unknown as Record<string, unknown>).getGamepads; } catch { /* ignore */ } } };

  const label = () => {
    if (pads.length) return bindingLabel(pads.join(" "));
    const mods = PAD_MODS.filter((m) => held.has(m) || used.has(m));
    const text = bindingLabel([...mods, ...keys].join(" "));
    return keys.length ? text : text ? `${text}+` : "";
  };
  const kick = () => { window.clearTimeout(timer); timer = window.setTimeout(() => finish(null, true), 10_000); };

  const block = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const finish = (value: string | null, now = false) => {
    if (over) return;
    over = true;
    stopActive = null;
    window.clearTimeout(timer);
    // let the release of the last key or click go by unseen, then hand the controller back once it's let go
    const remove = () => { for (const [t, f] of listeners) window.removeEventListener(t, f, true); };
    if (now) remove(); else window.setTimeout(remove, 0);
    const release = () => {
      if (pressedNow().size === 0) { cancelAnimationFrame(raf); showPads(); return; }
      raf = requestAnimationFrame(release);
    };
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(release);
    resolve(value);
  };
  const keyFinish = () => {
    if (down.size || !keys.length) return;
    const mods = PAD_MODS.filter((m) => used.has(m));
    finish([...mods, ...keys].join(" "));
  };

  const idOf = (e: KeyboardEvent) => e.code || e.key;
  const onKeyDown = (e: KeyboardEvent) => {
    block(e);
    if (e.repeat) return;
    kick();
    if (e.key === "Escape" && !keys.length && !pads.length) { finish(null); return; }
    const mod = modifierOf(e);
    if (mod) { held.add(mod); down.add(idOf(e)); live(label()); return; }
    const t = tokenOf(e);
    if (!t) return;
    if (!keys.includes(t)) keys.push(t);
    held.forEach((m) => used.add(m));
    heldOf(e).forEach((m) => used.add(m));
    down.add(idOf(e));
    live(label());
  };
  const onKeyUp = (e: KeyboardEvent) => {
    block(e);
    if (!down.delete(idOf(e))) return;
    const mod = modifierOf(e);
    if (mod) held.delete(mod);
    live(label());
    keyFinish();
  };
  const onPointerDown = (e: PointerEvent) => {
    if (e.pointerType !== "mouse") { finish(null, true); return; }
    const plain = (e.button === 0 || e.button === 2) && held.size === 0 && heldOf(e).length === 0 && !keys.length;
    // a plain click elsewhere is "never mind", and the click goes through
    if (plain) { finish(null, true); return; }
    block(e);
    kick();
    const t = MOUSE_TOKEN[e.button];
    if (!t) return;
    if (!keys.includes(t)) keys.push(t);
    held.forEach((m) => used.add(m));
    heldOf(e).forEach((m) => used.add(m));
    down.add(`mouse${e.button}`);
    live(label());
  };
  const onPointerUp = (e: PointerEvent) => {
    block(e);
    if (!down.delete(`mouse${e.button}`)) return;
    keyFinish();
  };
  const listeners: Array<[string, EventListener]> = [
    ["keydown", onKeyDown as EventListener], ["keyup", onKeyUp as EventListener],
    ["pointerdown", onPointerDown as EventListener], ["pointerup", onPointerUp as EventListener],
    ["mousedown", block], ["mouseup", block], ["click", block], ["auxclick", block], ["contextmenu", block], ["wheel", block],
  ];
  for (const [t, f] of listeners) window.addEventListener(t, f, { capture: true, passive: false });
  const onBlur = () => finish(null, true);
  window.addEventListener("blur", onBlur, { once: true });

  const poll = () => {
    if (over) return;
    raf = requestAnimationFrame(poll);
    const now = pressedNow();
    // buttons already held when it started (the A that pressed the button) count only after they're let go
    if (!padIgnore) padIgnore = new Set(now);
    for (const i of [...padIgnore]) if (!now.has(i)) padIgnore.delete(i);
    let changed = false;
    for (const i of now) {
      if (padIgnore.has(i) || padDown.has(i)) continue;
      padDown.add(i);
      const t = PAD_TOKEN[i];
      if (t && !pads.includes(t)) { pads.push(t); changed = true; }
      kick();
    }
    for (const i of [...padDown]) if (!now.has(i)) padDown.delete(i);
    if (changed) live(label());
    if (pads.length && padDown.size === 0) {
      // B alone backs out everywhere in the app, so it cancels here too
      finish(pads.length === 1 && pads[0] === "XB_B" ? null : pads.join(" "));
    }
  };
  raf = requestAnimationFrame(poll);
  kick();
  live("");
  const cancel = () => { window.removeEventListener("blur", onBlur); finish(null, true); };
  stopActive = cancel;
  done.finally(() => window.removeEventListener("blur", onBlur));
  return { done, cancel };
}

/** A key as a button: click (or Enter, or A on a controller), then press the new keys. */
export function KeyChip({ line, onBinding, disabled, title }:
  { line: Pick<KeyLine, "label" | "original" | "originalLabel" | "off" | "field">; onBinding: (binding: string) => void; disabled?: boolean; title?: string }) {
  const [live, setLive] = useState<string | null>(null);
  const cancel = useRef<(() => void) | null>(null);
  useEffect(() => () => cancel.current?.(), []);
  const start = () => {
    if (live !== null) { cancel.current?.(); return; }
    const c = captureKeys((l) => setLive(l));
    cancel.current = c.cancel;
    setLive("");
    c.done.then((b) => {
      cancel.current = null;
      setLive(null);
      if (b) onBinding(b);
    });
  };
  const tip = live !== null
    ? t("Press the new key, combination, or controller buttons. Esc cancels")
    : title ?? (line.original
      ? t("You changed this key. The mod's original key is {key}. Click to change it again", { key: line.originalLabel ?? line.original })
      : t("Change this key: click, then press the new key, combination, or controller buttons"));
  return (
    <button type="button" className={`ke-chip${live !== null ? " capturing" : ""}${line.original ? " changed" : ""}${line.off ? " off" : ""}`}
      onClick={start} disabled={disabled} title={tip} data-pad-tip={live !== null ? "b" : undefined} aria-label={live !== null ? t("Waiting for keys") : line.field === "back" ? t("Back key {key}. Change", { key: line.label }) : t("Key {key}. Change", { key: line.label })}>
      {live !== null ? <span className="ke-chip-live" aria-live="polite">{live ? <KeyCap label={live} className="" /> : t("Press keys")}</span>
        : <><KeyCap label={line.label || "?"} /><Icon name="edit" className="ke-chip-i" /></>}
    </button>
  );
}

// ── description labels ──

const DESC_TTL = 24 * 3600 * 1000;
function cachedDesc(gbId: number): DescKey[] | null {
  try {
    const raw = localStorage.getItem(`gm.desckeys.${gbId}`);
    if (!raw) return null;
    const v = JSON.parse(raw) as { at: number; keys: DescKey[] };
    return Date.now() - v.at < DESC_TTL && Array.isArray(v.keys) ? v.keys : null;
  } catch { return null; }
}
let pruned = false;
/** Labels past their day are dropped once a session, so a key per mod ever opened doesn't stay forever. */
function pruneDesc() {
  if (pruned) return;
  pruned = true;
  try {
    const old: string[] = [];
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (!k?.startsWith("gm.desckeys.")) continue;
      let at = 0;
      try { at = (JSON.parse(localStorage.getItem(k) ?? "") as { at?: number }).at ?? 0; } catch { /* unreadable: drop it */ }
      if (Date.now() - at >= DESC_TTL) old.push(k);
    }
    for (const k of old) localStorage.removeItem(k);
  } catch { /* storage off */ }
}
function saveDesc(gbId: number, keys: DescKey[]) {
  pruneDesc();
  try { localStorage.setItem(`gm.desckeys.${gbId}`, JSON.stringify({ at: Date.now(), keys: keys.slice(0, 60) })); } catch { /* storage off */ }
}

/** What the author's description says a key does, when one of its keys is this entry's. */
function descFor(entry: KeyEntry, desc: DescKey[]): string | null {
  if (!desc.length) return null;
  const mine = new Set(entry.lines.map((l) => sameKeys(l.originalLabel ?? l.label)));
  for (const d of desc) {
    if (!d.action) continue;
    if (d.keys.split(" / ").some((k) => mine.has(sameKeys(k)))) return d.action.length > 70 ? `${d.action.slice(0, 68)}…` : d.action;
  }
  return null;
}

const what = (e: KeyEntry) => {
  const n = e.vars.find((v) => v.values.length > 1)?.values.length ?? 0;
  switch (e.kind) {
    case "cycle": return n > 2 ? t("Cycles {n} options", { n }) : t("Switches");
    case "toggle": return t("On or off");
    case "hold": return t("While held");
    default: return t("Press once");
  }
};

// ── number pad keys ──

const keptPad = (game: string, modId: string) => `gm.keeppad.${game}.${modId}`;
function padKept(game: string, modId: string): boolean {
  try { return localStorage.getItem(keptPad(game, modId)) === "1"; } catch { return false; }
}

/** The line above the keys of a mod that uses the number pad. `shown`: the list has the new keys beside the old. */
export function NumpadLine({ moves, shown, busy, disabled, onShow, onCancel, onMove, onKeep }:
  { moves: NumpadMove[]; shown: boolean; busy: boolean; disabled: boolean; onShow: () => void; onCancel: () => void; onMove: () => void; onKeep: () => void }) {
  const n = new Set(moves.map((m) => `${m.ini}|${m.section}`)).size;
  const free = moves.some((m) => m.to !== null);
  return (
    <div className="ke-pad">
      <span className="hint">
        {!shown ? tn(n, "{n} toggle uses the number pad. No number pad? Move it to another key.", "{n} toggles use the number pad. No number pad? Move them to other keys.")
          : free ? t("Old and new keys are below. Nothing has changed yet.") : t("No other key is free, so the number pad keys stay.")}
      </span>
      <span className="ke-pad-acts">
        {!shown ? (
          <>
            <Button size="sm" disabled={disabled} onClick={onShow}>{t("Move keys")}</Button>
            <Button size="sm" variant="ghost" onClick={onKeep}>{t("Keep them")}</Button>
          </>
        ) : (
          <>
            {free && <Button size="sm" variant="primary" busy={busy} disabled={disabled && !busy} onClick={onMove}>{t("Use new keys")}</Button>}
            <Button size="sm" variant="ghost" disabled={busy} onClick={onCancel}>{t("Cancel")}</Button>
          </>
        )}
      </span>
    </div>
  );
}

/** One line of the preview: the key now and the key it would get. */
export function NumpadKeys({ move }: { move: NumpadMove }) {
  return (
    <span className="ke-move">
      <span className="kbd ke-old">{move.label}</span>
      <span aria-hidden="true">→</span>
      {move.to !== null ? <span className="kbd ke-new">{move.to}</span> : <span className="hint">{t("No free key")}</span>}
    </span>
  );
}

// ── the editor ──

export function KeyEditor({ game, modId, compact }: { game: GameId; modId: string; compact?: boolean }) {
  const [keys, setKeys] = useState<ModKeys | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [mod, setMod] = useState<ModEntry | null>(null);
  const [desc, setDesc] = useState<DescKey[]>([]);
  const [pad, setPad] = useState<NumpadMove[]>([]);
  const [padShown, setPadShown] = useState(false);
  const [kept, setKept] = useState(false);
  useAiShow();
  const current = useRef(`${game}|${modId}`);
  current.current = `${game}|${modId}`;

  const load = useCallback(() => {
    const at = `${game}|${modId}`;
    modKeys.list(game, modId)
      .then((k) => { if (current.current === at) { setKeys(k); setFailed(null); } })
      .catch((e) => { if (current.current === at) { setKeys(null); setFailed(errorText(e)); } });
  }, [game, modId]);

  useEffect(() => {
    setKeys(null);
    setFailed(null);
    setDesc([]);
    load();
    let live = true;
    library.get(game, modId).then((m) => {
      if (!live) return;
      setMod(m);
      const gb = m.source?.site === "gamebanana" ? m.source.modId : 0;
      if (!gb) return;
      const hit = cachedDesc(gb);
      if (hit) { setDesc(hit); return; }
      modPage(gb).then((p) => {
        if (!p || !live) return;
        const found = detectKeybinds(p.descriptionHtml).keys;
        saveDesc(gb, found);
        setDesc(found);
      }).catch(() => { /* offline: no labels */ });
    }).catch(() => setMod(null));
    const off = onKeysChanged((g, id) => { if (g === game && id === modId) load(); });
    return () => { live = false; off(); };
  }, [game, modId, load]);

  useEffect(() => { setPad([]); setPadShown(false); setKept(padKept(game, modId)); }, [game, modId]);
  // asked again after every change to the keys
  useEffect(() => {
    if (!keys?.keys.length) return;
    let live = true;
    modKeys.numpad(game, modId).then((p) => {
      if (!live) return;
      setPad(p);
      if (!p.length) setPadShown(false);
    }).catch(() => { if (live) setPad([]); });
    return () => { live = false; };
  }, [game, modId, keys]);

  const run = useCallback(async (what: string, job: () => Promise<KeyEdit>, fallback: string, brief: string, quiet = false) => {
    setBusy(what);
    try {
      const edit = await job();
      if (current.current === `${game}|${modId}`) setKeys(edit.keys);
      recordEdit(game, modId, edit, fallback, brief, quiet);
    } catch (e) {
      toast(errorText(e), true);
    } finally {
      setBusy(null);
    }
  }, [game, modId]);

  if (failed) return compact ? null : <p className="ke ke-failed hint">{failed}</p>;
  if (!keys) {
    return compact ? null : (
      <div className="ke ke-loading" aria-busy="true"><Skeleton h="1.2rem" w="30%" /><Skeleton h="2.2rem" /><Skeleton h="2.2rem" /></div>
    );
  }
  if (!keys.keys.length) return null;

  const who = mod?.character;
  const offScreenTip = who
    ? t("Toggles do nothing while {name} isn't on screen, so mods for other characters can use the same keys. gachamod adds a check to the ini and can take it out again", { name: who })
    : t("Toggles do nothing while the character isn't on screen, so mods for other characters can use the same keys. gachamod adds a check to the ini and can take it out again");
  const onScreen = keys.onScreen;
  const showAi = (onScreen === "cant" || onScreen === "partial") && aiShown("useful");
  const onScreenRow = onScreen === "global" ? (
    <p className="ke-os ke-os-global hint">{keys.onScreenNote ?? t("This mod doesn't draw a character, so the toggles work everywhere.")}</p>
  ) : (
    <div className="ke-os" title={onScreen === "own" ? t("The mod's ini already checks that the character is drawn before a toggle does anything")
      : offScreenTip}>
      <Toggle checked={onScreen === "on" || onScreen === "partial" || onScreen === "own"} disabled={busy !== null || onScreen === "own" || onScreen === "cant"}
        label={t("Toggles only while on screen")}
        hint={onScreen === "own" ? t("The mod does this itself")
          : onScreen === "cant" || onScreen === "partial" ? keys.onScreenNote ?? undefined
          : onScreen === "on" ? t("Added by gachamod. Turn it off if a toggle stops working in game")
          : undefined}
        onChange={(on) => run("os", () => modKeys.onScreen(game, modId, on), on ? t("The toggles already work only while on screen") : t("Nothing to take out"),
          on ? t("Made the mod's toggles work only while on screen") : t("Made the mod's toggles work any time"), true)} />
      {showAi && (
        <Button size="sm" variant="ghost" icon="ai" title={t("Ask the AI helper which part of the mod draws the character, then apply the answer here. Works best with a strong chatbot")}
          onClick={() => askAi({ kind: "keys-offscreen", game, modIds: [modId] })}>{t("Ask the AI helper")}</Button>
      )}
    </div>
  );

  const body = (
    <>
      {onScreenRow}
      {!compact && <p className="hint">{t("Press a key in game to change the look. Each profile keeps your pick, when the mod saves it. The switches here only turn a key off.")}</p>}
      {pad.length > 0 && !kept && keys.modId === modId && (
        <NumpadLine moves={pad} shown={padShown} busy={busy === "pad"} disabled={busy !== null}
          onShow={() => setPadShown(true)} onCancel={() => setPadShown(false)}
          onMove={() => run("pad", () => modKeys.numpadMove(game, modId), t("No change"), t("Moved the number pad keys"))}
          onKeep={() => { setKept(true); try { localStorage.setItem(keptPad(game, modId), "1"); } catch { /* storage off */ } }} />
      )}
      <ul className="ke-list">
        {keys.keys.map((e) => {
          const said = descFor(e, desc);
          const at = `${e.ini}|${e.section}`;
          const where = e.condition ? t("[{section}] in {file}, only when {condition}", { section: e.section, file: e.ini, condition: e.condition })
            : t("[{section}] in {file}", { section: e.section, file: e.ini });
          return (
            <li key={at} className={`ke-row${e.off ? " off" : ""}`}>
              <span className="ke-what" title={said ? t("{where}. The description says: {said}", { where, said }) : where}>
                <span className="ke-name"><Tr text={said ?? e.name} /></span>
                {!compact && <span className="ke-kind hint">{said ? t("{name}, {kind}", { name: e.name, kind: what(e).toLowerCase() }) : what(e)}</span>}
              </span>
              <span className="ke-keys">
                {e.lines.map((l) => {
                  const move = padShown && !kept ? pad.find((p) => p.ini === e.ini && p.section === e.section && p.field === l.field && p.index === l.index) : undefined;
                  return (
                    <span key={`${l.field}-${l.index}`} className="ke-line">
                      {l.field === "back" && <span className="ke-back hint" title={t("Steps back through the looks")}>{t("Back")}</span>}
                      {move ? <NumpadKeys move={move} /> : <KeyChip line={l} disabled={busy !== null || l.off}
                        onBinding={(b) => run(`k${at}`, () => modKeys.rebind(game, modId, { ini: e.ini, section: e.section, field: l.field, index: l.index }, b), t("That's already the key"), t("Changed the key"))} />}
                    </span>
                  );
                })}
              </span>
              <span className="ke-on" title={e.off ? t("Turn this toggle back on") : t("Turn this toggle off. The mod stays on, only this toggle stops working")}>
                <Toggle size="sm" checked={!e.off} disabled={busy !== null} ariaLabel={t("{name} toggle", { name: said ?? e.name })}
                  onChange={(on) => run(`o${at}`, () => modKeys.setOff(game, modId, e.ini, e.section, !on), t("No change"),
                    on ? t("Turned on the toggle") : t("Turned off the toggle"), true)} />
              </span>
            </li>
          );
        })}
      </ul>
    </>
  );

  const ours =keys.changed || onScreen === "on" || onScreen === "partial";
  const reset = ours && (
    <Button size="sm" variant="ghost" icon="undo" busy={busy === "reset"} disabled={busy !== null && busy !== "reset"}
      title={t("Puts back the author's ini files, taking out every key and toggle change gachamod made")}
      onClick={() => run("reset", () => modKeys.putBack(game, modId), t("The files are already the author's"), t("Put back the original files"))}>{t("Put back original files")}</Button>
  );

  if (compact) return <div className="ke ke-compact">{body}{reset && <div className="ke-foot">{reset}</div>}</div>;
  return (
    <Panel title={t("Toggles")} icon="keyboard" className="ke mi-panel" count={keys.keys.length} actions={reset || undefined}>
      {body}
    </Panel>
  );
}
