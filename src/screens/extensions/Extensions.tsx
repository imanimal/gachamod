// Extensions (view "extensions"): themes and extensions from the repos, and the ones installed. One click installs,
// updates, turns off or removes, each with Undo. A package's card says plainly what it can reach and which other
// apps it works with. `route.ext` shows an extension's own page. Reached from Settings, Custom themes and search.
// Owner: EXTENSIONS area (docs/extensions.md).
import { useEffect, useMemo, useState } from "react";
import { fileUrl, shell, type ExtPermissions, type InstalledExt } from "../../lib/api";
import { DEFAULT_EXT_SOURCE } from "../../lib/api/extensions";
import { askAi } from "../../lib/ai";
import { permsOf } from "../../lib/extensionPerms";
import { allowPermission, extName, installFromDisk, installListed, linkFolder, listedPackages, loadRepos, reloadExtensions, reloadPages, removeExtension,
  setExtensionEnabled, sharePackage, updateFor, updatePackages, useExtJobs, useExtensions, useExtensionsError, useRepos, type ExtJobs, type Listed } from "../../lib/extensions";
import { go, patchRoute, useGame, useGames, useRoute } from "../../lib/store";
import { menuHandler, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Badge, Button, Empty, IconButton, PageHeader, SearchField, Segmented, Skeleton, Tabs, Waiting, Toggle, formatBytes, timeAgo } from "../../ui/kit";
import { permIcon } from "./AskExtension";
import { ExtensionFrame, NeedsNote } from "./ExtensionFrame";
import { extIcon } from "./extIcon";
import { forgetOpened, openedFor } from "./menus";
import { lang, sentenceGap, stops, t, tb, tn } from "../../lib/i18n";
import { gameShort } from "../../lib/games";
import { onlineExtensionsPref } from "../../lib/prefs";
import "./extensions.css";

export const DOCS_URL = "https://github.com/imanimal/gachamod-extensions/blob/main/docs/extensions.md";

export { extIcon };

/** The AI helper's window for a new extension. With AI off it only copies the instructions and takes the answer. */
export const makeOne = () => askAi({ kind: "extension" });

type Kind = "all" | "theme" | "extension";

export function Extensions() {
  const route = useRoute();
  return route.ext ? <ExtensionPage id={route.ext} /> : <Catalog />;
}

function Catalog() {
  const route = useRoute();
  const tab = route.tab === "installed" ? "installed" : "available";
  const kind: Kind = route.section === "themes" ? "theme" : route.section === "extensions" ? "extension" : "all";
  const [q, setQ] = useState("");
  const list = useExtensions();
  const listError = useExtensionsError();
  const { repos, loading, error: repoError } = useRepos();
  const auto = onlineExtensionsPref.use();
  const listed = useMemo(() => listedPackages(repos), [repos]);
  const updates = (list ?? []).flatMap((e) => updateFor(e, listed) ?? []);
  const jobs = useExtJobs();
  // Update all's fill: the ones done of the ones it started with (still waiting or updating don't count)
  const [allOf, setAllOf] = useState(0);
  const allDone = jobs.all && allOf ? Math.max(0, allOf - jobs.queued.size - jobs.now.size) / allOf : null;

  const match = (name: string, author: string, desc: string, k: string) =>
    (kind === "all" || k === kind) && (!q.trim() || `${name} ${author} ${desc}`.toLowerCase().includes(q.trim().toLowerCase()));
  const shownListed = listed.filter((p) => match(p.name, p.author, p.description, p.kind));
  const shownInstalled = (list ?? []).filter((e) => match(extName(e), e.manifest?.author ?? "", e.manifest?.description ?? "", e.kind));

  const more = (el: Element) => openMenu(el, [
    { label: t("Install a package folder"), icon: "folder", title: t("Copies a folder that has extension.json in it"), disabled: jobs.fromFile, onClick: () => void installFromDisk(true) },
    "-",
    { header: t("Making one") },
    { label: t("Make one with a chatbot"), icon: "wand", title: t("Say what it should do. The chatbot writes it and gachamod checks it"), onClick: makeOne },
    { label: t("Link a folder"), icon: "link", title: t("Uses the folder where it is, so your edits show when you open the page again"), onClick: () => void linkFolder() },
    { label: t("Share a package"), icon: "upload", title: t("Zips a package folder and opens the page where you send it in"), disabled: jobs.zipping, onClick: () => void sharePackage(repos) },
    { label: t("How to make one"), icon: "help", onClick: () => void shell.openUrl(DOCS_URL) },
    "-",
    { label: t("Extension lists"), icon: "settings", title: t("Add other repos in Settings"), onClick: () => go({ view: "settings", section: "set-ext-sources" }) },
  ]);

  const errors = (repos ?? []).filter((r) => r.error);
  const failed = errors.length > 0 || !!repoError;
  return (
    <div className="page extensions">
      <PageHeader title={t("Extensions")} icon="puzzle"
        actions={<>
          <IconButton icon="refresh" label={t("Check the lists again")} onClick={() => void loadRepos(true)} disabled={loading} />
          <Button icon="import" busy={jobs.fromFile} onClick={() => void installFromDisk(false)}
            title={jobs.fromFile ? t("Installing the package") : t("Install a package .zip someone sent you")}>{jobs.fromFile ? t("Installing") : t("Install from file")}</Button>
          <Button icon="wand" onClick={makeOne} title={t("Say what it should do. The chatbot writes it and gachamod checks it")}>{t("Make one")}</Button>
          <IconButton icon="help" label={t("How to make one")} onClick={() => void shell.openUrl(DOCS_URL)} />
          <IconButton icon="more" label={t("More: install a folder, make and share a package")} onClick={(e) => more(e.currentTarget)} />
        </>}>
        <div className="ext-bar">
          <Tabs value={tab} onChange={(v) => patchRoute({ tab: v === "installed" ? "installed" : undefined })}
            tabs={[{ value: "available", label: t("Available"), icon: "browse", count: listed.length || undefined },
              { value: "installed", label: updates.length ? <>{t("Installed")} <Badge tone="info" icon="update">{updates.length}</Badge></> : t("Installed"), icon: "check",
                count: list?.length || undefined, title: updates.length ? tn(updates.length, "{n} has an update", "{n} have an update") : undefined }]} />
          <Segmented size="sm" label={t("Show")} value={kind} onChange={(v) => patchRoute({ section: v === "theme" ? "themes" : v === "extension" ? "extensions" : undefined })}
            options={[{ value: "all", label: t("All") }, { value: "theme", label: t("Themes") }, { value: "extension", label: t("Extensions") }]} />
          <SearchField value={q} onChange={setQ} placeholder={t("Search extensions")} className="ext-search" />
          {tab === "installed" && (updates.length > 1 || jobs.all) && (
            // one Undo step and one toast for the lot
            <Button variant="primary" size="sm" icon="update" busy={jobs.all} progress={allDone} onClick={() => { setAllOf(updates.length); void updatePackages(updates); }}
              title={jobs.all ? t("Updating them one at a time. One Undo puts them all back") : t("One Undo puts them all back")}>
              {jobs.all ? t("Updating") : t("Update all ({n})", { n: updates.length })}</Button>
          )}
        </div>
      </PageHeader>

      {tab === "available" ? (
        <>
          {errors.map((r) => (
            <p key={r.source} className="hint ext-err" title={r.source}>
              {r.name ? `${r.name}: ` : ""}{stops([r.error ? tb(r.error) : ""], true)}{r.fetchedAt ? sentenceGap + t("Showing the list from {when}.", { when: timeAgo(r.fetchedAt) }) : ""}
            </p>
          ))}
          {repoError && <p className="hint ext-err">{repoError}</p>}
          {!repos && (loading || (auto && !repoError)) ? (
            <Waiting what={t("Reading extension lists")}>
              <div className="ext-grid">{[0, 1, 2].map((i) => <Skeleton key={i} h="9.5rem" />)}</div>
            </Waiting>
          )
            : !repos && !auto && !repoError ? (
              <Empty icon="puzzle" title={t("Checking extension lists is off")}
                actions={<>
                  <Button variant="primary" icon="refresh" onClick={() => void loadRepos(true)}>{t("Check the lists")}</Button>
                  <Button variant="ghost" icon="settings" onClick={() => go({ view: "settings", section: "set-ext-auto" })} title={t("Opens the switch in Settings, Extensions")}>{t("Open settings")}</Button>
                </>} />
            )
            : shownListed.length ? (
              <div className="ext-grid">
                {shownListed.map((p) => <ListedCard key={`${p.source}:${p.id}`} p={p} have={list?.find((e) => e.id === p.id) ?? null} />)}
              </div>
            ) : (
              <Empty icon="puzzle" title={q || kind !== "all" ? t("Nothing matches") : failed ? t("Couldn't load the extension list") : t("Nothing listed yet")}
                actions={failed ? <Button icon="refresh" busy={loading} onClick={() => void loadRepos(true)}>{t("Try again")}</Button> : undefined} />
            )}
        </>
      ) : list === null ? (listError ? <ListError error={listError} /> : <Waiting className="ext-wait" what={t("Reading your extensions")} />)
        : shownInstalled.length ? (
          <div className="ext-grid">{shownInstalled.map((e) => <InstalledCard key={e.id} e={e} update={updateFor(e, listed)} />)}</div>
        ) : (
          <Empty icon="puzzle" title={list.length ? t("Nothing matches") : t("No extensions yet")}
            actions={!list.length ? <Button variant="primary" icon="browse" onClick={() => patchRoute({ tab: undefined })}>{t("See what's available")}</Button> : undefined} />
        )}
    </div>
  );
}

/** The installed list couldn't be read: why, and Try again. */
function ListError({ error }: { error: string }) {
  return (
    <Empty icon="puzzle" title={t("Couldn't read your extensions")}
      actions={<Button icon="refresh" onClick={() => void reloadExtensions()} title={t("Read the installed extensions again")}>{t("Try again")}</Button>}>
      {error}
    </Empty>
  );
}

// ── cards ──

/** What a package can reach and change, in plain words. The ones that change something stand out; `taken`: the ones the
 *  player took away. */
function Perms({ p, kind, taken = [] }: { p: ExtPermissions; kind: string; taken?: string[] }) {
  const list = permsOf(p);
  if (!list.length) return kind === "theme" ? null : <p className="ext-perm-none">{t("Needs no permissions")}</p>;
  return (
    <ul className="ext-perms" aria-label={t("Permissions")}>
      {list.map((x) => {
        const off = taken.includes(x.key);
        return (
          <li key={x.key} className={off ? "is-taken" : x.changes ? "changes" : undefined} title={off ? t("You took this away. The menu gives it back") : undefined}>
            <Icon name={off ? "block" : permIcon(x.key)} size={14} /><span>{x.text}</span>
          </li>
        );
      })}
    </ul>
  );
}

function Games({ ids }: { ids: string[] }) {
  const games = useGames();
  if (!ids.length) return null;
  return <span className="ext-games" title={t("Only shows for these games")}>{ids.map((g) => { const x = games.find((y) => y.id === g); return x ? gameShort(x) : g; }).join(", ")}</span>;
}

function ExtIcon({ src, kind }: { src: string | null | undefined; kind: string }) {
  const [bad, setBad] = useState(false);
  return (
    <div className="ext-ic" aria-hidden="true">
      {src && !bad ? <img src={src} alt="" onError={() => setBad(true)} /> : <Icon name={kind === "theme" ? "palette" : "puzzle"} />}
    </div>
  );
}

/** Which list a package came from, when it isn't gachamod's own: the list's web address, since a list names itself
 *  and its authors however it likes. */
function FromList({ source }: { source: string | null | undefined }) {
  if (!source || source === DEFAULT_EXT_SOURCE) return null;
  let site = source;
  try { site = new URL(source).host; } catch { /* the whole address then */ }
  return <span title={t("From a list you added: {url}", { url: source })}>{t("From {site}", { site })}</span>;
}

/** An Update button's words while it runs: updating now, or waiting its turn in Update all. */
const updating = (jobs: ExtJobs, id: string, version: string) => (jobs.queued.has(id)
  ? { label: t("Queued"), title: t("Waits for the updates before it") }
  : { label: t("Updating"), title: t("Updating to {version}", { version }) });

function ListedCard({ p, have }: { p: Listed; have: InstalledExt | null }) {
  const jobs = useExtJobs();
  const busy = jobs.now.has(p.id) || jobs.queued.has(p.id);
  const run = () => void installListed(p);
  const newer = have?.manifest && updateFor(have, [p]);
  const doing = updating(jobs, p.id, p.version);
  const menu = (): MenuEntry[] => [
    !have && { label: t("Install"), icon: "install", disabled: busy, onClick: () => void run() },
    !!newer && { label: t("Update to {version}", { version: p.version }), icon: "update", disabled: busy, onClick: () => void run() },
    !!have && { label: t("View under Installed"), icon: "check", onClick: () => patchRoute({ tab: "installed" }) },
    !!p.homepage && { label: t("Homepage"), icon: "external", onClick: () => void shell.openUrl(p.homepage!) },
  ];
  return (
    <article className="ext-card" onContextMenu={menuHandler(menu)}>
      <ExtIcon src={p.icon} kind={p.kind} />
      <div className="ext-main">
        <div className="ext-head">
          <div className="ext-top">
            <h3>{p.name}</h3>
            <span className="ext-ver">{p.version}</span>
            <Badge tone={p.kind === "theme" ? "info" : "muted"}>{p.kind === "theme" ? t("Theme") : t("Extension")}</Badge>
          </div>
          <div className="ext-act">
            {!have ? <Button variant="primary" icon="install" busy={busy} onClick={run}
              title={busy ? t("Installing {name}", { name: p.name }) : t("{size}. You can undo it", { size: formatBytes(p.size) })}>{busy ? t("Installing") : t("Install")}</Button>
              : newer ? <Button variant="primary" icon="update" busy={busy} onClick={run}
                title={busy ? doing.title : t("From {old} to {new}", { old: have.manifest!.version, new: p.version })}>{busy ? doing.label : t("Update")}</Button>
              : <Badge tone="ok" icon="check" onClick={() => patchRoute({ tab: "installed" })} title={t("Installed. Click to see it under Installed")}>{t("Installed")}</Badge>}
            {p.homepage && <IconButton icon="external" label={t("Open the homepage")} onClick={() => void shell.openUrl(p.homepage!)} size="sm" />}
          </div>
        </div>
        <p className="ext-by">{t("By {author}", { author: p.author })}<FromList source={p.source} /><Games ids={p.games} />{p.updated ? <span title={new Date(p.updated * 1000).toLocaleString(lang)}>{t("Updated {when}", { when: timeAgo(p.updated) })}</span> : null}</p>
        {p.description && <p className="ext-desc">{p.description}</p>}
        <Perms p={p.permissions} kind={p.kind} />
        {p.needs.map((n) => (
          <p key={n.name} className="ext-needs-line">
            <Icon name="link" size={14} />
            <span>{n.required ? t("Works with {app}, which you install yourself.", { app: n.name }) : t("Works with {app} (optional).", { app: n.name })}{" "}
              {n.url && <button type="button" className="ext-link" onClick={() => void shell.openUrl(n.url!)} title={n.url}>{t("Get {app}", { app: n.name })}</button>}</span>
          </p>
        ))}
      </div>
    </article>
  );
}

/** Each permission with a check mark: unchecking one takes it away from the extension by itself. */
function permissionsItem(e: InstalledExt): MenuEntry {
  const list = e.manifest ? permsOf(e.manifest.permissions).filter((p) => !e.pending.includes(p.key)) : [];
  return list.length > 0 && {
    label: t("Permissions"), icon: "shield",
    items: list.map((p) => {
      const has = !e.taken.includes(p.key);
      return { label: p.text, checked: has, title: has ? t("Click to take it away") : t("Click to give it back"), onClick: () => void allowPermission(e, p, !has) };
    }),
  };
}

function InstalledCard({ e, update }: { e: InstalledExt; update: Listed | null }) {
  const jobs = useExtJobs();
  const busy = jobs.now.has(e.id) || jobs.queued.has(e.id);
  const m = e.manifest;
  const name = extName(e);
  const run = () => { if (update) void installListed(update); };
  const menu: MenuEntry[] = [
    !!update && { label: t("Update to {version}", { version: update.version }), icon: "update", disabled: busy, onClick: () => void run() },
    !!m && { label: e.enabled ? t("Turn off {name}", { name }) : t("Turn on {name}", { name }), icon: "power", onClick: () => void setExtensionEnabled(e, !e.enabled) },
    m?.page && e.enabled && { label: t("Open {page}", { page: m.page.title }), icon: extIcon(m.page.icon), onClick: () => go({ view: "extensions", ext: e.id }) },
    { label: t("Open folder"), icon: "folder", onClick: () => void shell.openPath(e.dir) },
    e.made && { label: t("Change it"), icon: "wand", title: t("Say what should be different. The chatbot changes the same extension"), onClick: () => askAi({ kind: "extension", ext: e.id }) },
    e.linked && { label: t("Reload pages"), icon: "refresh", title: t("Shows your latest edits"), onClick: () => { void reloadExtensions(); reloadPages(); } },
    permissionsItem(e),
    !!m?.homepage && { label: t("Homepage"), icon: "external", onClick: () => void shell.openUrl(m.homepage!) },
    "-",
    { label: e.linked && !e.made ? t("Unlink") : t("Remove"), icon: "trash", danger: true, onClick: () => void removeExtension(e) },
  ];
  return (
    <article className={`ext-card${e.enabled ? "" : " is-off"}`} onContextMenu={menuHandler(() => menu)}>
      <ExtIcon src={fileUrl(e.icon)} kind={e.kind} />
      <div className="ext-main">
        <div className="ext-head">
          <div className="ext-top">
            <h3>{name}</h3>
            {m && <span className="ext-ver">{m.version}</span>}
            {e.made ? <Badge tone="info" icon="wand" onClick={() => askAi({ kind: "extension", ext: e.id })} title={t("Made here. Click to change it")}>{t("Made here")}</Badge>
              : e.linked && <Badge tone="info" icon="link" onClick={() => void shell.openPath(e.dir)} title={t("Used from {folder}. Click to open the folder", { folder: e.dir })}>{t("Linked folder")}</Badge>}
          </div>
          <div className="ext-act">
            {update && <Button variant="primary" size="sm" icon="update" busy={busy} onClick={run}
              title={busy ? updating(jobs, e.id, update.version).title : t("From {old} to {new}", { old: m?.version ?? "", new: update.version })}>{busy ? updating(jobs, e.id, update.version).label : t("Update")}</Button>}
            {m && <span title={e.enabled ? t("Turn {name} off", { name }) : t("Turn {name} on", { name })}><Toggle size="sm" checked={e.enabled} onChange={(v) => void setExtensionEnabled(e, v)} label={e.enabled ? t("On") : t("Off")} /></span>}
            <IconButton icon="more" size="sm" label={t("More (or right-click): open folder, remove")} onClick={(ev) => openMenu(ev.currentTarget, menu)} />
          </div>
        </div>
        {m && <p className="ext-by">{t("By {author}", { author: m.author })}<Games ids={m.games} />{e.source === null && !e.linked ? <span>{t("From a file")}</span> : <FromList source={e.source} />}</p>}
        {e.problem && <p className="ext-problem"><Icon name="warn" size={14} />{tb(e.problem)}</p>}
        {m?.description && <p className="ext-desc">{m.description}</p>}
        {m && (
          <div className="ext-where">
            {m.characterTab && <Badge tone="muted" icon="characters" onClick={() => go({ view: "library", tab: "roster" })} title={t("A tab on each character's page. Click to go to Mods")}>{t("Tab: {title}", { title: m.characterTab.title })}</Badge>}
            {m.page && <Badge tone="muted" icon={extIcon(m.page.icon)} onClick={() => go({ view: "extensions", ext: e.id })} title={e.enabled ? t("Has a page, also in the sidebar. Click to open it") : t("Turn it on to open the page")}>{t("Page: {title}", { title: m.page.title })}</Badge>}
            {m.menus.length > 0 && <Badge tone="muted" icon="menu" title={t("In the right-click and More menus: {titles}", { titles: m.menus.map((x) => x.title).join(", ") })}>{tn(m.menus.length, "{n} menu entry", "{n} menu entries")}</Badge>}
            {m.themes.length > 0 && <Badge tone="muted" icon="palette" onClick={() => go({ view: "settings", section: "themes" })} title={t("Listed under Custom themes, where you pick one for a game")}>{tn(m.themes.length, "{n} theme", "{n} themes")}</Badge>}
          </div>
        )}
        {m && <Perms p={m.permissions} kind={e.kind} taken={e.taken} />}
        {m && e.pending.length > 0 && (
          <p className="ext-pending"><Icon name="lock" size={14} /><span>{t("Off until you say yes to what it asks for.")}</span>
            <Button size="sm" onClick={() => void setExtensionEnabled(e, true)}>{t("See what")}</Button></p>
        )}
        {m && e.enabled && <NeedsNote ext={e} />}
      </div>
    </article>
  );
}

// ── an extension's own page ──

function ExtensionPage({ id }: { id: string }) {
  const list = useExtensions();
  const listError = useExtensionsError();
  const game = useGame();
  const e = list?.find((x) => x.id === id);
  // opened from a menu: what it was opened on, until this page is left
  const on = openedFor(id);
  useEffect(() => () => forgetOpened(id), [id]);
  if (!list) return listError ? <div className="page"><ListError error={listError} /></div> : <Waiting className="ext-wait" what={t("Reading your extensions")} />;
  const m = e?.manifest;
  if (!e || !m?.page || !e.enabled || !game) {
    const off = !!e && !e.enabled && !!m;
    return (
      <div className="page">
        <Empty icon="puzzle" title={!e ? t("That extension isn't installed") : !e.enabled ? t("{name} is turned off", { name: extName(e) }) : t("That extension has no page")}
          actions={<>
            {off && e && <Button variant="primary" icon="power" onClick={() => void setExtensionEnabled(e, true)} title={t("Turns {name} on and shows the extension's page here", { name: extName(e) })}>{t("Turn on")}</Button>}
            <Button icon="puzzle" onClick={() => go({ view: "extensions", tab: "installed" })}>{t("View extensions")}</Button>
          </>} />
      </div>
    );
  }
  const menu: MenuEntry[] = [
    { label: t("View in Extensions"), icon: "puzzle", onClick: () => go({ view: "extensions", tab: "installed" }) },
    e.made && { label: t("Change it"), icon: "wand", title: t("Say what should be different. The chatbot changes the same extension"), onClick: () => askAi({ kind: "extension", ext: e.id }) },
    permissionsItem(e),
    e.linked && { label: t("Reload page"), icon: "refresh", onClick: () => { void reloadExtensions(); reloadPages(); } },
    { label: t("Turn off {name}", { name: m.name }), icon: "power", onClick: () => void setExtensionEnabled(e, false, true) },
  ];
  return (
    <div className="page ext-page">
      <PageHeader title={m.page.title} icon={extIcon(m.page.icon)} sub={m.page.title === m.name ? t("By {author}", { author: m.author }) : t("{name}, by {author}", { name: m.name, author: m.author })}
        actions={<>
          {e.made && <Button icon="wand" onClick={() => askAi({ kind: "extension", ext: e.id })} title={t("Say what should be different. The chatbot changes the same extension")}>{t("Change it")}</Button>}
          <IconButton icon="more" label={t("More")} onClick={(ev) => openMenu(ev.currentTarget, menu)} />
        </>} />
      <NeedsNote ext={e} />
      <ExtensionFrame key={`${e.id}:${m.version}`} ext={e} slot="page" game={game} character={on?.character} menu={on?.menu} />
    </div>
  );
}
