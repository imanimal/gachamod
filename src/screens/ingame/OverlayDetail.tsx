// One mod's details in the menu over the game (Overlay.tsx). Owner: INGAME area.
import { useEffect, useRef } from "react";
import { fileUrl, type GameId, type ModEntry } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { fixLabel, fixMods, useFixerBusy, useModHealth } from "../../lib/fixes";
import { stops, t } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Badge, Button, IconButton, formatBytes, timeAgo } from "../../ui/kit";
import { LazyImg } from "../../ui/LazyImg";
import { Portrait } from "../../ui/Portrait";
import { installLatest } from "../browse/actions";
import { openGbMod } from "../browse/state";
import { OtherLooks } from "../library/OtherLooks";
import { pictureOf } from "../library/Preview";
import type { Route } from "../../lib/store";
import type { Mark } from "../fixes/marks";
import { useWishRing, type TileState } from "./OverlayTiles";
import type { Who } from "./overlayWho";

/** One mod in full, in the place of its character's mods: what turns it on stands beside the name, above everything. */
export function ModDetail({ game, m, mods, group, state, ring, trouble, onTrouble, onBack, onShow, onTurn, onKeys, onApp, onWrong, onTag }: {
  /** What is wrong with it, and the way to its card on Problems. */
  trouble: Mark | null; onTrouble: (to: Route) => void;
  /** The game's mods, for which of its other looks are in. */
  mods: ModEntry[];
  game: GameId; m: ModEntry; group: Who | null; state: TileState; ring: boolean; onBack: () => void; onShow: (w: Who, slot: number) => void; onTurn: (on: boolean) => void;
  /** Its keys on the Keys tab. */
  onKeys: () => void;
  /** Its page in gachamod's own window. */
  onApp: () => void;
  /** The form that says it doesn't work. */
  onWrong: () => void;
  /** A tag: the list shows every character with a mod that has it. */
  onTag: (tag: string) => void;
}) {
  const adult = useAdult();
  const health = useModHealth(game).get(m.id);
  const fixing = useFixerBusy().has(`mod:${m.id}`);
  const old = health && health.status !== "fixed" ? health : null;
  const pic = pictureOf(m, adult);
  const src = fileUrl(pic.src);
  const slot = group?.group?.mods.find((x) => x.modId === m.id)?.slot ?? 0;
  const on = state !== "off";
  const facts = [m.source?.submitter && t("By {name}", { name: m.source.submitter }), m.version && t("Version {version}", { version: m.version }), formatBytes(m.sizeBytes),
    m.installedAt ? t("Installed {when}", { when: timeAgo(m.installedAt) }) : null].filter(Boolean);
  const head = useRef<HTMLDivElement>(null);
  useEffect(() => { head.current?.querySelector<HTMLElement>(".ov-one-do")?.focus({ preventScroll: true }); }, []);
  useWishRing(() => head.current?.querySelector<HTMLElement>(".ov-one-do"), ring);
  return (
    <>
      <div className="ov-bar" ref={head}>
        <IconButton icon="left" label={t("Back")} title={t("Back to the mods (Esc)")} onClick={onBack} pad="b" />
        {m.character && <Portrait game={game} name={m.character} size={36} />}
        <div className="ov-bar-t">
          <h1 title={m.name}>{m.name}</h1>
          <span className="muted">{[m.character, state === "on" ? t("On") : state === "wait" ? t("Next reload") : on ? null : t("Off")].filter(Boolean).join(", ")}</span>
        </div>
        <Button className="ov-one-do" variant={on ? undefined : "primary"} icon="power" onClick={() => (group?.group ? onShow(group, on ? 0 : slot) : onTurn(!m.enabled))}>{on ? t("Turn off") : t("Turn on")}</Button>
      </div>
      {src && <div className={`ov-one-pic${pic.blur ? " blur" : ""}`}><img className="ov-one-back" src={src} alt="" draggable={false} aria-hidden="true" /><LazyImg src={src} alt="" draggable={false} wait={t("Loading the picture")} /></div>}
      <p className="muted ov-one-facts">{facts.join(", ")}</p>
      {(trouble || old) && <div className={`ov-old${trouble?.tone === "bad" ? " is-bad" : ""}`}><Icon name="warn" /><span>{trouble ? stops([trouble.line]) : stops(old!.reasons)}</span>
        {old && (old.status === "broken" || old.status === "partly") && <Button size="sm" variant={old.reviewed === false ? "secondary" : "primary"} icon="wand" busy={fixing} onClick={() => void fixMods(game, [m.id], true)}>{fixLabel(old, fixing)}</Button>}
        {trouble && <Button size="sm" icon="info" onClick={() => onTrouble(trouble.to)} title={t("Everything that is wrong with it, and what can be done")}>{t("What's wrong")}</Button>}
      </div>}
      {(m.updateAvailable || m.tags.length > 0) && <p className="ov-tags">
        {m.updateAvailable && (m.source?.modId
          ? <Badge tone="accent" icon="update" title={t("GameBanana has a newer file. Click to update. Options, tags, and on/off state stay")}
              onClick={() => void installLatest(game, m.source!.modId, m.id)}>{t("Update")}</Badge>
          : <Badge tone="accent">{t("Update")}</Badge>)}
        {m.tags.map((tag) => <Badge key={tag} title={t("Show every character with a mod tagged \"{tag}\"", { tag })} onClick={() => onTag(tag)}>{tag}</Badge>)}
      </p>}
      <OtherLooks game={game} mod={m} mods={mods} />
      {m.notes && <p className="ov-notes">{m.notes}</p>}
      <div className="ov-detail-a">
        {!!m.source?.modId && <Button size="sm" icon="browse" onClick={() => openGbMod(m.source!.modId)}
          title={t("The mod's page on GameBanana: pictures, description, files, and comments")}>{t("Open mod page")}</Button>}
        {m.hasKeys && <Button size="sm" icon="keyboard" onClick={onKeys} title={t("This mod has keys that change parts of it while you play. Click to see them")}>{t("Show keys")}</Button>}
        <Button size="sm" icon="expand" onClick={onApp} title={t("The mod's page in the main gachamod window: files, keys, and options")}>{t("Open in gachamod")}</Button>
        <Button size="sm" variant="ghost" icon="flag" onClick={onWrong} title={t("Tell me what doesn't work. You see everything that's sent first")}>{t("This doesn't work")}</Button>
      </div>
    </>
  );
}
