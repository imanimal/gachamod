// The start behind the first screen (main.tsx): the demo backend outside Tauri, the language, the first start's game, then
// the app. Owner: SHELL area.
import { StrictMode, startTransition } from "react";
import { createRoot } from "react-dom/client";
import { installClickWait } from "./lib/clickWait";
import { installGameKeys } from "./lib/gameKeys";
import { installIdle } from "./lib/idle";
import { installReveal } from "./lib/reveal";
import { installTips } from "./lib/keys";
import { installTelemetry } from "./lib/telemetry";
import { installRenderWatch } from "./lib/renderWatch";
import { installNextStart } from "./splash/nextStart";
import { inTauri, isMenuWindow } from "./lib/tauri";
import { CAN_TEST } from "./lib/testing";
import { matchSheets, previewThemes } from "./lib/themeSheets";
import { keptGame, onReplayWait, startSplash } from "./splash/splash";
import { track } from "./lib/activity";
import { adoptSavedChoice, lang, pickedLang, t } from "./lib/i18n";
import { about, settings, type GameId } from "./lib/api";
import { refreshGames, setGame, setOnlyGame } from "./lib/store";

const root = () => document.getElementById("root")!;

/** A fresh install hands over the games picked in setup (src-setup games.rs). At the first start in this window
 *  (nothing kept yet) gachamod opens on the first of them from its opening on: one pick turns on one-game mode
 *  for it, two or more are the sidebar already (the backend's setup_games showed them), and index.html's pre-paint
 *  runs again for that game. App does the same when the setup's note is still there later. Waits 640 ms at most; a
 *  later answer still takes effect. */
async function adoptSetupGames() {
  if (keptGame()) return;
  const asked: Promise<[string | null, GameId[]]> = Promise.all([settings.get("onboarded").catch(() => null), about.setupGames().catch(() => [] as GameId[])]);
  const take = ([onboarded, picked]: [string | null, GameId[]], late: boolean) => {
    const first = picked[0];
    if (!first || onboarded === "1") return;
    if (picked.length === 1) setOnlyGame(first);
    if (!late) {
      // the store picks the first shown game itself; the pre-paint reads this
      if (picked.length > 1) try { localStorage.setItem("gm.game", first); } catch { /* storage unavailable */ }
      (window as Window & { gmPaint?: () => void }).gmPaint?.();
      matchSheets();
    } else void refreshGames().then((list) => { if (list.some((g) => g.id === first && g.shown)) setGame(first); }).catch(() => {});
  };
  const early = await Promise.race([asked, new Promise<null>((res) => setTimeout(() => res(null), 640))]);
  if (early) take(early, false);
  else void asked.then((a) => take(a, true));
}

/** The app's own code. When it can't start, the boundary around it shows its error page (Reload window, Tell me)
 *  instead of a loading line that never ends. */
const loadApp = () => Promise.all([import("./App").catch((e: unknown) => ({ App: (): null => { throw e; } })), import("./ui/ErrorBoundary"), import("./screens/settings/Feedback"), import("./ui/toast")]);

export async function boot() {
  // outside Tauri (npm run dev in a browser) the demo backend answers every call; a Tauri release build leaves it out
  if (CAN_TEST && !inTauri()) (await import("./lib/demo")).installDemo();
  // loading it goes on while the rest of this waits for its answers
  const app = !keptGame() || isMenuWindow() || location.hash === "#kit" ? null : loadApp();
  app?.catch(() => {});
  // the page's language picks the right Chinese or Japanese glyphs and the system font for scripts Manrope lacks
  document.documentElement.lang = lang;
  const reloading = settings.get("ui.lang").then(adoptSavedChoice).catch(() => false);
  // the first start in this window takes a language picked in gachamod setup before anything draws
  if (!pickedLang() && await Promise.race([reloading, new Promise<boolean>((res) => setTimeout(() => res(false), 640))])) return;
  if (isMenuWindow()) installGameKeys();
  installClickWait();
  installTips();
  installIdle();
  installReveal();

  // dev only: #kit shows every kit component in each theme (src/dev/KitShowcase.tsx)
  if (import.meta.env.DEV && location.hash === "#kit") {
    previewThemes();
    (await import("./dev/KitShowcase")).mount(root());
    return;
  }
  // the skin menu shown over a running game is its own small window (src-tauri overlay.rs); #overlay shows it in a browser
  if (isMenuWindow()) {
    installTelemetry("overlay");
    installRenderWatch("overlay");
    const m = await import("./screens/ingame/Overlay");
    createRoot(root()).render(<StrictMode><m.Overlay /></StrictMode>);
    return;
  }
  if (CAN_TEST) {
    void import("./dev/testingSwitch").then((s) => s.installTestingSwitch()).catch(() => {});
    // the developer console on Shift+` (src/dev/console); backend calls and gachamod.log lines are recorded only while it's turned on
    void import("./dev/console/Console").then((c) => c.mountConsole()).catch(() => {});
  }
  await adoptSetupGames();
  // a first start's opening is its game's own (any other start's is playing since main.tsx)
  startSplash();
  installTelemetry("main");
  installRenderWatch("main");
  installNextStart();
  onReplayWait((ready) => void track(ready, t("Getting the opening screen ready"), ""));
  const [m, eb, fb, toasts] = await (app ?? loadApp());
  // App draws its own whole-window boundary; this one catches App itself failing before it gets there, so it brings
  // the feedback form and toasts its "Tell me" button needs
  const lastResort = <><eb.ErrorBoundary where={t("Feedback")} quiet><fb.FeedbackHost /></eb.ErrorBoundary><toasts.Toasts /></>;
  // in small steps, so the opening's frames keep coming
  startTransition(() => createRoot(root()).render(
    <StrictMode><eb.ErrorBoundary where="gachamod" whole extra={lastResort}><m.App /></eb.ErrorBoundary></StrictMode>,
  ));
}
