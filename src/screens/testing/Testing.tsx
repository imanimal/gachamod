// The Testing page (Help > Testing, the command palette, the console's `testing`): start a sandbox copy of gachamod
// as a new player, as someone moving from another manager, or with a copy of a real folder (gacha-core sandbox.rs);
// the release checklist (checks.ts) with Pass, Fail, Skip and a note each, kept between starts;
// and Copy report for Claude. Also the bar a sandbox copy shows along the bottom of the window. Barebones on purpose:
// it's for the owner's last round of hand tests. Owner: SYSTEM area (testing).
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Button, Confirm, Dialog, Panel, Segmented, Select, TextField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { dialogs, errorText, reports, sandbox, shell, type FixtureManager, type ReportItem, type SandboxHas, type SandboxInfo, type SandboxKind, type SandboxMade } from "../../lib/api";
import { useGames } from "../../lib/store";
import { registerCommands } from "../../lib/search";
import { reportContext } from "../../lib/feedback";
import { gameShort } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { CHECKS, type Check } from "./checks";
import { asSaved, closeTesting, mergeResults, openTesting, useTestingOpen, type Mark, type Result, type Saved } from "./state";
import "./testing.css";

/** Where the page shows (once, beside the feedback form), the bar of a sandbox copy, and the palette's entry. */
export function TestingHost() {
  const open = useTestingOpen();
  const [info, setInfo] = useState<SandboxInfo | null>(null);
  useEffect(() => { sandbox.info().then(setInfo).catch(() => {}); }, []);
  useEffect(() => registerCommands("testing", () => [{
    id: "act:testing", title: t("Testing"), section: "Actions", icon: "bug", where: t("Help › Testing"),
    keywords: "test testing sandbox fresh start new user move transfer from manager copy folder checklist hand tests report claude ab",
    run: openTesting,
  }]), []);
  return <>
    {info && <SandboxBar info={info} />}
    {open && <TestingDialog sandboxed={info} onClose={closeTesting} />}
  </>;
}

/** Along the bottom of a sandbox copy: which folder it runs in, and Close sandbox. */
function SandboxBar({ info }: { info: SandboxInfo }) {
  useEffect(() => {
    document.documentElement.dataset.sandbox = "";
    return () => { delete document.documentElement.dataset.sandbox; };
  }, []);
  return createPortal(
    <div className="sandbox-bar" role="status">
      <strong>{t("Sandbox copy for testing")}</strong>
      <span className="sandbox-bar-t" title={info.root}>{t("Your real gachamod, games and Mods folders aren't touched. Folder: {folder}", { folder: info.root })}</span>
      <button type="button" onClick={() => shell.openPath(info.root).catch((e) => toast(errorText(e), true))} title={t("Opens the sandbox's folder")}>{t("Open folder")}</button>
      <button type="button" onClick={openTesting} title={t("Opens the Testing page")}>{t("Testing")}</button>
      <button type="button" onClick={() => sandbox.close().catch((e) => toast(errorText(e), true))} title={t("Quits this sandbox copy. The sandbox folder stays, so Testing can open it again")}>{t("Close sandbox")}</button>
    </div>,
    document.body,
  );
}

/** One check per manager the fixtures can fake, so a new one shows up by itself. */
const managerChecks = (ms: FixtureManager[]): Check[] => ms.map((m) => ({
  id: `move-${m.key}`, area: "Moving from another manager", from: "migration",
  text: `Start as if moving from ${m.name} (${m.games.join(", ")}): the first-start page and Settings find it, one click moves names, characters, links, pictures, on/off, favourites and presets, Undo puts it back, and ${m.name}'s own files are unchanged.`,
}));

function TestingDialog({ sandboxed, onClose }: { sandboxed: SandboxInfo | null; onClose: () => void }) {
  const [saved, setSaved] = useState<Saved | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  const [managers, setManagers] = useState<FixtureManager[]>([]);
  const [filter, setFilter] = useState<"all" | "left" | "fail">("all");
  const [clearing, setClearing] = useState(false);
  const [copying, setCopying] = useState(false);
  const saveTimer = useRef<number | undefined>(undefined);
  // the newest results, so two marks before a render both stay
  const latest = useRef<Saved>({ v: 1, results: {} });
  const put = (s: Saved) => { latest.current = s; setSaved(s); return s; };
  // the sandbox copies share the file: what they marked meanwhile comes in before this page saves or copies its own
  const fresh = async () => put(mergeResults(asSaved(await sandbox.checks()), latest.current));
  const read = () => { setUnread(null); fresh().catch((e) => setUnread(errorText(e))); };
  useEffect(() => {
    read();
    sandbox.managers().then(setManagers).catch(() => {});
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const all = useMemo(() => [...CHECKS, ...managerChecks(managers)], [managers]);
  // a file that can't be read is never saved over
  const write = (next: Saved) => {
    put(next);
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => void fresh().then((s) => sandbox.setChecks(s)).catch((e) => toast(errorText(e), true)), 400);
  };
  const mark = (id: string, m: Partial<Mark>) => {
    const cur = latest.current;
    write({ ...cur, results: { ...cur.results, [id]: { ...cur.results[id], ...m, at: Date.now() } } });
  };
  const counts = useMemo(() => {
    const c = { pass: 0, fail: 0, skip: 0, left: 0 };
    for (const k of all) { const r = saved?.results[k.id]?.r; if (r) c[r]++; else c.left++; }
    return c;
  }, [all, saved]);
  const copy = async () => {
    if (!saved) return;
    setCopying(true);
    try {
      await copyText(await reportForClaude(all, await fresh(), sandboxed));
      toast(t("Copied the report. It's saved in the reports folder too"));
    } catch (e) { toast(errorText(e), true); } finally { setCopying(false); }
  };
  return (
    <Dialog title={t("Testing")} icon="bug" size="xl" onClose={onClose} className="testing" footer={<>
      <Button variant="ghost" icon="folder" onClick={() => reports.dir().then((d) => (d ? shell.openPath(d) : undefined)).catch((e) => toast(errorText(e), true))}
        title={t("Every report gachamod wrote: feedback, crashes, errors and these checklists")}>{t("Open reports folder")}</Button>
      <Button variant="ghost" onClick={onClose}>{t("Close")}</Button>
      <Button variant="primary" icon="copy" busy={copying} disabled={!saved} onClick={() => void copy()} data-t="testing-copy"
        title={t("Copies the checklist, your notes, this PC's setup and the newest reports as one block to paste to Claude, and saves it")}>{t("Copy report for Claude")}</Button>
    </>}>
      {sandboxed && <p className="testing-here">{t("This is a sandbox copy. The copy's data is in {folder}", { folder: sandboxed.data })}</p>}
      <Sandboxes managers={managers} />
      <Panel title={t("Checklist")} icon="check" count={`${counts.pass + counts.fail + counts.skip}/${all.length}`}
        actions={<Button size="sm" variant="ghost" icon="trash" disabled={!saved || counts.left === all.length} onClick={() => setClearing(true)}>{t("Clear results")}</Button>}>
        <div className="testing-sum">
          <span>{tn(counts.pass, "{n} passed", "{n} passed")}</span>
          <span className={counts.fail ? "bad" : undefined}>{tn(counts.fail, "{n} failed", "{n} failed")}</span>
          <span>{tn(counts.skip, "{n} skipped", "{n} skipped")}</span>
          <span>{tn(counts.left, "{n} left", "{n} left")}</span>
          <Segmented size="sm" label={t("Show")} value={filter} onChange={setFilter} options={[
            { value: "all", label: t("All") }, { value: "left", label: t("To do") }, { value: "fail", label: t("Failed") },
          ]} />
        </div>
        {saved ? <CheckList checks={all} saved={saved} filter={filter} mark={mark} />
          : unread ? <p className="hint row"><span>{unread}</span><Button size="sm" icon="refresh" onClick={read}>{t("Try again")}</Button></p>
          : <p className="hint">{t("Reading the checklist")}</p>}
      </Panel>
      {clearing && <Confirm title={t("Clear every result and note?")} yes={t("Clear")} danger onClose={() => setClearing(false)}
        onYes={() => write({ v: 1, results: {}, cleared: Date.now() })}>{t("Start the checklist over for the next release. Reports already saved stay.")}</Confirm>}
    </Dialog>
  );
}

// ── sandboxes ──

function Sandboxes({ managers }: { managers: FixtureManager[] }) {
  const games = useGames();
  // the games gachamod finds by itself: XXMI's, and the ones that load .pak mods
  const fresh = games.filter((g) => g.xxmi || g.importer === "Unreal");
  const [has, setHas] = useState<SandboxHas>("xxmi");
  const [freshGame, setFreshGame] = useState("all");
  const [manager, setManager] = useState("");
  const [fromGame, setFromGame] = useState("");
  const [copyGame, setCopyGame] = useState(games[0]?.id ?? "zzz");
  const [busy, setBusy] = useState<SandboxKind | null>(null);
  const [recent, setRecent] = useState<SandboxMade[]>([]);
  const reload = () => sandbox.list().then(setRecent).catch(() => {});
  useEffect(() => { void reload(); }, []);
  useEffect(() => { if (!manager && managers[0]) setManager(managers[0].key); }, [managers, manager]);
  const m = managers.find((x) => x.key === manager);
  useEffect(() => { if (m && !m.games.includes(fromGame)) setFromGame(m.games[0] ?? ""); }, [m, fromGame]);
  const name = (id: string) => gameShort(games.find((g) => g.id === id)) || id;
  const start = async (kind: SandboxKind, gs: string[], opts?: { has?: SandboxHas; manager?: string; from?: string }) => {
    setBusy(kind);
    try {
      const made = await sandbox.start(kind, gs, opts);
      toast(tn(made.mods, "Opened a sandbox copy with {n} mod", "Opened a sandbox copy with {n} mods"));
      void reload();
    } catch (e) { toast(errorText(e), true); } finally { setBusy(null); }
  };
  const copyFolder = async () => {
    const dir = await dialogs.pickFolder(t("Pick a Mods folder to copy into a sandbox (it's only read)"));
    if (dir) await start("copy", [copyGame], { from: dir });
  };
  const gameOptions = (ids: string[]) => ids.map((id) => ({ value: id, label: name(id) }));
  return (
    <Panel title={t("Sandbox copies")} icon="layers">
      <p className="hint">{t("Each opens another gachamod that keeps data in a separate folder and sees only fake games, XXMI and Mods folders there. Your real setup isn't touched, and Play doesn't start games in it.")}</p>
      <div className="testing-rows">
        <div className="testing-row">
          <div><strong>{t("Start fresh")}</strong><span className="hint">{t("A brand-new player with no gachamod data yet. Games come with their launchers")}</span></div>
          <span className="testing-pair">
            <Select label={t("The PC has")} value={has} onChange={setHas} options={[
              { value: "nothing", label: t("Nothing at all") }, { value: "games", label: t("Games only") }, { value: "xxmi", label: t("Games and XXMI") },
            ]} />
            <Select label={t("Games")} value={freshGame} disabled={has === "nothing"} onChange={setFreshGame} options={[{ value: "all", label: t("Every game") }, ...gameOptions(fresh.map((g) => g.id))]} />
          </span>
          <Button icon="play" busy={busy === "fresh"} disabled={!!busy} onClick={() => void start("fresh", freshGame === "all" ? [] : [freshGame], { has })} data-t="sandbox-fresh">{t("Start fresh")}</Button>
        </div>
        <div className="testing-row">
          <div><strong>{t("Start as if moving from")}</strong><span className="hint">{managers.length ? t("That manager's fake library: 6 to 60 mods, some off, some with links and pictures") : t("No fake libraries are built yet")}</span></div>
          <span className="testing-pair">
            <Select label={t("Manager")} value={manager} disabled={!managers.length} onChange={setManager} options={managers.map((x) => ({ value: x.key, label: x.name }))} />
            <Select label={t("Game")} value={fromGame} disabled={!m} onChange={setFromGame} options={gameOptions(m?.games ?? [])} />
          </span>
          <Button icon="import" busy={busy === "from"} disabled={!!busy || !m || !fromGame} onClick={() => void start("from", [fromGame], { manager })} data-t="sandbox-from">{t("Start")}</Button>
        </div>
        <div className="testing-row">
          <div><strong>{t("Test with a copy of my real folder")}</strong><span className="hint">{t("Pick another manager's Mods folder. It's copied into a sandbox and only read")}</span></div>
          <Select label={t("As the Mods folder of")} value={copyGame} onChange={setCopyGame} options={gameOptions(games.map((g) => g.id))} />
          <Button icon="folder" busy={busy === "copy"} disabled={!!busy} onClick={() => void copyFolder()} data-t="sandbox-copy">{t("Pick folder")}</Button>
        </div>
      </div>
      {recent.length > 0 && (
        <details className="testing-recent">
          <summary>{tn(recent.length, "{n} sandbox made before", "{n} sandboxes made before")}</summary>
          <ul>
            {recent.slice(0, 12).map((s) => (
              <li key={s.root}>
                <span className="mono" title={s.root}>{new Date(s.made).toLocaleString()}</span>
                <span>{s.kind === "from" ? `${managers.find((x) => x.key === s.manager)?.name ?? s.manager ?? ""}, ${s.games.map(name).join(", ")}` : s.kind === "copy" ? t("Copy for {game}", { game: s.games.map(name).join(", ") }) : s.has === "nothing" ? t("Fresh: no games, no XXMI") : s.has === "games" ? t("Fresh, no XXMI: {games}", { games: s.games.map(name).join(", ") }) : t("Fresh: {games}", { games: s.games.map(name).join(", ") })}</span>
                <span className="hint">{tn(s.mods, "{n} mod", "{n} mods")}</span>
                <Button size="sm" variant="ghost" onClick={() => sandbox.open(s.root).catch((e) => toast(errorText(e), true))} title={t("Opens gachamod in this sandbox again, with what was done in it")}>{t("Open")}</Button>
                <Button size="sm" variant="ghost" icon="folder" onClick={() => shell.openPath(s.root).catch((e) => toast(errorText(e), true))} title={s.root}>{t("Folder")}</Button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </Panel>
  );
}

// ── the checklist ──

function CheckList({ checks, saved, filter, mark }: { checks: Check[]; saved: Saved; filter: "all" | "left" | "fail"; mark: (id: string, m: Partial<Mark>) => void }) {
  const shown = checks.filter((c) => {
    const r = saved.results[c.id]?.r;
    return filter === "all" || (filter === "left" ? !r : r === "fail");
  });
  const areas = [...new Set(shown.map((c) => c.area))];
  if (!shown.length) return <p className="hint">{filter === "fail" ? t("Nothing failed") : t("Nothing left")}</p>;
  return (
    <div className="testing-checks">
      {areas.map((a) => (
        <section key={a}>
          <h4>{a}</h4>
          {shown.filter((c) => c.area === a).map((c) => <CheckRow key={c.id} check={c} mark={saved.results[c.id]} set={(m) => mark(c.id, m)} />)}
        </section>
      ))}
    </div>
  );
}

const RESULTS: Array<{ r: Result; label: string; icon: "check" | "x" | "right" }> = [
  { r: "pass", label: t("Pass"), icon: "check" }, { r: "fail", label: t("Fail"), icon: "x" }, { r: "skip", label: t("Skip"), icon: "right" },
];

function CheckRow({ check, mark, set }: { check: Check; mark?: Mark; set: (m: Partial<Mark>) => void }) {
  const [noting, setNoting] = useState(false);
  const r = mark?.r;
  return (
    <div className="testing-check" data-r={r ?? "left"}>
      <p>{check.text}</p>
      <span className="testing-btns" role="group" aria-label={t("Result")}>
        {RESULTS.map((x) => (
          <Button key={x.r} size="sm" variant={r === x.r ? "primary" : "ghost"} icon={x.icon} aria-pressed={r === x.r}
            onClick={() => { set({ r: r === x.r ? undefined : x.r }); if (x.r === "fail") setNoting(true); }}>{x.label}</Button>
        ))}
        <Button size="sm" variant="ghost" icon="edit" aria-pressed={noting} onClick={() => setNoting((n) => !n)} title={t("Add a note: what you saw, what you expected")}>{t("Notes")}</Button>
      </span>
      {(noting || !!mark?.note) && <TextField multiline rows={2} autoFocus={noting} value={mark?.note ?? ""} onChange={(note) => set({ note })} placeholder={t("What you saw, and what you expected")} />}
    </div>
  );
}

/** Text to the clipboard, through the older copy command when the window isn't allowed to write it directly. */
async function copyText(text: string) {
  try { await navigator.clipboard.writeText(text); return; } catch { /* the older way below */ }
  const box = document.createElement("textarea");
  box.value = text;
  box.style.cssText = "position:fixed;opacity:0;pointer-events:none";
  document.body.appendChild(box);
  box.select();
  const ok = document.execCommand("copy");
  box.remove();
  if (!ok) throw new Error(t("Couldn't copy to the clipboard"));
}

/** The block for Claude:the checklist's results and notes, this PC's setup and the newest reports, also saved as a
 *  "testing" report (its file holds the logs and steps too). */
async function reportForClaude(all: Check[], saved: Saved, sb: SandboxInfo | null): Promise<string> {
  const rows = all.map((c) => ({ id: c.id, area: c.area, check: c.text, from: c.from, result: saved.results[c.id]?.r ?? "left", note: saved.results[c.id]?.note?.trim() || undefined }));
  const extra = { checklist: rows, sandbox: sb?.root ?? null };
  const notes = rows.filter((r) => r.note).map((r) => `${r.id}: ${r.note}`).join("\n");
  const { path, report } = await reports.save(notes || undefined, extra);
  const newest: ReportItem[] = await reports.list(12).catch(() => []);
  const ctx = reportContext();
  const by = (res: string) => rows.filter((r) => r.result === res);
  const line = (r: (typeof rows)[number]) => `- [${r.id}] (${r.area}) ${r.check}${r.note ? `\n  note: ${r.note}` : ""}`;
  return [
    `gachamod testing report. Full report with logs and steps: ${path}`,
    `summary: ${String(report.summary ?? "")}`,
    `app: ${JSON.stringify(report.app ?? {})}`,
    `window: ${JSON.stringify(ctx.window ?? {})}`,
    `checklist: ${by("pass").length} pass, ${by("fail").length} fail, ${by("skip").length} skip, ${by("left").length} left`,
    "",
    "## failed",
    ...(by("fail").length ? by("fail").map(line) : ["(none)"]),
    "",
    "## notes on checks that didn't fail",
    ...(rows.some((r) => r.note && r.result !== "fail") ? rows.filter((r) => r.note && r.result !== "fail").map((r) => `- [${r.id}] ${r.result}: ${r.note}`) : ["(none)"]),
    "",
    `## passed: ${by("pass").map((r) => r.id).join(", ") || "(none)"}`,
    `## skipped: ${by("skip").map((r) => r.id).join(", ") || "(none)"}`,
    `## left: ${by("left").map((r) => r.id).join(", ") || "(none)"}`,
    "",
    "## newest reports (node scripts/reports.mjs prints them in full)",
    ...newest.map((r) => `- ${r.summary}\n  ${r.path}`),
  ].join("\n");
}
