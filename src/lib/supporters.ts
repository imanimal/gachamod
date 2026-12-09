// The people who support gachamod monthly on Ko-fi and said yes to being named, shown in Settings, About. The list is
// curated/supporters.json (docs/supporters.md), read from GitHub at most once a day so a push adds a name without a
// release; until then, offline, and with its Online lookups switch off, the copy built into the app counts.
// The website shows the same file.
import { useEffect, useState } from "react";
import bundledSupporters from "../../curated/supporters.json";
import { PICKS_BRANCH } from "../screens/browse/bannerPicks";
import { onlineSupportersPref } from "./prefs";

const SUPPORTERS_URL = `https://raw.githubusercontent.com/imanimal/gachamod/${PICKS_BRANCH}/curated/supporters.json`;
const KEY = "gm.supporters";
const DAY_MS = 86_400_000;

export interface Supporter { name: string; link?: string }

/** A supporters file as the app uses it: names with an optional https link, anything else left out. */
export function readSupporters(raw: unknown): Supporter[] {
  const list = raw && typeof raw === "object" ? (raw as { supporters?: unknown }).supporters : null;
  if (!Array.isArray(list)) return [];
  return list.flatMap((s): Supporter[] => {
    const o = s && typeof s === "object" ? (s as { name?: unknown; link?: unknown }) : null;
    const name = typeof o?.name === "string" ? o.name.trim() : "";
    if (!name) return [];
    const link = typeof o?.link === "string" && /^https:\/\/[^\s]+$/i.test(o.link.trim()) ? o.link.trim() : undefined;
    return [link ? { name, link } : { name }];
  });
}

const BUNDLED = readSupporters(bundledSupporters);
let reading: Promise<Supporter[]> | null = null;
/** When a read last failed: the next try waits an hour, so opening About offline doesn't ask each time. */
let failedAt = 0;

function kept(): { at: number; list: Supporter[] } | null {
  try {
    const k = JSON.parse(localStorage.getItem(KEY) ?? "null") as { at?: unknown; list?: unknown } | null;
    return k && typeof k.at === "number" ? { at: k.at, list: readSupporters({ supporters: k.list }) } : null;
  } catch { return null; }
}

/** The list as last read (a day at most) or read now, else the last one read or the built-in copy. With the switch
 *  off, the built-in copy. */
export async function supportersList(): Promise<Supporter[]> {
  await onlineSupportersPref.ready;
  if (!onlineSupportersPref.get()) return BUNDLED;
  const k = kept();
  if (k && Date.now() - k.at < DAY_MS) return k.list;
  if (Date.now() - failedAt < 3_600_000) return k?.list ?? BUNDLED;
  return reading ??= fetch(SUPPORTERS_URL, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(10_000) })
    .then(async (r) => {
      if (!r.ok) throw new Error(`supporters: ${r.status}`);
      const list = readSupporters(await r.json());
      try { localStorage.setItem(KEY, JSON.stringify({ at: Date.now(), list })); } catch { /* storage full or off */ }
      return list;
    })
    .catch((e) => { failedAt = Date.now(); console.warn("Supporters:", e); return k?.list ?? BUNDLED; })
    .finally(() => { reading = null; });
}

/** The supporters to show: what's kept or built in at once, then the day's read when it arrives. */
export function useSupporters(): Supporter[] {
  const on = onlineSupportersPref.use();
  const [list, setList] = useState<Supporter[]>(() => (on && kept()?.list) || BUNDLED);
  useEffect(() => {
    let live = true;
    void supportersList().then((l) => { if (live) setList(l); });
    return () => { live = false; };
  }, [on]);
  return list;
}
