// The first start, without a welcome window. When XXMI Launcher already has a game ready, the app opens straight to
// it and one toast says what was found. When no game is ready, the main view is this page: the games found on this
// PC and one button that installs XXMI Launcher and their mod loaders (lib/setup.ts). It keeps looking for games while
// it's open, so a game installed meanwhile shows up by itself. Both ways end with a card that brings in every other
// mod manager's mods and presets in one click (lib/bringIn.ts) and offers the Mods layouts (FormatPicker.tsx), with
// the one resembling a mod manager found on this PC already picked. Sets "onboarded". Owner: SETTINGS/AI area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { Button, Progress, Waiting, formatBytes } from "../../ui/kit";
import { GameBadge } from "../../ui/GameBadge";
import { Icon } from "../../ui/Icon";
import { LanguagePicker } from "../../ui/LanguagePicker";
import { toast } from "../../ui/toast";
import { HOLD } from "../../lib/activity";
import { imm, migrate, otherManagers, settings, type GameState } from "../../lib/api";
import { bringInAll, findAll, foundNames, offerDownloads, type Found } from "../../lib/bringIn";
import { record } from "../../lib/history";
import { findOtherManagers } from "../../lib/otherManagers";
import { layoutPick, setModsFormat, type ModsFormat } from "../../lib/theme";
import { FormatPicker } from "./FormatPicker";
import { allGames, emitApp, go, useGames } from "../../lib/store";
import { canInstallLoader, installLoaders, lookAgain as lookForGames, lookedText, useSetup } from "../../lib/setup";
import { startHints } from "../../shell/hints";
import { notesText, oxford } from "../../lib/notes";
import { t, tb, tn, tx } from "../../lib/i18n";
import { gameName } from "../../lib/games";
import "./settings.css";

const listNames = (list: GameState[]) => oxford(list.map((g) => gameName(g)), 12);

/** The language list at the first start, saved to the settings like the one in Settings. */
function FirstLang() {
  return <span className="first-lang"><Icon name="web" /><LanguagePicker save={(v) => settings.set("ui.lang", v)} /></span>;
}

/** Called once the games are known at start. With a game ready and no first start yet, says what was found (and the
 *  usage data note) in a toast, offers loaders for other games on this PC, and offers the card that brings in what other
 *  mod managers left on this PC. */
export async function welcome(list: GameState[] = allGames()) {
  if ((await settings.get("onboarded").catch(() => null)) === "1") return;
  void settings.set("onboarded", "1").catch(() => {});
  startHints();
  const ready = list.filter((g) => g.modsDir && g.shown);
  if (ready.length) {
    toast(tn(ready.length, "Found {n} game. gachamod sends me anonymous usage counts and crash reports, never your mods or their files", "Found {n} games. gachamod sends me anonymous usage counts and crash reports, never your mods or their files"), false,
      { label: t("Privacy settings"), run: () => go({ view: "settings", section: "privacy" }) });
  }
  const more = list.filter(canInstallLoader);
  if (more.length) {
    toast(tn(more.length, "{n} more game on this PC has no mod loader", "{n} more games on this PC have no mod loader"), false,
      { label: t("Install mod loaders"), run: () => void installLoaders(more.map((g) => g.id)) });
  }
  void offerFormat(list);
  findOtherManagers(list).then((names) => {
    if (names.length) toast(t("Found mods from {managers}", { managers: oxford(names) }), false, { label: t("Import mods"), run: () => go({ view: "settings", section: "others" }) });
  }).catch(() => {});
}

/** The setup was done from the page: no welcome toast, the page said it all. A first setup gets the hints. */
export async function setupDone() {
  if ((await settings.get("onboarded").catch(() => null)) === "1") return;
  void settings.set("onboarded", "1").catch(() => {});
  startHints();
}

// ── the Mods layout at the first start ──

/** Managers whose look a layout copies, by the name managers.rs gives them. */
const MANAGER_FORMAT: Record<string, ModsFormat> = { JASM: "chars", "XX Mod Manager": "panes" };

/** The layout resembling a mod manager on this PC: Integrated Mod Manager's folders, or JASM's or XX Mod Manager's
 *  files next to the mods of a game that has a Mods folder. */
async function managerFormat(list: GameState[]): Promise<{ format: ModsFormat; manager: string } | null> {
  const info = await imm.detect().catch(() => null);
  if (info?.found) return { format: "panes", manager: "Integrated Mod Manager" };
  for (const g of list.filter((x) => x.modsDir)) {
    const found = await otherManagers.detect(g.id).catch(() => null);
    const hit = found?.managers.find((m) => MANAGER_FORMAT[m.manager]);
    if (hit) return { format: MANAGER_FORMAT[hit.manager]!, manager: hit.manager };
  }
  return null;
}

/** Picks the layout resembling a manager found, unless one was picked already. Returns that manager's name. */
async function pickFromManager(list: GameState[]): Promise<string | null> {
  const hit = await managerFormat(list);
  if (!hit || layoutPick().format !== "cards") return null;
  setModsFormat(hit.format);
  return hit.manager;
}

// the card offered at the first start, while it shows: the manager its layout was picked for, if any
let offer: { manager: string | null } | null = null;
const offerSubs = new Set<() => void>();
const setOffer = (v: typeof offer) => { offer = v; offerSubs.forEach((f) => f()); };

async function offerFormat(list: GameState[]) {
  // a layout already picked (settings brought from another PC) says enough
  if (layoutPick().format !== "cards") return;
  setOffer({ manager: await pickFromManager(list) });
}

/** A small card at the first start, bottom right (not a window): the Mods layouts, with the one resembling a mod manager
 *  found on this PC already picked. A pick applies at once, so they can be tried in turn; Done closes it. */
export function FormatIntro() {
  const now = useSyncExternalStore((f) => { offerSubs.add(f); return () => { offerSubs.delete(f); }; }, () => offer);
  if (!now) return null;
  return (
    <aside className="fmt-intro" aria-label={t("Mods layout")}>
      <b>{t("Pick how Mods looks")}</b>
      <p className="hint">{now.manager
        ? t("Mods is laid out like {manager} now, since {manager} is on this PC. Every layout has the same features", { manager: now.manager })
        : t("If you used another mod manager, pick the layout you know. Every layout has the same features")}</p>
      <FormatPicker className="is-small" />
      <p className="hint">{t("You can change this in Settings, Appearance")}</p>
      <div className="row fmt-intro-a">
        <Button size="sm" variant="ghost" icon="settings" onClick={() => { setOffer(null); go({ view: "settings", section: "set-format" }); }}
          title={t("Opens Settings, Appearance at the Mods layout")}>{t("Appearance settings")}</Button>
        <Button size="sm" variant="primary" onClick={() => setOffer(null)} title={t("Keep this layout and close the card")}>{t("Done")}</Button>
      </div>
    </aside>
  );
}

/** The layouts on the setup page, with the one resembling a manager found already picked. */
function SetupFormat() {
  const all = useGames();
  const [manager, setManager] = useState<string | null>(null);
  // once, when the page opens
  useEffect(() => { void pickFromManager(all).then(setManager); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <section className="setup-format">
      <h2>{t("How should Mods look?")}</h2>
      <FormatPicker />
      {manager && <p className="hint setup-more">{t("Picked to look like {manager}, which is on this PC.", { manager })}</p>}
    </section>
  );
}

/** The main view while no game has a Mods folder. `looking`: the first search hasn't finished yet. `error`: reading
 *  the games failed at start, and `retry` reads them again. */
export function SetupPage({ looking, error, retry }: { looking: boolean; error?: string | null; retry?: () => Promise<void> }) {
  const all = useGames();
  const setup = useSetup();
  const [managers, setManagers] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [retrying, setRetrying] = useState(false);
  // why the last look for games failed, so "No games found yet" isn't said about a look that couldn't happen
  const [lookError, setLookError] = useState<string | null>(null);
  const ready = all.filter((g) => g.modsDir).map((g) => g.id).join();
  useEffect(() => { findOtherManagers(allGames()).then(setManagers).catch(() => {}); }, [ready]);

  // keep looking while this page is open: every 10 seconds and when the window comes back to the front
  useEffect(() => {
    const look = () => { if (document.visibilityState === "visible") void lookForGames().then((r) => setLookError("error" in r ? r.error : null)); };
    const timer = window.setInterval(look, 10_000);
    window.addEventListener("focus", look);
    return () => { window.clearInterval(timer); window.removeEventListener("focus", look); };
  }, []);

  if (looking) return <Waiting className="setup-page setup-wait" what={t("Looking for your games and XXMI Launcher")} hold={HOLD.detect} />;

  const can = all.filter(canInstallLoader);
  const lookAgain = async () => {
    setBusy(true);
    const r = await lookForGames();
    setBusy(false);
    setLookError("error" in r ? r.error : null);
    if ("installing" in r) toast(lookedText(r));
    else if ("games" in r && !r.games.some((g) => g.modsDir || canInstallLoader(g))) toast(t("Still no games. gachamod keeps looking while this page is open"), "info");
  };
  const tryAgain = async () => {
    if (!retry) return;
    setRetrying(true);
    try { await retry(); } finally { setRetrying(false); }
  };
  const install = () => void installLoaders(can.map((g) => g.id));

  return (
    <div className="page setup-page">
      <div className="first-lang-row"><FirstLang /></div>
      {error && can.length === 0 ? (
        <>
          <h1>{t("Couldn't read your games")}</h1>
          <p>{t("Your mods and files weren't touched.")}</p>
          <pre className="crash-msg">{error}</pre>
          <div className="row setup-go">
            <Button variant="primary" size="lg" icon="refresh" busy={retrying} autoFocus onClick={() => void tryAgain()}>{t("Try again")}</Button>
            <Button size="lg" icon="search" busy={busy} onClick={() => void lookAgain()}>{t("Look again")}</Button>
          </div>
        </>
      ) : can.length > 0 ? (
        <>
          <h1>{t("Get your games ready for mods")}</h1>
          <div className="setup-games">
            {can.map((g) => (
              <span key={g.id} className="setup-game" title={g.gameDir ?? undefined}><GameBadge game={g} size={48} /><b>{gameName(g)}</b></span>
            ))}
          </div>
          <p>{t("Installs XXMI Launcher and the mod loader for {games}. About 65 MB from GitHub.", { games: listNames(can) })}</p>
          {setup.running ? <Installing /> : (
            <>
              {setup.error && <SetupError error={setup.error} />}
              <div className="row setup-go">
                <Button variant="primary" size="lg" icon={setup.error ? "refresh" : "install"} autoFocus onClick={install}
                  title={t("Installs them in {folder}", { folder: "%APPDATA%\\XXMI Launcher" })}>
                  {setup.error ? t("Try again") : t("Install mod loaders")}
                </Button>
              </div>
            </>
          )}
        </>
      ) : lookError ? (
        <>
          <h1>{t("Couldn't look for your games")}</h1>
          <p>{t("gachamod keeps trying while this page is open.")}</p>
          <pre className="crash-msg">{lookError}</pre>
          <div className="row setup-go">
            <Button variant="primary" size="lg" icon="search" busy={busy} autoFocus onClick={() => void lookAgain()}>{t("Look again")}</Button>
          </div>
        </>
      ) : (
        <>
          <h1>{t("No games found yet")}</h1>
          <p>{t("gachamod looks in HoYoPlay, the Wuthering Waves launcher, GRYPHLINK, Steam, and XXMI Launcher. Install a game and it shows up here.")}</p>
          <div className="row setup-go">
            <Button variant="primary" size="lg" icon="search" busy={busy} autoFocus onClick={() => void lookAgain()}>{t("Look again")}</Button>
          </div>
        </>
      )}

      <SetupFormat />

      {managers.length > 0 && (
        <div className="setup-note">
          <span>{t("Found mods from {managers}.", { managers: oxford(managers) })}</span>
          <Button size="sm" icon="swap" onClick={() => go({ view: "settings", section: "others" })}>{t("Import mods")}</Button>
        </div>
      )}

      <p className="hint setup-more">
        {tx("To add a game that isn't listed, open {link}.", {
          link: <button type="button" className="qlink" onClick={() => go({ view: "settings", section: "games" })}>{t("Settings, Games")}</button>,
        })}
      </p>
      <p className="hint setup-more">
        {tx("gachamod sends me anonymous usage counts and crash reports, never your mods or their files. {link} any time.", {
          link: <button type="button" className="qlink" onClick={() => go({ view: "settings", section: "privacy" })} title={t("Opens Settings, Feedback and privacy")}>{t("Turn them off")}</button>,
        })}
      </p>
    </div>
  );
}

/** Why the last mod loader install failed, under its button (the setup page and Settings, Games). */
export function SetupError({ error }: { error: string }) {
  return (
    <div className="setup-err" role="alert">
      <p>{t("Couldn't install the mod loaders.")}</p>
      <pre className="crash-msg">{error}</pre>
    </div>
  );
}

/** The install as it runs: the step, its download and a timer. */
export function Installing({ compact }: { compact?: boolean }) {
  const { step } = useSetup();
  const frac = step?.total ? step.done / step.total : null;
  const what = !step ? t("Starting the install") : step.total ? t("{step} ({done} of {total})", { step: tb(step.step), done: formatBytes(step.done), total: formatBytes(step.total) }) : tb(step.step);
  return (
    <div className={`setup-run${compact ? " is-compact" : ""}`}>
      <Progress value={frac} label={what} />
      <Waiting what={what} />
    </div>
  );
}
