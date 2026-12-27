// Which language a text on GameBanana is in, told by its letters and, for the languages that share the Latin ones, by the little
// words every sentence has. As Mozilla names them ("zh-Hans"). Owner: BROWSE area.
const HAN = /\p{Script=Han}/gu, KANA = /[\p{Script=Hiragana}\p{Script=Katakana}]/gu, LETTER = /\p{L}/gu;
const SCRIPTS: Array<[RegExp, string]> = [[/\p{Script=Hangul}/gu, "ko"], [/\p{Script=Cyrillic}/gu, "ru"], [/\p{Script=Thai}/gu, "th"], [/\p{Script=Arabic}/gu, "ar"], [/\p{Script=Hebrew}/gu, "he"],
  [/\p{Script=Greek}/gu, "el"], [/\p{Script=Devanagari}/gu, "hi"]];
const count = (s: string, re: RegExp) => s.match(re)?.length ?? 0;
/** Common characters that only one of the two ways of writing Chinese has. */
const TRADITIONAL = /[體開關說這個們國會學時來為與無過還進選擇換鍵圖檔點擊顯隱頭髮裝鏡視動們請後發]/gu, SIMPLIFIED = /[体开关说这个们国会学时来为与无过还进选择换键图档点击显隐头发装镜视动请后]/gu;

/** The language of a text. "latin": letters many languages share (latinOf tells more of a longer one). null: nothing to read.
 *  `japanese`: the page it's on is, so characters alone are too. */
export function languageOf(text: string, japanese = false): string | null {
  const all = count(text, LETTER), kana = count(text, KANA), han = count(text, HAN);
  if (!all) return null;
  // one of these letters says as much as a whole Latin word
  if (kana + han >= Math.max(1, all / 8)) {
    if (japanese || kana >= Math.max(1, (kana + han) / 12)) return "ja";
    return count(text, TRADITIONAL) > count(text, SIMPLIFIED) ? "zh-Hant" : "zh-Hans";
  }
  for (const [re, l] of SCRIPTS) if (count(text, re) >= Math.max(2, all / 5)) return l === "ru" && /[іїєґ]/i.test(text) ? "uk" : l;
  return all < 2 ? null : "latin";
}

const LITTLE: Record<string, string> = {
  en: "the and to of is in for you it this that with on are not be if can or your have from will",
  es: "el la los las de que y en un una es para con no se por del al lo como más pero este esta su",
  pt: "o a os as de que e em um uma é para com não se por do da no na mais mas este esta você seu",
  fr: "le la les de des et en un une est pour avec ne pas que qui dans sur du au ce cette vous il plus",
  de: "der die das und ist nicht ein eine mit für auf den dem zu von im sich auch wenn sie ich es wird oder",
  it: "il la le di che e in un una è per con non si del della sono come più ma questo questa gli nel",
  id: "yang dan di ke dari ini itu untuk dengan tidak ada pada akan bisa saya anda atau juga jika karena",
  vi: "và của là có không cho được này các một trong với để khi người bạn đã những từ như",
  pl: "i w nie na się z do to jest że o jak ale po co tak za od przez dla są być lub oraz jeśli",
  tr: "ve bir bu için ile de da ne var çok daha ama gibi olarak kadar olan değil sonra eğer veya",
  nl: "de het een en van is in op te dat die voor met niet zijn aan er ook als maar om je bij of",
};
const SETS = Object.entries(LITTLE).map(([l, w]) => [l, new Set(w.split(" "))] as const);

/** The language of a longer text in Latin letters, when its little words are clearly those of one. */
export function latinOf(text: string): string | null {
  const words = text.toLowerCase().match(/\p{L}+/gu) ?? [];
  if (words.length < 8) return null;
  const hits = SETS.map(([l, set]) => [l, words.filter((w) => set.has(w)).length] as const).sort((a, b) => b[1] - a[1]);
  const [first, second] = hits as [readonly [string, number], readonly [string, number]];
  return first[1] >= Math.max(3, words.length * 0.12) && first[1] >= second[1] * 1.25 ? first[0] : null;
}

/** How much a text says, in Latin letters: a character stands for about two and a half. */
export const sizeOf = (text: string) => count(text, LETTER) + 1.5 * (count(text, HAN) + count(text, KANA));
