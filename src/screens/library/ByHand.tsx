// A row on the Mods page for mods that somebody put into the game's folder by hand, in the places gachamod puts some mods too
// (gacha-core placed.rs): they can come into the library. gachamod never changes them otherwise. Owner: LIBRARY area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { errorText, installs, settings, type ByHand, type GameId } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { emitApp } from "../../lib/store";
import { Icon } from "../../ui/Icon";
import { Button, IconButton } from "../../ui/kit";
import { toast } from "../../ui/toast";

const NONE: ByHand[] = [];
const found = new Map<GameId, ByHand[]>();
const asked = new Set<GameId>();
const subs = new Set<() => void>();
function put(game: GameId, list: ByHand[]) { found.set(game, list); subs.forEach((f) => f()); }

/** The ones the player left where they are, by path. */
const leftKey = (game: GameId) => `${game}.byHandLeft`;
const readLeft = async (game: GameId): Promise<string[]> => { try { return JSON.parse((await settings.get(leftKey(game))) ?? "[]") as string[]; } catch { return []; } };

async function look(game: GameId) {
  try { const [list, left] = await Promise.all([installs.byHand(game), readLeft(game)]); put(game, list.filter((b) => !left.includes(b.path))); }
  catch { /* the game isn't on this PC */ }
}

async function leave(game: GameId, list: ByHand[]) {
  put(game, NONE);
  try { await settings.set(leftKey(game), JSON.stringify([...new Set([...(await readLeft(game)), ...list.map((b) => b.path)])])); }
  catch (e) { put(game, list); toast(errorText(e), true); }
}

export function ByHandNote({ game, ready }: { game: GameId; ready: boolean }) {
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!ready || asked.has(game)) return;
    asked.add(game);
    void look(game);
  }, [game, ready]);
  const list = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => found.get(game) ?? NONE);
  if (!list.length) return null;
  const add = async () => {
    setBusy(true);
    let n = 0;
    try { for (const b of list) { await installs.takeIn(game, b.path); n++; } } catch (e) { toast(errorText(e), true); }
    if (n) toast(tn(n, "Added {n} mod from the game's folder", "Added {n} mods from the game's folder"));
    emitApp({ type: "library-refresh", game });
    await look(game);
    setBusy(false);
  };
  const names = oxford(list.map((b) => b.name), 3);
  return (
    <div className="char-note">
      <Icon name="folder" />
      <span>{tn(list.length, "{names} was put into the game's folder by hand.", "{names} were put into the game's folder by hand.", { names })}</span>
      <Button size="sm" busy={busy} onClick={() => void add()} title={t("They stay in the game, and you can turn them on and off here like your other mods")}>{t("Add to my mods")}</Button>
      <IconButton icon="x" size="sm" label={t("Leave them as they are")} onClick={() => void leave(game, list)} />
    </div>
  );
}
