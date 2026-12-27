// The testing tools that lie over the app: the Testing page with a sandbox copy's bar, and the test of the in-game menu. App.tsx loads
// this only where they can be used (lib/testing.ts). Owner: SYSTEM area (testing).
import { ErrorBoundary } from "../../ui/ErrorBoundary";
import { t } from "../../lib/i18n";
import { GameCheckHost } from "../settings/GameCheck";
import { TestingHost } from "./Testing";

export function TestingTools({ resetKey }: { resetKey: string }) {
  return <>
    <ErrorBoundary where={t("Testing")} quiet resetKey={resetKey}><TestingHost /></ErrorBoundary>
    <ErrorBoundary where={t("Test the in-game menu")} quiet resetKey={resetKey}><GameCheckHost /></ErrorBoundary>
  </>;
}
