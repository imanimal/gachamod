// The testing tools: what only a gachamod run from its source has, and no player ever sees. Behind this are the tester options and
// the test of the in-game menu (ingame/TesterConfirm, settings/GameCheck), the Testing page and sandbox copies (screens/testing), the
// developer console (dev/console), and Connect and Disconnect in Settings, Games. A released build is made without them, whatever an older
// version saved: vite.config.ts writes `false` for CAN_TEST there, so the code behind it is left out, and scripts/no-testing.mjs stops a
// release that still has some. Ask `CAN_TEST && testing` at each place, in that order, with import { CAN_TEST } by that name. A file that is
// loaded whole (import()) keeps all it exports, so a tool gets a file of its own. No imports of the app's own here: the lists that are made
// while modules load read it. Owner: SYSTEM area (testing).
import { useSyncExternalStore } from "react";

/** Not a released build: the dev server, or the demo outside Tauri. */
export const CAN_TEST = !(import.meta.env.PROD && import.meta.env.TAURI_ENV_PLATFORM);

// Ctrl+Alt+T hides them, to see gachamod as players do (dev/testingSwitch.ts, which also remembers it)
let on = true;
const subs = new Set<() => void>();
export const testingOn = () => CAN_TEST && on;
export function onTesting(f: () => void) { subs.add(f); return () => { subs.delete(f); }; }
export const useTesting = () => useSyncExternalStore(onTesting, testingOn);
export function setTesting(v: boolean) { if (v !== on) { on = v; subs.forEach((f) => f()); } }
