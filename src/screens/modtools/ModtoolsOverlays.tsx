// App-wide MODTOOLS layers: the .gmod import window (app event open-pack), the share window (app events
// export-mods, export-profile, export-pack), and what is wrong with the game's mods (fixes/ProblemsNow.tsx). Owner:
// MODTOOLS area.
import { useEffect, useMemo, useRef, useState } from "react";
import { held, inTauri } from "../../lib/tauri";
import { allGames, emitApp, onApp, useGameId, useGames } from "../../lib/store";
import {
  dialogs, errorEnglish, errorKind, errorText, fileUrl, library, PACK_EXT, packs, shell,
  type ExportPlan, type FolderPlan, type GameId, type GoesOff, type ImportOptions, type PackFiles, type PackInto, type PackOnly, type PackPreview, type PackPreviewMod, type PackScope, type PackShape, type PlanMod, type Profile,
} from "../../lib/api";
import { downloadSizes, downloadTotal, modThumbs } from "../../lib/gamebanana";
import { useAdult } from "../../lib/adult";
import { onWindows } from "../../lib/platform";
import { gameName, gameShort } from "../../lib/games";
import { ask } from "../../lib/needs";
import { sentenceGap, t, tb, tn } from "../../lib/i18n";
import { Badge, Button, Dialog, Progress, Segmented, Skeleton, TextField, Toggle, formatBytes, timeAgo } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { record, toastUndo } from "../../lib/history";
import { background } from "../../lib/clickWait";
import { showDownloads } from "../../lib/toastGo";
import { placeFor } from "../../lib/places";
import { notesText, oxford } from "../../lib/notes";
import { fileName } from "./toolsBadge";
import "../tools/wrongFixes";
import "../tools/autoFix";
import { ProblemsNow } from "../fixes/ProblemsNow";
import { setOn } from "../library/actions";
import { switchTo } from "../profiles/actions";
import { loadProfiles, profilesChanged } from "../profiles/data";
import { PackFolders } from "./PackFolders";
import { copyShareCode } from "./shareCode";
import { PackPick, type PackFilter, type PackMod } from "./PackPick";
import { PutInto } from "./PutInto";
import "./modtools.css";

type ExportJob = { game: GameId; scope: PackScope; modIds: string[]; profileId: number | null };

export function ModtoolsOverlays() {
  const [importPath, setImportPath] = useState<string | null>(null);
  const [exportJob, setExportJob] = useState<ExportJob | null>(null);
  const game = useGameId();

  useEffect(() => onApp((e) => {
    if (e.type === "open-pack") setImportPath(e.path);
    else if (e.type === "export-mods") setExportJob({ game: e.game, scope: "mods", modIds: e.modIds, profileId: null });
    else if (e.type === "export-profile") setExportJob({ game: e.game, scope: "profile", modIds: [], profileId: e.profileId });
    else if (e.type === "export-pack") setExportJob({ game: e.game, scope: e.scope, modIds: [], profileId: null });
  }), []);

  return (
    <>
      {game && <ProblemsNow key={game} game={game} />}
      {importPath && <PackImport key={importPath} path={importPath} onClose={() => setImportPath(null)} />}
      {exportJob && <PackExport key={`${exportJob.game}-${exportJob.scope}-${exportJob.profileId}-${exportJob.modIds.join(",")}`} job={exportJob} onClose={() => setExportJob(null)} />}
    </>
  );
}

/** Progress events while a pack job runs. */
function usePackProgress(on: boolean): number | null {
  const [p, setP] = useState<number | null>(null);
  useEffect(() => {
    if (!on) { setP(null); return; }
    setP(0);
    return held(packs.onProgress(({ done, total }) => setP(total > 0 ? done / total : null)));
  }, [on]);
  return p;
}

/** Cancel while a pack job runs: the button waits, greyed, until the job has stopped. */
function useStop(busy: boolean): { stop: () => void; stopping: boolean } {
  const [stopping, setStopping] = useState(false);
  useEffect(() => { if (!busy) setStopping(false); }, [busy]);
  return { stopping, stop: () => { setStopping(true); packs.stop().catch((e) => { setStopping(false); toast(errorText(e), true); }); } };
}

/** The bar of a job comes at the end of a window that can be longer than the screen. */
const intoView = (el: HTMLElement | null) => { el?.scrollIntoView({ block: "nearest" }); };

function useMounted() {
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  return live;
}

// ── export ──

const SCOPE_TITLE: Record<PackScope, string> = { mods: t("Share mods"), profile: t("Share profile"), game: t("Share library"), all: t("Share every game") };

/** Files up to this size send in most chat apps (the size the user aimed for). */
const SMALL_FILE = 20 * 1024 * 1024;

/** About how big the file comes out: links are a few hundred bytes a mod, files at most their size. */
function estimate(plan: ExportPlan, files: PackFiles): { size: number; upTo: boolean } {
  const links = Math.max(2048, plan.mods * 700 + plan.profiles * 400);
  if (files === "links") return { size: links, upTo: false };
  if (files === "unlinked") return { size: links + plan.unlinkedSize, upTo: plan.unlinkedSize > 0 };
  return { size: links + plan.totalSize, upTo: true };
}

const SHARE_FILTERS: PackFilter[] = [{ id: "unlinked", label: t("No link"), has: (m) => m.gbModId === null }];

function PackExport({ job, onClose }: { job: ExportJob; onClose: () => void }) {
  const games = useGames();
  const adult = useAdult();
  const g = games.find((x) => x.id === job.game);
  const live = useMounted();
  const close = useRef(onClose);
  close.current = onClose;
  const [plan, setPlan] = useState<ExportPlan | null>(null);
  const [title, setTitle] = useState("");
  const titled = useRef(false);
  const [files, setFiles] = useState<PackFiles>("links");
  const [shape, setShape] = useState<PackShape>("gmod");
  /** The manager a .zip or folder is for. */
  const [to, setTo] = useState("");
  /** Its folders, and the choices they were worked out for. */
  const [folders, setFolders] = useState<{ plan: FolderPlan; key: string } | null>(null);
  const [vars, setVars] = useState(true);
  const [only, setOnly] = useState<PackOnly>("");
  const [withProfiles, setWithProfiles] = useState(true);
  // notes and tags are the player's own, so they go along only when asked to
  const [withNotes, setWithNotes] = useState(false);
  const [leave, setLeave] = useState<ReadonlySet<string>>(new Set());
  const [choosing, setChoosing] = useState(false);
  const [busy, setBusy] = useState(false);
  const progress = usePackProgress(busy);
  const { stop, stopping } = useStop(busy);
  const first = useRef(true);
  // what decides which mods go in, the same for the plan and the file
  const which = useMemo(() => ({ game: job.game, modIds: job.modIds, profileId: job.profileId, scope: job.scope, only, skipProfiles: !withProfiles, leave: [...leave] }), [job, only, withProfiles, leave]);

  useEffect(() => {
    let stale = false;
    packs.plan({ ...which, includeVars: false }).then((p) => {
      if (!live.current || stale) return;
      setPlan(p);
      // the title follows the choices until it's typed in
      if (!titled.current) setTitle(p.title);
      // with every mod linked (or none) two of the choices make the same file
      const fit: PackFiles = p.linked === 0 ? "files" : p.unlinked === 0 ? "links" : p.suggested;
      if (first.current) setFiles(fit);
      else setFiles((f) => ((f === "links" || f === "unlinked") && p.linked === 0) || (f === "unlinked" && p.unlinked === 0) ? fit : f);
      first.current = false;
    }).catch((e) => { toast(errorText(e), true); if (live.current && first.current) close.current(); });
    return () => { stale = true; };
  }, [which, live]);

  // a .gmod file is for gachamod; the other two are for anybody, and hold one game
  const open = shape !== "gmod";
  const foldersKey = open && plan?.mods ? JSON.stringify({ ...which, to }) : null;
  useEffect(() => {
    if (!foldersKey) return;
    let stale = false;
    packs.folders({ ...which, to, includeVars: false }).then((p) => { if (live.current && !stale) setFolders({ plan: p, key: foldersKey }); })
      .catch((e) => { if (live.current && !stale) toast(errorText(e), true); });
    return () => { stale = true; };
  }, [foldersKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const what = (() => {
    if (!plan) return "";
    const mods = tn(open && folders ? folders.plan.mods : plan.mods, "{n} mod", "{n} mods");
    const parts = plan.profiles && !open ? t("{mods} and {profiles}", { mods, profiles: tn(plan.profiles, "{n} profile", "{n} profiles") }) : mods;
    if (job.scope === "all") return t("{what} from {games}", { what: parts, games: tn(plan.games.length, "{n} game", "{n} games") });
    return g ? t("{what} for {game}", { what: parts, game: gameName(g) }) : parts;
  })();

  const save = async () => {
    if (!plan) return;
    const ext = open ? "zip" : PACK_EXT;
    const name = shape === "folder" ? fileName(title) : `${fileName(title)}.${ext}`;
    let dest: string | null;
    try {
      if (shape === "folder") {
        const at = await dialogs.pickFolder(t("Where to make the folder \"{name}\"", { name }));
        dest = at && `${at.replace(/[\\/]+$/, "")}${at.includes("\\") ? "\\" : "/"}${name}`;
      } else dest = await dialogs.saveFile({ title: t("Save as"), defaultPath: name, extensions: [ext] });
    } catch (e) { toast(errorText(e), true); return; }
    if (!dest && !inTauri()) dest = `C:\\Users\\Player\\Documents\\${name}`;
    if (!dest || !live.current) return;
    setBusy(true);
    try {
      const r = await packs.export({ ...which, files: open ? shape : files, to, includeVars: vars, skipNotes: !withNotes, title: title.trim() || null, dest });
      const show = { label: t("Show in folder"), run: () => { shell.revealPath(r.path).catch((e) => toast(errorText(e), true)); } };
      const copy = { label: t("Copy file"), run: () => packs.copy(r.path).then(() => { toast(t("Copied the file. Paste it in a chat with Ctrl+V")); }, (e) => { toast(errorText(e), true); }) };
      const said = shape === "folder" ? t("Saved the folder ({size})", { size: formatBytes(r.size) }) : t("Saved the file ({size})", { size: formatBytes(r.size) });
      if (onWindows && shape !== "folder") toast(said, false, copy, show); else toast(said, false, show);
      if (live.current) onClose();
    } catch (e) {
      if (errorKind(e) === "cancelled") toast(open ? t("Stopped. Nothing was saved") : t("Stopped. No file was saved"), "info"); else toast(errorText(e), true);
      if (live.current) setBusy(false);
    }
  };

  const copyLinks = () => {
    if (!plan?.links) return;
    navigator.clipboard.writeText(plan.links)
      .then(() => toast(tn(plan.linked, "Copied {n} link", "Copied {n} links")))
      .catch(() => toast(t("Couldn't copy to the clipboard"), true));
  };

  const est = plan ? estimate(plan, files) : null;
  const unnamed = plan && plan.unlinked > 0
    ? (() => {
      const list = plan.unlinkedNames.slice(0, 8);
      return oxford(plan.unlinked > list.length ? [...list, t("{n} more", { n: plan.unlinked - list.length })] : list, 99);
    })()
    : "";
  const size = est ? formatBytes(est.size) : "";
  const note = !plan || !est ? "" : files === "links"
    ? (plan.unlinked
      ? tn(plan.unlinked, "About {size}. {n} mod without a GameBanana link goes in by name only: {names}.",
        "About {size}. {n} mods without a GameBanana link go in by name only: {names}.", { size, names: unnamed })
      : t("About {size}. gachamod on the other PC downloads the mods from GameBanana.", { size }))
    : files === "unlinked"
      ? (plan.unlinked
        ? (est.upTo ? t("Up to {size}, with the files of {names}.", { size, names: unnamed }) : t("About {size}, with the files of {names}.", { size, names: unnamed }))
        : est.upTo ? t("Up to {size}.", { size }) : t("About {size}.", { size }))
      : plan.linked === 0
        ? t("Up to {size}. None of these mods have a GameBanana link, so their files go in.", { size })
        : t("Up to {size}.", { size });
  const big = !!est && est.size > SMALL_FILE && files !== "links";
  const shapes: Array<{ value: PackShape; label: string; title: string }> = [
    { value: "gmod", label: t(".gmod file"), title: t("For somebody with gachamod. Links or files, with your options and profiles if you like") },
    { value: "zip", label: t("ZIP"), title: t("For anybody. The mods' files in one .zip, in a folder for each character") },
    { value: "folder", label: t("Folder"), title: t("The same as a folder on this PC, to put into another mod manager") },
  ];
  const ready = folders && folders.key === foldersKey ? folders.plan : null;
  const openSize = ready ? formatBytes(ready.size) : "";
  const tooBig = shape === "zip" && !!ready && ready.size > SMALL_FILE;
  const openNote = !ready ? "" : shape === "zip" ? t("Up to {size}.", { size: openSize }) : t("About {size}.", { size: openSize });
  const choices = !plan ? [] : ([
    plan.linked > 0 && { value: "links", label: t("Links only"), title: t("GameBanana links and your settings, the smallest file. Files you changed by hand stay here") },
    plan.linked > 0 && plan.unlinked > 0 && { value: "unlinked", label: t("Links + files"), title: t("Links for GameBanana mods, and the files of mods without a link") },
    { value: "files", label: t("All files"), title: t("Every mod's files, so the other PC downloads nothing") },
  ].filter(Boolean) as Array<{ value: PackFiles; label: string; title: string }>);
  const heading = job.scope === "game" && g ? t("Share {game} library", { game: gameShort(g) }) : SCOPE_TITLE[job.scope];
  // a profile file is its own on/off list, so these choices are for the rest, and only when they'd change something
  const mixed = !!plan && job.scope !== "profile" && plan.allOn > 0 && plan.allOff > 0;
  const onlyChoices: Array<{ value: PackOnly; label: string; title: string }> = !plan ? [] : [
    { value: "", label: t("All ({n})", { n: plan.allOn + plan.allOff }), title: t("Every mod, on or off") },
    { value: "on", label: t("On ({n})", { n: plan.allOn }), title: tn(plan.allOn, "Only the {n} mod that is turned on", "Only the {n} mods that are turned on") },
    { value: "off", label: t("Off ({n})", { n: plan.allOff }), title: tn(plan.allOff, "Only the {n} mod that is turned off", "Only the {n} mods that are turned off") },
  ];
  const canSkipProfiles = !!plan && !open && (job.scope === "game" || job.scope === "all") && plan.allProfiles > 0;
  // the plan is asked again after each pick; the rows stay the same ones while the mods are
  const kept = useRef<PlanMod[]>([]);
  if (plan && (plan.list.length !== kept.current.length || plan.list.some((m, i) => m.id !== kept.current[i]!.id))) kept.current = plan.list;
  const list = kept.current;
  const rows = useMemo(() => list.map((m): PackMod => ({
    key: m.id, game: m.game, name: m.name, character: m.character, usable: true, size: m.size, gbModId: m.gbModId,
    src: adult({ id: m.gbModId, name: m.name, nsfw: m.nsfw, own: m.id }) === "show" ? fileUrl(m.preview) ?? null : null,
    tags: <>
      {m.gbModId === null && <Badge tone={files === "links" && !open ? "warn" : "muted"} title={open ? undefined : files === "links" ? t("Goes in by name only. Pick Links + files to send the files too") : t("No GameBanana link, so the files go in")}>{t("No link")}</Badge>}
      {!m.enabled && job.scope !== "profile" && <Badge tone="muted">{t("Off")}</Badge>}
    </>,
  })), [list, adult, files, open, job.scope]);
  const picked = useMemo(() => new Set(list.filter((m) => !leave.has(m.id)).map((m) => m.id)), [list, leave]);

  return (
    <Dialog title={heading} icon="share" onClose={onClose} className="pack-dialog pack-export"
      locked={busy ? (shape === "folder" ? t("Saving the folder") : t("Saving the file")) : undefined}
      footer={<>
        {plan && plan.linked > 0 && (
          <Button variant="ghost" icon="copy" disabled={busy} onClick={copyLinks} title={t("Copy the GameBanana links as text, to paste in a chat")}>{t("Copy links")}</Button>
        )}
        {!open && (
          <Button variant="ghost" icon="link" disabled={busy || !plan?.mods} onClick={() => void copyShareCode({ ...which, includeVars: vars, skipNotes: !withNotes, title: title.trim() || null })}
            title={t("A line of text with links and your settings, to paste in a chat")}>{t("Copy share code")}</Button>
        )}
        <span className="grow" />
        <Button variant="ghost" onClick={busy ? stop : onClose} disabled={stopping}>{t("Cancel")}</Button>
        <Button variant="primary" icon={shape === "folder" ? "folder" : "export"} busy={busy} disabled={!plan?.mods || !title.trim() || (open && !ready?.mods)} onClick={() => void save()}
          title={plan && !plan.mods ? t("Pick at least one mod first") : plan && !title.trim() ? t("Give the pack a name first") : undefined}>{shape === "folder" ? t("Pick a place...") : t("Save as...")}</Button>
      </>}>
      {!plan ? (
        <div className="pack-body stack" aria-busy="true"><Skeleton h="1.2rem" w="60%" /><Skeleton h="2.4rem" /><Skeleton h="2.4rem" /></div>
      ) : (
        <div className="pack-body stack">
          {plan.games.length === 1 && (
            <div className="pack-files">
              <span className="field-l">{t("Share as")}</span>
              <Segmented<PackShape> label={t("Share as")} value={shape} onChange={setShape} options={shapes} disabled={busy} />
            </div>
          )}
          <p className="pack-what">{shape === "zip" ? t("{what}, in one ZIP. Works without gachamod, in other mod managers too.", { what })
            : shape === "folder" ? t("{what}, in one folder. Works without gachamod, in other mod managers too.", { what })
            : t("{what}, in one .gmod file. The other PC needs gachamod to open it.", { what })}</p>
          {open && plan.mods > 0 && (!ready ? <Skeleton h="1.2rem" w="30%" />
            : <p className={`hint pack-size${tooBig ? " pack-big" : ""}`}>{tooBig ? t("{note} Over 20 MB, so it may not fit in a Discord message.", { note: openNote }) : openNote}</p>)}
          <TextField label={t("Title")} value={title} onChange={(v) => { titled.current = true; setTitle(v); }} placeholder={t("Ellen skins")} disabled={busy} />
          {(mixed || plan.list.length > 1) && (
            <div className="pack-files">
              <span className="field-l">{t("Which mods")}</span>
              <div className="pack-which row">
                {mixed && <Segmented<PackOnly> label={t("Which mods")} value={only} onChange={setOnly} options={onlyChoices} disabled={busy} />}
                {plan.list.length > 1 && (
                  <Button size="sm" variant="ghost" icon="list" iconRight={choosing ? "up" : "down"} aria-expanded={choosing} disabled={busy} onClick={() => setChoosing(!choosing)}
                    title={t("Leave mods out one by one, and see which have no GameBanana link")}>{t("Choose mods")}</Button>
                )}
              </div>
              {choosing && !busy && plan.list.length > 1 && (
                <PackPick label={t("Mods to share")} mods={rows} filters={SHARE_FILTERS} picked={picked} disabled={busy}
                  onPick={(next) => setLeave((was) => new Set([...[...was].filter((id) => !list.some((m) => m.id === id)), ...list.filter((m) => !next.has(m.id)).map((m) => m.id)]))} />
              )}
            </div>
          )}
          {canSkipProfiles && (
            <Toggle checked={withProfiles} onChange={setWithProfiles} disabled={busy} label={t("Include profiles")}
              title={t("Your profiles, each with only the mods in this file. Opening the file makes them on the other PC")} />
          )}
          {open && plan.mods > 0 && <PackFolders plan={folders?.plan ?? null} to={to} onTo={setTo} stale={!ready} disabled={busy} />}
          {open && plan.mods > 0 && <p className="hint pack-size">{t("A text file inside names each mod's author and page. Ask the authors before you put their files online.")}</p>}
          {!open && <div className="pack-files">
            <span className="field-l">{t("What goes in the file")}</span>
            {choices.length > 1 && <Segmented<PackFiles> label={t("What goes in the file")} value={files} onChange={setFiles} options={choices} />}
            <p className={`hint${big ? " pack-big" : ""}`}>
              {big ? t("{note} Over 20 MB, so it may not fit in a Discord message.", { note }) : note}
            </p>
          </div>}
          {!open && <Toggle checked={vars} onChange={setVars} disabled={busy} label={t("Include options and key changes")}
            title={t("The jacket, colour, and other picks made with each mod's toggles, and keys you rebound or turned off.")} />}
          {!open && plan.noted > 0 && (
            <Toggle checked={withNotes} onChange={setWithNotes} disabled={busy} label={t("Include your notes, tags and favourites")}
              title={t("What you wrote about these mods and how you sorted them. Whoever opens the file can read it")} />
          )}
          {busy && <div ref={intoView}><Progress value={progress} label={t("Saving")} /></div>}
        </div>
      )}
    </Dialog>
  );
}

// ── import ──

type OnExisting = "skip" | "replace" | "keep_both";
type ImportMod = PackMod & { m: PackPreviewMod };
const of = (m: PackMod) => (m as ImportMod).m;
const IMPORT_FILTERS: PackFilter[] = [
  { id: "new", label: t("New for you"), has: (m) => m.usable && !of(m).existing },
  { id: "here", label: t("Already here"), has: (m) => !!of(m).existing },
  { id: "on", label: t("On at the sender"), has: (m) => of(m).enabled },
  { id: "unlinked", label: t("No link"), has: (m) => m.gbModId === null },
];

const openOnceReady = (game: GameId, path: string) => ask({ game, place: "open", then: () => emitApp({ type: "open-pack", path }) });

function PackImport({ path, onClose }: { path: string; onClose: () => void }) {
  const games = useGames();
  const adult = useAdult();
  const live = useMounted();
  const close = useRef(onClose);
  close.current = onClose;
  const [pack, setPack] = useState<PackPreview | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  const [onExisting, setOnExisting] = useState<OnExisting>("skip");
  const [into, setInto] = useState<PackInto>({ kind: "new", id: null, name: "" });
  /** The profiles here, of the games the file has mods for. */
  const [mine, setMine] = useState<Profile[]>([]);
  const [goesOff, setGoesOff] = useState<GoesOff | null>(null);
  // null until the player says: where nothing is on, switching takes nothing away
  const [switchNow, setSwitchNow] = useState<boolean | null>(null);
  const [thumbs, setThumbs] = useState<Map<number, string>>(new Map());
  /** What GameBanana says the downloads take, by file. */
  const [sizes, setSizes] = useState<ReadonlyMap<number, number>>(new Map());
  const [busy, setBusy] = useState(false);
  const progress = usePackProgress(busy);
  const { stop, stopping } = useStop(busy);

  useEffect(() => {
    packs.inspect(path).then((p) => {
      if (!live.current) return;
      setPack(p);
      const ready = new Set(p.games.filter((g) => g.ready).map((g) => g.game));
      setChosen(new Set(p.mods.filter((m) => ready.has(m.game) && m.how !== "missing").map((m) => String(m.index))));
      const theirs = p.profiles.filter((x) => ready.has(x.game));
      setInto({ kind: theirs.length ? "file" : "new", id: null, name: (theirs.find((x) => x.active) ?? theirs[0])?.name ?? (p.title || t("Import mods")) });
      Promise.all([...ready].map((g) => loadProfiles(g))).then((l) => { if (live.current) setMine(l.flat()); }).catch((e) => { toast(errorText(e), true); });
    }).catch((e) => {
      if (live.current) close.current();
      // a file for a game that isn't set up: the sheet sets it up, then the file opens again
      const g = errorKind(e) === "not_set_up" && allGames().find((x) => errorEnglish(e).includes(` for ${x.name}, which`));
      if (g) openOnceReady(g.id, path); else toast(errorText(e), true);
    });
  }, [path, live]);

  useEffect(() => {
    const ids = pack?.mods.filter((m) => m.how === "download" && m.gbModId).map((m) => m.gbModId!) ?? [];
    if (!ids.length) return;
    const ac = new AbortController();
    downloadSizes(ids, ac.signal).then((found) => { if (live.current) setSizes(found); }).catch(() => {});
    return () => ac.abort();
  }, [pack, live]);

  // pictures for mods that only came as a link
  useEffect(() => {
    if (!pack) return;
    const ids = pack.mods.filter((m) => !m.preview && m.gbModId).map((m) => m.gbModId!);
    if (!ids.length) return;
    const ac = new AbortController();
    modThumbs(ids, ac.signal).then((found) => { if (live.current) setThumbs(found); }).catch(() => {});
    return () => ac.abort();
  }, [pack, live]);

  const ready = useMemo(() => new Set(pack?.games.filter((g) => g.ready).map((g) => g.game) ?? []), [pack]);
  const rows = useMemo(() => (pack?.mods ?? []).map((m): ImportMod => ({
    m, key: String(m.index), game: m.game, name: m.name, character: m.character, usable: ready.has(m.game) && m.how !== "missing", size: m.how === "download" ? sizes.get(m.fileId ?? 0) ?? 0 : m.size, gbModId: m.gbModId,
    // somebody else's mods: nothing is known about them yet, so their pictures hide like those of an own unrated mod
    src: adult({ id: m.gbModId, name: m.name, nsfw: false, own: "" }) === "show" ? fileUrl(m.preview) ?? (m.gbModId ? thumbs.get(m.gbModId) : null) ?? null : null,
    tags: <>
      {m.how === "download" && <Badge tone="info" icon="downloads" title={t("Comes from GameBanana, then gets the sender's settings")}>{t("Download")}</Badge>}
      {m.how === "missing" && <Badge tone="warn" title={t("The file only names this mod. It has no GameBanana link and the files aren't inside")}>{t("No link")}</Badge>}
      {!m.enabled && <Badge tone="muted" title={t("Turned off in the sender's library")}>{t("Off")}</Badge>}
      {m.existing && <Badge tone="ok" title={t("The same mod is already in your library")}>{t("In library")}</Badge>}
    </>,
  })), [pack, ready, adult, thumbs, sizes]);
  const usable = rows.filter((m) => m.usable);
  const picked = usable.filter((m) => chosen.has(m.key)).map((m) => m.m);
  const existing = picked.filter((m) => m.existing).length;
  // in the whole file, so the window doesn't move while mods are picked
  const here = usable.filter((m) => m.m.existing).length;
  // what the button counts: Skip leaves out the mods already here
  const toImport = picked.length - (onExisting === "skip" ? existing : 0);
  const fetched = picked.filter((m) => m.how === "download" && (!m.existing || onExisting !== "skip"));
  const several = (pack?.games.length ?? 0) > 1;
  const nameOnly = pack?.mods.filter((m) => ready.has(m.game) && m.how === "missing" && !m.existing).length ?? 0;
  const own = pack?.profiles.filter((p) => ready.has(p.game)) ?? [];
  const active = own.find((p) => p.active) ?? own[0];
  const target = into.kind === "profile" ? mine.find((p) => p.id === into.id) : undefined;
  // the profile the mods end up in, by name; none when it is the one in use
  const intoName = into.kind === "file" ? active?.name : into.kind === "new" ? into.name.trim() || t("New profile") : target?.active ? undefined : target?.name;
  const ownOn = games.filter((g) => (target ? g.id === target.game : ready.has(g.id))).reduce((n, g) => n + g.enabledCount, 0);
  const switching = !!intoName && (switchNow ?? ownOn === 0);
  // with nothing to pick, the file's profiles can still come in
  const nothing = usable.length ? !toImport && (into.kind === "none" || !picked.length) : into.kind !== "file";
  // every mod of the file is asked for as "all" (an empty list)
  const only = picked.length === usable.length ? [] : picked.map((m) => m.index);
  const opts: ImportOptions = { only, onExisting, into: { ...into, name: into.name.trim() }, switch: switching };

  // what goes off in a profile that is here, said before the import
  const ask = target && picked.length ? JSON.stringify({ ...opts, switch: false }) : null;
  useEffect(() => {
    if (!ask) { setGoesOff(null); return; }
    let stale = false;
    const timer = window.setTimeout(() => {
      background(() => packs.goesOff(path, JSON.parse(ask) as ImportOptions)).then((r) => { if (!stale && live.current) setGoesOff(r); }).catch(() => { if (!stale && live.current) setGoesOff(null); });
    }, 120);
    return () => { stale = true; clearTimeout(timer); };
  }, [ask, path, live]);

  const run = async () => {
    if (!pack) return;
    setBusy(true);
    try {
      const r = await packs.import(path, opts);
      const refresh = () => { for (const g of ready) { emitApp({ type: "library-refresh", game: g }); profilesChanged(g); } };
      refresh();
      const parts = [
        r.stopped ? t("Stopped.") : "",
        r.added.length ? tn(r.added.length, "Added {n} mod.", "Added {n} mods.") : "",
        r.queued ? tn(r.queued, "Queued {n} download.", "Queued {n} downloads.") : "",
        r.replaced.length ? tn(r.replaced.length, "Replaced {n} mod.", "Replaced {n} mods.") : "",
        r.skipped ? tn(r.skipped, "Skipped {n} mod you already have.", "Skipped {n} mods you already have.") : "",
        r.profiles.length > 1 ? tn(r.profiles.length, "Made {n} profile.", "Made {n} profiles.") : "",
        r.turnedOff.length ? tn(r.turnedOff.length, "Turned off {n} mod for the same characters.", "Turned off {n} mods for the same characters.") : "",
        r.profileId !== null ? t("Switched to the profile.") : "",
      ].filter(Boolean);
      const text = parts.length ? parts.join(sentenceGap) : t("Nothing was imported.");
      // nothing went on by itself: the next step is one click away
      const home = target?.game ?? (into.kind === "file" ? active?.game : picked[0]?.game) ?? pack.game;
      const next = r.offer !== null && intoName
        ? { label: t("Switch to {name}", { name: intoName }), run: () => loadProfiles(home).then((l) => { const p = l.find((x) => x.id === r.offer); if (p) void switchTo(home, p, l); }).catch((e) => { toast(errorText(e), true); }) }
        : r.on.length && r.profileId === null && !several
          ? { label: tn(r.on.length, "Turn on {n} mod", "Turn on {n} mods"), run: () => library.list(pack.game).then((l) => { void setOn(pack.game, l.filter((m) => r.on.includes(m.id)), true, l); }).catch((e) => { toast(errorText(e), true); }) }
          : undefined;
      const brought = r.added.length + r.replaced.length + r.queued;
      if (brought || r.profiles.length || r.turnedOff.length || r.profileId !== null) {
        let back = r.undo;
        const e = record({
          label: brought ? tn(brought, "Imported {n} mod", "Imported {n} mods") : t("Imported a profile"),
          undo: async () => { const notes = await packs.undo(back); refresh(); if (notes.length) toast(notesText(notes), true); },
          redo: async () => { back = (await packs.import(path, opts)).undo; refresh(); },
        }, true);
        toastUndo(e, text, next ?? (r.queued ? showDownloads() : undefined));
      } else toast(text, false, next);
      if (r.notes.length) toast(notesText(r.notes), true);
      if (r.missing.length) {
        toast(tn(r.missing.length, "{n} mod wasn't in the file, only the name. Ask the sender for it.", "{n} mods weren't in the file, only their names. Ask the sender for those."));
      }
      if (live.current) onClose();
    } catch (e) {
      toast(errorText(e), true);
      if (live.current) setBusy(false);
    }
  };

  const summary = (() => {
    if (!pack) return "";
    const where = several ? tn(pack.games.length, "{n} game", "{n} games") : (gameName(games.find((g) => g.id === pack.game)) || pack.game);
    const mods = tn(pack.mods.length, "{n} mod", "{n} mods");
    const what = pack.profiles.length ? t("{mods} and {profiles}", { mods, profiles: tn(pack.profiles.length, "{n} profile", "{n} profiles") }) : mods;
    return pack.createdAt ? t("{what} for {where}, made {when}.", { what, where, when: timeAgo(pack.createdAt) }) : t("{what} for {where}.", { what, where });
  })();
  // what changes on this PC, before the button is pressed
  const elsewhere = target ? picked.filter((m) => m.game !== target.game).length : 0;
  const off = goesOff?.mods.length ?? 0;
  const says = [
    target && off > 0 && (target.active || switching
      ? (goesOff!.upTo ? tn(off, "Turns off up to {n} mod you have on for the same characters.", "Turns off up to {n} mods you have on for the same characters.")
        : tn(off, "Turns off {n} mod you have on for the same characters.", "Turns off {n} mods you have on for the same characters."))
      : (goesOff!.upTo ? tn(off, "Up to {n} mod for the same characters goes off in {name}.", "Up to {n} mods for the same characters go off in {name}.", { name: target.name })
        : tn(off, "{n} mod for the same characters goes off in {name}.", "{n} mods for the same characters go off in {name}.", { name: target.name }))),
    elsewhere > 0 && tn(elsewhere, "{n} mod for another game comes in turned off.", "{n} mods for other games come in turned off."),
    switching ? ownOn > 0 && t("Your own mods go off, and come back when you switch to your profile again.")
      : !toImport ? "" : target?.active ? t("The ones the sender had on turn on as soon as they're here.")
      : intoName ? t("The mods stay off until you switch to {name}. What is on now stays on.", { name: intoName })
      : t("The mods come in turned off. What is on now stays on."),
  ].filter(Boolean).join(sentenceGap);
  const fetchSize = downloadTotal(fetched, sizes);
  const howNote = !fetched.length ? "" : fetchSize
    ? tn(fetched.length, "{n} mod will download from GameBanana (about {size}).", "{n} mods will download from GameBanana (about {size}).", { size: formatBytes(fetchSize) })
    : tn(fetched.length, "{n} mod will download from GameBanana.", "{n} mods will download from GameBanana.");

  return (
    <Dialog title={pack ? pack.title || t("Import mods") : t("Opening the file")} icon="import" size="lg" onClose={onClose} className="pack-dialog pack-import"
      locked={busy ? t("Importing") : undefined}
      footer={<>
        <Button variant="ghost" onClick={busy ? stop : onClose} disabled={stopping}>{t("Cancel")}</Button>
        <Button variant="primary" icon="import" busy={busy} disabled={!pack || nothing} onClick={() => void run()}
          title={!nothing ? undefined : picked.length ? t("You already have every mod picked. Pick Replace or Keep both to import them anyway") : usable.length ? t("Pick at least one mod first") : undefined}>
          {toImport ? tn(toImport, "Import {n} mod", "Import {n} mods") : t("Import")}
        </Button>
      </>}>
      {!pack ? (
        <div className="pack-body stack" aria-busy="true"><Skeleton h="1.2rem" w="50%" /><Skeleton h="3.5rem" /><Skeleton h="3.5rem" /></div>
      ) : (
        <div className="pack-body stack">
          <p className="pack-what">{summary}</p>
          {pack.games.filter((g) => !g.ready).map((g) => {
            const why = g.note ? tb(g.note) : t("{game} isn't set up here.", { game: gameName(g) });
            const place = g.note?.includes("isn't set up yet") ? { label: t("Set up {game}", { game: gameName(g) }), run: () => openOnceReady(g.game, path) } : placeFor(why);
            return (
              <p key={g.game} className="hint pack-skip"><Icon name="warn" /> <span className="grow">{why} {tn(g.mods, "{n} mod stays out.", "{n} mods stay out.")}</span>
                {place && <Button size="sm" variant="ghost" disabled={busy} onClick={() => { onClose(); void place.run(); }}>{place.label}</Button>}</p>
            );
          })}
          <PackPick label={t("Mods in the file")} mods={rows} filters={IMPORT_FILTERS} picked={chosen} onPick={setChosen} disabled={busy} />
          {nameOnly > 0 && (
            <p className="hint pack-skip"><Icon name="warn" /> <span className="grow">{tn(nameOnly, "{n} mod is in the file by name only, so it can't come in. Ask the sender for the files.", "{n} mods are in the file by name only, so they can't come in. Ask the sender for the files.")}</span></p>
          )}
          <div className="pack-sets">
            <PutInto into={into} onChange={setInto} own={own} mine={mine} disabled={busy} />
            {here > 0 && (
              <div className="pack-set">
                <span className="field-l">{tn(here, "{n} mod you already have", "{n} mods you already have")}</span>
                <Segmented<OnExisting> label={t("Mods you already have")} value={onExisting} onChange={setOnExisting} disabled={busy} options={[
                  { value: "skip", label: t("Skip"), title: t("Keep your copy and leave the file's out") },
                  { value: "replace", label: t("Replace"), title: t("Use the file's copy, or download it again. Yours goes to the trash") },
                  { value: "keep_both", label: t("Keep both"), title: t("Add the file's copy next to yours") },
                ]} />
              </div>
            )}
          </div>
          {intoName && <Toggle checked={switching} onChange={setSwitchNow} disabled={busy} label={t("Switch to \"{name}\" now", { name: intoName })} />}
          {busy && <Progress value={progress} label={t("Importing")} />}
          {!busy && <div className="pack-says"><p className="hint">{says}</p><p className="hint">{howNote}</p></div>}
        </div>
      )}
    </Dialog>
  );
}
