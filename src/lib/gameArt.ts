// The current game's banner as CSS, for themes that paint it behind the window (Default blurs it into colour).
// Sets --game-art on <html>, then html[data-art] once the picture has loaded, so a theme can fade it in rather than
// pop. Owner: THEME area.
import { gameInfo } from "./gamebanana";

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
      r.style.setProperty("--game-art", `url("${url.replace(/["\\\n]/g, encodeURIComponent)}")`);
      r.dataset.art = "";
    };
    img.src = url;
  }).catch(() => {});
}
