// The official in-game outfit a mod needs (lib/outfits.ts): a tag and a field in its details, and the tabs on a
// character's page, one per outfit, that each list the mods for it. Most mods are for the usual outfit and show no
// tag. Browse's details use GbOutfitTag, which only has the mod's name to go on. Owner: LIBRARY area (docs/spec.md,
// "Characters").
import { useEffect, useMemo, useRef, type KeyboardEvent } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { t } from "../../lib/i18n";
import { USUAL_LOOK, modOutfit, outfitFromName, outfitsOf, type Outfit } from "../../lib/outfits";

import { usePortrait } from "../../lib/portraits";
import { useTheme } from "../../lib/theme";
import { Badge, Select } from "../../ui/kit";
import { PadHint } from "../../ui/Pad";
import { Portrait } from "../../ui/Portrait";
import { SideRow } from "../../ui/SideRow";
import { reveal, useSideScroll } from "../browse/sideScroll";
import { setOutfit, showOutfitMods } from "./actions";
import { useOutfitDrop } from "./drops";
import "./outfit.css";
import "./skintabs.css";

function Tag({ game, character, outfit, browse, className }: { game: GameId; character: string; outfit: Outfit; browse?: boolean; className?: string }) {
  const name = character;
  const tip = browse
    ? t("The name says this is for {name}'s {outfit} outfit, so it should only show while {name} wears that outfit in game. Click to list your mods for it", { name, outfit: outfit.name })
    : t("Made for {name}'s {outfit} outfit, so it only shows while {name} wears that outfit in game. Click to list {name}'s mods for it. If it's wrong, change it under Outfit in the mod's menu", { name, outfit: outfit.name });
  return (
    <Badge tone="muted" icon="shirt" className={`outfit-tag${className ? ` ${className}` : ""}`} title={tip}
      onClick={(e) => { e.stopPropagation(); showOutfitMods(game, name, outfit.id); }}>{t("Needs {outfit}", { outfit: outfit.name })}</Badge>
  );
}

/** "Needs Sea Breeze Dandelion": click lists the character's mods for that outfit. */
export function OutfitTag({ game, mod, className }: { game: GameId; mod: ModEntry; className?: string }) {
  const o = modOutfit(mod);
  if (!o || !mod.character) return null;
  return <Tag game={game} character={mod.character} outfit={o} className={className ?? "mb-outfit"} />;
}

/** The same tag for a GameBanana mod, when its name says which outfit it is for ("Nicole Cunning Cutie recolor").
 *  Nothing when the name is unclear. */
export function GbOutfitTag({ game, character, name, className }: { game: GameId; character: string | null | undefined; name: string; className?: string }) {
  const o = useMemo(() => outfitFromName(game, character, name), [game, character, name]);
  if (!o || !character) return null;
  return <Tag game={game} character={character} outfit={o} browse className={className} />;
}

/** The outfit field in a mod's details, for a character with official outfits: the pick wins over what gachamod
 *  found, and "Find it again" forgets the pick. */
export function OutfitField({ game, mod }: { game: GameId; mod: ModEntry }) {
  const outfits = outfitsOf(game, mod.character);
  if (!mod.character || !outfits.length) return null;
  const name = mod.character;
  const value = modOutfit(mod)?.id ?? USUAL_LOOK;
  return (
    <div className="mod-drawer-outfit">
      <Select label={t("Outfit")} value={value} onChange={(v) => void setOutfit(game, [mod], v)}
        title={t("The in-game outfit the mod replaces. A mod for {name}'s other outfits only shows while {name} wears that outfit", { name })}
        options={[{ value: USUAL_LOOK, label: t("Usual outfit") }, ...outfits.map((o) => ({ value: o.id, label: o.name }))]}
        hint={mod.outfitSet
          ? <>{t("You picked this.")} <button type="button" className="link-btn" onClick={() => void setOutfit(game, [mod], "")}
              title={t("Forget your pick and let gachamod tell from the mod's files and name")}>{t("Find it again")}</button></>
          : undefined} />
    </div>
  );
}

/** On a character's page with official outfits: a tab for the usual outfit, then one per official outfit
 *  (lib/outfits.ts skinTabsOf), each with its picture and how many of the mods showing are under it. The outfit's
 *  picture is the wiki's for its name, found the way portraits are (lib/portraits.ts), and the character's while there
 *  is none. Left and Right move along them and pick, Home and End go to the ends; Q and E, and the controller's bumpers,
 *  work anywhere on the page (ModsScreen.tsx). Mods dragged onto a tab move to that outfit (drops.ts). New Eridu draws
 *  them as one of its segmented bars (the kit's .seg, with skintabs.css for the picture and the number); every other
 *  theme has folder tabs. */
export function SkinTabs({ game, character, icon, tabs, value, counts, onPick }: {
  game: GameId; character: string;
  /** GameBanana's icon for the character, the last fallback for every picture. */
  icon?: string | null;
  tabs: Outfit[]; value: string; counts: Map<string, number>; onPick: (id: string) => void;
}) {
  const face = usePortrait(game, character, icon).src;
  const bar = useTheme().id === "zzz";
  const row = useRef<HTMLDivElement>(null);
  // the bar scrolls sideways where the window is too narrow for every name: the picked one stays in view
  const scroll = useSideScroll(row, [tabs.length, bar]);
  useEffect(() => {
    const el = bar ? row.current?.querySelector<HTMLElement>(".on") : null;
    if (el) reveal(row.current!, el);
  }, [value, bar]);
  const ids = [USUAL_LOOK, ...tabs.map((o) => o.id)];
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const at = ids.indexOf(value);
    const to = e.key === "ArrowRight" ? (at + 1) % ids.length : e.key === "ArrowLeft" ? (at - 1 + ids.length) % ids.length
      : e.key === "Home" ? 0 : e.key === "End" ? ids.length - 1 : -1;
    if (to < 0 || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    e.stopPropagation();
    onPick(ids[to]!);
    e.currentTarget.querySelectorAll<HTMLElement>("[role=tab]")[to]?.focus();
  };
  // a controller's LB and RB, which step through them, at the two ends of the row
  const lb = <PadHint keys={[["lb"]]} />, rb = <PadHint keys={[["rb"]]} className="skin-next" />;
  const list = (
    <div ref={row} className={bar ? "zskin-l" : "tabs"} role="tablist" aria-label={t("{name}'s outfits", { name: character })} onKeyDown={keys}>
      {ids.map((id) => (
        <SkinTab key={id} game={game} character={character} icon={icon} face={face} outfit={tabs.find((x) => x.id === id)} id={id}
          n={counts.get(id) ?? 0} on={id === value} bar={bar} onPick={onPick} />
      ))}
      {!bar && rb}
    </div>
  );
  return <div className="skin-tabs">{bar ? <div className="seg zskin"><SideRow scroll={scroll}>{list}</SideRow>{lb}{rb}</div> : <>{list}{lb}</>}</div>;
}

function SkinTab({ game, character, icon, face, outfit, id, n, on, bar, onPick }: {
  game: GameId; character: string; icon?: string | null; face: string | null; outfit: Outfit | undefined; id: string;
  n: number; on: boolean; bar: boolean; onPick: (id: string) => void;
}) {
  const drop = useOutfitDrop(game, character, id, outfit?.name ?? null);
  const name = outfit ? outfit.name : t("Usual outfit");
  const title = outfit ? t("Mods that only show while {name} wears {outfit} in game (Q and E switch)", { name: character, outfit: outfit.name })
    : t("Mods for {name}'s usual outfit, the one every player has, and mods that work on more than one (Q and E switch)", { name: character });
  const size = bar ? "1.5rem" : "1.9rem";
  return (
    <button ref={drop.ref} type="button" role="tab" aria-selected={on} tabIndex={on ? 0 : -1} onClick={() => onPick(id)} title={title}
      className={`${bar ? "seg-o" : "tab skin-tab"}${on ? " on" : ""}${n ? "" : " is-empty"}${drop.over ? " dnd-over" : ""}`}>
      {outfit ? <Portrait game={game} name={outfit.name} icon={face} size={size} /> : <Portrait game={game} name={character} icon={icon} size={size} />}
      <span>{name}</span>
      <span className="tab-n">{n}</span>
    </button>
  );
}
