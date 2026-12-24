// The question before a link pairs gachamod with a GameBanana member. Any web page can hand gachamod such a link, and
// whoever's member id and key it holds can install mods here from then on, so it never pairs without a yes.
// OnlineOverlays asks through askPairing, which mounts itself on first use. Owner: ACCOUNT area.
import { useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { t } from "../../lib/i18n";
import { pairingMember } from "../../lib/remoteInstall";
import { Confirm } from "../../ui/kit";

interface Ask { member: string; answer: (yes: boolean) => void }

let current: Ask | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
let mounted = false;

/** Ask before pairing from `url`. True once the player says yes; false for Cancel, Esc or a click outside. */
export function askPairing(url: string): Promise<boolean> {
  if (!mounted) {
    mounted = true;
    const el = document.createElement("div");
    document.body.appendChild(el);
    createRoot(el).render(<Host />);
  }
  current?.answer(false);
  return new Promise((resolve) => { current = { member: pairingMember(url), answer: resolve }; emit(); });
}

const done = (yes: boolean) => { const a = current; current = null; emit(); a?.answer(yes); };

function Host() {
  const a = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => current);
  if (!a) return null;
  return (
    <Confirm danger title={t("Pair with GameBanana member {id}?", { id: a.member })} yes={t("Pair")} onYes={() => done(true)} onClose={() => done(false)}>
      <p>{t("Mods this member sends with Remote Install will then install here without asking.")}</p>
      <p>{t("Only pair if you just pressed Enroll & Pair on GameBanana yourself.")}</p>
    </Confirm>
  );
}
