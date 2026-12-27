// GameBanana pages whose files are editions of one mod: the same thing done in different ways, so the most downloaded one can't stand for the
// others, and a newer file of another edition is no update. An install asks which one (screens/browse/EditionAsk.tsx), an update stays with
// the one that is here. Another page is one more entry in EDITIONS. The words say what an edition does; its file's name stands below them.
// Owner: BROWSE area.
import type { GbFile, GbMod } from "./gamebanana";
import { t } from "./i18n";

interface Edition { /** By the file's name; the first that fits counts. */ is: RegExp; name: string; about: string; }
/** In the order they are asked in: the first is marked when the question opens. */
const EDITIONS: Record<number, Edition[]> = {
  // Silver Palace, Native PS5/4 Controller, from its page and README.txt
  756981: [
    { is: /safe/i, name: t("Controller, with PlayStation buttons all the time"), about: t("Triggers, rumble, and lightbar. Leaves the game's own code alone, which the anti-cheat looks at") },
    { is: /dualsense/i, name: t("Controller, with buttons that switch by themselves"), about: t("Triggers, rumble, and lightbar. Changes the game's code while the game runs, which can set off the anti-cheat") },
    { is: /icons?_?only/i, name: t("Only the PlayStation buttons"), about: t("Two lines in the game's settings and no program. For a controller that works already through Steam Input, DS4Windows, or DualSenseX") },
  ],
};

export const hasEditions = (modId: number): boolean => modId in EDITIONS;
const editionOf = (modId: number, file: string | null | undefined): Edition | null => (file && EDITIONS[modId]?.find((e) => e.is.test(file))) || null;
/** False for a file of another edition than the one that is here. */
export function sameEdition(had: { modId: number; fileName: string | null } | null | undefined, file: string | null | undefined): boolean {
  const mine = had ? editionOf(had.modId, had.fileName) : null, theirs = had ? editionOf(had.modId, file) : null;
  return !mine || !theirs || mine === theirs;
}

export interface EditionFile { file: GbFile; name: string; about: string }
/** The newest file of each edition a page has now. */
export function editionsOf(mod: Pick<GbMod, "id" | "files">): EditionFile[] {
  return (EDITIONS[mod.id] ?? []).flatMap((e) => {
    const file = mod.files.filter((f) => !f.archived && !f.flagged && editionOf(mod.id, f.name) === e).sort((a, b) => b.added - a.added)[0];
    return file ? [{ file, name: e.name, about: e.about }] : [];
  });
}

type Asker = (mod: GbMod, of: EditionFile[]) => Promise<GbFile>;
let asker: Asker | null = null;
export function onAskEdition(f: Asker | null) { asker = f; }

/** The file to queue in place of `file`, which gachamod picked: the same edition as the one that is here (`had`: its file's name), or the
 *  one the player picks now. Rejects like a cancelled request when they close the question. */
export async function rightEdition(mod: GbMod, file: GbFile, had?: string | null): Promise<GbFile> {
  const of = editionsOf(mod), mine = editionOf(mod.id, had);
  if (of.length < 2) return file;
  if (mine) return of.find((e) => editionOf(mod.id, e.file.name) === mine)?.file ?? file;
  return asker ? asker(mod, of) : file;
}
