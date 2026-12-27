// The first script: the stylesheets, and the start (splash/splash.ts), which holds the first screen until the app has its
// first page and then plays the opening. The rest comes with boot.tsx. Owner: SHELL area.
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
import "./styles/themes/sp.css";
import "./styles/themes/nte.css";
import "./styles/themes/ef.css";
import "./styles/themes/pp.css";
import "./styles/themes/hi3.css";
import "./styles/themes/dot.css";
import "./styles/themes/clay.css";
import "./styles/fun.css";
import { matchSheets } from "./lib/themeSheets";
import { appReady, keptGame, startSplash } from "./splash/splash";

// the look index.html painted: only its theme's CSS is matched from here on
matchSheets();
// a first start picks its game, and so its opening, in boot.tsx
if (keptGame()) startSplash();
void import("./boot").then((m) => m.boot()).catch((e: unknown) => {
  console.error("start", e);
  // the app's code didn't load or start: say so without it, instead of a loading line that never ends (drawing this
  // takes that line away, splash.ts). It's translated when the texts load
  const box = document.createElement("div"), title = document.createElement("h1"), text = document.createElement("p"), why = document.createElement("pre"), key = document.createElement("button");
  box.className = "nogame crashed";
  box.setAttribute("role", "alert");
  box.setAttribute("data-tauri-drag-region", "");
  box.style.cssText = "min-height:100vh;margin-top:0;justify-content:center";
  why.className = "crash-msg";
  why.textContent = String((e as Error)?.message ?? e);
  key.type = "button";
  key.className = "btn btn-primary";
  key.onclick = () => location.reload();
  const say = (t: (s: string) => string) => {
    title.textContent = t("gachamod hit an error");
    text.textContent = t("Reloading the window usually fixes it. Your files weren't touched.");
    key.textContent = t("Reload window");
  };
  say((s) => s);
  box.append(title, text, why, key);
  document.getElementById("root")!.replaceChildren(box);
  appReady();
  void import("./lib/i18n").then((m) => say(m.t)).catch(() => {});
});
