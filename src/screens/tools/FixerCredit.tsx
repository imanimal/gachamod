// Who made a fixer, with their page and where they take support: wherever gachamod offers to run it, and beside its result.
// Owner: FIXES area.
import { errorText, shell, type ToolLink } from "../../lib/api";
import { supportLink } from "../../lib/creatorSupport";
import { fixerName } from "../../lib/fixes";
import { gbToolId } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";
import { useSupportLinks } from "../../lib/prefs";
import { toast } from "../../ui/toast";
import { openGbTool } from "../browse/state";
import { SupportButton } from "../browse/SupportLinks";
import "./tools.css";

/** Open a fixer's page: a GameBanana one here, any other in the browser. */
export function openFixerPage(url: string) {
  const id = gbToolId(url);
  if (id !== null) openGbTool(id);
  else void shell.openUrl(url).catch((e) => toast(errorText(e), true));
}

/** The button for the author's Ko-fi or the like. Nothing when none is known or the player turned support links off. */
export function FixerSupport({ by, support }: Pick<ToolLink, "by" | "support">) {
  const on = useSupportLinks();
  const link = on && support ? supportLink(support) : null;
  return link && by ? <SupportButton links={[link]} name={by} /> : null;
}

export function FixerCredit({ tool }: { tool: ToolLink }) {
  const name = fixerName(tool.name);
  return (
    <span className="fx-credit">
      <button type="button" className="link-btn hint" title={t("Open the page")} onClick={() => openFixerPage(tool.url)}>
        {tool.by ? t("{name}, by {author}", { name, author: tool.by }) : name}
      </button>
      <FixerSupport by={tool.by} support={tool.support} />
    </span>
  );
}
