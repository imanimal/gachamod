// The mod loader install as Settings, Games shows it: its step, download and timer, and why the last one failed
// (lib/setup.ts). Owner: SETTINGS/AI area.
import { Progress, Waiting, formatBytes } from "../../ui/kit";
import { useSetup } from "../../lib/setup";
import { t, tb } from "../../lib/i18n";

export function SetupError({ error }: { error: string }) {
  return (
    <div className="setup-err" role="alert">
      <p>{t("Couldn't install the mod loaders.")}</p>
      <pre className="crash-msg">{error}</pre>
    </div>
  );
}

export function Installing() {
  const { step } = useSetup();
  const frac = step?.total ? step.done / step.total : null;
  const what = !step ? t("Starting the install") : step.total ? t("{step} ({done} of {total})", { step: tb(step.step), done: formatBytes(step.done), total: formatBytes(step.total) }) : tb(step.step);
  return (
    <div className="setup-run">
      <Progress value={frac} label={what} />
      <Waiting what={what} />
    </div>
  );
}
