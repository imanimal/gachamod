// "Put them into" in the import window: the file's own profiles, a new one, one that is here, or none. Owner: MODTOOLS area.
import { useState, type ReactNode } from "react";
import type { GameId, PackInto, PreviewProfile, Profile } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { useGames } from "../../lib/store";
import { actsFor } from "../../lib/clickWait";
import { t, tn } from "../../lib/i18n";
import { Badge } from "../../ui/kit";
import { Icon, type IconName } from "../../ui/Icon";
import { Popover } from "../../ui/Popover";
import { ProfileIcon } from "../profiles/ProfileIcon";
import { useCharacters } from "../profiles/data";

/** `mine`: the profiles here, of the games the file has mods for. */
export function PutInto({ into, onChange, own, mine, disabled }:
  { into: PackInto; onChange: (v: PackInto) => void; own: PreviewProfile[]; mine: Profile[]; disabled: boolean }) {
  const games = useGames();
  const [at, setAt] = useState<HTMLElement | null>(null);
  const chars = useCharacters(mine[0]?.game);
  const several = new Set(mine.map((p) => p.game)).size > 1;
  const short = (id: GameId) => { const g = games.find((x) => x.id === id); return g ? gameShort(g) : id; };
  const glyph = (name: IconName) => <span className="avatar profile-icon is-glyph" style={{ width: 24, height: 24 }} aria-hidden="true"><Icon name={name} /></span>;
  type Entry = { key: string; face: ReactNode; name: string; more: ReactNode; to: PackInto };
  const pick = (kind: PackInto["kind"], id: number | null = null): PackInto => ({ kind, id, name: into.name });
  const entries: Array<Entry | null> = [
    own.length === 1 ? { key: "file", face: <ProfileIcon profile={{ ...own[0]!, icon: own[0]!.icon?.startsWith("img:") ? null : own[0]!.icon }} chars={chars} size={24} />, name: own[0]!.name, more: t("From the file"), to: pick("file") }
      : own.length ? { key: "file", face: glyph("profiles"), name: tn(own.length, "The file's {n} profile", "The file's {n} profiles"), more: t("From the file"), to: pick("file") } : null,
    { key: "new", face: glyph("plus"), name: t("New profile"), more: null, to: pick("new") },
    ...mine.map((p): Entry => ({
      key: `profile ${p.id}`, face: <ProfileIcon profile={p} chars={several ? [] : chars} size={24} />, name: several ? `${p.name} (${short(p.game)})` : p.name,
      more: <>{tn(p.modCount, "{n} mod", "{n} mods")}{p.active && <Badge tone="ok">{t("In use")}</Badge>}</>, to: pick("profile", p.id),
    })),
    { key: "none", face: glyph("power"), name: t("No profile"), more: t("They come in turned off"), to: pick("none") },
  ];
  const key = into.kind === "profile" ? `profile ${into.id}` : into.kind;
  const now = entries.find((e) => e?.key === key) ?? entries.find(Boolean)!;
  return (
    <div className="pack-set">
      <span className="field-l">{t("Put them into")}</span>
      <div className="pack-into row">
        <button type="button" className="btn btn-secondary btn-md pack-into-b" aria-haspopup="menu" aria-expanded={!!at} aria-label={`${t("Put them into")}: ${now.name}`} disabled={disabled}
          onClick={(e) => { const el = e.currentTarget; setAt((o) => (o ? null : el)); }}>
          {now.face}<span className="btn-t">{now.name}</span>{now.more && <span className="pack-into-more hint">{now.more}</span>}<Icon name="down" className="btn-ir" />
        </button>
        {into.kind === "new" && (
          <div className="field pack-into-name">
            <input value={into.name} disabled={disabled} aria-label={t("Name of the new profile")} placeholder={t("Name of the new profile")} onChange={(e) => onChange({ ...into, name: e.target.value })} />
          </div>
        )}
      </div>
      {at && (
        <Popover anchor={at} onClose={() => setAt(null)} role="menu" label={t("Put them into")} align="start" width="24rem">
          <div className="menu" role="none">
            {entries.map((e) => e && (
              <button key={e.key} type="button" role="menuitemradio" aria-checked={e.key === key} className={`menu-i pack-into-i${e.key === key ? " on" : ""}`} onClick={() => { actsFor(at, false); setAt(null); onChange(e.to); }}>
                <span className="menu-c">{e.key === key && <Icon name="check" />}</span>
                {e.face}<span className="menu-t">{e.name}</span>{e.more && <span className="hint pack-into-more">{e.more}</span>}
              </button>
            ))}
          </div>
        </Popover>
      )}
    </div>
  );
}
