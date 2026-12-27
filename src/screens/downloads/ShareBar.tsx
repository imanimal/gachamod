// How far the downloads are together (share.ts), drawn in what opens them: a line along the bottom of the sidebar's
// Downloads (shell.css), a fill of the tab in the menu over the game (overlay.css). Owner: ONLINE area.
import { useDownloadShare, type Share } from "./share";

export function ShareBar({ share }: { share: Share }) {
  return (
    <span className="wait-fill dl-share" data-failed={share.failed ? "" : undefined} data-over={share.over ? "" : undefined} aria-hidden="true">
      <span className="wait-fill-bar" style={{ transform: `scaleX(${share.pct / 100})` }} />
    </span>
  );
}

/** The bar with its percent for screen readers. Reads the share itself, so a percent more doesn't draw the whole menu again. */
export function ShareFill() {
  const share = useDownloadShare();
  return share && <><span className="sr-only">{share.pct}%</span><ShareBar key={share.batch} share={share} /></>;
}
