// Short forms players type in a search: a kind of mod ("cissia bh" is a bottom heavy Cissia) or a character's nickname
// ("s11"). Authors mostly write them out, so Browse asks GameBanana for both, and the search in Mods takes either. Picked by
// counting the names of 27,000 mods and what players write in the comments: only ones people use, with one meaning. A
// nickname counts in its own game only ("mc" is the Rover in one and the Traveler in another).
const EVERY: Record<string, string> = {
  bh: "bottom heavy", th: "top heavy", jk: "school uniform", vks: "virgin killer",
  fgo: "fate", fe: "fire emblem", sao: "sword art online", ba: "blue archive", al: "azur lane", hsr: "star rail", hi3: "honkai impact", pgr: "gray raven", wuwa: "wuthering waves",
};
const IN_GAME: Record<string, Record<string, string>> = {
  gi: { hutao: "hu tao", arle: "arlecchino", mav: "mavuika", neuv: "neuvillette", ei: "raiden", childe: "tartaglia", tartaglia: "childe", mc: "traveler" },
  hsr: { sw: "silver wolf", rm: "ruan mei", bs: "black swan", tb: "trailblazer", mc: "trailblazer", hmc: "trailblazer", dhil: "imbibitor lunae", dhpt: "permansor terrae",
    therta: "the herta", m7: "march 7th", ff: "firefly", cas: "castorice", aven: "aventurine" },
  zzz: { s11: "soldier 11", s0: "soldier 0", sanby: "soldier 0 anby", ysg: "ye shunguang", zy: "zhu yuan", jd: "jane doe", yx: "yixuan" },
  ww: { sk: "shorekeeper", cart: "cartethyia", xly: "xiangli yao", cam: "camellya", phro: "phrolova", fleur: "fleurdelys", mc: "rover" },
  ef: { endmin: "endministrator", admin: "endministrator", mc: "endministrator", laeva: "laevatain" },
  nte: { mc: "zero" },
};
const WORD = /(?<![\p{L}\p{N}])[\p{L}\p{N}]{2,9}(?![\p{L}\p{N}])/gu;
const own = (table: Record<string, string> | undefined, word: string) => (table && Object.hasOwn(table, word) ? table[word] : undefined);

/** The searches for what was typed in a game: written out first, then as typed. One when there's nothing to write out. */
export function spellings(search: string, game?: string | null): string[] {
  const full = search.replace(WORD, (w) => own(game ? IN_GAME[game] : undefined, w.toLowerCase()) ?? own(EVERY, w.toLowerCase()) ?? w);
  return full === search ? [search] : [full, search];
}
/** Whether a text has every word of one of the searches (`spellings`). */
export const saysAll = (text: string, ways: string[]): boolean => { const t = text.toLowerCase(); return ways.some((w) => w.toLowerCase().split(/\s+/).every((x) => t.includes(x))); };
/** What a word can stand for in any game, each as its words. The mods it's looked up in are one game's. */
export const writtenOut = (word: string): string[][] => [own(EVERY, word), ...Object.values(IN_GAME).map((t) => own(t, word))].flatMap((x) => (x ? [x.split(" ")] : []));
