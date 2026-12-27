// What the Play button is right now, and which press on it counts. Apart from the button (PlayButton.tsx), so it can be tested
// without one. Owner: HOME/PROFILES area.
import { t } from "../../lib/i18n";
import type { IconName } from "../../ui/Icon";

/** `hung`: doesn't respond, or is still open after Stop. */
export type Doing = "play" | "launching" | "running" | "hung" | "stopping";
export interface Facts {
  running: boolean;
  /** The backend says it doesn't respond (launch/stop.rs). */
  hung: boolean;
  launching: boolean;
  /** Stop, End task or Cancel is at work. */
  stopping: boolean;
  /** Asked to close, and still there. */
  stays: boolean;
}
export const doingOf = (f: Facts): Doing => (f.stopping ? "stopping" : f.running ? (f.hung || f.stays ? "hung" : "running") : f.launching ? "launching" : "play");

/** The word on the button. It names what a press does. */
export function wordOf(d: Doing): string {
  return { play: t("Play"), launching: t("Cancel"), running: t("Stop"), hung: t("End task"), stopping: t("Stopping") }[d];
}
export const ICON: Record<Doing, IconName> = { play: "play", launching: "x", running: "stop", hung: "stop", stopping: "stop" };

/** Since when a button is what it is. */
export interface Since { game: string; doing: Doing; at: number }
/** A press this soon after the button became another one was meant for the one before: the second half of a double click on Play would
 *  cancel the start. */
export const SETTLE_MS = 700;
/** Another game, or a button that just appeared, was that all along. */
export const sinceWhen = (was: Since | null, game: string, doing: Doing, now: number): Since =>
  (was?.game !== game ? { game, doing, at: -Infinity } : was.doing === doing ? was : { game, doing, at: now });
export const pressCounts = (s: Since | null, now: number) => !s || now - s.at >= SETTLE_MS;
