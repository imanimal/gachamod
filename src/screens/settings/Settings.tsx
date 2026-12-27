// Settings (global), for changing one thing fast: one page at a time, picked from a list in groups on the left
// (Paged.tsx), every setting in the search across the top and in the global search (settingsSearch.ts), every change
// saved at once. A page, a panel on one or a single setting is a route: go({ view: "settings", section: "mods" }),
// "storage" or "set-trash-days". Page names are a word or two ("Mods") with a tip listing what is on them. Panel names
// say what is in them ("Downloads and installing"): a panel holds one kind of setting, and a new kind gets its own
// panel with its own name rather than a row under a vague heading.
// What most people change shows first. A page's panels for tinkerers sit after its "Advanced settings" row (`more`),
// closed until opened, and pages only tinkerers need are in the Advanced group at the end of the list, also closed.
// The search finds everything either way, and a route opens what's on the way. settingsSearch.ts marks the same
// panels `more`, and settingsSearch.test.ts checks the two agree. A panel shown on two pages (`copy`) has its ids on
// one of them only.
// Owner: SETTINGS/AI area.
import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from "react";
import { Badge, Button, Checkbox, Confirm, PageHeader, Panel, Select, Toggle, Waiting } from "../../ui/kit";
import { GameBadge } from "../../ui/GameBadge";
import { toast } from "../../ui/toast";
import { about, app, dialogs, errorText, fixes, games, integrations, pakLoader, settings, shell, xxmi, type GameId, type GameState, type Integration, type ToolLink, type XxmiStatus } from "../../lib/api";
import { gameMeta, gameName, gameShort, loadsItself, needsPakLoader } from "../../lib/games";
import { t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { runsHere } from "../../lib/platform";
import { allGames, go, refreshGames, setGames, useGames, useOnlyGame } from "../../lib/store";
import { focusGame } from "../../shell/commands";
import { openKofi } from "../../lib/support";
import { useSupporters } from "../../lib/supporters";
import { More, Paged } from "./Paged";
import { forgetLists } from "./ListTools";
import "./settings.css";
import { AccountSection } from "./AccountSection";
import { askPakLoader } from "./PakLoader";
import { ProgramLoader } from "./ProgramLoader";
import { HotkeysSection, KeyListKeySection, MenuKeysSection, ShortcutsSection } from "./HotkeysSection";
import { TransferSection, UpdateRow } from "./SettingsTransfer";
import { AppearanceSection, CustomThemesSection, GeneralSection, GraphicsSection, LayoutSection } from "./Appearance";
import { AdultRatingsSection, AdultSection, AutomaticSection, CreatorsSection, InstallingSection, ModsReloadSection, ModsSection, NewModsSection, StorageSection } from "./Sections";
import { BrowseSection } from "../browse/BrowseSettings";
import { AiSection } from "./AiSection";
import { LaunchSections, RunnerSection } from "./Launch";
import { ExtensionsSection } from "../extensions/ExtensionsSection";
import { ADVANCED, PAGES, morePanels, sectionOf } from "./settingsSearch";
import { panelFor, registerPanels, underMore } from "./menuSearch";
import { SetRow, openXxmi, useSetting } from "./parts";
import { onLinux, onWindows } from "../../lib/platform";
import { CAN_TEST, useTesting } from "../../lib/testing";
import { previewThemes } from "../../lib/themeSheets";
import { FunSection } from "./FunSection";
import { BackgroundSection, DesktopShortcutsSection } from "./DesktopShortcuts";
import { AdminRow, FeedbackSection, LogsSection, PrivacySection } from "./Feedback";
import { TesterSection } from "./TesterSection";
import { OnlineLookupsSection } from "./OnlineLookups";
import { Installing, SetupError } from "./LoaderInstall";
import { LicencesRow } from "./Licences";
import { openFirst } from "../first/state";
import { MovePanel } from "../modtools/MovePanel";
import { HashLookupPanel, PacksPanel } from "../modtools/ToolsPanels";
import { FixCredits } from "../tools/FixCredits";
import { OptiScalerSection, ReShadeSection } from "./ReShade";
import { InGameSection, KeyListSection, ReloadSection } from "./InGame";
import { FilesAndLogsSection, MakerSwitchesSection } from "./ModMakers";
import { BackupsPanel, BiggestModsPanel, CachesPanel, DuplicatesPanel, StoragePanel, storageShown } from "./Storage";
import { CleanupPanel } from "./Cleanup";
import { canInstallLoader, getReady, installLoaders, lookAgain, lookedText, pickGameFolder, pickModsFolder, recheck, useSetup } from "../../lib/setup";
import { forgetNo } from "../../lib/needs";

export { SetRow, openXxmi, useSetting };

export const XXMI_RELEASES = "https://github.com/SpectrumQT/XXMI-Launcher/releases";

// Settings' panels for the search at the top of Settings (menuSearch.ts), by the ids in settingsSearch.ts
registerPanels({
  general: GeneralSection, "desktop-shortcuts": DesktopShortcutsSection, background: BackgroundSection,
  games: GamesSection, xxmi: XxmiSection,
  launch: LaunchSections, "game-start": GameStartSection, runner: RunnerSection,
  others: MovePanel, packs: PacksPanel, mods: ModsSection, adult: AdultSection, "adult-ratings": AdultRatingsSection, "mod-folders": ModFoldersSection, installing: InstallingSection,
  "new-mods": NewModsSection, automatic: AutomaticSection, "mods-reload": ModsReloadSection,
  storage: StorageSection,
  reshade: ReShadeSection, optiscaler: OptiScalerSection,
  ingame: InGameSection, keylist: KeyListSection, reload: ReloadSection, ...(CAN_TEST ? { tester: TesterSection } : {}),
  disk: StoragePanel, "disk-big": BiggestModsPanel, "disk-dupes": DuplicatesPanel, "disk-clean": CleanupPanel, "disk-cache": CachesPanel, "disk-backups": BackupsPanel,
  dev: FilesAndLogsSection, migoto: MakerSwitchesSection, hash: HashLookupPanel,
  creators: CreatorsSection, hotkeys: HotkeysSection, "menu-keys": MenuKeysSection, "keylist-key": KeyListKeySection, shortcuts: ShortcutsSection,
  appearance: AppearanceSection, layout: LayoutSection, themes: CustomThemesSection, graphics: GraphicsSection,
  fun: FunSection,
  account: AccountSection, integrations: IntegrationsSection, ai: AiSection, browse: BrowseSection,
  extensions: ExtensionsSection,
  feedback: FeedbackSection, privacy: PrivacySection, lookups: OnlineLookupsSection, logs: LogsSection,
  about: AboutSection, updates: UpdatesSection, transfer: TransferSection, repair: RepairSection,
});


/** A page's "Advanced settings" row: the panels after it show once it's open. Its tip names them, with the copies of
 *  other pages' panels drawn there too (`also`). */
const more = (page: string, ...also: string[]) => {
  const panels = morePanels(page, ...also);
  return panels.length ? <More page={page} panels={panels} /> : null;
};

/** A panel that needs Windows (lib/platform.ts): not drawn anywhere else. */
const win = (panel: ReactNode) => (onWindows ? panel : null);
/** A panel only Linux has. */
const linux = (panel: ReactNode) => (onLinux ? panel : null);

/** Appearance's theme cards draw every theme, so their CSS is matched while that page shows. */
let previewing: (() => void) | null = null;
function pageShown(id: string | null) {
  storageShown(id);
  if (id === "appearance") previewing ??= previewThemes();
  else { previewing?.(); previewing = null; }
}

export function Settings() {
  const testing = useTesting();
  useEffect(() => () => forgetLists("storage."), []);
  return (
    <div className="page settings pg-screen">
      <PageHeader title={t("Settings")} icon="settings" />
      <Paged name="settings" label={t("Settings pages")} pages={PAGES} fallback={sectionOf} near={panelFor} under={underMore} fold={ADVANCED} onShow={pageShown}>
        {{
          general: <><GeneralSection /><BackgroundSection />{win(<DesktopShortcutsSection />)}{more("general")}{win(<GraphicsSection />)}</>,
          appearance: <><AppearanceSection /><LayoutSection />{more("appearance")}<CustomThemesSection /></>,
          hotkeys: <><MenuKeysSection /><ShortcutsSection />{more("hotkeys")}<HotkeysSection /><KeyListKeySection /></>,
          fun: <FunSection />,
          games: <><GamesSection />{more("games")}<XxmiSection /></>,
          mods: <><MovePanel /><PacksPanel copy /><ModsSection /><ModFoldersSection /><AutomaticSection /><StorageSection />{more("mods")}<ModsReloadSection /></>,
          filters: <><ReShadeSection /><OptiScalerSection /></>,
          ingame: <><InGameSection />{more("ingame", "tester")}<KeyListSection /><ReloadSection />{CAN_TEST && testing && <TesterSection copy />}</>,
          downloads: <><InstallingSection />{more("downloads")}<NewModsSection /></>,
          disk: <><StoragePanel onPage /><BiggestModsPanel onPage /><DuplicatesPanel onPage /><CleanupPanel />{more("disk")}<CachesPanel /><BackupsPanel onPage /></>,
          gamebanana: <><AccountSection /><AdultSection /><BrowseSection />{more("gamebanana")}<AdultRatingsSection /><IntegrationsSection /><CreatorsSection /></>,
          sharing: <><PacksPanel />{more("sharing", "integrations")}<IntegrationsSection copy /></>,
          ai: <AiSection />,
          extensions: <ExtensionsSection />,
          feedback: <><FeedbackSection /><PrivacySection />{more("feedback")}{CAN_TEST && testing && <TesterSection />}<OnlineLookupsSection /><LogsSection /></>,
          about: <><AboutSection /><UpdatesSection />{more("about")}<TransferSection /><RepairSection /></>,
          launch: <><LaunchSections />{win(<GameStartSection />)}{linux(<RunnerSection />)}</>,
          makers: <><FilesAndLogsSection /><MakerSwitchesSection /><HashLookupPanel /></>,
        }}
      </Paged>
    </div>
  );
}

// ── games ──

/** "Detect again": look for XXMI Launcher and the games' folders, and say what turned up. */
function useDetect(list: GameState[]): [boolean, () => Promise<void>] {
  const [busy, setBusy] = useState(false);
  const detect = async () => {
    setBusy(true);
    try {
      const before = list.filter((g) => g.modsDir).length;
      const r = await lookAgain();
      if (!("games" in r)) { toast(lookedText(r), "error" in r); return; }
      const after = r.games.filter((g) => g.modsDir).length;
      toast(after > before ? tn(after - before, "Found {n} more Mods folder", "Found {n} more Mods folders") : t("Nothing new found"));
    } finally { setBusy(false); }
  };
  return [busy, detect];
}

function GamesSection() {
  const list = useGames();
  const [busy, detect] = useDetect(list);
  const setup = useSetup();
  // a quiet look when the page opens, so a game installed since shows up without pressing anything
  useEffect(() => { void recheck(); }, []);
  const can = list.filter(canInstallLoader);
  // the rest need a loader the player gets
  const ready = (g: GameState) => g.xxmi || loadsItself(g);
  const mainGames = list.filter(ready);
  const community = list.filter((g) => !ready(g));
  return (
    <Panel title={t("Games and their folders")} icon="controller" id="games" actions={<Button icon="search" busy={busy} onClick={() => void detect()} title={t("Look for XXMI Launcher and game folders again")}>{t("Detect again")}</Button>}>
      {!setup.running && setup.error && can.length > 0 && (
        <div className="set-note">
          <SetupError error={setup.error} />
          <Button size="sm" variant="primary" icon="refresh" onClick={() => void installLoaders(can.map((g) => g.id))}
            title={t("Installs XXMI Launcher and each game's mod loader from their GitHub pages")}>{t("Try again")}</Button>
        </div>
      )}
      {setup.running ? <Installing /> : !setup.error && can.length > 1 && (
        <div className="set-note row">
          <span>{t("{games} have no mod loader yet.", { games: oxford(can.map((g) => gameShort(g)), 12) })}</span>
          <Button size="sm" variant="primary" icon="install" onClick={() => void installLoaders(can.map((g) => g.id))}
            title={t("Installs XXMI Launcher and each game's mod loader from their GitHub pages")}>{t("Install all")}</Button>
        </div>
      )}
      <OnlyGameRow list={list} />
      <div className="set-games">{mainGames.map((g) => <GameRow key={g.id} game={g} />)}</div>
      {community.length > 0 && <>
        <h3 className="sub-h" id="set-community">{t("Community games")}</h3>
        <p className="hint set-note" title={t("3DMigoto is the program that loads mods into the game. XXMI Launcher bundles one per game for the games above")}>
          {t("XXMI Launcher doesn't support these. Each needs a separate 3DMigoto loader: get it from the link, then pick the folder (the one with d3dx.ini).")}</p>
        <div className="set-games">{community.map((g) => <GameRow key={g.id} game={g} />)}</div>
      </>}
    </Panel>
  );
}

/** gachamod as administrator, so its keys reach games that run as one. On the Launch options page. */
function GameStartSection() {
  return (
    <Panel title={t("Run as administrator")} icon="shield" id="game-start">
      <AdminRow id="set-admin" />
    </Panel>
  );
}

/** One-game mode: pick the game you play, and the others stay out of the sidebar and menus. */
function OnlyGameRow({ list }: { list: GameState[] }) {
  const only = useOnlyGame();
  const shown = list.filter((g) => g.shown);
  if (shown.length < 2 && !only) return null;
  return (
    <div className="set-rows">
      <SetRow id="set-only-game" label={t("One-game mode")} tip={t("Only this game shows in the sidebar and menus. The others stay set up, and search still finds them")}>
        <Select value={only?.id ?? ""} onChange={(v) => focusGame(v ? (v as GameId) : null)}
          options={[{ value: "", label: t("Off") }, ...shown.map((g) => ({ value: g.id, label: gameName(g) }))]} />
      </SetRow>
    </div>
  );
}

/** Uninstall mod loaders (none given: XXMI Launcher and all of them). Files go to the Recycle Bin and Mods folders
 *  stay, so Install again picks them up. */
async function uninstallLoaders(ids?: GameId[]): Promise<boolean> {
  try {
    const r = await xxmi.uninstall(ids);
    setGames(r.games);
    const moved = ids?.length === 1 ? t("Moved the mod loader to the Recycle Bin.") : t("Moved XXMI Launcher to the Recycle Bin.");
    const kept = !r.kept.length ? "" : r.kept.length === 1 ? t("Your mods stay in the Mods folder") : tn(r.kept.length, "Your mods stay in {n} Mods folder", "Your mods stay in {n} Mods folders");
    toast(kept ? `${moved} ${kept}` : moved, false, { label: t("Install again"), run: () => void installLoaders(ids) });
    return true;
  } catch (e) { toast(errorText(e), true); return false; }
}

function GameRow({ game }: { game: GameState }) {
  const meta = gameMeta(game.id);
  const setup = useSetup();
  const [removing, setRemoving] = useState(false);
  const testing = useTesting();
  // Silver Palace and Neverness: gachamod's part in the game goes out, and comes back with Connect
  const disconnect = async () => {
    setRemoving(true);
    try {
      setGames(await games.disconnect(game.id));
      forgetNo(game.id);
      toast(t("Disconnected {game}. Your mods stay in gachamod.", { game: gameShort(game) }), false, { label: t("Connect"), run: () => connect() });
    } catch (e) { toast(errorText(e), true); }
    finally { setRemoving(false); }
  };
  const connect = async () => {
    setRemoving(true);
    try {
      await settings.set(`${game.id}.disconnected`, "0");
      setGames(await games.detect());
      if (!allGames().find((g) => g.id === game.id)?.gameDir) toast(t("{game} wasn't found on this PC.", { game: gameShort(game) }), true, { label: t("Pick folder"), run: () => void pickGameFolder(game.id) });
    } catch (e) { toast(errorText(e), true); }
    finally { setRemoving(false); }
  };
  const change = async (field: "gameDir" | "importerDir" | "modsDir") => {
    if (field === "gameDir") { await pickGameFolder(game.id); return; }
    try {
      const picked = await dialogs.pickFolder(field === "importerDir" ? t("{game}'s mod loader folder (holds d3dx.ini)", { game: gameName(game) }) : t("{game}'s Mods folder", { game: gameName(game) }));
      if (!picked) { if (!("__TAURI_INTERNALS__" in window)) toast(t("Picking folders works in the app")); return; }
      const next = {
        gameDir: game.gameDir, importerDir: game.importerDir, modsDir: game.modsDir, viaXxmi: game.viaXxmi,
        [field]: picked,
        ...(field === "importerDir" ? { modsDir: null, viaXxmi: false } : {}),
      };
      // the row shows the new path
      setGames(await games.setPaths(game.id, next));
    } catch (e) { toast(errorText(e), true); }
  };
  const show = async (v: boolean) => {
    try { setGames(await games.setShown(game.id, v)); } catch (e) { toast(errorText(e), true); }
  };
  const folder = (label: string, path: string | null, field: "gameDir" | "importerDir" | "modsDir", tip: string, pickTip: string) => (
    <div className="set-folder">
      <span className="set-folder-l" title={tip}>{label}</span>
      {path
        ? <button type="button" className="set-folder-p mono" title={t("Open {path}", { path })} onClick={() => shell.openPath(path).catch((e) => toast(errorText(e), true))}>{path}</button>
        : <span className="set-folder-p hint">{t("Not set")}</span>}
      <Button size="sm" variant="ghost" onClick={() => void change(field)} title={pickTip}>{path ? t("Change") : t("Set")}</Button>
    </div>
  );
  // what's different for this game, said once and plainly
  const notes: string[] = [];
  // a loader link from the remote game data (curated/games.json) wins over the built-in one
  const loader = game.loaderUrl ? { url: game.loaderUrl, label: meta.loader?.label ?? t("{game} mod loader", { game: gameShort(game) }) } : meta.loader;
  const own = loadsItself(game);
  const needsPak = needsPakLoader(game);
  if (needsPak && game.gameDir) notes.push(t("{game} reads mods when it starts. gachamod puts the ones that are on in the game's folder, and takes them out again when you turn them off.", { game: gameShort(game) }),
    !game.loaderSeen ? (runsHere("set-pak-loader") ? t("{game} only loads mods with a mod loader. gachamod can set one up, or you can use Aurora Launcher.", { game: gameShort(game) })
        : t("{game} only loads mods with a mod loader, and gachamod doesn't see one in the game's folder. Most players use Aurora Launcher.", { game: gameShort(game) }))
      : game.loaderOwn ? t("gachamod set up the mod loader. The two files are in the game's folder while a mod is on.")
      : game.loaderSeen === "Aurora Launcher" ? t("Aurora Launcher loads the mods, so the game has to be started there. Play opens it for you.")
      : t("Mod loader in the game's folder: {name}", { name: game.loaderSeen }));
  else if (own && game.gameDir) notes.push(t("{game} loads mods by itself when it starts. gachamod puts the ones that are on in the game's folder, and takes them out again when you turn them off.", { game: gameShort(game) }));
  if (!own && !game.xxmi && !game.importerDir && !loader) notes.push(t("No mod loader for {game} is out yet. A link to it shows here once there is one.", { game: gameShort(game) }));
  if (!game.gamebananaId) notes.push(t("GameBanana has no {game} page yet, so Browse has nothing to show.", { game: gameShort(game) }));
  else if (!game.gbCharacterCategory) notes.push(t("GameBanana has no character categories for {game}, so the mods aren't sorted by character. Set a mod's character yourself in the mod's details.", { game: gameShort(game) }));
  return (
    <div className={`set-game${game.shown ? " shown" : ""}`} style={{ "--g-accent": game.accent } as CSSProperties}>
      <GameBadge game={game} size={40} />
      <div className="set-game-main">
        <div className="set-game-h">
          <b>{gameName(game)}</b>
          {game.viaXxmi && <Badge tone="accent">{t("{importer} via XXMI", { importer: game.importer })}</Badge>}
          {!game.viaXxmi && game.importerDir && <Badge>{game.importer}</Badge>}
          {game.running && <Badge tone="ok">{t("Running")}</Badge>}
          {game.modCount > 0 && <span className="hint">{t("{on}/{total} mods on", { on: game.enabledCount, total: game.modCount })}</span>}
        </div>
        {folder(t("Game"), game.gameDir, "gameDir", t("Where the game's exe is"), t("Pick the game folder"))}
        {!own && folder(t("Mod loader"), game.importerDir, "importerDir", t("The folder with d3dx.ini and Mods"), t("Pick the mod loader folder"))}
        {game.modsDir && folder(t("Mods"), game.modsDir, "modsDir", t("Where mods are"), t("Pick the mods folder"))}
        {notes.map((n) => <span key={n} className="hint set-game-note">{n}</span>)}
        {!game.modsDir && (game.xxmi || own) && (
          <span className="row set-game-fix">
            {canInstallLoader(game)
              ? <Button size="sm" variant="primary" icon="install" busy={setup.running} onClick={() => void installLoaders([game.id])}
                  title={t("Installs XXMI Launcher and {game}'s mod loader from their GitHub pages, then finds the Mods folder", { game: gameShort(game) })}>{t("Install mod loader")}</Button>
              : <Button size="sm" variant="primary" icon="search" busy={setup.running} onClick={() => void getReady(game.id)}
                  title={t("Looks for {game} and the mod loader again", { game: gameShort(game) })}>{t("Find it")}</Button>}
            <span className="hint">{canInstallLoader(game) ? t("No mod loader yet") : t("{game} wasn't found on this PC. Install it, or set the folders above", { game: gameShort(game) })}</span>
          </span>
        )}
        {game.viaXxmi && game.importerDir && (
          <span className="row">
            <Button size="sm" variant="ghost" icon="trash" busy={removing} disabled={setup.running || game.running}
              onClick={() => { setRemoving(true); void uninstallLoaders([game.id]).finally(() => setRemoving(false)); }}
              title={game.running ? t("Close {game} first. It has the mod loader's files open", { game: gameShort(game) }) : t("Moves {game}'s mod loader to the Recycle Bin. The Mods folder and saved mod settings stay, and Install again brings it back", { game: gameShort(game) })}>{t("Uninstall mod loader")}</Button>
          </span>
        )}
        {CAN_TEST && testing && own && game.modsDir && !game.gameDir && (
          <span className="row">
            <Button size="sm" variant="primary" icon="link" busy={removing} onClick={() => void connect()} title={t("Looks for {game} on this PC", { game: gameShort(game) })}>{t("Connect")}</Button>
          </span>
        )}
        {game.loaderOwn && (
          <span className="row">
            <Button size="sm" variant="ghost" icon="trash" busy={removing} disabled={game.running} title={game.running ? t("Close the game first") : t("Takes both files out of the game's folder. Your mods stay in gachamod")}
              onClick={() => { setRemoving(true); void pakLoader.set(game.id, false).then(setGames, (e) => toast(errorText(e), true)).finally(() => setRemoving(false)); }}>{t("Remove mod loader")}</Button>
          </span>
        )}
        {!game.xxmi && !game.importerDir && loader && !game.loaderSeen && (
          <span className="row">
            {needsPak && game.gameDir && runsHere("set-pak-loader") && <Button size="sm" variant="primary" icon="install" disabled={game.running} title={game.running ? t("Close the game first") : undefined} onClick={() => void askPakLoader(game, false)}>{t("Set up mod loader")}</Button>}
            <Button size="sm" variant="ghost" icon="external" onClick={() => shell.openUrl(loader.url).catch((e) => toast(errorText(e), true))}>{loader.label}</Button>
          </span>
        )}
        {own && game.gameDir && <ProgramLoader game={game} />}
        {CAN_TEST && testing && own && game.gameDir && (
          <span className="row">
            <Button size="sm" variant="ghost" icon="x" busy={removing} disabled={game.running} onClick={() => void disconnect()}
              title={game.running ? t("Close the game first") : t("Takes everything gachamod put into {game} out again: mods, mod loader, ReShade. Your mods stay in gachamod", { game: gameShort(game) })}>{t("Disconnect")}</Button>
          </span>
        )}
      </div>
      <Toggle checked={game.shown} onChange={(v) => void show(v)} label={t("Show in sidebar")} />
    </div>
  );
}

// ── Mods folders (on the Mods page; the same folders are under Games) ──

/** Where each game's mods live: found by itself, or picked by hand. */
function ModFoldersSection() {
  const list = useGames().filter((g) => g.shown || g.modsDir);
  const [busy, detect] = useDetect(list);
  const setup = useSetup();
  if (!list.length) return null;
  // the row shows the new path, so picking one says nothing more
  const pick = (g: GameState) => pickModsFolder(g.id);
  return (
    <Panel title={t("Mods folders")} icon="folder" id="mod-folders" actions={<Button icon="search" busy={busy} onClick={() => void detect()} title={t("Look for XXMI Launcher and each game's Mods folder again")}>{t("Detect again")}</Button>}>
      <div className="set-games">
        {list.map((g) => {
          const dir = g.modsDir;
          return (
            <div key={g.id} className="set-game set-modfolder">
              <GameBadge game={g} size={28} />
              <div className="set-game-main">
                <b>{gameName(g)}</b>
                {dir
                  ? <button type="button" className="set-folder-p mono" title={t("Open {path}", { path: dir })} onClick={() => shell.openPath(dir).catch((e) => toast(errorText(e), true))}>{dir}</button>
                  : <span className="hint">{canInstallLoader(g) ? t("No mod loader yet, so no Mods folder") : t("Not found yet")}</span>}
              </div>
              {!dir && (canInstallLoader(g)
                ? <Button size="sm" variant="primary" icon="install" busy={setup.running} onClick={() => void installLoaders([g.id])}
                    title={t("Installs XXMI Launcher and {game}'s mod loader from their GitHub pages, then finds the Mods folder", { game: gameShort(g) })}>{t("Install mod loader")}</Button>
                : <Button size="sm" variant="primary" icon="search" busy={setup.running} onClick={() => void getReady(g.id)} title={t("Looks for {game} and the mod loader again", { game: gameShort(g) })}>{t("Find it")}</Button>)}
              <Button size="sm" variant="ghost" onClick={() => void pick(g)} title={t("Pick {game}'s Mods folder yourself", { game: gameShort(g) })}>{dir ? t("Change") : t("Pick folder")}</Button>
            </div>
          );
        })}
      </div>
    </Panel>
  );
}

// ── XXMI ──

function XxmiSection() {
  const setup = useSetup();
  const [st, setSt] = useState<XxmiStatus | null>(null);
  const [stError, setStError] = useState<string | null>(null);
  const [root, setRoot] = useState("");
  // a failed read is said in place of the wait while nothing was read; after that, the last read stays and a toast says it
  const read = useRef(false);
  const load = useCallback(() => {
    xxmi.status().then((s) => { read.current = true; setSt(s); setStError(null); })
      .catch((e) => { if (read.current) toast(errorText(e), true); else setStError(errorText(e)); });
    settings.get("xxmi.root").then((v) => setRoot(v ?? "")).catch(() => {});
  }, []);
  useEffect(() => { load(); }, [load]);

  const pick = async () => {
    try {
      const p = await dialogs.pickFolder(t("XXMI Launcher's folder (holds XXMI Launcher Config.json)"));
      if (!p) return;
      await settings.set("xxmi.root", p);
      load();
      await refreshGames(true);
    } catch (e) { toast(errorText(e), true); }
  };
  const reset = async () => {
    try { await settings.set("xxmi.root", ""); load(); await refreshGames(true); } catch (e) { toast(errorText(e), true); }
  };
  const update = st?.version && st.latest && st.version !== st.latest;
  const loaderUpdate = !!update || !!st?.importers.some((i) => i.latestVersion && i.deployedVersion && i.latestVersion !== i.deployedVersion);
  const [asking, setAsking] = useState(false);
  // XXMI Launcher and the games hold the loader's files open, so uninstalling waits for them to close. Coming back to
  // this window reads the launcher's state again
  const busyGame = useGames().find((g) => g.xxmi && g.running);
  useEffect(() => { window.addEventListener("focus", load); return () => window.removeEventListener("focus", load); }, [load]);
  const blocked = st?.running ? t("Close XXMI Launcher first. It rewrites the settings when it closes")
    : busyGame ? t("Close {game} first. It has the mod loader's files open", { game: gameShort(busyGame) }) : null;

  return (
    <Panel title={t("XXMI Launcher")} icon="package" id="xxmi">
      {!st ? (stError
        ? <p className="hint row"><span>{t("Couldn't read XXMI Launcher's settings: {error}", { error: stError })}</span>
          <Button size="sm" icon="refresh" onClick={load} title={t("Look for XXMI Launcher again")}>{t("Try again")}</Button></p>
        : <Waiting what={t("Looking for XXMI Launcher")} />) : !st.found ? (
        <div className="set-xxmi-missing">
          <p>{t("XXMI Launcher loads mods into Genshin Impact, Star Rail, Zenless Zone Zero, Wuthering Waves, Honkai Impact 3rd, and Endfield. gachamod starts games through it.")}</p>
          <div className="row">
            <Button variant="primary" icon="install" busy={setup.running} onClick={() => void installLoaders().then(load)}
              title={t("Downloads XXMI Launcher and the mod loaders of the games on this PC from their GitHub pages (about 65 MB)")}>{t("Install XXMI Launcher")}</Button>
            <Button onClick={() => void pick()} title={t("Pick the folder XXMI Launcher is in")}>{t("XXMI is in another folder")}</Button>
          </div>
        </div>
      ) : (
        <>
          <div className="set-kv">
            <span className="muted">{t("Version")}</span>
            <span>{st.version ?? t("Unknown")}{update && <> <Badge tone="info" onClick={openXxmi} title={t("Opens XXMI Launcher, which installs the update")}>{t("{version} available", { version: st.latest ?? "" })}</Badge></>}{st.running && <> <Badge tone="ok">{t("Open")}</Badge></>}</span>
            <span className="muted">{t("Folder")}</span>
            {st.root
              ? <span><button type="button" className="set-folder-p mono" title={t("Open {path}", { path: st.root })} onClick={() => shell.openPath(st.root ?? "").catch((e) => toast(errorText(e), true))}>{st.root}</button></span>
              : <span className="hint">{t("Not set")}</span>}
          </div>
          <div className="set-importers">
            {st.importers.filter((i) => i.deployedVersion || i.importerDir && i.enabled).map((i) => (
              <span key={i.code} className="set-importer" title={i.importerDir ?? ""}>
                <b>{i.code}</b> {i.deployedVersion ?? t("not installed")}
                {i.latestVersion && i.deployedVersion && i.latestVersion !== i.deployedVersion && <Badge tone="info" onClick={openXxmi} title={t("{loader} {version} is out. Opens XXMI Launcher, which updates the mod loaders", { loader: i.code, version: i.latestVersion })}>{i.latestVersion}</Badge>}
              </span>
            ))}
          </div>
          <div className="row">
            <Button icon={loaderUpdate ? "update" : "external"} variant={loaderUpdate ? "primary" : undefined} onClick={openXxmi}
              title={loaderUpdate ? t("XXMI Launcher installs the updates when it opens") : undefined}>{loaderUpdate ? t("Update in XXMI Launcher") : t("Open XXMI Launcher")}</Button>
            <Button variant="ghost" onClick={() => void pick()} title={t("For a portable copy of XXMI Launcher")}>{t("Use another folder")}</Button>
            {root && <Button variant="ghost" onClick={() => void reset()} title={t("Look for XXMI Launcher where the installer puts it")}>{t("Use the usual folder")}</Button>}
            <Button id="set-xxmi-uninstall" variant="ghost" icon="trash" disabled={setup.running || !!blocked} onClick={() => setAsking(true)}
              title={blocked ?? t("Moves XXMI Launcher and every game's mod loader to the Recycle Bin. Mods folders stay")}>{t("Uninstall XXMI Launcher")}</Button>
          </div>
        </>
      )}
      {asking && st && (
        <Confirm title={t("Uninstall XXMI Launcher?")} yes={t("Uninstall")} danger onClose={() => setAsking(false)}
          onYes={async () => { if (await uninstallLoaders()) load(); }}>
          <p>{t("XXMI Launcher, every game's mod loader, and their shortcuts go to the Recycle Bin.")}</p>
          <p className="hint">{t("Your Mods folders and saved mod settings stay in {folder}. Installing again picks them up.", { folder: st.root ?? "" })}</p>
        </Confirm>
      )}
    </Panel>
  );
}

// ── links and files ──

/** Per integration: the row id and what it does when on. The switch shows the change, so it doesn't toast. */
const LINKS: Record<string, { row: string; on: string }> = {
  "scheme:gachamod": { row: "set-links", on: t("GameBanana's 1-click install buttons send mods here") },
  "file:.gachamod": { row: "set-files", on: t("Double-clicking a mod pack opens it here") },
};

// the panel shows on GameBanana and on Sharing, so what it read is shared and both copies agree. Each time Settings
// opens it reads again, since another app can take the links over meanwhile
const links = { list: null as Integration[] | null, error: null as string | null, reading: false };
const linkSubs = new Set<() => void>();
const linkPing = () => linkSubs.forEach((f) => f());
const linkSub = (f: () => void) => { linkSubs.add(f); return () => { linkSubs.delete(f); }; };
function readLinks() {
  if (links.reading) return;
  links.reading = true;
  links.error = null;
  linkPing();
  integrations.get().then((l) => { links.list = l; }, (e) => { links.error = errorText(e); })
    .finally(() => { links.reading = false; linkPing(); });
}

/** What opens GameBanana's 1-click links and .gmod files. On GameBanana with the row ids, and on Sharing as a
 *  `copy` without them. */
function IntegrationsSection({ copy }: { copy?: boolean }) {
  const list = useSyncExternalStore(linkSub, () => links.list);
  const error = useSyncExternalStore(linkSub, () => links.error);
  useEffect(readLinks, []);
  const set = async (i: Integration, on: boolean) => {
    try { links.list = await integrations.set(i.id, on); linkPing(); }
    catch (e) { toast(errorText(e), true); }
  };
  return (
    <Panel title={t("1-click installs and .gmod files")} icon="link" id={copy ? undefined : "integrations"}>
      <div className="set-rows">
        {error ? (
          <p className="hint row"><span>{t("Couldn't read what opens GameBanana links and .gmod files: {error}", { error })}</span>
            <Button size="sm" icon="refresh" onClick={readLinks} title={t("Read them again")}>{t("Try again")}</Button></p>
        ) : list === null && <Waiting what={t("Checking what opens GameBanana links and .gmod files")} />}
        {list?.length === 0 && <p className="hint">{t("Only available in the Windows app.")}</p>}
        {list?.map((i) => (
          <SetRow key={i.id} id={copy ? undefined : LINKS[i.id]?.row} label={tb(i.label)} tip={LINKS[i.id]?.on}
            hint={!i.ours && i.owner ? t("{app} has these now. Turn on to take them back", { app: i.owner }) : undefined}>
            <Toggle checked={i.ours} disabled={!i.supported} onChange={(v) => void set(i, v)} />
          </SetRow>
        ))}
      </div>
    </Panel>
  );
}

// ── about ──

/** Start over: the old data moves to a backup at the next start, then gachamod opens fresh. `loaders`: XXMI Launcher and every mod
 *  loader go to the Recycle Bin first, and the Mods folders stay. */
async function resetApp(loaders: boolean) {
  try {
    if (loaders) await xxmi.uninstall();
    await about.reset();
    try { localStorage.clear(); sessionStorage.clear(); } catch { /* storage may be off */ }
    await about.relaunch();
  } catch (e) { toast(errorText(e), true); }
}

/** The data folder's path, for the panels that name it. */
function useDataDir(): string | null {
  const [dir, setDir] = useState<string | null>(null);
  useEffect(() => { about.dataDir().then(setDir).catch(() => {}); }, []);
  return dir;
}

function AboutSection() {
  const [version, setVersion] = useState("");
  const dir = useDataDir();
  useEffect(() => { app.info().then((i) => setVersion(i.version)).catch(() => {}); }, []);
  return (
    <Panel title={t("About gachamod")} icon="info" id="about">
      <div className="set-kv">
        <span className="muted">{t("Version")}</span><span>gachamod {version}</span>
        <span className="muted">{t("Data folder")}</span>
        <span>{dir ? <button type="button" className="set-folder-p mono" onClick={() => shell.openPath(dir).catch((e) => toast(errorText(e), true))} title={t("Open it")}>{dir}</button> : "…"}</span>
      </div>
      <div className="set-rows set-update">
        <div className="set-row" id="set-first">
          <span><b>{t("First start")}</b><span className="hint">{t("The page that finds your games and sets them up")}</span></span>
          <span className="row"><Button size="sm" icon="sparkle" onClick={() => openFirst({ again: true })}>{t("Open the first start")}</Button></span>
        </div>
        <div className="set-row">
          <span><b>{t("Tip jar")}</b><span className="hint">{t("Help I'm poor")}</span></span>
          <span className="row">
            <Button size="sm" icon="coffee" onClick={openKofi} title={t("Opens {url} in your browser", { url: "ko-fi.com/aanimal" })}>{t("Tip on Ko-fi")}</Button>
          </span>
        </div>
        <SupportersRow />
        <HashCredits />
        <LicencesRow />
      </div>
      <p className="hint set-note">{t("Mods and previews come from GameBanana. XXMI Launcher and the model importers are separate projects by other authors.")}</p>
    </Panel>
  );
}

/** The monthly supporters who asked to be named (curated/supporters.json), each name opening their link when it has one. */
function SupportersRow() {
  const list = useSupporters();
  return (
    <div className="set-row" id="set-supporters">
      <span><b>{t("Supporters")}</b>
        <span className="hint">{list.length ? list.map((p, i) => (
          <span key={`${i}:${p.name}`}>{i > 0 && ", "}{p.link
            ? <button type="button" className="qlink" onClick={() => void shell.openUrl(p.link!).catch((e) => toast(errorText(e), true))} title={t("Opens {url} in your browser", { url: p.link })}>{p.name}</button>
            : p.name}</span>
        )) : t("Nobody yet. If you tip on Ko-fi, say in the message if you'd like your name here")}</span>
      </span>
    </div>
  );
}

/** Who let gachamod use their hash tables, for every game that has one. */
function HashCredits() {
  const [credits, setCredits] = useState<{ title: string; of: ToolLink[] }[]>([]);
  useEffect(() => {
    void Promise.all(([["gi", t("Genshin mod fixes")], ["ef", t("Endfield mod fixes")]] as const).map(async ([g, title]) => ({ title, of: (await fixes.info(g).catch(() => null))?.credits ?? [] })))
      .then((l) => setCredits(l.filter((x) => x.of.length)));
  }, []);
  if (!credits.length) return null;
  return (
    <div className="set-row" id="set-hash-credits">
      <span>{credits.map((c) => <span key={c.title} className="set-hash-credit"><b>{c.title}</b><FixCredits credits={c.of} /></span>)}</span>
    </div>
  );
}

/** gachamod's own updates: the Update gachamod automatically switch, Check now, and the new version when there is one. */
function UpdatesSection() {
  return <Panel title={t("gachamod updates")} icon="update" id="updates"><UpdateRow /></Panel>;
}

/** What puts gachamod right or takes it away: setup's Repair and Uninstall, and starting over. */
function RepairSection() {
  const [asking, setAsking] = useState(false);
  const [setup, setSetup] = useState(false);
  const [loaders, setLoaders] = useState(false);
  const dir = useDataDir();
  useEffect(() => { about.setupAvailable().then(setSetup).catch(() => {}); }, []);
  return (
    <Panel title={t("Repair, reset, or uninstall")} icon="tool" id="repair">
      <div className="set-rows">
        {setup && (
          <div className="set-row">
            <span><b>{t("Repair or uninstall")}</b></span>
            <Button size="sm" icon="tool" onClick={() => about.openSetup().catch((e) => toast(errorText(e), true))} title={t("Opens gachamod setup. Repair keeps your mods and settings, and closes gachamod while it works")}>{t("Open setup")}</Button>
          </div>
        )}
        <div className="set-row" id="set-reset">
          <span><b>{t("Reset gachamod")}</b></span>
          <Button size="sm" variant="ghost" icon="undo" onClick={() => setAsking(true)} title={t("Asks first, then restarts gachamod")}>{t("Reset")}</Button>
        </div>
      </div>
      {asking && (
        <Confirm title={t("Reset gachamod?")} yes={t("Reset and restart")} danger onClose={() => setAsking(false)} onYes={() => resetApp(loaders)}>
          <p>{t("gachamod restarts with nothing set up: no settings, profiles, tags, favourites, or GameBanana sign-in.")}</p>
          <p className="hint">{t("Your Mods folders stay. The old data moves to a backup folder, and downloads and caches are deleted. Logs and earlier backups stay until you delete them.")}</p>
          <Checkbox checked={loaders} onChange={setLoaders} label={t("Uninstall XXMI Launcher and the mod loaders too")} title={t("They go to the Recycle Bin. Mods folders stay")} />
          <div className="row">
            {dir && <Button size="sm" variant="ghost" icon="folder" onClick={() => shell.openPath(dir).catch((e) => toast(errorText(e), true))} title={t("Open {path}", { path: dir })}>{t("Show data folder")}</Button>}
            <Button size="sm" variant="ghost" icon="history" onClick={() => { setAsking(false); go({ view: "settings", section: "disk-backups" }); }} title={t("Shows each backup: what it is, when it was made, and the size")}>{t("View backups")}</Button>
          </div>
        </Confirm>
      )}
    </Panel>
  );
}
