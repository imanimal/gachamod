// "Doesn't work" in the menu over the game: what doesn't (the skin, a toggle, the menu), a line of words, and what gets sent,
// word for word. Only that goes (gacha-core telemetry.rs `facts`), and nothing before Send is pressed. Without a connection
// the form stays as it is, to send later. Owner: INGAME area.
import { useEffect, useMemo, useState } from "react";
import { errorText, report, type GameId, type ModEntry, type ModKeyList } from "../../lib/api";
import { t } from "../../lib/i18n";
import { Button, Dialog, Segmented, Select, TextField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { descName, useDescKeys } from "./keyDesc";
import { lastSwitch, linesSince } from "./lastSwitch";
import { rowKey } from "./toggles";

type What = "skin" | "toggle" | "menu";
/** In English, for whoever reads the report. */
const WHAT: Record<What, string> = { skin: "The skin doesn't change", toggle: "A toggle doesn't work", menu: "The menu doesn't work" };

export function ReportDialog({ game, mods, first, keys, menuKey, onClose }: {
  game: GameId;
  /** The mods it can be about, and the one the form starts with. */
  mods: ModEntry[]; first: string | null;
  /** Every mod's toggles. */
  keys: ModKeyList[]; menuKey: string; onClose: () => void;
}) {
  const [last] = useState(() => lastSwitch(game));
  const [modId, setModId] = useState(first ?? "");
  const m = mods.find((x) => x.id === modId) ?? null;
  const own = useMemo(() => keys.filter((k) => k.modId === modId && k.rows.length), [keys, modId]);
  const desc = useDescKeys(own, game).get(modId), rows = own[0]?.rows ?? [];
  const mine = last?.modId === modId ? last : null;
  const [asked, setAsked] = useState<What>(!m ? "menu" : mine?.kind ?? "skin");
  const what = !m || (asked === "toggle" && !rows.length) ? (m ? "skin" : "menu") : asked;
  const [row, setRow] = useState(mine?.row ?? "");
  const r = rows.find((x) => rowKey(x) === row) ?? rows[0];
  const [words, setWords] = useState("");
  const [busy, setBusy] = useState(false);
  const [log, setLog] = useState<string[] | null>(last ? null : []);
  useEffect(() => { if (last) report.logTail(60_000).then((l) => setLog(linesSince(l, game, last.at)), () => setLog([])); }, [game, last]);

  const facts = {
    what: WHAT[what], game,
    ...(what !== "menu" && m ? { mod: m.name, page: m.source ? `gamebanana.com/mods/${m.source.modId}` : "not from GameBanana" } : {}),
    ...(what === "toggle" && r ? { toggle: descName(r, desc) ?? r.what, key: r.keys.join(", ") } : what === "menu" ? { key: menuKey } : {}),
    lastSwitch: log ?? [],
  };
  const send = async () => {
    if (busy || !log) return;
    setBusy(true);
    try {
      await report.feedback({ kind: "problem", text: words.trim(), logs: false, game, facts });
      toast(t("Thanks. I got what you sent"));
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  return (
    <Dialog title={t("What doesn't work?")} icon="flag" onClose={onClose} locked={busy ? t("Sending your feedback") : undefined} footer={<>
      <Button variant="ghost" onClick={onClose} disabled={busy}>{t("Cancel")}</Button>
      <Button variant="primary" icon="upload" busy={busy} disabled={!log} onClick={() => void send()}>{t("Send")}</Button>
    </>}>
      <div className="ov-report" onKeyDown={(e) => { if (e.key === "Enter" && (e.target as HTMLElement).matches("input[type=text]")) { e.preventDefault(); void send(); } }}>
        <Segmented<What> label={t("What doesn't work?")} value={what} onChange={setAsked} options={[
          ...(m ? [{ value: "skin" as const, label: t("The skin doesn't change") }] : []),
          ...(rows.length ? [{ value: "toggle" as const, label: t("A toggle") }] : []),
          { value: "menu", label: t("This menu") },
        ]} />
        {what !== "menu" && <Select label={t("Mod")} value={modId} disabled={busy} onChange={setModId} options={mods.map((x) => ({ value: x.id, label: [x.character, x.name].filter(Boolean).join(": ") }))} />}
        {what === "toggle" && r && <Select label={t("Toggle")} value={rowKey(r)} disabled={busy} onChange={setRow} options={rows.map((x) => ({ value: rowKey(x), label: [descName(x, desc) ?? x.what, x.keys[0]].filter(Boolean).join(", ") }))} />}
        <TextField autoFocus label={t("What happens? (optional)")} value={words} onChange={setWords} disabled={busy}
          placeholder={what === "toggle" ? t("For example: the jacket stays on") : what === "menu" ? t("For example: the menu doesn't close") : t("For example: the old skin stays")} />
        <details open>
          <summary>{t("What gets sent")}</summary>
          <p className="hint">{t("Only this, your words, and the versions of gachamod and Windows. No files, folders or names of your PC.")}</p>
          <pre className="mono">{log ? JSON.stringify(facts, null, 1) : t("Reading the log")}</pre>
        </details>
      </div>
    </Dialog>
  );
}
