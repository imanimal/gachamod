// Dragging mods out of the window as real files (ui/dnd.ts, lib/gbDrop.ts). Owner: dnd. Rust: src-tauri/src/drag.rs.
import { call, listen } from "../tauri";
import type { GameId } from "./types";

/** A GameBanana file to get for a drag out (the mod's best file). */
export interface DragFetchReq { game: GameId; fileId: number; url: string; fileName: string; md5: string | null; size: number }
/** How far a `drag.fetch` is. */
export interface DragFetching { fileId: number; received: number; total: number | null }

export const drag = {
  /** Hand the mods' folders and downloaded files to Windows' drag, copy only, from where the pointer is. Resolves
   *  when it ends: true when something took the drop. A mod goes as its folder without the DISABLED prefix and
   *  without gachamod's sidecar (hard links, when the Mods folder is on the same drive as gachamod's data). */
  out: (game: GameId, ids: string[], files: string[]) => call<boolean>("drag_out", { game, ids, files }),
  /** Get a GameBanana file to drag out (or the copy got before). Returns its path. */
  fetch: (req: DragFetchReq) => call<string>("drag_fetch", { req }),
  onFetch: (cb: (p: DragFetching) => void) => listen<DragFetching>("drag-fetch", cb),
  /** Heard just before Windows' drag starts, with the paths it hands out. */
  onOut: (cb: (p: { paths: string[] }) => void) => listen<{ paths: string[] }>("drag-out", cb),
};
