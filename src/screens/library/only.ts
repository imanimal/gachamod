// Lists of mods All mods can show alone, like the ones just brought in from another manager. The page's route names one
// (`only`), so Back and Forward keep it. They live for the session: after a restart the page shows every mod. Owner:
// LIBRARY area.
export interface OnlyList { name: string; ids: Set<string> }
const lists = new Map<string, OnlyList>();
let made = 0;
/** Keep a list and get its key for the route: go({ view: "library", tab: "all", only: listOnly(name, ids) }). */
export function listOnly(name: string, ids: string[]): string {
  const key = String(++made);
  lists.set(key, { name, ids: new Set(ids) });
  return key;
}
export const onlyList = (key: string | undefined): OnlyList | null => (key ? lists.get(key) ?? null : null);
