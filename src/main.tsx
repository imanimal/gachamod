import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/fonts.css";
import "./styles/base.css";
import "./styles/kit.css";
import "./styles/shell.css";
import "./styles/themes/default.css";
// every game theme's CSS comes in here, before any screen's CSS, so a screen rule wins a tie with a theme rule
import "./styles/themes/zzz.css";
import "./styles/themes/zzz-shell.css";
import "./styles/themes/zzz-screens.css";
import "./styles/themes/gi.css";
import "./styles/themes/hsr.css";
import "./styles/themes/ww.css";
import "./styles/themes/ef.css";
import "./styles/themes/pp.css";
import "./styles/themes/dot.css";
import "./styles/themes/clay.css";
import "./styles/fun.css";
import { installIdle } from "./lib/idle";
import { installReveal } from "./lib/reveal";
import { installTips } from "./lib/keys";
import { installTelemetry } from "./lib/telemetry";
import { installRenderWatch } from "./lib/renderWatch";
import { inTauri, isMenuWindow } from "./lib/tauri";
import { startSplash } from "./splash/splash";
import { adoptSavedChoice, lang, pickedLang, t } from "./lib/i18n";
import { about, settings, type GameId } from "./lib/api";
import { allGames, setGame, setOnlyGame } from "./lib/store";

const root = () => document.getElementById("root")!;

/** A fresh install from a game's own setup (gachamod-setup-zzz.exe) shows that game's look from its opening screen on.
 *  At the first start in this window (nothing kept yet) one-game mode for the game the setup named goes on before
 *  anything shows, and index.html's pre-paint runs again for it. App does the same when the setup's note is still
 *  there later. Waits 800 ms at most; a later answer still turns the mode on. */
async function adoptSetupGame() {
  try { if (localStorage.getItem("gm.game") || localStorage.getItem("gm.onlyGame")) return; } catch { return; }
  const asked: Promise<[string | null, GameId | null]> = Promise.all([settings.get("onboarded").catch(() => null), about.setupGame().catch(() => null)]);
  const take = ([onboarded, named]: [string | null, GameId | null], late: boolean) => {
    if (!named || onboarded === "1") return;
    setOnlyGame(named);
    if (!late) (window as Window & { gmPaint?: () => void }).gmPaint?.();
    else if (allGames().some((g) => g.id === named && g.shown)) setGame(named);
  };
  const early = await Promise.race([asked, new Promise<null>((res) => setTimeout(() => res(null), 800))]);
  if (early) take(early, false);
  else void asked.then((a) => take(a, true));
}

async function boot() {
  // outside Tauri (npm run dev in a browser) the demo backend answers every call; a Tauri release build leaves it out
  if (!(import.meta.env.PROD && import.meta.env.TAURI_ENV_PLATFORM) && !inTauri()) (await import("./lib/demo")).installDemo();
  // the page's language picks the right Chinese or Japanese glyphs and the system font for scripts Manrope lacks
  document.documentElement.lang = lang;
  const reloading = settings.get("ui.lang").then(adoptSavedChoice).catch(() => false);
  // the first start in this window takes a language picked in gachamod setup before anything draws
  if (!pickedLang() && await Promise.race([reloading, new Promise<boolean>((res) => setTimeout(() => res(false), 800))])) return;
  installTips();
  installIdle();
  installReveal();

  // dev only: #kit shows every kit component in each theme (src/dev/KitShowcase.tsx)
  if (import.meta.env.DEV && location.hash === "#kit") {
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
  // the developer console on Shift+` (src/dev/console), in every build; backend calls and gachamod.log lines are recorded only while it's turned on
  void import("./dev/console/Console").then((c) => c.mountConsole()).catch(() => {});
  await adoptSetupGame();
  const splash = startSplash();
  installTelemetry("main");
  installRenderWatch("main");
  const [m, eb, fb, toasts] = await Promise.all([
    import("./App"), import("./ui/ErrorBoundary"), import("./screens/settings/Feedback"), import("./ui/toast"), splash,
  ]);
  // App draws its own whole-window boundary; this one catches App itself failing before it gets there, so it brings
  // the feedback form and toasts its "Tell me" button needs
  const lastResort = <><eb.ErrorBoundary where={t("Feedback")} quiet><fb.FeedbackHost /></eb.ErrorBoundary><toasts.Toasts /></>;
  createRoot(root()).render(
    <StrictMode><eb.ErrorBoundary where="gachamod" whole extra={lastResort}><m.App /></eb.ErrorBoundary></StrictMode>,
  );
}

void boot().catch((e: unknown) => console.error("start", e));
