// The title bar while a running game loads a change of mods, with the seconds left. Nothing else gachamod works on shows here: what was
// pressed says it itself (owner, 2026-12-25: "I dont remember asking for a this is taking a while list"). When several of gachamod's own
// jobs stand still for a minute, the button that restarts it is here too. Owner: SHELL area.
import { useEffect } from "react";
import { Fill, Spinner } from "../ui/kit";
import { Icon } from "../ui/Icon";
import { useProgress } from "../lib/progress";
import { SLOW_MS, seconds, standsStill, useActivity } from "../lib/activity";
import { about } from "../lib/api";
import { tellSwitches } from "../lib/gameSwitch";
import { t } from "../lib/i18n";

export function Activity() {
  const all = useActivity(), now = Date.now();
  useEffect(tellSwitches, []);
  const loads = all.find((x) => x.cmd === "switcher_shown" && now - x.started >= SLOW_MS);
  const filled = useProgress(loads?.cmd);
  if (standsStill(all, now)) return (
    <button type="button" className="tb-act is-long" title={t("gachamod is stuck. Restarting it fixes this, and your mods stay as they are.")} onClick={() => void about.relaunch()}>
      <Icon name="refresh" /><span className="tb-act-t">{t("Restart gachamod")}</span>
    </button>
  );
  if (!loads) return null;
  return (
    <span className="tb-act" role="status" title={loads.what}>
      <Spinner value={filled} />
      <span className="tb-act-t">{loads.what}</span>
      <span className="tb-act-s">{seconds(Math.floor((now - loads.started) / 1000))}</span>
      <Fill value={filled} />
    </span>
  );
}
