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
import { AdultSwitch } from "../browse/AdultSwitch";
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
  void offerFirstStart(list);
}

/** The setup was done from the page: no welcome toast, the page said it all. A first setup gets the hints, and the
 *  card offers the mods other managers left, now that the games have Mods folders. */
export async function setupDone() {
  if ((await settings.get("onboarded").catch(() => null)) === "1") return;
  void settings.set("onboarded", "1").catch(() => {});
  startHints();
  void offerFirstStart(allGames());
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

// the card offered at the first start, while it shows: the managers with mods to bring in, and whether it offers the
// Mods layouts (with the manager whose look was picked, if any)
let offer: { manager: string | null; layout: boolean; found: Found[] } | null = null;
const offerSubs = new Set<() => void>();
const setOffer = (v: typeof offer) => { offer = v; offerSubs.forEach((f) => f()); };

async function offerFirstStart(list: GameState[]) {
  // a layout already picked (settings brought from another PC) says enough
  const layout = layoutPick().format === "cards";
  const [manager, found] = await Promise.all([layout ? pickFromManager(list) : null, findAll(list).catch(() => [] as Found[])]);
  if (!layout && !found.length) return;
  setOffer({ manager, layout, found });
}

/** "JASM and Integrated Mod Manager: 140 mods and 5 presets on this PC. Copies take 2.1 GB, and JASM keeps
 *  working. Integrated Mod Manager's mods move into Mods." */
function foundText(found: Found[]): string {
  const names = oxford(foundNames(found));
  const mods = found.reduce((n, f) => n + f.mods, 0), presets = found.reduce((n, f) => n + f.presets, 0);
  const counts = mods && presets ? t("{managers}: {mods} and {presets} on this PC.", { managers: names, mods: tn(mods, "{n} mod", "{n} mods"), presets: tn(presets, "{n} preset", "{n} presets") })
    : presets ? t("{managers}: {presets} on this PC.", { managers: names, presets: tn(presets, "{n} preset", "{n} presets") })
    : t("{managers}: {mods} on this PC.", { managers: names, mods: tn(mods, "{n} mod", "{n} mods") });
  const copied = found.filter((f) => f.kind === "other"), moved = found.filter((f) => f.kind !== "other");
  const bytes = copied.reduce((n, f) => n + f.bytes, 0);
  const parts = [counts];
  const keep = foundNames(copied);
  if (bytes > 0) parts.push(tn(keep.length, "Copies take {size}, and {managers} keeps working.", "Copies take {size}, and {managers} keep working.", { size: formatBytes(bytes), managers: oxford(keep) }));
  if (moved.length) parts.push(t("Mods from {managers} move into Mods.", { managers: oxford(foundNames(moved)) }));
  if (presets) parts.push(t("Presets become profiles."));
  return parts.join(" ");
}

/** "Brought in 12 mods and made 3 profiles." */
function resultText(mods: number, profiles: number): string {
  const m = tn(mods, "{n} mod", "{n} mods"), p = tn(profiles, "{n} profile", "{n} profiles");
  if (mods && profiles) return t("Brought in {mods} and made {profiles}.", { mods: m, profiles: p });
  return mods ? t("Brought in {mods}.", { mods: m }) : t("Made {profiles}.", { profiles: p });
}

/** One click that brings in every manager's mods and presets, with what it's doing while it runs. */
function BringInAll({ found }: { found: Found[] }) {
  const [step, setStep] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const [open, setOpen] = useState<string[]>([]);
  const run = async () => {
    setStep(t("Bringing in mods"));
    try {
      const r = await bringInAll(found, (what) => setStep(t("Bringing in {what}", { what })));
      for (const g of r.games) emitApp({ type: "library-refresh", game: g });
      setOpen(r.open);
      setResult(r.mods || r.profiles ? resultText(r.mods, r.profiles)
        : r.problems.length ? t("Nothing came in.") : t("Everything was already here."));
      if (r.problems.length) toast(notesText(r.problems), true, { label: t("Other managers"), run: () => go({ view: "settings", section: "others" }) });
      if (r.undo.length) {
        const undos = r.undo;
        const others = found.filter((f) => f.kind === "other" && !f.running);
        record({
          label: t("Brought in mods from other managers"),
          undo: async () => {
            for (const u of undos) { const left = await migrate.undo(u); if (left.length) toast(notesText(left)); emitApp({ type: "library-refresh", game: u.game }); }
          },
          redo: async () => {
            const again = await bringInAll(others);
            undos.splice(0, undos.length, ...again.undo);
            for (const g of again.games) emitApp({ type: "library-refresh", game: g });
          },
        }, true);
      }
      offerDownloads(r.downloads);
    } finally { setStep(null); }
  };
  if (result) {
    return (
      <>
        <p className="hint">{result}</p>
        {open.length > 0 && <p className="hint">{tn(open.length, "{managers} was open, so nothing came from it. Close it, then bring the mods in from Other managers.", "{managers} were open, so nothing came from them. Close them, then bring the mods in from Other managers.", { managers: oxford(open) })}</p>}
        <div className="row fmt-intro-a">
          {open.length > 0 && <Button size="sm" variant="ghost" icon="swap" onClick={() => { setOffer(null); go({ view: "settings", section: "others" }); }}>{t("Other managers")}</Button>}
          <Button size="sm" icon="mods" onClick={() => { setOffer(null); go({ view: "library" }); }}>{t("View mods")}</Button>
        </div>
      </>
    );
  }
  return (
    <>
      <b>{t("Bring in your mods")}</b>
      <p className="hint">{foundText(found)}</p>
      {step && <Waiting what={step} />}
      <div className="row fmt-intro-a">
        <Button size="sm" variant="primary" icon="swap" busy={!!step} onClick={() => void run()}
          title={t("Brings in each mod with the on or off state, options, and link it had. Mods kept where the game can't load them (Integrated Mod Manager, No Reload Mod Manager) move into Mods")}>{t("Bring them in")}</Button>
      </div>
    </>
  );
}

/** A small card at the first start, bottom right (not a window): one button that brings in the mods other managers
 *  left on this PC, and the Mods layouts, with the one resembling a mod manager found on this PC already picked. A
 *  layout pick applies at once, so they can be tried in turn; Done closes it. */
export function FormatIntro() {
  const now = useSyncExternalStore((f) => { offerSubs.add(f); return () => { offerSubs.delete(f); }; }, () => offer);
  if (!now) return null;
  return (
    <aside className="fmt-intro" aria-label={now.found.length ? t("Bring in your mods") : t("Mods layout")}>
      {now.found.length > 0 && <BringInAll found={now.found} />}
      <FirstAdult small />
      {now.layout && (
        <>
          <b>{t("Pick how Mods looks")}</b>
          <p className="hint">{now.manager
            ? t("Laid out like {manager}, which is on this PC.", { manager: now.manager })
            : t("If you used another mod manager, pick the layout you know.")}</p>
          <FormatPicker className="is-small" />
        </>
      )}
      <div className="row fmt-intro-a">
        <FirstLang />
        {now.layout && <Button size="sm" variant="ghost" icon="settings" onClick={() => { setOffer(null); go({ view: "settings", section: "set-format" }); }}
          title={t("Opens Settings, Appearance at the Mods layout")}>{t("Appearance settings")}</Button>}
        <Button size="sm" variant="primary" onClick={() => setOffer(null)}>{t("Done")}</Button>
      </div>
    </aside>
  );
}

/** Mods for adults on GameBanana at the first start, so someone who never wants to see them never does. The same
 *  switch as Settings, GameBanana. */
function FirstAdult({ small }: { small?: boolean }) {
  return small ? (
    <div className="first-adult">
      <b>{t("Mods for adults")}</b>
      <AdultSwitch />
    </div>
  ) : (
    <section className="setup-format">
      <h2>{t("Mods for adults on GameBanana")}</h2>
      <AdultSwitch size="md" />
    </section>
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

  // look again when the window comes back to the front (watchSetup also looks when a game closes). A look that finds
  // the same games redraws nothing
  useEffect(() => {
    const look = () => { if (document.visibilityState === "visible") void lookForGames(true).then((r) => setLookError("error" in r ? r.error : null)); };
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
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
      <FirstAdult />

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
