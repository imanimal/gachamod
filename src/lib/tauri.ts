// The one place the UI touches Tauri. Outside Tauri (plain `npm run dev` in a browser) calls go to the
// in-memory demo backend instead, so the UI can be worked on and tested without the Rust side.
import { useEffect, useState } from "react";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { trackCall } from "./activity";
import { callEnded, callStarted, noteProgress } from "./progress";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** This window is the menu shown over a running game (src-tauri overlay.rs), or its demo at #overlay in a browser. */
export const isMenuWindow = (): boolean => typeof window !== "undefined" && (window.location.hash === "#overlay"
  || (window as unknown as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata?.currentWindow?.label === "overlay");

type Handler = (args: Record<string, unknown>) => unknown | Promise<unknown>;
const demo: Record<string, Handler> = {};

/** Register demo handlers used when running outside Tauri. */
export function registerDemo(handlers: Record<string, Handler>) { Object.assign(demo, handlers); }
/** What each demo call waits for before it answers, null for nothing (lib/demo/slow.ts). */
let pace: ((cmd: string) => Promise<void> | null) | null = null;
export function paceDemo(f: NonNullable<typeof pace>) { pace = f; }

/** What hears about every call (usage counts and the log, lib/telemetry.ts). */
let watcher: { ran: (cmd: string, args: Record<string, unknown>) => void; failed: (cmd: string, e: unknown) => void } | null = null;
export function watchCalls(w: NonNullable<typeof watcher>) { watcher = w; }

/** A finished call, for the console (src/dev/console): how long it took and what came back or went wrong. */
export interface CallDone { cmd: string; args: Record<string, unknown>; ms: number; ok: boolean; result?: unknown; error?: unknown }
const callDone = new Set<(c: CallDone) => void>();
/** An argument they never see, since it would go out with the next report (lib/feedback.ts): a pasted API key, and
 *  GameBanana's pairing link, whose key opens the player's Remote Install queue. */
const SECRET_ARG: Record<string, string> = { ai_key_set: "key", gb_remote_pair: "url" };
export function onCallDone(f: (c: CallDone) => void): () => void { callDone.add(f); return () => { callDone.delete(f); }; }

/** Run a backend command. Each one is noted in lib/activity.ts while it runs, so a slow one shows what it is. */
export function call<T>(cmd: string, args: InvokeArgs = {}): Promise<T> {
  return watched(cmd, args as Record<string, unknown>, () => run<T>(cmd, args));
}

/** Run a command that takes bytes (an image) as the raw request body, with its other arguments as headers, so the
 *  bytes don't become a JSON array of numbers. Each header value is percent-encoded and the command decodes it.
 *  Outside Tauri the demo handler gets `{ ...headers, data }`. The call log and telemetry see the headers and the
 *  byte count, never the bytes. */
export function callRaw<T>(cmd: string, data: Uint8Array, headers: Record<string, string>): Promise<T> {
  return watched(cmd, { ...headers, bytes: data.length }, () => runRaw<T>(cmd, data, headers));
}

function watched<T>(cmd: string, args: Record<string, unknown>, start: () => Promise<T>): Promise<T> {
  watcher?.ran(cmd, args);
  hearProgress();
  callStarted(cmd);
  const p = trackCall(cmd, start().finally(() => callEnded(cmd)), args);
  if (watcher) p.catch((e) => watcher?.failed(cmd, e));
  if (callDone.size) {
    const t0 = performance.now();
    const hide = SECRET_ARG[cmd];
    const shown = hide ? { ...args, [hide]: "(hidden)" } : args;
    const tell = (c: Omit<CallDone, "cmd" | "args" | "ms">) => callDone.forEach((f) => f({ cmd, args: shown, ms: performance.now() - t0, ...c }));
    p.then((result) => tell({ ok: true, result }), (error) => tell({ ok: false, error }));
  }
  return p;
}

// how far long commands are (gacha-core progress.rs), heard once for every window
let hearing = false;
function hearProgress() {
  if (hearing) return;
  hearing = true;
  void listen<{ key: string; value: number; done?: number | null; total?: number | null }>("work-progress", (p) => noteProgress(p.key, p.value, p.done, p.total));
}

async function run<T>(cmd: string, args: InvokeArgs): Promise<T> {
  if (inTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  const h = demo[cmd];
  if (!h) throw new Error(`No demo handler for ${cmd}`);
  const slowed = pace?.(cmd);
  if (slowed) await slowed;
  return (await h(args as Record<string, unknown>)) as T;
}

async function runRaw<T>(cmd: string, data: Uint8Array, headers: Record<string, string>): Promise<T> {
  if (inTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    // header values must be Latin-1
    const sent = Object.fromEntries(Object.entries(headers).map(([k, v]) => [k, encodeURIComponent(v)]));
    return invoke<T>(cmd, data, { headers: sent });
  }
  const h = demo[cmd];
  if (!h) throw new Error(`No demo handler for ${cmd}`);
  const slowed = pace?.(cmd);
  if (slowed) await slowed;
  return (await h({ ...headers, data })) as T;
}

type Unlisten = () => void;
const demoListeners = new Map<string, Set<(p: unknown) => void>>();

export async function listen<T>(event: string, cb: (payload: T) => void): Promise<Unlisten> {
  if (inTauri()) {
    const { listen: l } = await import("@tauri-apps/api/event");
    return l<T>(event, (e) => cb(e.payload));
  }
  // each listen gets its own entry, like Tauri's, so unlistening one never removes another with the same callback
  const set = demoListeners.get(event) ?? new Set();
  const h = (p: unknown) => cb(p as T);
  set.add(h);
  demoListeners.set(event, set);
  return () => set.delete(h);
}

/** A listener's unlisten, usable before the listener is in place: called early, it removes the listener as soon as
 *  it arrives (an effect cleaned up before `listen` resolved would otherwise leave it running). */
export function held(p: Promise<Unlisten>): Unlisten {
  let gone = false, off: Unlisten | undefined;
  p.then((u) => { if (gone) u(); else off = u; }).catch(() => {});
  return () => { gone = true; off?.(); off = undefined; };
}

/** Demo backend: emit an event to listeners. */
export function demoEmit(event: string, payload: unknown) {
  demoListeners.get(event)?.forEach((cb) => cb(payload));
}

export async function windowAction(action: "minimize" | "toggleMaximize" | "close" | "startDragging") {
  if (!inTauri()) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  await w[action]();
}

/** Whether the window fills the screen, however it got there (its button, a double-click, Win+Up, dragging it to the top). */
export function useMaximized(): boolean {
  const [big, setBig] = useState(false);
  useEffect(() => {
    if (!inTauri()) return;
    let on = true;
    const look = () => { void import("@tauri-apps/api/window").then((w) => w.getCurrentWindow().isMaximized()).then((v) => { if (on) setBig(v); }).catch(() => { /* the button keeps the state it shows */ }); };
    look();
    window.addEventListener("resize", look);
    return () => { on = false; window.removeEventListener("resize", look); };
  }, []);
  return big;
}
