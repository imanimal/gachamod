// What people wrote on GameBanana, in the player's language (lib/translate.ts): a text, cleaned HTML, and the line that says so
// with the way back to the author's words. Owner: BROWSE area.
import { useEffect, useState, type HTMLAttributes, type Ref } from "react";
import { Button } from "./kit";
import { Icon } from "./Icon";
import { t } from "../lib/i18n";
import { canTranslate, HOME, languageName, translateEnglishPref, translatePref, useLanguageState, useTranslated, useTranslatedHtml } from "../lib/translate";

/** An author's text. */
export const Tr = ({ text }: { text: string }) => <>{useTranslated(text)}</>;

/** An author's HTML, cleaned before (sanitizeHtml). */
export function TrHtml({ html, box, ...rest }: { html: string; box?: Ref<HTMLDivElement> } & HTMLAttributes<HTMLDivElement>) {
  return <div ref={box} {...rest} dangerouslySetInnerHTML={{ __html: useTranslatedHtml(html) }} />;
}

/** Over a page whose texts are in another language: what they are in, and the author's words or the translation. */
export function TranslatedLine({ from, both, original, setOriginal }: { from: string | null; both: boolean; original: boolean; setOriginal: (v: boolean) => void }) {
  const on = translatePref.use(), english = translateEnglishPref.use(), state = useLanguageState(from);
  // which language is on its way is known a moment later
  const [slow, setSlow] = useState(false);
  useEffect(() => { setSlow(false); const timer = window.setTimeout(() => setSlow(true), 400); return () => window.clearTimeout(timer); }, [from]);
  if (!from || !canTranslate()) return null;
  const language = languageName(from), asks = !on || (from === "en" && !english);
  const turnOn = () => { if (!on) void translatePref.set(true); if (from === "en") void translateEnglishPref.set(true); setOriginal(false); };
  if (asks) return <Line text={t("In {language}", { language })} label={t("Translate")} tip={t("Translates pages like this from now on. It happens on this PC")} run={turnOn} />;
  if (original) return <Line text={both ? t("Also in {language}", { language }) : t("In {language}", { language })} label={state?.at === "ready" ? t("Show translation") : t("Translate")} run={() => setOriginal(false)} />;
  if (state?.at === "none") return <p className="gb-tr hint">{t("In {language}, which gachamod can't translate yet", { language })}</p>;
  if (state?.at === "failed") return <Line text={t("In {language}. Couldn't load the translation", { language })} label={t("Try again")} run={state.again} />;
  // nothing counts while the files only come from the disk
  if (state?.at === "loading") return state.part > 0 ? <p className="gb-tr hint" role="status">{t("Getting {language} ready for translating, only this once ({pct}%)", { language, pct: Math.round(state.part * 100) })}</p> : null;
  // short texts may all be known already, and then nothing is loaded at all
  if (!state && !slow) return null;
  return <Line text={t("Translated from {language}", { language })} label={t("Show original")} run={() => setOriginal(true)} />;
}

function Line({ text, label, tip, run }: { text: string; label: string; tip?: string; run: () => void }) {
  return <p className="gb-tr hint" lang={HOME}><Icon name="web" /><span>{text}</span><Button size="sm" variant="ghost" title={tip} onClick={run}>{label}</Button></p>;
}
