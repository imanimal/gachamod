// GameBanana's Remote Install: a mod queued from GameBanana's site (on a phone, say) installs here while gachamod
// runs. Pairing keeps a member id and key in Rust (gb_account.rs, Remote Install section), from the site's
// "Enroll & Pair" link (gachamod://rdl/...) or in one click while signed in. GameBanana can't tell gachamod a mod was
// queued, so a paired gachamod reads the queue every minute and when its window comes forward. Unpairing stops it.
// Owner: ACCOUNT area.
import { useSyncExternalStore } from "react";
import { errorText } from "./api";
import { t } from "./i18n";
import { call, listen } from "./tauri";
import { toast } from "../ui/toast";

export interface RemoteState { paired: boolean; member: number | null }

let state: RemoteState = { paired: false, member: null };
const subs = new Set<() => void>();
function set(s: RemoteState) { state = s; subs.forEach((f) => f()); }

let started = false;
function start() {
  if (started) return;
  started = true;
  call<RemoteState>("gb_remote_state").then(set).catch(() => {});
  void listen<RemoteState>("gb-remote", set);
}

export const useRemoteInstall = () => useSyncExternalStore((f) => { start(); subs.add(f); return () => { subs.delete(f); }; }, () => state);

/** A pairing link from GameBanana's "Enroll & Pair" button. */
export const isPairingLink = (url: string) => /^gachamod:(\/\/)?rdl(\/|%2f)/i.test((url ?? "").trim());

/** The member id in a pairing link ("?" when it has none, and then Rust refuses the link). */
export const pairingMember = (url: string) => /rdl(?:\/|%2f)+(\d+)/i.exec(url)?.[1] ?? "?";

/** Pair from such a link. Only after askPairing said yes: any web page can send one. */
export async function pairFromLink(url: string) {
  try {
    set(await call<RemoteState>("gb_remote_pair", { url }));
    toast(t("Paired with GameBanana. Mods you send with Remote Install now install here"));
  } catch (e) { toast(errorText(e), true); }
}

/** Pair with the signed-in GameBanana member (the Settings row shows it, so no toast). */
export async function pairRemote() {
  try {
    set(await call<RemoteState>("gb_remote_enroll"));
  } catch (e) { toast(errorText(e), true); }
}

export async function unpairRemote() {
  try { set(await call<RemoteState>("gb_remote_unpair")); } catch (e) { toast(errorText(e), true); }
}

const EVERY_MS = 60_000;

/** Read the queue while paired and hand each link to `open` (the same path as a 1-click link). Returns a stop. */
export function watchRemoteQueue(open: (url: string) => void): () => void {
  start();
  let busy = false;
  const check = async () => {
    if (!state.paired || busy) return;
    busy = true;
    try { for (const url of await call<string[]>("gb_remote_queue")) open(url); }
    catch { /* offline or GameBanana down: the next check tries again */ }
    finally { busy = false; }
  };
  const timer = window.setInterval(() => void check(), EVERY_MS);
  const onFocus = () => void check();
  window.addEventListener("focus", onFocus);
  // pairing starts the first check at once
  const onState = () => void check();
  subs.add(onState);
  void check();
  return () => { window.clearInterval(timer); window.removeEventListener("focus", onFocus); subs.delete(onState); };
}
