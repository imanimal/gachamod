// The small panel a menu entry of an extension opens: the entry's own page over whatever is on screen, with what the menu
// was opened on. Mounts itself on first use. Owner: EXTENSIONS area.
import { useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { extName, useExtensions } from "../../lib/extensions";
import { t } from "../../lib/i18n";
import { useGame } from "../../lib/store";
import type { IconName } from "../../ui/Icon";
import { Dialog } from "../../ui/kit";
import { ExtensionFrame, NeedsNote } from "./ExtensionFrame";
import type { Opened } from "./menus";

interface Panel { id: string; title: string; icon: IconName; on: Opened }
let current: { n: number; p: Panel } | null = null;
let n = 0;
const subs = new Set<() => void>();
const set = (p: Panel | null) => { current = p && { n: ++n, p }; subs.forEach((f) => f()); };
let mounted = false;

export function openExtPanel(p: Panel) {
  if (!mounted) {
    mounted = true;
    const el = document.createElement("div");
    document.body.appendChild(el);
    createRoot(el).render(<Host />);
  }
  set(p);
}

function Host() {
  const c = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => current);
  const ext = useExtensions()?.find((e) => e.id === c?.p.id);
  const game = useGame();
  if (!c || !ext?.manifest || !ext.enabled || !game) return null;
  const close = () => set(null);
  return (
    <Dialog key={c.n} title={c.p.title} icon={c.p.icon} className="ext-panel" onClose={close} footer={<span className="hint">{t("From the extension {name}", { name: extName(ext) })}</span>}>
      <NeedsNote ext={ext} />
      <ExtensionFrame ext={ext} slot="menu" game={game} character={c.p.on.character} menu={c.p.on.menu} onDone={close} />
    </Dialog>
  );
}
