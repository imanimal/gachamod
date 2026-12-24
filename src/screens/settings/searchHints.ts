// The settings search's hint text moves through a few things people look for ("Try Hotkeys"), a calm change every few
// seconds, and rests after two rounds. A click in the field, a key or text stops it, and someone who has used the search a
// few times only sees "Search settings". Owner: SETTINGS/AI area.
import { useCallback, useEffect, useRef, useState, type RefObject } from "react";
import { t } from "../../lib/i18n";

const WORDS_MS = 4200, FADE_MS = 260;
/** Rounds through the words before the hint rests. */
const ROUNDS = 2;
/** Used this often, someone knows the search. */
const KNOWN = 3;
const USED_KEY = "gm.settings.searched";
const timesUsed = () => { try { return Number(localStorage.getItem(USED_KEY)) || 0; } catch { return 0; } };

const REST = t("Search settings");
/** Settings people come for, by the names they have here, so each one finds something. */
const WORDS = [t("Text size"), t("Hotkeys"), t("Mods folders"), t("Language")];

export function useSearchHint(field: RefObject<HTMLElement | null>, query: string) {
  const [word, setWord] = useState(REST);
  const [fading, setFading] = useState(false);
  const used = useRef(false);
  const use = useCallback(() => {
    if (used.current) return;
    used.current = true;
    setFading(false);
    setWord(REST);
  }, []);
  // a search counts once a visit
  const counted = useRef(false);
  useEffect(() => {
    if (!query.trim()) return;
    use();
    if (counted.current) return;
    counted.current = true;
    try { localStorage.setItem(USED_KEY, String(timesUsed() + 1)); } catch { /* storage off */ }
  }, [query, use]);
  // the screen puts the focus in the field by itself, so the focus alone doesn't count as using it
  useEffect(() => {
    const el = field.current;
    if (!el) return;
    el.addEventListener("pointerdown", use);
    el.addEventListener("keydown", use);
    return () => { el.removeEventListener("pointerdown", use); el.removeEventListener("keydown", use); };
  }, [field, use]);
  useEffect(() => {
    if (timesUsed() >= KNOWN || document.documentElement.dataset.motion === "reduced") return;
    const list = [...WORDS.map((w) => t("Try \"{word}\"", { word: w })), REST];
    let n = 0, fade = 0;
    const id = window.setInterval(() => {
      if (used.current || n >= list.length * ROUNDS) { window.clearInterval(id); return; }
      if (document.visibilityState !== "visible") return;
      setFading(true);
      fade = window.setTimeout(() => { if (!used.current) setWord(list[n++ % list.length]!); setFading(false); }, FADE_MS);
    }, WORDS_MS);
    return () => { window.clearInterval(id); window.clearTimeout(fade); };
  }, []);
  return { word, fading };
}
