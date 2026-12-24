// The look the page wears right now. It lives outside React: a change sets the colours on <html> once, and the moving
// background (Background.tsx), the liquid metal (Mark.tsx) and the metal buttons (metal.ts) blend over to it on their
// own frames.
import { DEFAULT_LOOK, stageVars, type Look } from "./games";
import { setMetalTint } from "./metal";

let now = DEFAULT_LOOK;
export const currentLook = () => now;

export function wear(look: Look) {
  if (look === now) return;
  now = look;
  const css = document.documentElement.style;
  for (const [name, value] of Object.entries(stageVars(look))) css.setProperty(name, value);
  setMetalTint(look.lid);
}
