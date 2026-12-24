// Demo handlers for dragging mods out of the window (lib/api/drag.ts). A browser can't hand files to Windows, so the
// drag out ends at once as cancelled; a GameBanana file "downloads" over about three seconds. Owner: dnd.
import { demoEmit, registerDemo } from "../tauri";
import type { DragFetchReq } from "../api/drag";
import { demoDb } from "./db";

const fetched = new Set<number>();

export function registerDragDemo() {
  registerDemo({
    drag_out: ({ game, ids, files }) => {
      const want = new Set(ids as string[]);
      const paths = [...(demoDb.mods.get(String(game)) ?? []).filter((m) => want.has(m.id)).map((m) => m.path), ...(files as string[])];
      demoEmit("drag-out", { paths });
      return false;
    },
    drag_fetch: async ({ req }) => {
      const r = req as DragFetchReq;
      const path = `%APPDATA%\\app.gachamod.desktop\\downloads\\out\\${r.fileId}\\${r.fileName || "mod.zip"}`;
      if (fetched.has(r.fileId)) return path;
      const total = r.size > 0 ? r.size : 18 * 1024 * 1024;
      for (let step = 1; step <= 12; step++) {
        await new Promise((ok) => setTimeout(ok, 250));
        demoEmit("drag-fetch", { fileId: r.fileId, received: Math.round((total * step) / 12), total });
      }
      fetched.add(r.fileId);
      return path;
    },
  });
}
