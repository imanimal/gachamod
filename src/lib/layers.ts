// What is on top of the page, for everything that acts on "the open thing": keys, the controller, the search key.
// Owner: SHELL area.

/** The layer on top: an open window, menu or viewer, else the screen. */
export function topLayer(): ParentNode {
  const layers = [...document.querySelectorAll<HTMLElement>(".lightbox, .overlay, .popover")];
  return layers[layers.length - 1] ?? document.querySelector(".app .view") ?? document;
}

/** The search field "/" and a controller's Y go to: the one of the layer on top (the screen's when nothing is open). */
export function searchField(): HTMLInputElement | null {
  const field = topLayer().querySelector<HTMLInputElement>('input[type="search"], .fbox input');
  return field && field.offsetParent !== null ? field : null;
}
