// A GameBanana mod's page in a wide drawer: gallery, creator and stats, files with Install buttons, the keys the
// description lists, the description as the author formatted it, update posts and comments. It opens over any screen
// from the route (a numeric route.modId, see OnlineOverlays). A GameBanana tool (a fixer, route.toolId) opens in the
// same drawer with Download in place of Install: the file goes to the fixers folder and is never run. Right-click
// anywhere on it gives the mod's menu, Copy link to this mod first; a click on its name shows the link, where another
// GameBanana link can be pasted (LinkTitle.tsx). The main picture drags the mod like its card (ui/dnd.ts).
// Owner: BROWSE area (docs/spec.md, "Downloads and Browse").
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { errorText, type DirectFiles, type GameId, type GameState, type ModEntry, type QueueItem } from "../../lib/api";
import { downloadFixer, useFixerBusy, useFixerFiles } from "../../lib/fixes";
import { fileStem, filesToPick, gbLinkTarget, goesInMods, imageAt, isAbort, isNotFound, listed, memberProfile, modPage, modUpdates, bestFile, isSourceFile, isStandIn, newestFile, piecesOf, queueDirectFile, queueModFile, queuePieces, queueToolFile, sanitizeHtml, siteName, sourceFiles, toolPage, updateFile, versionsOf, type GbFile, type GbImage, type GbMod, type GbSource, type GbUpdate } from "../../lib/gamebanana";
import { detectKeybinds } from "../../lib/keybinds";
import { likeMod, useAccount, useLiked } from "../../lib/account";
import { markSeen } from "../../lib/subscriptions";
import { useSupportLinks, type NsfwMode } from "../../lib/prefs";
import { banLine } from "../../lib/banReports";
import { isAdult, ratingOf, useAdult } from "../../lib/adult";
import { pickSupport, supportInHtml, type SupportLink } from "../../lib/creatorSupport";
import { jumpToElement } from "../../lib/smoothScroll";
import { go, useGames } from "../../lib/store";
import { DescKeys } from "../../ui/DescKeys";
import { Tr, TranslatedLine, TrHtml } from "../../ui/Tr";
import { TranslateContext, usePageLanguage } from "../../lib/translate";
import { Badge, Button, Drawer, Empty, IconButton, Menu, Progress, Toggle, Waiting, formatBytes, timeAgo } from "../../ui/kit";
import { Icon, type IconName } from "../../ui/Icon";
import { CategoryLink, CharLink, CreatorLink } from "../../ui/Links";
import { openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { useDragSource } from "../../ui/dnd";
import { Popover } from "../../ui/Popover";
import { toast, useToastFloor } from "../../ui/toast";
import { installLatest, openExternal, takeWantFiles } from "./actions";
import { copyLink, openLink, pageMenu } from "./links";
import { LinkTitle } from "./LinkTitle";
import { About } from "./About";
import { Comments } from "./Comments";
import { gbModItems } from "./menus";
import { SupportButton } from "./SupportLinks";
import { AdultSwitch } from "./AdultSwitch";
import { Lightbox } from "./Lightbox";
import { ModStats } from "./ModStats";
import { neededHere, openGbMod, useLibIndex, type LibIndex } from "./state";
import { getQueue, subscribeQueue } from "./useQueue";
import { choiceNow, openVariantPicker, useQueueItem, useQueueStep } from "./cardQueue";
import { choiceButton, choiceKind, choiceTip } from "./choiceWords";
import { sawPicture } from "./findPage";
import { useSteady } from "./steady";
import { setOn, trashMods } from "../library/actions";
import { removeWords } from "../settings/automatic";
import { GbOutfitTag } from "../library/OutfitTag";
import { showInMods as revealInMods } from "../library/reveal";
import { reveal, rowKeys, useSideScroll } from "./sideScroll";
import { ShowAll, useRowOpen } from "../../ui/ShowAll";
import { SideRow } from "../../ui/SideRow";
import { LazyImg } from "../../ui/LazyImg";
import { hintClass, useHint } from "../../shell/hints";
import { gameShort, loadsItself } from "../../lib/games";
import { t, tn, tx } from "../../lib/i18n";

const activeStates = new Set(["waiting", "downloading", "installing", "needsChoice"]);

export function queueLabel(i: QueueItem): string {
  if (i.state === "downloading" && !i.received) return t("Connecting");
  if (i.state === "downloading") return i.total ? t("Downloading {pct}%", { pct: Math.floor((i.received / i.total) * 100) }) : t("Downloading");
  if (i.state === "installing") { const p = i.progress; return p && p.mods.length > 1 ? t("Installing {done} of {total}", { done: p.placed, total: p.mods.length }) : t("Installing"); }
  if (i.state === "needsChoice") return choiceButton(choiceKind(i));
  return i.archive ? t("Waiting to install") : i.paused ? t("Paused") : i.offline ? t("No connection") : t("Waiting");
}

/** The words of cleaned HTML, a line for each piece. */
function plainLines(html: string): string {
  const box = document.createElement("template"), out: string[] = [];
  box.innerHTML = html;
  const walk = document.createTreeWalker(box.content, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) out.push(n.nodeValue ?? "");
  return out.join("\n");
}

/** Clicks and keys inside sanitized GameBanana HTML: links (GameBanana mods, tools, members and categories open in the app,
 *  others in the browser), spoilers (click to show) and pictures (`onImage`). */
export function descHandler(onImage?: (img: HTMLImageElement) => void) {
  return (e: MouseEvent | KeyboardEvent) => {
    const key = "key" in e;
    if (key && e.key !== "Enter" && e.key !== " ") return;
    const el = e.target as HTMLElement;
    const spoiler = el.closest<HTMLElement>(".gb-spoiler");
    if (spoiler && !spoiler.classList.contains("open")) { e.preventDefault(); spoiler.classList.add("open"); spoiler.removeAttribute("title"); return; }
    const a = el.closest<HTMLElement>("[data-href]");
    if (a) {
      e.preventDefault();
      const url = a.getAttribute("data-href");
      if (url) openLink(url);
      return;
    }
    if (!key && onImage && el instanceof HTMLImageElement && el.classList.contains("gb-dimg")) { e.preventDefault(); onImage(el); }
  };
}

/** `tool`: modId is a GameBanana tool's id (a fixer), downloaded rather than installed. */
export function ModDrawer({ game: here, modId, tool = false, onClose }: { game: GameState; modId: number; tool?: boolean; onClose: () => void }) {
  const games = useGames();
  const adultView = useAdult();
  const [mod, setMod] = useState<GbMod | null>(null);
  const [error, setError] = useState<string | null>(null);
  // GameBanana answered 404: the page was taken down
  const [gone, setGone] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [reveal, setReveal] = useState(false);
  const [shown, setShown] = useState(0);
  const [lightbox, setLightbox] = useState<{ images: GbImage[]; start: number } | null>(null);
  const [older, setOlder] = useState(false);
  // null until loaded, "error" when the posts couldn't be read
  const [posts, setPosts] = useState<GbUpdate[] | "error" | null>(null);
  const [footBusy, setFootBusy] = useState(false);
  const [postsOpen, setPostsOpen] = useState(false);
  const [menu, setMenu] = useState<{ el: HTMLElement; file: GbFile; base: ModEntry; same?: ModEntry } | null>(null);
  const filesRef = useRef<HTMLElement>(null);
  const descRef = useRef<HTMLDivElement>(null);
  const commentsRef = useRef<HTMLDivElement>(null);
  const [wantFiles] = useState(takeWantFiles);
  const showSupport = useSupportLinks();
  // the submitter's support pages: their profile's, and ones this description links that read as theirs
  const [support, setSupport] = useState<{ mod: number; links: SupportLink[] } | null>(null);

  useEffect(() => {
    const c = new AbortController();
    setMod(null); setError(null); setGone(false); setPosts(null); setShown(0); setReveal(false); setPostsOpen(false);
    (tool ? toolPage : modPage)(modId, c.signal)
      .then((m) => { if (!c.signal.aborted) { if (m) { setMod(m); if (!tool) markSeen(m.id, m.updated); } else setError(tool ? t("GameBanana didn't send this tool's page.") : t("GameBanana didn't send this mod's page.")); } })
      .catch((e) => {
        if (c.signal.aborted || isAbort(e)) return;
        setGone(isNotFound(e));
        setError(errorText(e));
      });
    return () => c.abort();
  }, [modId, attempt, tool]);

  useEffect(() => {
    if (mod && wantFiles && filesRef.current) jumpToElement(filesRef.current);
  }, [mod, wantFiles]);

  useEffect(() => {
    const by = mod?.submitter;
    if (!showSupport || !mod || !by) return;
    const c = new AbortController();
    const here = [{ links: supportInHtml(mod.descriptionHtml, { id: mod.id, name: mod.name }) }];
    const done = (profile: SupportLink[]) => { if (!c.signal.aborted) setSupport({ mod: mod.id, links: pickSupport(profile, here, by.name) }); };
    memberProfile(by.id, c.signal).then((m) => done(m?.support ?? []), (e) => { if (!isAbort(e)) done([]); });
    return () => c.abort();
  }, [mod, showSupport]);
  const supportLinks = showSupport && mod && support?.mod === mod.id ? support.links : [];

  useEffect(() => {
    if (!postsOpen || posts !== null || !mod) return;
    let live = true;
    modUpdates(mod.id, mod.tool ? "Tool" : "Mod").then((u) => { if (live) setPosts(u); }).catch((e) => {
      console.warn("GameBanana updates:", e);
      if (live) setPosts("error");
    });
    return () => { live = false; };
  }, [postsOpen, posts, mod]);

  // the game it installs into: the mod's own game when that is set up here
  const target = mod?.game ? games.find((g) => g.gamebananaId === mod.game!.id) ?? null : here;
  const lib = useLibIndex(target?.id ?? here.id);
  // tool ids are their own numbers: a mod with the same id is a different thing
  const installed = tool ? [] : lib.byMod.get(modId) ?? [];
  // a skin can be called anything
  const ban = tool || !mod ? null : banLine({ gbId: mod.id, name: mod.name, program: loadsItself(here.id) && !mod.character });
  const archived = installed.length || tool ? undefined : lib.archived.get(modId);
  const needs = mod?.needs?.filter((n) => n.required && !/optional/i.test(n.name)) ?? [];
  const showInMods = (m: ModEntry | undefined = installed[0]) => { if (m && target) revealInMods(target.id, m); };
  // set when the mod is for another game set up here: showing it in Mods switches to that game
  const switches = target && target.id !== here.id ? gameShort(target) : null;
  const openInMods = switches ? t("Open it in Mods (switches to {game})", { game: switches }) : t("Open it in Mods");

  // the best file's action stays in the footer, picked the same way as a Browse card's quick button. Only a change of
  // the queue's step redraws the page; the download's percent redraws just the footer button
  const queued = useQueueStep(target?.id ?? here.id, tool ? 0 : modId);
  const newest = mod && !tool && target ? bestFile(mod) : null;
  const old = installed.find((m) => m.updateAvailable), next = old && mod && newest ? updateFile(mod, old, installed) : null, upd = next ? old : undefined;
  // `live`: the button says the queue's progress ("Downloading 40%")
  // the mod itself is only somewhere else: its files there when that site gives them, else its page in the browser
  const direct = useDirect(mod && !tool && target ? mod.sources : undefined);
  const there = [...direct.values()].flatMap((d) => d.files);
  const away = mod && !tool && !newest && !installed.length ? mod.sources?.[0] : undefined;
  const only = away && there.length === 1 ? there[0]! : null;
  const foot: { icon: IconName; label: string; tip?: string; run: () => unknown; live?: boolean } | null = !mod || tool ? null
    : queued?.state === "needsChoice" ? { icon: "layers", label: choiceButton(choiceNow(queued.id)), tip: choiceTip(choiceNow(queued.id)), run: () => openVariantPicker(queued.id) }
    : queued ? { icon: "downloads", label: t("Show in Downloads"), run: () => go("downloads"), live: true }
    : upd && next ? { icon: "update", label: t("Update"), tip: t("Replace {old} with {file}. Options, tags, and on/off state stay", { old: upd.name, file: next.name }), run: () => install(next, upd.id, true) }
    : installed.length ? { icon: "mods", label: t("Show in Mods"), tip: openInMods, run: () => showInMods() }
    : only ? { icon: "install", label: t("Install"), tip: t("Download {file} and add it to Mods", { file: only.name }), run: () => installThere(only) }
    : away && there.length ? { icon: "file", label: t("Choose a file"), run: () => { if (filesRef.current) jumpToElement(filesRef.current); } }
    : away ? { icon: "external", label: t("Get it from {site}", { site: siteName(away.host) }), tip: SOURCE_TIP, run: () => openLink(away.url) }
    : !newest ? null
    : archived ? { icon: "install", label: t("Reinstall"), tip: t("Download {file} again. Your settings for it come back", { file: newest.name }), run: () => install(newest, undefined, true) }
    : { icon: "install", label: t("Install"), tip: t("Download {file} and add it to Mods", { file: newest.name }), run: () => install(newest, undefined, true) };
  const steady = useSteady(foot?.label ?? null);
  const runFoot = async () => {
    if (!foot || footBusy || !steady.counts()) return;
    setFootBusy(true);
    try { await foot.run(); } finally { setFootBusy(false); }
  };

  const closeLightbox = useCallback(() => setLightbox(null), []);
  const found = useMemo(() => detectKeybinds(mod ? sanitizeHtml(mod.descriptionHtml) : ""), [mod]);
  // the author's words in the player's language, and back to them with a press
  const tongue = usePageLanguage(useMemo(() => (mod ? [mod.name, mod.summary ?? "", ...mod.files.map((f) => f.description ?? ""), plainLines(found.html)] : []), [mod, found]));
  // a page that also has the player's language stays as written until asked
  const [picked, setPicked] = useState<{ of: number; original: boolean } | null>(null);
  const original = picked?.of === modId ? picked.original : tongue.both, setOriginal = (v: boolean) => setPicked({ of: modId, original: v });
  const page = useMemo(() => ({ show: !original, latin: tongue.latin, japanese: tongue.japanese }), [original, tongue.latin, tongue.japanese]);
  // while the pictures are blurred, a click on one in the description shows them instead of opening it
  const blurRef = useRef(false);
  const onDesc = useMemo(() => descHandler((img) => {
    if (blurRef.current) { setReveal(true); return; }
    const all = [...(descRef.current?.querySelectorAll<HTMLImageElement>("img.gb-dimg") ?? [])];
    setLightbox({ images: all.map((i) => ({ full: i.src, caption: i.alt || undefined })), start: Math.max(0, all.indexOf(img)) });
  }), []);
  const onPlain = useMemo(() => descHandler(), []);

  const install = async (file: GbFile, replaces?: string, picked = false, swap = false) => {
    if (!mod || !target) return;
    // the footer button and the file's row show the download, so it needs no toast
    try { await queueModFile(target.id, mod, file, replaces, picked, undefined, swap); }
    catch (e) { if (!isAbort(e)) toast(errorText(e), true); }
  };

  // an outfit and its shield in files of their own: one button for all of them, beside the one for the main file
  const [allBusy, setAllBusy] = useState(false);
  const [pieces, setPieces] = useState<{ of: number; files: GbFile[] } | null>(null);
  const wantPieces = !!mod && !!newest && !installed.length && filesToPick(mod) > 1 ? newest : null, gameOfPieces = target?.id;
  useEffect(() => {
    if (!mod || !wantPieces || !gameOfPieces) return;
    const c = new AbortController();
    piecesOf(gameOfPieces, mod, wantPieces, c.signal).then((files) => { if (!c.signal.aborted) setPieces({ of: mod.id, files }); }, () => {});
    return () => c.abort();
  }, [mod, wantPieces, gameOfPieces]);
  const all = wantPieces && !queued && pieces?.of === mod?.id && pieces?.files.length ? [wantPieces, ...pieces.files] : null;
  const installAll = async () => {
    if (!mod || !target || !all || footBusy || allBusy) return;
    setAllBusy(true);
    try { await queuePieces(target.id, mod, all); } catch (e) { if (!isAbort(e)) toast(errorText(e), true); } finally { setAllBusy(false); }
  };

  const installThere = async (file: DirectFiles["files"][number], replaces?: string) => {
    if (!mod || !target) return;
    try { await queueDirectFile(target.id, mod, file, replaces); }
    catch (e) { toast(errorText(e), true); }
  };

  const jumpKeys = () => {
    if (!found.anchor) return;
    const el = document.getElementById(found.anchor);
    if (el) jumpToElement(el);
  };

  const title = mod?.name ?? (gone ? tool ? t("This fixer was removed") : t("This mod was removed")
    : error ? tool ? t("Couldn't open this fixer") : t("Couldn't open this mod")
    : tool ? t("Opening this fixer") : t("Opening this mod"));
  // the files its installed copies came from
  const haveFiles = [...new Set(installed.map((m) => mod?.files.find((f) => f.id === m.source?.fileId)?.name ?? m.source?.fileName ?? ""))].filter(Boolean).join(", ");
  const url = mod?.url ?? `https://gamebanana.com/${tool ? "tools" : "mods"}/${modId}`;
  const view = mod ? adultView(mod) : "show";
  const blurred = view !== "show" && !reveal;
  blurRef.current = blurred;
  const adult = !!mod && isAdult(mod);
  const items = (): MenuEntry[] => mod && !tool ? gbModItems(target?.id ?? here.id, mod, true, supportLinks)
    : [{ label: tool ? t("Copy link to this fixer") : t("Copy link to this mod"), icon: "link", keys: "Ctrl+Shift+C", onClick: () => copyLink(url) },
      { label: t("Open on GameBanana"), icon: "external", onClick: () => openExternal(url) }];
  // the page drags like its card: onto a character, an outfit, a profile or Mods (installing first), or out of the
  // window as its file (ui/dnd.ts). A blurred picture stays out of the drag's ghost
  const drag = useDragSource(() => (mod && !tool && target ? { kind: "gb", game: target.id, gbModId: mod.id, name: mod.name, picture: blurred ? undefined : imageAt(mod.images[0], 220) } : null));
  return (
    // right-click anywhere on the page gives the mod's menu, Copy link to this mod first; links and selected text
    // keep their own
    <TranslateContext value={page}>
    <div className="gb-drawer-menu" onContextMenu={(e) => pageMenu(e, ".gb-drawer", items)}>
    <Drawer title={<LinkTitle url={url}>{mod ? <Tr text={title} /> : title}</LinkTitle>} onClose={onClose} width="min(60rem, 94vw)" className="gb-drawer"
      footer={foot && <>
        <FootFile game={target?.id ?? here.id} modId={foot.live ? modId : -1} name={(newest ?? only)?.name ?? away?.host ?? ""} have={haveFiles} several={filesToPick(mod!) > 1} most={mod!.files.every((f) => f.archived || f.downloads <= (newest?.downloads ?? 0))} />
        {all && <Button icon="layers" busy={allBusy} disabled={footBusy} onClick={() => void installAll()} title={t("The parts on this page are in separate files: {files}. Each becomes a mod you can turn on by itself", { files: all.map((f) => f.name).join(", ") })}>
          {all.length === 2 ? t("Install both files") : tn(all.length, "Install {n} file", "Install all {n} files")}</Button>}
        <FootButton game={target?.id ?? here.id} modId={foot.live ? modId : -1} icon={foot.icon} label={foot.label} tip={foot.tip} busy={footBusy} over={steady.over}
          onClick={() => void runFoot()} />
      </>}
      actions={<>
        {adult && <span className="gb-drawer-adult"><AdultSwitch /></span>}
        {mod && !tool && <IconButton icon="more" label={t("More actions (right-click or Shift+F10)")} onClick={(e) => openMenu(e.currentTarget, items())} />}
        {mod && !tool && <LikeButton id={mod.id} name={mod.name} />}
        <IconButton icon="external" label={t("Open on GameBanana")} onClick={() => openExternal(url)} />
      </>}>
      {error && (gone
        ? <Empty icon="warn" title={tool ? t("This fixer was removed from GameBanana") : t("This mod was removed from GameBanana")} actions={<>
            {installed.length > 0 && <Button variant="primary" icon="mods" title={switches ? t("Open your copy in Mods (switches to {game})", { game: switches }) : t("Open your copy in Mods")} onClick={() => showInMods()}>{t("Show in Mods")}</Button>}
            <Button icon="refresh" onClick={() => setAttempt((a) => a + 1)}>{t("Try again")}</Button>
          </>}>
            {installed.length > 0 && t("Your installed copy stays in Mods.")}
          </Empty>
        : <Empty icon="warn" title={tool ? t("Couldn't load this fixer") : t("Couldn't load this mod")} actions={<Button icon="refresh" onClick={() => setAttempt((a) => a + 1)}>{t("Try again")}</Button>}>{error}</Empty>)}
      {!mod && !error && (
        <Waiting className="gb-drawer-skel" what={tool ? t("Asking GameBanana for this fixer") : t("Asking GameBanana for this mod")}
          hold={tool ? t("GameBanana may be slow right now. You can open the fixer on GameBanana instead") : t("GameBanana may be slow right now. You can open the mod on GameBanana instead")}>
          <Button size="sm" variant="ghost" icon="external" onClick={() => openExternal(url)}>{t("Open on GameBanana")}</Button>
        </Waiting>
      )}
      {mod && (
        <div className="gb-mod">
          <Gallery mod={mod} game={tool ? null : target?.id ?? null} blurred={blurred} shown={shown} setShown={setShown} dragRef={drag}
            onOpen={(i) => setLightbox({ images: mod.images, start: i })} onReveal={() => setReveal(true)} />

          <div className="gb-mod-head">
            {mod.submitter && (
              <span className="gb-mod-by">
                <CreatorLink id={mod.submitter.id} name={mod.submitter.name} avatar={mod.submitter.avatar} modId={mod.id} className="gb-submitter"
                  style={mod.submitter.style} hoverAvatar={mod.submitter.hoverAvatar} />
                <SupportButton links={supportLinks} name={mod.submitter.name} />
              </span>
            )}
            <ModStats key={mod.id} mod={mod} act={!tool}
              onFiles={() => { if (filesRef.current) jumpToElement(filesRef.current); }}
              onComments={() => { if (commentsRef.current) jumpToElement(commentsRef.current); }} />
          </div>
          <div className="gb-mod-tags">
            {mod.character && target && <CharLink browse game={target.id} name={mod.character} className="badge t-accent gb-tag-char" portrait />}
            {mod.character && !target && <Badge tone="accent" icon="characters">{mod.character}</Badge>}
            {target && !tool && <GbOutfitTag game={target.id} character={mod.character} name={mod.name} />}
            {mod.category && mod.category.name !== mod.character && (target && !tool
              ? <CategoryLink game={target.id} category={mod.category} className="badge" />
              : <Badge>{mod.category.name}</Badge>)}
            {mod.version && <Badge title={t("Version")}>{mod.version}</Badge>}
            <RatingTags mod={mod} view={view} />
            {installed.length > 0 && (target?.id === here.id
              ? <>
                <Badge tone="ok" icon="check" title={t("In your mods. Click to see it there")} onClick={() => showInMods()}>{t("Installed")}</Badge>
                <span className="gb-mod-on" title={installed[0]!.enabled ? t("Turn it off") : t("Turn it on")}>
                  <Toggle size="sm" checked={installed[0]!.enabled} onChange={(v) => void setOn(here.id, [installed[0]!], v)} label={installed[0]!.enabled ? t("On") : t("Off")} ariaLabel={mod.name} />
                </span>
              </>
              : <Badge tone="ok" icon="check" title={switches ? t("In your mods. Click to see it there (switches to {game})", { game: switches }) : t("In your mods. Click to see it there")} onClick={() => showInMods()}>{t("Installed")}</Badge>)}
            {archived && (target?.id === here.id
              ? <Badge tone="info" icon="trash" title={t("You removed it before. Reinstalling brings back the settings. Click to see it in Mods, Trash")} onClick={() => go({ view: "library", tab: "archive" })}>{t("Removed")}</Badge>
              : <Badge tone="info" icon="trash" title={t("You removed it before. Reinstalling brings back the settings")}>{t("Removed")}</Badge>)}
          </div>
          <TranslatedLine from={tongue.from} both={tongue.both} original={original} setOriginal={setOriginal} />
          {mod.summary && <p className="gb-summary"><Tr text={mod.summary} /></p>}

          <section ref={filesRef} className="gb-files" aria-label={t("Files")}>
            <h3 className="sub-h">{t("Files")}</h3>
            {tool ? (
              <ToolFiles tool={mod} game={target ?? here} older={older} setOlder={setOlder} />
            ) : (
              <>
                {ban && <p className="hint">{ban}</p>}
                {!target && mod.game && <p className="hint">{t("This is a mod for {game}, which gachamod doesn't manage.", { game: mod.game.name })}</p>}
                {target && needs.length > 0 && <Needs list={needs} game={target} />}
                <FileList mod={mod} game={target} installed={installed} archived={!!archived} older={older} setOlder={setOlder}
                  onInstall={(f, replaces, swap) => install(f, replaces, false, swap)} onShow={showInMods} showTitle={openInMods} onMenu={(el, file, base, same) => setMenu({ el, file, base, same })} />
              </>
            )}
            {!!mod.sources?.length && <Sources list={mod.sources} direct={direct} row={(f, first) => (
              <DirectRow key={f.url} file={f} game={target!.id} installed={installed} main={first && !newest} onInstall={installThere} onShow={showInMods} showTitle={openInMods} />
            )} />}
          </section>

          <DescKeys found={found} onJump={found.anchor ? jumpKeys : undefined} />

          {found.html && (
            <TrHtml box={descRef} html={found.html} className={`gb-desc selectable${blurred ? " is-nsfw" : ""}`} onClick={onDesc} onKeyDown={onDesc} />
          )}

          {mod.about && <About about={mod.about} modId={mod.id} by={mod.submitter?.id} blurred={blurred} onLink={onPlain} />}

          {mod.updatesCount > 0 && (
            <section className="gb-posts">
              <button type="button" className="gb-posts-t" aria-expanded={postsOpen} onClick={() => setPostsOpen((o) => !o)}>
                <Icon name={postsOpen ? "down" : "chevron"} /><span>{t("Update posts")}</span><span className="muted">{mod.updatesCount}</span>
              </button>
              {postsOpen && (posts === null ? <Waiting what={t("Loading update posts")} hold={t("GameBanana may be slow right now. The posts are on the mod's GameBanana page too")} /> : posts === "error" ? (
                <div className="row">
                  <span className="muted">{t("Couldn't load the update posts.")}</span>
                  <Button size="sm" icon="refresh" onClick={() => setPosts(null)}>{t("Try again")}</Button>
                  <Button size="sm" variant="ghost" icon="external" onClick={() => openExternal(url)}>{t("Open on GameBanana")}</Button>
                </div>
              ) : posts.length === 0 ? (
                <div className="row">
                  <span className="muted">{t("GameBanana sent no update posts for this mod.")}</span>
                  <Button size="sm" variant="ghost" icon="external" onClick={() => openExternal(url)}>{t("Open on GameBanana")}</Button>
                </div>
              ) : (
                <ol className="gb-posts-list">
                  {posts.map((p) => <Post key={p.id} post={p} onLink={onPlain} />)}
                </ol>
              ))}
            </section>
          )}

          <div ref={commentsRef}><Comments key={mod.id} modId={mod.id} model={tool ? "Tool" : "Mod"} url={url} onLink={onPlain} /></div>
        </div>
      )}
      {lightbox && <Lightbox images={lightbox.images} start={lightbox.start} onClose={closeLightbox} />}
      {menu && (
        <Popover anchor={menu.el} onClose={() => setMenu(null)} label={t("File actions")} width="14em">
          <Menu items={menu.same ? [
            { label: t("Reinstall"), icon: "install", hint: t("Download this file again and replace the installed copy"), onClick: () => { const m = menu; setMenu(null); void install(m.file, m.same!.id, false, true); } },
            { label: t("Install alongside"), icon: "plus", hint: t("Add this file again as a second mod, keeping the installed one"), onClick: () => { const m = menu; setMenu(null); void install(m.file); } },
            "-",
            { label: removeWords([menu.same]).label, icon: "trash", danger: true, hint: removeWords([menu.same]).title, onClick: () => { const m = menu; setMenu(null); if (target) void trashMods(target.id, [m.same!]); } },
          ] : [
            { label: t("Install alongside"), icon: "plus", hint: t("Add this file as a separate mod and keep {name}", { name: menu.base.name }), onClick: () => { const m = menu; setMenu(null); void install(m.file); } },
            { label: t("Replace {name}", { name: menu.base.name }), icon: "swap", hint: t("Replace the installed file with this one. Options, tags, and on/off state stay"), onClick: () => { const m = menu; setMenu(null); void install(m.file, m.base.id, false, true); } },
          ]} />
        </Popover>
      )}
    </Drawer>
    </div>
    </TranslateContext>
  );
}

function Gallery({ mod, game, blurred, shown, setShown, onOpen, onReveal, dragRef }: {
  mod: GbMod; game: GameId | null; blurred: boolean; shown: number; setShown: (i: number) => void; onOpen: (i: number) => void; onReveal: () => void;
  /** Makes the main picture a drag handle for the mod (ui/dnd.ts). */
  dragRef?: (el: HTMLElement | null) => void;
}) {
  const [broken, setBroken] = useState<Set<number>>(new Set());
  // the thumbnails move by their arrows only (browse.css) and follow the picture shown
  const thumbs = useRef<HTMLDivElement>(null);
  const [all, toggleAll] = useRowOpen("drawer.pictures");
  const edges = useSideScroll(thumbs, [mod.id, mod.images.length, all]);
  useEffect(() => {
    const row = thumbs.current, on = row?.querySelector(".gb-thumb.on");
    if (row && on) reveal(row, on);
  }, [shown, mod.id]);
  const img = mod.images[shown];
  if (!img) return <div className="gb-gallery gb-gallery-empty"><Icon name="image" /><span>{t("No pictures")}</span></div>;
  return (
    <div className={`gb-gallery${blurred ? " is-nsfw" : ""}`}>
      <button ref={dragRef} type="button" className="gb-gallery-main" title={blurred ? t("Show the pictures") : t("Open full size")} onClick={() => (blurred ? onReveal() : onOpen(shown))}>
        {broken.has(shown)
          ? <span className="gb-img-broken"><Icon name="image" /></span>
          : <LazyImg src={imageAt(img, 800)} alt={img.caption ?? mod.name} decoding="async"
              wait={mod.images.length > 1 ? t("Loading picture {n} of {total}", { n: shown + 1, total: mod.images.length }) : t("Loading the picture")}
              onLoad={(e) => game && sawPicture(game, mod, e.currentTarget)} onError={() => setBroken((b) => new Set(b).add(shown))} />}
        {blurred && <span className="gb-nsfw-cover"><span className="gb-nsfw-badge is-inline">18+</span><span className="gb-nsfw-show on-img">{t("Show pictures")}</span></span>}
      </button>
      {mod.images.length > 1 && (
        <div className={`gb-gallery-thumbs-wrap${all ? " is-all" : ""}`}>
        <SideRow scroll={edges}>
        <div ref={thumbs} className={`gb-gallery-thumbs${all ? " is-all" : ""}`} role="listbox" aria-label={t("Pictures")} onKeyDown={(e) => rowKeys(e, ".gb-thumb")}>
          {mod.images.map((m, i) => (
            <button key={`${m.full}-${i}`} type="button" role="option" aria-selected={i === shown} className={`gb-thumb${i === shown ? " on" : ""}`}
              title={m.caption ?? t("Picture {n}", { n: i + 1 })} onClick={() => setShown(i)}>
              <LazyImg src={imageAt(m, 100)} alt="" decoding="async" onLoad={(e) => game && sawPicture(game, mod, e.currentTarget)} onError={(e) => { e.currentTarget.style.visibility = "hidden"; }} />
            </button>
          ))}
        </div>
        </SideRow>
        <ShowAll open={all} onToggle={toggleAll} fits={!edges.left && !edges.right} label={t("Show all {n} pictures", { n: mod.images.length })} />
        </div>
      )}
    </div>
  );
}

/** The file the footer's button takes, the one that is coming (`modId` as below), or the ones that are in (`have`). `most`: no other has more downloads, as the counts beside them
 *  say; else an older version has. The footer comes once the page is read; from then on toasts sit above it. */
function FootFile({ game, modId, name, have, several, most }: { game: GameId; modId: number; name: string; have: string; several: boolean; most: boolean }) {
  const going = useQueueItem(game, modId)?.req.fileName;
  const bar = useRef<HTMLSpanElement>(null);
  useToastFloor(bar);
  return <span ref={bar} className="hint" style={{ marginRight: "auto", minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={going || have || name}>
    {going ? going : have ? t("Installed: {file}", { file: have }) : !several ? name : most ? t("Most players take: {file}", { file: name }) : t("Newest file: {file}", { file: name })}</span>;
}

/** The footer's main button. `modId` -1 when the queue doesn't have the mod; while it does, the button says how far along
 *  it is, and only it redraws as the download moves. */
function FootButton({ game, modId, icon, label, tip, busy, over, onClick }: {
  game: GameId; modId: number; icon: IconName; label: string; tip?: string; busy: boolean; over: ReturnType<typeof useSteady>["over"]; onClick: () => void;
}) {
  const q = useQueueItem(game, modId);
  return <Button variant="primary" icon={icon} busy={busy} className={q ? "gb-foot-far" : undefined} title={q ? t("Click to see it in Downloads") : tip} onClick={onClick} {...over}>{q ? queueLabel(q) : label}</Button>;
}

/** One update post. Its HTML is cleaned once, not on every redraw of the page. */
function Post({ post: p, onLink }: { post: GbUpdate; onLink: (e: MouseEvent | KeyboardEvent) => void }) {
  const html = useMemo(() => (p.text ? sanitizeHtml(p.text) : ""), [p.text]);
  return (
    <li className="gb-post">
      <div className="gb-post-h"><strong><Tr text={p.name} /></strong>{p.version && <Badge>{p.version}</Badge>}<span className="muted">{timeAgo(p.added)}</span></div>
      {p.changes.length > 0 && <ul className="gb-post-changes">{p.changes.map((c, n) => <li key={n}>{c.cat && <span className="gb-post-cat">{c.cat}</span>} <Tr text={c.text} /></li>)}</ul>}
      {html && <TrHtml html={html} className="gb-desc selectable" onClick={onLink} onKeyDown={onLink} />}
    </li>
  );
}

/** The queue item still going for one file, if any (null `game` asks about none). Only a change to that item redraws. */
function useFileQueue(game: GameId | null, fileId: number): QueueItem | undefined {
  return useSyncExternalStore(subscribeQueue, () => (game
    ? getQueue().items.find((i) => i.req.game === game && i.req.fileId === fileId && activeStates.has(i.state))
    : undefined));
}

/** A file row's action. */
function FileAct({ game, fileId, action, what }: { game: GameId | null; fileId: number; action: ReactNode; what: string }) {
  return <RowAct q={useFileQueue(game, fileId)} action={action} what={what} />;
}
/** A row's action: its download's progress while the queue has it, which opens Downloads, else `action`, which does `what`. */
function RowAct({ q, action, what }: { q: QueueItem | undefined; action: ReactNode; what: string }) {
  const steady = useSteady(q ? "queue" : what);
  const shown = q ? (
    <button type="button" className="gb-file-q" onClick={() => go("downloads")}
      title={q.state === "downloading" ? t("Downloading. Click to see it in Downloads") : t("Click to see it in Downloads")}>
      <span className="hint">{queueLabel(q)}</span>
      <Progress value={q.state === "downloading" && q.total ? q.received / q.total : null} label={queueLabel(q)} />
    </button>
  ) : action;
  return shown ? <div className="gb-file-act" {...steady.over} onClickCapture={(e) => { if (!steady.counts()) e.stopPropagation(); }}>{shown}</div> : null;
}

/** The mods the page says this one needs, above its files. */
function Needs({ list, game }: { list: Need[]; game: GameState }) {
  const lib = useLibIndex(game.id);
  return <ul className="gb-file-list gb-needs">{list.map((n) => <NeedRow key={n.id} need={n} game={game.id} lib={lib} />)}</ul>;
}
type Need = NonNullable<GbMod["needs"]>[number];
function NeedRow({ need, game, lib }: { need: Need; game: GameId; lib: LibIndex }) {
  // its own page knows its name best: authors write "Original mod" or "You need this!"
  const [page, setPage] = useState<GbMod | "gone" | null>(null);
  useEffect(() => {
    const c = new AbortController();
    modPage(need.id, c.signal).then((m) => { if (!c.signal.aborted) setPage(m); }, (e) => { if (!c.signal.aborted && isNotFound(e)) setPage("gone"); });
    return () => c.abort();
  }, [need.id]);
  const q = useQueueItem(game, need.id);
  const name = (page && page !== "gone" ? page.name : need.name) || t("another mod");
  const { mods, known } = neededHere(lib, need), mod = mods[0], on = !mod || mods.some((m) => m.enabled);
  const action = known ? <Badge tone={on ? "ok" : "muted"} icon="check" title={mod && t("Open it in Mods")} onClick={mod && (() => revealInMods(game, mod))}>{on ? t("Installed") : t("Installed, off")}</Badge>
    : page === "gone" ? <span className="hint">{t("Not on GameBanana anymore")}</span>
    : <Button icon="install" title={t("Download it and add it to Mods")} onClick={() => installLatest(game, need.id, undefined, lib.archived.has(need.id), false)}>{t("Install")}</Button>;
  return (
    <li className="gb-file">
      <div className="gb-file-main">
        <div className="gb-file-name"><Icon name="layers" /><span>{tx("Needs {mod}", { mod: <button type="button" className="link-btn" title={t("Open the mod's page")} onClick={() => openGbMod(need.id)}>{name}</button> })}</span></div>
      </div>
      <RowAct q={q} action={action} what={known ? "have" : "install"} />
    </li>
  );
}

function FileList({ mod, game, installed, archived, older, setOlder, onInstall, onMenu, onShow, showTitle, actionFor }: {
  mod: GbMod; game: GameState | null; installed: ModEntry[]; archived: boolean; older: boolean; setOlder: (v: boolean) => void;
  /** `swap`: in the place of the file that mod has, which is no update of it. */
  onInstall: (f: GbFile, replaces?: string, swap?: boolean) => void;
  /** A file row's More: `same` is the installed copy of this very file, `base` the mod's installed copy. */
  onMenu: (el: HTMLElement, f: GbFile, base: ModEntry, same?: ModEntry) => void;
  /** Opens an installed copy in Mods. */
  onShow?: (m: ModEntry) => void; showTitle?: string;
  /** Each file's button, in place of Install (a tool's Download). */
  actionFor?: (f: GbFile, newest: boolean) => ReactNode;
}) {
  // a tool's files are scripts, not mods
  const newest = mod.tool ? newestFile(mod) : bestFile(mod);
  const installHint = useHint("install");
  const versions = useVersions(mod, game?.id ?? null, installed);
  const current = mod.files.filter((f) => !f.archived);
  const old = mod.files.filter((f) => f.archived);
  if (!mod.files.length && mod.sources?.length) return null;
  if (!mod.files.length) return <p className="muted">{mod.tool ? t("This fixer has no files to download.") : t("This mod has no files to download.")}</p>;
  const row = (f: GbFile) => {
    const same = installed.find((m) => m.source?.fileId === f.id);
    // the copy it's a version of. null: it goes together with all that are in
    const of = versions.get(f.id), base = installed.find((m) => m.source?.fileId === of) ?? installed[0];
    // the file the installed copy came from: a later file is an update when the update check says so, or when it carries the same name with
    // another version number. Add-ons and other looks aren't
    const baseFile = mod.files.find((x) => x.id === base?.source?.fileId);
    const baseTime = baseFile?.added ?? base?.source?.remoteUpdated ?? base?.installedAt ?? 0;
    let action;
    if (isStandIn(mod, f)) {
      action = <span className="hint">{t("A note, not the mod")}</span>;
    } else if (actionFor) {
      action = actionFor(f, f === newest);
    } else if (!game) {
      action = null;
    } else if (same) {
      action = (
        <div className="row">
          <Badge tone="ok" icon="check" title={onShow ? (showTitle ?? t("Open it in Mods")) : undefined} onClick={onShow && (() => onShow(same))}>{t("Installed")}</Badge>
          <IconButton icon="more" label={t("Reinstall, install alongside, or move to trash")} onClick={(e) => onMenu(e.currentTarget, f, same, same)} />
        </div>
      );
    } else if (isSourceFile(f) && mod.files.some((x) => !isSourceFile(x))) {
      action = <Button variant="ghost" icon="external" title={t("For editing the mod, not for the game. Downloads in your browser")} onClick={() => openExternal(f.downloadUrl)}>{t("Download")}</Button>;
    } else if (base && of === null) {
      action = (
        <div className="gb-file-two">
          <Button icon="plus" title={t("Add this file as a separate mod and keep {name}", { name: base.name })} onClick={() => onInstall(f)}>{t("Install alongside")}</Button>
          <Button variant="ghost" size="sm" icon="swap" title={t("Install this file in place of {name}. Options, tags, and on/off state stay", { name: base.name })} onClick={() => onInstall(f, base.id, true)}>{t("Use this file instead")}</Button>
        </div>
      );
    } else if (base) {
      // a Blender or other source file is never an update, however new
      const isNewer = !isSourceFile(f) && f.added > baseTime && (updateFile(mod, base, installed)?.id === f.id || (!!baseFile && fileStem(f.name) === fileStem(baseFile.name)));
      action = (
        <div className="row">
          <Button variant={f === newest && isNewer ? "primary" : "secondary"} icon={isNewer ? "update" : "swap"}
            title={isNewer ? t("Replace {name} with this file. Options, tags, and on/off state stay", { name: base.name }) : t("Install this file in place of {name}. Options, tags, and on/off state stay", { name: base.name })}
            onClick={() => onInstall(f, base.id, !isNewer)}>{isNewer ? t("Update") : t("Use this file")}</Button>
          <IconButton icon="more" label={t("Install alongside, or replace the installed copy")} onClick={(e) => onMenu(e.currentTarget, f, base)} />
        </div>
      );
    } else if (archived) {
      action = <Button variant={f === newest ? "primary" : "secondary"} icon="install" title={t("Download it again. Your settings, tags, and profile places for it come back")}
        onClick={() => onInstall(f)}>{t("Reinstall")}</Button>;
    } else {
      action = <Button variant={f === newest ? "primary" : "secondary"} icon="install" onClick={() => onInstall(f)} title={t("Download this file and add it to Mods")}
        className={hintClass(installHint && f === newest).trim() || undefined}>{t("Install")}</Button>;
    }
    const scan = f.analysis === "clean" ? null : f.analysis;
    return (
      <li key={f.id} className={`gb-file${f.archived ? " is-archived" : ""}`}>
        <div className="gb-file-main">
          <div className="gb-file-name"><Icon name="file" /><span className="selectable">{f.name}</span></div>
          <div className="gb-file-meta hint">
            <span>{formatBytes(f.size)}</span>
            <span title={new Date(f.added * 1000).toLocaleString()}>{timeAgo(f.added)}</span>
            <span>{tn(f.downloads, "{n} download", "{n} downloads")}</span>
            {scan && <Badge tone={scan === "pending" ? "info" : "warn"} title={t("GameBanana's file check")}>{scan === "pending" ? t("Being checked") : t("Check: {result}", { result: scan })}</Badge>}
            {f.warnings?.map((w) => <Badge key={w} tone="muted" title={t("Flagged by GameBanana's file check")}>{w}</Badge>)}
            {!mod.tool && isSourceFile(f) && <Badge tone="muted" title={t("Files for editing the mod in Blender or another program. The game doesn't load them")}>{t("Source files")}</Badge>}
          </div>
          {f.description && <p className="gb-file-desc"><Tr text={f.description} /></p>}
        </div>
        <FileAct game={actionFor ? null : game?.id ?? null} fileId={f.id} action={action} what={same ? "have" : base ? of === null ? "along" : "use" : "install"} />
      </li>
    );
  };
  return (
    <>
      <ul className="gb-file-list">{current.map(row)}</ul>
      {old.length > 0 && (
        <>
          <button type="button" className="gb-older" aria-expanded={older} onClick={() => setOlder(!older)}>
            <Icon name={older ? "down" : "chevron"} /><span>{t("Older files")}</span><span className="muted">{old.length}</span>
          </button>
          {older && <ul className="gb-file-list">{old.map(row)}</ul>}
        </>
      )}
    </>
  );
}

/** `versionsOf` for the copies that are in and the ones on their way, so the answer is here once they are. Empty until GameBanana answered. */
function useVersions(mod: GbMod, game: GameId | null, installed: ModEntry[]): Map<number, number | null> {
  const [got, setGot] = useState<{ of: string; by: Map<number, number | null> }>({ of: "", by: new Map() });
  const coming = useSyncExternalStore(subscribeQueue, () => getQueue().items.filter((i) => i.req.game === game && i.req.gbModId === mod.id && !i.req.meta.replaces && activeStates.has(i.state)).map((i) => i.req.fileId).join(","));
  const have = mod.tool ? "" : [...new Set([...installed.map((m) => m.source?.fileId ?? 0), ...coming.split(",").map(Number)])].filter(Boolean).sort().join(","), of = `${mod.id}:${have}`;
  useEffect(() => {
    if (!have) return;
    const c = new AbortController();
    void versionsOf(mod, have.split(",").map(Number), c.signal).then((by) => { if (!c.signal.aborted) setGot({ of, by }); }, () => {});
    return () => c.abort();
  }, [of]); // eslint-disable-line react-hooks/exhaustive-deps
  return got.of === of ? got.by : NOT_ASKED;
}
const NOT_ASKED: Map<number, number | null> = new Map();

/** A tool's files with Download, saved in gachamod's fixers folder. Fix on a broken mod runs the one it needs. */
function ToolFiles({ tool, game, older, setOlder }: { tool: GbMod; game: GameState; older: boolean; setOlder: (v: boolean) => void }) {
  const have = useFixerFiles(game.id);
  const busy = useFixerBusy();
  const lib = useLibIndex(game.id);
  // the ones that go into Mods like a mod: a library some mods call is listed as a tool at times
  const [mods, setMods] = useState<ReadonlySet<number>>(NO_FILES);
  useEffect(() => {
    const c = new AbortController(), files = tool.files.filter((f) => !f.archived).slice(0, 6);
    setMods(NO_FILES);
    listed(files, c.signal).then((l) => { if (!c.signal.aborted) setMods(new Set(files.filter((f) => goesInMods(l.get(f.id) ?? null)).map((f) => f.id))); }, () => {});
    return () => c.abort();
  }, [tool]);
  const mine = lib.noted.get(tool.url);
  const action = (f: GbFile, newest: boolean) => {
    if (mods.has(f.id)) {
      return newest && mine ? <Badge tone="ok" icon="check" title={t("Open it in Mods")} onClick={() => revealInMods(game.id, mine)}>{t("Installed")}</Badge>
        : <Button variant={newest ? "primary" : "secondary"} icon="install" title={t("Download this file and add it to Mods")}
            onClick={() => { queueToolFile(game.id, tool, f).catch((e) => toast(errorText(e), true)); }}>{t("Install")}</Button>;
    }
    const got = have.find((x) => x.fileId === f.id);
    if (busy.has(`file:${f.id}`)) return <Button busy disabled>{t("Downloading")}</Button>;
    if (got) {
      return (
        <div className="row">
          <span className="hint">{t("Downloaded")}</span>
          <IconButton icon="install" label={t("Download it again")} onClick={() => void downloadFixer(game.id, tool, f)} />
        </div>
      );
    }
    return (
      <Button variant={newest ? "primary" : "secondary"} icon="downloads" title={t("Save it in gachamod's fixers folder")}
        onClick={() => void downloadFixer(game.id, tool, f)}>{t("Download")}</Button>
    );
  };
  return (
    <>
      {!mods.size && <p className="hint">{t("You don't need to download it yourself. Fix on a broken mod gets the fixer it needs and runs it on that mod.")}</p>}
      <FileList mod={tool} game={game} installed={[]} archived={false} older={older} setOlder={setOlder}
        onInstall={() => {}} onMenu={() => {}} actionFor={action} />
    </>
  );
}

const NO_FILES: ReadonlySet<number> = new Set();
const SOURCE_TIP = t("Opens in your browser. Drop the file you get there on gachamod to install it");
/** What the author's other places give without a visit, by link, as the answers come. */
function useDirect(list: GbSource[] | undefined): Map<string, DirectFiles> {
  const [got, setGot] = useState<{ list?: GbSource[]; by: Map<string, DirectFiles> }>({ by: new Map() });
  useEffect(() => {
    let live = true;
    for (const s of (list ?? []).slice(0, MAX_ASKED)) {
      if (gbLinkTarget(s.url)) continue;
      void sourceFiles(s.url).then((d) => { if (live && d) setGot((g) => ({ list, by: new Map(g.list === list ? g.by : []).set(s.url, d) })); });
    }
    return () => { live = false; };
  }, [list]);
  return got.list === list ? got.by : NOTHING_THERE;
}
const NOTHING_THERE: Map<string, DirectFiles> = new Map();
/** Links asked for their files, and files shown of one: the page of a link has the rest. */
const MAX_ASKED = 6, MAX_THERE = 8;

/** A file on another site, installed like the ones above it. */
function DirectRow({ file: f, game, installed, main, onInstall, onShow, showTitle }: {
  file: DirectFiles["files"][number]; game: GameId; installed: ModEntry[]; main: boolean;
  onInstall: (f: DirectFiles["files"][number], replaces?: string) => void; onShow: (m: ModEntry) => void; showTitle: string;
}) {
  const q = useSyncExternalStore(subscribeQueue, () => getQueue().items.find((i) => i.req.game === game && !i.req.fileId && i.req.url === f.url && activeStates.has(i.state)));
  const same = installed.find((m) => !m.source?.fileId && m.source?.fileName === f.name), base = installed[0];
  const action = same ? <Badge tone="ok" icon="check" title={showTitle} onClick={() => onShow(same)}>{t("Installed")}</Badge>
    : base ? <Button icon="swap" title={t("Install this file in place of {name}. Options, tags, and on/off state stay", { name: base.name })} onClick={() => onInstall(f, base.id)}>{t("Use this file")}</Button>
    : <Button variant={main ? "primary" : "secondary"} icon="install" title={t("Download this file and add it to Mods")} onClick={() => onInstall(f)}>{t("Install")}</Button>;
  return (
    <li className="gb-file">
      <div className="gb-file-main">
        <div className="gb-file-name"><Icon name="file" /><span className="selectable">{f.name}</span></div>
        {(f.size !== null || f.added !== null) && (
          <div className="gb-file-meta hint">
            {f.size !== null && <span>{formatBytes(f.size)}</span>}
            {f.added !== null && <span title={new Date(f.added * 1000).toLocaleString()}>{timeAgo(f.added)}</span>}
          </div>
        )}
      </div>
      <RowAct q={q} action={action} what={same ? "have" : base ? "use" : "install"} />
    </li>
  );
}

/** The author's other places for the mod, as its page on GameBanana lists them: the files of one that gives them (`row`), else a button
 *  that opens it in the browser. */
function Sources({ list, direct, row }: { list: GbSource[]; direct: Map<string, DirectFiles>; row: (f: DirectFiles["files"][number], first: boolean) => ReactNode }) {
  const given = list.flatMap((s) => { const d = direct.get(s.url); return d ? [{ s, d }] : []; });
  return (
    <div className="gb-alts" role="group" aria-label={t("Alternate file sources")}>
      <h4>{t("Alternate file sources")}</h4>
      {given.map(({ s, d }, n) => (
        <div key={s.url} className="gb-direct">
          <p className="hint">{tx("From {site}", { site: <button type="button" className="link-btn" title={t("Opens {url} in your browser", { url: d.page })} onClick={() => openExternal(d.page)}>{s.label === d.site || s.label === s.host ? d.site : `${s.label} (${d.site})`}</button> })}
            {d.files.length > MAX_THERE && ` · ${tn(d.files.length - MAX_THERE, "{n} more there", "{n} more there")}`}</p>
          <ul className="gb-file-list">{d.files.slice(0, MAX_THERE).map((f, i) => row(f, n === 0 && i === 0))}</ul>
        </div>
      ))}
      {list.filter((s) => !direct.has(s.url)).map((s) => (
        <button key={s.url} type="button" className="gb-alt" title={`${s.url}\n${SOURCE_TIP}`} onClick={() => openLink(s.url)}>
          <Icon name="external" /><span><b>{s.label}</b><small>{s.host}</small></span>
        </button>
      ))}
    </div>
  );
}

/** Like on GameBanana, shown while signed in (Settings, GameBanana). */
function LikeButton({ id, name }: { id: number; name: string }) {
  const acc = useAccount();
  const liked = useLiked(id);
  const [busy, setBusy] = useState(false);
  if (!acc.available || !acc.user) return null;
  return (
    <IconButton icon="heart" on={liked} disabled={busy} label={liked ? t("Take back your like on GameBanana") : t("Like on GameBanana")}
      onClick={() => { setBusy(true); void likeMod(id, name, !liked).finally(() => setBusy(false)); }} />
  );
}

/** The mod's content ratings from GameBanana ("Skimpy attire", "Blood and gore"), each opening its own choice in
 *  Settings. A mod marked for adults with no ratings gets one 18+ tag for the main switch. */
function RatingTags({ mod, view }: { mod: GbMod; view: NsfwMode }) {
  const known = mod.ratings.map(ratingOf).filter((r) => !!r);
  if (!known.length) {
    return mod.nsfw && isAdult(mod)
      ? <Badge tone={view === "show" ? undefined : "bad"} title={t("Marked for adults. Click to choose what happens to mods like this")}
          onClick={() => go({ view: "settings", section: "set-nsfw" })}>18+</Badge>
      : null;
  }
  return <>{known.map((r) => (
    <Badge key={r.key} tone={r.adult && view !== "show" ? "bad" : undefined}
      title={t("{about}. Click to choose what happens to mods rated this", { about: r.about })}
      onClick={() => go({ view: "settings", section: `set-rating-${r.key}` })}>{r.label}</Badge>
  ))}</>;
}
