// What the menu over the game does when the game says who is on screen. Owner: INGAME area.

/** `touched`: the player has moved in the menu since it opened. `swapped`: one character is alone on screen who wasn't there
 *  before. `first`: the game's first sure answer since the menu opened. `held`: a pick is on its way, a mod's details are open or a
 *  search is typed. */
interface Heard { touched: boolean; swapped: boolean; first: boolean; held: boolean }

/** "order": the characters on screen go to the top of the list and nothing else moves. "go": the menu goes to them as well.
 *  The first answer always sets the order: what stood there before was only the last known one, and a click made in the second
 *  it takes mustn't keep a wrong list. After it, the list stays still under the player until they swap characters. */
export function follow({ touched, swapped, first, held }: Heard): "stay" | "order" | "go" {
  if (!touched) return "order";
  if (swapped && !held) return "go";
  return first ? "order" : "stay";
}
