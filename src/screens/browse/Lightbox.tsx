// A full-window image viewer for a mod's gallery: arrow keys step, Escape closes (without closing the drawer under it).
// While the next full-size picture loads, the last one stays up dimmed with words over it; before the first one
// arrives a plain box holds its place. Owner: ONLINE area.
import { useEffect, useRef, useState, type MouseEvent } from "react";
import { createPortal } from "react-dom";
import { IconButton, useOpened } from "../../ui/kit";
import { LazyImg } from "../../ui/LazyImg";
import { imageAt, type GbImage } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";

export function Lightbox({ images, start, onClose }: { images: GbImage[]; start: number; onClose: () => void }) {
  const [i, setI] = useState(Math.max(0, Math.min(start, images.length - 1)));
  const [broken, setBroken] = useState(false);
  // the full-size picture failed, so GameBanana's 800 px copy shows instead
  const [small, setSmall] = useState(false);
  // a picture is on screen (false until the first one loads, and after one fails)
  const [ready, setReady] = useState(false);
  const boxRef = useRef<HTMLDivElement>(null);
  const n = images.length;
  useOpened();
  const step = (d: number) => { setBroken(false); setSmall(false); setI((x) => (x + d + n) % n); };

  useEffect(() => {
    boxRef.current?.querySelector<HTMLButtonElement>(".gb-lightbox-x")?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); }
      else if (e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); setBroken(false); setSmall(false); setI((x) => (x + 1) % n); }
      else if (e.key === "ArrowLeft") { e.preventDefault(); e.stopPropagation(); setBroken(false); setSmall(false); setI((x) => (x - 1 + n) % n); }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [n, onClose]);

  const img = images[i];
  if (!img) return null;
  const smaller = imageAt(img, 800);
  const src = small && smaller ? smaller : img.full;
  const host = document.querySelector(".app") ?? document.body;
  const outside = (e: MouseEvent) => { if (e.target === e.currentTarget) onClose(); };
  return createPortal(
    <div ref={boxRef} className="overlay gb-lightbox" role="dialog" aria-modal="true" aria-label={t("Pictures")} onMouseDown={outside}>
      <div className="gb-lightbox-bar">
        <span className="gb-lightbox-n">{i + 1} / {n}</span>
        {img.caption && <span className="gb-lightbox-cap">{img.caption}</span>}
        <IconButton className="gb-lightbox-x" icon="x" label={t("Close (Esc)")} onClick={onClose} />
      </div>
      <div className={`gb-lightbox-pic${ready || broken ? "" : " is-empty"}`} onMouseDown={outside}>
        {broken
          ? <div className="gb-lightbox-img gb-img-broken">{t("This picture didn't load")}</div>
          : <LazyImg className="gb-lightbox-img" src={src} alt={img.caption ?? ""} decoding="async"
              wait={small ? t("Loading the picture") : t("Loading the full-size picture")}
              onLoad={() => setReady(true)}
              onError={() => { if (!small && smaller && smaller !== img.full) setSmall(true); else { setBroken(true); setReady(false); } }} />}
      </div>
      {n > 1 && <>
        <IconButton className="gb-lightbox-prev" icon="back" label={t("Previous (Left arrow)")} onClick={() => step(-1)} />
        <IconButton className="gb-lightbox-next" icon="chevron" label={t("Next (Right arrow)")} onClick={() => step(1)} />
      </>}
    </div>, host);
}
