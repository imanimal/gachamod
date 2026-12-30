// One card in Mods > Problems: the mod's picture, who it's for, one sentence on what's wrong and one button. Two mods that
// get in each other's way share a card with both pictures. In History the sentence is what was done and when, with Undo.
// The picture follows the same rules as every other picture of a mod (library/Preview.tsx). Owner: FIXES area.
import { memo, useRef, useState, type MouseEvent, type ReactNode } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import type { AdultInfo } from "../../lib/adult";
import { useFixerBusy, votesLine } from "../../lib/fixes";
import { t, tn } from "../../lib/i18n";
import { portraitNow, usePortraitsVersion } from "../../lib/portraits";
import { Badge, Button, IconButton, timeAgo, Toggle } from "../../ui/kit";
import { Icon, type IconName } from "../../ui/Icon";
import { useFitText } from "../../ui/fitText";
import { CharLink } from "../../ui/Links";
import { KeyCap } from "../../ui/Pad";
import { wordBreaks } from "../../ui/wordBreaks";
import { useQueueStep } from "../browse/cardQueue";
import { setOn, updateInQueue, useUpdating } from "../library/actions";
import { KindLink } from "../library/ModCard";
import { ModLink } from "../modtools/ModLink";
import { Preview, pictureOf, type NsfwMode } from "../library/Preview";
import type { Card } from "./cards";
import { canRedo, canSay, canUndo, doneLine, saidOf, type Made } from "./made";
import type { CardPick } from "./PickGrid";
import { useStep } from "./steps";
import { actWords, cardLine, moreLine, newKeys, noUndoWords, outcomeWords } from "./words";

type Adult = (m: AdultInfo) => NsfwMode;
/** A mod's picture, or its character's portrait, or its name. A mod that isn't installed any more has only its name. */
export function ModPicture({ game, mod, name, adult, className = "mod-card-img" }: { game: GameId; mod?: ModEntry; name: string; adult: Adult; className?: string }) {
  usePortraitsVersion();
  if (!mod) return <Preview className={className} src={null} icon="mods" label={name} />;
  const pic = pictureOf(mod, adult);
  return <Preview className={className} {...pic} icon="mods" portrait={pic.src || !mod.character ? null : portraitNow(game, mod.character, null, true)} label={mod.character ?? mod.name} />;
}

/** The parts every card has. `title`: the name as it's drawn, when it's more than one line of text. `sub` stands under the name, `line` is the sentence, `more` what else is wrong, `foot` the buttons. */
function Frame({ id, at, on, selected, off, name, title, tip, picture, badges, sub, line, more, foot, className }: {
  id: string; at: number; on: CardPick; selected: boolean; off?: boolean; name: string; title?: ReactNode; tip: string; picture: ReactNode; badges?: ReactNode; sub: ReactNode; line: string; more?: string | null; foot: ReactNode; className?: string;
}) {
  const tick = (e: MouseEvent) => { e.stopPropagation(); on.tick(id, e); };
  // what the button does has to be read whole, on a narrow card and in a longer language too
  const buttons = useRef<HTMLSpanElement>(null);
  useFitText(buttons, ".btn-t");
  return (
    <div className={`card mod-card fix-card${selected ? " sel" : ""}${off ? " is-off" : ""}${className ? ` ${className}` : ""}`} data-pad-x data-card={id}>
      <button type="button" className="mod-card-hit" data-idx={at} aria-pressed={selected} aria-label={name} title={tip} onClick={(e) => on.open(id, e)}>{picture}</button>
      <span className="mod-card-badges">{badges}</span>
      <span className="fix-corner">
        <button type="button" role="checkbox" aria-checked={selected} aria-label={t("Select {name}", { name })} title={selected ? t("Unselect (Ctrl+click)") : t("Select (Ctrl+click). Shift+click selects up to here")}
          className={`check fix-tick${selected ? " on" : ""}`} onClick={tick}><span className="check-box" aria-hidden="true"><Icon name="check" /></span></button>
      </span>
      <IconButton icon="more" size="sm" label={t("More actions (right-click or Shift+F10)")} className="mod-card-more" data-pad-x-target data-pad-tip="x" pad="x" onClick={(e) => on.menu(id, e.currentTarget)} />
      <span className="mod-card-body">
        <span className="mod-card-name" title={name}>{title ?? wordBreaks(name)}</span>
        <span className="mod-card-char">{sub}</span>
        <span className="fix-line" title={line}>{wordBreaks(line, 24)}</span>
        {more && <span className="fix-more">{more}</span>}
        <span ref={buttons} className="fix-foot">{foot}</span>
      </span>
    </div>
  );
}

/** Two mods in one picture, half each; the second half counts the rest. */
function PairPicture({ game, mods, adult, mark }: { game: GameId; mods: Array<{ modId: string; name: string; mod?: ModEntry }>; adult: Adult; mark: ReactNode }) {
  return (
    <span className={`mod-card-img fix-pair${mods.length < 2 ? " is-one" : ""}`}>
      {mods.slice(0, 2).map((m) => <ModPicture key={m.modId} game={game} mod={m.mod} name={m.name} adult={adult} className="fix-pair-img" />)}
      {mods.length > 2 && <span className="fix-pair-more">+{mods.length - 2}</span>}
      <span className="fix-pair-mark" aria-hidden="true">{mark}</span>
    </span>
  );
}

/** The card's button: what it does, or how far that is. `gone`: it's off the list and only keeps its place for a moment (still.ts). */
export function ActButton({ game, card, onAct, ignored, gone, size = "sm" }: { game: GameId; card: Card; onAct: (card: Card, at: Element) => Promise<unknown> | void; ignored?: boolean; gone?: boolean; size?: "sm" | "md" }) {
  const step = useStep(card.id), fixing = useFixerBusy();
  const mod = card.type === "mod" ? card.mod : undefined;
  const queued = useQueueStep(game, (card.act === "update" || card.act === "download") && mod?.source ? mod.source.modId : 0);
  const finding = useUpdating(mod?.id ?? "");
  const [busy, setBusy] = useState(false);
  const press = (e: MouseEvent) => { const p = onAct(card, e.currentTarget); if (p) { setBusy(true); void p.finally(() => setBusy(false)); } };
  if (gone || step === "done") return <Button size={size} variant="ghost" icon="check" disabled>{t("Done")}</Button>;
  if (ignored) return card.type === "mod" && card.waits
    ? <Button size={size} icon="power" busy={busy} title={t("Turns the mod back on and lists it here again")} onClick={press}>{t("Turn back on")}</Button>
    : <Button size={size} icon="eye" busy={busy} title={t("Lists it here again")} onClick={press}>{t("Show again")}</Button>;
  if (step === "wait") return <Button size={size} variant="ghost" icon="clock" disabled title={t("Waits for the ones before it")}>{t("Waiting")}</Button>;
  if (step === "work" || (card.type === "mod" && fixing.has(`mod:${card.modId}`))) return <Button size={size} icon="wand" busy>{t("Fixing")}</Button>;
  if (queued) { const q = updateInQueue(queued); return <Button size={size} variant="ghost" icon={q.icon} title={q.title} onClick={q.run}>{q.label}</Button>; }
  const w = actWords(game, card);
  // the one with the accent is a fix somebody checked, or the author's own; the rest is quieter
  const strong = card.act === "fix" || card.act === "back" || card.act === "update";
  return <Button size={size} variant={strong ? "primary" : card.act === "open" ? "ghost" : "secondary"} icon={w.icon} busy={busy || finding} title={w.title} onClick={press}>{finding ? t("Finding file") : w.label}</Button>;
}

export const FixCard = memo(function FixCard({ game, card, at, selected, adult, ignored, gone, on, onAct }: {
  game: GameId; card: Card; at: number; selected: boolean; adult: Adult; ignored?: boolean; gone?: boolean; on: CardPick; onAct: (card: Card, at: Element) => Promise<unknown> | void;
}) {
  const foot = <ActButton game={game} card={card} onAct={onAct} ignored={ignored} gone={gone} />;
  const line = cardLine(card), tip = (name: string) => t("{name}. Enter opens the details, Space selects", { name });
  if (card.type === "mod") {
    return (
      <Frame id={card.id} at={at} on={on} selected={selected} off={!card.on} name={card.name} tip={tip(card.name)} title={card.mod && <ModLink game={game} modId={card.modId} name={card.name} />}
        picture={<ModPicture game={game} mod={card.mod} name={card.name} adult={adult} />}
        badges={!card.on && <Badge tone="muted" title={t("This mod is off, so the problems don't count on Mods")}>{t("Off")}</Badge>}
        sub={card.mod?.character ? <CharLink game={game} name={card.mod.character} /> : card.mod ? <KindLink mod={card.mod} /> : null} line={line} more={moreLine(card)} foot={foot} />
    );
  }
  const names = card.mods.map((m) => m.name), rest = names.length - 1, character = card.type === "conflict" ? card.group.character : card.mods.find((m) => m.mod?.character)?.mod?.character;
  return (
    <Frame id={card.id} at={at} on={on} selected={selected} className="is-pair" name={names.join(", ")} tip={tip(names.join(", "))}
      title={<>{card.mods.slice(0, rest > 1 ? 1 : 2).map((m) => <ModLink key={m.modId} game={game} modId={m.modId} name={m.name} />)}{rest > 1 && <span>{tn(rest, "and {n} more mod", "and {n} more mods")}</span>}</>}
      picture={<PairPicture game={game} mods={card.mods} adult={adult} mark={card.type === "keys" ? <><KeyCap label={card.clashes[0]!.label} />{card.clashes.length > 1 && <b>+{card.clashes.length - 1}</b>}</> : <Icon name="conflict" />} />}
      sub={character ? <CharLink game={game} name={character} /> : tn(card.mods.length, "{n} mod", "{n} mods")} line={line} more={card.type === "keys" && card.act === "free" ? newKeys(card) : null} foot={foot} />
  );
});

/** Whether the fix works in the game, as the player saw it. The one they said is marked, and a press on it takes it back. */
export function VoteButtons({ m, onWorks, onWrong }: { m: Made; onWorks: (m: Made) => void; onWrong: (m: Made) => void }) {
  const said = saidOf(m);
  return <span className="fix-votes">
    {!!m.backup && <Vote on={said === true} label={t("Works")} title={m.fix ? t("Tell other players this fix works in the game. Only the fix, the mod's GameBanana page and gachamod's version are sent") : t("Remember that this fix works in the game")} onClick={() => onWorks(m)} />}
    <Vote on={said === false} label={t("Doesn't work")} title={t("Say this fix doesn't work here, to undo it or tell me about it")} onClick={() => onWrong(m)} />
  </span>;
}
/** One of them. Marking it changes no width, so nothing moves under the pointer. */
function Vote({ on, label, title, onClick }: { on: boolean; label: string; title: string; onClick: () => void }) {
  const box = useRef<HTMLSpanElement>(null);
  useFitText(box, ".btn-t");
  return <span ref={box} className="fix-vote"><Button size="sm" variant={on ? "secondary" : "ghost"} aria-pressed={on} title={on ? t("You said this. Press again to take it back") : title} onClick={onClick}>{label}</Button></span>;
}

/** The mod's own switch, to try a fix in game without leaving the list. */
function ModSwitch({ game, mod }: { game: GameId; mod: ModEntry }) {
  return <span className="fix-on"><Toggle size="sm" checked={mod.enabled} ariaLabel={mod.name} title={mod.enabled ? t("Turn off") : t("Turn on")}
    onChange={(v, shift) => void setOn(game, [mod], v, undefined, null, shift)} /></span>;
}

/** Undo, or why there is none, or making it again, and how the fix went. */
export function MadeButtons({ m, onUndo, onRedo, onWorks, onWrong }: { m: Made; onUndo: (m: Made) => void; onRedo: (m: Made) => void; onWorks: (m: Made) => void; onWrong: (m: Made) => void }) {
  const step = useStep(`made:${m.id}`);
  if (step) return <Button size="sm" icon={step === "wait" ? "clock" : step === "done" ? "check" : "undo"} busy={step === "work"} disabled={step !== "work"} variant="ghost">{step === "wait" ? t("Waiting") : step === "done" ? t("Done") : t("Putting files back")}</Button>;
  const none = m.noUndo && !m.undone ? noUndoWords(m.noUndo) : null;
  return <>
    {none && <span className="hint fix-noundo" title={none.title}>{none.label}</span>}
    {canUndo(m) && <Button size="sm" icon="undo" title={t("Put the mod's files back as they were before this fix")} onClick={() => onUndo(m)}>{t("Undo")}</Button>}
    {canRedo(m) && <Button size="sm" variant="ghost" icon="redo" title={t("Make this change again")} onClick={() => onRedo(m)}>{t("Redo")}</Button>}
    {canSay(m) && !m.undone && <VoteButtons m={m} onWorks={onWorks} onWrong={onWrong} />}
  </>;
}

export const MadeCard = memo(function MadeCard({ game, m, at, selected, adult, on, onUndo, onRedo, onWorks, onWrong }: {
  game: GameId; m: Made; at: number; selected: boolean; adult: Adult; on: CardPick; onUndo: (m: Made) => void; onRedo: (m: Made) => void; onWorks: (m: Made) => void; onWrong: (m: Made) => void;
}) {
  const o = outcomeWords(m.outcome), what = doneLine(m);
  const icon: IconName = m.outcome === "worked" ? "check" : m.outcome === "undone" ? "undo" : m.outcome === "still" ? "warn" : m.outcome === "wrong" ? "flag" : "minus";
  return (
    <Frame id={`made:${m.id}`} at={at} on={on} selected={selected} off={m.undone || !m.mod} name={m.name} title={m.mod && <ModLink game={game} modId={m.modId} name={m.name} />} tip={t("{name}. Enter opens the details, Space selects", { name: m.name })}
      picture={<ModPicture game={game} mod={m.mod} name={m.name} adult={adult} />}
      badges={<><Badge tone={o.tone} icon={icon} title={o.title}>{o.label}</Badge>{m.undone && saidOf(m) === false && <Badge tone="warn" icon="flag" title={outcomeWords("wrong").title}>{outcomeWords("wrong").label}</Badge>}</>}
      sub={<span title={new Date(m.at * 1000).toLocaleString()}>{t("{when}, by {who}", { when: timeAgo(m.at), who: m.tool || "gachamod" })}</span>}
      line={what} more={votesLine(m.votes)} foot={<>{m.mod && <ModSwitch game={game} mod={m.mod} />}<MadeButtons m={m} onUndo={onUndo} onRedo={onRedo} onWorks={onWorks} onWrong={onWrong} /></>} />
  );
});
