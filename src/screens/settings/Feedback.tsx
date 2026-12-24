// Settings, "Feedback and privacy": feedback to me, the usage counts and crash reports switches, testing the in-game
// menu, and the log folder. Also the row for starting as administrator. The form opens from Settings, the search
// ("Send feedback") and a screen that hit an error. It asks only for the person's words and an optional screenshot;
// the rest of the report (gacha-core reports.rs) goes by itself, listed on one line that opens. Owner: SYSTEM area
// (testing).
import { useEffect, useRef, useState, useSyncExternalStore, type ClipboardEvent, type KeyboardEvent } from "react";
import { Button, Dialog, Panel, TextField, Toggle } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { admin, errorText, rendering, report, shell, type AdminState, type GameState, type RenderState, type ReportState } from "../../lib/api";
import { renderLogPref } from "../../lib/renderWatch";
import { restartAsAdmin } from "../../lib/elevation";
import { closeFeedback, installReportContext, openFeedback, openGameCheck, reportContext, useFeedbackStart, type FeedbackStart as Start } from "../../lib/feedback";
import { TestingHost } from "../testing/Testing";
import { currentGame, currentRoute, useGame } from "../../lib/store";
import { SetRow } from "./parts";
import { onWindows } from "../../lib/platform";
import { setTester, useMenuTestShown, useTester } from "../ingame/data";
import { consolePref } from "../../dev/console/setting";
import { t } from "../../lib/i18n";
import { gameShort } from "../../lib/games";

// ── the form ──

export { openFeedback };

/** Where the form shows (once, in App), and the Testing page with it. Starts noting what reports carry. */
export function FeedbackHost() {
  const s = useFeedbackStart();
  useEffect(() => installReportContext(), []);
  return <>
    {s && <FeedbackDialog start={s} onClose={closeFeedback} />}
    <TestingHost />
  </>;
}

/** What was typed into the form and the picture, kept for the rest of the session so closing it (Esc, Cancel) loses
 *  nothing. Cleared on send. */
const draft = { text: "", shot: null as string | null };

/** A picture as a JPEG data URL, at most 1400 px wide, small enough to go with the report. */
async function shrink(file: Blob): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((res, rej) => { const i = new Image(); i.onload = () => res(i); i.onerror = () => rej(new Error(t("That file isn't a picture"))); i.src = url; });
    const scale = Math.min(1, 1400 / img.naturalWidth);
    const c = document.createElement("canvas");
    c.width = Math.round(img.naturalWidth * scale); c.height = Math.round(img.naturalHeight * scale);
    c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
    let out = c.toDataURL("image/jpeg", 0.8);
    if (out.length > 600_000) out = c.toDataURL("image/jpeg", 0.55);
    return out;
  } finally { URL.revokeObjectURL(url); }
}

function FeedbackDialog({ start: s, onClose }: { start: Start; onClose: () => void }) {
  const keep = !s.text && !!(draft.text.trim() || draft.shot);
  const [text, setText] = useState(keep ? draft.text : s.text);
  const [shot, setShot] = useState<string | null>(keep ? draft.shot : null);
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  useEffect(() => { draft.text = text; draft.shot = shot; }, [text, shot]);
  const take = (f: Blob | null | undefined) => { if (f) shrink(f).then(setShot).catch((e) => toast(errorText(e), true)); };
  const send = async () => {
    if (busy || (!text.trim() && !shot)) return;
    setBusy(true);
    try {
      await report.feedback({ kind: s.kind, text, logs: true, screen: currentRoute().view, game: currentGame()?.id, screenshot: shot?.replace(/^data:image\/jpeg;base64,/, "") });
      toast(t("Thanks. Your feedback was sent"));
      draft.text = ""; draft.shot = null;
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  const keys = (e: KeyboardEvent) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void send(); } };
  const paste = (e: ClipboardEvent) => {
    const item = [...e.clipboardData.items].find((i) => i.type.startsWith("image/"));
    if (item) { e.preventDefault(); take(item.getAsFile()); }
  };
  return (
    <Dialog title={t("Send feedback")} icon="help" onClose={onClose} locked={busy ? t("Sending your feedback") : undefined} footer={<>
      <Button variant="ghost" onClick={onClose} disabled={busy}>{t("Cancel")}</Button>
      <Button variant="primary" icon="upload" busy={busy} disabled={busy || (!text.trim() && !shot)} onClick={() => void send()} data-t="feedback-send"
        title={t("Sends it to me (Ctrl+Enter)")}>{t("Send")}</Button>
    </>}>
      <div className="feedback" onKeyDown={keys} onPaste={paste}>
        <TextField multiline rows={6} autoFocus label={t("What happened?")} value={text} onChange={setText}
          placeholder={t("What went wrong or what you want. For example: the skin didn't change after I picked it in the game's menu.")} />
        <div className="feedback-shot">
          {shot ? <>
            <img src={shot} alt={t("Your picture")} />
            <Button size="sm" variant="ghost" icon="x" onClick={() => setShot(null)} title={t("Takes the picture off")}>{t("Remove picture")}</Button>
          </> : <>
            <Button size="sm" icon="image" onClick={() => fileRef.current?.click()} title={t("Pick a screenshot. Ctrl+V pastes one too (Win+Shift+S takes one)")}>{t("Add a screenshot")}</Button>
            <span className="hint">{t("Optional. Ctrl+V pastes one")}</span>
          </>}
          <input ref={fileRef} type="file" accept="image/*" hidden onChange={(e) => { take(e.target.files?.[0]); e.target.value = ""; }} />
        </div>
        <details className="feedback-more">
          <summary title={t("Your user folder's name is taken out of the logs first. Nothing from your mods' files goes")}>
            {t("Also sends what you did last, errors, the end of the log, settings you changed, mod counts and the app version")}
          </summary>
          <pre className="mono">{JSON.stringify(reportContext(), null, 1).slice(0, 6000)}</pre>
        </details>
      </div>
    </Dialog>
  );
}

// ── settings ──

// The panels of Settings, "Feedback and privacy": the form, what gets sent, and under Advanced settings testing the
// in-game menu and the log files.

/** What gets sent and where the logs are, read once and shared by the panels that show it. */
let reportNow: ReportState | null = null;
let reportAsked = false;
const reportSubs = new Set<() => void>();
const setReport = (s: ReportState) => { reportNow = s; reportSubs.forEach((f) => f()); };
function useReport(): ReportState | null {
  useEffect(() => { if (!reportAsked) { reportAsked = true; report.state().then(setReport).catch(() => { reportAsked = false; }); } }, []);
  return useSyncExternalStore((f) => { reportSubs.add(f); return () => { reportSubs.delete(f); }; }, () => reportNow);
}

/** Feedback: the form. */
export function FeedbackSection() {
  return (
    <Panel title={t("Feedback")} icon="help" id="feedback">
      <div className="set-rows">
        <SetRow id="set-feedback" label={t("Send feedback")}>
          <Button size="sm" icon="help" onClick={() => openFeedback()} data-t="feedback-open" title={t("Opens a short form")}>{t("Send feedback")}</Button>
        </SetRow>
      </div>
    </Panel>
  );
}

/** Testing the in-game menu: the tester options and, while they're on, the test for the game picked in the sidebar when
 *  its menu isn't confirmed yet. On Feedback and privacy with the ids (the backend's "Turn on Tester options in
 *  Settings, Feedback and privacy" leads there) and on In game as a `copy` without them. Both share one state. */
export function TesterSection({ copy }: { copy?: boolean }) {
  const game = useGame();
  return (
    <Panel title={t("Testing the in-game menu")} icon="check" id={copy ? undefined : "tester"}>
      <div className="set-rows">
        <TesterRow id={copy ? undefined : "set-tester"} />
        {game && <MenuTestRow key={game.id} game={game} id={copy ? undefined : "set-gamecheck"} />}
      </div>
    </Panel>
  );
}

/** Shows only with tester options on, in a game whose in-game menu isn't confirmed. */
function MenuTestRow({ game, id }: { game: GameState; id?: string }) {
  const shown = useMenuTestShown(game.id);
  if (!shown) return null;
  const name = gameShort(game);
  return (
    <SetRow id={id} label={t("Test the in-game menu")}
      tip={t("I can't test every game myself. This walks you through trying the in-game menu in {game}, one step at a time, then sends me what worked and what didn't. About ten minutes with the game open", { game: name })}>
      <Button size="sm" icon="check" onClick={openGameCheck} data-t="gamecheck-open" title={t("Opens the test for {game}, the game picked in the sidebar", { game: name })}>{t("Start test")}</Button>
    </SetRow>
  );
}

const TELEMETRY_DOC = "https://github.com/imanimal/gachamod/blob/main/docs/telemetry.md";

/** Usage counts and crash reports: what gachamod sends by itself, each with a switch. */
export function PrivacySection() {
  const st = useReport();
  const set = (p: { usage?: boolean; crashes?: boolean }) => {
    report.set(p).then(setReport).catch((e) => toast(errorText(e), true));
  };
  const resetId = () => {
    report.resetId().then((n) => { setReport(n); toast(t("Reset the install id")); }).catch((e) => toast(errorText(e), true));
  };
  return (
    <Panel title={t("Usage counts and crash reports")} icon="eye" id="privacy">
      <p className="hint">{t("Neither one sends your mods or their files.")}</p>
      <div className="set-rows">
        <SetRow id="set-usage" label={t("Usage counts")}
          tip={t("Sends me anonymous counts of which screens and buttons get used, with a random id for this install, the app version, the game's short name, and whether the mouse, keyboard, or a controller was used. Never your mods, their names or files, file paths, or account details")}>
          <span className="set-admin">
            <Button size="sm" variant="ghost" icon="external" onClick={() => shell.openUrl(TELEMETRY_DOC).catch((e) => toast(errorText(e), true))}
              title={t("Opens docs/telemetry.md in gachamod's source, which lists every count")}>{t("List of counts")}</Button>
            <Toggle checked={st?.usage ?? true} disabled={!st} onChange={(v) => set({ usage: v })} />
          </span>
        </SetRow>
        <SetRow id="set-install-id" label={t("Install id")} tip={t("The random id every usage count and crash report carries. A new one means what is sent from now on can't be linked to what was sent before")}>
          <span className="set-admin">
            <span className="set-path mono" title={t("Made once for this install. It isn't tied to you or your account")}>{st ? st.installId ?? t("None made yet") : ""}</span>
            <Button size="sm" variant="ghost" icon="refresh" disabled={!st?.installId} onClick={resetId}
              title={t("Throws this id away. The next count gets a new one")}>{t("Reset id")}</Button>
          </span>
        </SetRow>
        <SetRow id="set-crashes" label={t("Crash reports")} tip={t("When gachamod crashes or the window goes black, sends me what went wrong and the end of the log, with your user folder's name taken out. Never your mods or their files")}>
          <Toggle checked={st?.crashes ?? true} disabled={!st} onChange={(v) => set({ crashes: v })} />
        </SetRow>
      </div>
    </Panel>
  );
}

/** Log files: gachamod.log's folder and the rendering log. */
export function LogsSection() {
  const st = useReport();
  return (
    <Panel title={t("Log files")} icon="file" id="logs">
      <div className="set-rows">
        <SetRow id="set-logs" label={t("Logs")}>
          <Button size="sm" icon="folder" disabled={!st?.logsDir} title={st?.logsDir ?? undefined}
            onClick={() => { if (st?.logsDir) shell.openPath(st.logsDir).catch((e) => toast(errorText(e), true)); }}>{t("Open logs folder")}</Button>
        </SetRow>
        <RenderLogRow id="set-render-log" />
        <ConsoleRow />
      </div>
    </Panel>
  );
}

function ConsoleRow() {
  const on = consolePref.use();
  return (
    <SetRow id="set-console" label={t("Developer console")} hint={t("Shift+` (the key left of 1) opens a panel with everything gachamod logs as it happens, and a line for commands")}>
      <Toggle checked={on} onChange={(v) => void consolePref.set(v, v ? t("Turned on the developer console") : t("Turned off the developer console"))} />
    </SetRow>
  );
}

const RENDER_TIP = t("Writes graphics errors to a log file. Each problem gets an incident file with your graphics card, driver, screens, and what the window showed. Attach gachamod's logs when you send feedback to include the newest one. If the window is black, press Win+R and open {folder}",
  { folder: String.raw`%APPDATA%\app.gachamod.desktop\logs\rendering` });

/** Settings, under Log files and under Appearance (with Hardware acceleration): the rendering log and its folder. Both copies share the setting.
 *  `id` goes on one copy, the one a route scrolls to. */
export function RenderLogRow({ id }: { id?: string }) {
  const on = renderLogPref.use();
  const [st, setSt] = useState<RenderState | null>(null);
  useEffect(() => { rendering.state().then(setSt).catch(() => {}); }, []);
  return (
    <SetRow id={id} label={t("Rendering log")} tip={RENDER_TIP}>
      <span className="set-admin">
        <Button size="sm" icon="folder" disabled={!st?.dir} title={st?.dir ?? undefined}
          onClick={() => { if (st?.dir) shell.openPath(st.dir).catch((e) => toast(errorText(e), true)); }}>{t("Open folder")}</Button>
        <Toggle checked={on} ariaLabel={t("Rendering log")} onChange={(v) => void renderLogPref.set(v)} />
      </span>
    </SetRow>
  );
}

/** Tester options: the menu the game draws, in the games that don't have it already (live.rs drawn_menu_open), and the
 *  test that sends me how it went there. Switching in game with the menu over the game works in every game without
 *  them. */
function TesterRow({ id }: { id?: string }) {
  const on = useTester();
  return (
    <SetRow id={id} label={t("Tester options")}
      tip={t("Adds the skin menu the game draws itself to Wuthering Waves, Endfield, and the other games, and a test that sends me how it went. Zenless Zone Zero, Genshin Impact, Star Rail, and Honkai Impact 3rd always have it. Unlike gachamod's menu over the game, it opens in exclusive fullscreen")}>
      <Toggle checked={on} onChange={(v) => void setTester(v)} />
    </SetRow>
  );
}

const ADMIN_TIP = t("Windows asks for permission each time gachamod starts, and dragging files in from Explorer doesn't work while it runs this way");

// the row shows on two pages (Games and mod loaders, In-game profile hotkeys), so its state is shared and both copies agree
let adminNow: AdminState | null = null;
let adminAsked = false;
const adminSubs = new Set<() => void>();
const setAdmin = (s: AdminState) => { adminNow = s; adminSubs.forEach((f) => f()); };
function useAdmin(): AdminState | null {
  useEffect(() => { if (!adminAsked) { adminAsked = true; admin.state().then(setAdmin).catch(() => { adminAsked = false; }); } }, []);
  return useSyncExternalStore((f) => { adminSubs.add(f); return () => { adminSubs.delete(f); }; }, () => adminNow);
}

/** Settings, under Launch options (Run as administrator) and In-game profile hotkeys: start as administrator every time, or once now. `id` goes on one copy,
 *  the one a route scrolls to. */
export function AdminRow({ id }: { id?: string }) {
  const st = useAdmin();
  const always = (on: boolean) => {
    // the row's own Restart as administrator button is right beside the switch, so no toast offers it again
    admin.setAlways(on).then(setAdmin).catch((e) => toast(errorText(e), true));
  };
  if (!st || !onWindows) return null;
  return (
    <div className="set-rows">
      <SetRow id={id} label={t("Run as administrator")} tip={ADMIN_TIP}
        hint={st.elevated ? t("gachamod is running as administrator now") : t("Needed for the in-game menu, profile hotkeys, and reloads in games that run as administrator, like Zenless Zone Zero")}>
        <span className="set-admin">
          {!st.elevated && <Button size="sm" onClick={restartAsAdmin} data-t="admin-restart" title={t("Closes gachamod and opens it again as administrator. Windows asks you first")}>{t("Restart as administrator")}</Button>}
          <Toggle checked={st.always} onChange={always} label={t("Always")} />
        </span>
      </SetRow>
    </div>
  );
}
