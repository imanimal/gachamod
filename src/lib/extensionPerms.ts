// An extension's permissions, each by itself: the key the backend knows it by (gacha-core extensions.rs `keys`) and what
// it means in plain words, for the cards, the window that asks and the menu that takes one away. Owner: EXTENSIONS area.
import type { ExtAbility, ExtPermissions, InstalledExt } from "./api/extensions";
import { t } from "./i18n";

export interface Perm {
  key: string;
  text: string;
  /** It changes something, where the others only read. */
  changes: boolean;
}

const ABILITY: Record<ExtAbility, string> = {
  mods: t("Can turn your mods on and off"),
  options: t("Can change your mods' toggles and options"),
  profiles: t("Can switch your profiles and make new ones"),
  install: t("Can ask to add mods from GameBanana. You say yes to each one"),
  menu: t("Adds entries to the menus of your mods and characters"),
};

/** A folder as the backend compares them: no case, slash style or slash at the end. */
const folderKey = (f: string) => f.trim().replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();

/** Every permission a package asks for, the ones that change something first. */
export function permsOf(p: ExtPermissions): Perm[] {
  const out: Perm[] = (p.manage ?? []).map((a) => ({ key: `manage:${a}`, text: ABILITY[a] ?? a, changes: a !== "menu" }));
  if (p.library) out.push({ key: "library", text: t("Reads your mods and characters"), changes: false });
  if (p.player) out.push({ key: "player", text: t("Reads your GameBanana name"), changes: false });
  for (const o of p.net) {
    const m = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])(?::(\d+))?$/.exec(o);
    out.push({ key: `net:${o}`, changes: false,
      text: m ? (m[2] ? t("Talks to an app on this PC (port {port})", { port: m[2] }) : t("Talks to an app on this PC")) : t("Connects to {site}", { site: o.replace(/^https:\/\//, "") }) });
  }
  for (const f of p.files) out.push({ key: `files:${folderKey(f)}`, text: t("Reads files in {folder}", { folder: f }), changes: false });
  return out;
}
export const permKeys = (p: ExtPermissions) => permsOf(p).map((x) => x.key);

/** The permissions the player said yes to for an installed package. */
export const agreedKeys = (e: InstalledExt | null | undefined) => (e?.manifest ? permKeys(e.manifest.permissions).filter((k) => !e.pending.includes(k)) : []);
