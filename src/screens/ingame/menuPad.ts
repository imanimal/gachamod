// Whose buttons the menu the game draws shows: its pictures are made ahead, and only the window can tell a PlayStation controller from
// an Xbox one, so it saves which one was in use last (gacha-core live/menu.rs `Layout::ps`). Without one they are Xbox's.
// Owner: INGAME area.
import { settings } from "../../lib/api";
import { onPad, padNow, type PadKind } from "../../lib/pad";

/** Until the returned function runs. The pictures follow at the next scan. */
export function watchMenuPad(): () => void {
  let said: PadKind | null = null;
  const look = () => {
    const { connected, kind } = padNow();
    if (!connected || kind === said) return;
    said = kind;
    void settings.set("menu.pad", kind).catch(() => {});
  };
  look();
  return onPad(look);
}
