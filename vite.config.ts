/// <reference types="vitest/config" />
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { themeScope } from "./src/styles/themeScope.ts";
import { themeGate } from "./src/styles/themeGate.ts";
import { unfoldIsSubjects } from "./src/styles/unfoldIs.ts";

// Dev server only: docs/gamebanana/posts.html sends its edited script here, and this writes it into that file. The
// page sends the script it loaded too, so a file changed on disk since then is refused instead of overwritten.
// The repo has no Node types, so the request and fs get the few types used here.
type Request = { method?: string; headers: Record<string, string | undefined>; setEncoding(e: string): void; on(event: string, f: (chunk: string) => void): void };
type Fs = { readFile(path: string, encoding: "utf8"): Promise<string>; writeFile(path: string, data: string): Promise<void> };
const FS = "node:fs/promises";

function savePosts(): Plugin {
  return {
    name: "save-posts",
    apply: "serve",
    configureServer(server) {
      const file = `${server.config.root}/docs/gamebanana/posts.html`;
      server.middlewares.use("/__docs/save-posts", (incoming, res) => {
        const req = incoming as unknown as Request;
        const reply = (status: number, text: string) => {
          res.statusCode = status;
          res.setHeader("Content-Type", "text/plain; charset=utf-8");
          res.setHeader("X-Posts-Save", "1");
          res.end(text);
        };
        const origin = req.headers.origin;
        if (req.method !== "POST" || !req.headers["content-type"]?.startsWith("application/json")) return reply(405, "Send the script as JSON in a POST.");
        if (origin && origin.replace(/^https?:\/\//, "") !== req.headers.host) return reply(403, "Only the page on this server can save.");
        let body = "";
        req.setEncoding("utf8");
        req.on("data", (chunk: string) => { body += chunk; });
        req.on("end", async () => {
          try {
            const { old, next } = JSON.parse(body) as { old?: unknown; next?: unknown };
            if (typeof old !== "string" || typeof next !== "string" || /<\/script/i.test(next)) return reply(400, "Bad script.");
            const { readFile, writeFile }: Fs = await import(/* @vite-ignore */ FS);
            const text = await readFile(file, "utf8");
            const m = /(<script id="posts">)([\s\S]*?)(<\/script>)/.exec(text);
            if (!m) return reply(500, "posts.html has no <script id=\"posts\">.");
            if (m[2].replace(/\r\n/g, "\n") !== old) return reply(409, "posts.html changed on disk.");
            const script = text.includes("\r\n") ? next.replace(/\n/g, "\r\n") : next;
            await writeFile(file, text.slice(0, m.index) + m[1] + script + m[3] + text.slice(m.index + m[0].length));
            reply(200, "Saved");
          } catch (e) {
            reply(500, String(e));
          }
        });
      });
    },
  };
}

const env = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env;

// Tauri expects a fixed port and does not want the screen cleared.
export default defineConfig({
  plugins: [react(), savePosts()],
  clearScreen: false,
  // GACHAMOD_DEV_STILL (scripts/dev-admin.ps1): a change waits for the next refresh instead of reloading a window in use
  server: { port: 1420, strictPort: true, hmr: env?.GACHAMOD_DEV_STILL ? false : undefined, watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**", "**/work/**", "**/site/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  css: { postcss: { plugins: [unfoldIsSubjects(), themeScope(), themeGate()] } },
  build: { target: "es2022", sourcemap: false },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
});
