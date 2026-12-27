// Names that go somewhere: a character's name opens that character's page (on GameBanana's mods, their mods in Browse:
// a name stays in the part of the app it's in), a creator's or mod's name opens its page
// in Browse. Right-click gives the same menu the thing has everywhere (ui/ContextMenu.tsx registry). Use these wherever
// the UI writes a character, creator or category name. They stop the click, so they work inside clickable cards; pass
// tabIndex={-1} there so the card stays one Tab stop. Owner: skeleton.
import { useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import type { GameId } from "../lib/api";
import type { GbCategoryRef, GbNameStyle } from "../lib/gamebanana";
import { browseFor } from "../screens/browse/state";
import { openExternal } from "../screens/browse/actions";
import { copyModLink, copyModName, gbModUrl } from "../screens/browse/links";
import { currentGame, currentRoute, go, isHere, setGame, type Route } from "../lib/store";
import { refuse } from "../lib/keys";
import { useCreatorStyles } from "../lib/prefs";
import { useTheme } from "../lib/theme";
import { nameStyleProps } from "../lib/nameStyle";
import { menuFor, menuHandler } from "./ContextMenu";
import { Portrait } from "./Portrait";
import { LazyImg } from "./LazyImg";
import { t } from "../lib/i18n";
import "./name-style.css";

const stop = (e: MouseEvent | KeyboardEvent) => { e.stopPropagation(); };
/** A link to the page that's open already says so. */
const stay = (e: MouseEvent | KeyboardEvent) => refuse(e.currentTarget as HTMLElement, t("This page is open already"));
export const follow = (e: MouseEvent | KeyboardEvent, to: Route) => { if (isHere(to)) stay(e); else go(to); };

/** A character's name: click opens their page in Mods (switching to their game first), right-click their menu. `browse`, on a mod
 *  from GameBanana: click shows their mods in Browse instead. */
export function CharLink({ game, name, icon, children, className, portrait, browse, tabIndex = 0 }:
  { game: GameId; name: string; icon?: string | null; children?: ReactNode; className?: string; portrait?: boolean; browse?: boolean; tabIndex?: number }) {
  const open = (e: MouseEvent | KeyboardEvent) => {
    stop(e); e.preventDefault();
    if (browse) {
      // their Online tab in Mods lists the same mods
      const r = currentRoute();
      if ((r.view === "library" && r.tab === "online" && r.character?.toLowerCase() === name.toLowerCase()) || !browseFor(game, { character: name })) stay(e);
      return;
    }
    if (currentGame()?.id !== game) setGame(game);
    follow(e, { view: "library", character: name });
  };
  return (
    <span role="link" tabIndex={tabIndex} className={`qlink qlink-char${className ? ` ${className}` : ""}`} title={browse ? t("Only mods for {name}", { name }) : t("Open {name}'s page", { name })}
      onClick={open} onKeyDown={(e) => { if (e.key === "Enter") open(e); }}
      onMouseDown={stop} onContextMenu={menuHandler(() => menuFor("character", { game, name }))}>
      {portrait && <Portrait game={game} name={name} icon={icon} size="1.2em" className="qlink-img" />}
      <span className="qlink-t">{children ?? name}</span>
    </span>
  );
}

/** A GameBanana member's name: click opens their page in Browse, right-click their menu (follow, block ...). With
 *  `style` (from GameBanana's records) the name takes their colour, font and effect, their upic stands in for the
 *  name, and `hoverAvatar` swaps in on hover, unless Settings, Creators turned name styles off. */
export function CreatorLink({ id, name, avatar, modId, children, className, tabIndex = 0, style, hoverAvatar }:
  { id?: number | null; name: string; avatar?: string | null; modId?: number | null; children?: ReactNode; className?: string; tabIndex?: number;
    style?: GbNameStyle | null; hoverAvatar?: string | null }) {
  const shown = useCreatorStyles();
  useTheme(); // the readable colour depends on the theme
  const [upicBroken, setUpicBroken] = useState<string | null>(null);
  const open = (e: MouseEvent | KeyboardEvent) => {
    if (id) follow(e, { view: "browse", user: id });
    else window.dispatchEvent(new CustomEvent("gm-find-creator", { detail: { name, modId } }));
  };
  const own = shown && style ? nameStyleProps(style) : null;
  const upic = shown && style?.upic && upicBroken !== style.upic && !children ? style.upic : null;
  return (
    <span role="link" tabIndex={tabIndex} className={`qlink qlink-user${own ? ` ${own.className}` : ""}${className ? ` ${className}` : ""}`} style={own?.style}
      title={t("Mods by {name}", { name })}
      onClick={(e) => { stop(e); e.preventDefault(); open(e); }}
      onKeyDown={(e) => { if (e.key === "Enter") { stop(e); e.preventDefault(); open(e); } }}
      onMouseDown={stop} onContextMenu={menuHandler(() => menuFor("creator", { id, name, avatar, modId }))}>
      {avatar && <LazyImg className="qlink-img" src={avatar} alt="" />}
      {avatar && shown && hoverAvatar && <LazyImg className="qlink-img qlink-hov" src={hoverAvatar} alt="" />}
      {upic ? <img className="gb-upic" src={upic} alt={name} loading="lazy" decoding="async" onError={() => setUpicBroken(upic)} /> : children ?? name}
    </span>
  );
}

/** A GameBanana mod's name: click opens its page in Browse (files, Install and Update), right-click also offers the
 *  website. */
export function ModPageLink({ modId, url, name, className, tabIndex = 0 }:
  { modId: number; url?: string | null; name: string; className?: string; tabIndex?: number }) {
  const to: Route = { view: "browse", modId };
  return (
    <span role="link" tabIndex={tabIndex} className={`qlink qlink-mod${className ? ` ${className}` : ""}`}
      title={url ? t("Open the mod's page. Right-click to open it on the GameBanana website") : t("Open the mod's page")}
      onClick={(e) => { stop(e); e.preventDefault(); follow(e, to); }}
      onKeyDown={(e) => { if (e.key === "Enter") { stop(e); e.preventDefault(); follow(e, to); } }}
      onMouseDown={stop} onContextMenu={menuHandler(() => [
        copyModLink(url || gbModUrl(modId)),
        copyModName(name),
        { label: t("View in Browse"), icon: "browse", onClick: () => go(to) },
        ...(url ? [{ label: t("Open on GameBanana"), icon: "external" as const, onClick: () => openExternal(url) }] : []),
      ])}>
      {name}
    </span>
  );
}

/** A GameBanana category's name ("UI", "Weapons"): click shows its mods in Browse, right-click the same. */
export function CategoryLink({ game, category, children, className, tabIndex = 0 }:
  { game: GameId; category: GbCategoryRef; children?: ReactNode; className?: string; tabIndex?: number }) {
  const open = () => browseFor(game, { category });
  const click = (e: MouseEvent | KeyboardEvent) => {
    stop(e); e.preventDefault();
    if (!open()) stay(e);
  };
  return (
    <span role="link" tabIndex={tabIndex} className={`qlink qlink-cat${className ? ` ${className}` : ""}`} title={t("Browse {category} mods", { category: category.name })}
      onClick={click}
      onKeyDown={(e) => { if (e.key === "Enter") click(e); }}
      onMouseDown={stop} onContextMenu={menuHandler(() => [{ label: t("Browse {category} mods", { category: category.name }), icon: "browse", onClick: open }])}>
      <span className="qlink-t">{children ?? category.name}</span>
    </span>
  );
}
