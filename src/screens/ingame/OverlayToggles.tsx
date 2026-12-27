// A mod's toggles in the menu over the game, to change with a click (toggles.ts): a switch for on and off, steps for
// several looks, a button for the rest, each with its key beside it, which a click on its pencil rebinds. They sit in a
// column on the side of the menu away from the character, so the other side can clear while they change (lookThrough.ts).
// Used by Keys, and by My mods under the characters, where each is one line without its key (`dock`). Owner: INGAME area.
import { useRef } from "react";
import { errorText, modKeys, type GameId, type KeyLine, type KeyRow, type ModKeyList } from "../../lib/api";
import { stillBusy } from "../../lib/clickWait";
import { t } from "../../lib/i18n";
import type { NsfwMode } from "../../lib/prefs";
import type { DescKey } from "../../lib/keybinds";
import { menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { KeyChip, recordEdit } from "../../ui/KeyEditor";
import { Button, IconButton, Toggle } from "../../ui/kit";
import { rowTip } from "./KeyListParts";
import { descName } from "./keyDesc";
import { useTranslated } from "../../lib/translate";
import type { LookThrough } from "./lookThrough";
import { TilePic } from "./TilePic";
import { kindOf, rowKey, useToggles, type Toggles } from "./toggles";
import "../../ui/key-editor.css";

/** Rows closer together from here on, and two beside each other where there is room. */
const TIGHT = 10, TWO = 20;

export function TogglePanel({ game, m, desc, opened, view, look, onSay, dock, named, menu, onReset }: {
  game: GameId; m: ModKeyList;
  /** One line for each toggle, without its key. `named`: with the mod's name above, for several mods at once. */
  dock?: boolean; named?: boolean;
  /** The mod's right-click menu. */
  menu?: () => MenuEntry[];
  /** Every toggle back to how the mod starts. My mods has the button for it above the list. */
  onReset?: () => void;
  /** What the mod's page calls its keys. */
  desc: DescKey[] | undefined;
  opened: number; view: NsfwMode; look: LookThrough;
  /** A line for the bottom of the menu. */
  onSay: (text: string, bad?: boolean) => void;
}) {
  const toggles = useToggles(game, m, opened, (state, why) => {
    if (state === "start") look.start();
    else if (state === "shown") look.shown();
    else { look.end(); if (why) onSay(t("{note}.", { note: why }), true); }
  });
  // one rebind at a time. The keys stay enabled meanwhile, so the one in focus keeps the focus
  const busy = useRef(false);
  /** Write the keys the player pressed to the mod's ini. The list reads itself again when the keys change. */
  const rebind = async (r: KeyRow, l: KeyLine, binding: string) => {
    if (busy.current) { stillBusy(); return; }
    busy.current = true;
    try {
      const edit = await modKeys.rebind(game, m.modId, { ini: r.ini, section: r.section, field: l.field, index: l.index }, binding);
      recordEdit(game, m.modId, edit, t("That's already the key"), t("Changed the key"));
    } catch (e) { onSay(errorText(e), true); } finally { busy.current = false; }
  };
  const n = m.rows.length;
  return (
    <div className={dock ? "ov-tp dock" : `ov-tp${n > TIGHT ? " tight" : ""}${n > TWO ? " two" : ""}`} role="group" aria-label={t("Toggles of {name}", { name: m.name })} onContextMenu={menu && menuHandler(menu)}>
      {dock ? named && <p className="ov-tname" title={m.name}>{m.name}</p> : <div className="ov-kmod-h">
        <span className={`ov-kpic${view === "blur" ? " blur" : ""}`}><TilePic view={view} preview={m.preview} thumb={m.thumb} /></span>
        <span className="ov-kmod-t">
          <span className="ov-kmod-n" title={m.name}>{m.name}</span>
          <span className="ov-kmod-s">{[m.character, !m.showing ? t("Off") : null, m.ownHelp && m.helpKey ? t("Has a key menu ({key})", { key: m.helpKey }) : null].filter(Boolean).join(", ")}</span>
        </span>
        {onReset && m.showing && <Button size="sm" variant="ghost" icon="undo" onClick={onReset} title={t("Every toggle back to how the mod starts")}>{t("Reset toggles")}</Button>}
      </div>}
      <ul className="ov-trows">
        {m.rows.map((r) => <ToggleRow key={rowKey(r)} r={r} m={m} toggles={toggles} dock={dock} said={descName(r, desc)} onBinding={(l, b) => void rebind(r, l, b)} />)}
      </ul>
    </div>
  );
}

function ToggleRow({ r, m, toggles, dock, said, onBinding }: { r: KeyRow; m: ModKeyList; toggles: Toggles; dock?: boolean; said: string | null; onBinding: (l: KeyLine, binding: string) => void }) {
  const at = toggles.at(r);
  const kind = kindOf(r, at);
  const what = useTranslated(said ?? r.what);
  const off = !m.showing;
  const tip = [dock && what, said && t("The mod's page says: {what}", { what: said }), said && r.what, dock && r.keys.length > 0 && r.keys.join(", "), rowTip(r, m.character)].filter(Boolean).join(". ") || undefined;
  return (
    <li>
      <span className="ov-twhat" title={tip}>{what}</span>
      {!dock && <span className="ov-tkeys">
        {r.lines.map((l) => (
          <span key={`${l.field}-${l.index}`} className={`ke-line${l.pad ? " pad" : ""}`}>
            {l.field === "back" && <span className="ke-back hint" title={t("Steps back through the looks")}>{t("Back")}</span>}
            <KeyChip line={l} onBinding={(b) => onBinding(l, b)} />
          </span>
        ))}
      </span>}
      <span className="ov-tdo">
        {kind === "switch" ? <Toggle size="sm" checked={at === 1} disabled={off} ariaLabel={what} onChange={(v) => toggles.change(r, v ? 1 : 0)} title={at === 1 ? t("On in the game. Click to turn it off") : t("Off in the game. Click to turn it on")} />
          : kind === "steps" ? <>
            <IconButton size="sm" icon="left" disabled={off} label={t("Previous look")} onClick={() => toggles.change(r, (at! + r.options - 1) % r.options)} />
            <span className="ov-tat" title={t("Look {n} of {m}", { n: at! + 1, m: r.options })}>{`${at! + 1} / ${r.options}`}</span>
            <IconButton size="sm" icon="right" disabled={off} label={t("Next look")} onClick={() => toggles.change(r, (at! + 1) % r.options)} />
          </>
          : kind === "blind" ? <>
            {r.canBack && <IconButton size="sm" icon="left" disabled={off} label={t("Previous look")} onClick={() => toggles.step(r, true)} />}
            <IconButton size="sm" icon="right" disabled={off} label={t("Next look")} title={t("Next look. The mod doesn't save which one shows")} onClick={() => toggles.step(r, false)} />
          </>
          : kind === "once" ? <Button size="sm" disabled={off} onClick={() => toggles.step(r, false)} title={t("Presses the key in the game")}>{t("Press")}</Button>
          : <span className="ov-knote" title={r.kind === "hold" ? t("Works while you hold the key") : t("Give it a key on the keyboard to change it here")}>{r.kind === "hold" ? t("Hold") : t("Controller")}</span>}
      </span>
    </li>
  );
}
