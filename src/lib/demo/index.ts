// Demo backend for running the UI in a plain browser (npm run dev, no Tauri): every command has a handler answering
// with believable data from demo/db.ts. Each area keeps its handlers in its own file and registers them here.
// GameBanana calls are real even in the demo (the API allows CORS). Owner: skeleton.
import { inTauri, registerDemo } from "../tauri";
import { registerAccountDemo } from "./account";
import { registerAiDemo } from "./ai";
import { registerCodeDemo } from "./code";
import { registerDragDemo } from "./drag";
import { registerExtensionsDemo } from "./extensions";
import { registerIngameDemo } from "./ingame";
import { registerKeylistDemo } from "./keylist";
import { demoDb } from "./db";
import { registerLibraryDemo } from "./library";
import { registerNestingDemo } from "./nesting";
import { registerMigrateDemo } from "./migrate";
import { registerModtoolsDemo } from "./modtools";
import { registerOnlineDemo } from "./online";
import { registerOtherKeysDemo } from "./otherkeys";
import { registerReportDemo } from "./report";
import { installSlow } from "./slow";
import { registerStorageDemo } from "./storage";
import { registerSystemDemo } from "./system";

export function installDemo() {
  if (inTauri()) return;
  installSlow();
  registerDemo({
    app_info: () => ({ name: "gachamod", version: "0.1.0-demo" }),
    startup_opened: () => [],
    app_show: () => undefined,
    app_close: () => undefined,
    app_tray_words: () => undefined,
    settings_get: ({ key }) => demoDb.settings.get(String(key)) ?? null,
    settings_set: ({ key, value }) => { demoDb.settings.set(String(key), String(value)); },
    open_path: () => undefined,
    reveal_path: () => undefined,
    open_url: ({ url }) => { window.open(String(url), "_blank", "noopener"); },
    backup_restore: ({ id }) => ({ id: `${String(id)}-before`, game: "", modId: "", modDir: "", files: [], created: [], label: "", at: Math.floor(Date.now() / 1000) }),
    backup_list: () => [],
    // where Windows' file dialog would open: closed without a pick
    demo_dialog: () => null,
  });
  registerSystemDemo();
  registerLibraryDemo();
  registerNestingDemo();
  registerModtoolsDemo();
  registerMigrateDemo();
  registerOnlineDemo();
  registerAiDemo();
  registerIngameDemo();
  registerKeylistDemo();
  registerOtherKeysDemo();
  registerExtensionsDemo();
  registerReportDemo();
  registerStorageDemo();
  registerAccountDemo();
  registerDragDemo();
  registerCodeDemo();
}
