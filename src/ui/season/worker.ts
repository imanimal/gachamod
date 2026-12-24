// The seasonal scene's own thread: the window hands over the canvas, then says what changes (ui/Seasonal.tsx).
import type { StageMessage } from "./kit";
import { createStage } from "./stage";

let stage: ReturnType<typeof createStage> | null = null;
self.onmessage = (e: MessageEvent<StageMessage>) => {
  if (e.data.is === "canvas") stage = createStage(e.data.canvas, () => self.postMessage("gone"));
  else stage?.(e.data);
};
