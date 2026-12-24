import { Fragment, useEffect, useRef, useState, type CSSProperties, type HTMLAttributes } from "react";
import { reducedMotion } from "./pictures";

const words = (text: string, from: number) => text.split(" ").map((w, i) => (
  <Fragment key={i}>{i > 0 && " "}<span className="w"><span style={{ "--i": from + i } as CSSProperties}>{w}</span></span></Fragment>
));

/** A title whose words slide up out of their own masks when its screen comes in ([data-reveal], arrive.ts). Once it has
 *  arrived it's plain text again: words in boxes of their own make a ragged highlight when you select them.
 *  `lines`: its lines, or one text that wraps. `beats`: the beat each line starts on. */
export default function Title({ as: Tag = "h2", lines, beats = [0], className = "display", ...rest }: {
  as?: "h1" | "h2" | "h3"; lines: string | string[]; beats?: number[];
} & HTMLAttributes<HTMLHeadingElement>) {
  const [plain, setPlain] = useState(reducedMotion);
  const el = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    const screen = el.current!.closest("[data-reveal]");
    let id = 0;
    const settle = () => {
      // not under a selection somebody is making
      const s = getSelection();
      if (s && !s.isCollapsed && s.containsNode(el.current!, true)) { id = window.setTimeout(settle, 400); return; }
      setPlain(true);
    };
    screen?.addEventListener("arrived", settle);
    return () => { screen?.removeEventListener("arrived", settle); clearTimeout(id); };
  }, []);
  const rows = typeof lines === "string" ? [lines] : lines;
  return (
    <Tag ref={el} className={className} {...rest}>
      {rows.map((row, i) => <Fragment key={i}>{i > 0 && <br />}{plain ? row : words(row, beats[i] ?? beats[0])}</Fragment>)}
    </Tag>
  );
}
