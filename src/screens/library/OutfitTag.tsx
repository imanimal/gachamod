// The official in-game outfit a mod needs (lib/outfits.ts): a tag on its card and in its details, and the chips on a
// character's page that show the mods for one outfit. Most mods are for the usual outfit and show nothing. Browse
// cards use GbOutfitTag, which only has the mod's name to go on. Owner: LIBRARY area (docs/spec.md, "Characters").
import { useMemo } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { t } from "../../lib/i18n";
import { USUAL_LOOK, modOutfit, outfitFromName, outfitsOf, type Outfit } from "../../lib/outfits";
import { patchRoute, useRoute } from "../../lib/store";
import { Badge, Chip, Select } from "../../ui/kit";
import { setOutfit, showOutfitMods } from "./actions";
import "./outfit.css";

function Tag({ game, character, outfit, browse, className }: { game: GameId; character: string; outfit: Outfit; browse?: boolean; className?: string }) {
  const name = character;
  const tip = browse
    ? t("Made for {name}'s {outfit} outfit, so it only shows while {name} wears that outfit in game. Click to list your mods for it", { name, outfit: outfit.name })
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
          : t("gachamod read this from the mod's files and name")} />
    </div>
  );
}

/** On a character's page: one chip for the usual outfit and one for each official outfit that has mods, which narrow
 *  the list to that outfit (the route's `outfit`). Nothing for a character whose mods are all for the usual outfit. */
export function OutfitChips({ game, character, mods }: { game: GameId; character: string; mods: ModEntry[] }) {
  const pick = useRoute().outfit;
  const outfits = outfitsOf(game, character);
  const counts = useMemo(() => {
    const m = new Map<string, number>();
    for (const x of mods) { const k = x.outfit ?? USUAL_LOOK; m.set(k, (m.get(k) ?? 0) + 1); }
    return m;
  }, [mods]);
  const shown = outfits.filter((o) => counts.has(o.id) || pick === o.id);
  if (!shown.length && !pick) return null;
  const flip = (id: string) => patchRoute({ outfit: pick === id ? undefined : id });
  return (
    <>
      <Chip icon="shirt" on={pick === USUAL_LOOK} count={counts.get(USUAL_LOOK) ?? 0} onClick={() => flip(USUAL_LOOK)}
        title={pick === USUAL_LOOK ? t("Mods for {name}'s usual outfit, the one every player has. Click again for every outfit", { name: character })
          : t("Mods for {name}'s usual outfit, the one every player has", { name: character })}>{t("Usual outfit")}</Chip>
      {shown.map((o) => (
        <Chip key={o.id} icon="shirt" on={pick === o.id} count={counts.get(o.id) ?? 0} onClick={() => flip(o.id)}
          title={pick === o.id ? t("Mods that only show while {name} wears {outfit} in game. Click again for every outfit", { name: character, outfit: o.name })
            : t("Mods that only show while {name} wears {outfit} in game", { name: character, outfit: o.name })}>{o.name}</Chip>
      ))}
    </>
  );
}
