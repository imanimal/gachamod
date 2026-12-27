// What a download that waits for a choice says: the same words in the message and over the window that asks (OnlineOverlays.tsx), and
// without the name on its row in Downloads, which has it above. Owner: BROWSE area.
import type { Candidate, QueueItem } from "../../lib/api";
import { t, tn } from "../../lib/i18n";

type Waiting = Extract<QueueItem, { state: "needsChoice" }>;
export interface Choice { candidates: Array<Pick<Candidate, "group">>; looks?: boolean; home?: boolean }
/** `mod`: which of the player's mods the files go into. `one`: versions of the same thing, and only one can go in. */
export type ChoiceKind = "mod" | "one" | "parts";

export function choiceKind(c: Choice): ChoiceKind {
  const group = c.candidates[0]?.group;
  return c.home ? "mod" : c.looks || (group !== undefined && c.candidates.every((x) => x.group === group)) ? "one" : "parts";
}

/** "Coat has 3 versions. Pick one". */
export function choiceWords(name: string, c: Choice): string {
  const kind = choiceKind(c), n = c.candidates.length;
  return kind === "mod" ? t("Which of your mods is {name} for?", { name })
    : kind === "one" ? tn(n, "{mod} has {n} version. Pick one", "{mod} has {n} versions. Pick one", { mod: name })
    : tn(n, "{mod} has {n} part. Pick what to install", "{mod} has {n} parts. Pick what to install", { mod: name });
}

/** The same under the mod's name, on its row in Downloads. */
export function choiceShort(c: Choice): string {
  const kind = choiceKind(c), n = c.candidates.length;
  return kind === "mod" ? t("Pick which of your mods this is for") : kind === "one" ? tn(n, "{n} version. Pick one", "{n} versions. Pick one") : tn(n, "{n} part. Pick what to install", "{n} parts. Pick what to install");
}

/** The words with the name for a row of the queue. */
export const choiceLine = (i: Waiting): string => choiceWords(i.req.meta.name || i.req.fileName || t("This archive"), i);

/** The button that opens the window, where the download has no name beside it. */
export const choiceButton = (kind: ChoiceKind | null): string => (kind === "mod" ? t("Pick the mod") : kind === "one" ? t("Pick a version") : t("Pick parts"));
export const choiceTip = (kind: ChoiceKind | null): string => (kind === "mod" ? t("This goes into one of your mods. Pick which one")
  : kind === "one" ? t("Only one of the versions in it can go in. Pick which one") : t("This download has several parts. Pick the ones to install"));
