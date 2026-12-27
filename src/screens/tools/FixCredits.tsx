// Whose hash table a fix goes by, for authors who let gachamod use theirs and were promised to be named beside every fix with it
// (gacha-core fixes.rs `Source::credit`): on the mod before the fix, beside a fix just made, in the list of fixed mods, and in
// Settings, About. The Ko-fi button is part of that promise, so the switch for support links on creator pages doesn't hide it.
// Owner: FIXES area.
import type { ToolLink } from "../../lib/api";
import { supportLink } from "../../lib/creatorSupport";
import { fixerName } from "../../lib/fixes";
import { t } from "../../lib/i18n";
import { SupportButton } from "../browse/SupportLinks";
import { openFixerPage } from "./FixerCredit";
import "./tools.css";

/** `but`: a fixer the same place names already. */
export function FixCredits({ credits, but }: { credits?: ToolLink[]; but?: ToolLink | null }) {
  return (<>
    {(credits ?? []).filter((c) => c.url !== but?.url).map((c) => {
      const link = c.support ? supportLink(c.support) : null;
      return (
        <span key={c.url} className="fx-credit">
          <button type="button" className="link-btn hint" title={t("Open the page")} onClick={() => openFixerPage(c.url)}>
            {t("Hashes from {name}, by {author}", { name: fixerName(c.name), author: c.by ?? "" })}
          </button>
          {link && <SupportButton links={[link]} name={c.by ?? ""} />}
        </span>
      );
    })}
  </>);
}
