// What other mod managers have here, and loaders somebody filled without one, said before anything is touched: how many mods,
// which ones are copied and which ones move, and on request every manager and folder with its counts. The line under the found games has a tick for it, the
// one for mods that turned up late a button. Owner: SETTINGS/AI area.
import { useState, type ReactNode } from "react";
import { Button, Checkbox, formatBytes } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { foundNames, keyOf, type Found } from "../../lib/bringIn";
import { settingsText } from "../../lib/bringSettings";
import { gameName } from "../../lib/games";
import { oxford } from "../../lib/notes";
import { allGames } from "../../lib/store";
import { stops, t, tb, tn } from "../../lib/i18n";

const modsText = (n: number) => tn(n, "{n} mod", "{n} mods");
const profilesText = (n: number) => tn(n, "{n} profile", "{n} profiles");
const sum = (list: Found[], of: (f: Found) => number) => list.reduce((n, f) => n + of(f), 0);
const both = (mods: number, presets: number) => (mods && presets ? t("{mods} and {presets}", { mods: modsText(mods), presets: profilesText(presets) }) : mods ? modsText(mods) : profilesText(presets));
/** What comes from there: mods and presets, else what it knows about mods here, else only its settings. */
const brings = (mods: number, presets: number, details: number) => (mods || presets ? both(mods, presets) : details ? t("details for {mods}", { mods: modsText(details) }) : t("your settings"));
/** IMM's and No Reload Mod Manager's mods can't load where those keep them, so they move. All others are copied. */
const moves = (f: Found) => f.kind !== "other";

const nameOf = (f: Found) => (f.folder ? t("Mods in {folder}", { folder: f.name }) : f.name);

/** `head` gets the one sentence that says what there is, and shows it with its tick or button. */
export function Bring({ found: all, head, skip, onSkip }: { found: Found[]; head: (say: string) => ReactNode; skip?: ReadonlySet<string>; onSkip?: (key: string) => void }) {
  const [open, setOpen] = useState(false);
  const picked = skip ? all.filter((f) => !skip.has(keyOf(f))) : all, found = picked.length ? picked : all;
  const names = foundNames(found), mods = sum(found, (f) => f.mods), presets = sum(found, (f) => f.presets);
  const what = brings(mods, presets, sum(found, (f) => f.details)), settings = settingsText(found.flatMap((f) => f.settings ?? []));
  const copied = found.filter((f) => !moves(f) && f.mods), moved = found.filter(moves);
  const kept = foundNames(copied), left = foundNames(moved);
  const copies = { mods: modsText(sum(copied, (f) => f.mods)), size: formatBytes(sum(copied, (f) => f.bytes)) };
  const fate = [
    kept.length > 0 && (copied.some((f) => f.folder) ? t("Copies {mods} ({size}). Everything stays as it is where they come from.", copies)
      : tn(kept.length, "Copies {mods} ({size}). The manager they come from keeps working.", "Copies {mods} ({size}). The managers they come from keep working.", copies)),
    left.length > 0 && tn(left.length, "Moves {mods} out of {managers} into the game's Mods folder. That manager won't have them anymore.", "Moves {mods} out of {managers} into the game's Mods folder. Those managers won't have them anymore.",
      { mods: modsText(sum(moved, (f) => f.mods)), managers: oxford(left) }),
    settings,
    ...new Set(found.flatMap((f) => f.notes ?? []).map((n) => stops([tb(n)], true))),
  ].filter(Boolean);
  const games = [...new Set(all.map((f) => f.game))];
  return (
    <div className="first-bring">
      {head(t("Bring in {what} from {managers}", { what, managers: names.length < 3 ? oxford(names) : found.some((f) => f.folder) ? tn(names.length, "{n} place", "{n} places") : tn(names.length, "{n} mod manager", "{n} mod managers") }))}
      <p className="hint">{fate.map((s) => <span key={String(s)}>{s}</span>)}
        {(onSkip || names.length > 1) && <button type="button" className="qlink first-list-go" aria-expanded={open} onClick={() => setOpen(!open)}>{onSkip ? t("Pick what comes in") : t("Every manager")}<Icon name="down" /></button>}</p>
      {open && (
        <div className="first-list bar-quiet" role="list">
          {games.map((id) => {
            const list = all.filter((f) => f.game === id);
            return (
              <section key={id} role="listitem">
                <h3>{gameName(allGames().find((g) => g.id === id))} <span>{both(sum(list, (f) => f.mods), sum(list, (f) => f.presets))}</span></h3>
                {list.map((f) => (
                  <p key={f.id}>{onSkip ? <Checkbox checked={!skip?.has(keyOf(f))} onChange={() => onSkip(keyOf(f))} label={nameOf(f)} title={f.folder} /> : <b title={f.folder}>{nameOf(f)}</b>}<span>{brings(f.mods, f.presets, f.details)}</span>
                    <span>{f.running ? t("Open now, close it first") : f.mods ? (moves(f) ? t("Gets moved") : t("Gets copied, {size}", { size: formatBytes(f.bytes) }))
                      : f.inside ? tn(f.inside, "{n} mod is in the Mods folder already", "{n} mods are in the Mods folder already") : ""}</span></p>
                ))}
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}

/** The same for mods that turned up only once the game had its Mods folder. */
export function BringLate({ found, onBring }: { found: Found[]; onBring: () => void }) {
  return <Bring found={found} head={(say) => <Button icon="swap" onClick={onBring}>{say}</Button>} />;
}
