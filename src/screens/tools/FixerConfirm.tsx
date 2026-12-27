// The question before a downloaded fixer runs for the first time: which mod it may repair and that Undo is there, then who made
// it, the page it came from, and that it's a program gachamod didn't make. One question covers every new fixer of a run. lib/fixes.ts asks through askFixers,
// which mounts itself on first use, and the backend starts no fixer without the yes (gacha-core fixers/consent.rs).
// Owner: FIXES area.
import { useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { errorText, shell, type FixVotes } from "../../lib/api";
import { votesLine } from "../../lib/fixes";
import { t, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { Button, Dialog, FOCUSABLE } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { FixerSupport } from "./FixerCredit";
import "./tools.css";

/** A fixer to ask about. */
export interface NewFixer {
  name: string;
  /** The GameBanana member or GitHub owner who posted it. Null when GameBanana doesn't say. */
  by: string | null;
  site: "GameBanana" | "GitHub";
  /** The page it came from, and how that reads on screen ("github.com/Vonksdesu/ZZZ-Mod-Fixer"). */
  url: string; page: string;
  /** Where its author takes support, when known. */
  support?: string;
  /** The player said yes to it before, and it's another version now or a file in it changed. */
  changed: boolean;
  /** How this version of it went for other players. */
  votes?: FixVotes | null;
}

/** What they would run on: the mods by name, and the game version they broke with when it's the same for all. */
export interface FixerJob { mods: string[]; version: string }

interface Ask { fixers: NewFixer[]; admin: boolean; on: FixerJob; pressed: Element | null; answer: (yes: boolean) => void }

let current: Ask | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
let mounted = false;

/** Ask before these fixers run. `admin`: gachamod runs as administrator, so they would too. `pressed`: the control the
 *  fix was started from. True once the player says yes; false for Cancel, Esc or a click outside. */
export function askFixers(fixers: NewFixer[], admin: boolean, on: FixerJob, pressed: Element | null): Promise<boolean> {
  if (!mounted) {
    mounted = true;
    const el = document.createElement("div");
    document.body.appendChild(el);
    createRoot(el).render(<Host />);
  }
  current?.answer(false);
  return new Promise((resolve) => { current = { fixers, admin, on, pressed, answer: resolve }; emit(); });
}

function done(yes: boolean) {
  const a = current;
  current = null;
  emit();
  a?.answer(yes);
  // a pressed fix button is off while the fix runs, so the dialog can't hand focus back to it: a control beside it keeps
  // the place until the button is on again
  const pressed = a?.pressed;
  if (!(pressed instanceof HTMLElement) || !pressed.isConnected || !pressed.matches(":disabled")) return;
  let beside: HTMLElement | null = null;
  for (let p = pressed.parentElement; p && !beside; p = p.parentElement) beside = p.querySelector<HTMLElement>(FOCUSABLE);
  beside?.focus({ preventScroll: true });
  const watch = new MutationObserver(() => {
    if (pressed.matches(":disabled")) return;
    watch.disconnect();
    if (document.activeElement === beside) pressed.focus({ preventScroll: true });
  });
  watch.observe(pressed, { attributes: true, attributeFilter: ["disabled"] });
}

function Host() {
  const a = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => current);
  if (!a) return null;
  const n = a.fixers.length, { mods, version } = a.on, names = oxford(mods, 4);
  return (
    <Dialog icon="wand" onClose={() => done(false)}
      title={n > 1 ? tn(n, "Run {n} fixer?", "Run {n} fixers?") : t("Run {tool}?", { tool: a.fixers[0]!.name })} footer={<>
        {/* starts on Cancel, so a stray Enter or A press runs nothing */}
        <Button variant="ghost" autoFocus onClick={() => done(false)}>{t("Cancel")}</Button>
        <Button variant="primary" onClick={() => done(true)}>{tn(n, "Run it", "Run them")}</Button>
      </>}>
      <p className="fx-ask-what">{mods.length === 1
        ? (version ? t("This may repair {mod} for the {version} update. gachamod keeps a copy of the mod first, and Undo puts it back.", { mod: names, version }) : t("This may repair {mod}. gachamod keeps a copy of the mod first, and Undo puts it back.", { mod: names }))
        : tn(n, "This may repair {mods}. gachamod keeps a copy of each first, and Undo puts them back.", "These may repair {mods}. gachamod keeps a copy of each first, and Undo puts them back.", { mods: names })}</p>
      <p>{tn(n, "This is a program that will run on this PC. gachamod didn't make it.", "These are programs that will run on this PC. gachamod didn't make them.")}</p>
      <ul className="fx-ask">
        {a.fixers.map((f) => {
          const open = { title: t("Open {url} in your browser", { url: f.url }), onClick: () => void shell.openUrl(f.url).catch((e) => toast(errorText(e), true)) };
          return (
            <li key={f.url}>
              {n > 1 && <strong>{f.name}</strong>}
              <span>{f.by ? t("Made by {name} on {site}", { name: f.by, site: f.site }) : t("From {site}", { site: f.site })}</span>
              {f.votes && <span>{votesLine(f.votes)}</span>}
              {f.changed && <span>{t("Changed since you last said yes to it")}</span>}
              <div className="row">
                <span className="grow"><button type="button" className="link-btn hint" tabIndex={-1} {...open}>{f.page}</button></span>
                <FixerSupport by={f.by ?? undefined} support={f.support} />
                <Button size="sm" variant="ghost" icon="external" {...open}>{f.site === "GameBanana" ? t("Open on GameBanana") : t("Open page")}</Button>
              </div>
            </li>
          );
        })}
      </ul>
      {a.admin && <p>{tn(n, "gachamod runs as administrator, so the fixer will too.", "gachamod runs as administrator, so the fixers will too.")}</p>}
      <p className="hint">{tn(n, "You won't be asked about it again unless it changes.", "You won't be asked about them again unless they change.")}</p>
    </Dialog>
  );
}
