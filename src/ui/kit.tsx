// The UI kit: every screen builds from these, so the app looks and behaves the same everywhere and a theme only has
// to style this list of classes (docs/spec.md, "UI kit"). Props are the contract; markup may gain decoration spans.
import { createContext, useCallback, useContext, useEffect, useId, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type CSSProperties, type KeyboardEvent as KeyEvent, type MouseEvent, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "./Icon";
import { leave } from "./motion";
import { STUCK_MS, seconds, useActivity, useElapsed } from "../lib/activity";
import { actsFor, opened, whenOver } from "../lib/clickWait";
import { drawRing, type Ring } from "./ring";
import { LazyImg } from "./LazyImg";
import { Popover } from "./Popover";
import { openFeedback } from "../lib/feedback";
import { t, tn } from "../lib/i18n";
import type { PadButton } from "../lib/pad";
import { PadHint, PadKeys, useSearchThere, useYGoesTo } from "./Pad";

const cx = (...c: Array<string | false | null | undefined>) => c.filter(Boolean).join(" ");

// ── buttons ──

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
export type Size = "sm" | "md" | "lg";

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant; size?: Size; icon?: IconName; iconRight?: IconName;
  /** Its work goes on: the button greys out and carries the loading ring (ui/ring.ts), as every control does by itself
   *  while the work a click on it started goes on (lib/clickWait.ts). Pass it for work something else started, or that
   *  starts no backend call or web request. It keeps the focus, and a click on it pulses the ring and starts nothing. */
  busy?: boolean;
  /** Its work goes on and a press still counts (Cancel): the ring without the grey. */
  works?: boolean;
  /** How far the busy job is (0..1): the ring fills with it, and a tint fills the button. From `useProgress`
   *  (lib/progress.ts). */
  progress?: number | null;
  /** The controller's button that presses it, shown on its edge while a controller is in use. */
  pad?: PadButton;
};

/** The loading ring on `ref` while it's busy, in its icon's place or over its words. `free`: it takes presses meanwhile. */
function useRing(ref: RefObject<HTMLElement | null>, busy: boolean, progress: number | null | undefined, free = false) {
  const ring = useRef<Ring | null>(null);
  useLayoutEffect(() => {
    if (!busy || !ref.current) return;
    // Cancel that turned into Stopping: the ring that went took the mark along
    if (!free) ref.current.setAttribute("aria-busy", "true");
    const mine = drawRing(ref.current, null, null);
    mine.free(free);
    ring.current = mine;
    return () => { ring.current = null; mine.end(false); };
  }, [busy, free]); // eslint-disable-line react-hooks/exhaustive-deps
  // its words can change meanwhile, and the ring goes along
  useLayoutEffect(() => { ring.current?.progress(progress ?? null); });
}

/** A button with text. `primary` is for the one main action of a screen or dialog. */
export function Button({ variant = "secondary", size = "md", icon, iconRight, busy, works, progress, pad, children, className, disabled, type = "button", onClick, ...rest }: BtnProps) {
  const ref = useRef<HTMLButtonElement>(null);
  useRing(ref, !!(busy || works), progress, !!works);
  return (
    <button ref={ref} type={type} className={cx("btn", `btn-${variant}`, `btn-${size}`, busy && "busy", className)} disabled={disabled && !busy} aria-disabled={busy || undefined} aria-busy={busy || undefined}
      onClick={busy ? undefined : onClick} {...rest}>
      {icon && <Icon name={icon} />}
      {children !== undefined && <span className="btn-t">{children}</span>}
      {iconRight && <Icon name={iconRight} className="btn-ir" />}
      {(busy || works) && <Fill value={progress} />}
      {pad && <PadHint keys={[[pad]]} />}
    </button>
  );
}

const markFilled = (el: HTMLElement | null) => {
  const box = el?.parentElement;
  box?.setAttribute("data-filled", "");
  return () => box?.removeAttribute("data-filled");
};
/** How far a wait is, as a tint filling whatever it sits in (a button, a chip, a row) from the start edge. Put it
 *  last among the children; nothing shows while the amount is unknown. The parent gets its place from CSS. */
export function Fill({ value, tone }: { value: number | null | undefined; tone?: string }) {
  if (value === null || value === undefined) return null;
  const v = Math.max(0, Math.min(1, value));
  return (
    <span ref={markFilled} className="wait-fill" aria-hidden="true" style={tone ? ({ "--fill-tone": tone } as CSSProperties) : undefined}>
      <span className="wait-fill-bar" style={{ transform: `scaleX(${v})` }} />
    </span>
  );
}

/** An icon-only button. `label` is its tooltip and accessible name. `busy`, `progress` and `pad` are Button's. */
export function IconButton({ icon, label, variant = "ghost", size = "md", on, busy, progress, pad, className, disabled, type = "button", onClick, ...rest }:
  ButtonHTMLAttributes<HTMLButtonElement> & { icon: IconName; label: string; variant?: ButtonVariant; size?: Size; on?: boolean; busy?: boolean; progress?: number | null; pad?: PadButton }) {
  const ref = useRef<HTMLButtonElement>(null);
  useRing(ref, !!busy, progress);
  return (
    <button ref={ref} type={type} className={cx("ibtn", `btn-${variant}`, `btn-${size}`, on && "on", busy && "busy", className)} aria-label={label} title={label} aria-pressed={on}
      disabled={disabled && !busy} aria-disabled={busy || undefined} aria-busy={busy || undefined} onClick={busy ? undefined : onClick} {...rest}>
      <Icon name={icon} />
      <Fill value={progress} />
      {pad && <PadHint keys={[[pad]]} />}
    </button>
  );
}

/** Runs an async job with the button busy meanwhile. */
export function useBusy(): [boolean, (job: () => Promise<unknown>) => Promise<void>] {
  const [busy, setBusy] = useState(false);
  const run = useCallback(async (job: () => Promise<unknown>) => {
    setBusy(true);
    try { await job(); } finally { setBusy(false); }
  }, []);
  return [busy, run];
}

// ── inputs ──

/** Enter flips a switch or box like Space does; by itself a checkbox ignores it. */
const enterFlips = (e: KeyEvent<HTMLInputElement>) => { if (e.key === "Enter" && !e.repeat) { e.preventDefault(); e.currentTarget.click(); } };

/** `onChange` gets whether Shift was held (Shift+click on a mod's switch keeps its character's other mods on).
 *  `ariaLabel` names a switch that has no `label` of its own. */
/** The id of a row label that names the control in it (a settings row's title), so a bare Toggle there gets a name. */
export const RowLabel = createContext<string | undefined>(undefined);

export function Toggle({ checked, onChange, label, hint, disabled, size = "md", title, ariaLabel }:
  { checked: boolean; onChange: (v: boolean, shift: boolean) => void; label?: ReactNode; hint?: ReactNode; disabled?: boolean; size?: "sm" | "md"; title?: string; ariaLabel?: string }) {
  const rowLabel = useContext(RowLabel);
  const labelledBy = !ariaLabel && !label ? rowLabel : undefined;
  const [on, flip] = useFlip(checked);
  return (
    <label className={cx("toggle", `toggle-${size}`, on && "on", disabled && "off")} title={title}>
      <input type="checkbox" role="switch" checked={on} disabled={disabled} aria-label={ariaLabel} aria-labelledby={labelledBy} onKeyDown={enterFlips}
        onChange={(e) => { const v = e.target.checked, shift = (e.nativeEvent as { shiftKey?: boolean }).shiftKey === true; flip(v, () => onChange(v, shift)); }} />
      <span className="toggle-track" aria-hidden="true"><span className="toggle-knob" /></span>
      {(label || hint) && <span className="toggle-l">{label && <span className="toggle-t">{label}</span>}{hint && <span className="hint">{hint}</span>}</span>}
    </label>
  );
}

/** How long a switch waits for the list it's drawn from to be read again, once its work is done. */
const CATCH_UP_MS = 1500;
/** What a switch shows, and how it's flipped: it flips under the finger, and stays so while the work that started goes on
 *  (the ring in its knob says it does) and until the screen knows. Refused, or with nothing started, it goes back. */
function useFlip(checked: boolean): [boolean, (v: boolean, change: () => void) => void] {
  const [want, setWant] = useState<boolean | null>(null);
  const flips = useRef(0);
  if (want === checked) setWant(null);
  return [want ?? checked, (v, change) => {
    const mine = ++flips.current;
    setWant(v);
    change();
    whenOver((ok) => { window.setTimeout(() => { if (flips.current === mine) setWant(null); }, ok ? CATCH_UP_MS : 0); });
  }];
}

export function Checkbox({ checked, onChange, label, disabled, title }: { checked: boolean; onChange: (v: boolean) => void; label?: ReactNode; disabled?: boolean; title?: string }) {
  const [on, flip] = useFlip(checked);
  return (
    <label className={cx("check", on && "on", disabled && "off")} title={title}>
      <input type="checkbox" checked={on} disabled={disabled} onKeyDown={enterFlips} onChange={(e) => { const v = e.target.checked; flip(v, () => onChange(v)); }} />
      <span className="check-box" aria-hidden="true"><Icon name="check" /></span>
      {label && <span className="check-t">{label}</span>}
    </label>
  );
}

export function Chip({ on, onClick, onContextMenu, icon, img, count, children, title, className }:
  { on?: boolean; onClick?: () => void; onContextMenu?: (e: MouseEvent<HTMLElement>) => void; icon?: IconName; img?: string | null; count?: number; children: ReactNode; title?: string; className?: string }) {
  return (
    <button type="button" className={cx("chip", on && "on", className)} onClick={onClick} onContextMenu={onContextMenu} title={title ?? (typeof children === "string" ? children : undefined)} aria-pressed={on}>
      {img ? <LazyImg className="chip-img" src={img} alt="" /> : icon && <Icon name={icon} />}
      <span className="chip-t">{children}</span>
      {count !== undefined && <span className="chip-n">{count}</span>}
    </button>
  );
}

export function Segmented<T extends string>({ value, options, onChange, label, size = "md", disabled }:
  { value: T; options: Array<{ value: T; label: ReactNode; icon?: IconName; title?: string; /** Drawn behind the words. */ fill?: ReactNode }>; onChange: (v: T) => void; label?: string; size?: Size; disabled?: boolean }) {
  return (
    <div className={cx("seg", `seg-${size}`)} role="radiogroup" aria-label={label} aria-disabled={disabled || undefined}>
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={value === o.value} className={cx("seg-o", value === o.value && "on", !!o.fill && "has-fill")} disabled={disabled}
          onClick={() => onChange(o.value)} title={o.title ?? (typeof o.label === "string" ? o.label : undefined)}>
          {o.icon && <Icon name={o.icon} />}{o.label !== "" && <span>{o.label}</span>}{o.fill}
        </button>
      ))}
    </div>
  );
}

export function Tabs<T extends string>({ value, tabs, onChange }: { value: T; tabs: Array<{ value: T; label: ReactNode; icon?: IconName; count?: number; title?: string }>; onChange: (v: T) => void }) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((tab) => (
        <button key={tab.value} type="button" role="tab" aria-selected={value === tab.value} className={cx("tab", value === tab.value && "on")} onClick={() => onChange(tab.value)} title={tab.title}>
          {tab.icon && <Icon name={tab.icon} />}<span>{tab.label}</span>{tab.count !== undefined && <span className="tab-n">{tab.count}</span>}
        </button>
      ))}
    </div>
  );
}


/** A search box. "/", Ctrl+F and a controller's Y focus it (lib/keys.ts, lib/gamepad.ts). ArrowDown runs `onDown`, or
 *  `onEnter` when there is none, so it can move to the results. */
export function SearchField({ value, onChange, placeholder = t("Search"), onEnter, onDown, autoFocus, className, title }:
  { value: string; onChange: (v: string) => void; placeholder?: string; onEnter?: () => void; onDown?: () => void; autoFocus?: boolean; className?: string; title?: string }) {
  const box = useRef<HTMLInputElement>(null);
  useSearchThere();
  // the key that jumps here, or the controller's while one is in use, in the same place
  const y = useYGoesTo(box);
  return (
    <label className={cx("search", className)} title={title}>
      <Icon name="search" />
      <input ref={box} type="search" value={value} placeholder={placeholder} autoFocus={autoFocus} spellCheck={false}
        onChange={(e) => onChange(e.target.value)} onKeyDown={(e) => {
          if (e.key === "Enter") onEnter?.();
          if (e.key === "ArrowDown" && (onDown ?? onEnter)) { e.preventDefault(); (onDown ?? onEnter)!(); }
          if (e.key === "Escape" && value) { e.stopPropagation(); onChange(""); }
        }} />
      {value ? <button type="button" className="search-x" aria-label={t("Clear")} title={t("Clear (Esc)")} onClick={() => onChange("")}><Icon name="x" /></button>
        : y ? <span className="search-pad"><PadKeys keys={[["y"]]} quiet /></span> : <kbd className="search-k">/</kbd>}
    </label>
  );
}

/** A word that has a hint: underlined, with the question mark cursor. Pointing at it shows the hint, and pressing it (a
 *  click, a tap, Enter, Space, the controller's A) opens it until the next press or Escape (lib/keys.ts, installTips). */
export function Hint({ tip, children }: { tip: string; children: ReactNode }) {
  return <button type="button" className="hint-word" data-hint="" title={tip}>{children}</button>;
}

/** A labelled text field. `multiline` makes a textarea. */
/** A text box. `suggest`: an example shown as the placeholder; while the box is empty, Tab or the Tab chip at its end
 *  fills it in. */
export function TextField({ label, value, onChange, placeholder, hint, multiline, type = "text", mono, onBlur, autoFocus, disabled, rows = 3, suggest }:
  { label?: ReactNode; value: string; onChange: (v: string) => void; placeholder?: string; hint?: ReactNode; multiline?: boolean; type?: string; mono?: boolean; onBlur?: () => void; autoFocus?: boolean; disabled?: boolean; rows?: number; suggest?: string }) {
  // the hint sits outside the label, so it is read as the field's description and not as part of its name
  const id = useId();
  const hintId = hint ? `${id}-hint` : undefined;
  const box = useRef<HTMLInputElement & HTMLTextAreaElement>(null);
  const offer = !!suggest && !value && !disabled;
  const fill = () => {
    onChange(suggest!);
    // the caret goes after the example, ready to change it
    requestAnimationFrame(() => { const el = box.current; if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length); } });
  };
  const onKeyDown = (e: KeyEvent) => {
    if (offer && e.key === "Tab" && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.nativeEvent.isComposing) { e.preventDefault(); fill(); }
  };
  const common = { id, value, placeholder: suggest ?? placeholder, onBlur, autoFocus, disabled, spellCheck: !mono, "aria-describedby": hintId, ref: box, onKeyDown };
  const field = multiline
    ? <textarea {...common} rows={rows} onChange={(e) => onChange(e.target.value)} />
    : <input {...common} type={type} onChange={(e) => onChange(e.target.value)} />;
  return (
    <div className={cx("field", mono && "mono")}>
      {label && <label className="field-l" htmlFor={id}>{label}</label>}
      {suggest ? (
        <span className={cx("field-box", multiline && "multi", offer && "offer")}>
          {field}
          {offer && <button type="button" className="field-suggest" onClick={fill} title={t("Use this example (Tab)")} aria-label={t("Use the example: {text}", { text: suggest })}><kbd>Tab</kbd></button>}
        </span>
      ) : field}
      {hint && <span className="hint" id={hintId}>{hint}</span>}
    </div>
  );
}

/** A drop-down list. Clicking it, Enter, Space or A on a controller opens a menu of the options by it (the system's
 *  own list can't be opened from a controller). `title` is a hover tip, and the accessible name when there is no
 *  `label`; with neither, a settings row's title names it (RowLabel). */
export function Select<T extends string>({ label, value, options, onChange, hint, disabled, title }:
  { label?: ReactNode; value: T; options: Array<{ value: T; label: string }>; onChange: (v: T) => void; hint?: ReactNode; disabled?: boolean; title?: string }) {
  const rowLabel = useContext(RowLabel);
  const id = useId();
  const hintId = hint ? `${id}-hint` : undefined;
  const [open, setOpen] = useState<HTMLSelectElement | null>(null);
  // a second click, Enter or Space on the list closes the menu it opened
  const toggle = (el: HTMLSelectElement) => { if (!disabled) setOpen((o) => (o ? null : el)); };
  const name = typeof label === "string" ? label : title;
  return (
    <div className="field" title={title}>
      {label && <label className="field-l" htmlFor={id}>{label}</label>}
      <span className={cx("select", open && "is-open")}>
        <select id={id} value={value} disabled={disabled} aria-label={label ? undefined : title} aria-labelledby={!label && !title ? rowLabel : undefined}
          aria-describedby={hintId} onChange={(e) => onChange(e.target.value as T)}
          // the system's list opens on mousedown: stop it there and open the app's menu on click instead
          onMouseDown={(e) => { if (e.button !== 0) return; e.preventDefault(); e.currentTarget.focus({ preventScroll: true }); }}
          onClick={(e) => toggle(e.currentTarget)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " " || e.key === "F4" || (e.altKey && (e.key === "ArrowDown" || e.key === "ArrowUp"))) { e.preventDefault(); toggle(e.currentTarget); }
          }}>
          {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
        </select>
        <Icon name="down" />
      </span>
      {hint && <span className="hint" id={hintId}>{hint}</span>}
      {open && (
        <Popover anchor={open} onClose={() => setOpen(null)} role="menu" label={name} labelledBy={name ? undefined : rowLabel}
          align="start" width={`${Math.max(open.offsetWidth, 160)}px`}>
          {/* the .menu wrapper takes the same theme rules as every other menu; the popover stays the menu role */}
          <div className="menu" role="none">
            {options.map((o) => (
              <button key={o.value} type="button" role="menuitemradio" aria-checked={o.value === value} className={cx("menu-i", o.value === value && "on")}
                onClick={() => { actsFor(open.closest(".select"), false); setOpen(null); if (o.value !== value) onChange(o.value); }}>
                <span className="menu-c">{o.value === value && <Icon name="check" />}</span>
                <span className="menu-t">{o.label}</span>
              </button>
            ))}
          </div>
        </Popover>
      )}
    </div>
  );
}

// ── layout ──

/** The top of every screen: title, a line under it, actions on the right, and optional content below (filters). */
export function PageHeader({ title, sub, icon, actions, end, children }: { title: ReactNode; sub?: ReactNode; icon?: IconName; actions?: ReactNode; end?: ReactNode; children?: ReactNode }) {
  // once the page scrolls, a sticky header (the game themes have one) folds to its controls: is-stuck hides the
  // subtitle and keeps rows of chips on one line, so it takes a strip instead of a quarter of the window
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    const el = ref.current;
    const view = el?.closest<HTMLElement>(".view");
    if (!el || !view) return;
    let on = false;
    // Folding takes height out of the page (a lot when every character chip is showing). The scroll moves by that
    // height so the mods stay put, and the header only folds when that move still leaves it well past the unfold
    // line. Otherwise fold and unfold would trigger each other and throw the page back to the top.
    let need = 60; // scroll needed before folding: 60 plus the height the fold takes, learned on each fold
    let moving: Animation[] = [];
    const parts = (sel: string) => [...el.querySelectorAll<HTMLElement>(sel)];
    // by the first control: a folded group may have no box of its own (library.css)
    const place = (c: HTMLElement) => (c.firstElementChild ?? c).getBoundingClientRect();
    const set = (v: boolean) => {
      for (const a of moving) a.cancel();
      moving = [];
      const h = el.offsetHeight;
      const s = view.scrollTop;
      // where the controls were, so unfolding can carry them from there
      const controls = parts(":scope > .page-h-row > :is(.page-h-a, .page-h-end), :scope > .page-h-more");
      const top = el.getBoundingClientRect().top;
      const was = controls.map(place);
      const anchor = view.style.overflowAnchor;
      view.style.overflowAnchor = "none";
      el.classList.toggle("is-stuck", v);
      const lost = v ? h - el.offsetHeight : el.offsetHeight - h;
      need = 60 + Math.max(0, lost);
      if (v && s - lost < 60) el.classList.remove("is-stuck"); // not far enough yet, leave the page as it was
      else {
        // at once: the view scrolls smoothly by default, which would slide the mods by the height the header changed
        on = v; view.scrollTo({ top: v ? s - lost : s + lost, behavior: "instant" });
        if (!v) unfold(lost, top, controls, was);
      }
      view.style.overflowAnchor = anchor;
    };
    // Unfolding slides the header down from its folded height and fades the title in, instead of popping in. The
    // layout is final at once (the page under it doesn't move); only the header's picture moves.
    const unfold = (grew: number, top: number, controls: HTMLElement[], was: DOMRect[]) => {
      if (typeof el.animate !== "function" || document.documentElement.dataset.motion === "reduced" || grew < 1) return;
      const opts: KeyframeAnimationOptions = { duration: 220, easing: "cubic-bezier(.2, 0, 0, 1)" };
      moving.push(el.animate([{ translate: `0 ${-grew}px` }, { translate: "0 0" }], opts));
      // a control that moved more than the header did (beside the title now) glides from where it was
      const at = el.getBoundingClientRect().top;
      controls.forEach((c, i) => {
        const r = place(c), w = was[i]!;
        const dx = w.left - r.left, dy = w.top - top - (r.top - at - grew);
        if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) moving.push(c.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], opts));
      });
      for (const p of parts(":scope > .page-h-row > .page-h-t, :scope > .page-h-ghost")) {
        moving.push(p.animate({ opacity: [0, Number(getComputedStyle(p).opacity)] }, opts));
      }
    };
    const sticky = () => getComputedStyle(el).position === "sticky";
    const check = () => {
      const at = view.scrollTop;
      if (on ? at <= 8 || !sticky() : at > need && sticky()) set(!on);
    };
    // the page may be scrolled already (another tab of it): looked at in the next frame, once everything has mounted
    const first = requestAnimationFrame(check);
    view.addEventListener("scroll", check, { passive: true });
    return () => { cancelAnimationFrame(first); view.removeEventListener("scroll", check); for (const a of moving) a.cancel(); };
  }, []);
  return (
    <header ref={ref} className="page-h">
      {typeof title === "string" && <span className="page-h-ghost" aria-hidden="true">{title}</span>}
      <div className="page-h-row">
        <div className="page-h-t">
          <h1>{icon && <Icon name={icon} />}<span>{title}</span></h1>
          {sub && <p className="page-h-sub">{sub}</p>}
        </div>
        {end && <div className="page-h-end">{end}</div>}
        {actions && <div className="page-h-a">{actions}</div>}
      </div>
      {children && <div className="page-h-more">{children}</div>}
    </header>
  );
}

/** A titled block of a screen. */
export function Panel({ title, icon, actions, children, className, id, flush, count }:
  { title?: ReactNode; icon?: IconName; actions?: ReactNode; children: ReactNode; className?: string; id?: string; flush?: boolean; count?: ReactNode }) {
  return (
    <section className={cx("panel", flush && "flush", className)} id={id}>
      {(title || actions) && (
        <header className="panel-h">
          {title && <h2 className="panel-t">{icon && <Icon name={icon} />}<span>{title}</span>{count !== undefined && <span className="panel-n">{count}</span>}</h2>}
          {actions && <div className="panel-a">{actions}</div>}
        </header>
      )}
      <div className="panel-b">{children}</div>
    </section>
  );
}

/** A clickable or static card. Grids of cards use `.cards` (auto-fill) on the parent. */
export function Card({ children, onClick, selected, className, style, title, disabled }:
  { children: ReactNode; onClick?: () => void; selected?: boolean; className?: string; style?: CSSProperties; title?: string; disabled?: boolean }) {
  if (onClick) {
    return <button type="button" className={cx("card", "card-btn", selected && "sel", className)} onClick={onClick} style={style} title={title} disabled={disabled}>{children}</button>;
  }
  return <div className={cx("card", selected && "sel", className)} style={style} title={title}>{children}</div>;
}

export function Toolbar({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cx("toolbar", className)}>{children}</div>;
}

/** A label: value row for detail lists. */
export function Row({ label, children, hint }: { label: ReactNode; children: ReactNode; hint?: ReactNode }) {
  return <div className="kv"><span className="kv-l">{label}</span><span className="kv-v">{children}</span>{hint && <span className="hint">{hint}</span>}</div>;
}

// ── status ──

export type Tone = "accent" | "ok" | "warn" | "bad" | "info" | "muted";

/** A small tag. With `onClick` it is a button that opens what it names (the mod's toggles, its conflicts): a tag
 *  that says something is there takes you to it. */
export function Badge({ tone = "muted", children, icon, title, onClick, className }: { tone?: Tone; children: ReactNode; icon?: IconName; title?: string; onClick?: (e: MouseEvent<HTMLButtonElement>) => void; className?: string }) {
  const cls = cx("badge", `t-${tone}`, className);
  const label = children || children === 0 ? <span className="badge-t">{children}</span> : null;
  if (onClick) return <button type="button" className={cls} title={title} onClick={onClick}>{icon && <Icon name={icon} />}{label}</button>;
  return <span className={cls} title={title}>{icon && <Icon name={icon} />}{label}</span>;
}

/** 0..1, or null for an unknown amount. */
export function Progress({ value, tone = "accent", label }: { value: number | null; tone?: Tone; label?: string }) {
  return (
    <div className={cx("progress", `t-${tone}`, value === null && "indet")} role="progressbar" aria-label={label}
      aria-valuenow={value === null ? undefined : Math.round(value * 100)} aria-valuemin={0} aria-valuemax={100}>
      <span className="progress-bar" style={value === null ? undefined : { width: `${Math.max(0, Math.min(1, value)) * 100}%` }} />
    </div>
  );
}

/** The loading ring. `value`, 0 to 1: it fills instead of turning. */
export function Spinner({ size, value }: { size?: number; value?: number | null }) {
  const far = value !== null && value !== undefined;
  return <span className="spin" aria-hidden="true" data-far={far || undefined}
    style={{ ...(size ? { width: size, height: size } : null), ...(far ? { "--ring-p": Math.max(.03, value) } : null) } as CSSProperties} />;
}

/** A wait that says what it's for. After a few seconds it counts up, and past ten it says what could be holding it:
 *  `hold`, or else whatever gachamod is waiting on right now (lib/activity.ts). `children` go below it (skeletons). */
export function Waiting({ what, hold, className, children }: { what: string; hold?: string; className?: string; children?: ReactNode }) {
  const [since] = useState(Date.now);
  const s = useElapsed(since);
  const running = useActivity()[0];
  const long = s * 1000 >= STUCK_MS;
  const fault = hold === undefined && !running;
  const why = hold ?? (running ? running.hold
    : t("Nothing is running in the background, so this may be a fault in gachamod. Go to another page and back, or send feedback."));
  return (
    <div className={cx("waiting", className)} role="status" aria-live="polite" aria-busy="true">
      <p className="waiting-t"><Spinner /><span>{what}{s >= 3 ? ` (${seconds(s)})` : ""}</span></p>
      {long && why && <p className="waiting-hold">{why}</p>}
      {long && fault && <Button size="sm" icon="help" onClick={() => openFeedback({ text: t("Stuck on \"{what}\" for {time}.", { what, time: seconds(s) }) })}>{t("Send feedback")}</Button>}
      {children}
    </div>
  );
}

export function Skeleton({ w, h, round, className }: { w?: number | string; h?: number | string; round?: boolean; className?: string }) {
  return <span className={cx("skel", round && "round", className)} style={{ width: w, height: h }} aria-hidden="true" />;
}

export function Empty({ icon, title, children, actions }: { icon: IconName; title: string; children?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="empty">
      <span className="empty-i"><Icon name={icon} /></span>
      <h3>{title}</h3>
      {children && <p>{children}</p>}
      {actions && <div className="empty-a">{actions}</div>}
    </div>
  );
}

/** A round picture with initials when there is none. `ring` draws an accent ring (current, active). */
export function Avatar({ src, name, size = 40, ring, square, className }: { src?: string | null; name: string; size?: number; ring?: boolean; square?: boolean; className?: string }) {
  // the address that failed, so a new picture gets its own try
  const [broken, setBroken] = useState<string | null>(null);
  const initials = name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]!.toUpperCase()).join("") || "?";
  return (
    <span className={cx("avatar", ring && "ring", square && "square", className)} style={{ width: size, height: size, fontSize: size * 0.38 }} title={name}>
      {src && broken !== src ? <LazyImg src={src} alt="" onError={() => setBroken(src)} /> : <span className="avatar-t">{initials}</span>}
    </span>
  );
}

export function Kbd({ children }: { children: ReactNode }) { return <kbd className="kbd">{children}</kbd>; }

// ── layers ──

/** Escape closes the layer, but only while its `.overlay` is the top one: with a dialog open over a drawer, one
 *  press closes the dialog and leaves the drawer. Every layer listens on window, so stopping the event can't do this. */
function useEscape(layer: RefObject<HTMLElement | null>, close: () => void) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      const layers = document.querySelectorAll(".overlay");
      if (!layer.current || layers[layers.length - 1] !== layer.current) return;
      e.stopPropagation();
      close();
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [layer, close]);
}

const layerHost = () => document.querySelector(".app") ?? document.body;

export const FOCUSABLE = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';
/** True when a window or drawer is open and `el` is on the screen behind it, so its keys shouldn't act. */
export function behindLayer(el: Element): boolean {
  const layers = document.querySelectorAll(".overlay");
  const top = layers[layers.length - 1];
  return !!top && !top.contains(el);
}

const shown = (el: HTMLElement) => el.offsetParent !== null || el.getClientRects().length > 0;

/** A window, drawer or menu is the answer to the press that opened it: what it loads for itself shows in it. */
export const useOpened = () => useLayoutEffect(opened, []);

/** Keyboard focus for a window or drawer: it moves in when the layer opens (unless something inside took it with
 *  autoFocus), Tab and Shift+Tab go round inside it while it is the top layer, and closing puts focus back on
 *  whatever opened it. `box` is the window itself, `layer` the overlay around it. */
function useLayerFocus(box: RefObject<HTMLElement | null>, layer: RefObject<HTMLElement | null>) {
  // read during the first render, before any autoFocus inside the layer moves it
  const [opener] = useState(() => document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null);
  useOpened();
  useEffect(() => {
    const el = box.current;
    if (el && !el.contains(document.activeElement)) el.focus({ preventScroll: true });
    const tab = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
      const own = layer.current, inner = box.current;
      if (!own || !inner) return;
      // only the layer on top, and not while a menu that floats above it has the keys
      const layers = document.querySelectorAll(".lightbox, .overlay");
      if (layers[layers.length - 1] !== own) return;
      const at = document.activeElement as HTMLElement | null;
      if (at && !own.contains(at) && at.closest(".popover, .ctx")) return;
      const items = [...inner.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(shown);
      if (!items.length) { e.preventDefault(); inner.focus({ preventScroll: true }); return; }
      const first = items[0]!, last = items[items.length - 1]!;
      const inside = !!at && inner.contains(at);
      if (e.shiftKey ? (!inside || at === first || at === inner) : (!inside || at === last)) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      }
    };
    window.addEventListener("keydown", tab);
    return () => {
      window.removeEventListener("keydown", tab);
      // back to the opener once the layer is gone, unless focus already went somewhere on purpose
      const now = document.activeElement;
      const lost = !now || now === document.body || !now.isConnected || !!(box.current && box.current.contains(now));
      if (lost && opener?.isConnected) window.setTimeout(() => {
        const a = document.activeElement;
        if ((!a || a === document.body) && opener.isConnected) opener.focus({ preventScroll: true });
      }, 0);
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
}

/** A centred window over a scrim. `locked` says why it can't close yet (work is running). */
export function Dialog({ title, icon, onClose, children, footer, size = "md", locked, className }:
  { title: ReactNode; icon?: IconName; onClose: () => void; children: ReactNode; footer?: ReactNode; size?: "sm" | "md" | "lg" | "xl"; locked?: string; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLElement>(null);
  const close = useCallback(() => { if (!locked) leave(ref.current, onClose); }, [onClose, locked]);
  const titleId = useId();
  useEscape(ref, close);
  useLayerFocus(box, ref);
  return createPortal(
    <div ref={ref} className="overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) close(); }}>
      <section ref={box} className={cx("dialog", `dialog-${size}`, className)} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1} style={{ outline: "none" }}>
        <header className="dialog-h">
          <h2 id={titleId}>{icon && <Icon name={icon} />}<span>{title}</span></h2>
          <IconButton icon="x" label={locked ?? t("Close (Esc)")} onClick={close} disabled={!!locked} pad={locked ? undefined : "b"} />
        </header>
        <div className="dialog-b">{children}</div>
        {footer && <footer className="dialog-f">{footer}</footer>}
      </section>
    </div>, layerHost());
}

/** A panel that slides in from the right (mod details, a GameBanana page). */
interface DrawerProps { title: ReactNode; onClose: () => void; children: ReactNode; footer?: ReactNode; width?: string; actions?: ReactNode; className?: string;
  /** Drawn in the page as a pane (the "Three panes" Mods layout) instead of sliding in over it: no layer, focus stays
   *  where it was, and Escape closes it only from inside. */
  docked?: boolean }

/** A panel at the right edge with a title, a close button and an optional footer. */
export function Drawer(props: DrawerProps) {
  return props.docked ? <DockedDrawer {...props} /> : <LayerDrawer {...props} />;
}

function DockedDrawer({ title, onClose, children, footer, actions, className }: DrawerProps) {
  const box = useRef<HTMLElement>(null);
  const titleId = useId();
  const close = () => {
    // a field that saves when it loses focus saves now, before the pane empties
    const a = document.activeElement;
    if (a instanceof HTMLElement && box.current?.contains(a)) a.blur();
    onClose();
  };
  return (
    <aside ref={box} className={cx("drawer", "is-docked", className)} aria-labelledby={titleId}
      onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented && !behindLayer(e.currentTarget)) { e.stopPropagation(); close(); } }}>
      <header className="drawer-h">
        <h2 id={titleId}>{title}</h2>
        {actions}
        <IconButton icon="x" label={t("Close (Esc)")} onClick={close} />
      </header>
      <div className="drawer-b">{children}</div>
      {footer && <footer className="drawer-f">{footer}</footer>}
    </aside>
  );
}

function LayerDrawer({ title, onClose, children, footer, width = "min(46rem, 92vw)", actions, className }: DrawerProps) {
  const ref = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLElement>(null);
  const close = useCallback(() => {
    // a field that saves when it loses focus (a mod's name, notes, tags) saves now, before the drawer goes
    const a = document.activeElement;
    if (a instanceof HTMLElement && box.current?.contains(a)) { a.blur(); box.current.focus({ preventScroll: true }); }
    leave(ref.current, onClose);
  }, [onClose]);
  const titleId = useId();
  useEscape(ref, close);
  useLayerFocus(box, ref);
  return createPortal(
    // the second press of a double-click (the first one opened it) doesn't close it
    <div ref={ref} className="overlay overlay-side" onMouseDown={(e) => { if (e.target === e.currentTarget && e.detail < 2) close(); }}>
      <aside ref={box} className={cx("drawer", className)} style={{ width, outline: "none" }} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}>
        <header className="drawer-h">
          <h2 id={titleId}>{title}</h2>
          {actions}
          <IconButton icon="x" label={t("Close (Esc)")} onClick={close} pad="b" />
        </header>
        <div className="drawer-b">{children}</div>
        {footer && <footer className="drawer-f">{footer}</footer>}
      </aside>
    </div>, layerHost());
}

/** A yes/no question. Use only for things that can't be undone; everything else acts and offers Undo. */
export function Confirm({ title, children, yes = t("OK"), danger, onYes, onClose }:
  { title: string; children?: ReactNode; yes?: string; danger?: boolean; onYes: () => void | Promise<void>; onClose: () => void }) {
  const [busy, run] = useBusy();
  return (
    <Dialog title={title} onClose={onClose} size="sm" footer={<>
      {/* a risky question starts on Cancel, so a stray Enter or A press doesn't do it */}
      <Button variant="ghost" autoFocus={danger} onClick={onClose}>{t("Cancel")}</Button>
      <Button variant={danger ? "danger" : "primary"} busy={busy} autoFocus={!danger} onClick={() => void run(async () => { await onYes(); onClose(); })}>{yes}</Button>
    </>}>
      {children}
    </Dialog>
  );
}

/** A menu of actions for a Popover (ui/Popover.tsx). */
export function Menu({ items }: { items: Array<{ label: string; icon?: IconName; onClick: () => void; danger?: boolean; disabled?: boolean; hint?: string } | "-"> }) {
  return (
    <div className="menu" role="menu">
      {items.map((it, i) => it === "-" ? <hr key={i} /> : (
        <button key={it.label} type="button" role="menuitem" className={cx("menu-i", it.danger && "danger")} disabled={it.disabled} onClick={it.onClick} title={it.hint}>
          {it.icon && <Icon name={it.icon} />}<span>{it.label}</span>
        </button>
      ))}
    </div>
  );
}

// ── formatting ──

export function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n >= 10_000_000 ? 0 : 1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(n >= 10_000 ? 0 : 1)}K`;
  return String(n);
}

/** A size in words: "820 MB", "1.0 GB". From 1,000 on it takes the next unit, so nothing reads "1022 MB". */
export function formatBytes(bytes: number): string {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0, v = bytes;
  while (v >= 999.5 && i < u.length - 1) { v /= 1024; i++; }
  return `${v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)} ${u[i]}`;
}

/** "3 days ago", "just now", from unix seconds. */
export function timeAgo(unixSecs: number, now = Date.now()): string {
  const s = Math.max(0, Math.floor(now / 1000 - unixSecs));
  if (s < 60) return t("just now");
  const m = Math.floor(s / 60); if (m < 60) return tn(m, "{n} min ago", "{n} min ago");
  const h = Math.floor(m / 60); if (h < 24) return tn(h, "{n} h ago", "{n} h ago");
  const d = Math.floor(h / 24); if (d < 30) return d === 1 ? t("yesterday") : tn(d, "{n} day ago", "{n} days ago");
  const mo = Math.floor(d / 30); if (mo < 12) return mo === 1 ? t("a month ago") : tn(mo, "{n} month ago", "{n} months ago");
  const y = Math.floor(d / 365); return y <= 1 ? t("a year ago") : tn(y, "{n} year ago", "{n} years ago");
}

