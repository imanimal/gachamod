// What stands behind the first start: gachamod as it looks in the game the page wears, blurred and still. Drawn from the theme's own
// colours and the game's art, so it's there at once, on a PC without a single mod too. Decoration only. Owner: THEME area.
import { memo, type CSSProperties } from "react";
import { artUrl } from "../../lib/gameArt";

const times = (n: number) => Array.from({ length: n }, (_, i) => i);
export const Behind = memo(function Behind({ art }: { art: string | null }) {
  return (
    <div className="first-behind" aria-hidden="true" style={{ "--art": artUrl(art) } as CSSProperties}>
      <div className="fb">
        <div className="fb-side"><b />{times(6).map((i) => <i key={i} className={i === 1 ? "on" : undefined} />)}<u />{times(3).map((i) => <i key={`p${i}`} className="is-p" />)}</div>
        <div className="fb-main">
          <div className="fb-hero"><b /></div>
          <div className="fb-cards">{times(15).map((i) => <i key={i} style={{ "--x": `${(i * 37) % 101}%`, "--y": `${(i * 61) % 97}%` } as CSSProperties}><u /></i>)}</div>
        </div>
      </div>
    </div>
  );
});
