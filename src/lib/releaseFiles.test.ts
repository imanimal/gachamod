// scripts/release-files.mjs: a file of a release that is out is replaced without the download ever going away for longer than a rename.
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import { createHash } from "node:crypto";
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import { tmpdir } from "node:os";
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { putFile } from "../../scripts/release-files.mjs";

const dir = mkdtempSync(join(tmpdir(), "gm-release-test-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));
const sum = (text: string) => `sha256:${createHash("sha256").update(text).digest("hex")}`;
type Asset = { apiUrl: string; name: string; state: string; digest: string };
type Fault = "ok" | "fails" | "works but says it failed" | "half";

/** A release with these files. `faults`: what goes wrong, in turn, for uploads, renames and lists. */
function github(files: Record<string, string>, faults: Partial<Record<"upload" | "rename" | "list", Fault[]>> = {}) {
  let id = 0;
  const assets: Asset[] = [], add = (name: string, text: string, state = "uploaded") => void assets.push({ apiUrl: `https://api.github.com/repos/o/r/releases/assets/${++id}`, name, state, digest: sum(text) });
  for (const [n, t] of Object.entries(files)) add(n, t);
  const said: string[] = []; let missing = 0, uploads = 0;
  const next = (k: "upload" | "rename" | "list"): Fault => faults[k]?.shift() ?? "ok";
  const gh = (args: string[]) => {
    const r = ((): { ok: boolean; out: string } => {
      if (args[1] === "view") return next("list") === "ok" ? { ok: true, out: JSON.stringify({ assets }) } : { ok: false, out: "" };
      if (args[1] === "upload") {
        uploads++;
        const name = args[3]!.split(/[\\/]/).pop()!, f = next("upload");
        if (assets.some((a) => a.name === name)) return { ok: false, out: "already exists" };
        if (f !== "fails") add(name, f === "half" ? "ha" : readFileSync(args[3]!, "utf8"), f === "half" ? "starter" : "uploaded");
        return { ok: f === "ok", out: "" };
      }
      const a = assets.find((x) => x.apiUrl.endsWith(`/${args[3]!.split("/").pop()}`));
      if (!a) return { ok: false, out: "" };
      if (args[2] === "DELETE") { assets.splice(assets.indexOf(a), 1); return { ok: true, out: "" }; }
      const to = args[5]!.replace("name=", ""), f = next("rename");
      if (assets.some((x) => x !== a && x.name === to)) return { ok: false, out: "" };
      if (f !== "fails") a.name = to;
      return { ok: f === "ok", out: "" };
    })();
    // how many calls in a row the download wasn't there
    if ("setup.exe" in files && !assets.some((x) => x.name === "setup.exe")) missing++;
    return r;
  };
  const put = (name: string, text: string) => { const file = join(dir, name); writeFileSync(file, text); return putFile({ gh, repo: "o/r", tag: "v1", file, say: (t) => said.push(t), wait: async () => {} }); };
  return { put, said, has: () => Object.fromEntries(assets.map((a) => [a.name, a.digest])), missing: () => missing, uploads: () => uploads };
}

describe("putting a file on a release that is out", () => {
  it("swaps it in, and the download is away for one step only", async () => {
    const gb = github({ "setup.exe": "old", "latest.json": "4" });
    expect(await gb.put("setup.exe", "new")).toBe(true);
    expect(gb.has()).toEqual({ "setup.exe": sum("new"), "latest.json": sum("4") });
    expect(gb.missing()).toBe(1);
  });
  it("adds one that wasn't there, and leaves one that is the same alone", async () => {
    const gb = github({ "latest.json": "4" });
    expect(await gb.put("update_5.exe", "five")).toBe(true);
    expect(await gb.put("update_5.exe", "five")).toBe(true);
    expect(gb.has()).toEqual({ "latest.json": sum("4"), "update_5.exe": sum("five") });
    expect(gb.uploads()).toBe(1);
  });
  it("takes a file that arrived although GitHub said it failed (2026-12-31)", async () => {
    const gb = github({ "setup.exe": "old" }, { upload: ["works but says it failed"] });
    expect(await gb.put("setup.exe", "new")).toBe(true);
    expect(gb.uploads()).toBe(1);
  });
  it("tries again after a failed or a half upload", async () => {
    const gb = github({ "setup.exe": "old" }, { upload: ["fails", "half"] });
    expect(await gb.put("setup.exe", "new")).toBe(true);
    expect(gb.has()).toEqual({ "setup.exe": sum("new") });
  });
  it("never touches the download when the new one doesn't arrive", async () => {
    for (const how of ["fails", "half"] as const) {
      const gb = github({ "setup.exe": "old" }, { upload: [how, how, how] });
      expect(await gb.put("setup.exe", "new")).toBe(false);
      expect(gb.has()["setup.exe"]).toBe(sum("old"));
      expect(gb.missing()).toBe(0);
    }
  });
  it("puts the old one back when the new one can't take its place", async () => {
    const gb = github({ "setup.exe": "old" }, { rename: ["ok", "fails", "fails"] });
    expect(await gb.put("setup.exe", "new")).toBe(false);
    expect(gb.has()["setup.exe"]).toBe(sum("old"));
    expect(gb.said.join()).toContain("The one before is back");
  });
  it("goes by the list when a rename worked and says it failed", async () => {
    const gb = github({ "setup.exe": "old" }, { rename: ["works but says it failed", "works but says it failed", "works but says it failed", "works but says it failed"] });
    expect(await gb.put("setup.exe", "new")).toBe(true);
    expect(gb.has()).toEqual({ "setup.exe": sum("new") });
  });
  it("finishes what a run that was cut off between the two names left", async () => {
    const gb = github({ "old-setup.exe": "old", "new-setup.exe": "new" });
    expect(await gb.put("setup.exe", "new")).toBe(true);
    expect(gb.has()).toEqual({ "setup.exe": sum("new") });
    expect(gb.uploads()).toBe(0);
  });
  it("does nothing when GitHub doesn't answer", async () => {
    const gb = github({ "setup.exe": "old" }, { list: ["fails", "fails", "fails"] });
    expect(await gb.put("setup.exe", "new")).toBe(false);
    expect(gb.has()).toEqual({ "setup.exe": sum("old") });
  });
});
