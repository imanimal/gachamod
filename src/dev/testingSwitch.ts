// Hides and shows the testing tools (lib/testing.ts) while gachamod runs: Ctrl+Alt+T anywhere in the window, and an entry in the search
// that is there either way. Hidden, gachamod looks as it does for players. boot.tsx loads this where they can be used at all. Plain
// English: it's a tool, not app text. Owner: SYSTEM area (testing).
import { errorText } from "../lib/api";
import { pref } from "../lib/prefs";
import { registerCommands } from "../lib/search";
import { setTesting, testingOn } from "../lib/testing";
import { toast } from "../ui/toast";

/** The backend reads it too: hidden, tester options don't count (gacha-core live.rs `allowed`). */
const shownPref = pref<boolean>("ui.testing", true, (r) => r !== "0", (v) => (v ? "1" : "0"));

async function flip() {
  const on = !testingOn();
  // saved first: what shows then asks the backend again
  await shownPref.set(on).catch((e) => toast(errorText(e), true));
  setTesting(on);
  toast(on ? "Testing tools shown" : "Testing tools hidden, this is what players see");
}

export function installTestingSwitch() {
  void shownPref.ready.then(() => setTesting(shownPref.get()));
  window.addEventListener("keydown", (e) => {
    if (e.code !== "KeyT" || !e.ctrlKey || !e.altKey || e.shiftKey || e.metaKey) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!e.repeat) void flip();
  }, true);
  registerCommands("testing.switch", () => [{
    id: "act:testing-switch", title: testingOn() ? "Hide the testing tools" : "Show the testing tools", section: "Actions", icon: testingOn() ? "hide" : "eye", hint: "Ctrl+Alt+T",
    keywords: "testing tools hide show players see release production toggle switch tester sandbox console", run: () => void flip(),
  }]);
}
