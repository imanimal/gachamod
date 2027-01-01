// Puts a file on a GitHub release that is out without ever taking the one people download from away first.
// `gh release upload --clobber` deletes the old file, then uploads: on 2026-12-31 the upload failed in between, and the download was gone
// until somebody put it back. Here the new file goes up beside the old one as new-<name>, GitHub's checksum of it is compared with the
// file, and then the two change names, which takes a moment. Whatever fails, the file that was there stays or comes back.
import { createHash } from "node:crypto";
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

const TRIES = 3;

/**
 * @param gh runs the GitHub CLI: (args) => ({ ok, out })
 * @returns whether the release has exactly this file under its own name now
 */
export async function putFile({ gh, repo, tag, file, say = console.log, wait = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
  const name = basename(file), digest = `sha256:${createHash("sha256").update(readFileSync(file)).digest("hex")}`;
  const list = () => { const r = gh(["release", "view", tag, "-R", repo, "--json", "assets"]); return r.ok ? JSON.parse(r.out).assets : null; };
  const path = (a) => a.apiUrl.replace("https://api.github.com/", "");
  const drop = (a) => gh(["api", "-X", "DELETE", path(a)]).ok;
  const call = (a, to) => gh(["api", "-X", "PATCH", path(a), "-f", `name=${to}`]).ok;
  // an error can come after it has worked: the list decides
  const named = async (a, to) => call(a, to) || call(a, to) || (await look())?.(to)?.apiUrl === a.apiUrl;
  const good = (a) => a?.state === "uploaded" && a.digest === digest;
  // what the release has under a name, asked again when GitHub doesn't answer: null when it never did
  const look = async () => { for (let i = 0; i < TRIES; i++) { const l = list(); if (l) return (n) => l.find((a) => a.name === n); await wait(3000); } return null; };

  let at = await look();
  if (!at) { say(`${name}: GitHub didn't say what the release has.`); return false; }
  if (!good(at(name))) {
    const dir = mkdtempSync(join(tmpdir(), "gachamod-release-")), spare = `new-${name}`;
    try {
      copyFileSync(file, join(dir, spare));
      for (let i = 1; !good(at(spare)); i++) {
        if (i > TRIES) { say(`${name}: didn't arrive whole in ${TRIES} tries.`); return false; }
        if (i > 1) { say(`${name}: trying again.`); await wait(5000); }
        if (at(spare)) drop(at(spare));
        // its own word on how that went doesn't count: it has said "already exists" about a file that had just arrived
        gh(["release", "upload", tag, join(dir, spare), "-R", repo]);
        at = (await look()) ?? (() => undefined);
      }
    } finally { rmSync(dir, { recursive: true, force: true }); }
    const was = at(name), aside = `old-${name}`;
    if (was) {
      if (at(aside)) drop(at(aside));
      if (!(await named(was, aside))) { say(`${name}: the one that is out couldn't be moved aside, so it stays.`); return false; }
    }
    if (!(await named(at(spare), name))) {
      const back = was && await named(was, name);
      say(`${name}: the new one couldn't take its place. ${!was ? "There was none before." : back ? "The one before is back." : `THE DOWNLOAD IS MISSING: rename ${aside} back to ${name} on the release's page.`}`);
      return false;
    }
    at = await look();
    if (!good(at?.(name))) { say(`${name}: GitHub doesn't list it the way it was sent. Look at the release's page.`); return false; }
  }
  // the one before, also from a run that stopped half way
  for (const n of [`old-${name}`, `new-${name}`]) if (at(n)) drop(at(n));
  say(`${name} is up and checked.`);
  return true;
}
