// A small tile's picture: the mod's 400 px copy of its preview (ModEntry.thumb), or the full preview when there is
// no copy or it fails to load. A tile listed without one switches to it once the backend has made it.
import { useState } from "react";
import { fileUrl } from "../../lib/api";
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
