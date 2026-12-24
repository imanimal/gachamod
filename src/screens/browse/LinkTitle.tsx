// A GameBanana page's name that turns into its address: a click (or Enter, or a controller's A) and the name becomes a
// field holding the link, all selected, so Ctrl+C copies it ("Link copied"). Paste or type another GameBanana link (a
// mod, a creator, a game's mods, a category) and press Enter to open that page in Browse (links.ts); one it can't open
// says why under the field. Escape or clicking away puts the name back. Dragging over the name selects it to copy, and
// leaves it a name. Owner: BROWSE area.
import { picksText } from "../../ui/Rename";
import { useEffect, useRef, useState, type ClipboardEvent, type CSSProperties, type ReactNode, type SyntheticEvent } from "react";
import { toast } from "../../ui/toast";
import { openBrowseLink, readBrowseLink } from "./links";
import { t } from "../../lib/i18n";

export function LinkTitle({ url, children, className, style }: { url: string; children: ReactNode; className?: string; style?: CSSProperties }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(url);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const name = useRef<HTMLSpanElement>(null);
  const refocus = useRef(false);
  useEffect(() => {
    if (editing) { field.current?.focus(); field.current?.select(); }
    else if (refocus.current) { refocus.current = false; name.current?.focus(); }
  }, [editing]);

  const open = () => { setText(url); setError(null); setEditing(true); };
  const close = (focusName: boolean) => { refocus.current = focusName; setEditing(false); setError(null); setBusy(false); };
  const go = async () => {
    const v = text.trim();
    if (!v || v === url) { close(true); return; }
    const link = readBrowseLink(v);
    if (!link) { setError(t("That isn't a link to a GameBanana mod, creator or section")); return; }
    setBusy(true);
    const why = await openBrowseLink(link);
    if (why) { setBusy(false); setError(why); field.current?.focus(); }
    else close(false);
  };
  // copying the link (or part of it that is one) says so, like every other copy of a link
  const onCopy = (e: ClipboardEvent<HTMLInputElement>) => {
    const el = e.currentTarget;
    const sel = el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0).trim();
    if (readBrowseLink(sel) || /^https?:\/\//i.test(sel)) toast(t("Link copied"));
  };
  // keys and presses in the field are the field's, not the drawer's or the page's
  const keep = (e: SyntheticEvent) => e.stopPropagation();

  if (!editing) {
    return (
      <span ref={name} role="button" tabIndex={0} data-no-drag className={`gb-linktitle${className ? ` ${className}` : ""}`} style={style}
        title={t("Click for the link. Paste another GameBanana link here to go there")} 
        onClick={(e) => { if (!picksText(e.currentTarget)) open(); }}
        onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); open(); } }}>{children}</span>
    );
  }
  return (
    <span className="gb-linkfield">
      <input ref={field} className="name-field" type="url" value={text} spellCheck={false} autoComplete="off" aria-label={t("GameBanana link")}
        aria-invalid={error ? true : undefined} aria-busy={busy || undefined}
        title={error ? undefined : t("Enter opens it in Browse, Esc puts the name back")}
        onChange={(e) => { setText(e.target.value); setError(null); }} onCopy={onCopy}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") { e.preventDefault(); void go(); }
          else if (e.key === "Escape") { e.preventDefault(); close(true); }
        }}
        onBlur={() => { if (!busy) close(false); }}
        onClick={keep} onDoubleClick={keep} onPointerDown={keep} onMouseDown={keep} />
      {error && <span className="gb-linkfield-err" role="alert">{error}</span>}
    </span>
  );
}
