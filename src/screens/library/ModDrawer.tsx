// A mod's details in a drawer (the route's modId, so Back closes it): big preview, its character and creator as
// links, a warning with Fix when a game update broke it, a quick switch for how mods for adults show, name,
// character, tags and notes (every edit with Undo), its parts, keys and in-game options, then the files. The mod's
// switch is at the top and again at the left of the bar at the bottom, where toasts never cover it (ui/toast.tsx
// useToastFloor); both do the same. The heading
// renames the mod on a click, and takes Rename from the menu, F2 or a double-click on the mod's name in the list
// (renaming.ts); a click on the picture picks a new one. For a mod from GameBanana, a right-click anywhere in it (not on a
// link, a field or selected text, which keep their own menus) offers Copy link to this mod first, and Ctrl+Shift+C copies
// it (browse/links.ts pageLink). Owner: LIBRARY area.
import { Component, Fragment, Suspense, lazy, useEffect, useId, useRef, useState, type DragEvent, type ReactNode } from "react";
import { dialogs, errorKind, errorText, library, type GameId, type ModEntry, type Problem } from "../../lib/api";
import { FixerCredit } from "../tools/FixerCredit";
import { fixLabel, isDeadEnd, onlyWrong, possibleFixNote, stopWaiting, takeBackNote, triedNote, useFixerBusy, useModHealth } from "../../lib/fixes";
import { FixCredits } from "../tools/FixCredits";
import { MadeFixes } from "../tools/MadeFixes";
import { holdMods, holdOn, releaseMods, useHolds } from "../../lib/holds";
import { LIKE_NUDGE_AFTER_S } from "../../lib/account";
import { muteDeadEnds, unmute } from "../tools/deadEnds";
import { gbToolId, isAbort, modPage, type GbMod } from "../../lib/gamebanana";
import { ModStats } from "../browse/ModStats";
import { openGbMod } from "../browse/state";
import { copyModLink, copyModName, gbModUrl } from "../browse/links";
import { openMenu } from "../../ui/ContextMenu";
import { removeWords } from "../settings/automatic";
import { sentences, stops, t, tn, tx } from "../../lib/i18n";
import { loadsItself } from "../../lib/games";
import { banLine } from "../../lib/banReports";
import { useProgress } from "../../lib/progress";
import { closeRoute, go, useRoute } from "../../lib/store";
import { useModsFormat } from "../../lib/theme";
import { listsMod, showInMods } from "./reveal";
import { openProblems } from "./problemsPlace";
import { inTauri } from "../../lib/tauri";
import { jumpToElement } from "../../lib/smoothScroll";
import { Button, Drawer, IconButton, Row, Spinner, TextField, Toggle, formatBytes, timeAgo } from "../../ui/kit";
import { AdultSwitch } from "../browse/AdultSwitch";
import { addDropTarget } from "../../ui/DropZone";
import { Icon } from "../../ui/Icon";
import { KeyEditor } from "../../ui/KeyEditor";
import { CharLink, CreatorLink, ModPageLink } from "../../ui/Links";
import { toast, useToastFloor } from "../../ui/toast";
import { record } from "../../lib/history";
import { InGameOptions } from "../ingame/InGameOptions";
import { mainOf } from "../fixes/cards";
import { ActButton } from "../fixes/FixCard";
import { FixQuestion } from "../fixes/FixQuestion";
import { useCardOf } from "../fixes/found";
import { REASONS, updateLine } from "../fixes/words";
import { ModSettings } from "./modset/ModSettings";
import { ModInsides, TopProblems } from "../modtools/ModInsides";
import { downloadAgain, findOnline, problemKey } from "../modtools/problems";
import { characterNames } from "../characters/roster";
import {
  addTag, fixForUpdate, getUpdate, openDetails, openFolder, openModPage, patchMods, previewFromGb, removeTag, renameMod, setAdult, setCharacter,
  clearDrawerSection, drawerSectionFor, noAutoFixTip, ownPreview, previewSaved, putPreview, resetPreview, setFavourite, setNoAutoFix, setOn, setParent, trashMods,
  updateInQueue, useUpdating,
} from "./actions";
import { useQueueStep } from "../browse/cardQueue";
import { publish } from "./data";
import { askLib, libraryTags } from "./LibDialogs";
import { ParentSuggestionLine } from "./SubmodPicker";
import { goesTo } from "./goes";
import { KindLink } from "./ModCard";
import { ModParts } from "./ModParts";
import { Preview, modAdult, pictureOf } from "./Preview";
import { isAdult, unrated, useAdult } from "../../lib/adult";
import { RENAME_EVENT, nameClickedJustNow, type RenameRequest } from "./renaming";
import { RenameTitle } from "../../ui/Rename";
import { OtherLooks } from "./OtherLooks";
import { OutfitField, OutfitTag } from "./OutfitTag";

// three.js is large: the 3D view loads the first time it opens. lazy keeps a failed load, so a failed load is
// forgotten and Try again makes a new lazy component that loads it again
let viewerLoad: Promise<typeof import("./ModViewer")> | null = null;
const loadViewer = () => (viewerLoad ??= import("./ModViewer").catch((e: unknown) => { viewerLoad = null; throw e; }));
let ModViewer = lazy(loadViewer);
const retryViewer = () => { if (!viewerLoad) ModViewer = lazy(loadViewer); };

/** Shows the drawer for the route's modId. `mods` is the game's whole library. `docked`: a pane in the page that
 *  stays open (the "Three panes" Mods layout), saying what it's for while no mod is picked. */
export function ModDrawerHost({ game, mods, loaded, docked }: { game: GameId; mods: ModEntry[]; loaded: boolean; docked?: boolean }) {
  const route = useRoute();
  const id = typeof route.modId === "string" ? route.modId : null;
  const mod = id ? mods.find((m) => m.id === id) : undefined;
  // the one that was open: when it goes, the message about removing it says so already
  const open = useRef<string | null>(null);
  useEffect(() => { if (mod) open.current = mod.id; }, [mod]);
  useEffect(() => {
    if (!id || !loaded || mod) return;
    let live = true;
    library.get(game, id).then((m) => { if (live) publish(game, { changed: [m], removed: [], notes: [] }); })
      .catch((e) => {
        if (!live) return;
        closeRoute(["modId"], true);
        // "invalid" is the library's answer for a mod it has no row for; anything else is a failed read, said as it is
        if (errorKind(e) === "invalid") { if (open.current === id) return; toast(t("That mod isn't installed anymore"), false, { label: t("View trash"), run: () => go({ view: "library", tab: "archive" }) }); }
        else toast(errorText(e), true);
      });
    return () => { live = false; };
  }, [game, id, loaded, mod]);
  if (docked) {
    return mod ? <ModDrawer key={mod.id} game={game} mod={mod} mods={mods} docked onClose={() => closeRoute(["modId"])} /> : (
      <aside className="drawer is-docked mod-pane is-empty" aria-label={t("Mod details")}>
        <Icon name="mods" />
        <p className="hint">{t("Pick a mod to see the details here")}</p>
      </aside>
    );
  }
  return mod ? <ModDrawer game={game} mod={mod} mods={mods} onClose={() => closeRoute(["modId"])} /> : null;
}

/** Keeps a failing 3D view (three.js didn't load, the model broke it) inside its box, with a way back to the picture. */
class ViewerBoundary extends Component<{ children: () => ReactNode; onClose: () => void }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) { return { error }; }
  componentDidCatch(error: Error) { console.error("3D view failed:", error); }
  render() {
    const { error } = this.state;
    if (!error) return this.props.children();
    return (
      <div className="mod-viewer-wrap">
        <div className="mod-viewer is-wait" role="alert">
          <span className="mod-viewer-msg">{t("Couldn't show the 3D view. {error}", { error: error.message })}</span>
          <div className="mod-drawer-picact">
            <Button size="sm" className="on-img" icon="refresh" onClick={() => { retryViewer(); this.setState({ error: null }); }} title={t("Open the 3D view again")}>{t("Try again")}</Button>
            <IconButton size="sm" variant="secondary" className="on-img" icon="x" label={t("Close the 3D view")} onClick={this.props.onClose} />
          </div>
        </div>
      </div>
    );
  }
}

export function ModDrawer({ game, mod, mods, onClose, docked }: { game: GameId; mod: ModEntry; mods: ModEntry[]; onClose: () => void; docked?: boolean }) {
  const ban = banLine({ gbId: mod.source?.modId, name: mod.name, program: !!mod.code });
  const adult = useAdult();
  const health = useModHealth(game).get(mod.id);
  const hold = holdOn(useHolds(game), mod);
  // the problems gachamod is sure of, read with the rest of the mod down in its insides and shown at the top
  const [sure, setSure] = useState<Problem[]>([]);
  // what its card in Problems is about comes first here too, with the same button
  const card = useCardOf(game, mod.id), first = card ? mainOf(card) : null;
  const fileAct = card && first && (card.act === "download" || card.act === "search" || card.act === "update")
    ? <ActButton game={game} card={card} onAct={() => (card.act === "update" ? getUpdate(game, mod) : card.act === "download" ? downloadAgain(game, card.lint!, card.lint!.problems) : findOnline(card.lint!))} /> : null;
  const files = sure.length > 0 && <TopProblems mod={mod} problems={sure} act={fileAct} />;
  const [name, setName] = useState(mod.name);
  const [character, setChar] = useState(mod.character ?? "");
  const [notes, setNotes] = useState(mod.notes ?? "");
  const [tag, setTag] = useState("");
  const [reveal, setReveal] = useState(false);
  const [titleEdit, setTitleEdit] = useState(false);
  const [names, setNames] = useState<string[]>([]);
  const [fetching, setFetching] = useState(false);
  /** The 3D view is open in place of the picture. */
  const [model, setModel] = useState(() => drawerSectionFor(mod.id) === "model");
  const modelFor = useRef(mod.id);
  useEffect(() => {
    if (modelFor.current === mod.id) return;
    modelFor.current = mod.id;
    setModel(drawerSectionFor(mod.id) === "model");
  }, [mod.id]);
  const listId = useId();
  const tagListId = useId();
  const pic = usePreviewSetter(game, mod);
  // follow the mod when it changes elsewhere (a toggle, an undo)
  useEffect(() => { setName(mod.name); }, [mod.name]);
  useEffect(() => { setChar(mod.character ?? ""); }, [mod.character]);
  useEffect(() => { setNotes(mod.notes ?? ""); }, [mod.notes]);
  useEffect(() => { void characterNames(game).then((l) => setNames(l.map((c) => c.name))); }, [game]);
  // another mod in the same drawer (a parent, sub-mod or conflict link): its picture starts hidden again if it's for
  // adults, and a rename under way ends
  useEffect(() => { setReveal(false); setTitleEdit(false); }, [mod.id]);
  // Rename (F2, the menu) and a double-click on the mod's name in the list rename in the heading
  useEffect(() => {
    const ask = (e: Event) => {
      const r = (e as CustomEvent<RenameRequest>).detail;
      if (e.defaultPrevented || r.game !== game || r.id !== mod.id) return;
      e.preventDefault();
      setTitleEdit(true);
    };
    // in the pop-over layout the double-click's second press lands on the backdrop, not on the name
    const dbl = (e: MouseEvent) => {
      if (!nameClickedJustNow(mod.id)) return;
      e.preventDefault();
      e.stopPropagation();
      window.getSelection()?.removeAllRanges();
      setTitleEdit(true);
    };
    window.addEventListener(RENAME_EVENT, ask, true);
    document.addEventListener("dblclick", dbl, true);
    return () => { window.removeEventListener(RENAME_EVENT, ask, true); document.removeEventListener("dblclick", dbl, true); };
  }, [game, mod.id]);
  // a tag on the card (Toggles, Conflict, No ini) opens the drawer at what it names. Some panels load a moment
  // later, so it jumps the moment the panel shows up, and gives up after a few seconds
  useEffect(() => {
    const sec = drawerSectionFor(mod.id);
    if (!sec) return;
    if (sec === "model") { setModel(true); clearDrawerSection(); return; }
    const sel = { parts: ".mod-parts", keys: "#mod-keys", conflicts: ".mi-conflicts", files: ".mod-drawer-facts", ingame: ".mi-ingame" }[sec];
    const find = () => document.querySelector<HTMLElement>(`.mod-drawer ${sel}`);
    const now = find();
    if (now) { clearDrawerSection(); jumpToElement(now); return; }
    let timer = 0;
    const watch = new MutationObserver(() => {
      const el = find();
      if (!el) return;
      stop();
      clearDrawerSection();
      jumpToElement(el);
    });
    const stop = () => { watch.disconnect(); window.clearTimeout(timer); };
    timer = window.setTimeout(() => { stop(); clearDrawerSection(); }, 4000);
    watch.observe(document.querySelector(".mod-drawer") ?? document.body, { childList: true, subtree: true });
    return stop;
  }, [mod.id]);

  const saveChar = () => {
    const c = character.trim();
    if (c === (mod.character ?? "")) return;
    void setCharacter(game, [mod], names.find((n) => n.toLowerCase() === c.toLowerCase()) ?? c, true);
  };
  const saveTag = () => {
    const tg = tag.trim();
    setTag("");
    if (tg) void addTag(game, [mod], tg);
  };
  const getPreview = async () => { setFetching(true); await previewFromGb(game, mod); setFetching(false); };

  const parentMod = mod.parent ? mods.find((m) => m.id === mod.parent) : undefined;
  const subs = mods.filter((m) => m.parent === mod.id);
  // hidden: the details look like those of a mod without a picture, and there's nothing to reveal
  const picture = pictureOf(mod, adult);
  const blurred = picture.blur && !reveal;
  // nobody rated it: its picture hides or blurs with the ones for adults until the player says it's fine
  const mayBeFine = !!mod.preview && (picture.blur || !picture.src) && unrated(modAdult(mod));
  const broken = health && health.status !== "fixed" && health.status !== "ok";
  // no fix here gets it to show: a new version from its author does
  const dead = !!health && isDeadEnd(health);
  const fixerBusy = useFixerBusy();
  const fixFill = useProgress("fixes_apply");
  // opened away from its list in Mods (a profile, Updates, another character): a way to it
  const route = useRoute();
  const panes = useModsFormat() === "panes";
  const elsewhere = !listsMod(route, mod);
  // the switch at the top and the one in the bar at the bottom
  const flip = (v: boolean, shift: boolean) => void setOn(game, [mod], v, mods, undefined, shift);
  const flipTip = mod.enabled || !mod.character ? undefined : t("Shift+click keeps {name}'s other mods on too", { name: mod.character });
  const bar = useRef<HTMLSpanElement>(null);
  useToastFloor(bar);
  // a right-click on the drawer itself: the mod's link first. Listened for on the document, so the drawer's links,
  // fields and rows with menus of their own answer first and stop it, and the shell's menu after it never shows
  const gbId = mod.source?.site === "gamebanana" ? mod.source.modId : 0;
  useEffect(() => {
    const h = (e: MouseEvent) => {
      const el = e.target instanceof Element ? e.target : null;
      const box = bar.current?.closest(".mod-drawer");
      if (e.defaultPrevented || !el || !box?.contains(el) || el.closest("input, textarea, [contenteditable=true], a[href]")) return;
      if (window.getSelection()?.toString().trim()) return;
      e.preventDefault();
      e.stopPropagation();
      openMenu(e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : el, gbId > 0 ? [
        copyModLink(mod.source?.url || gbModUrl(gbId), true),
        copyModName(mod.name),
        { label: t("View in Browse"), icon: "browse", onClick: () => go({ view: "browse", modId: gbId }) },
      ] : [copyModName(mod.name)]);
    };
    document.addEventListener("contextmenu", h);
    return () => document.removeEventListener("contextmenu", h);
  }, [gbId, mod.source?.url, mod.name]);
  return (
    <Drawer className={docked ? "mod-drawer mod-pane" : "mod-drawer"} docked={docked} onClose={onClose}
      title={<span className="mod-drawer-t">
        <RenameTitle as="span" value={mod.name} label={t("Mod name")} editing={titleEdit} onEditing={setTitleEdit}
          onRename={(n) => void renameMod(game, mod, n)} />
        {elsewhere && (
          <button type="button" className="qlink mod-drawer-link" onClick={() => showInMods(game, mod, panes)}
            title={mod.character ? t("Opens {name}'s mods in Mods, with this one picked", { name: mod.character }) : t("Opens the mod's list in Mods, with the mod picked")}>
            {t("Show in Mods")}
          </button>
        )}
        {mod.source?.site === "gamebanana" && mod.source.modId > 0 && <ModPageLink modId={mod.source.modId} url={mod.source.url} name={t("View in Browse")} className="mod-drawer-link" />}
      </span>}
      actions={<Toggle checked={mod.enabled} onChange={flip} label={mod.enabled ? t("On") : t("Off")} ariaLabel={mod.name} title={flipTip} />}
      footer={<>
        <span ref={bar} className="mod-drawer-switch">
          <Toggle checked={mod.enabled} onChange={flip} label={mod.enabled ? t("On") : t("Off")} ariaLabel={mod.name} title={flipTip} />
        </span>
        <Button variant="danger" icon="trash" onClick={() => { onClose(); void trashMods(game, [mod]); }}
          title={removeWords([mod]).title}>{removeWords([mod]).label}</Button>
        <span className="grow" />
        <Button variant="ghost" onClick={onClose}>{t("Close")}</Button>
      </>}>
      {model && !blurred ? (
        <div className="mod-drawer-hero">
          <ViewerBoundary key={mod.id} onClose={() => setModel(false)}>
            {() => <Suspense fallback={<div className="mod-viewer-wrap"><div className="mod-viewer is-wait"><span className="mod-viewer-msg"><span className="spin" aria-hidden="true" />{t("Opening the 3D view")}</span></div></div>}>
              <ModViewer game={game} modId={mod.id} onClose={() => setModel(false)} saving={pic.busy}
                onSnapshot={(png) => void pic.fromBlob(png, "preview.png")} />
            </Suspense>}
          </ViewerBoundary>
        </div>
      ) : (
      <div ref={pic.heroRef} className={`mod-drawer-hero can-pick${pic.over ? " is-drop" : ""}`}
        title={blurred ? t("The picture is blurred because the mod is for adults") : t("Click to change the picture, or drop one here")}
        onClick={(e) => {
          if (!(e.target as HTMLElement).closest(".mod-drawer-img")) return;
          if (blurred) setReveal(true); else if (!pic.busy) void pic.pick();
        }}
        onDragOver={pic.onDragOver} onDragLeave={() => pic.setOver(false)} onDrop={pic.onDrop}>
        <Preview key={mod.id} className="mod-drawer-img" src={picture.src} blur={blurred} icon="mods" alt={mod.name} wait={t("Loading the picture")} />
        <div className="mod-drawer-picact">
          {!blurred && mod.iniCount > 0 && !loadsItself(game) && (
            <Button size="sm" className="on-img" icon="model" onClick={() => setModel(true)}
              title={t("Shows the model with the toggles as they are now")}>{t("View in 3D")}</Button>
          )}
          {mayBeFine && <Button size="sm" className="on-img" icon="check" onClick={() => void setAdult(game, [mod], false)}
            title={t("Nobody has rated this mod, so the picture hides together with the ones for adults. Click to always show it")}>{t("Fine for everyone")}</Button>}
          {!mod.preview && mod.source && (
            <Button size="sm" className="on-img" icon="downloads" busy={fetching} onClick={() => void getPreview()} title={t("Download the first picture from the GameBanana page")}>
              {t("Get preview from GameBanana")}
            </Button>
          )}
          <IconButton size="sm" variant="secondary" className="on-img" icon="edit" disabled={pic.busy} onClick={() => void pic.pick()}
            label={mod.customPreview ? t("Change the preview: pick an image, drop one here, or paste one with Ctrl+V") : t("Set the preview: pick an image, drop one here, or paste one with Ctrl+V")} />
          {mod.customPreview && (
            <Button size="sm" className="on-img" icon="undo" disabled={pic.busy} onClick={() => void pic.clear()}
              title={t("Go back to the picture the mod came with")}>{t("Reset preview")}</Button>
          )}
        </div>
        {pic.over && <span className="mod-drawer-drop" aria-hidden="true">{t("Drop to use as the preview")}</span>}
        {blurred && <Button size="sm" className="mod-drawer-reveal on-img" icon="eye" onClick={() => setReveal(true)} title={t("The picture is blurred because the mod is for adults")}>{t("Show")}</Button>}
        {mod.updateAvailable && mod.source && (
          <div className="mod-drawer-badges">
            <UpdateButton game={game} mod={mod} primary title={t("Download the newest version from GameBanana")} />
          </div>
        )}
      </div>
      )}

      <p className="mod-drawer-who">
        {mod.character ? <CharLink game={game} name={mod.character} portrait /> : <KindLink mod={mod} />}
        <OutfitTag game={game} mod={mod} />
        {mod.source?.submitter && t("by {creator}").split("{creator}").map((part, i) => (
          <Fragment key={i}>{i > 0 && <CreatorLink name={mod.source!.submitter!} modId={mod.source!.modId} />}{part.trim() && <span className="hint">{part.trim()}</span>}</Fragment>
        ))}
        {mod.version && <span className="hint"> · v{mod.version.replace(/^v/i, "")}</span>}
        {mod.code && <span className="hint" title={t("Brings a program or script that runs in the game")}> · {t("Program")}</span>}
      </p>
      {ban && <p className="hint mod-drawer-ban">{ban}</p>}
      {mod.source?.site === "gamebanana" && mod.source.modId > 0 && <GbStats key={mod.source.modId} mod={mod} modId={mod.source.modId} />}

      {mod.parent && (
        <div className="mod-drawer-family">
          <Icon name="link" />
          {parentMod
            ? <span>{tx("Sub-mod of {mod}", { mod: <button type="button" className="link-btn" onClick={() => openDetails(parentMod)} title={t("Open {parent}. {mod} turns off with it and comes back with it", { parent: parentMod.name, mod: mod.name })}>{parentMod.name}</button> })}</span>
            : <span className="hint">{t("The mod it went with isn't installed anymore")}</span>}
          <Button size="sm" variant="ghost" onClick={() => askLib({ kind: "parent", game, mod })} title={t("Pick another mod it goes with")}>{t("Change")}</Button>
          <Button size="sm" variant="ghost" onClick={() => void setParent(game, mod, "", mods)}
            title={t("Make it a separate mod again")}>{t("Unlink")}</Button>
        </div>
      )}
      {subs.length > 0 && (
        <div className="mod-drawer-family">
          <Icon name="link" />
          <span className="hint" title={t("Add-ons that turn on and off with this mod")}>{t("Sub-mods")}</span>
          {subs.map((s) => (
            <span key={s.id} className="mod-drawer-sub">
              <Toggle size="sm" checked={s.enabled} onChange={(v, shift) => void setOn(game, [s], v, mods, undefined, shift)} label={<span className="sr-only">{s.enabled ? t("{mod} is on", { mod: s.name }) : t("{mod} is off", { mod: s.name })}</span>} />
              <button type="button" className="link-btn" onClick={() => openDetails(s)} title={t("Open {mod}", { mod: s.name })}>{s.name}</button>
            </span>
          ))}
        </div>
      )}
      <ParentSuggestionLine game={game} mod={mod} mods={mods} />
      <OtherLooks game={game} mod={mod} mods={mods} />

      {!hold && first && files}
      {broken && (
        <div className="note t-warn mod-drawer-health" role="status">
          <Icon name="warn" />
          <div className="mod-drawer-health-t">
            <strong>{updateLine(health)}</strong>
            {health.reasons.length > REASONS && <span>{stops(health.reasons)}</span>}
            {triedNote(health) && <span>{stops([triedNote(health)!], true)}</span>}
            <span className="mod-drawer-health-a">
              {!dead && card?.act === "update" && <UpdateButton game={game} mod={mod} primary title={t("The author has a newer file, which most likely fixes this")} />}
              {dead && (mod.source ? (<>
                <UpdateButton game={game} mod={mod} primary={mod.updateAvailable} title={t("Looks on GameBanana for a newer file of this mod and downloads it")} />
                <Button size="sm" variant="ghost" icon="browse" onClick={() => openModPage(mod)}
                  title={t("Open the mod's GameBanana page. The author or the comments often say when a fix is coming")}>{t("Open mod page")}</Button>
              </>) : (
                <Button size="sm" icon="search" onClick={() => go({ view: "browse", search: mod.name })}
                  title={t("Search GameBanana for a newer version of this mod")}>{t("Search GameBanana")}</Button>
              ))}
              {dead && (
                <Button size="sm" icon="bell-off" onClick={() => void muteDeadEnds(game, [{ modId: mod.id, name: mod.name, enabled: mod.enabled }])}
                  title={mod.enabled ? t("Turns the mod off and hides the warning until you install a newer version. Undo turns it back on") : t("Hide this warning until you install a newer version")}>{mod.enabled ? t("Turn off and wait") : t("Wait for an update")}</Button>
              )}
              {health.status !== "unfixable" && (
                <Button size="sm" variant={health.reviewed === false ? "secondary" : "primary"} icon="wand" busy={fixerBusy.has(`mod:${mod.id}`)} progress={fixFill} onClick={() => void fixForUpdate(game, [mod])}
                  title={onlyWrong(health) ? takeBackNote() : t("Updates the mod's .ini for the game update. Undo puts the old one back")}>{fixLabel(health, fixerBusy.has(`mod:${mod.id}`))}</Button>
              )}
              {health.status === "unfixable" && health.tool && (
                <Button size="sm" variant={health.tried || health.needsAuthor || health.reviewed === false ? undefined : "primary"} icon="wand" busy={fixerBusy.has(`mod:${mod.id}`)} onClick={() => void fixForUpdate(game, [mod])}
                  title={sentences([
                    t("Gets {tool} from {site} and runs it on this mod.", { tool: health.tool.name, site: gbToolId(health.tool.url) !== null ? "GameBanana" : "GitHub" }),
                    health.tried && t("gachamod gets the fixer's newest version first."),
                    health.needsAuthor && t("The fixer may not help: the game changed the model, which a fixer can't redo."),
                    t("A backup is kept and Undo puts it back"),
                  ].filter((x): x is string => !!x))}>{fixLabel(health, fixerBusy.has(`mod:${mod.id}`))}</Button>
              )}
              {fixerBusy.has("waiting") && fixerBusy.has(`mod:${mod.id}`) && (
                <Button size="sm" variant="ghost" onClick={stopWaiting}
                  title={t("Carry on now with what the fixer changed so far")}>{t("Stop waiting")}</Button>
              )}
              {(health.status !== "unfixable" || health.tool) && <Button size="sm" variant="ghost" icon="wand" onClick={() => openProblems("fixers")} title={t("Open the fixers in Mods › Problems")}>{t("Mod fixers")}</Button>}
              {!dead && <Button size="sm" variant="ghost" icon="bell-off" onClick={() => void holdMods(game, [mod], "update")}
                title={t("Hide this warning until you install a newer version")}>{t("Wait for an update")}</Button>}
              <Button size="sm" variant="ghost" icon="hide" onClick={() => void holdMods(game, [mod], "ignore")}
                title={t("Hide every warning about this mod, conflicts included")}>{t("Ignore problems")}</Button>
            </span>
            <FixCredits credits={health.credits} but={health.tool} />
            {health.reviewed === false && !health.tried && (health.status !== "unfixable" || health.tool) && <span className="hint">{possibleFixNote(health.votes)}</span>}
            {health.status === "unfixable" && health.tool && <FixerCredit tool={health.tool} />}
          </div>
        </div>
      )}
      <MadeFixes game={game} modId={mod.id} />
      <FixQuestion key={`asks:${mod.id}`} game={game} mod={mod} />

      {!hold && !first && files}

      {hold && (
        <div className="note mod-drawer-health" role="status">
          <Icon name={hold.kind === "update" ? "bell-off" : "hide"} />
          <div className="mod-drawer-health-t">
            <strong>{hold.kind === "update" ? t("Waiting for an update from the author") : t("Ignoring this mod's problems")}</strong>
            <span className="mod-drawer-health-a">
              {hold.kind === "update" && mod.source && (<>
                <UpdateButton game={game} mod={mod} title={t("Looks on GameBanana for a newer file of this mod and downloads it")} />
                <Button size="sm" variant="ghost" icon="browse" onClick={() => openModPage(mod)}
                  title={t("Open the mod's GameBanana page. The author or the comments often say when a fix is coming")}>{t("Open mod page")}</Button>
              </>)}
              {/* muted and turned off together: Unmute turns it back on too (tools/deadEnds.ts) */}
              {hold.off && !mod.enabled
                ? <Button size="sm" variant="ghost" icon="eye" onClick={() => void unmute(game, { modId: mod.id, name: mod.name })}
                    title={t("Turn this mod back on and warn about it again")}>{t("Turn on and unmute")}</Button>
                : <Button size="sm" variant="ghost" icon="eye" onClick={() => void releaseMods(game, [mod])}
                    title={hold.kind === "update" ? t("Stop waiting and show the warning again now") : t("Warn about the problems again")}>{t("Show problems again")}</Button>}
            </span>
          </div>
        </div>
      )}

      {isAdult(modAdult(mod)) && (
        <div className="mod-drawer-adult">
          <span className="field-l" title={t("Applies to every mod marked for adults, everywhere in the app")}>{t("Mods for adults")}</span>
          <AdultSwitch />
        </div>
      )}

      <div className="mod-drawer-fields">
        {/* Enter saves the name the way leaving the field does */}
        <div style={{ display: "contents" }} onKeyDown={(e) => { if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); e.target.blur(); } }}>
          <TextField label={t("Name")} value={name} onChange={setName}
            onBlur={() => { if (name.trim() && name.trim() !== mod.name) void renameMod(game, mod, name); else setName(mod.name); }} />
        </div>
        <label className="field mod-drawer-char">
          <span className="field-l">{t("Character")}</span>
          <input list={listId} value={character} placeholder={t("Who it is for")} spellCheck={false}
            onChange={(e) => setChar(e.target.value)} onBlur={saveChar}
            onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
          <datalist id={listId}>{names.map((n) => <option key={n} value={n} />)}</datalist>
        </label>
        <OutfitField game={game} mod={mod} />

        <div className="field mod-drawer-tags">
          <span className="field-l">{t("Tags")}</span>
          <span className="mod-drawer-taglist">
            {mod.tags.map((tag) => (
              <span key={tag} className="chip mod-tag">
                <button type="button" className="chip-t" title={t("Show every mod tagged \"{tag}\" in Mods", { tag })}
                  onClick={() => go({ view: "library", search: tag })}>{tag}</button>
                <button type="button" aria-label={t("Remove the tag \"{tag}\"", { tag })} title={t("Remove the tag \"{tag}\"", { tag })}
                  onClick={() => void removeTag(game, [mod], tag)}><Icon name="x" /></button>
              </span>
            ))}
            <input className="mod-drawer-tagin" list={tagListId} value={tag} placeholder={t("Add a tag")} spellCheck={false}
              onChange={(e) => setTag(e.target.value)} onBlur={saveTag}
              onKeyDown={(e) => { if (e.key === "Enter" || e.key === ",") { e.preventDefault(); saveTag(); } }} />
            <datalist id={tagListId}>
              {libraryTags(mods).filter((k) => !mod.tags.some((x) => x.toLowerCase() === k.toLowerCase())).map((k) => <option key={k} value={k} />)}
            </datalist>
          </span>
        </div>

        <TextField label={t("Notes")} multiline value={notes} onChange={setNotes} placeholder={t("Anything to remember about it")}
          onBlur={() => { if (notes.trim() !== (mod.notes ?? "")) void patchMods(game, [mod], () => ({ notes }), t("Changed the notes of {mod}", { mod: mod.name })); }} />

        <div className="mod-drawer-flags">
          <Toggle checked={mod.favorite} onChange={(v) => void setFavourite(game, [mod], v)} label={t("Favourite")} />
          <span title={t("Marks it for adults, so it's hidden, blurred or shown like every other mod for adults")}><Toggle checked={mod.nsfw || isAdult(modAdult(mod))} onChange={(v) => void setAdult(game, [mod], v)} label={t("For adults")} /></span>
          {!loadsItself(game) && !mod.goes && <span title={noAutoFixTip()}><Toggle checked={!!mod.noAutoFix} onChange={(v) => void setNoAutoFix(game, [mod], v)} label={t("Exclude from automatic fixes")} /></span>}
        </div>
      </div>

      <section id="mod-keys" className="mod-drawer-sec">
        <ModParts game={game} mod={mod} />
        <ModSettings game={game} mod={mod} />
        <KeyEditor game={game} modId={mod.id} />
        <InGameOptions game={game} modId={mod.id} />
        <ModInsides mod={mod} onCertain={setSure} first={first ? problemKey(first) : undefined} />
      </section>

      <div className="mod-drawer-facts">
        {mod.source && (
          <Row label="GameBanana">
            <button type="button" className="link-btn" onClick={() => openModPage(mod)} title={t("Open the mod's page")}>{t("Mod {id}", { id: String(mod.source.modId) })}</button>
          </Row>
        )}
        {mod.goes && <Row label={t("Goes into")}><span title={goesTo(mod.goes).title}>{goesTo(mod.goes).place}</span></Row>}
        <Row label={t("Size")}>{loadsItself(game) || mod.goes ? t("{size}, {files}", { size: formatBytes(mod.sizeBytes), files: tn(mod.fileCount, "{n} file", "{n} files") }) : t("{size}, {files}, {inis}", { size: formatBytes(mod.sizeBytes), files: tn(mod.fileCount, "{n} file", "{n} files"), inis: tn(mod.iniCount, "{n} ini", "{n} inis") })}</Row>
        {mod.installedAt > 0 && <Row label={t("Added")}>{timeAgo(mod.installedAt)}</Row>}
        <Row label={t("Folder")}>
          <span className="mod-drawer-path mono selectable" title={mod.path}>{mod.relPath}</span>
          <Button size="sm" icon="folder" onClick={() => openFolder(mod)} title={t("Open the folder in File Explorer")}>{t("Open")}</Button>
        </Row>
      </div>
    </Drawer>
  );
}

/** An Update button, or once the update is on its way, what the download queue is doing with it (Downloading opens
 *  Downloads, Pick parts opens the picker), so it never offers the same update twice. */
function UpdateButton({ game, mod, primary, title }: { game: GameId; mod: ModEntry; primary?: boolean; title: string }) {
  const step = useQueueStep(game, mod.source?.modId ?? 0);
  const finding = useUpdating(mod.id);
  if (step) {
    const q = updateInQueue(step);
    return <Button size="sm" icon={q.icon} onClick={q.run} title={q.title}>{q.label}</Button>;
  }
  return (
    <Button size="sm" variant={primary ? "primary" : "secondary"} icon={primary ? "update" : "downloads"} busy={finding}
      onClick={() => void getUpdate(game, mod)} title={finding ? t("Finding the newer file on GameBanana") : title}>{finding ? t("Finding file") : t("Update")}</Button>
  );
}

/** Like, subscribe and thank on its GameBanana page, with the page's counts. Downloads and comments open the page. */
function GbStats({ mod, modId }: { mod: ModEntry; modId: number }) {
  const [page, setPage] = useState<GbMod | null | undefined>(undefined);
  useEffect(() => {
    const ask = new AbortController();
    modPage(modId, ask.signal).then(setPage, (e: unknown) => { if (!isAbort(e)) setPage(null); });
    return () => ask.abort();
  }, [modId]);
  if (page === null) return null;
  if (!page) return <p className="mod-drawer-gb hint"><Spinner /> {t("Asking GameBanana for the likes")}</p>;
  const old = mod.installedAt > 0 && Date.now() / 1000 - mod.installedAt > LIKE_NUDGE_AFTER_S;
  return (
    <div className="mod-drawer-gb">
      <ModStats mod={page} act nudge={old} onFiles={() => openGbMod(modId)} onComments={() => openGbMod(modId)} />
    </div>
  );
}

const IMAGE_EXTS = ["png", "jpg", "jpeg", "webp", "gif"];
const extOfPath = (p: string) => p.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() ?? "";
const extOfType = (type: string) => ({ "image/png": "png", "image/jpeg": "jpg", "image/webp": "webp", "image/gif": "gif" } as Record<string, string>)[type] ?? null;
const NOT_AN_IMAGE = t("Use a PNG, JPG, WebP, or GIF image");

/** Setting the mod's own preview: pick a file, drop one on the preview (Tauri gives paths, the browser gives
 *  files) or paste one while the drawer is open. */
function usePreviewSetter(game: GameId, mod: ModEntry) {
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const heroRef = useRef<HTMLDivElement>(null);
  const modRef = useRef(mod);
  modRef.current = mod;

  const show = (e: ModEntry) => previewSaved(game, e);
  /** Set a preview. Undo puts back the user's own one from before, or the picture the mod came with. */
  const run = async (work: () => Promise<ModEntry>) => {
    const m = modRef.current;
    setBusy(true);
    try {
      const own = await ownPreview(game, m);
      show(await work());
      // the new picture shows in place: Ctrl+Z still puts the old one back
      record({
        label: t("New preview for {mod}", { mod: m.name }),
        undo: async () => show(own ? await putPreview(game, m.id, own.blob, own.ext) : await library.clearPreview(game, m.id)),
        redo: async () => show(await work()),
      }, true);
    } catch (e) { toast(errorText(e), true); }
    finally { setBusy(false); }
  };
  const fromPath = (path: string) => {
    if (!IMAGE_EXTS.includes(extOfPath(path))) { toast(NOT_AN_IMAGE, true); return; }
    const id = modRef.current.id;
    void run(() => library.setPreview(game, id, path));
  };
  const fromBlob = async (blob: Blob, name = "") => {
    const ext = extOfType(blob.type) ?? (IMAGE_EXTS.includes(extOfPath(name)) ? extOfPath(name) : null);
    if (!ext) { toast(NOT_AN_IMAGE, true); return; }
    const id = modRef.current.id;
    // a copy the webview keeps, so redo still works after a dropped file is moved or deleted
    const data = new Blob([await blob.arrayBuffer()]);
    void run(() => putPreview(game, id, data, ext));
  };

  const pick = async () => {
    if (inTauri()) {
      const r = await dialogs.pickFiles({ title: t("Pick a preview image"), extensions: IMAGE_EXTS });
      if (r?.[0]) fromPath(r[0]);
      return;
    }
    // the browser demo has no file dialog command: a plain file input does the same
    const input = document.createElement("input");
    input.type = "file";
    input.accept = IMAGE_EXTS.map((x) => `.${x}`).join(",");
    input.onchange = () => { const f = input.files?.[0]; if (f) void fromBlob(f, f.name); };
    input.click();
  };
  const clear = async () => {
    setBusy(true);
    try { await resetPreview(game, modRef.current); }
    finally { setBusy(false); }
  };

  // paste an image anywhere while the drawer is open (text pastes into a field are left alone)
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const data = e.clipboardData;
      const file = Array.from(data?.items ?? []).find((i) => i.kind === "file" && i.type.startsWith("image/"))?.getAsFile();
      if (!file) return;
      const el = e.target as HTMLElement | null;
      if (el?.closest("input, textarea, [contenteditable]") && data?.types.includes("text/plain")) return;
      e.preventDefault();
      void fromBlob(file, file.name);
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [game]);

  // drops in the app arrive as paths through the window's drop handler
  useEffect(() => addDropTarget({
    el: () => heroRef.current,
    accepts: (paths) => paths.length === 1 && IMAGE_EXTS.includes(extOfPath(paths[0]!)),
    onOver: setOver,
    onDrop: (paths) => fromPath(paths[0]!),
  }), [game]);

  // drops in the browser demo carry the file itself
  const onDragOver = (e: DragEvent) => {
    if (!e.dataTransfer.types.includes("Files")) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    setOver(true);
  };
  const onDrop = (e: DragEvent) => {
    const f = e.dataTransfer.files[0];
    setOver(false);
    if (!f) return;
    e.preventDefault();
    void fromBlob(f, f.name);
  };

  return { busy, over, setOver, heroRef, pick, clear, onDragOver, onDrop, fromBlob };
}
