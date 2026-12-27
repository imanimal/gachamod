// An extension's permissions and the apps it works with, each by itself: the key the backend knows it by (gacha-core
// extensions.rs `keys`) and what it means in plain words, for the cards, the window that asks and the menu that takes one
// away. Owner: EXTENSIONS area.
import type { ExtAbility, ExtPermissions, InstalledExt, NeededApp } from "./api/extensions";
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

/** What a package asks for: a manifest, or what a list says of it. */
export interface Asks { permissions: ExtPermissions; needs: NeededApp[] }

/** Everything that decides what starts and where people are sent to get it (extensions.rs `app_key`). */
export const appKey = (a: NeededApp) => `app:${JSON.stringify([a.name, a.open ?? "", a.uninstallName ?? "", a.url ?? "", ...a.paths])}`;

/** What opening an app starts: its link, else the programs it's looked for at and the name Windows is asked for. */
function appText(a: NeededApp): string {
  const files = a.open ? [a.open] : a.paths.filter((p) => /\.exe\W*$/i.test(p));
  if (!a.open && a.uninstallName) files.push(t("\"{name}\" in Windows' installed apps", { name: a.uninstallName }));
  const does = files.length ? t("Can start {app}: {file}", { app: a.name, file: files.join(", ") }) : t("Looks for {app} on this PC", { app: a.name });
  return a.url ? t("{does} (download page: {url})", { does, url: a.url }) : does;
}

/** Every permission a package asks for, the ones that change something first. */
export function permsOf({ permissions: p, needs }: Asks): Perm[] {
  const out: Perm[] = (p.manage ?? []).map((a) => ({ key: `manage:${a}`, text: ABILITY[a] ?? a, changes: a !== "menu" }));
  if (p.library) out.push({ key: "library", text: t("Reads your mods and characters"), changes: false });
  if (p.player) out.push({ key: "player", text: t("Reads your GameBanana name"), changes: false });
  for (const o of p.net) {
    const m = /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])(?::(\d+))?$/.exec(o);
    out.push({ key: `net:${o}`, changes: false,
      text: m ? (m[2] ? t("Talks to an app on this PC (port {port})", { port: m[2] }) : t("Talks to an app on this PC")) : t("Connects to {site}", { site: o.replace(/^https:\/\//, "") }) });
  }
  for (const f of p.files) out.push({ key: `files:${folderKey(f)}`, text: t("Reads files in {folder}", { folder: f }), changes: false });
  for (const a of needs) out.push({ key: appKey(a), text: appText(a), changes: false });
  return out;
}
export const permKeys = (a: Asks) => permsOf(a).map((x) => x.key);

/** The permissions the player said yes to for an installed package. */
export const agreedKeys = (e: InstalledExt | null | undefined) => (e?.manifest ? permKeys(e.manifest).filter((k) => !e.pending.includes(k)) : []);
