// The end of an install, for every control that shows one (cards, the banner, a mod's page, the first start, Downloads): it goes from Installing
// straight to how it stays. The core's message about a new mod starts what turns it on (library/afterInstall.ts); once that is done
// and the library here has the mod, the row is done too (browse/useQueue.ts). Owner: BROWSE area.
import { app } from "../../lib/api";
import { held } from "../../lib/tauri";
import { libIndexRead } from "../browse/state";
import { landWith, type DoneItem } from "../browse/useQueue";
import { turnedOn } from "../library/afterInstall";

/** Longer than this and the row says what is known by then. */
const MAX_MS = 20_000;
/** Rows whose message hasn't come yet, by their first mod: whether it says that the mod is new. */
const unsaid = new Map<string, (isNew: boolean) => void>();

async function lands(row: DoneItem, arrived: () => void) {
  const mod = row.modIds[0]!;
  let late: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    new Promise<boolean>((said) => unsaid.set(mod, said)).then((isNew) => (isNew ? turnedOn(mod) : undefined)),
    new Promise((done) => { late = setTimeout(done, MAX_MS); }),
  ]);
  clearTimeout(late);
  unsaid.delete(mod);
  arrived();
  await libIndexRead(row.req.game);
}

export function watchLandings(): () => void {
  landWith(lands);
  const off = held(app.onToast((p) => { if (p.open) unsaid.get(p.open.modId)?.(!p.menu && !!p.installed?.length); }));
  return () => { landWith(null); off(); };
}
