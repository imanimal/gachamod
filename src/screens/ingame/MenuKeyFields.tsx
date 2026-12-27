// The skin menu's keys, the same in Settings > In game > Switch skins in game and Settings > Hotkeys: the key that opens it, the
// controller switch, the menu's own keys and the keys that can't be changed. Both read the one store in data.ts and
// save with patchMenu, so a change in one shows in the other, with the same checks, messages and Undo. Owner: INGAME
// area.
import type { GameId, MenuSettings } from "../../lib/api";
import { t } from "../../lib/i18n";
import { OVERLAY_SHORTCUTS, reloadShortcut } from "../../lib/keys";
import { padOfBinding, type PadCombo, type PadKeys } from "../../lib/pad";
import { reloadKeyOf } from "../../lib/store";
import { Checkbox } from "../../ui/kit";
import { PadMap, type PadUse } from "../../ui/PadMap";
import { KeyRows } from "../../shell/Shortcuts";
import { HotkeyField } from "../profiles/HotkeyField";
import { KeptKeys } from "./KeyClash";
import { MenuKeys } from "./MenuKeys";
import { patchMenu } from "./data";
import "./ingame.css";

const onDpad = (c: PadCombo) => c.length === 1 && ["up", "down", "left", "right"].includes(c[0]!);
/** What a controller does in the menu, by the player's own keys, one way each: the D-pad moves, so where something else
 *  has a button of its own too, that one is shown. */
function padUses(binds: MenuSettings["binds"]): PadUse[] {
  const of = (id: string) => (binds[id] ?? []).map(padOfBinding).filter((c) => c !== null);
  const own = (id: string): PadKeys => { const all = of(id); return [all.find((c) => !onDpad(c)) ?? all[0]].filter((c) => c !== undefined); };
  const move = [...of("up").slice(0, 1), ...of("down").slice(0, 1)], back = own("back");
  return [
    { what: t("Open"), keys: own("open") },
    { what: t("Move"), keys: move.length === 2 && move.every(onDpad) ? [["dpad"]] : move },
    { what: t("Pick"), keys: own("show") },
    // on the D-pad it's one of the moves
    { what: t("Back"), keys: back.every(onDpad) ? [] : back },
    { what: t("Close"), keys: own("close") },
  ].filter((u): u is PadUse => u.keys.length > 0);
}

/** `open`: the Menu keys fold starts open. */
export function MenuKeyFields({ game, menu, open }: { game: GameId; menu: MenuSettings; open?: boolean }) {
  // each change starts from the one before it, so quick changes don't put each other back
  const set = (patch: Partial<MenuSettings>) => void patchMenu(game, menu, patch);
  const reload = reloadKeyOf(game);
  return (
    <>
      <div className="live-menu-row">
        <HotkeyField label={t("Key that opens it")} value={menu.key} bareF keep reloadKey={reload} reset="F7" onChange={(key) => { if (key && key !== menu.key) set({ key }); }} />
        <Checkbox checked={menu.pad} onChange={(pad) => set({ pad })} label={t("Use a controller in the menu")} />
      </div>
      <PadMap uses={padUses(menu.binds)} off={!menu.pad} />
      <KeptKeys />
      <MenuKeys menu={menu} open={open} onChange={(update, label, say) => void patchMenu(game, menu, (m) => ({ binds: update(m.binds) }), label, say)} />
      <details className="live-binds">
        <summary title={reload ? t("Keys in the menu over the game that can't be changed, and the game's reload key") : t("Keys in the menu over the game that can't be changed")}>{t("Other keys")}</summary>
        <KeyRows rows={[...(reload ? [reloadShortcut(reload)] : []), ...OVERLAY_SHORTCUTS]} />
      </details>
    </>
  );
}
