// Names people give their mods and files are often one long word: "SummerNahida", "Coat_NoMask_P". A word of at least `from`
// letters breaks where a new one starts in it, before it breaks anywhere.
import { Fragment, type ReactNode } from "react";

/** Where a long word may break: before a capital after a small letter, and after _, - and / between letters. */
export function breaks(s: string, from = 12): string[] {
  const out = [""];
  for (const word of s.split(/(\s+)/)) {
    const [first = "", ...rest] = word.length < from ? [word] : word.split(/(?<=\p{Ll})(?=\p{Lu})|(?<=[\p{L}\p{N}][_\-/])(?=[\p{L}\p{N}])/u);
    out[out.length - 1] += first;
    out.push(...rest);
  }
  return out;
}
export const wordBreaks = (s: string, from?: number): ReactNode => { const parts = breaks(s, from); return parts.length < 2 ? s : parts.map((p, i) => <Fragment key={i}>{i > 0 && <wbr />}{p}</Fragment>); };
