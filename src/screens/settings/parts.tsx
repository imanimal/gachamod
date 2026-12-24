// Small pieces every settings section uses. Owner: SETTINGS/AI area.
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Hint, RowLabel } from "../../ui/kit";
import { errorText, settings, xxmi } from "../../lib/api";
import { toast } from "../../ui/toast";
import { runsHere } from "../../lib/platform";

// ── a setting with a default, saved on change ──

export function useSetting(key: string, fallback: string): [string, (v: string) => void] {
  const [v, setV] = useState(fallback);
  useEffect(() => {
    let live = true;
    settings.get(key).then((x) => { if (live && x !== null) setV(x); }).catch(() => {});
    return () => { live = false; };
  }, [key]);
  const set = useCallback((nv: string) => {
    setV(nv);
    settings.set(key, nv).catch((e) => toast(errorText(e), true));
  }, [key]);
  return [v, set];
}

/** One row: a label, an optional short hint under it, the control on the right. `tip` is a hint on the label
 *  (kit.tsx Hint) for terms a basic modder may not know. */
type RowProps = { id?: string; label: string; hint?: string; tip?: string; children: ReactNode };

/** A row that needs Windows (lib/platform.ts) isn't drawn anywhere else. */
export function SetRow(props: RowProps) { return runsHere(props.id) ? <Row {...props} /> : null; }

function Row({ id, label, hint, tip, children }: RowProps) {
  const labelId = useId();
  const row = useRef<HTMLDivElement>(null);
  // A row whose only control is a switch flips it when its name is clicked, like a checkbox label. A name with a hint
  // opens the hint instead: an underlined word does the same thing everywhere
  const [sw, setSw] = useState<HTMLInputElement | null>(null);
  useEffect(() => {
    const all = row.current?.querySelectorAll<HTMLInputElement>('input[role="switch"]');
    setSw(all && all.length === 1 && !all[0].disabled ? all[0] : null);
  });
  return (
    <div className="set-row" id={id} ref={row}>
      <span><b id={labelId} className={sw && !tip ? "set-flips" : undefined}
        onClick={sw && !tip ? () => sw.click() : undefined}>{tip ? <Hint tip={tip}>{label}</Hint> : label}</b>{hint && <span className="hint">{hint}</span>}</span>
      <RowLabel.Provider value={labelId}>{children}</RowLabel.Provider>
    </div>
  );
}


/** Open XXMI Launcher, with a toast when it can't. */
export function openXxmi() { xxmi.open().catch((e) => toast(errorText(e), true)); }
