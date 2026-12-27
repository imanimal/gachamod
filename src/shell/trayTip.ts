// Closing the window closes gachamod, without a question. The start after the first time says once, in a message, that it can stay in the
// tray instead (src-tauri background.rs). Owner: SYSTEM area.
import { settings } from "../lib/api";
import { t } from "../lib/i18n";
import { backgroundPref } from "../lib/prefs";
import { inTauri } from "../lib/tauri";
import { splashOver } from "../splash/splash";
import { toast } from "../ui/toast";
import { firstPage } from "../screens/first/state";

export async function trayTip() {
  if (!inTauri()) return;
  await splashOver;
  try {
    if (firstPage() || await settings.get("app.closed") !== "1" || await settings.get("app.background")) return;
    await settings.set("app.closed", "2");
    toast(t("gachamod can wait in the tray when you close it, so your game starts from there"), "info", { label: t("Turn on"), run: () => void backgroundPref.set(true, t("Closing gachamod leaves it in the tray")) });
  } catch { /* only a tip */ }
}
