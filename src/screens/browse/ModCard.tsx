// A GameBanana mod as a card: picture, name, character, creator, likes, views and what the library has of it.
// Click opens its page; the button on the picture (or I, or X on a controller) installs the file most players take, updates it,
// or opens it in Mods once installed; while the queue has it, the corner shows how far along it is (Pick opens the
// variant picker). An installed mod has a heart on its picture that likes it on GameBanana (or L), and a pick
// for you has Not interested there (or N). Right-click gives
// the gbmod menu, Copy link to this mod first. It drags like a file (ui/dnd.ts): onto a character, an outfit, a profile
// or Mods, or out of the window. Used by the browser, the strips and creator pages. Owner: BROWSE area.
import { memo, useEffect, useId, useState, type KeyboardEvent, type MouseEvent } from "react";
import type { GameId } from "../../lib/api";
import { imageAt, imageToCover, type GbCard } from "../../lib/gamebanana";
import type { NsfwMode } from "../../lib/prefs";
import { Tr } from "../../ui/Tr";
import { isAdult } from "../../lib/adult";
import { Badge, IconButton, behindLayer, formatBytes, formatCount, timeAgo } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { CategoryLink, CharLink, CreatorLink } from "../../ui/Links";
import { menuFor, menuHandler } from "../../ui/ContextMenu";
import { allGames, go, goIn } from "../../lib/store";
import { hintClass } from "../../shell/hints";
import { notInterested } from "./menus";
import { quickAction } from "./quickAction";
import { useSteady } from "./steady";
import { openGbMod, type LibIndex } from "./state";
import { LazyImg } from "../../ui/LazyImg";
import { openVariantPicker, useQueueItem } from "./cardQueue";
import { choiceKind } from "./choiceWords";
import { sawPicture } from "./findPage";
import { showInMods } from "../library/reveal";
import { t, tn } from "../../lib/i18n";
import { LIKE_NUDGE_AFTER_S, checkLiked, toggleLike, useAccount, useLiked } from "../../lib/account";
import { useArchiveFetch } from "../../lib/gbDrop";
import { stillBusy } from "../../lib/clickWait";
import { useDragSource } from "../../ui/dnd";

const gbGameOf = (game: GameId) => allGames().find((g) => g.id === game)?.gamebananaId;

/** The picture box's height over its width (.gb-card-img, browse.css). */
const BOX_RATIO = 11 / 16;

export const ModCard = memo(function ModCard({ game, mod, lib, nsfw, prio, noInstall, dismiss, hint, className }: {
  game: GameId; mod: GbCard; lib: LibIndex; prio?: boolean;
  /** What the settings for mods for adults give this mod (lib/adult.ts `useAdult`). */
  nsfw: NsfwMode;
  /** Show the install button with the first-start outline (shell/hints.ts). */
  hint?: boolean;
  /** Not interested on the card itself (and N), for the picks for you. */
  dismiss?: boolean;
  /** A mod for a game that isn't set up here: no install button. */
  noInstall?: boolean; className?: string;
}) {
  const [broken, setBroken] = useState(false);
  const [busy, setBusy] = useState(false);
  // the state badge describes the card to screen readers (the name stays its label)
  const stateId = useId();
  // anything not shown is blurred: a card the settings hide can still come up some other way
  const blurred = nsfw !== "show";
  const inst = lib.byMod.get(mod.id);
  const upd = inst?.find((m) => m.updateAvailable);
  const arch = !inst && lib.archived.get(mod.id);
  const src = imageAt(mod.image, 530);
  const open = () => openGbMod(mod.id);
  const q = useQueueItem(game, mod.id);
  // GameBanana has no like on the member's own mod
  const acc = useAccount();
  const likeable = !!inst && !(acc.user && mod.submitter?.id === acc.user.id);

  const quick = noInstall ? null : quickAction(game, mod.id, lib, q);
  const steady = useSteady(quick?.text ?? null);
  // the card drags like a file: onto a character, an outfit, a profile or Mods (installing first, as the button
  // does), or out of the window as its archive, fetched first while the card shows how far (ui/dnd.ts)
  const drag = useDragSource(() => (noInstall ? null : { kind: "gb", game, gbModId: mod.id, name: mod.name, picture: blurred ? undefined : imageAt(mod.image, 220) }));
  const out = useArchiveFetch(mod.id);
  const fetching = !!out && !out.path && !out.error;
  const runQuick = async () => {
    if (busy) { stillBusy(); return; }
    if (!quick || !steady.counts()) return;
    setBusy(true);
    try { await quick.run(); } finally { setBusy(false); }
  };

  const no = () => notInterested(mod, gbGameOf(game));
  const onKey = (e: KeyboardEvent) => {
    if (e.target !== e.currentTarget || behindLayer(e.currentTarget)) return;
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); }
    else if ((e.key === "i" || e.key === "I") && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); void runQuick(); }
    else if ((e.key === "l" || e.key === "L") && likeable && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); void toggleLike(mod.id, mod.name); }
    else if ((e.key === "n" || e.key === "N") && dismiss && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); no(); }
  };

  return (
    <div ref={drag} className={`card card-btn gb-card${blurred ? " is-nsfw" : ""}${prio ? " is-prio" : ""}${className ? ` ${className}` : ""}`}
      role="button" tabIndex={0} data-pad-x title={prio ? t("{name} (from a creator you prioritized)", { name: mod.name }) : mod.name}
      aria-label={mod.name} aria-describedby={stateId}
      onClick={open} onKeyDown={onKey} onContextMenu={menuHandler(() => menuFor("gbmod", { game, card: mod }))}>
      <span className="gb-card-img">
        {src && !broken
          ? <LazyImg src={src} srcFor={(w) => imageToCover(mod.image, w, w * BOX_RATIO)} alt="" decoding="async" draggable={false} onLoad={(e) => noInstall || sawPicture(game, mod, e.currentTarget)} onError={() => setBroken(true)} />
          : <span className="gb-img-broken"><Icon name="image" /></span>}
        {likeable && <CardLike mod={mod} inUse={inst!.some((m) => m.enabled && m.installedAt > 0 && Date.now() / 1000 - m.installedAt > LIKE_NUDGE_AFTER_S)} />}
        {dismiss && !likeable && (
          <IconButton className="gb-card-no" variant="secondary" size="sm" icon="thumb" label={t("Not interested")} title={t("Not interested: hides this mod and shows fewer like it (N)")} tabIndex={-1}
            onClick={(e: MouseEvent) => { e.stopPropagation(); no(); }} />
        )}
        {blurred && <span className="gb-nsfw-badge" title={t("For adults")}>18+</span>}
        {!blurred && isAdult(mod) && <span className="gb-nsfw-mark" title={t("For adults")}>18+</span>}
        <span className="gb-card-state" id={stateId}>
          {prio && <span className="gb-prio" title={t("From a creator you prioritized")} aria-label={t("From a creator you prioritized")} role="img"><Icon name="crown" /></span>}
          {q && !noInstall ? <QueueBadge item={q} />
            : fetching ? <Badge tone="info" icon="downloads" title={t("Getting the file to drag out of gachamod")}>{out.part != null ? t("File {pct}%", { pct: Math.floor(out.part * 100) }) : t("Getting the file")}</Badge>
            : upd ? <Badge tone="accent" icon="update" title={noInstall ? t("A newer version is out") : t("A newer version is out. Click to update")}
              onClick={noInstall ? undefined : (e) => { e.stopPropagation(); void runQuick(); }}>{t("Update")}</Badge>
            : inst ? <Badge tone={inst.some((m) => m.enabled) ? "ok" : "muted"} icon="check"
              title={inst.some((m) => m.enabled)
                ? noInstall ? t("In your mods, turned on") : t("In your mods, turned on. Click to see it there (I)")
                : noInstall ? t("In your mods, turned off") : t("In your mods, turned off. Click to see it there (I)")}
              onClick={noInstall ? undefined : (e) => { e.stopPropagation(); showInMods(game, inst[0]!); }}>{inst.some((m) => m.enabled) ? t("Installed") : t("Installed, off")}</Badge>
            : arch ? <Badge tone="info" icon="trash" title={noInstall ? t("You removed it before. Reinstalling brings back the settings") : t("You removed it before. Reinstalling brings back the settings. Click to see it in Mods, Trash")}
              onClick={noInstall ? undefined : (e) => { e.stopPropagation(); goIn(game, { view: "library", tab: "archive" }); }}>{t("Removed")}</Badge>
            : null}
        </span>
        {fetching && !q && (
          <span className="gb-card-bar" aria-hidden="true">
            <span className={out.part != null ? undefined : "is-unknown"} style={out.part != null ? { width: `${Math.min(100, out.part * 100)}%` } : undefined} />
          </span>
        )}
        {q?.state === "downloading" && !noInstall && (
          <span className="gb-card-bar" aria-hidden="true">
            <span className={q.total ? undefined : "is-unknown"} style={q.total ? { width: `${Math.min(100, (q.received / q.total) * 100)}%` } : undefined} />
          </span>
        )}
        {quick && (
          <IconButton className={`gb-card-quick${hintClass(!!hint && !busy && quick.icon === "install")}`} variant="primary" size="sm" icon={busy ? "clock" : quick.icon} label={quick.label}
            data-pad-x-target data-pad-tip="x" pad="x" disabled={busy} tabIndex={-1} {...steady.over}
            onClick={(e: MouseEvent) => { e.stopPropagation(); void runQuick(); }} />
        )}
      </span>
      <span className="gb-card-b">
        <span className="gb-card-t"><Tr text={mod.name} /></span>
        {mod.character
          ? <CharLink browse game={game} name={mod.character} className="gb-card-c" tabIndex={-1} />
          : mod.category && <CategoryLink game={game} category={mod.category} className="gb-card-c is-cat" tabIndex={-1} />}
        <span className="gb-card-meta">
          {mod.submitter && <CreatorLink id={mod.submitter.id} name={mod.submitter.name} avatar={mod.submitter.avatar} modId={mod.id} className="gb-card-by" tabIndex={-1}
            style={mod.submitter.style} hoverAvatar={mod.submitter.hoverAvatar} />}
          <span className="gb-stat" title={tn(mod.likes, "{n} like", "{n} likes")}><Icon name="heart" />{formatCount(mod.likes)}</span>
          <span className="gb-stat" title={tn(mod.views, "{n} view", "{n} views")}><Icon name="eye" />{formatCount(mod.views)}</span>
          <span className="gb-stat" title={mod.updated > mod.added + 60
            ? t("Added {added}, updated {updated}", { added: new Date(mod.added * 1000).toLocaleString(), updated: new Date(mod.updated * 1000).toLocaleString() })
            : t("Added {added}", { added: new Date(mod.added * 1000).toLocaleString() })}>{timeAgo(mod.updated)}</span>
        </span>
      </span>
    </div>
  );
});

/** The heart on an installed mod's picture, always shown: likes the mod on GameBanana (signing in first when needed)
 *  or takes the like back. A mod on for days without a like (`inUse`) gets a heart that beats now and then. */
function CardLike({ mod, inUse }: { mod: GbCard; inUse: boolean }) {
  const acc = useAccount();
  const signedIn = acc.available && !!acc.user;
  const liked = useLiked(mod.id);
  const [busy, setBusy] = useState(false);
  useEffect(() => { if (signedIn) checkLiked(mod.id); }, [mod.id, signedIn]);
  const creator = mod.submitter?.name;
  const tip = liked ? t("You liked it on GameBanana. Click to take the like back (L)")
    : !signedIn ? t("Sign in to GameBanana and like it (L)")
    : creator ? t("Like it on GameBanana (L). Likes show {creator} that people use it", { creator })
    : t("Like it on GameBanana (L)");
  const click = (e: MouseEvent) => {
    e.stopPropagation();
    if (busy) { stillBusy(); return; }
    setBusy(true);
    // a short pause before the same button sends again
    void toggleLike(mod.id, mod.name).finally(() => window.setTimeout(() => setBusy(false), 400));
  };
  return (
    <IconButton className={`gb-card-like${inUse && signedIn && !liked ? " nudge" : ""}`} variant="secondary" size="sm" icon="heart" on={liked}
      label={t("Like on GameBanana")} title={tip} aria-busy={busy || undefined} tabIndex={-1} onClick={click} />
  );
}

/** Where the queue is with this card's mod. Pick opens the variant picker; the others open Downloads. */
function QueueBadge({ item }: { item: NonNullable<ReturnType<typeof useQueueItem>> }) {
  const downloads = (e: MouseEvent) => { e.stopPropagation(); go("downloads"); };
  switch (item.state) {
    case "needsChoice":
      return <Badge tone="accent" icon="layers" title={{ mod: t("This goes into one of your mods. Click to pick which one (I)"), one: t("Only one of the versions in it can go in. Click to pick which one (I)"),
        parts: t("This download has several parts. Click to pick the ones to install (I)") }[choiceKind(item)]}
        onClick={(e) => { e.stopPropagation(); openVariantPicker(item.id); }}>{t("Pick")}</Badge>;
    case "downloading": {
      const pct = item.total ? `${Math.floor((item.received / item.total) * 100)}%` : formatBytes(item.received);
      return <Badge tone="info" icon="downloads" title={t("Downloading. Click to see it in Downloads")} onClick={downloads}>{pct}</Badge>;
    }
    case "installing":
      return <Badge tone="info" icon="clock" title={t("Installing. Click to see it in Downloads")} onClick={downloads}>{t("Installing")}</Badge>;
    default:
      if (item.paused || item.offline) return <Badge tone="muted" icon={item.paused ? "pause" : "warn"} title={t("Click to see it in Downloads")} onClick={downloads}>{item.paused ? t("Paused") : t("No connection")}</Badge>;
      return <Badge tone="muted" icon="clock" title={t("Waiting for the downloads ahead of it. Click to see Downloads")} onClick={downloads}>{t("Waiting")}</Badge>;
  }
}

/** A card-shaped placeholder while a page loads. */
export function CardSkeleton() {
  return (
    <div className="card gb-card gb-card-skel" aria-hidden="true">
      <span className="gb-card-img skel" />
      <span className="gb-card-b"><span className="skel" style={{ width: "80%", height: "1rem" }} /><span className="skel" style={{ width: "50%", height: ".8rem" }} /></span>
    </div>
  );
}
