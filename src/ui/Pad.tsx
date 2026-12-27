// A controller's buttons in the app's own drawings (ui/padGlyphs.ts), in the words of the connected one (lib/pad.ts):
//   PadKeys   the buttons of an explanation, always there: <PadKeys keys={[["view", "x"]]} />
//   PadHint   the button beside the control it presses, only while a controller is in use. Laid over the control's edge,
//             so it never moves or narrows anything; where exactly is the control's own CSS
//   KeyCap    a readable key ("Ctrl+F6", "Pad LB+Pad A"): a keycap, or the controller's buttons
// Owner: SHELL area.
import { useEffect, useSyncExternalStore, type CSSProperties, type ReactNode, type RefObject } from "react";
import { searchField } from "../lib/layers";
import { padOfLabel, padWords, usePad, usePadHints, type PadCombo, type PadKeys as Keys, type PadKind } from "../lib/pad";
import { glyphsOf, type Glyph } from "./padGlyphs";
import "./pad.css";

function Drawn({ glyph }: { glyph: Glyph }) {
  return (
    <svg className="padb" viewBox={`0 0 ${glyph.w} 24`} aria-hidden="true" style={{ "--padb-ar": glyph.w / 24 } as CSSProperties}>
      {glyph.shapes.map(([Tag, cls, at], i) => <Tag key={i} className={cls} {...at} />)}
    </svg>
  );
}

function Combo({ combo, kind }: { combo: PadCombo; kind: PadKind }) {
  const out: ReactNode[] = [];
  glyphsOf(combo, kind).forEach((g, i) => { if (i) out.push(<span key={`p${i}`} className="padk-plus">+</span>); out.push(<Drawn key={i} glyph={g} />); });
  return <span className="padk-c">{out}</span>;
}

/** Buttons in place of words. `quiet`: the words are said beside it already, so a screen reader skips the picture. */
export function PadKeys({ keys, quiet, className }: { keys: Keys; quiet?: boolean; className?: string }) {
  const { kind } = usePad();
  return (
    <span className={`padk${className ? ` ${className}` : ""}`} {...(quiet ? { "aria-hidden": true } : { role: "img", "aria-label": padWords(keys, kind) })}>
      {keys.map((c, i) => <Combo key={i} combo={c} kind={kind} />)}
    </span>
  );
}

/** The button that does what this control does, over its edge while a controller is in use. */
export function PadHint({ keys, className }: { keys: Keys; className?: string }) {
  const { connected, used, kind } = usePad();
  if (!connected) return null;
  return <span className={`padh${used ? "" : " is-idle"}${className ? ` ${className}` : ""}`} aria-hidden="true">{keys.map((c, i) => <Combo key={i} combo={c} kind={kind} />)}</span>;
}

// ── Y: the search ──
// Which field it goes to is only known from the page (lib/layers.ts searchField), so each one says when it comes and goes.
const lookers = new Set<() => void>();
const lookAgain = () => { window.setTimeout(() => lookers.forEach((f) => f()), 0); };
const onFields = (f: () => void) => { lookers.add(f); return () => { lookers.delete(f); }; };
/** A search field is on the page while this is. */
export function useSearchThere() { useEffect(() => { lookAgain(); return lookAgain; }, []); }
/** A controller is in use and its Y goes to this field, or with null to the search over everything. */
export function useYGoesTo(field: RefObject<HTMLInputElement | null> | null): boolean {
  const on = usePadHints();
  return useSyncExternalStore(onFields, () => { if (!on) return false; const to = searchField(); return field ? !!to && to === field.current : !to; });
}

/** A readable key as a keycap, a controller's as its buttons. */
export function KeyCap({ label, className = "kbd" }: { label: string; className?: string }) {
  const pad = padOfLabel(label);
  return pad ? <PadKeys keys={[pad]} /> : <span className={className}>{label}</span>;
}
