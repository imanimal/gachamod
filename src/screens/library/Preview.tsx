// A mod's preview image: lazy, covers its box, a plain placeholder when there is none or it fails to load, and a
// blur for NSFW previews when the setting says so. Owner: LIBRARY area.
import { useEffect, useState } from "react";
import type { AdultInfo } from "../../lib/adult";
import { fileUrl, type ModSource } from "../../lib/api";
import { useMadeThumb } from "../../lib/thumbs";
import { Icon, type IconName } from "../../ui/Icon";
import { LazyImg } from "../../ui/LazyImg";

export type NsfwMode = "hide" | "blur" | "show";

/** What the shared check for mods for adults (lib/adult.ts, `useAdult`) needs to know about an installed mod: its
 *  GameBanana id for the ratings, its name and its mark. */
export const modAdult = (m: { name: string; nsfw: boolean; source?: ModSource | null }): AdultInfo =>
  ({ id: m.source?.site === "gamebanana" ? m.source.modId : null, name: m.name, nsfw: m.nsfw });

// A new custom preview often has the same path as the last one (preview.png), so the webview would keep showing
// the cached picture. A version number on the URL makes every Preview of that path load it again.
const versions = new Map<string, number>();
export function previewChanged(path: string | null | undefined) { if (path) versions.set(path, (versions.get(path) ?? 0) + 1); }

/** `thumb` is the mod's small copy of `src` (ModEntry.thumb), shown instead of it on cards and lists; when it fails to
 *  load, the full picture shows. A card whose `thumb` is null switches to one as soon as the backend has made it.
 *  `portrait` and `label` fill the box when the mod has no picture: the character's portrait over its name. `wait`
 *  says what is loading while a new picture comes in ("Loading the new picture"), in a pill over it (LazyImg). */
export function Preview({ src, thumb: listed, className, blur, icon = "image", alt = "", portrait, label, wait }:
  { src: string | null | undefined; thumb?: string | null; className?: string; blur?: boolean; icon?: IconName; alt?: string; portrait?: string | null; label?: string | null; wait?: string }) {
  const made = useMadeThumb(listed === null ? src : null);
  const thumb = listed ?? made;
  const [thumbBroken, setThumbBroken] = useState(false);
  useEffect(() => { setThumbBroken(false); }, [thumb]);
  const useThumb = !!src && !!thumb && !thumbBroken;
  const base = fileUrl(useThumb ? thumb : src);
  // a thumbnail's path changes with its picture, so only the full picture needs the version number
  const v = src && !useThumb ? versions.get(src) : undefined;
  const url = base && v && !/^(data|blob):/.test(base) ? `${base}${base.includes("?") ? "&" : "?"}v=${v}` : base;
  const [broken, setBroken] = useState(false);
  useEffect(() => { setBroken(false); }, [url]);
  return (
    <span className={`mod-img${blur ? " is-blurred" : ""}${className ? ` ${className}` : ""}`}>
      {url && !broken
        ? <LazyImg src={url} alt={alt} decoding="async" draggable={false} wait={wait} onError={() => (useThumb ? setThumbBroken(true) : setBroken(true))} />
        : portrait || label
          ? <span className="mod-img-none mod-img-stand" aria-hidden="true">
              {label && <span className="mod-img-ghost">{label}</span>}
              {portrait ? <LazyImg className="mod-img-portrait" src={portrait} alt="" decoding="async" draggable={false} /> : <Icon name={icon} />}
            </span>
          : <span className="mod-img-none" aria-hidden="true"><Icon name={icon} /></span>}
    </span>
  );
}
