import { useEffect, useState, type CSSProperties } from "react";
import Act from "./Acts";
import Capsule from "./Capsule";
import { DEFAULT_LOOK, lookOf, stageVars, type Look } from "./games";
import { Crop, hasPicture, shotOf } from "./pictures";
import { tie } from "./tie";
import Title from "./Title";
import type { CardWords } from "./words";

/** Which game a card wears: its own, so the page shows several, or the one you picked. A card with no picture for that
 *  game keeps its own. */
export const wears = (c: CardWords, picked: Look | null) => (picked && hasPicture(c.id, picked.id) ? picked.id : c.game);

/** The game a card shows: the one it should, once that picture is there, so nothing blinks. */
function useShown(card: string, game: string) {
  const [on, setOn] = useState(game);
  useEffect(() => {
    if (game === on) return;
    let gone = false;
    const img = new Image();
    img.src = shotOf(card, game) ?? "";
    void img.decode().catch(() => {}).then(() => { if (!gone) setOn(game); });
    return () => { gone = true; };
  }, [card, game, on]);
  return on;
}

/** A card: a stage in the game's colours, a title and a line, and one enlarged piece of the app. After a pick it wears that game,
 *  with a ring and its name. */
export function Card({ card: c, picked, still, label, as = "h2" }: { card: CardWords; picked: Look | null; still: boolean; label?: string; as?: "h2" | "h3" }) {
  const want = wears(c, picked), game = useShown(c.id, want), says = c.on?.[game] ?? c, ring = game === want && !!picked && picked !== DEFAULT_LOOK;
  return (
    <article className={`fcard f-${c.id}`} style={stageVars(lookOf(game)) as CSSProperties}>
      <div className="fcard-text" data-float="1">
        <Capsule className="fcard-mark" size={26} />
        {label && <p className="label" data-rise>{label}</p>}
        <Title as={as} id={`${c.id}-title`} lines={says.title} />
        <p className="line" data-rise style={{ "--i": 4 } as CSSProperties}>{tie(says.line)}</p>
        {says.note && <p className="note" data-rise style={{ "--i": 6 } as CSSProperties}>{typeof says.note === "string" ? tie(says.note) : says.note}</p>}
      </div>
      <Crop card={c.id} game={game} alt={says.alt} still={still} />
      {ring && <><i className="ring" aria-hidden="true" /><b className="ring-name" aria-hidden="true">{lookOf(game).name}</b></>}
      <Act card={c.id} game={game} still={still} />
    </article>
  );
}
