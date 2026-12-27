// A game's art: the banner of its GameBanana page. The current game's as CSS, for themes that paint it behind the window (Default blurs it into colour).
// Sets --game-art on <html>, then html[data-art] once the picture has loaded, so a theme can fade it in rather than
// pop. Owner: THEME area.
import { useEffect, useState } from "react";
import { background } from "./clickWait";
import { gameInfo } from "./gamebanana";

/** The picture's address for CSS, "none" while there is none. */
export const artUrl = (url: string | null) => (url ? `url("${url.replace(/["\\\n]/g, encodeURIComponent)}")` : "none");
/** A game's art once it has loaded; null before that, and without a connection. */
export function useGameArt(gbGameId: number | null | undefined): string | null {
  const [art, setArt] = useState<{ id: number; url: string } | null>(null);
  useEffect(() => {
    if (!gbGameId) return;
    let on = true;
    // (decoration: no press waits for it)
    void background(() => gameInfo(gbGameId)).then(async (g) => {
      if (!g?.banner) return;
      const img = new Image();
      img.src = g.banner;
      await img.decode();
      if (on) setArt({ id: gbGameId, url: g.banner });
    }).catch(() => {});
    return () => { on = false; };
  }, [gbGameId]);
  return art && art.id === gbGameId ? art.url : null;
}

let wanted = 0;

/** Show this GameBanana game's banner behind the window; 0 or nothing clears it. */
export function showGameArt(gbGameId: number | null | undefined) {
  const id = gbGameId ?? 0;
  if (id === wanted) return;
  wanted = id;
  const r = document.documentElement;
  delete r.dataset.art;
  r.style.removeProperty("--game-art");
  if (!id) return;
  void gameInfo(id).then((g) => {
    const url = g?.banner;
    if (!url || wanted !== id) return;
    const img = new Image();
    img.decoding = "async";
    img.onload = () => {
      if (wanted !== id) return;
      r.style.setProperty("--game-art", artUrl(url));
      r.dataset.art = "";
    };
    img.src = url;
  }).catch(() => {});
}
