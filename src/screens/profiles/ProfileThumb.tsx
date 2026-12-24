// A profile's picture made from its mods: a mural of up to six mod previews ("card"), or the single most telling one
// ("mini", for the sidebar and switcher: the icon the user picked, else the first character mod with a preview, else
// the default face from ProfileIcon). Cheap: one mod list and one member list per profile, cached and shared by every thumb,
// dropped when the library changes. Mods for adults are left out unless they are shown. Owner: SHELL area.
import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { fileUrl, library, profiles, type GameId, type ModEntry, type Profile } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { modAdult, pictureAs, pictureOf } from "../library/Preview";
import { onApp } from "../../lib/store";
import { held } from "../../lib/tauri";
import { useCharacters } from "./data";
import { ProfileIcon, profileIconValue } from "./ProfileIcon";
import { LazyImg } from "../../ui/LazyImg";

const TTL = 20_000;
const modLists = new Map<GameId, { at: number; p: Promise<Map<string, ModEntry>> }>();
const memberLists = new Map<string, { at: number; p: Promise<string[]> }>();
const profileLists = new Map<GameId, { at: number; p: Promise<Profile[]> }>();
const subs = new Set<() => void>();
let watching = false;

const wakeTimers = new Map<GameId, ReturnType<typeof setTimeout>>();
// the caches go at once; the thumbs wake once per burst, since one action often sends both library-changed and
// library-refresh
function drop(game: GameId) {
  modLists.delete(game);
  profileLists.delete(game);
  for (const k of [...memberLists.keys()]) if (k.startsWith(`${game}:`)) memberLists.delete(k);
  clearTimeout(wakeTimers.get(game));
  wakeTimers.set(game, setTimeout(() => { wakeTimers.delete(game); subs.forEach((f) => f()); }, 200));
}
function watch() {
  if (watching) return;
  watching = true;
  held(library.onChanged((p) => drop(p.game)));
  onApp((e) => { if (e.type === "library-refresh") drop(e.game); });
}

function cachedJob<T>(map: Map<string, { at: number; p: Promise<T> }>, key: string, job: () => Promise<T>): Promise<T> {
  const hit = map.get(key);
  if (hit && Date.now() - hit.at < TTL) return hit.p;
  const p = job();
  map.set(key, { at: Date.now(), p });
  p.catch(() => map.delete(key));
  return p;
}
const modsOf = (game: GameId) => cachedJob(modLists as Map<string, { at: number; p: Promise<Map<string, ModEntry>> }>, game,
  async () => new Map((await library.list(game)).map((m) => [m.id, m])));
const profilesOf = (game: GameId) => cachedJob(profileLists as Map<string, { at: number; p: Promise<Profile[]> }>, game, () => profiles.list(game));

/** `src` is the small copy of the preview when there is one, with the full preview in `full` for when it fails. */
export interface ThumbPic { src: string; full?: string; character: string | null; name: string }

/** The previews of a profile's mods that are on, character mods first. */
export function useProfilePictures(game: GameId, profileId: number, profile?: Profile | null): { profile: Profile | null; pics: ThumbPic[] | null } {
  const adult = useAdult();
  const [state, setState] = useState<{ profile: Profile | null; on: ModEntry[] | null }>({ profile: profile ?? null, on: null });
  const [tick, setTick] = useState(0);
  useEffect(() => { watch(); const f = () => setTick((n) => n + 1); subs.add(f); return () => { subs.delete(f); }; }, []);
  // a profile's members change with what it holds: key them by its stamp
  const stamp = profile ? `${profile.updatedAt}:${profile.modCount}:${profile.active ? 1 : 0}` : "";
  useEffect(() => {
    let live = true;
    void (async () => {
      try {
        const p = profile ?? (await profilesOf(game)).find((x) => x.id === profileId) ?? null;
        const [mods, ids] = await Promise.all([
          modsOf(game),
          cachedJob(memberLists, `${game}:${profileId}:${stamp}`, () => profiles.members(profileId)),
        ]);
        const on = [...ids].map((id) => mods.get(id)).filter((m): m is ModEntry => !!m?.preview);
        on.sort((a, b) => Number(!!b.character) - Number(!!a.character));
        if (live) setState({ profile: p, on });
      } catch { if (live) setState((s) => ({ ...s, on: [] })); }
    })();
    return () => { live = false; };
  }, [game, profileId, stamp, tick, profile]);
  // picked while drawing, so a changed setting counts in that same moment
  const pics = useMemo(() => state.on?.flatMap((m): ThumbPic[] => {
    const full = adult(modAdult(m)) === "show" ? fileUrl(m.preview) : undefined;
    const small = fileUrl(m.thumb);
    return full ? [{ src: small ?? full, full: small ? full : undefined, character: m.character, name: m.name }] : [];
  }) ?? null, [state.on, adult]);
  return { profile: state.profile, pics };
}

/** A profile's banner as it may show now: one picked from a mod's picture follows Mods for adults like that mod. Null
 *  while the mods are read, so a hidden one doesn't show for a moment. */
export function useProfileBanner(game: GameId, banner: string | null): ReturnType<typeof pictureAs> | null {
  const adult = useAdult();
  const [mods, setMods] = useState<Map<string, ModEntry> | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => { watch(); const f = () => setTick((n) => n + 1); subs.add(f); return () => { subs.delete(f); }; }, []);
  useEffect(() => {
    if (!banner) return;
    let live = true;
    modsOf(game).catch(() => new Map<string, ModEntry>()).then((m) => { if (live) setMods(m); });
    return () => { live = false; };
  }, [game, banner, tick]);
  if (!mods) return null;
  const from = [...mods.values()].find((m) => m.preview === banner);
  return from ? pictureOf(from, adult) : pictureAs("show", banner);
}

export function ProfileThumb({ game, profileId, size = "card", className, profile, px = 32 }: {
  game: GameId; profileId: number; size?: "mini" | "card"; className?: string;
  /** The profile when the caller has it (saves a lookup). */
  profile?: Profile | null;
  /** mini only: the edge in px. */
  px?: number;
}) {
  const { profile: p, pics } = useProfilePictures(game, profileId, profile);
  const chars = useCharacters(game);
  const [broken, setBroken] = useState<Set<string>>(new Set());
  // a small copy that fails gives way to the full picture, and a full picture that fails is left out
  const pick = (x: ThumbPic) => (x.full && broken.has(x.src) ? x.full : x.src);
  const ok = (pics ?? []).filter((x) => !broken.has(pick(x)));
  const lose = (src: string) => setBroken((b) => new Set(b).add(src));
  const color = p?.color ? ({ "--p-color": p.color } as CSSProperties) : {};

  if (size === "mini") {
    // an icon the user picked wins over the mods' pictures
    const first = profileIconValue(p?.icon) ? undefined : ok[0];
    return (
      <span className={`pthumb pthumb-mini${first ? " has-img" : ""}${className ? ` ${className}` : ""}`} style={{ ...color, width: px, height: px }}>
        {first ? <LazyImg src={pick(first)} alt="" decoding="async" draggable={false} onError={() => lose(pick(first))} />
          : p ? <ProfileIcon profile={p} chars={chars} size={px} /> : null}
      </span>
    );
  }
  const shown = ok.slice(0, 6);
  return (
    <span className={`pthumb pthumb-card${shown.length ? " has-img" : ""}${className ? ` ${className}` : ""}`} data-n={shown.length} style={color}>
      {shown.length
        ? shown.map((x) => <LazyImg key={x.src} src={pick(x)} alt="" title={x.name} decoding="async" draggable={false} onError={() => lose(pick(x))} />)
        : p ? <span className="pthumb-face"><ProfileIcon profile={p} chars={chars} size={56} /></span> : null}
    </span>
  );
}
