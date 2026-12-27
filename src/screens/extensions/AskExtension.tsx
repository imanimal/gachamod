// gachamod's own windows about an extension: what it can do, before it's installed, linked, or turned on while it asks for
// something new, and the mod it wants to add, before anything is downloaded. Nothing in them comes from the extension's
// page but the page and file numbers. They mount themselves on first use. Owner: EXTENSIONS area.
import { useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { errorText, shell, type ExtManifest, type InstalledExt } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { permsOf, type Asks, type Perm } from "../../lib/extensionPerms";
import { imageAt, type GbFile, type GbMod } from "../../lib/gamebanana";
import { gameShort } from "../../lib/games";
import { t } from "../../lib/i18n";
import { useGames } from "../../lib/store";
import { Icon, type IconName } from "../../ui/Icon";
import { Badge, Button, Dialog, formatBytes } from "../../ui/kit";
import { LazyImg } from "../../ui/LazyImg";
import { toast } from "../../ui/toast";
import "./extensions.css";

/** `add`: a package that isn't here yet. `link`: a folder used where it is. `more`: one that's here and asks for something
 *  the player hasn't said yes to. `made`: one just made with the AI helper or from a pasted answer. */
export type AskWhy = "add" | "link" | "more" | "made";
interface AskPerms { kind: "perms"; why: AskWhy; m: ExtManifest; icon?: string | null; from?: string; had: string[]; answer: (yes: boolean) => void }
interface AskMod { kind: "mod"; ext: InstalledExt; mod: GbMod; file: GbFile; answer: (yes: boolean) => void }

let current: AskPerms | AskMod | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
let mounted = false;

function show(next: AskPerms | AskMod) {
  if (!mounted) {
    mounted = true;
    const el = document.createElement("div");
    document.body.appendChild(el);
    createRoot(el).render(<Host />);
  }
  current?.answer(false);
  current = next;
  emit();
}
const done = (yes: boolean) => { const a = current; current = null; emit(); a?.answer(yes); };

/** Say what a package can do and ask for a yes. `had`: what they said yes to before (extensionPerms.ts agreedKeys), so
 *  the rest shows as new. Resolves to every permission they agreed to, or null for no. */
export function askPermissions(m: ExtManifest, why: AskWhy, opts: { icon?: string | null; from?: string; had?: string[] } = {}): Promise<string[] | null> {
  return new Promise((resolve) => show({ kind: "perms", why, m, icon: opts.icon, from: opts.from, had: opts.had ?? [], answer: (yes) => resolve(yes ? permsOf(m).map((p) => p.key) : null) }));
}

/** Ask whether to download the mod an extension wants to add. */
export function askAddMod(a: { ext: InstalledExt; mod: GbMod; file: GbFile }): Promise<boolean> {
  return new Promise((answer) => show({ kind: "mod", ...a, answer }));
}

function Host() {
  const a = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => current);
  if (!a) return null;
  return a.kind === "perms" ? <Perms a={a} /> : <AddMod a={a} />;
}

const PERM_ICON: Record<string, IconName> = { "manage:mods": "power", "manage:options": "sliders", "manage:profiles": "profiles", "manage:install": "downloads", "manage:menu": "menu", library: "mods", player: "user" };
export const permIcon = (key: string): IconName => PERM_ICON[key] ?? (key.startsWith("files:") ? "folder" : key.startsWith("net:") ? "link" : key.startsWith("app:") ? "play" : "shield");

function PermList({ list, had }: { list: Perm[]; had: string[] }) {
  return (
    <ul className="ext-ask-list">
      {list.map((p) => (
        <li key={p.key} className={p.changes ? "changes" : undefined}>
          <Icon name={permIcon(p.key)} />
          <span>{p.text}</span>
          {had.length > 0 && !had.includes(p.key) && <Badge tone="info">{t("New")}</Badge>}
        </li>
      ))}
    </ul>
  );
}

/** What a package can do, for a yes: what it changes stands apart from what it reads. `had`: what the player agreed to
 *  before, so the rest shows as new. Also in the AI helper, under an answer that makes one. */
export function PermSections({ of, had = [] }: { of: Asks; had?: string[] }) {
  const all = permsOf(of);
  const changes = all.filter((x) => x.changes), reads = all.filter((x) => !x.changes);
  if (!all.length) return <p className="ext-perm-none">{t("Needs no permissions")}</p>;
  return (
    <>
      {changes.length > 0 && (
        <section className="ext-ask-changes">
          <h3>{t("Can change your library")}</h3>
          <PermList list={changes} had={had} />
          <p className="hint">{t("Only after you click something in the extension. Each change can be undone.")}</p>
        </section>
      )}
      {reads.length > 0 && <section><h3>{changes.length ? t("And also") : t("What the extension can do")}</h3><PermList list={reads} had={had} /></section>}
    </>
  );
}

function Perms({ a }: { a: AskPerms }) {
  const { m, why, had } = a;
  const games = useGames();
  const all = permsOf(m);
  const changes = all.some((p) => p.changes || p.key.startsWith("app:"));
  const title = why === "more" ? t("{name} asks for more", { name: m.name }) : why === "made" ? t("Turn on {name}?", { name: m.name })
    : why === "link" ? t("Link {name}?", { name: m.name }) : t("Install {name}?", { name: m.name });
  const yes = why === "more" ? t("Allow and turn on") : why === "made" ? t("Turn on") : why === "link" ? t("Link the folder") : t("Install");
  const where = m.games.map((g) => { const x = games.find((y) => y.id === g); return x ? gameShort(x) : g; }).join(", ");
  return (
    <Dialog title={title} icon="puzzle" size="sm" className="ext-ask" onClose={() => done(false)} footer={<>
      <Button variant="ghost" autoFocus={changes} onClick={() => done(false)}>{why === "add" || why === "link" ? t("Cancel") : t("Keep it off")}</Button>
      <Button variant="primary" autoFocus={!changes} icon={why === "add" ? "install" : why === "link" ? "link" : "power"} onClick={() => done(true)}>{yes}</Button>
    </>}>
      <div className="ext-ask-who">
        <div className="ext-ic" aria-hidden="true">{a.icon ? <img src={a.icon} alt="" /> : <Icon name="puzzle" />}</div>
        <p>
          <b>{m.name}</b> <span className="ext-ver">{m.version}</span><br />
          <span className="hint">{[why === "made" ? t("Made here") : t("By {author}", { author: m.author }), a.from, where].filter(Boolean).join(" · ")}</span>
        </p>
      </div>
      {m.description && <p className="ext-desc">{m.description}</p>}
      <PermSections of={m} had={had} />
      {all.length > 0 && <p className="hint">{t("You can take each of these away later in the extension's menu.")}</p>}
    </Dialog>
  );
}

function AddMod({ a }: { a: AskMod }) {
  const { ext, mod, file } = a;
  const adult = useAdult();
  const view = adult(mod);
  const pic = view === "hide" ? undefined : imageAt(mod.images[0] ?? mod.image, 530);
  return (
    <Dialog title={t("Add this mod?")} icon="downloads" size="sm" className="ext-ask" onClose={() => done(false)} footer={<>
      <Button variant="ghost" icon="external" onClick={() => void shell.openUrl(mod.url).catch((e) => toast(errorText(e), true))}>{t("GameBanana page")}</Button>
      <Button variant="ghost" autoFocus onClick={() => done(false)}>{t("Cancel")}</Button>
      <Button variant="primary" icon="install" onClick={() => done(true)}>{t("Download and install")}</Button>
    </>}>
      <p>{t("The extension {name} wants to add a mod from GameBanana.", { name: ext.manifest!.name })}</p>
      <div className="ext-ask-mod">
        {pic && <span className={`mod-img${view === "blur" ? " is-blurred" : ""}`}><LazyImg src={pic} alt="" /></span>}
        <p>
          <b>{mod.name}</b>
          <span className="hint">{[mod.submitter?.name && t("By {author}", { author: mod.submitter.name }), mod.character].filter(Boolean).join(" · ")}</span>
          <span className="hint">{t("{file}, {size}", { file: file.name, size: formatBytes(file.size) })}</span>
        </p>
      </div>
      {(file.warnings ?? []).map((w) => <p key={w} className="ext-problem"><Icon name="warn" size={14} />{w}</p>)}
    </Dialog>
  );
}
