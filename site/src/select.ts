/** Marks the hero while some of its text is selected (".selecting"): its text blends with the liquid metal behind it, and
 *  a highlight blended with it would change colour too. */
export function watchSelection(): () => void {
  const onChange = () => {
    const s = getSelection(), hero = document.getElementById("top");
    hero?.classList.toggle("selecting", !!s && !s.isCollapsed && s.containsNode(hero, true));
  };
  document.addEventListener("selectionchange", onChange);
  return () => document.removeEventListener("selectionchange", onChange);
}
