// The opening for games without their own, and for every game with Interface animations off: the screen fades to the app
// as soon as there is one. Flat, like the Default theme. Owner: SHELL area.
import type { Intro } from "../types";

export const intro: Intro = {
  async play({ stage, drawn }) {
    await drawn;
    await stage.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 320, easing: "ease-out", fill: "forwards" }).finished;
  },
};
