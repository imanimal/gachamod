// What a mod's picture found after "Find on GameBanana" (findPage.ts), over the results of the search for its name: how far the
// comparing is, "Is this {mod}?" for each page that may be it, the page it is linked to, or that none has its picture. It goes
// with the search. Owner: BROWSE area.
import { useEffect } from "react";
import type { GameId } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { imageAt, type GbCard } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Button, IconButton, Spinner } from "../../ui/kit";
import { LazyImg } from "../../ui/LazyImg";
import { dropLook, linkPage, refuse, useLook, type Look } from "./findPage";
import { openGbMod } from "./state";
import "./is-this.css";

export function IsThis({ game, search }: { game: GameId; search: string }) {
  const l = useLook(game);
  const gone = !!l && l.asked !== search;
  useEffect(() => { if (gone) dropLook(); }, [gone]);
  if (!l || gone) return null;
  if (l.state === "looking") {
    return (
      <div className="gb-is" role="status">
        <Spinner value={l.of ? l.done / l.of : null} />
        <span>{l.character ? t("Comparing the picture with {character}'s mods on GameBanana", { character: l.character }) : t("Comparing the picture with these mods")}</span>
      </div>
    );
  }
  if (l.state === "none") {
    return (
      <div className="gb-is" role="status">
        <Icon name="image" />
        <span>{l.character ? t("None of {character}'s {n} most downloaded mods has the picture of {name}", { character: l.character, n: l.of, name: l.name }) : t("None of these mods has the picture of {name}", { name: l.name })}</span>
        <IconButton icon="x" size="sm" label={t("Close")} onClick={dropLook} />
      </div>
    );
  }
  return <div className="gb-is-list">{l.hits.map((c) => <Page key={c.id} game={game} look={l} card={c} />)}</div>;
}

function Page({ game, look, card }: { game: GameId; look: Look; card: GbCard }) {
  const view = useAdult()(card), src = imageAt(card.image, 220);
  const linked = look.state === "linked";
  return (
    <div className="gb-is" role="group" aria-label={card.name}>
      <button type="button" className={`gb-is-pic${view === "show" ? "" : " is-blurred"}`} title={t("Open the mod's page")} onClick={() => openGbMod(card.id)}>
        {src && view !== "hide" ? <LazyImg src={src} alt="" decoding="async" draggable={false} /> : <Icon name={src ? "hide" : "image"} />}
      </button>
      <span className="gb-is-t">
        <b>{linked ? t("{name} is linked to this page now", { name: look.name }) : t("Is this {name}?", { name: look.name })}</b>
        <span className="hint">{card.submitter ? t("{name} by {creator}", { name: card.name, creator: card.submitter.name }) : card.name}</span>
      </span>
      {linked
        ? <Button size="sm" icon="browse" onClick={() => openGbMod(card.id)}>{t("Open mod page")}</Button>
        : <>
          <Button size="sm" variant="primary" icon="link" title={t("Links the mod to this page, so updates from there show up")} onClick={() => linkPage(game, { id: look.modId, name: look.name }, card)}>{t("Yes, link it")}</Button>
          <Button size="sm" onClick={() => refuse(card)}>{t("No")}</Button>
        </>}
    </div>
  );
}
