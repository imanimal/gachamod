// Takes the package out of a chatbot's answer: one JSON object { files: { path: text } }, with or without code fences and
// words around it. Everything else is strict, and the files are checked by the backend like any package's.
// Owner: EXTENSIONS area.
import { t } from "../../lib/i18n";
import { ReplyError } from "./reply";

/** The places an answer's JSON can be: each fenced block, then everything from the first brace to the last. */
function candidates(text: string): string[] {
  const out = [...text.matchAll(/^[ \t]*(`{3,}|~{3,})[^\n]*\n([\s\S]*?)\n[ \t]*\1[ \t]*$/gm)].map((m) => m[2]!.trim());
  const a = text.indexOf("{"), b = text.lastIndexOf("}");
  if (a >= 0 && b > a) out.push(text.slice(a, b + 1));
  return out.filter((s) => s.startsWith("{"));
}

/** Why `JSON.parse` failed, with the text around the spot: a chatbot fixes what it's shown. */
function reason(json: string, e: unknown): string {
  const msg = e instanceof Error ? e.message : String(e);
  const at = Number(/position (\d+)/.exec(msg)?.[1] ?? NaN);
  return Number.isFinite(at) ? `${msg}: ${JSON.stringify(json.slice(Math.max(0, at - 40), at + 40))}` : msg;
}

export function parseExtensionReply(text: string): Record<string, string> {
  const found = candidates(text);
  let why: string | null = null;
  for (const json of found) {
    let v: unknown;
    try { v = JSON.parse(json); } catch (e) { why ??= reason(json, e); continue; }
    if (v && typeof v === "object" && "files" in v) return filesOf(v);
  }
  if (why && /unterminated|unexpected end/i.test(why)) throw new ReplyError(t("The answer stops partway. Ask for the whole JSON again."));
  if (why) throw new ReplyError(t("The answer isn't valid JSON: {error}", { error: why }));
  throw new ReplyError(t("There's no JSON with \"files\" in the answer."));
}

function filesOf(v: object): Record<string, string> {
  const extra = Object.keys(v).filter((k) => k !== "files");
  if (extra.length) throw new ReplyError(t("The answer has fields that weren't asked for: {fields}.", { fields: extra.join(", ") }));
  const files = (v as { files: unknown }).files;
  if (!files || typeof files !== "object" || Array.isArray(files)) throw new ReplyError(t("\"files\" should be an object with each file's path and text."));
  const out: Record<string, string> = {};
  for (const [name, text] of Object.entries(files)) {
    if (typeof text === "string") out[name] = text;
    // a manifest written as JSON instead of as text says the same
    else if (/\.json$/i.test(name) && text && typeof text === "object") out[name] = JSON.stringify(text, null, 2);
    else throw new ReplyError(t("\"{file}\" should be the file's text.", { file: name }));
  }
  return out;
}
