// The mods the first start shows while the mod loader comes in: well liked character mods in full clothes, picked by eye
// (docs/brand/mods.mjs, whose list these are from) so nobody's first look at gachamod is a surprise. scripts/first-mods.mjs installs each
// of them for real, the ones after the third too: they go in whole, without a question or a second mod, for the game as it is now. Run it
// before a release. What they are called, their pictures and files come from GameBanana when they show; one that got a content rating since
// stays out.
// Owner: BROWSE area.
import { library, type GameId } from "../../lib/api";
import { adultView, isAdult } from "../../lib/adult";
import { bestFile, imageAt, modPage, type GbMod } from "../../lib/gamebanana";
import { recommend } from "../../lib/recommend";

export const PICKS: Record<GameId, number[]> = {
  gi: [554446, 489409, 570134, 482033],
  hsr: [562299, 572142, 547745, 665995, 698664],
  zzz: [675945, 563440, 593362, 565408],
  ww: [735544, 572343, 623652],
  ef: [653023, 749333, 656548],
  hi3: [628928, 573902, 638839, 523829, 676670],
  sp: [761882, 760760, 761445],
  nte: [675051, 677121, 685300, 681278],
  pgr: [722843, 733648, 751235, 723459],
  p5x: [720533, 694220, 694217],
  gf2: [565873, 583287, 566400],
  idv: [610387, 610948],
};
export const STARTERS = 3;

/** Up to `want` of a game's picks that GameBanana still has, with a file to install, without a rating, and that aren't here already. */
export async function firstPicks(game: GameId, want: number, signal: AbortSignal): Promise<GbMod[]> {
  const out: GbMod[] = [];
  const here = new Set((await library.list(game).catch(() => [])).map((m) => m.source?.modId));
  const ids = (PICKS[game] ?? []).filter((id) => !here.has(id));
  while (ids.length && out.length < want) {
    const got = await Promise.all(ids.splice(0, want - out.length).map((id) => modPage(id, signal).catch(() => null)));
    out.push(...got.filter((m): m is GbMod => !!m && !m.ratings?.length && !isAdult(m) && !!bestFile(m)));
  }
  return out;
}
/** One of the cards. */
export interface Offer { id: number; name: string; by: string; pic: string }
/** Three mods for a game. `mine`: its library has mods, so they are the first of For you, the page "See all" opens; the picks above
 *  when that finds nothing or GameBanana doesn't answer. */
export async function starters(game: GameId, mine: boolean, signal: AbortSignal): Promise<{ mine: boolean; mods: Offer[] }> {
  if (mine) {
    // nothing that would be blurred: this page isn't where anybody looks for that
    const cards = (await recommend(game, { limit: 24, signal }).catch(() => [])).filter((c) => adultView(c) === "show").slice(0, STARTERS);
    if (cards.length) return { mine, mods: cards.map((c) => ({ id: c.id, name: c.name, by: c.submitter?.name ?? "", pic: imageAt(c.image, 530) ?? "" })) };
  }
  const mods = await firstPicks(game, STARTERS, signal);
  return { mine: false, mods: mods.map((m) => ({ id: m.id, name: m.name, by: m.submitter?.name ?? "", pic: imageAt(m.images[0] ?? m.image, 530) ?? "" })) };
}
