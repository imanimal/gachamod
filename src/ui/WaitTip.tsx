// One tip under a wait that takes long, for something to read meanwhile (splash/tips.ts has the list and the odds).
// Under the start's own wait it comes once the opening is over; anywhere else after a second and a half, so a short
// wait never flashes one. Owner: UI kit.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { splashOver } from "../splash/splash";
import { pickTip, startTip, tipNodes, type Tip } from "../splash/tips";

const AFTER_MS = 1500;

export function WaitTip({ start }: { start?: boolean }) {
  const [tip, setTip] = useState<Tip | null>(null);
  const line = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (start) {
      let live = true;
      void splashOver.then(() => { if (live) setTip(startTip()); });
      return () => { live = false; };
    }
    const timer = window.setTimeout(() => setTip(pickTip()), AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [start]);
  useLayoutEffect(() => { if (tip) line.current?.replaceChildren(...tipNodes(tip)); }, [tip]);
  return tip && <p ref={line} className="wait-tip" />;
}
