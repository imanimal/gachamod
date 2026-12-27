// The command line (gachamod-cli): what the page hears from it and answers (src/cli/serve.ts), and what Settings, AI helper
// shows about it. Rust: src-tauri cli.rs. Owner: SYSTEM area.
import { call, listen } from "../tauri";

/** One thing typed: "mods off", its words, and its options by name ("game": "zzz", "yes": true). */
export interface CliAsk { id: number; verb: string; args: string[]; opts: Record<string, unknown> }
export type CliSay =
  | { say: "note"; text: string }
  | { say: "done"; text: string; data: unknown }
  /** `why`: "ask" when it needs a yes or a choice first. */
  | { say: "failed"; text: string; why: string; data: unknown };

/** `run`: the program as it's typed, with its full path. `missing`: it isn't in gachamod's folder. `guide`: the instructions
 *  for a chatbot. `onPath`: it works by name in every terminal; null where gachamod can't change that.
 *  `admin`: gachamod runs as administrator, so a terminal has to as well. */
export interface CliInfo { run: string; missing: boolean; guide: string; onPath: boolean | null; admin: boolean }

/** A backend command as the source has it, for `gachamod-cli commands`. */
export interface CliCommand { name: string; about: string; args: Array<{ name: string; type: string }> }

export const cli = {
  /** The page listens from now on. */
  ready: () => call<void>("cli_ready"),
  say: (id: number, say: CliSay) => call<void>("cli_say", { id, say }),
  info: () => call<CliInfo>("cli_info"),
  /** Put the program's folder on the user's PATH or take it off. Whether it's there now. */
  setPath: (on: boolean) => call<boolean>("cli_set_path", { on }),
  /** A terminal window with gachamod's own rights, where gachamod-cli works by name. */
  terminal: () => call<void>("cli_terminal"),
  commands: () => call<CliCommand[]>("cli_commands"),
  onAsk: (cb: (a: CliAsk) => void) => listen<CliAsk>("cli-ask", cb),
  /** Whoever asked is gone (Ctrl+C): nothing waits for the answer any more. */
  onGone: (cb: (p: { id: number }) => void) => listen<{ id: number }>("cli-gone", cb),
};
