// React keys for the key clash list (ToolsPanels.tsx KeyClashesPanel): one per mod key line, unique within a clash
// and the same on every render. A mod with several inis can have the same section in each ([KeySwap3] in every
// outfit's ini), and an ini can repeat a section, so the ini is part of the key and a repeat gets a count. Owner:
// MODTOOLS area.
import type { ClashKey } from "../../lib/api";

export function clashLineKeys(keys: Pick<ClashKey, "modId" | "ini" | "section" | "field" | "index">[]): string[] {
  const seen = new Map<string, number>();
  return keys.map((k) => {
    const base = `${k.modId}|${k.ini}|${k.section}|${k.field}|${k.index}`;
    const n = (seen.get(base) ?? 0) + 1;
    seen.set(base, n);
    return n > 1 ? `${base}#${n}` : base;
  });
}
