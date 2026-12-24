// App-wide BROWSE layers: a GameBanana mod's page over any screen (a numeric route.modId), finding a creator by name
// (window event gm-find-creator from CreatorLink), the gbmod and creator menus, the search commands, the variant
// picker (event variants-needed), GameBanana links (app event open-gb-link) and Ctrl+Shift+C to copy the one on
// screen, installing dropped files (app event install-paths), and the Downloads badge (failures count until seen,
// downloads/seen.ts). Owner: BROWSE area.
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSelectAllKey } from "../../ui/selectAll";
import { Badge, Button, Checkbox, Dialog, formatBytes } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { useAdult } from "../../lib/adult";
import { toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { errorText, fileUrl, installs, library, queue, type Candidate, type QueueItem } from "../../lib/api";
import { held } from "../../lib/tauri";
import { fileIdFromLink, modPage, parseGbLink, queueModFile } from "../../lib/gamebanana";
import { linkGame, planLink, toolIdFromLink } from "../../lib/gbLinks";
import { isPairingLink, pairFromLink, watchRemoteQueue } from "../../lib/remoteInstall";
import { canInstallLoader, getReady } from "../../lib/setup";
import { gameShort } from "../../lib/games";
import { allGames, closeRoute, currentGame, emitApp, go, onApp, setBadge, setGame, useGame, useGames, useRoute } from "../../lib/store";
import { record, undo as undoStep } from "../../lib/history";
import { registerBrowseCommands } from "./commands";
import { registerBrowseMenus } from "./menus";
import { ModDrawer } from "./ModDrawer";
import { showInMods } from "../library/reveal";
import { closeGbTool, gbModOfRoute, openGbTool } from "./state";
import { useQueue } from "./useQueue";
import { setDownloadsCounts } from "./downloadsTip";
import { PICK_EVENT, openVariantPicker } from "./cardQueue";
import { pruneSeen, unseen, useSeen } from "../downloads/seen";
import { askPairing } from "./PairConfirm";
import { withCreator, openCreator } from "./actions";
import { watchCopyLinkKey } from "./links";
import { installAllPartsPref } from "../settings/automatic";
import "./browse.css";
import "./gb-inline.css";
import { LazyImg } from "../../ui/LazyImg";
import { notesText } from "../../lib/notes";
import { t, tn } from "../../lib/i18n";

registerBrowseMenus();

export function OnlineOverlays() {
  const snap = useQueue();
  const games = useGames();
  const gamesRef = useRef(games);
  gamesRef.current = games;
  const [pickId, setPickId] = useState<number | null>(null);
  // the mod page on screen: a pick for that mod opens the picker, any other waits behind a toast
  const route = useRoute();
  const game = useGame();
  const onScreen = useRef<{ game: string | undefined; modId: number | null }>({ game: undefined, modId: null });
  onScreen.current = { game: game?.id, modId: gbModOfRoute(route) };
  const announced = useRef<Set<number> | null>(null);

  // Ctrl+Shift+C copies the GameBanana link of what's on screen
  useEffect(() => watchCopyLinkKey(), []);

  // mods sent from GameBanana's Remote Install open like 1-click links
  useEffect(() => watchRemoteQueue((url) => void openLink(url, gamesRef.current)), []);

  // the Downloads badge: failures the user hasn't looked at yet come first (they need something done, a running
  // download doesn't), then running and waiting downloads and choices to make. A pick counts until it's made, seen
  // or not, since it still needs you
  const seen = useSeen();
  useEffect(() => {
    const s = snap.summary;
    const fresh = unseen(snap.items, seen);
    const downloading = s.running + s.waiting;
    const picks = snap.items.filter((i) => i.state === "needsChoice").length;
    const failed = fresh.filter((i) => i.state === "failed").length;
    setDownloadsCounts({ downloading, picks, failed });
    if (failed > 0) setBadge("downloads", { count: failed, tone: "bad" });
    else if (downloading + picks > 0) setBadge("downloads", { count: downloading + picks, tone: "run" });
    else setBadge("downloads", null);
  }, [snap, seen]);
  useEffect(() => { pruneSeen(snap.items); }, [snap]);

  // tell the library when an install finished (it also hears the backend's library-changed event)
  const doneSeen = useRef<Set<number> | null>(null);
  useEffect(() => {
    const done = snap.items.filter((i) => i.state === "done");
    if (doneSeen.current === null) { doneSeen.current = new Set(done.map((i) => i.id)); return; }
    const fresh = done.filter((i) => !doneSeen.current!.has(i.id));
    fresh.forEach((i) => doneSeen.current!.add(i.id));
    for (const g of new Set(fresh.map((i) => i.req.game))) emitApp({ type: "library-refresh", game: g });
  }, [snap]);

  // a choice to make: the picker opens by itself only for the mod whose page is open; the rest get a toast with Pick,
  // and wait on the card's Pick badge and in Downloads until asked for
  const announce = useCallback((id: number, itemGame: string, modId: number | null | undefined, parts: number, fix?: string) => {
    const seen = announced.current ??= new Set();
    if (seen.has(id)) return;
    seen.add(id);
    const here = onScreen.current;
    if (modId != null && here.modId === modId && here.game === itemGame) { setPickId((cur) => cur ?? id); return; }
    // a fix that goes into a mod: which one
    if (fix) { toast(t("Which of your mods is {name} for?", { name: fix }), false, { label: t("Pick"), run: () => openVariantPicker(id) }); return; }
    // no name in the toast: Pick opens the window that names it
    toast(tn(parts, "A download has {n} part inside. Pick the ones to install", "A download has {n} parts inside. Pick the ones to install"),
      false, { label: t("Pick"), run: () => openVariantPicker(id) });
  }, []);
  useEffect(() => {
    if (pickId !== null && !snap.items.some((i) => i.id === pickId && i.state === "needsChoice")) setPickId(null);
    const waiting = snap.items.filter((i) => i.state === "needsChoice");
    if (announced.current === null) {
      // after a restart: one toast for whatever still waits
      announced.current = new Set(waiting.map((i) => i.id));
      if (waiting.length === 1) {
        const i = waiting[0]!;
        announced.current.delete(i.id);
        announce(i.id, i.req.game, i.req.gbModId, i.candidates.length, fixName(i));
      } else if (waiting.length > 1) {
        // on Downloads the rows say so already
        const to = showDownloads();
        if (to) toast(tn(waiting.length, "{n} download waits for you to pick the parts", "{n} downloads wait for you to pick their parts"), false, to);
      }
      return;
    }
    for (const i of waiting) announce(i.id, i.req.game, i.req.gbModId, i.candidates.length, fixName(i));
  }, [snap, pickId, announce]);
  const snapRef = useRef(snap);
  snapRef.current = snap;
  useEffect(() => held(queue.onVariantsNeeded((p) => {
    const i = snapRef.current.items.find((x) => x.id === p.id);
    announce(p.id, p.game, i?.req.gbModId, p.candidates.length, p.home ? p.name : undefined);
  })), [announce]);
  useEffect(() => {
    const h = (e: Event) => { const id = (e as CustomEvent<number>).detail; announced.current?.add(id); setPickId(id); };
    window.addEventListener(PICK_EVENT, h);
    return () => window.removeEventListener(PICK_EVENT, h);
  }, []);

  // dropped files and GameBanana links from anywhere in the app
  useEffect(() => onApp((e) => {
    if (e.type === "install-paths") {
      const game = currentGame();
      if (!game) { toast(t("Set up a game first, then add mods"), true); return; }
      installs.local(game.id, e.paths)
        .then((o) => {
          // on Downloads the new rows show it, so only notes are said there
          const to = showDownloads();
          if (o.notes.length) toast(notesText(o.notes), false, to);
          else if (to) toast(tn(e.paths.length, "Installing {n} mod", "Installing {n} mods"), false, to);
        })
        .catch((err) => toast(errorText(err), true));
    } else if (e.type === "open-gb-link") {
      void openLink(e.url, gamesRef.current);
    }
  }), []);

  // a creator's name without their id (CreatorLink): find it, then open their page
  useEffect(() => {
    const h = (e: Event) => {
      const d = (e as CustomEvent<{ name?: string; modId?: number | null }>).detail;
      if (d?.name) void withCreator({ name: d.name, modId: d.modId ?? null }, (c) => openCreator(c.id));
    };
    window.addEventListener("gm-find-creator", h);
    return () => window.removeEventListener("gm-find-creator", h);
  }, []);

  const item = pickId === null ? undefined : snap.items.find((i) => i.id === pickId);
  const close = useCallback(() => setPickId(null), []);
  return (
    <>
      <GbModHost />
      <GbToolHost />
      <BrowseCommands />
      {item && item.state === "needsChoice" && <VariantPicker key={item.id} item={item} candidates={item.candidates} onClose={close} />}
    </>
  );
}

// the hosts read the route and game themselves: memo keeps the queue's progress ticks above from redrawing the drawer

/** The mod page drawer for a numeric route.modId, on any screen. */
const GbModHost = memo(function GbModHost() {
  const route = useRoute();
  const game = useGame();
  const id = gbModOfRoute(route);
  const close = useCallback(() => closeRoute(["modId"]), []);
  if (!id || !game) return null;
  return <ModDrawer key={id} game={game} modId={id} onClose={close} />;
});

/** The same drawer for a GameBanana tool (route.toolId), with Download in place of Install. */
const GbToolHost = memo(function GbToolHost() {
  const route = useRoute();
  const game = useGame();
  const id = typeof route.toolId === "number" && route.toolId > 0 ? route.toolId : null;
  const close = useCallback(() => closeGbTool(), []);
  if (!id || !game) return null;
  return <ModDrawer key={`tool-${id}`} game={game} modId={id} tool onClose={close} />;
});

function BrowseCommands() {
  const game = useGame();
  useEffect(() => registerBrowseCommands(game), [game]);
  return null;
}

async function openLink(url: string, games: ReturnType<typeof useGames>) {
  if (isPairingLink(url)) { if (await askPairing(url)) await pairFromLink(url); return; }
  const link = parseGbLink(url);
  if (!link) {
    // a tool's link (a fixer) opens the tool's page, where it downloads
    const tool = toolIdFromLink(url);
    if (tool) openGbTool(tool);
    else if (fileIdFromLink(url)) toast(t("That's a link to a file without a mod page. Open the mod's page on GameBanana and copy that link instead"), true);
    else toast(t("That isn't a GameBanana mod link"), true);
    return;
  }
  const here = currentGame();
  try {
    const mod = await modPage(link.modId);
    if (!mod) { toast(t("GameBanana didn't send that mod's page"), true); return; }
    // the mod's own game, when it isn't the one on screen (lib/gbLinks.ts)
    const where = linkGame(mod, games, here);
    if (where.kind === "other") {
      toast(where.name ? t("That mod is for {game}, which gachamod doesn't manage", { game: where.name }) : t("That mod is for a game gachamod doesn't manage"), true);
      return;
    }
    if (where.kind === "none") { toast(t("Set up a game first, then open the link again"), true); return; }
    const game = where.game;
    const into = (route: Parameters<typeof go>[0]) => { if (currentGame()?.id !== game.id) setGame(game.id); go(route); };
    const lib = link.fileId ? await library.list(game.id).catch(() => []) : [];
    const plan = planLink(link, mod, game, lib);
    if (plan.kind === "page") { into({ view: "browse", modId: link.modId }); return; }
    if (plan.kind === "gone") {
      toast(t("That file isn't on the mod's page anymore"), true, { label: t("View mod"), run: () => into({ view: "browse", modId: link.modId }) });
      return;
    }
    if (plan.kind === "setup") {
      // nothing downloads into nowhere: set the game up, then the same link goes on
      toast(game.modsDir
        ? t("{game} has no Mods folder there right now. If it's on a drive that isn't plugged in, plug it in. Otherwise pick it again, or install the mod loader again", { game: gameShort(game) })
        : t("{game} has no Mods folder yet. Install the mod loader or pick the folder", { game: gameShort(game) }), true, {
        label: canInstallLoader(game) ? t("Install mod loader") : t("Find Mods folder"),
        run: () => void getReady(game.id).then((ok) => { if (ok) void openLink(url, allGames()); }),
      });
      return;
    }
    if (plan.kind === "installed") {
      const have = plan.mod;
      toast(t("{name} is already in Mods", { name: have.name }), false, { label: t("Show in Mods"), run: () => showInMods(game.id, have) });
      return;
    }
    await queueModFile(game.id, mod, plan.file, plan.replaces?.id);
    toast(plan.replaces ? t("Updating {name}", { name: plan.replaces.name })
      : game.id !== here?.id ? t("Downloading the mod for another game") : t("Downloading the mod"),
    false, showDownloads());
  } catch (e) {
    if (link.fileId) toast(errorText(e), true);
    else go({ view: "browse", modId: link.modId });
  }
}

/** The row's name when it waits for the mod its files go into. */
const fixName = (i: QueueItem) => (i.state === "needsChoice" && i.home ? i.req.meta.name || i.req.fileName || t("This archive") : undefined);

/** An answer to that starts so, with the mod's id after it. The last is that the download is a mod of its own (install/addon.rs). */
const HOME = "home:", ALONE = "home:own";

function VariantPicker({ item, candidates, onClose }: { item: QueueItem; candidates: Candidate[]; onClose: () => void }) {
  const [picked, setPicked] = useState<Set<string>>(() => new Set(candidates[0] ? [candidates[0].key] : []));
  const [busy, setBusy] = useState(false);
  const name = item.req.meta.name || item.req.fileName || t("This archive");
  // the mods the files can go into: one of them, the likeliest picked at first
  const home = item.state === "needsChoice" && !!item.home;
  const adult = useAdult();
  const view = adult({ id: item.req.gbModId > 0 ? item.req.gbModId : null, name, nsfw: !!item.req.meta.nsfw, own: "" });
  const toggle = (k: string, on: boolean) => setPicked((p) => { if (home) return new Set([k]); const n = new Set(p); if (on) n.add(k); else n.delete(k); return n; });
  const all = picked.size === candidates.length;
  const grid = useRef<HTMLDivElement>(null);
  // looks of the same files: all of them at once would leave only the last
  const looks = item.state === "needsChoice" && !!item.looks;
  useSelectAllKey(grid, candidates.length > 1 && !looks && !home ? () => setPicked(new Set(candidates.map((c) => c.key))) : null);
  const keys = useMemo(() => candidates.filter((c) => picked.has(c.key)).map((c) => c.key), [candidates, picked]);

  const choose = async () => {
    setBusy(true);
    try { await queue.choose(item.id, keys); onClose(); }
    catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  /** Install every one now, and every archive after this without asking. */
  const always = async () => {
    setBusy(true);
    try {
      await queue.choose(item.id, candidates.map((c) => c.key));
      await installAllPartsPref.set(true);
      const label = t("Archives with several parts now install all of them without asking");
      // its own toast for the Download settings button; Undo goes through the step, so the toast turns into Redo
      const step = record({ label, undo: () => installAllPartsPref.set(false), redo: () => installAllPartsPref.set(true) }, true);
      const id = toast(label, false, { label: t("Undo"), run: () => void undoStep(step, id) },
        { label: t("Download settings"), run: () => go({ view: "settings", section: "set-all-parts" }) });
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  const cancel = async () => {
    setBusy(true);
    try { await queue.cancel(item.id); onClose(); }
    catch (e) { toast(errorText(e), true); setBusy(false); }
  };

  return (
    <Dialog icon="layers" size="lg" className="gb-picker" onClose={onClose}
      title={home ? t("Which mod is {name} for?", { name }) : looks ? tn(candidates.length, "{name} has {n} look. Pick the one you want", "{name} has {n} looks. Pick the one you want", { name })
        : tn(candidates.length, "{name} has {n} part inside", "{name} has {n} parts inside", { name })}
      footer={<>
        {!looks && !home && <Button variant="ghost" onClick={() => setPicked(all ? new Set() : new Set(candidates.map((c) => c.key)))}>{all ? t("Pick none") : t("Pick all")}</Button>}
        {!looks && !home && <Button variant="ghost" icon="layers" disabled={busy} onClick={() => void always()}
          title={t("Install all of these, and every part of later downloads without asking")}>{t("Always install all")}</Button>}
        <span className="sp" />
        <Button variant="ghost" disabled={busy} onClick={() => void cancel()} title={t("Cancels this download. Esc closes the window and keeps it waiting in Downloads")}>{t("Don't install")}</Button>
        <Button variant="primary" icon="install" busy={busy} disabled={!keys.length} onClick={() => void choose()}
          title={looks || home ? t("Puts these files into the mod they are for. Undo is in the mod's details") : t("The parts install as one mod. You can turn each one on or off later in the mod's details")}>
          {home ? (picked.has(ALONE) ? t("Install as a separate mod") : t("Put it in")) : keys.length > 1 ? t("Install {n}", { n: keys.length }) : t("Install chosen")}
        </Button>
      </>}>
      {home && <p className="hint">{t("The files go over the ones in the mod you pick, and Undo puts those back.")}{item.req.gbModId > 0 && ` ${t("gachamod remembers the answer for this page.")}`}</p>}
      <div ref={grid} className="gb-picker-grid">
        {candidates.map((c) => {
          const on = picked.has(c.key);
          // the picture is the download's, or the one of the mod it could go into
          const see = home ? adult({ id: c.page, name: c.label, nsfw: !!c.nsfw, own: c.key.slice(HOME.length) }) : view;
          const img = see === "hide" ? undefined : fileUrl(c.preview);
          return (
            <div key={c.key} className={`card gb-variant${on ? " sel" : ""}`}>
              <span className="gb-variant-img">
                {img ? <LazyImg src={img} alt="" decoding="async" style={see === "blur" ? { filter: "blur(14px)" } : undefined} onError={(e) => { e.currentTarget.style.display = "none"; }} /> : <Icon name="image" />}
              </span>
              <Checkbox checked={on} onChange={(v) => toggle(c.key, v)} label={<span className="gb-variant-t">{c.key === ALONE ? t("As a separate mod") : c.label}</span>} />
              {c.size > 0 && <span className="gb-variant-meta hint">
                {c.iniCount > 0 && <Badge>{tn(c.iniCount, "{n} ini", "{n} inis")}</Badge>}<span>{formatBytes(c.size)}</span>
              </span>}
              {c.key && !c.key.startsWith(HOME) && <span className="gb-variant-path hint mono" title={c.key}>{c.key}</span>}
            </div>
          );
        })}
      </div>
    </Dialog>
  );
}
