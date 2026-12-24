import { useRef, type CSSProperties } from "react";
import Act from "./Acts";
import Capsule from "./Capsule";
import { lookOf, stageVars, type Look } from "./games";
import { Crop, hasPicture, reducedMotion } from "./pictures";
import { Pour, Ring, usePour } from "./Pour";
import { tie } from "./tie";
import Title from "./Title";
import type { CardWords } from "./words";

/** Which game a card wears: its own, so the page shows several, or the one you picked. A card with no picture for that
 *  game (fixes only has data for four) keeps its own. */
export const wears = (c: CardWords, picked: Look | null) => (picked && hasPicture(c.id, picked.id) ? picked.id : c.game);

/** A card: a stage in the game's colours, a title and a line, and one enlarged piece of the app. After a pick it keeps the
 *  old game until its screen is reached, and the new one runs down over it (Pour.tsx). */
export function Card({ card: c, picked, still, label, as = "h2" }: { card: CardWords; picked: Look | null; still: boolean; label?: string; as?: "h2" | "h3" }) {
  const box = useRef<HTMLElement>(null);
  const { on: game, next, ring, arrived } = usePour(wears(c, picked), !!picked, box);
  return (
    <article ref={box} className={`fcard f-${c.id}`} style={stageVars(lookOf(game)) as CSSProperties}>
      <div className="fcard-text" data-float="1">
        <Capsule className="fcard-mark" size={26} />
        {label && <p className="label" data-rise>{label}</p>}
        <Title as={as} id={`${c.id}-title`} lines={c.title} />
        <p className="line" data-rise style={{ "--i": 4 } as CSSProperties}>{tie(c.line)}</p>
        {c.note && <p className="note" data-rise style={{ "--i": 6 } as CSSProperties}>{typeof c.note === "string" ? tie(c.note) : c.note}</p>}
      </div>
      <Crop card={c.id} game={game} alt={c.alt} still={still || !!next} />
      {next && <Pour key={next} card={c.id} game={next} box={box} fades={still || reducedMotion()} onArrived={arrived} />}
      {ring && <Ring game={game} />}
      <Act card={c.id} game={game} still={still} />
    </article>
  );
}
