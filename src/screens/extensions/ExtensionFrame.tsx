// An extension's page in a sandboxed frame, and the app's side of its API (lib/extension-bridge.js is the page's
// side). The two talk over a message port the page sends with the key it was served with, so a site the frame was
// sent to can't speak for the extension. Each call is checked against the package's permissions here (gate.ts for the
// ones that change something, acts.ts does them) and again in Rust. The frame gets the app's colours, takes its page's
// height, and passes the app's shortcuts and the controller through (lib/gamepad.ts setFrameNav). For whoever makes the
// package, it shows the page's script errors and refused calls. Owner: EXTENSIONS area.
import { useEffect, useRef, useState } from "react";
import { errorText, extensions as api, library, shell, type AppStatus, type GameState, type InstalledExt } from "../../lib/api";
import { held } from "../../lib/tauri";
import { onKeysChanged } from "../../ui/KeyEditor";
import { onPublish } from "../library/data";
import { setExtensionEnabled, usePageReloads } from "../../lib/extensions";
import { appKey } from "../../lib/extensionPerms";
import { moveFocusFrom, setFrameNav } from "../../lib/gamepad";
import { go, movedRoute, onApp, VIEWS, type Route, type View } from "../../lib/store";
import { subscribeTheme, THEME_TOKENS } from "../../lib/theme";
import { Button, Empty, Waiting } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { t } from "../../lib/i18n";
import { openLink, readBrowseLink } from "../browse/links";
import { install, readCharacters, readMods, readOptions, readPlayer, readProfiles, saveProfile, setMods, setOption, setOptions, useProfile } from "./acts";
import { Faults, type Fault } from "./Faults";
import { CHANGES, Line, mayChange, paceOf, takenAway, type How } from "./gate";

export type ExtSlotName = "characterTab" | "page" | "menu";
/** What a menu entry was opened on. */
export interface MenuContext { id: string; entry?: string | null; mods: Array<{ id: string; name: string; character: string | null; enabled: boolean }> }

interface Props {
  ext: InstalledExt;
  slot: ExtSlotName;
  game: GameState;
  character?: { name: string; owned: boolean } | null;
  menu?: MenuContext | null;
  /** The page asks to close the panel it's in. */
  onDone?: () => void;
}

/** The app's colours and fonts as the page should use them. */
function themeNow() {
  const cs = getComputedStyle(document.documentElement);
  const vars: Record<string, string> = {};
  for (const k of [...Object.keys(THEME_TOKENS), "--game-accent", "--game-on-accent"]) {
    const v = cs.getPropertyValue(k).trim();
    if (v) vars[k] = v;
  }
  return { scheme: document.documentElement.dataset.scheme === "light" ? "light" : "dark", vars };
}

/** How long a page has to say "ready" before it gets a way out. */
const READY_MS = 10_000;

/** The port each frame's page talks over, while it has one. */
const ports = new WeakMap<HTMLIFrameElement, MessagePort>();
// the controller moves into and out of extension frames through these
setFrameNav((frame, msg) => { ports.get(frame)?.postMessage({ type: "pad", ...msg }); });

export function ExtensionFrame({ ext, slot, game, character, menu, onDone }: Props) {
  const ref = useRef<HTMLIFrameElement>(null);
  const port = useRef<MessagePort | null>(null);
  const [faults, setFaults] = useState<Fault[]>([]);
  const [src, setSrc] = useState<{ url: string } | { html: string } | null>(null);
  const [height, setHeight] = useState(160);
  const [error, setError] = useState<string | null>(null);
  const [stuck, setStuck] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const m = ext.manifest!;
  const place = slot === "page" ? m.page : slot === "characterTab" ? m.characterTab : null;
  const entry = slot === "menu" ? menu?.entry ?? "" : place?.entry ?? "";
  const ctx = { extension: { id: ext.id, name: m.name, version: m.version }, slot, game: { id: game.id, name: game.name, short: game.short }, character: character ?? null,
    menu: menu?.id ?? null, mods: menu?.mods ?? [] };
  // what the page's messages are answered with: the package and the place as they are when a message comes
  const now = useRef({ ext, game, ctx, onDone });
  now.current = { ext, game, ctx, onDone };
  const ready = useRef(false);
  const reloads = usePageReloads();

  useEffect(() => {
    let live = true;
    setError(null);
    setSrc(null);
    setStuck(false);
    setFaults([]);
    ready.current = false;
    api.pageSource(ext.id, entry).then((s) => { if (live) setSrc(s); }).catch((e) => { if (live) setError(errorText(e)); });
    return () => { live = false; };
  }, [ext.id, entry, ext.manifest?.version, reloads, attempt]);

  // a page that never says "ready" gets a way out instead of a blank box
  useEffect(() => {
    if (!src) return;
    const t = window.setTimeout(() => { if (!ready.current) setStuck(true); }, READY_MS);
    return () => window.clearTimeout(t);
  }, [src]);

  const send = (msg: object) => port.current?.postMessage(msg);

  // a new game or character goes to the page as a new context
  useEffect(() => { if (ready.current) send({ type: "context", context: ctx, theme: themeNow() }); }, [game.id, character?.name, character?.owned, menu]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => subscribeTheme(() => { if (ready.current) requestAnimationFrame(() => send({ type: "theme", theme: themeNow() })); }), []);

  // the library changed, by the page itself, Undo or anything else: a page that shows mods or profiles reads them again.
  // The page hears only that, so it takes no permission
  useEffect(() => {
    let soon = 0;
    const tell = (g: string) => { if (g !== game.id) return; window.clearTimeout(soon); soon = window.setTimeout(() => send({ type: "mods" }), 150); };
    const offs = [onPublish(tell), onKeysChanged(tell), held(library.onChanged((p) => tell(p.game))), onApp((e) => { if (e.type === "library-refresh") tell(e.game); })];
    return () => { window.clearTimeout(soon); offs.forEach((f) => f()); };
  }, [game.id]);

  // for whoever makes the package: what went wrong in the page, once each, and the answers it was refused
  const note = (f: Fault) => { if (now.current.ext.linked) setFaults((l) => (l.length >= 20 || l.some((x) => x.text === f.text) ? l : [...l, f])); };

  useEffect(() => {
    const frame = ref.current;
    if (!frame) return;
    const line = new Line();
    let over = false, hellos = 0;
    const hear = (p: MessagePort, msg: PageMessage) => {
      if (msg.type === "size" && typeof msg.height === "number") setHeight(Math.max(80, Math.min(msg.height, 20000)));
      else if (msg.type === "call" && typeof msg.id === "number") {
        const id = msg.id, method = String(msg.method), how = { pressed: pressedIn(frame), onScreen: onScreen(frame) };
        line.run(() => answer(now.current, method, msg.params, how))
          .then((result) => p.postMessage({ type: "reply", id, result: result ?? null }))
          .catch((err) => { const error = errorText(err); p.postMessage({ type: "reply", id, error }); note({ text: error, where: `gachamod.${method}` }); });
      } else if (msg.type === "problem") {
        note({ text: String(msg.text ?? ""), where: String(msg.where ?? "") });
      } else if (msg.type === "key") {
        // only a key the person pressed in the page, so it can't fire Ctrl+Enter or Ctrl+Z on its own. Escape gives no
        // user activation: for it, focus is enough
        if (msg.key === "Escape" ? document.activeElement !== frame : !pressedIn(frame)) return;
        frame.dispatchEvent(new KeyboardEvent("keydown", { key: String(msg.key), code: String(msg.code), ctrlKey: !!msg.ctrl, altKey: !!msg.alt, shiftKey: !!msg.shift, metaKey: !!msg.meta, bubbles: true, cancelable: true }));
      } else if (msg.type === "leave") {
        moveFocusFrom(frame, Number(msg.dx) || 0, Number(msg.dy) || 0);
      }
    };
    // a page says hello with its key and a port; the port is taken only when the key came with a page of this package
    const hello = (e: MessageEvent) => {
      const msg = e.data as { gachamod?: number; type?: string; key?: unknown } | null, p = e.ports[0];
      if (e.source !== frame.contentWindow || msg?.gachamod !== 1 || msg.type !== "ready" || !p || ++hellos > 50) return;
      void api.pageReady(now.current.ext.id, String(msg.key ?? "")).catch(() => false).then((ok) => {
        if (!ok || over) { p.close(); return; }
        port.current?.close();
        port.current = p;
        ports.set(frame, p);
        p.onmessage = (ev) => { if (port.current === p && ev.data && typeof ev.data === "object") hear(p, ev.data as PageMessage); };
        ready.current = true;
        setStuck(false);
        p.postMessage({ type: "context", context: now.current.ctx, theme: themeNow() });
      });
    };
    window.addEventListener("message", hello);
    return () => { over = true; window.removeEventListener("message", hello); port.current?.close(); port.current = null; ports.delete(frame); };
  }, [src]); // eslint-disable-line react-hooks/exhaustive-deps

  const way = (retry: string, retryTip: string) => (
    <>
      <Button icon="refresh" onClick={() => setAttempt((n) => n + 1)} title={retryTip}>{retry}</Button>
      <Button icon="power" onClick={() => void setExtensionEnabled(ext, false, true)} title={t("Turns {name} off. Undo turns it back on", { name: m.name })}>{t("Turn off")}</Button>
      {m.homepage && <Button icon="external" onClick={() => void shell.openUrl(m.homepage!)} title={m.homepage}>{t("Author's page")}</Button>}
    </>
  );
  if (error) {
    return (
      <Empty icon="puzzle" title={t("{name} couldn't load the page", { name: m.name })} actions={way(t("Try again"), t("Reads the page's files again"))}>
        {error}
      </Empty>
    );
  }
  if (!src) return <Waiting className="ext-frame-wait" what={t("Loading {name}", { name: m.name })} />;
  return (
    <>
      {stuck && (
        <Empty icon="puzzle" title={t("{name} isn't answering", { name: m.name })} actions={way(t("Reload page"), t("Starts the page again"))}>
          {t("The extension's page hasn't started after 10 seconds. The page may be waiting on a site that's down, or has a fault the author can fix.")}
        </Empty>
      )}
      {faults.length > 0 && <Faults ext={ext} faults={faults} onClear={() => setFaults([])} />}
      <iframe ref={ref} className="ext-frame" data-ext={ext.id} title={`${m.name}: ${place?.title ?? m.menus.find((x) => x.id === menu?.id)?.title ?? ""}`}
        sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer" allow=""
        style={{ height, display: stuck ? "none" : undefined }} {...("url" in src ? { src: src.url } : { srcDoc: src.html })} />
    </>
  );
}

/** Whether the person just clicked or pressed a key in the page: the frame has focus and the window user activation. A
 *  page can't get either on its own. */
function pressedIn(frame: HTMLIFrameElement): boolean {
  const act = (navigator as Navigator & { userActivation?: { isActive: boolean } }).userActivation;
  return document.activeElement === frame && (!act || act.isActive);
}

/** Whether any of the frame can be seen: its page is up, the window is shown, and it isn't scrolled away. */
function onScreen(frame: HTMLIFrameElement): boolean {
  if (document.visibilityState !== "visible" || !frame.isConnected || frame.checkVisibility?.({ visibilityProperty: true }) === false) return false;
  const r = frame.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && r.bottom > 0 && r.right > 0 && r.top < window.innerHeight && r.left < window.innerWidth;
}

interface PageMessage { type?: string; id?: number; method?: string; params?: unknown; height?: number; [k: string]: unknown }
export interface Now { ext: InstalledExt; game: GameState; onDone?: () => void }

/** What a page asked for, if its permissions allow it. */
export async function answer({ ext, game: on, onDone }: Now, method: string, params: unknown, how: How): Promise<unknown> {
  const m = ext.manifest!, game = on.id;
  const p = (params && typeof params === "object" ? params : {}) as Record<string, unknown>;
  const need = (key: "library" | "player") => {
    if (!m.permissions[key]) throw new Error(`${m.name} doesn't ask for "${key}" in permissions`);
    if (ext.taken.includes(key)) throw new Error(takenAway(m.name));
  };
  if (Object.hasOwn(CHANGES, method)) mayChange(ext, method, how, paceOf(ext.id), Date.now());
  switch (method) {
    case "game": return { id: game };
    case "characters": need("library"); return readCharacters(game);
    case "mods": need("library"); return readMods(game, p.character);
    case "player": need("player"); return readPlayer();
    case "options": return readOptions(ext, game, p.modId);
    case "profiles": return readProfiles(ext, game);
    case "setMods": return setMods(ext, game, p.ids, !!p.on);
    case "setOptions": return setOptions(ext, game, p.modId, p.values);
    case "setOption": return setOption(ext, game, p.modId, p.option, p.value);
    case "useProfile": return useProfile(ext, game, p.id);
    case "saveProfile": return saveProfile(ext, game, p.name);
    case "install": return install(ext, on, p);
    case "close": onDone?.(); return null;
    case "fetch": return api.fetch(ext.id, { url: String(p.url ?? ""), method: typeof p.method === "string" ? p.method : undefined, headers: (p.headers ?? {}) as Record<string, string>, body: typeof p.body === "string" ? p.body : undefined });
    case "readFile": return api.readFile(ext.id, String(p.path ?? ""));
    case "listDir": return api.listDir(ext.id, String(p.path ?? ""));
    case "apps": return api.needs(ext.id);
    case "openApp":
      if (!how.pressed) throw new Error("An app opens only when someone clicks or presses a key in the page");
      return api.openApp(ext.id, String(p.name ?? ""));
    case "openUrl": {
      const url = String(p.url ?? "");
      if (!/^https:\/\//i.test(url)) throw new Error("Only https links open in the browser");
      // an address can carry what the page read, so a page without `net` must not open one by itself
      if (!how.pressed) throw new Error("A link opens only when someone clicks or presses a key in the page");
      // like every link in gachamod: a mod, a creator or a list of mods on GameBanana opens here, behind a panel that would hide it
      if (readBrowseLink(url)) { onDone?.(); openLink(url); return null; }
      return shell.openUrl(url);
    }
    case "go": {
      // by itself a page can't take the player somewhere, or search GameBanana for what it read
      if (!how.pressed) throw new Error("A page of gachamod opens only when someone clicks or presses a key in the page");
      // a page that moved (Tools is in Settings now) opens where it lives
      const moved = movedRoute(String(p.view));
      if (moved) { go(moved); return null; }
      const view = p.view as View;
      if (!VIEWS.includes(view)) throw new Error(`There's no "${String(p.view)}" page`);
      const r: Route = { view };
      if (typeof p.character === "string") r.character = p.character;
      if (typeof p.search === "string") r.search = p.search;
      if (typeof p.tab === "string") r.tab = p.tab;
      if (typeof p.modId === "string" || typeof p.modId === "number") r.modId = p.modId;
      go(r);
      return null;
    }
    case "toast": toast(`${m.name}: ${String(p.text ?? "").slice(0, 200)}`, !!p.bad); return null;
    case "storage.get": return (await api.storageGet(ext.id))[String(p.key ?? "")] ?? null;
    case "storage.all": return api.storageGet(ext.id);
    case "storage.set": return api.storageSet(ext.id, String(p.key ?? ""), p.value ?? null);
    default: throw new Error(`Unknown call "${method}"`);
  }
}

/** A note above an extension's page when an app it needs isn't on this PC, with where to get it. */
export function NeedsNote({ ext }: { ext: InstalledExt }) {
  const [apps, setApps] = useState<AppStatus[] | null>(null);
  useEffect(() => {
    let live = true;
    if (!ext.manifest?.needs.length) { setApps([]); return; }
    api.needs(ext.id).then((a) => { if (live) setApps(a); }).catch(() => { if (live) setApps([]); });
    return () => { live = false; };
  }, [ext.id, ext.manifest?.needs.length]);
  // one the player took away isn't looked for
  const missing = (apps ?? []).filter((a, i) => a.required && !a.installed && !ext.taken.includes(appKey(ext.manifest!.needs[i]!)));
  if (!missing.length) return null;
  return (
    <div className="ext-needs" role="note">
      {missing.map((a) => (
        <p key={a.name}>
          <span>{t("{name} works with {app}, which isn't on this PC yet.", { name: ext.manifest!.name, app: a.name })}</span>
          {a.url && <Button size="sm" icon="external" onClick={() => void shell.openUrl(a.url!)} title={a.url}>{t("Get {app}", { app: a.name })}</Button>}
        </p>
      ))}
    </div>
  );
}
