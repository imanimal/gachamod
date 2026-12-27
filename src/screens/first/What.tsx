// What setting a game up installs, said before the press: what it is for, where it comes from and how big it is. The first
// start and the sheet of lib/needs.ts say it. Owner: SETTINGS/AI area.
import { useEffect, useState } from "react";
import { xxmi, type GameState } from "../../lib/api";
import { canInstallLoader } from "../../lib/setup";
import { t, tn } from "../../lib/i18n";

export function What({ chosen }: { chosen: GameState[] }) {
  const [launcher, setLauncher] = useState<boolean | null>(null);
  useEffect(() => { void xxmi.status().then((s) => setLauncher(s.found)).catch(() => setLauncher(false)); }, []);
  const need = chosen.filter(canInstallLoader).length;
  if (!need || launcher === null) return null;
  return <>{launcher ? tn(need, "Installs the mod loader, which puts mods into the game. About 1 MB from GitHub.", "Installs the mod loaders, which put mods into the games. About 1 MB each from GitHub.")
    : t("Installs XXMI Launcher, which puts mods into the game. About 65 MB from GitHub.")}</>;
}
