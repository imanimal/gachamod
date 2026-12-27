// The details of a card in Mods > Problems, in the drawer every mod's details use (or docked beside the grid in the Three
// panes layout): each thing that's wrong, what its fix does to the files, who made it, whether somebody checked it, and the
// exact files and hashes, never folded away. Two mods in each other's way stand side by side with what can be done about each. An entry of
// History shows the same about a fix that was made. Owner: FIXES area.
import { Fragment, useRef, useState, type ReactNode } from "react";
import { errorText, modKeys, type ClashKey, type ConflictGroup, type FixVotes, type GameId, type KeyEdit, type ModEntry, type ToolLink } from "../../lib/api";
import type { AdultInfo } from "../../lib/adult";
import { fixMods, fixerName, isDeadEnd, onlyWrong, stopWaiting, takeBackNote, triedNote, useFixerBusy, votesLine } from "../../lib/fixes";
import { gbToolId } from "../../lib/gamebanana";
import { loadsItself } from "../../lib/games";
import { openFeedback } from "../../lib/feedback";
import { sentences, stops, t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { emitApp } from "../../lib/store";
import { Badge, Button, Drawer } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { KeyChip, recordEdit } from "../../ui/KeyEditor";
import { CharLink } from "../../ui/Links";
import { toast, useToastFloor } from "../../ui/toast";
import { versionLine } from "../browse/versions";
import { getUpdate, openDetails, openModPage } from "../library/actions";
import type { NsfwMode } from "../library/Preview";
import { FixButton, KeyPick } from "../modtools/FixButton";
import { SharedParts } from "../modtools/ModInsides";
import { ModLink } from "../modtools/ModLink";
import { KeepRows, VersionRows } from "../modtools/PickRows";
import { clashLineKeys } from "../modtools/clashKeys";
import { fileFix } from "../modtools/fixKinds";
import { fixHint } from "../modtools/problems";
import { dropShared, turnOff } from "../modtools/toolsBadge";
import { FixCredits } from "../tools/FixCredits";
import { FixerCredit } from "../tools/FixerCredit";
import { countOf, mainOf, updateFix, type Card, type ConflictCard, type KeysCard, type ModCard } from "./cards";
import { conflictList } from "./data";
import { ActButton, MadeButtons, ModPicture } from "./FixCard";
import { saidOf, whatWasDone, type Made } from "./made";
import { REASONS, fileLine, outcomeWords, updateLine } from "./words";
import { reportOf } from "./report";

type Adult = (m: AdultInfo) => NsfwMode;
interface Shell { docked: boolean; onClose: () => void }

/** One row of facts about a fix. */
const Fact = ({ label, children }: { label: string; children: ReactNode }) => <div className="fix-fact"><dt>{label}</dt><dd>{children}</dd></div>;
/** Exactly what is meant: files, hashes, versions. Never folded away: it's what a fix is decided by (owner, 2026-12-25). */
const Exact = ({ children }: { children: ReactNode }) => <div className="fix-exact">{children}</div>;

/** Whether it was checked, and how it went for other players once enough of them said so. When it failed for most, that is what counts. */
const Checked = ({ yes, votes }: { yes: boolean; votes?: FixVotes | null }) => <>
  {!votes?.fails && <Fact label={t("Checked")}>{yes ? <><Icon name="check" className="fix-yes" />{t("Yes, before it went into gachamod")}</> : t("Not on a mod like this one yet. If it goes wrong, Undo puts the files back")}</Fact>}
  <Others votes={votes} />
</>;
const Others = ({ votes }: { votes?: FixVotes | null }) => votes && <Fact label={t("Other players")}>{votes.fails ? <><Icon name="warn" className="fix-warn" />{votesLine(votes)}</> : votesLine(votes)}</Fact>;

function Top({ game, mod, name, adult, children }: { game: GameId; mod?: ModEntry; name: string; adult: Adult; children?: ReactNode }) {
  return (
    <div className="fix-top">
      <ModPicture game={game} mod={mod} name={name} adult={adult} className="fix-top-img" />
      <div className="fix-top-t">
        {mod?.character && <CharLink game={game} name={mod.character} portrait />}
        {mod?.source?.submitter && <span className="hint">{t("by {creator}", { creator: mod.source.submitter })}</span>}
        {mod?.source && <button type="button" className="link-btn hint" onClick={() => openModPage(mod)} title={t("Open the mod's GameBanana page. The author or the comments often say when a fix is coming")}>{t("Mod page")}</button>}
        {children}
      </div>
    </div>
  );
}

// ── a mod ──

/** What a game update broke, and the fix for it. */
function UpdateItem({ game, card, several }: { game: GameId; card: ModCard; several: boolean }) {
  const r = card.health!, how = updateFix(r), tool = r.status === "unfixable" ? r.tool : null, note = triedNote(r);
  const busy = useFixerBusy(), waiting = busy.has("waiting"), fixing = busy.has(`mod:${card.modId}`);
  const does = tool ? sentences([
    t("Gets {tool} from {site} and runs it on this mod.", { tool: fixerName(tool.name), site: gbToolId(tool.url) !== null ? "GameBanana" : "GitHub" }),
    t("That's a program gachamod didn't make, so you're asked before it runs the first time."),
    ...(r.needsAuthor ? [t("The fixer may not help: the game changed the model, which a fixer can't redo.")] : []),
  ]) : onlyWrong(r) ? takeBackNote() : r.swaps ? tn(r.swaps, "Swaps {n} outdated hash in the mod's .ini files for the new one", "Swaps {n} outdated hashes in the mod's .ini files for the new ones") : t("Changes the mod's .ini files to fit the game update");
  return (
    <section className="fix-item">
      <h3><Icon name="warn" className={r.status === "partly" ? "fix-warn" : "fix-bad"} />{updateLine(r)}</h3>
      {note && <p>{stops([note], true)}</p>}
      {isDeadEnd(r) && card.mod?.source && (
        <span className="row fix-wrap">
          {!card.newer && <Button size="sm" icon="update" onClick={() => void getUpdate(game, card.mod!)} title={t("Looks on GameBanana for a newer file of this mod and downloads it")}>{t("Update")}</Button>}
          <Button size="sm" variant="ghost" icon="browse" onClick={() => openModPage(card.mod!)} title={t("Open the mod's GameBanana page. The author or the comments often say when a fix is coming")}>{t("Open mod page")}</Button>
        </span>
      )}
      {how === "none" ? <p className="hint">{t("gachamod knows no fix for this one. The author, or somebody on the mod's page, may have one.")}</p> : (
        <dl className="fix-facts">
          <Fact label={t("What the fix does")}>{does}</Fact>
          <Fact label={t("Made by")}>
            {tool ? <FixerCredit tool={tool} /> : !r.credits?.length && "gachamod"}
            <FixCredits credits={r.credits} but={tool} />
          </Fact>
          <Checked yes={how === "fix"} votes={r.votes} />
        </dl>
      )}
      {(several || (how === "again" && card.act !== "again")) && how !== "none" && <Button size="sm" variant={how === "fix" ? "primary" : "secondary"} icon="wand" busy={fixing} onClick={() => void fixMods(game, [card.modId])}
        title={t("Only this one. A backup is kept and Undo puts it back")}>{fixing ? t("Fixing") : how === "fix" ? t("Fix") : how === "try" ? t("Try a fix") : r.tried || r.failed ? t("Try again") : t("Try anyway")}</Button>}
      {waiting && <Button size="sm" variant="ghost" onClick={stopWaiting} title={t("Carry on now with what the fixer changed so far")}>{t("Stop waiting")}</Button>}
      {r.reasons.length > REASONS && <Exact><ul>{r.reasons.map((x) => <li key={x}>{tb(x)}</li>)}</ul></Exact>}
      {r.since && <p className="hint">{t("Last fit version {version}", { version: r.since })}</p>}
    </section>
  );
}

function ModBody({ game, card, adult, history }: { game: GameId; card: ModCard; adult: Adult; history: ReactNode }) {
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (key: string, job: () => Promise<unknown>) => { setBusy(key); try { await job(); } finally { setBusy(null); } };
  const m = card.lint, several = countOf(card) > 1;
  // what the card is about comes first
  const first = mainOf(card), files = [...(first ? [first] : []), ...(m?.problems ?? []).filter((p) => p !== first)];
  const update = card.health && <UpdateItem key="update" game={game} card={card} several={several} />;
  return <>
    <Top game={game} mod={card.mod} name={card.name} adult={adult}>{!card.on && <Badge tone="muted">{t("Off")}</Badge>}</Top>
    {card.newer && card.mod && card.act !== "update" && (
      <div className="note t-info"><Icon name="update" /><span className="grow">{t("The author has a newer file, which most likely fixes this.")}</span>
        <Button size="sm" onClick={() => void getUpdate(game, card.mod!)} title={t("Download the newest version from GameBanana")}>{t("Get the update")}</Button></div>
    )}
    {!first && update}
    {m && files.map((p, i) => {
      const how = fileFix(p), rows = p.fix?.kind === "version" || p.fix?.kind === "keep", own = !rows && (how === "fix" || how === "try" || how === "choose");
      return <Fragment key={`${p.kind}-${p.ini}-${i}`}>
        <section className="fix-item">
          <h3><Icon name="warn" className={p.severity === "bad" ? "fix-bad" : "fix-warn"} />{p.fix?.kind === "version" ? versionLine(p.fix) : fileLine(p)}</h3>
          {p.fix?.kind === "version" && <VersionRows game={game} m={m} fix={p.fix} />}
          {p.fix?.kind === "keep" && <KeepRows game={game} m={m} p={p} />}
          {own && (
            <dl className="fix-facts">
              <Fact label={t("What the fix does")}>{fixHint(game, p.fix!, m)}</Fact>
              <Fact label={t("Made by")}>gachamod</Fact>
              <Checked yes={how !== "try"} votes={p.votes} />
            </dl>
          )}
          {p.fix?.kind === "key" && !several && <KeyPick game={game} m={m} fix={p.fix} busyKey={`d${i}`} busy={busy} run={run} />}
          {p.fix && !rows && (several || (how === "choose" && p.fix.kind !== "key")) && <FixButton game={game} m={m} fix={p.fix} votes={p.votes} busyKey={`d${i}`} busy={busy} run={run} />}
        </section>
        {p === first && update}
      </Fragment>;
    })}
    {history}
  </>;
}

// ── mods in each other's way ──

const names = (list: Array<{ name: string }>) => oxford(list.map((m) => m.name));
const otherNames = (g: ConflictGroup, id: string) => names(g.mods.filter((o) => o.modId !== id));

function ConflictBody({ game, card, adult, onDone }: { game: GameId; card: ConflictCard; adult: Adult; onDone: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const g = card.group;
  const act = async (tag: string, job: () => Promise<unknown>) => {
    setBusy(tag);
    try { await job(); conflictList.change(game, (l) => l.filter((x) => x !== g)); onDone(); } catch (e) { toast(errorText(e), true); } finally { setBusy(null); }
  };
  return <>
    <p>{tn(card.mods.length - 1, "Only one of them shows right. The one you don't keep is turned off, not deleted.", "Only one of them shows right. The ones you don't keep are turned off, not deleted.")}</p>
    <div className="fix-sides">
      {card.mods.map((m) => {
        const others = otherNames(g, m.modId);
        return (
          <section key={m.modId} className="fix-side">
            <ModPicture game={game} mod={m.mod} name={m.name} adult={adult} className="fix-side-img" />
            <ModLink game={game} modId={m.modId} name={m.name} className="fix-side-n" />
            <Button variant="primary" size="sm" icon="check" busy={busy === m.modId} disabled={!!busy} title={t("Keep {name} on and turn {others} off", { name: m.name, others })}
              onClick={() => { const off = g.mods.filter((o) => o.modId !== m.modId); void act(m.modId, () => turnOff(game, off.map((o) => o.modId), off.map((o) => o.name)).then(() => emitApp({ type: "library-refresh", game }))); }}>{t("Keep this one")}</Button>
            {!loadsItself(game) && (
              <Button size="sm" variant="ghost" busy={busy === `d:${m.modId}`} disabled={!!busy}
                title={tn(g.hashes.length, "Take the {n} shared part out of {mod}'s files, so {others} shows it and {mod} keeps the rest. Undo puts it back",
                  "Take the {n} shared parts out of {mod}'s files, so {others} shows them and {mod} keeps the rest. Undo puts them back", { mod: m.name, others })}
                onClick={() => void act(`d:${m.modId}`, () => dropShared(game, m.modId, g.hashes))}>{t("Take out the shared parts")}</Button>
            )}
          </section>
        );
      })}
    </div>
    <SharedParts n={g.hashes.length} parts={g.mods[0]?.parts ?? g.hashes} />
  </>;
}

/** What a key does in a mod, once, however many of its files have the line: `more` are the same line in the others. */
interface KeyRow { k: ClashKey; more: ClashKey[] }
function keyRows(keys: ClashKey[]): KeyRow[] {
  const rows = new Map<string, KeyRow>();
  for (const k of keys) { const id = `${k.what}|${k.field}|${k.value}|${k.onScreen}`, was = rows.get(id); if (was) was.more.push(k); else rows.set(id, { k, more: [] }); }
  return [...rows.values()];
}

function KeysBody({ game, card, adult }: { game: GameId; card: KeysCard; adult: Adult }) {
  const [busy, setBusy] = useState<string | null>(null);
  const all = card.clashes.flatMap((c) => c.keys), any = all.filter((k) => !k.onScreen), names = [...new Set(any.map((k) => k.modId))].map((id) => card.mods.find((m) => m.modId === id)?.name ?? "").filter(Boolean);
  const keys = oxford(card.clashes.map((c) => c.label)), others = [...new Map(card.clashes.flatMap((c) => c.others).map((o) => [o.modId, o])).values()].filter((o) => !all.some((k) => k.modId === o.modId));
  const edit = async (what: string, modId: string, job: () => Promise<KeyEdit>, fallback: string, brief: string) => {
    setBusy(what);
    try { recordEdit(game, modId, await job(), fallback, brief); } catch (e) { toast(errorText(e), true); } finally { setBusy(null); }
  };
  /** The same key in every file of the mod that has this line. The first edit says what was done, Undo takes them back one by one. */
  const rebindAll = async (row: KeyRow, b: string) => { let last!: KeyEdit; for (const [i, x] of [row.k, ...row.more].entries()) { last = await modKeys.rebind(game, x.modId, { ini: x.ini, section: x.section, field: x.field, index: x.index }, b); if (i < row.more.length) recordEdit(game, x.modId, last, t("That's already the key"), t("Changed the key"), true); } return last; };
  const line = (row: KeyRow) => { const { k } = row; return (
    <div key={clashLineKeys([k])[0]} className="fix-key">
      <span>{k.onScreen ? t("{what}, only while on screen", { what: k.what }) : t("{what}, any time", { what: k.what })}</span>
      <KeyChip line={{ label: k.label, field: k.field, original: null, originalLabel: null, off: false }} disabled={!!busy}
        title={t("Change this key in {name}: click, then press the new key, combination, or controller buttons", { name: k.name })}
        onBinding={(b) => void edit(`k${k.modId}`, k.modId, () => rebindAll(row, b), t("That's already the key"), t("Changed the key"))} />
    </div>
  ); };
  const gate = (k: ClashKey) => (
    <Button size="sm" busy={busy === `os${k.modId}`} disabled={!!busy && busy !== `os${k.modId}`}
      title={t("Make {name}'s keys work only while {character} is on screen. Ends the clash unless the other mod is for the same character", { name: k.name, character: k.character ?? t("the character") })}
      onClick={() => void edit(`os${k.modId}`, k.modId, () => modKeys.onScreen(game, k.modId, true), t("The toggles already work only while on screen"), t("Made the mod's toggles work only while on screen"))}>{t("Only while on screen")}</Button>
  );
  return <>
    {names.length > 0
      ? <p>{tn(names.length, "{names} listens to {key} all the time, so the key also changes that mod while you play somebody else.", "{names} listen to {key} all the time, so the key also changes those mods while you play somebody else.", { names: oxford(names), key: keys })}</p>
      : <p>{t("These mods are for the same character, so {key} changes all of them at once. Give one another key.", { key: keys })}</p>}
    <div className="fix-sides">
      {card.mods.map((m) => (
        <section key={m.modId} className="fix-side">
          <ModPicture game={game} mod={m.mod} name={m.name} adult={adult} className="fix-side-img" />
          <ModLink game={game} modId={m.modId} name={m.name} className="fix-side-n" />
          {keyRows(all.filter((k) => k.modId === m.modId)).map(line)}
          {/* one press for all of them stands at the bottom */}
          {card.act !== "gate" && (() => { const k = all.find((x) => x.modId === m.modId && x.fixable && !x.onScreen); return k && gate(k); })()}
        </section>
      ))}
    </div>
    {others.length > 0 && (
      <Exact>
        <p>{tn(others.length, "{n} other mod uses this key and is fine", "{n} other mods use this key and are fine")}{". "}{t("Their keys work only while the character is on screen.")}</p>
        <ul>{others.map((o) => <li key={o.modId}><ModLink game={game} modId={o.modId} name={o.name} /></li>)}</ul>
      </Exact>
    )}
  </>;
}

export const ignoreLikeTip = () => t("Stop listing every problem of this kind. Undo lists them again, and new ones still show up");

/** `alike`: how many cards have nothing wrong but what this one has, itself included. */
export function FixDetails({ game, card, adult, docked, ignored, history, alike, onClose, onAct, onIgnore, onIgnoreAlike }: Shell & {
  game: GameId; card: Card; adult: Adult; ignored: boolean; history: ReactNode; onAct: (card: Card, at: Element) => Promise<unknown> | void; onIgnore: (card: Card) => void; alike: number; onIgnoreAlike: (card: Card) => void;
}) {
  const mod = card.type === "mod" ? card.mod : undefined;
  const title = card.type === "mod" ? card.name : card.type === "conflict" ? t("Conflict") : tn(card.clashes.length, "Shared key: {key}", "Shared keys: {key}", { key: oxford(card.clashes.map((c) => c.label)) });
  // a card whose button only opens these details has nothing to press here
  const inHere = card.act === "choose" && (card.type !== "mod" || !!card.lint?.problems.some((p) => p.fix?.kind === "version" || p.fix?.kind === "keep" || p.fix?.kind === "key"));
  const acts = ignored || (card.act !== "open" && !inHere);
  const bar = useRef<HTMLSpanElement>(null);
  useToastFloor(bar);
  return (
    <Drawer className={docked ? "fix-drawer mod-pane" : "fix-drawer"} docked={docked} width="min(34rem, 92vw)" title={title} onClose={onClose} footer={<>
      {acts && <ActButton game={game} card={card} onAct={onAct} ignored={ignored} size="md" />}
      {!ignored && <Button variant="ghost" icon="hide" title={t("Stop listing this. Nothing in the mods changes, and it moves to Ignored")} onClick={() => onIgnore(card)}>{t("Ignore")}</Button>}
      {!ignored && alike > 1 && <Button variant="ghost" title={ignoreLikeTip()} onClick={() => onIgnoreAlike(card)}>{t("Ignore all {n} similar", { n: alike })}</Button>}
      <Button variant="ghost" icon="flag" title={t("Tell me this is wrong or isn't a problem. You see everything that's sent first")} onClick={() => openFeedback({ kind: "problem", text: reportOf(card) })}>{t("Report")}</Button>
      <span ref={bar} className="grow" />
      {mod && <Button variant="ghost" icon="mods" onClick={() => openDetails(mod)} title={t("The mod's own details, with the toggles and files")}>{t("Open mod")}</Button>}
    </>}>
      <div className="fix-body">
        {card.type === "mod" ? <ModBody game={game} card={card} adult={adult} history={history} />
          : card.type === "conflict" ? <ConflictBody game={game} card={card} adult={adult} onDone={onClose} />
          : <KeysBody game={game} card={card} adult={adult} />}
      </div>
    </Drawer>
  );
}

// ── a fix that was made ──

export function MadeDetails({ game, m, adult, docked, tool, credits, onClose, onUndo, onRedo, onWorks, onWrong, onUnsay }: Shell & {
  game: GameId; m: Made; adult: Adult; tool?: ToolLink | null; credits?: ToolLink[]; onUndo: (m: Made) => void; onRedo: (m: Made) => void; onWorks: (m: Made) => void; onWrong: (m: Made) => void; onUnsay: (m: Made) => void;
}) {
  const o = outcomeWords(m.outcome), said = saidOf(m);
  const bar = useRef<HTMLSpanElement>(null);
  useToastFloor(bar);
  return (
    <Drawer className={docked ? "fix-drawer mod-pane" : "fix-drawer"} docked={docked} width="min(34rem, 92vw)" title={m.name} onClose={onClose} footer={<>
      <MadeButtons m={m} onUndo={onUndo} onRedo={onRedo} onWorks={onWorks} onWrong={onWrong} />
      <span ref={bar} className="grow" />
      {m.mod && <Button variant="ghost" icon="mods" onClick={() => openDetails(m.mod!)} title={t("The mod's own details, with the toggles and files")}>{t("Open mod")}</Button>}
    </>}>
      <div className="fix-body">
        <Top game={game} mod={m.mod} name={m.name} adult={adult}><Badge tone={o.tone} title={o.title}>{o.label}</Badge></Top>
        <section className="fix-item">
          <h3>{whatWasDone(m)}</h3>
          <p className="hint">{o.title}</p>
          <dl className="fix-facts">
            <Fact label={t("When")}>{new Date(m.at * 1000).toLocaleString()}</Fact>
            <Fact label={t("Made by")}>{tool ? <FixerCredit tool={tool} /> : m.tool || (!credits?.length && "gachamod")}<FixCredits credits={credits} but={tool} /></Fact>
            <Fact label={t("Files")}>{m.files ? tn(m.files, "{n} file changed", "{n} files changed") : t("No file changed")}</Fact>
            <Others votes={m.votes} />
            {said !== null && <Fact label={t("You said")}>{said ? t("This fix works in the game") : m.failed?.sent ? t("This fix doesn't work here, and you told me about it") : t("This fix doesn't work here")}<Button size="sm" variant="ghost" className="fix-unsay" onClick={() => onUnsay(m)} title={said ? t("Take back what you said about this fix") : t("Counts this fix like any other again")}>{t("Take that back")}</Button></Fact>}
          </dl>
          <Exact>
            <p>{tb(m.what)}</p>
            {m.touched.length > 0 && <ul className="mono">{m.touched.slice(0, 40).map((f) => <li key={f}>{f}</li>)}{m.touched.length > 40 && <li className="muted">{t("and {n} more", { n: m.touched.length - 40 })}</li>}</ul>}
          </Exact>
        </section>
      </div>
    </Drawer>
  );
}
