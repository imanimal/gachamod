// The language list, in Settings, at the first start and in gachamod setup. Each language is named in itself, so
// someone who can't read the current one still finds theirs. Picking one reloads the window in it.
import { LANGS, langChoice, setLangChoice, systemLang, t, type LangChoice } from "../lib/i18n";
import { Select } from "./kit";

/** `save` keeps the pick somewhere besides this window (the app's settings). */
export function LanguagePicker({ save }: { save?: (v: LangChoice) => Promise<void> | void }) {
  const sys = LANGS.find((l) => l.id === systemLang())!;
  const options: Array<{ value: LangChoice; label: string }> = [
    { value: "auto", label: t("Match Windows ({language})", { language: sys.name }) },
    ...LANGS.map((l) => ({ value: l.id, label: l.name })),
  ];
  return <Select<LangChoice> value={langChoice()} options={options} title={t("Language")} onChange={(v) => setLangChoice(v, save)} />;
}
