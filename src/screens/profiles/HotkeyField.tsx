// A field that records a key combo like "Ctrl+Alt+1": focus it, press the keys. Used for profile hotkeys and the
// next/previous profile keys in Settings. The combo format matches gacha-core's hotkeys.rs.
import { useId, useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../../lib/i18n";
import { Button } from "../../ui/kit";
import { letterOf } from "../modtools/keyNames";
import "./profiles.css";

const NAMED: Record<string, string> = {
  ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", Insert: "Insert", Delete: "Delete", Space: "Space",
};

/** The key part of a combo for a key event, or null for keys a hotkey can't use. */
function keyOf(e: { code: string; keyCode: number }): string | null {
  const letter = letterOf(e), code = e.code;
  if (letter) return letter;
  let m: RegExpMatchArray | null;
  if ((m = code.match(/^Digit(\d)$/))) return m[1]!;
  if ((m = code.match(/^Numpad(\d)$/))) return `Num${m[1]}`;
  if (/^F([1-9]|1\d|2[0-4])$/.test(code)) return code;
  return NAMED[code] ?? null;
}

function mods(e: KeyboardEvent): string[] {
  return [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win"].filter(Boolean) as string[];
}

/** `bareF`: F1 to F24 may stand alone (the skin menu's key). `keep`: the field can't be emptied. `reloadKey`: the
 *  game's reload key, refused (F10 when no game is given). `reset`: the usual key, with a button back to it. */
export function HotkeyField({ label, value, onChange, taken, hint, bareF, keep, reloadKey = "F10", reset, onCancel }:
  { label?: ReactNode; value: string; onChange: (v: string) => void; taken?: string | null; hint?: ReactNode; bareF?: boolean; keep?: boolean;
    reloadKey?: string; reset?: string;
    /** Esc: called instead of only leaving the field. */
    onCancel?: () => void }) {
  const [listening, setListening] = useState(false);
  const [partial, setPartial] = useState("");
  const [problem, setProblem] = useState("");
  const id = useId();

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    // Tab moves on; a bare Enter (never a hotkey) reaches the dialog, which saves
    if (e.key === "Tab" || (e.key === "Enter" && !mods(e).length)) { setPartial(""); return; }
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") { if (onCancel) onCancel(); else (e.target as HTMLInputElement).blur(); return; }
    const m = mods(e);
    if (!m.length && (e.key === "Backspace" || e.key === "Delete")) { if (!keep) { onChange(""); setProblem(""); } return; }
    const key = keyOf(e);
    if (!key) { setPartial(m.length ? `${m.join("+")}+` : ""); return; }
    if (!m.some((x) => x !== "Shift") && !(bareF && !m.length && /^F\d+$/.test(key))) { setProblem(t("Hold Ctrl, Alt, or Win with {key}, like Ctrl+Alt+{key}", { key })); return; }
    const combo = [...m, key].join("+");
    if (combo.toLowerCase() === reloadKey.toLowerCase()) { setProblem(t("{key} is the game's reload key. Pick another key", { key: reloadKey })); return; }
    setProblem("");
    setPartial("");
    onChange(combo);
  };

  const shown = listening && partial ? partial : value;
  const note = problem || taken || hint;
  return (
    <div className={`field hotkey-field${taken || problem ? " bad" : ""}`}>
      {label && <label className="field-l" htmlFor={id}>{label}</label>}
      <span className="hotkey-row">
        <input id={id} readOnly value={shown} className="mono" aria-invalid={!!(taken || problem) || undefined} aria-describedby={note ? `${id}-note` : undefined}
          placeholder={listening ? t("Press the keys") : t("Click, then press the keys")}
          title={keep ? t("Click and press a key like F7, or a combo like Ctrl+Alt+M. Esc stops") : t("Click and press a combo like Ctrl+Alt+1. Backspace clears it, Esc stops")}
          onFocus={() => setListening(true)} onBlur={() => { setListening(false); setPartial(""); }}
          onKeyDown={onKeyDown} onKeyUp={(e) => { if (!mods(e).length) setPartial(""); }} />
        {value && !keep && <Button size="sm" variant="ghost" icon="x" title={t("Clear the hotkey")} onClick={() => { onChange(""); setProblem(""); }} />}
        {reset && value !== reset && <Button size="sm" variant="ghost" icon="undo" title={t("Put back {key}, the usual key", { key: reset })} onClick={() => { onChange(reset); setProblem(""); }}>{t("Use {key}", { key: reset })}</Button>}
      </span>
      {note && <span className="hint" id={`${id}-note`}>{note}</span>}
    </div>
  );
}
