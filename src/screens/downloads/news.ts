// What the downloads do by themselves, said once: the ones left from the last time go on, and a site that doesn't answer
// makes all of its downloads wait (one message for all of them). On Downloads the rows say so. Owner: ONLINE area.
import { queue, type QueueItem } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { currentRoute, onRoute } from "../../lib/store";
import { showDownloads } from "../../lib/toastGo";
import { splashOver } from "../../splash/splash";
import { dismissToast, toast } from "../../ui/toast";
import { getQueue, subscribeQueue } from "../browse/useQueue";
import { watchLandings } from "./landing";
import { firstPage } from "../first/state";

/** The sites that downloads wait for now. */
export const sitesDown = (items: QueueItem[]) => new Set(items.flatMap((i) => (i.state === "waiting" && !i.paused && i.offline ? [i.offline] : [])));

/** The messages up: they go once Downloads opens, where the rows say the same. */
const up = new Set<number>();
/** Shows a message with "Show", unless Downloads is on screen, or the first start, which shows its downloads itself. */
async function say(text: string) {
  // messages show once the opening is over, and small downloads can be in by then
  await splashOver;
  const to = showDownloads(), { running, waiting } = getQueue().summary;
  if (!to || firstPage() || !(running + waiting)) return;
  const id: number = toast(text, "info", { ...to, label: t("Show") }, undefined, { onEnd: () => up.delete(id) });
  up.add(id);
}

export function watchDownloadNews(): () => void {
  let down = new Set<string>();
  const landings = watchLandings();
  void queue.fromLastTime().then((n) => { if (n) return say(tn(n, "{n} download goes on from last time", "{n} downloads go on from last time")); }).catch(() => {});
  const news = subscribeQueue(() => {
    const now = sitesDown(getQueue().items);
    for (const site of now) if (!down.has(site)) void say(t("No connection to {site}. The downloads go on by themselves when it's back", { site }));
    down = now;
  });
  const route = onRoute(() => { if (currentRoute().view === "downloads") for (const id of up) dismissToast(id); });
  return () => { landings(); news(); route(); };
}
