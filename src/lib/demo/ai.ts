// Demo handlers for the AI helper's commands. Owner: SETTINGS/AI area.
import { demoEmit, registerDemo } from "../tauri";

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const fail = (message: string) => { throw { kind: "invalid", message }; };
// API keys: the browser keeps no secret, so they're only remembered until the page reloads
const keys = new Set<string>();

/** The files of the full example in the guide, as a chatbot would send them. */
async function exampleAnswer(prompt: string): Promise<string> {
  const files = Object.fromEntries([...prompt.matchAll(/^`([\w.-]+)`\n\n```\w+\n([\s\S]*?)\n```$/gm)].map((m) => [m[1]!, m[2]!]));
  return `Here it is:\n\n\`\`\`json\n${JSON.stringify({ files }, null, 1)}\n\`\`\``;
}

export function registerAiDemo() {
  registerDemo({
    // pretend the ChatGPT app and Claude Code are installed, so both kinds of chatbot show in the browser
    ai_chatbots_installed: () => ["chatgpt"],
    ai_clis: () => ["claude"],
    // the browser can't run a chatbot: write a few words, then fail the way a signed-out CLI or a busy Google does
    ai_run: async (a) => {
      const id = String(a.id);
      demoEmit("ai-chunk", { id, delta: "", reset: true });
      for (const w of ["Which ", "files ", "matter here?"]) { await wait(250); demoEmit("ai-think", { id, delta: w }); }
      for (const [on, round] of [["base.css", 1], ["kit.css", 1], ["screen.html", 2]] as const) { await wait(300); demoEmit("ai-status", { id, kind: "read", on, round }); }
      for (const w of ["Reading ", "the ", "request..."]) { await wait(300); demoEmit("ai-chunk", { id, delta: w, reset: false }); }
      await wait(600);
      // asked for an extension: the guide's own example, so making one can be seen without a chatbot
      if (String(a.prompt).startsWith("You write extensions for gachamod")) return { text: await exampleAnswer(String(a.prompt)), problem: null, error: null, resetsAt: null };
      const usage = { model: a.tool === "gemini-api" ? "gemini-flash-latest" : "claude-sonnet-demo", input: 48200, cached: 41000, output: 900, thinking: 300, context: 24500, window: 200000, turns: 3 };
      if (a.tool === "gemini-api") return { text: "Reading the request...", problem: "busy", error: "The model is overloaded. Please try again later.", resetsAt: null, usage };
      if (a.tool === "claude-api" || a.tool === "openai-api") return { text: "Reading the request...", problem: "credit", error: "The key's account has no credit left.", resetsAt: null, usage };
      return { text: "Reading the request...", problem: "signin", error: "Not signed in · Please run /login", resetsAt: null, usage };
    },
    ai_cancel: () => null,
    ai_cli_sign_in: () => null,
    ai_keys: () => [...keys],
    // any key-shaped text is accepted after a short check, like the provider would
    ai_key_set: async (a) => {
      const key = String(a.key ?? "").trim();
      if (!/^[A-Za-z0-9_-]{20,300}$/.test(key)) fail("That doesn't look like an API key. Copy the whole key again.");
      await wait(700);
      keys.add(String(a.provider));
      return null;
    },
    ai_key_remove: (a) => { keys.delete(String(a.provider)); return null; },
    // every mod is one small ini in the browser
    ai_mod_files: (a) => (a.ids as string[]).map((id) => ({
      id, more: 0,
      files: [{ path: "mod.ini", size: 2048 }, { path: "Body.buf", size: 81920 }],
      texts: [{ path: "mod.ini", text: "[TextureOverrideBody]\nhash = 1a2b3c4d\nvb1 = ResourceBody\n", cut: false, sections: ["TextureOverrideBody"] }],
    })),
  });
}
