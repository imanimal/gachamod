// A creator's support pages (Patreon, Ko-fi, Boosty...) as the row at the top of their page, the button by their name on
// a mod page, and the same entries in those pages' menus, for keyboard and controller. lib/creatorSupport.ts finds them.
// Owner: BROWSE area.
import { SITE_NAMES, shortUrl, type SupportLink, type SupportSite } from "../../lib/creatorSupport";
import type { IconName } from "../../ui/icons";
import { openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { Button } from "../../ui/kit";
import { openExternal } from "./actions";
import { t } from "../../lib/i18n";

const ICONS: Partial<Record<SupportSite, IconName>> = { patreon: "patreon", kofi: "coffee", bmac: "coffee", paypal: "paypal" };
const icon = (s: SupportSite): IconName => ICONS[s] ?? "support";
const label = (s: SupportSite) => (s === "wishlist" ? t("Amazon wishlist") : SITE_NAMES[s]);

function tip(l: SupportLink, name: string): string {
  const url = shortUrl(l.url);
  return l.from
    ? t("Opens {url} in your browser. {name} links it in the description of {mod}", { url, name, mod: l.from.name })
    : t("Opens {url} in your browser", { url });
}

export function SupportRow({ links, name }: { links: SupportLink[]; name: string }) {
  if (!links.length) return null;
  return (
    <div className="gb-creator-support" role="group" aria-label={t("Support {name}", { name })}>
      <span className="gb-creator-support-h">{t("Support {name}", { name })}</span>
      {links.map((l) => (
        <Button key={l.site} icon={icon(l.site)} onClick={() => openExternal(l.url)} title={tip(l, name)}>{label(l.site)}</Button>
      ))}
    </div>
  );
}

const entries = (links: SupportLink[], name: string): MenuEntry[] =>
  links.map((l) => ({ label: label(l.site), icon: icon(l.site), title: tip(l, name), onClick: () => openExternal(l.url) }));

/** The button by the creator's name on a mod page: their one support page, or a menu when they have several. */
export function SupportButton({ links, name }: { links: SupportLink[]; name: string }) {
  const one = links.length === 1 ? links[0]! : null;
  if (one) return <Button size="sm" variant="ghost" icon={icon(one.site)} title={tip(one, name)} onClick={() => openExternal(one.url)}>{label(one.site)}</Button>;
  if (!links.length) return null;
  return (
    <Button size="sm" variant="ghost" icon="support" aria-haspopup="menu"
      title={t("Support {name} on {sites}", { name, sites: links.map((l) => label(l.site)).join(", ") })}
      onClick={(e) => openMenu(e.currentTarget, entries(links, name))}>{t("Support")}</Button>
  );
}

/** "Support <name>" with a submenu of their pages, or null when there are none. */
export function supportItems(links: SupportLink[], name: string): MenuEntry {
  if (!links.length) return null;
  return { label: t("Support {name}", { name }), icon: "support", items: entries(links, name) };
}
