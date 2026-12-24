// A profile's hotkey in one step: "Set a hotkey" on a profile, in the app or in the menu over the game, opens this small
// window. It listens at once, and the first combo that works is saved and closes it. One host in each window (App.tsx,
// Overlay.tsx). Owner: HOME/PROFILES area.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { hotkeys, settings, type GameId, type Profile } from "../../lib/api";
import { t } from "../../lib/i18n";
import { Button, Dialog } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { patchProfile } from "./actions";
import { hotkeysOn, loadProfiles } from "./data";
import { HotkeyField } from "./HotkeyField";

let asking: { game: GameId; p: Profile } | null = null;
const subs = new Set<() => void>();
const set = (v: typeof asking) => { asking = v; subs.forEach((f) => f()); };

/** Ask for the profile's hotkey. */
export const askHotkey = (game: GameId, p: Profile) => set({ game, p });

export function HotkeyAsk() {
  const a = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => asking);
  return a ? <Ask key={`${a.game}-${a.p.id}`} game={a.game} p={a.p} /> : null;
}

function Ask({ game, p }: { game: GameId; p: Profile }) {
  const box = useRef<HTMLDivElement>(null);
  const [combo, setCombo] = useState(p.hotkey ?? "");
  const [taken, setTaken] = useState<string | null>(null);
  const close = () => set(null);

  useEffect(() => {
    // a combo gachamod holds already would switch profiles instead of landing here, so it holds none meanwhile
    void hotkeys.pause(true).catch(() => {});
    const timer = window.setTimeout(() => box.current?.querySelector("input")?.focus(), 60);
    window.addEventListener("blur", close);
    return () => { window.clearTimeout(timer); window.removeEventListener("blur", close); void hotkeys.pause(false).catch(() => {}); };
  }, []);

  const save = async (next: string) => {
    setCombo(next);
    setTaken(null);
    if (next === (p.hotkey ?? "")) { close(); return; }
    const label = next ? t("{key} switches to {name} in game", { key: next, name: p.name }) : t("{name} has no hotkey now", { name: p.name });
    if (!await patchProfile(game, p, { hotkey: next }, label)) return;
    // who sets a key wants it to work
    if (next && !hotkeysOn()) { await settings.set("hotkeys.enabled", "1").catch(() => {}); await loadProfiles(game).catch(() => []); }
    const clash = next ? (await hotkeys.pause(false).catch(() => [])).find((x) => x.combo === next) : undefined;
    if (clash) { setTaken(clash.reason); void hotkeys.pause(true).catch(() => {}); return; }
    toast(label);
    close();
  };

  return (
    <Dialog size="sm" icon="keyboard" title={t("Hotkey for {name}", { name: p.name })} onClose={close}
      footer={p.hotkey ? <Button variant="ghost" icon="x" onClick={() => void save("")}>{t("Remove the hotkey")}</Button> : undefined}>
      <div ref={box}>
        <HotkeyField value={combo} keep onChange={(v) => void save(v)} onCancel={close} taken={taken}
          hint={t("Press the keys together, like Ctrl+Alt+1. They switch to this profile while the game runs")} />
      </div>
    </Dialog>
  );
}
