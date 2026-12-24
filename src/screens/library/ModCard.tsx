// One installed mod in a grid or list: preview, name, character (a link to its page), badges, an on/off switch and
// a "..." menu. The card's main button opens the details (Ctrl/Shift click selects). The name opens them too, and a
// double-click on it, or a slow second click while its details are open, renames it (renaming.ts says where). While
// renaming, the name is a field. For a few seconds after turning on another mod turned this one off (a swap), Keep
// both comes first among the badges (actions.ts, keepBoth). Owner: LIBRARY area.
import { memo, type KeyboardEvent, type MouseEvent } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import type { ModHealth } from "../../lib/fixes";
import type { HoldKind } from "../../lib/holds";
import { reloadKeyOf } from "../../lib/store";
import { kindName, libKind } from "./kinds";
import { Badge, IconButton, Toggle, formatBytes } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { CharLink, follow } from "../../ui/Links";
import { useLiveCharacter, useLiveWaiting, useStillOn } from "../ingame/data";
import { keepBoth, openDetails, setFavourite, updateInQueue, useKeepBoth, useUpdating } from "./actions";
import { useQueueStep } from "../browse/cardQueue";
import { Preview, type NsfwMode, pictureOf } from "./Preview";
import type { AdultInfo } from "../../lib/adult";
import { noteNameClick } from "./renaming";
import { NameField, useRenameClick } from "../../ui/Rename";
import { stops, t, tn } from "../../lib/i18n";

export interface ModCardProps {
  game: GameId;
  mod: ModEntry;
  index: number;
  row: boolean;
  selected: boolean;
  /** The shared check for mods for adults (`useAdult`). */
  adult: (m: AdultInfo) => NsfwMode;
  /** Show the character's name (off on a character's own page, where the creator shows instead). */
  showCharacter: boolean;
  health?: ModHealth;
  /** The character's portrait, shown when the mod has no picture of its own. */
  portrait?: string | null;
  onOpen: (mod: ModEntry, e: MouseEvent) => void;
  /** `keep`: Shift was held, so the character's other mods stay on. */
  onToggle: (mod: ModEntry, on: boolean, keep: boolean) => void;
  onMenu: (mod: ModEntry, anchor: HTMLElement) => void;
  onUpdate: (mod: ModEntry) => void;
  /** The card's hover tip, when the page gives its switch another meaning (a profile's page). */
  tip?: string;
  /** The name of the mod this one is a sub-mod of. */
  parentName?: string;
  /** Its problems were set aside (lib/holds): "ignore" hides every warning, "update" the game update ones. */
  held?: HoldKind | null;
  /** Its details are open (docked beside the list), so a slow second click on the name renames it. */
  open?: boolean;
  /** The name is a field. */
  renaming?: boolean;
  /** A double-click or a slow second click on the name. */
  onRename?: (mod: ModEntry) => void;
  /** The field is done: the new name, or null when it was left as it was. */
  onRenamed?: (mod: ModEntry, name: string | null) => void;
}

/** The type of a mod without a character ("UI", "Tools and fixes"): click shows every mod of that type on Mods. */
export function KindLink({ mod }: { mod: ModEntry }) {
  const kind = libKind(mod), label = kindName(kind);
  const open = (e: MouseEvent | KeyboardEvent) => { e.stopPropagation(); e.preventDefault(); follow(e, { view: "library", kind, tab: "all" }); };
  return (
    <span role="link" tabIndex={0} className="qlink" title={t("Show every mod in {kind}", { kind: label })}
      onClick={open} onKeyDown={(e) => { if (e.key === "Enter") open(e); }} onMouseDown={(e) => e.stopPropagation()}>{label}</span>
  );
}

/** The broken-by-update mark's tip, with what the check found. */
function brokenTip(health: ModHealth): string {
  const text = health.needsAuthor ? t("Broken by a game update, and it needs an update from the author. Click for details")
    : health.tried ? t("Broken by a game update, and the fixer didn't repair it. Click for details")
    : health.status === "broken" || health.tool ? t("Broken by a game update. Click to see what can be tried")
    : t("Broken by a game update, and gachamod can't fix it by itself. Click for details");
  return health.reasons.length ? t("{text}: {reasons}", { text, reasons: stops(health.reasons) }) : text;
}

export const ModCard = memo(function ModCard({ game, mod, index, row, selected, adult, showCharacter, health, portrait, onOpen, onToggle, onMenu, onUpdate, tip, parentName, held, open, renaming, onRename, onRenamed }: ModCardProps) {
  const quiet = held === "ignore";
  const cls = ["card", "mod-card", row && "is-row", selected && "sel", !mod.enabled && "is-off"].filter(Boolean).join(" ");
  const broken = health && (health.status === "broken" || health.status === "unfixable");
  const by = mod.source?.submitter;
  const live = useLiveCharacter(game, mod.id);
  const waiting = useLiveWaiting(game, mod.id);
  const stillOn = useStillOn(game, mod.id) && !mod.enabled;
  const updating = useUpdating(mod.id);
  const step = useQueueStep(game, mod.updateAvailable && mod.source ? mod.source.modId : 0);
  const inQueue = step && updateInQueue(step);
  const renameClick = useRenameClick(!!open, () => onRename?.(mod));
  const offerKeep = useKeepBoth(game, mod.id) && !mod.enabled;
  return (
    <div className={cls} data-pad-x data-mod={mod.id}>
      {/* the button holds the picture; its ::after covers the whole card, so a click anywhere opens it. The text sits
          beside it, so the character link isn't inside a button and stays above the cover (library.css) */}
      <button type="button" className="mod-card-hit" data-idx={index} aria-pressed={selected} aria-label={mod.name}
        title={tip ?? (mod.enabled ? t("{mod}. Enter opens the details, Space turns it off, Ctrl+click or Ctrl+Space selects", { mod: mod.name }) : t("{mod}. Enter opens the details, Space turns it on, Ctrl+click or Ctrl+Space selects", { mod: mod.name }))}
        onClick={(e) => onOpen(mod, e)}>
        <Preview className="mod-card-img" {...pictureOf(mod, adult)} icon="mods" portrait={portrait} label={row ? null : mod.character ?? mod.name} />
      </button>
      <span className="mod-card-body">
        {renaming
          ? <NameField className="mod-card-name" value={mod.name} label={t("Mod name")} onDone={(n) => onRenamed?.(mod, n)} />
          : <span className="mod-card-name" title={t("{mod}. Double-click to rename (F2)", { mod: mod.name })} {...renameClick}
              onClick={(e) => { renameClick.onClick(e); noteNameClick(mod.id); onOpen(mod, e); }}>{mod.name}</span>}
        <span className="mod-card-char">
          {showCharacter
            ? mod.character ? <CharLink game={game} name={mod.character} /> : <KindLink mod={mod} />
            : by ? t("by {creator}", { creator: by }) : row ? null : mod.version ? `v${mod.version.replace(/^v/i, "")}` : formatBytes(mod.sizeBytes)}
        </span>
        {row && <span className="mod-card-meta">{formatBytes(mod.sizeBytes)}{mod.version ? ` · v${mod.version.replace(/^v/i, "")}` : ""}</span>}
      </span>
      <span className="mod-card-badges">
        {offerKeep && (
          <button type="button" className="badge t-accent mod-card-keep mb-keep"
            title={t("Turning on another mod turned this one off. Click to turn it back on next to it")}
            onClick={() => void keepBoth(game, mod)}><Icon name="layers" /><span className="badge-t">{t("Keep both")}</span></button>
        )}
        {broken && (
          <button type="button" className={`mod-card-health mb-hp${health.status === "unfixable" ? " is-bad" : ""}`} aria-label={t("Broken by a game update")}
            title={brokenTip(health)}
            onClick={() => openDetails(mod)}>
            <Icon name="warn" />
          </button>
        )}
        {mod.favorite && (
          <button type="button" className="mod-card-fav mb-fav" title={t("Favourite. Click to take it out of your favourites")}
            onClick={() => void setFavourite(game, [mod], false, t("Removed the mod from favourites"))}><Icon name="star" /></button>
        )}
        {held === "update" && !(mod.updateAvailable && mod.source) && (
          <Badge tone="muted" icon="bell-off" className="mb-upd" onClick={() => openDetails(mod)}
            title={t("A game update broke it and you're waiting for the author to post an update. Click for details")}>{t("Waiting for update")}</Badge>
        )}
        {mod.updateAvailable && mod.source && inQueue && (
          <Badge tone="muted" icon={inQueue.icon} className="mb-upd" title={inQueue.title} onClick={inQueue.run}>{inQueue.label}</Badge>
        )}
        {mod.updateAvailable && mod.source && !inQueue && (
          <button type="button" className="badge t-accent mod-card-update mb-upd" aria-busy={updating} disabled={updating}
            title={updating ? t("Finding the newer file on GameBanana") : t("A newer version is on GameBanana. Click to download it")}
            onClick={() => onUpdate(mod)}><Icon name={updating ? "clock" : "update"} /><span className="badge-t">{updating ? t("Finding file") : t("Update")}</span></button>
        )}
        {quiet && (
          <Badge tone="muted" icon="hide" className="mb-cf" onClick={() => openDetails(mod)}
            title={t("You turned off the warnings for this mod. Click for details")}>{t("Ignored")}</Badge>
        )}
        {mod.conflicts > 0 && !quiet && (
          <Badge tone="bad" icon="conflict" className="mb-cf" onClick={() => openDetails(mod, "conflicts")}
            title={mod.conflicts === 1 ? t("Changes the same parts as another mod that is on. Click to pick which one wins") : t("Changes the same parts as {n} other mods that are on. Click to pick which one wins", { n: mod.conflicts })}>{t("Conflict")}</Badge>
        )}
        {mod.iniCount === 0 && !quiet && <Badge tone="warn" icon="warn" className="mb-ini" onClick={() => openDetails(mod, "files")} title={t("No .ini file found, so the game won't load it. Click to see the files")}>{t("No ini")}</Badge>}
        {(mod.parts ?? 0) > 0 && <Badge tone="muted" icon="layers" className="mb-parts" onClick={() => openDetails(mod, "parts")} title={t("Folders inside the mod that turn on and off separately. Click to switch them")}>{tn(mod.parts ?? 0, "{n} part", "{n} parts")}</Badge>}
        {mod.parent && parentName && <Badge tone="muted" icon="link" className="mb-sub" onClick={() => openDetails({ id: mod.parent! })}
          title={t("Turns on and off with {mod}. Click to open {mod}", { mod: parentName })}>{t("Sub-mod")}</Badge>}
        {mod.hasKeys && <Badge tone="muted" icon="key" className="mb-keys" onClick={() => openDetails(mod, "keys")} title={t("Has toggles or options. Click to see them")}>{t("Toggles")}</Badge>}
        {stillOn && <Badge tone="warn" icon="refresh" className="mb-live"
          title={t("Off, but the game shows it until it reloads mods ({key})", { key: reloadKeyOf(game) })}>{t("Still in game")}</Badge>}
        {live && !waiting && !stillOn && <Badge tone="muted" icon="swap" className="mb-live" onClick={() => openDetails(mod, "ingame")}
          title={t("Turning it on switches {name}'s skin in game without pressing {key}. Click for the in-game options", { name: live, key: reloadKeyOf(game) })}>{t("Live")}</Badge>}
        {live && waiting && <Badge tone="warn" icon="swap" className="mb-live" onClick={() => openDetails(mod, "ingame")}
          title={t("gachamod couldn't switch {name}'s skin in game, so it changes after the game reloads mods ({key}). Click for the in-game options", { name: live, key: reloadKeyOf(game) })}>{t("Next reload")}</Badge>}
      </span>
      <span className="mod-card-foot">
        <Toggle size="sm" checked={mod.enabled} onChange={(v, shift) => onToggle(mod, v, shift)} ariaLabel={mod.name}
          title={mod.enabled ? t("Turn off (Space)") : live ? t("Turn on (Space). Shift+click or Shift+Space shows it next to {name}'s skin instead of replacing it", { name: live })
            : mod.character ? t("Turn on (Space). Shift+click or Shift+Space turns it on next to {name}'s other mods without asking", { name: mod.character }) : t("Turn on (Space)")} />
        <IconButton icon="more" size="sm" label={t("More actions (right-click or Shift+F10, X on a controller)")} className="mod-card-more" data-pad-x-target
          onClick={(e) => onMenu(mod, e.currentTarget)} />
      </span>
    </div>
  );
});
