// Card thumbnails the backend made after the list was read (previews.rs, make_thumbs_later). A card that came without
// one switches to it as it arrives, instead of loading the full picture until the next scan. Owner: LIBRARY area.
import { useSyncExternalStore } from "react";
import { library } from "./api";

const made = new Map<string, string>();
const subs = new Set<() => void>();
let listening = false;

function subscribe(f: () => void): () => void {
  if (!listening) {
    listening = true;
    // stays for the app's life: thumbnails made while no card listens are still wanted later
    library.onThumbs((list) => {
      for (const [preview, thumb] of list) made.set(preview, thumb);
      subs.forEach((s) => s());
    }).catch(() => { listening = false; });
  }
  subs.add(f);
  return () => { subs.delete(f); };
}

/** The thumbnail made for a local preview since the list was read, if there is one. */
export function useMadeThumb(preview: string | null | undefined): string | undefined {
  return useSyncExternalStore(subscribe, () => (preview ? made.get(preview) : undefined));
}
