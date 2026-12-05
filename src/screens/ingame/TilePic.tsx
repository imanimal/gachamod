// A small tile's picture: the mod's 400 px copy of its preview (ModEntry.thumb), or the full preview when there is
// no copy or it fails to load. A tile listed without one switches to it once the backend has made it.
import { useCallback, useEffect, useState } from "react";
import { useAdult } from "../../lib/adult";
import { fileUrl, library, type GameId, type ModEntry } from "../../lib/api";
import { held } from "../../lib/tauri";
import { modAdult } from "../library/Preview";
import { useMadeThumb } from "../../lib/thumbs";
import { Icon, type IconName } from "../../ui/Icon";
import { LazyImg } from "../../ui/LazyImg";

/** `src` for the tile's <img>, and `onError` to pass to it. */
export function useThumbPic(preview: string | null | undefined, thumb?: string | null): { src: string | undefined; onError?: () => void } {
  const made = useMadeThumb(thumb ? null : preview);
  const small = thumb || made;
  const [broken, setBroken] = useState<string | null>(null);
  const useSmall = !!preview && !!small && broken !== small;
  return { src: fileUrl(useSmall ? small : preview), onError: useSmall ? () => setBroken(small) : undefined };
}

/** The picture, or `icon` when the mod has none. */
export function TilePic({ preview, thumb, icon = "mods" }: { preview: string | null | undefined; thumb?: string | null; icon?: IconName }) {
  const { src, onError } = useThumbPic(preview, thumb);
  return src ? <LazyImg src={src} alt="" draggable={false} onError={onError} /> : <Icon name={icon} />;
}

/** Whether a mod's tile picture blurs as a mod for adults (lib/adult.ts), by its library id. A mod not read yet
 *  blurs unless mods for adults show, since it could be marked. For lists that only carry an id and a name. */
export function useAdultBlur(game: GameId): (modId: string, name: string) => boolean {
  const adult = useAdult();
  const [mods, setMods] = useState<Map<string, ModEntry> | null>(null);
  useEffect(() => {
    let live = true;
    const load = () => library.list(game).then((l) => { if (live) setMods(new Map(l.map((m) => [m.id, m]))); }).catch(() => {});
    void load();
    const off = held(library.onChanged((p) => { if (p.game === game) void load(); }));
    return () => { live = false; off(); };
  }, [game]);
  return useCallback((id: string, name: string) => {
    const m = mods?.get(id);
    return adult(m ? modAdult(m) : { name, nsfw: true }) !== "show";
  }, [adult, mods]);
}
