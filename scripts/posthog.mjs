// Asks gachamod's PostHog project for events, for scripts/reports.mjs and scripts/fix-votes.mjs. It needs a personal API key with query read
// access: GACHAMOD_POSTHOG_READ_KEY in %USERPROFILE%\.tauri\gachamod.env (or the environment). GACHAMOD_POSTHOG_HOST (the project's ingest
// host, written by npm run posthog-key) picks the US or EU server; GACHAMOD_POSTHOG_PROJECT names the project when the key sees more than one.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

function env() {
  const out = { ...process.env };
  for (const file of [path.join(os.homedir(), ".tauri", "gachamod.env"), path.resolve(".env")]) {
    if (!fs.existsSync(file)) continue;
    for (const line of fs.readFileSync(file, "utf8").split(/\r?\n/)) {
      const m = /^\s*([A-Z_]+)\s*=\s*(.*?)\s*$/.exec(line);
      if (m && !process.env[m[1]]) out[m[1]] = m[2].replace(/^["']|["']$/g, "");
    }
  }
  return out;
}

/** The rows a HogQL query gives. Throws what is missing or what PostHog answered. */
export async function ask(query) {
  const e = env();
  const key = e.GACHAMOD_POSTHOG_READ_KEY;
  if (!key) throw new Error("No GACHAMOD_POSTHOG_READ_KEY. Make a personal API key in PostHog (Settings, Personal API keys, scope query:read and project:read) and add GACHAMOD_POSTHOG_READ_KEY=<key> to %USERPROFILE%\\.tauri\\gachamod.env");
  const ingest = e.GACHAMOD_POSTHOG_HOST || "https://us.i.posthog.com";
  const host = e.GACHAMOD_POSTHOG_API_HOST ?? ingest.replace("://us.i.", "://us.").replace("://eu.i.", "://eu.");
  const auth = { Authorization: `Bearer ${key}`, "Content-Type": "application/json" };
  let project = e.GACHAMOD_POSTHOG_PROJECT;
  if (!project) {
    const r = await fetch(`${host}/api/projects/@current/`, { headers: auth });
    if (!r.ok) throw new Error(`PostHog answered ${r.status} for the project. Check the key's scopes, or set GACHAMOD_POSTHOG_PROJECT`);
    project = (await r.json()).id;
  }
  const r = await fetch(`${host}/api/projects/${project}/query/`, { method: "POST", headers: auth, body: JSON.stringify({ query: { kind: "HogQLQuery", query } }) });
  if (!r.ok) throw new Error(`PostHog answered ${r.status}: ${(await r.text()).slice(0, 300)}`);
  return (await r.json()).results ?? [];
}
