// What a mod's page on GameBanana says beyond the mod itself, quietly under the description and each only when there is something:
// its videos (they open in the browser, nothing plays by itself), credits, where it comes from, the licence in plain words, how
// the author wants feedback, and their notes for other modders. Owner: BROWSE area.
import { useMemo, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { sanitizeHtml, type GbAbout } from "../../lib/gamebanana";
import { oxford } from "../../lib/notes";
import { TrHtml } from "../../ui/Tr";
import { CreatorLink } from "../../ui/Links";
import { openExternal } from "./actions";
import { t } from "../../lib/i18n";

/** GameBanana's list of uses, in few words. What isn't known shows as GameBanana says it. */
export function useWords(list: string[]): string[] {
  const out: string[] = [], left = new Set(list);
  const take = (re: RegExp) => { const hit = list.find((x) => left.has(x) && re.test(x)); if (hit) left.delete(hit); return !!hit; };
  if (take(/^Download and install /)) out.push(t("install it"));
  if (take(/^Redistribute /)) out.push(t("share it on other sites"));
  const changedHere = take(/^Modify .* on GameBanana$/), changedElse = take(/^Modify .* another site$/);
  if (changedHere || changedElse) out.push(changedHere && changedElse ? t("share a changed version") : changedHere ? t("share a changed version on GameBanana") : t("share a changed version on other sites"));
  const partsHere = take(/^Use parts .* on GameBanana$/), partsElse = take(/^Use parts .* another site$/);
  if (partsHere || partsElse) out.push(partsHere && partsElse ? t("use parts of it in another mod") : partsHere ? t("use parts of it in a mod on GameBanana") : t("use parts of it in a mod on other sites"));
  if (take(/NSFW/)) out.push(t("use it in something for adults"));
  if (take(/commercially$/)) out.push(t("earn money with it"));
  return [...out, ...left];
}

const Row = ({ name, children }: { name: string; children: ReactNode }) => <><dt>{name}</dt><dd>{children}</dd></>;

export function About({ about, modId, by, blurred, onLink }: {
  about: GbAbout; modId: number;
  /** The one who put the mod up: a credit for nobody else says nothing new. */
  by: number | undefined;
  /** The page's pictures are blurred, so a video's is too. */
  blurred: boolean; onLink: (e: MouseEvent | KeyboardEvent) => void;
}) {
  const { credits, licence, uses, ported } = about;
  const media = useMemo(() => sanitizeHtml(about.media), [about]), feedback = useMemo(() => sanitizeHtml(about.feedback), [about]), notes = useMemo(() => sanitizeHtml(about.devNotes), [about]);
  const people = credits.flatMap((g) => g.people), alone = people.length === 1 && people[0]!.id === by && !people[0]!.role;
  // that one can install it goes without saying
  const yes = useWords(uses.yes.filter((x) => !/^Download and install /.test(x))), ask = useWords(uses.ask), no = useWords(uses.no);
  const html = (h: string) => <TrHtml html={h} className={`gb-desc selectable${blurred ? " is-nsfw" : ""}`} onClick={onLink} onKeyDown={onLink} />;
  const roleOf = (g: string, role: string | null) => (role && role.toLowerCase() !== g.toLowerCase() ? ` (${role})` : "");
  const showCredits = people.length > 0 && !alone, showLicence = !!licence || yes.length + ask.length + no.length > 0;
  if (!media && !showCredits && !ported && !showLicence && !feedback && !notes) return null;
  return (
    <dl className="gb-about" aria-label={t("More about this mod")}>
      {media && <Row name={media.includes("gb-yt") ? t("Videos") : t("Media")}>{html(media)}</Row>}
      {showCredits && (
        <Row name={t("Credits")}>
          {credits.map((g, i) => (
            <p key={i}>{g.group && <span className="gb-about-g">{g.group}: </span>}
              {g.people.map((p, n) => <span key={n}>{n > 0 && ", "}{p.id ? <CreatorLink id={p.id} name={p.name} modId={modId}>{p.name}</CreatorLink> : p.name}{roleOf(g.group, p.role)}</span>)}</p>
          ))}
        </Row>
      )}
      {ported && <Row name={t("Origin")}><p>{t("Ported from another game")}</p></Row>}
      {showLicence && (
        <Row name={t("Licence")}>
          {licence && <p>{licence.url ? <button type="button" className="link-btn" title={t("Opens in your browser")} onClick={() => openExternal(licence.url!)}>{licence.text}</button> : licence.text}</p>}
          {yes.length > 0 && <p>{t("Allowed: {list}", { list: oxford(yes) })}</p>}
          {ask.length > 0 && <p>{t("Ask the author first to {list}", { list: oxford(ask) })}</p>}
          {no.length > 0 && <p>{t("Not allowed: {list}", { list: oxford(no) })}</p>}
        </Row>
      )}
      {feedback && <Row name={t("Feedback")}>{html(feedback)}</Row>}
      {notes && <Row name={t("Developer notes")}>{html(notes)}</Row>}
    </dl>
  );
}
