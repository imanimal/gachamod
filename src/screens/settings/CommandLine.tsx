// Settings › AI helper: the command line, for a chatbot that runs programs on this PC and for people who like a terminal
// (src-tauri cli.rs, docs/cli.md). The instructions carry the program's full path, so they work without the PATH switch.
// Owner: SETTINGS/AI area.
import { useEffect, useState } from "react";
import { cli, errorText, type CliInfo } from "../../lib/api";
import { t } from "../../lib/i18n";
import { Button, Toggle } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { copyText } from "../browse/actions";
import { SetRow } from "./parts";

/** `ai`: AI shows in the app, so the part for chatbots does too. */
export function CommandLine({ ai }: { ai: boolean }) {
  const [info, setInfo] = useState<CliInfo | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => { let live = true; cli.info().then((i) => { if (live) setInfo(i); }).catch(() => {}); return () => { live = false; }; }, []);
  const onPath = info?.onPath ?? false;
  const put = async (on: boolean) => {
    setBusy(true);
    try { const now = await cli.setPath(on); setInfo((i) => i && { ...i, onPath: now }); } catch (e) { toast(errorText(e), true); } finally { setBusy(false); }
  };
  return (
    <>
      {ai && (
        <SetRow id="set-ai-commands" label={t("Let your chatbot manage your mods")}
          hint={info?.missing ? t("gachamod-cli isn't in gachamod's folder. Install gachamod again to get it back.")
            : t("Chatbots that run on your PC, like Claude Code and Codex, can install, switch, and fix mods for you. Give them these instructions.")}>
          <Button size="sm" icon="copy" disabled={!info || info.missing} onClick={() => { if (info) copyText(info.guide, t("Copied. Paste it into your chatbot")); }}>{t("Copy instructions")}</Button>
        </SetRow>
      )}
      <SetRow id="set-cli-path" label={t("gachamod-cli in every terminal")}
        hint={onPath ? t("Works in every terminal you open from now on. Type gachamod-cli help to start.")
          : t("Use gachamod from a terminal, without the window. This adds gachamod's folder to your PATH.")}>
        <Toggle checked={onPath} disabled={!info || info.missing || busy} onChange={(v) => void put(v)} ariaLabel={t("gachamod-cli in every terminal")} />
      </SetRow>
      {info?.admin && !info.missing && (
        <SetRow id="set-cli-terminal" label={t("Open a terminal as administrator")}
          hint={t("gachamod runs as administrator, so your terminal or chatbot has to as well. Start your chatbot in this one. For a chatbot with an app, close the app, right-click the icon, and pick Run as administrator.")}>
          <Button size="sm" icon="code" onClick={() => cli.terminal().catch((e) => toast(errorText(e), true))}>{t("Open")}</Button>
        </SetRow>
      )}
    </>
  );
}
