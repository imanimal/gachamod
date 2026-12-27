// App-wide BROWSE layers: a GameBanana mod's page over any screen (a numeric route.modId), finding a creator by name
// (window event gm-find-creator from CreatorLink), the gbmod and creator menus, the search commands, the variant
// picker (event variants-needed), GameBanana links (app event open-gb-link) and Ctrl+Shift+C to copy the one on
// screen, installing dropped files (app event install-paths), and the Downloads badge (failures count until seen,
// downloads/seen.ts). Owner: BROWSE area.
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSelectAllKey } from "../../ui/selectAll";
import { Button, Checkbox, Dialog, formatBytes } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { useAdult } from "../../lib/adult";
import { dismissToast, toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { errorText, fileUrl, installs, library, queue, type Candidate, type QueueItem } from "../../lib/api";
import { held, isMenuWindow } from "../../lib/tauri";
import { isNotFound, modPage, parseGbLink, queueModFile, SeePage } from "../../lib/gamebanana";
import { linkGame, planLink, toolIdFromLink } from "../../lib/gbLinks";
import { picksNow, queuedFor } from "../../lib/needs";
import { isPairingLink, pairFromLink, watchRemoteQueue } from "../../lib/remoteInstall";
import { closeRoute, currentGame, emitApp, go, onApp, setBadge, setGame, useGame, useGames, useRoute } from "../../lib/store";
import { record, undo as undoStep, worked } from "../../lib/history";
import { registerBrowseCommands } from "./commands";
import { registerBrowseMenus } from "./menus";
import { EditionAsk } from "./EditionAsk";
import { ModDrawer } from "./ModDrawer";
import { showInMods } from "../library/reveal";
import { closeGbTool, gbModOfRoute, openGbTool } from "./state";
import { getQueue, useQueue } from "./useQueue";
import { choiceKind, choiceLine, choiceWords } from "./choiceWords";
import { setDownloadsCounts } from "./downloadsTip";
import { PICK_EVENT, VERSIONS_EVENT, openVariantPicker, type Versions } from "./cardQueue";
import { pickVersion, versionName } from "./versions";
import { firstPage } from "../first/state";
import { pruneSeen, unseen, useSeen } from "../downloads/seen";
import { askPairing } from "./PairConfirm";
import { modPageButton, openCreator, wantFiles, withCreator } from "./actions";
import { gbModUrl, inBrowser, sayLinkAway, watchCopyLinkKey } from "./links";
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

  // a choice to make: the picker opens by itself only for the mod whose page is open, one the first start shows, or one
  // that a game was just set up for (lib/needs.ts); the rest get a toast with Pick, and wait on the card's Pick badge and
  // in Downloads until asked for
  const asking = useRef(new Map<number, number>());
  const announce = useCallback((i: QueueItem) => {
    const seen = announced.current ??= new Set();
    if (i.state !== "needsChoice" || seen.has(i.id)) return;
    seen.add(i.id);
    const here = onScreen.current, { game: itemGame, gbModId } = i.req;
    if ((here.modId === gbModId && here.game === itemGame) || firstPage() || picksNow(itemGame)) { setPickId((cur) => cur ?? i.id); return; }
    asking.current.set(i.id, toast(choiceLine(i), "info", { label: t("Pick"), run: () => openVariantPicker(i.id) }));
  }, []);
  useEffect(() => {
    if (pickId !== null && !snap.items.some((i) => i.id === pickId && i.state === "needsChoice")) setPickId(null);
    const waiting = snap.items.filter((i) => i.state === "needsChoice");
    // the message goes once its window is open, or its download waits no longer
    for (const [id, said] of asking.current) if (id === pickId || !waiting.some((i) => i.id === id)) { dismissToast(said); asking.current.delete(id); }
    if (announced.current === null) {
      // after a restart: one toast for whatever still waits
      announced.current = new Set(waiting.map((i) => i.id));
      if (waiting.length === 1) {
        announced.current.delete(waiting[0]!.id);
        announce(waiting[0]!);
      } else if (waiting.length > 1) {
        // on Downloads the rows say so already
        const to = showDownloads();
        if (to) toast(tn(waiting.length, "{n} download waits for you to pick the parts", "{n} downloads wait for you to pick their parts"), "info", to);
      }
      return;
    }
    for (const i of waiting) announce(i);
  }, [snap, pickId, announce]);
  // the row is in the queue already when this comes (runner.rs)
  useEffect(() => held(queue.onVariantsNeeded((p) => { const i = getQueue().items.find((x) => x.id === p.id); if (i) announce(i); })), [announce]);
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
          queuedFor(game.id);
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

  const [versions, setVersions] = useState<Versions | null>(null);
  useEffect(() => {
    const h = (e: Event) => setVersions((e as CustomEvent<Versions>).detail);
    window.addEventListener(VERSIONS_EVENT, h);
    return () => window.removeEventListener(VERSIONS_EVENT, h);
  }, []);

  const item = pickId === null ? undefined : snap.items.find((i) => i.id === pickId);
  const close = useCallback(() => setPickId(null), []);
  return (
    <>
      <GbModHost />
      <GbToolHost />
      <BrowseCommands />
      <EditionAsk />
      {item && item.state === "needsChoice" && <VariantPicker key={item.id} item={item} candidates={item.candidates} onClose={close} />}
      {versions && <VariantPicker key={`${versions.modId}:${versions.now}`} versions={versions} candidates={versions.all.map(versionCard)} onClose={() => setVersions(null)} />}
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
    if (tool) openGbTool(tool); else sayLinkAway(url);
    return;
  }
  const here = currentGame(), again = { label: t("Try again"), run: () => openLink(url, games) };
  try {
    const mod = await modPage(link.modId), name = mod?.name ?? "";
    if (!mod) { toast(t("GameBanana didn't send that mod's page. Try again in a minute"), true, again); return; }
    // the mod's own game, when it isn't the one on screen (lib/gbLinks.ts)
    const where = linkGame(mod, games, here);
    if (where.kind === "other") {
      toast(where.name ? t("{name} is for {game}, which gachamod doesn't manage", { name, game: where.name }) : t("{name} is for a game gachamod doesn't manage", { name }), true, inBrowser(gbModUrl(mod.id)));
      return;
    }
    if (where.kind === "none") { toast(t("Set up a game first, then open the link again"), true); return; }
    const game = where.game;
    // the menu over a game stays with that game: the page opens there all the same
    const into = (route: Parameters<typeof go>[0]) => { if (currentGame()?.id !== game.id && !isMenuWindow()) setGame(game.id); go(route); };
    const lib = link.fileId ? await library.list(game.id).catch(() => []) : [];
    const plan = planLink(link, mod, lib);
    if (plan.kind === "page") { into({ view: "browse", modId: link.modId }); return; }
    if (plan.kind === "gone") {
      toast(t("That file isn't on {name}'s page anymore. Pick another one there", { name }), true, { label: t("Open mod page"), run: () => { wantFiles(); into({ view: "browse", modId: link.modId }); } });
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
    if (link.fileId) toast(errorText(e), true, e instanceof SeePage ? modPageButton(link.modId) : isNotFound(e) ? undefined : again);
    else go({ view: "browse", modId: link.modId });
  }
}

/** An answer to that starts so, with the mod's id after it. The last is that the download is a mod of its own (install/addon.rs). */
const HOME = "home:", ALONE = "home:own";

/** A set of a mod that is installed, as the picker shows it. */
const versionCard = (key: string): Candidate => ({ key, label: versionName(key), iniCount: 0, size: 0, preview: null, group: 0 });

/** What a download brings that needs a choice (`item`), or which version of a mod's set goes into the game (`versions`). */
function VariantPicker({ item, versions, candidates, onClose }: { item?: QueueItem; versions?: Versions; candidates: Candidate[]; onClose: () => void }) {
  // versions of the same thing: one of each, the author's main one at first, and what goes with any of them
  const groups = [...new Set(candidates.flatMap((c) => c.group ?? []))], extras = candidates.filter((c) => c.group === undefined);
  const [picked, setPicked] = useState<Set<string>>(() => new Set(groups.length ? [...groups.map((g) => candidates.find((c) => c.group === g)!), ...extras].map((c) => c.key) : candidates[0] ? [candidates[0].key] : []));
  const [busy, setBusy] = useState(false);
  const name = versions?.name || item?.req.meta.name || item?.req.fileName || t("This archive");
  // the mods the files can go into: one of them, the likeliest picked at first
  const home = item?.state === "needsChoice" && !!item.home;
  // looks of the same files: all of them at once would leave only the last
  const one = !!versions || (item?.state === "needsChoice" && choiceKind(item) !== "parts");
  const adult = useAdult();
  const view = adult({ id: item && item.req.gbModId > 0 ? item.req.gbModId : null, name, nsfw: !!item?.req.meta.nsfw, own: "" });
  const toggle = (k: string, on: boolean) => setPicked((p) => {
    if (one) return new Set([k]);
    const n = new Set(p), g = candidates.find((c) => c.key === k)?.group;
    if (on && g !== undefined) for (const c of candidates) if (c.group === g) n.delete(c.key);
    if (on) n.add(k); else n.delete(k);
    return n;
  });
  const all = picked.size === candidates.length;
  const grid = useRef<HTMLDivElement>(null);
  const looks = item?.state === "needsChoice" && !!item.looks;
  const several = !one && !groups.length;
  useSelectAllKey(grid, candidates.length > 1 && several ? () => setPicked(new Set(candidates.map((c) => c.key))) : null);
  const keys = useMemo(() => candidates.filter((c) => picked.has(c.key)).map((c) => c.key), [candidates, picked]);

  const choose = async () => {
    setBusy(true);
    try {
      if (item) await queue.choose(item.id, keys);
      else if (versions && keys[0] !== undefined) await pickVersion(versions, keys[0]);
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  /** Install every one now, and every archive after this without asking. */
  const always = async () => {
    if (!item) return;
    setBusy(true);
    try {
      await queue.choose(item.id, candidates.map((c) => c.key));
      await installAllPartsPref.set(true);
      const label = t("Archives with several parts now install all of them without asking");
      // its own toast for the Download settings button; Undo goes through the step, so the toast turns into Redo
      const step = record({ label, undo: () => installAllPartsPref.set(false), redo: () => installAllPartsPref.set(true) }, true);
      const id = toast(label, false, { label: t("Undo"), run: () => worked(undoStep(step, id)) },
        { label: t("Download settings"), run: () => go({ view: "settings", section: "set-all-parts" }) });
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  const cancel = async () => {
    if (!item) { onClose(); return; }
    setBusy(true);
    try { await queue.cancel(item.id); onClose(); }
    catch (e) { toast(errorText(e), true); setBusy(false); }
  };

  const card = (c: Candidate) => {
    const on = picked.has(c.key);
    // the picture is the download's, or the one of the mod it could go into
    const see = home ? adult({ id: c.page, name: c.label, nsfw: !!c.nsfw, own: c.key.slice(HOME.length) }) : view;
    const img = see === "hide" ? undefined : fileUrl(c.preview);
    return (
      <div key={c.key} className={`card gb-variant${on ? " sel" : ""}`}>
        <span className="gb-variant-img">
          {img ? <LazyImg src={img} alt="" decoding="async" style={see === "blur" ? { filter: "blur(14px)" } : undefined} onError={(e) => { e.currentTarget.style.display = "none"; }} /> : home ? <Icon name="image" /> : <b className="gb-variant-say">{c.label}</b>}
        </span>
        <Checkbox checked={on} onChange={(v) => toggle(c.key, v)} label={<span className="gb-variant-t">{c.key === ALONE ? t("As a separate mod") : c.label}</span>} />
        {c.size > 0 && <span className="gb-variant-meta hint" title={c.iniCount > 0 ? tn(c.iniCount, "{n} ini", "{n} inis") : undefined}>{formatBytes(c.size)}</span>}
        {c.key && !c.key.startsWith(HOME) && <span className="gb-variant-path hint mono" title={c.key}>{c.key}</span>}
      </div>
    );
  };

  return (
    <Dialog icon="layers" size="lg" className="gb-picker" onClose={onClose}
      title={item?.state === "needsChoice" ? choiceWords(name, item) : t("Which version of {name} goes into the game?", { name })}
      footer={<>
        {several && <Button variant="ghost" onClick={() => setPicked(all ? new Set() : new Set(candidates.map((c) => c.key)))}>{all ? t("Pick none") : t("Pick all")}</Button>}
        {several && <Button variant="ghost" icon="layers" disabled={busy} onClick={() => void always()}
          title={t("Install all of these, and every part of later downloads without asking")}>{t("Always install all")}</Button>}
        <span className="sp" />
        <Button variant="ghost" disabled={busy} onClick={() => void cancel()} title={item ? t("Cancels this download. Esc closes the window and keeps it waiting in Downloads") : undefined}>{item ? t("Don't install") : t("Cancel")}</Button>
        <Button variant="primary" icon={item ? "install" : "check"} busy={busy} disabled={!keys.length} onClick={() => void choose()}
          title={versions ? t("The other versions stay in the mod, so you can pick again") : looks || home ? t("Puts these files into the mod they are for. Undo is in the mod's details") : t("The parts install as one mod. You can turn each one on or off later in the mod's details")}>
          {versions ? t("Use this one") : home ? (picked.has(ALONE) ? t("Install as a separate mod") : t("Put it in")) : keys.length > 1 ? t("Install {n}", { n: keys.length }) : t("Install chosen")}
        </Button>
      </>}>
      {home && item && <p className="hint">{t("The files go over the ones in the mod you pick, and Undo puts those back.")}{item.req.gbModId > 0 && ` ${t("gachamod remembers the answer for this page.")}`}</p>}
      {groups.map((g) => (
        <div key={g} className="gb-picker-one" role="group" aria-label={t("Only one of these can show")}>
          {item && <p className="hint">{t("Only one of these can show")}</p>}
          <div className="gb-picker-grid">{candidates.filter((c) => c.group === g).map(card)}</div>
        </div>
      ))}
      {groups.length > 0 && extras.length > 0 && <p className="hint">{t("These go along with any of them")}</p>}
      <div ref={grid} className="gb-picker-grid">
        {(groups.length ? extras : candidates).map(card)}
      </div>
    </Dialog>
  );
}
