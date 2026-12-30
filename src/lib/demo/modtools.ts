// Demo handlers for the MODTOOLS area's commands (lib/api/modtools.ts). Owner: MODTOOLS area.
// Keys and options are made up from each mod's name, so every mod in the demo library has something to show.
import aurora from "../../../crates/gacha-core/data/folders/aurora.json";
import eous from "../../../crates/gacha-core/data/folders/eous.json";
import fairy from "../../../crates/gacha-core/data/folders/fairy.json";
import gmm from "../../../crates/gacha-core/data/folders/gmm.json";
import imm from "../../../crates/gacha-core/data/folders/imm.json";
import jasm from "../../../crates/gacha-core/data/folders/jasm.json";
import moddeck from "../../../crates/gacha-core/data/folders/moddeck.json";
import peaky from "../../../crates/gacha-core/data/folders/peaky.json";
import silverium from "../../../crates/gacha-core/data/folders/silverium.json";
import xxmm from "../../../crates/gacha-core/data/folders/xxmm.json";
import { call, demoEmit, registerDemo } from "../tauri";
import { demoBroughtIn, demoCount, demoDb, demoHas, demoId, demoNow, demoWait, versionPicks } from "./db";
import { demoCrowd, demoHistory, demoNoteFix, demoPutAway, demoQuestion, demoRestored, demoRuns, demoVote, demoVotes, problemsAsked } from "./fixlog";
import { demoLog, onDemoReset, firstScenario, scenario } from "./scenario";
import { demoChanged } from "./system";
import type {
  Backup, ClashKey, ConflictGroup, DrawRef, ExportPlan, FixAll, FixInfo, FixerFile, FixerQuestion, FixerRequest, FixerRun, ModHealthRow, ExportRequest, HashHit, ImmInfo, NrmmInfo, ImportOptions, ImportResult, IniOutline, KeyBinding,
  FolderPlan, FolderRow, KeyClash, KeyEdit, KeyEntry, KeyLine, KeyMove, KeyTarget, ModEntry, ModInspect, ModKeys, ModProblems, OnScreenAll, OnScreenMod, PackFiles, PackPreview, PackPreviewMod, PreviewGame, PreviewProfile, ProblemFix, GoesOff, PackUndo, Profile,
  MergedInfo, ModMesh, NumpadMove, SplitResult, VarInfo, VarValue, ToolLink,
} from "../api";
import { queue } from "../api/online";
import { bindingLabel } from "../../screens/modtools/keyNames";

const saved = new Map<string, string>();
const savedKey = (game: string, id: string, ini: string, v: string) => `${game}|${id}|${ini}|${v}`;
const fail = (kind: string, message: string) => { throw { kind, message }; };

const modsOf = (game: string): ModEntry[] => demoCrowd(game);
const findMod = (game: string, id: string) => modsOf(game).find((m) => m.id === id) ?? fail("invalid", "That's no longer there. It may have just been removed");
const iniOf = (m: ModEntry) => `${m.name.replace(/[^\w ]+/g, "").trim().replace(/\s+/g, "") || "Mod"}.ini`;

/** A small number from a string, so each mod gets the same made-up insides every time. */
function seed(s: string): number { let h = 7; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h; }
/** The demo mods of a game that are merges of three outfits (for the test console). */
export const demoMergedMods = (game: string): ModEntry[] => modsOf(game).filter((m) => seed(m.name) % 5 === 0);

function demoInspect(game: string, id: string): ModInspect {
  const m = findMod(game, id);
  const ini = iniOf(m);
  const n = seed(m.name);
  const cur = (v: string, d: string) => saved.get(savedKey(game, id, ini, v)) ?? d;
  const key = (section: string, keys: string[], labels: string[], kind: string, vars: KeyBinding["vars"], back: string | null = null): KeyBinding =>
    ({ ini, section, key: keys[0]!, label: labels[0]!, keys, labels, back, kind, vars, condition: "$active == 1" });
  const keys: KeyBinding[] = [
    key("KeyJacket", ["ctrl alt VK_J", "XB_Y"], ["Ctrl+Alt+J", "Pad Y"], "toggle", [{ var: "jacket", values: ["0"] }]),
    key("KeyColor", ["ctrl alt VK_C"], ["Ctrl+Alt+C"], "cycle", [{ var: "color", values: ["0", "1", "2", "3"] }], "Ctrl+Alt+X"),
  ];
  const vars: VarInfo[] = [
    { ini, var: "jacket", persist: true, default: "1", current: cur("jacket", "1"), values: ["0", "1"], label: "Jacket", kind: "switch" },
    { ini, var: "color", persist: true, default: "0", current: cur("color", "0"), values: ["0", "1", "2", "3"], label: "Color", kind: "list" },
  ];
  // every fifth mod is a merge of three outfits (GIMI's merge script)
  const merged: MergedInfo | null = n % 5 === 0 ? {
    ini: "merged.ini", var: "swapvar", copyFiles: n % 2 ? 2 : 0, copyBytes: n % 2 ? 6_291_456 : 0,
    blocked: scenario().blockedSplit ? `${m.character ?? "Raiden"} Kimono sits in the mod's main folder, so it can't be a separate mod` : null,
    variants: ["Regular", "Kimono", "Swimsuit"].map((v, i) => ({ value: String(i), name: `${m.character ?? "Raiden"} ${v}`, ini: `${m.character ?? "Raiden"} ${v}/DISABLED${v}.ini` })),
  } : null;
  if (merged) {
    keys.push({ ...key("KeySwap", ["5"], ["5"], "cycle", [{ var: "swapvar", values: ["0", "1", "2"] }]), ini: "merged.ini" });
    vars.push({ ini: "merged.ini", var: "swapvar", persist: true, default: "0", current: saved.get(savedKey(game, id, "merged.ini", "swapvar")) ?? "0",
      values: ["0", "1", "2"], label: "Swap", kind: "list", names: Object.fromEntries(merged.variants.map((v) => [v.value, v.name])) });
  }
  if (n % 3 === 0) {
    keys.push(key("KeyHair", ["VK_NUMPAD1"], ["Num 1"], "cycle", [{ var: "hairvar", values: ["0", "1", "2", "3", "4", "5", "6"] }]));
    vars.push({ ini, var: "hairvar", persist: true, default: "0", current: cur("hairvar", "0"), values: ["0", "1", "2", "3", "4", "5", "6"], label: "Hair", kind: "list" });
  }
  const others = modsOf(game).filter((o) => o.id !== m.id && o.enabled && o.character && o.character === m.character);
  return {
    modId: m.id, inis: [ini], keys, vars, hashCount: 14 + (n % 20),
    conflicts: m.enabled ? others.slice(0, 2).map((o) => {
      const shared = 6 + (seed(o.name) % 9);
      return { modId: o.id, name: o.name, shared, parts: DEMO_PARTS.slice(0, shared) };
    }) : [],
    problems: demoLint(game).filter((x) => x.modId === m.id).flatMap((x) => x.problems),
    readmes: [["readme.txt", `${m.name}\n\nCtrl+Alt+J takes the jacket off and puts it back.\nCtrl+Alt+C changes the colour (4 colours).\n\nPress F10 in game after changing files.`]],
    merged,
  };
}

const DEMO_PARTS = ["Body.IB (2b8f6ab0)", "BodyA.Diffuse (4e5c1d9a)", "BodyA.LightMap (7a1b9c3e)", "BodyA.MaterialMap (9f00a2d1)",
  "BodyA.NormalMap (c3d4e5f6)", "Hair.IB (d2e81f04)", "HairA.Diffuse (e0b7c6a5)", "HairA.LightMap (f1a2b3c4)", "Face.IB (11aa22bb)",
  "FaceA.Diffuse (33cc44dd)", "Extras.IB (55ee66ff)", "Weapon.IB (0a1b2c3d)", "Weapon.Diffuse (5e6f7a8b)", "Weapon.NormalMap (93cd04ef)",
  "Blend (a0b1c2d3)"];

function demoConflicts(game: string): ConflictGroup[] {
  if (problemsAsked !== null && problemsAsked < 2) return [];
  const on = modsOf(game).filter((m) => m.enabled);
  const pool = on.length >= 4 ? on : modsOf(game);
  if (pool.length < 2) return [];
  const all: ConflictGroup[] = [{
    mods: pool.slice(0, 2).map((m) => ({ modId: m.id, name: m.name, shared: 8, parts: DEMO_PARTS.slice(0, 8) })),
    hashes: ["2b8f6ab0", "4e5c1d9a", "7a1b9c3e", "9f00a2d1", "c3d4e5f6", "d2e81f04", "e0b7c6a5", "f1a2b3c4"],
    character: pool[0]!.character && pool[0]!.character === pool[1]!.character ? pool[0]!.character : null,
  }];
  if (pool.length >= 4) {
    all.push({ mods: pool.slice(2, 4).map((m) => ({ modId: m.id, name: m.name, shared: 3, parts: ["Weapon.IB (0a1b2c3d)", "Weapon.Diffuse (5e6f7a8b)", "Weapon.NormalMap (93cd04ef)"] })), hashes: ["0a1b2c3d", "5e6f7a8b", "93cd04ef"], character: null });
  }
  return all
    .filter((g) => !conflictDropped.has(`${game}|${groupKey(g.mods.map((m) => m.modId))}`))
    .map((g) => ({ ...g, ignored: conflictIgnored.has(`${game}|${groupKey(g.mods.map((m) => m.modId))}`) }));
}

// Conflicts ignored or taken out of a mod in the demo: "<game>|<mod ids>". Undo (backup_restore) puts a taken one back.
const groupKey = (ids: string[]) => [...ids].sort().join("+");
const conflictIgnored = new Set<string>();
const conflictDropped = new Set<string>();
const conflictBackups = new Map<string, string>();

// Fixes made in the demo: "<game>|<modId>". Undo (backup_restore) takes one back out.
const lintFixed = new Set<string>();
const lintBackups = new Map<string, string>();

function demoLint(game: string): ModProblems[] {
  const list = modsOf(game);
  const out: ModProblems[] = [];
  if (problemsAsked !== null && problemsAsked < 2) return out;
  const add = (m: ModEntry | undefined, problems: ModProblems["problems"]) => {
    if (m && !lintFixed.has(`${game}|${m.id}`)) out.push({ modId: m.id, name: m.name, enabled: m.enabled, source: m.source, problems });
  };
  // .pak mods have no inis: what is wrong with their sets, and versions of one thing (gacha-core paks/checks.rs)
  if (game === "sp" || game === "nte") {
    if (list[1]) {
      const pick = (what: string, sets: string[]) => {
        const now = versionPicks.get(`${game}|${list[1]!.id}`), all = now && sets.includes(now) ? [now, ...sets.filter((s) => s !== now)] : sets;
        const own = all.map((s) => s.slice(s.lastIndexOf("/") + 1)), first = own[0]!, names = own.length === 2 ? own.join(" and ") : `${own.slice(0, -1).join(", ")}, and ${own.at(-1)}`;
        return { kind: "versions", severity: all[0] === now ? "info" : "warn", ini: null,
          detail: all[0] === now ? `This mod has ${all.length} versions of the same thing: ${names}. You picked ${first}` : `This mod has ${all.length} versions of the same thing, and only one can show: ${names}. The game gets ${first} until you pick one`,
          fix: { kind: "version", ini: all[0]!, from: null, to: what, inis: all } };
      };
      add(list[1], [pick("outfit", ["0 - Main/Coat_P", "0 - Main/Coat_NoMask_P"]), pick("weapon", ["1 - Sword/Sword_Long_P", "1 - Sword/Sword_Big_P", "1 - Sword/Sword_Small_P"])]);
    }
    add(list[3], [{ kind: "cut_off", severity: "bad", ini: null, detail: "Coat_P.ucas is only partly there, so the game can't load this mod. Install it again", fix: null }]);
    return out;
  }
  add(list[1], [{
    kind: "missing_file", severity: "warn", ini: "merged.ini",
    detail: `merged.ini needs ./Regular/BodyRemapBlend.buf, which isn't in the mod folder. ${game === "gi" ? "Only the remap for another model of the character (a skin, or the Raiden boss) uses it" : "Only another look of this character uses it, and the usual look is fine"}`,
    fix: { kind: "point", ini: "merged.ini", from: ".\\Regular\\BodyRemapBlend.buf", to: ".\\RegularOutfit\\BodyRemapBlend.buf", inis: [] },
  }]);
  const v = ["1/Variant.ini", "2/Variant.ini", "3/Variant.ini"];
  add(list[2], [{
    kind: "overlap", severity: "bad", ini: v[0]!,
    detail: `${v[0]}, ${v[1]}, and ${v[2]} change the same parts of the model, so they draw over each other in game. Keep one of them on`,
    fix: { kind: "keep", ini: v[0]!, from: null, to: null, inis: v },
  }]);
  // backups a fixer left beside the inis, which the game loads too
  for (const m of [list[6], list[7]]) {
    const old = m && [`BACKUP_1759892772.${iniOf(m)}`, `RABBITFXBACKUP_${iniOf(m)}`].slice(m === list[6] ? 0 : 1);
    if (old) add(m, [{ kind: "old_copy", severity: "warn", ini: old[0]!,
      detail: old.length > 1 ? `${old.join(" and ")} are old copies that the game loads too, so the mod gets drawn twice or the keys clash`
        : `${old[0]} is an old copy of ${iniOf(m)}, and the game loads both, so the mod gets drawn twice or the keys clash`,
      fix: { kind: "copies", ini: old[0]!, from: null, to: null, inis: old } }]);
  }
  if (list[3]) add(list[3], [{ kind: "missing_file", detail: `${iniOf(list[3])} needs Textures/Face.dds, which isn't in the mod folder, so that part can look wrong in game`, ini: iniOf(list[3]), severity: "warn", fix: null }]);
  if (scenario().newChecks) {
    if (list[5]) add(list[5], [{ kind: "duplicate_library", severity: "bad", ini: "ORFix.ini",
      detail: "ORFix.ini is a copy of ORFix, which the loader already loads from Core\\GIMI\\Libraries. Two copies of a library break the mods that use it. Turn this copy off",
      fix: { kind: "off", ini: "ORFix.ini", from: null, to: null, inis: [] } }]);
    if (list[7]) add(list[7], [{ kind: "bad_key", severity: "warn", ini: iniOf(list[7]), detail: `[KeySwapBracelet] in ${iniOf(list[7])} uses the key "_", which the loader can't read, so the toggle does nothing`,
      fix: { kind: "key", ini: iniOf(list[7]), from: "_", to: "VK_OEM_MINUS", inis: ["KeySwapBracelet"] } }]);
    // XXMI brings Genshin's own, the other games' RabbitFX has a page on GameBanana (modtools/libraries.ts)
    const lib = game === "gi" ? "TexFX" : "RabbitFX";
    if (list[8]) add(list[8], [{ kind: "missing_library", severity: "warn", ini: iniOf(list[8]),
      detail: `${iniOf(list[8])} uses ${lib}, which isn't installed, so the parts of the mod that use it don't work`,
      fix: { kind: "find", ini: iniOf(list[8]), from: null, to: lib, inis: [] } }]);
    if (list[9]) add(list[9], [{ kind: "global_trigger", severity: "warn", ini: iniOf(list[9]),
      detail: `The mod costs FPS everywhere in the game, not only while the model is on screen. [ShaderRegexBody] in ${iniOf(list[9])} runs CheckTextureOverride on ps-t0 for every matching shader`, fix: null }]);
  }
  // `?problems=300`: the copies of the demo's mods each have one of four things wrong
  for (const [i, m] of list.entries()) {
    if (!m.id.includes("x")) continue;
    const ini = iniOf(m);
    add(m, i % 4 === 0 ? [{ kind: "missing_file", severity: "warn", ini, detail: `${ini} needs Textures/Body.dds, which isn't in the mod folder, so that part can look wrong in game`, fix: { kind: "point", ini, from: "Body.dds", to: "Textures/Body.dds", inis: [] } }]
      : i % 4 === 1 ? [{ kind: "open_if", severity: "warn", ini, detail: `[CommandListBody] in ${ini} has an if that never ends, so the loader ignores the condition and hidden parts show`, fix: { kind: "endif", ini, from: null, to: null, inis: [] } }]
      : i % 4 === 2 ? [{ kind: "bad_ini", severity: "bad", ini, detail: `${ini} is empty, so the game loads nothing from this mod`, fix: null }]
      : [{ kind: "global_trigger", severity: "warn", ini, detail: `The mod costs FPS everywhere in the game, not only while the model is on screen. [ShaderRegexBody] in ${ini} runs CheckTextureOverride on ps-t0 for every matching shader`, fix: null }]);
  }
  if (list[9]) add(list[9], [{ kind: "open_if", severity: "warn", ini: iniOf(list[9]), detail: `[CommandListBody] in ${iniOf(list[9])} has an if that never ends, so the loader ignores the condition and hidden parts show`,
    fix: { kind: "endif", ini: iniOf(list[9]), from: null, to: null, inis: [] } }]);
  if (list[4]) {
    // a Genshin mod that sets textures by slot and never calls ORFix: one click adds the call (lint_fix drops it)
    const orfix = game === "gi" && scenario().newChecks;
    add(list[4], [
      { kind: "no_key", detail: `[KeySwap] in ${iniOf(list[4])} has no key line, so it does nothing`, ini: iniOf(list[4]), severity: "info", fix: null },
      ...(orfix ? [{ kind: "missing_orfix", severity: "warn", ini: iniOf(list[4]),
        detail: `Outlines and reflections of the mod can show the wrong colors in game. ${iniOf(list[4])} sets the textures of TextureOverrideBody and TextureOverrideHead by slot, and nothing in the mod calls ORFix. A fix adds the call`,
        fix: { kind: "orfix", ini: iniOf(list[4]), from: null, to: null, inis: [iniOf(list[4])] } }] : []),
    ]);
  }
  return out;
}

// Mod fixes: the 6th mod of each game uses outdated hashes gachamod swaps, the 7th needs a fixer it can't run.
const fixDone = new Set<string>();
/** Mods a demo fixer ran on and left broken. */
const fixTried = new Map<string, { tool: string; at: number; changed: number }>();
const fixBackups = new Map<string, string>();
/** Fixers "downloaded" in the demo, per game. */
const fixerFiles = new Map<string, FixerFile[]>();
/** Fixers the player said yes to in the demo: "<game>|<fileId>". */
const fixerYes = new Set<string>();
const FIXERS: Record<string, { version: string; tool: ToolLink }> = {
  zzz: { version: "2.5", tool: { name: "ZZZ Mod Fixer", url: "https://github.com/Vonksdesu/ZZZ-Mod-Fixer", by: "Vonksdesu" } },
  ww: { version: "3.5", tool: { name: "Wuwa Mod Fixer", url: "https://github.com/Moonholder/Wuwa_Mod_Fixer", by: "Moonholder", support: "https://ko-fi.com/moonholder" } },
  hsr: { version: "2.3", tool: { name: "Another v3.3 HSR Fix", url: "https://gamebanana.com/tools/19559", by: "petrascyll" } },
  gi: { version: "4.3", tool: { name: "Fix All Character Mods", url: "https://gamebanana.com/tools/16433", by: "SilentNightSound, Gustav0_", support: "https://ko-fi.com/silentnightsound" } },
};

function demoHealth(game: string): ModHealthRow[] {
  const f = FIXERS[game];
  if (!f || problemsAsked === 0) return [];
  const list = modsOf(game);
  const out: ModHealthRow[] = [];
  const broken = list[5], stuck = list[6], old = list[7], remade = list[8];
  const who = (m: ModEntry) => m.character ?? "the character";
  const needs = (m: ModEntry) => `A free program, ${f.tool.name}, may repair it for ${who(m)}'s ${f.version} change`;
  // Star Rail's swaps come from the assets history nobody checked against a fixer, and no fixer run has been checked on
  // a real mod (fixes.rs `reviewed`), so those show as possible fixes
  const more = { needsAuthor: false, tried: null, reviewed: game !== "hsr", credits: game === "gi" ? [f.tool] : [] };
  const unchecked = { needsAuthor: false, tried: null, reviewed: false };
  if (broken) {
    out.push(fixDone.has(`${game}|${broken.id}`)
      ? { modId: broken.id, name: broken.name, enabled: broken.enabled, status: "fixed", reasons: ["gachamod swapped the outdated hashes"], since: null, tool: null, swaps: 0, ...more }
      : { modId: broken.id, name: broken.name, enabled: broken.enabled, status: "broken", reasons: [`The mod still points to ${who(broken)}'s old Body and Hair from before ${f.version}, so those parts don't show (hashes)`], since: f.version, tool: null, swaps: 3, ...more, votes: demoVotes(41, 4) });
  }
  if (problemsAsked === 1) return out;
  if (stuck) {
    out.push(fixDone.has(`${game}|${stuck.id}`)
      ? { modId: stuck.id, name: stuck.name, enabled: stuck.enabled, status: "fixed", reasons: [`${f.tool.name} fixed it`], since: null, tool: null, swaps: 0, ...more }
      : { modId: stuck.id, name: stuck.name, enabled: stuck.enabled, status: "unfixable", reasons: [needs(stuck)], since: f.version, tool: f.tool, swaps: 0, ...unchecked });
  }
  // a bigger game has one of everything: a checked fix, only a possible one, one the fixer left broken, one nobody has a
  // fix for, and one whose model changed, each on a mod without an update
  const row = (i: number, over: Partial<ModHealthRow>) => {
    const m = list[i];
    if (!m || problemsAsked === 1) return;
    out.push(fixDone.has(`${game}|${m.id}`) ? { modId: m.id, name: m.name, enabled: m.enabled, status: "fixed", reasons: ["gachamod swapped the outdated hashes"], since: null, tool: null, swaps: 0, ...more }
      : { modId: m.id, name: m.name, enabled: m.enabled, status: "broken", reasons: [`The mod still points to ${who(m)}'s old Body from before ${f.version}, so that part doesn't show (hash)`], since: f.version, tool: null, swaps: 0, ...more, ...over });
  };
  if (list.length > 21) {
    row(17, { swaps: 5, reviewed: false, votes: demoVotes(12, 33) });
    row(16, { status: "unfixable", tool: f.tool, reviewed: false, votes: demoVotes(27, 3), reasons: [needs(list[16]!)] });
    row(18, { status: "unfixable", tool: f.tool, reviewed: false, tried: { tool: f.tool.name, at: demoNow() - 86_400, changed: 2 }, reasons: [needs(list[18]!)] });
    row(11, { status: "unfixable", reviewed: false, reasons: ["The mod still points to a part from before 1.4, so that part doesn't show (hash)"], since: "1.4" });
    row(21, { status: "unfixable", tool: f.tool, reviewed: false, needsAuthor: true, reasons: [`The ${f.version} update changed ${who(list[21]!)}'s model, so this mod needs an update from the author`] });
  }
  // one the fixer finds nothing in, and one whose model the game changed
  if (old) out.push({ modId: old.id, name: old.name, enabled: old.enabled, status: "unfixable", reasons: [needs(old)], since: f.version, tool: f.tool, swaps: 0, needsAuthor: false, tried: fixTried.get(`${game}|${old.id}`) ?? null, reviewed: false });
  if (remade) out.push({ modId: remade.id, name: remade.name, enabled: remade.enabled, status: "unfixable", reasons: [`The ${f.version} update changed ${who(remade)}'s model, so this mod needs an update from the author`], since: f.version, tool: f.tool, swaps: 0, needsAuthor: true, tried: fixTried.get(`${game}|${remade.id}`) ?? null, reviewed: false });
  return out;
}

function demoHash(game: string, hash: string): HashHit[] {
  const h = hash.trim().toLowerCase().replace(/^0x/, "");
  if (!/^[0-9a-f]{1,16}$/.test(h)) fail("invalid", "That isn't a hash. Hashes look like 7a8b9c0d (8 letters and digits, 0-9 and a-f)");
  return modsOf(game).filter((_, i) => (seed(h) + i) % 5 === 0).slice(0, 3)
    .map((m) => ({ modId: m.id, name: m.name, ini: iniOf(m), section: "TextureOverrideBodyIB", enabled: m.enabled }));
}

/** Fake progress: a few pack-progress events over `ms`. */
async function fakeProgress(total: number, ms = 1600) {
  const steps = 12;
  stopPack = false;
  for (let i = 1; i <= steps && !stopPack; i++) {
    await demoWait(ms / steps);
    demoEmit("pack-progress", { done: Math.round((total * i) / steps), total });
  }
}

/** Cancel was pressed in the share or import window. */
let stopPack = false;

const immMoved = new Set<string>();
const nrmmMoved = new Set<string>();
onDemoReset(() => { immMoved.clear(); nrmmMoved.clear(); });

/** Packs saved in this demo session, by path, so opening one shows what went in. */
interface DemoPack { title: string; kind: string; files: PackFiles; parts: Array<{ game: string; mods: ModEntry[]; profiles: string[] }> }
const packs = new Map<string, DemoPack>();

const sizeOf = (m: ModEntry) => m.sizeBytes || 40_000_000;
const linkOf = (m: ModEntry) => (m.source?.site === "gamebanana" && m.source.modId > 0 ? m.source : null);

/** The mods and profile names a share request covers, per game. */
function demoPick(r: Pick<ExportRequest, "game" | "modIds" | "profileId" | "scope">): DemoPack["parts"] {
  const profilesOf = (g: string) => (demoDb.profiles.get(g) ?? []).map((p) => p.name);
  switch (r.scope) {
    case "mods": return [{ game: r.game, mods: r.modIds.map((id) => findMod(r.game, id)), profiles: [] }];
    case "profile": {
      const p = demoDb.profiles.get(r.game)?.find((x) => x.id === r.profileId);
      return [{ game: r.game, mods: modsOf(r.game).filter((m) => m.enabled), profiles: [p?.name ?? "Profile"] }];
    }
    case "game": return [{ game: r.game, mods: modsOf(r.game), profiles: profilesOf(r.game) }];
    default: return demoDb.games.filter((g) => g.shown && modsOf(g.id).length).map((g) => ({ game: g.id, mods: modsOf(g.id), profiles: profilesOf(g.id) }));
  }
}

type PlanReq = Pick<ExportRequest, "game" | "modIds" | "profileId" | "scope" | "only" | "skipProfiles" | "leave">;

/** demoPick, less the mods and profiles the request leaves out (a profile file keeps its own). */
function demoNarrow(r: PlanReq): DemoPack["parts"] {
  const parts = demoPick(r).map((p) => ({ ...p, mods: p.mods.filter((m) => !r.leave?.includes(m.id)) }));
  if (r.scope === "profile") return parts;
  const keep = (m: ModEntry) => (r.only === "on" ? m.enabled : r.only === "off" ? !m.enabled : true);
  return parts.map((p) => ({ ...p, mods: p.mods.filter(keep), profiles: r.skipProfiles ? [] : p.profiles }))
    .filter((p) => r.scope !== "all" || p.mods.length);
}

function demoPlan(r: PlanReq): ExportPlan {
  const before = demoPick(r).flatMap((p) => p.mods);
  const allProfiles = demoPick(r).reduce((s, p) => s + p.profiles.length, 0);
  const parts = demoNarrow(r);
  const mods = parts.flatMap((p) => p.mods);
  const unlinked = mods.filter((m) => !linkOf(m));
  const unlinkedSize = unlinked.reduce((s, m) => s + sizeOf(m), 0);
  const short = demoDb.games.find((g) => g.id === r.game)?.short ?? "Game";
  const title = r.scope === "all" ? "My mods" : r.scope === "game" ? `${short} mods`
    : r.scope === "profile" ? parts[0]!.profiles[0]! : mods.length === 1 ? mods[0]!.name : `${short} mods`;
  return {
    title, games: parts.map((p) => p.game), mods: mods.length, linked: mods.length - unlinked.length, unlinked: unlinked.length,
    unlinkedSize, totalSize: mods.reduce((s, m) => s + sizeOf(m), 0), profiles: parts.reduce((s, p) => s + p.profiles.length, 0),
    suggested: unlinked.length === mods.length || unlinkedSize <= 20 * 1024 * 1024 ? "unlinked" : "links",
    unlinkedNames: unlinked.slice(0, 30).map((m) => m.name),
    allOn: before.filter((m) => m.enabled).length, allOff: before.filter((m) => !m.enabled).length, allProfiles,
    links: mods.filter(linkOf).map((m) => `${m.name}${linkOf(m)!.submitter ? ` by ${linkOf(m)!.submitter}` : ""}: ${linkOf(m)!.url}`).join("\n"),
    noted: mods.filter((m) => m.favorite || m.tags.length || m.notes).length,
    list: demoNarrow({ ...r, leave: [] }).flatMap((p) => p.mods.map((m) => ({
      id: m.id, game: p.game, name: m.name, character: m.character, size: sizeOf(m), enabled: m.enabled, nsfw: m.nsfw, preview: m.preview ?? null, gbModId: linkOf(m)?.modId ?? null,
    }))),
  };
}

interface FolderNames { name: string; top?: string; none?: string; group?: string; flat?: boolean; any?: boolean; gamebanana?: boolean; games?: string[]; names?: Record<string, Record<string, string>> }
/** The core's own tables, in the order pack/folders.rs has them. */
const FOLDER_NAMES: Record<string, FolderNames> = { jasm, gmm, imm, moddeck, xxmm, eous, fairy, peaky, aurora, silverium };

function demoFolders(r: ExportRequest): FolderPlan {
  const part = demoNarrow(r)[0], to = r.to ? FOLDER_NAMES[r.to] : undefined;
  const rows = new Map<string, FolderRow>();
  for (const m of part?.mods ?? []) {
    const c = m.character, theirs = to?.names?.[r.game]?.[c ?? ""];
    const folder = to?.flat ? "" : c ? `${to?.top ? `${to.top}/` : ""}${to?.group ?? ""}${theirs ?? c}` : to ? to.none ?? "" : "Other";
    const row = rows.get(`${folder}|${c}`) ?? { character: c, folder, sure: !c || !to || !!(theirs || to.flat || to.any || to.gamebanana), mods: [] };
    row.mods.push(m.name);
    rows.set(`${folder}|${c}`, row);
  }
  return {
    managers: Object.entries(FOLDER_NAMES).filter(([, m]) => m.games?.includes(r.game) || m.names?.[r.game]).map(([id, m]) => ({ id, name: m.name })), mods: part?.mods.length ?? 0,
    rows: [...rows.values()].sort((a, b) => Number(!a.character) - Number(!b.character) || a.folder.localeCompare(b.folder)),
    size: (part?.mods ?? []).reduce((s, m) => s + sizeOf(m), 0), left: [],
  };
}

/** The sample file the demo opens when nothing was saved at that path: a link list a friend sent. */
function samplePack(many = 0): DemoPack {
  const lib = demoDb.stock.get("zzz") ?? modsOf("zzz");
  const base = lib.find(linkOf) ?? lib[0];
  // copies stand for mods the friend has and you don't: their own made-up GameBanana ids
  const copy = (m: ModEntry | undefined, patch: Partial<ModEntry>, gb: number) => (m ? [{
    ...m, id: demoId(),
    source: m.source ? { ...m.source, modId: gb, url: `https://gamebanana.com/mods/${gb}` } : null, ...patch,
  } as ModEntry] : []);
  return {
    title: "Ellen skins", kind: "profile", files: "links",
    parts: [{
      game: "zzz", profiles: ["Night out"],
      mods: [
        ...lib.filter(linkOf).slice(0, 1),
        ...copy(lib[2] ?? base, { name: "Maid outfit", character: "Ellen Joe", relPath: "Ellen Joe/Maid outfit" }, 9_900_001),
        ...copy(lib[3] ?? base, { name: "Winter coat", character: "Miyabi", relPath: "Miyabi/Winter coat", enabled: false }, 9_900_002),
        ...copy(base, { name: "Recoloured hair", character: "Ellen Joe", relPath: "Ellen Joe/Recoloured hair", source: null }, 0),
        // "31 mods.gmod" opens as a file with that many
        ...Array.from({ length: Math.max(0, many - 4) }, (_, i) => copy(lib[i % lib.length], { name: `${lib[i % lib.length]!.name} ${i + 2}`, enabled: i % 3 !== 2 }, 9_900_010 + i)).flat(),
      ],
    }],
  };
}

/** What the core says about a file for a game without a Mods folder (pack.rs check_game). */
const lacking = (name: string) => `This .gmod file is for ${name}, which isn't set up yet. Set it up in Settings, then open the file again`;

function demoPackInspect(path: string): PackPreview {
  const pack = packs.get(path) ?? samplePack(Number(/(\d+) mods/.exec(path)?.[1] ?? 0));
  let index = 0;
  const mods: PackPreviewMod[] = [];
  const profiles: PreviewProfile[] = [];
  const games: PreviewGame[] = [];
  for (const part of pack.parts) {
    const g = demoDb.games.find((x) => x.id === part.game);
    const lib = modsOf(part.game);
    for (const m of part.mods) {
      const link = linkOf(m);
      const inside = pack.files === "files" || (pack.files === "unlinked" && !link);
      mods.push({
        index: index++, game: part.game, name: m.name, character: m.character, relPath: m.relPath.replace(/(^|\/)DISABLED[ _-]*/gi, "$1"),
        size: inside ? sizeOf(m) : 0, enabled: m.enabled,
        existing: lib.find((l) => l.id === m.id || (link && l.source?.modId === link.modId))?.id ?? null,
        preview: m.preview ?? null,
        how: inside ? "inside" : link ? "download" : "missing", gbModId: link?.modId ?? null, fileId: link?.fileId ?? null, url: link?.url ?? null,
      });
    }
    part.profiles.forEach((name, i) => profiles.push({
      game: part.game, name, icon: i === 0 ? "icon:moon" : null, color: i === 0 ? "#7a5cff" : null, description: null, active: i === 0, mods: part.mods.length,
    }));
    games.push({ game: part.game, name: g?.name ?? part.game, ready: !!g?.modsDir, note: g?.modsDir ? null : lacking(g?.name ?? part.game), mods: part.mods.length, profiles: part.profiles.length });
  }
  if (!games.some((g) => g.ready)) throw { kind: "not_set_up", message: lacking(games[0]?.name ?? "") };
  const inside = mods.filter((m) => m.how === "inside");
  return {
    path, manifestOk: true, format: 2, game: pack.parts[0]?.game ?? "zzz", kind: pack.kind, title: pack.title, createdAt: demoNow() - 3600 * 5,
    mods, profile: profiles.length === 1 ? profiles[0]! : null, profiles, games,
    totalSize: inside.reduce((s, m) => s + m.size, 0),
  };
}

async function demoPackImport(path: string, opts: ImportOptions): Promise<ImportResult> {
  const p = demoPackInspect(path);
  const ready = new Set(p.games.filter((g) => g.ready).map((g) => g.game));
  const chosen = p.mods.filter((m) => ready.has(m.game) && (opts.only.length === 0 || opts.only.includes(m.index)));
  await fakeProgress(chosen.filter((m) => m.how === "inside").reduce((s, m) => s + m.size, 0) || 1, 900);
  const res: ImportResult = { added: [], replaced: [], skipped: 0, profileId: null, profiles: [], queued: 0, missing: [], notes: [], stopped: stopPack, on: [], offer: null, turnedOff: [], undo: [] };
  const undo: DemoPackUndo = { game: p.game, mods: [], replaced: [], made: [], links: [], mods0: modsOf(p.game).slice(), profiles0: demoDb.profiles.get(p.game)?.slice() ?? [] };
  for (const m of stopPack ? chosen.slice(0, 1) : chosen) {
    if (m.how === "missing") { res.missing.push(m.name); continue; }
    if (m.existing && opts.onExisting === "skip") { res.skipped++; continue; }
    const replaces = m.existing && opts.onExisting === "replace" ? m.existing : null;
    if (m.how === "download") {
      await queue.add({
        game: m.game, gbModId: m.gbModId!, fileId: 0, url: m.url ?? "", fileName: `${m.name}.zip`, size: m.size,
        meta: { name: m.name, character: m.character, replaces, source: { site: "gamebanana", modId: m.gbModId!, fileId: null, url: m.url ?? "", submitter: null, fileName: null, remoteUpdated: null } },
      });
      res.queued++;
      undo.links.push(m.gbModId!);
      continue;
    }
    if (replaces) { res.replaced.push(replaces); continue; }
    const list = modsOf(m.game).slice();
    const base = list.find((x) => x.id === m.existing) ?? list[0];
    if (!base) continue;
    const id = demoId();
    list.push({ ...base, id, name: m.name, character: m.character, relPath: m.relPath, folder: m.relPath.split("/").pop() ?? m.name, enabled: false, installedAt: demoNow(), conflicts: 0, updateAvailable: false });
    demoDb.mods.set(m.game, list);
    res.added.push(id);
    if (m.enabled) res.on.push(id);
    undo.mods.push(id);
  }
  const list = demoDb.profiles.get(p.game) ?? [];
  const make = opts.into.kind === "file" ? p.profiles.map((x) => x.name) : opts.into.kind === "new" ? [opts.into.name] : [];
  const made = make.map((name, i) => ({ ...list[0]!, id: (Date.now() % 100000) + i, name, active: false, modCount: chosen.filter((m) => m.enabled).length, icon: null, color: null, banner: null, description: null, hotkey: null }));
  demoDb.profiles.set(p.game, [...list, ...made]);
  res.profiles = undo.made = made.map((x) => x.id);
  const to = list.find((x) => opts.into.kind === "profile" && x.id === opts.into.id);
  if (to?.active) {
    const off = new Set(demoGoesOff(path, opts).mods), on = new Set(res.on.splice(0));
    demoDb.mods.set(p.game, modsOf(p.game).map((m) => (on.has(m.id) ? { ...m, enabled: true } : m.enabled && off.has(m.name) ? { ...m, enabled: false } : m)));
    res.turnedOff = [...off];
  } else res.offer = to?.id ?? res.profiles[0] ?? null;
  if (opts.switch && res.offer !== null) { await call("profile_activate", { id: res.offer }); res.profileId = res.offer; res.offer = null; }
  res.undo = [undo];
  return res;
}

type DemoPackUndo = PackUndo & { links: number[]; mods0: ModEntry[]; profiles0: Profile[] };

async function demoPackUndo(list: DemoPackUndo[]): Promise<string[]> {
  await demoWait(400);
  for (const u of list) { demoDb.mods.set(u.game, u.mods0); demoDb.profiles.set(u.game, u.profiles0); }
  const { items } = await queue.get();
  for (const i of items) if (list.some((u) => u.links.includes(i.req.gbModId))) await queue.remove(i.id).catch(() => {});
  return [];
}

/** The mods on for the same characters as the picked ones; ones that still download make it "up to". */
function demoGoesOff(path: string, opts: ImportOptions): GoesOff {
  const p = demoPackInspect(path);
  const coming = p.mods.filter((m) => m.enabled && (!opts.only.length || opts.only.includes(m.index)) && m.how !== "missing");
  const here = new Set(coming.map((m) => m.existing));
  const off = modsOf(p.game).filter((m) => m.enabled && !m.parent && !here.has(m.id) && coming.some((c) => c.character && c.character === m.character));
  return { mods: off.map((m) => m.name), upTo: off.length > 0 && coming.some((c) => c.how === "download") };
}

// ── keys ──
// Each mod gets two or three key sections like real character mods (a toggle with a pad binding, a cycle with a
// back key, sometimes a numpad key). Some mods already gate their keys themselves, UI mods have no character, and
// a few have nothing that draws, so every state of "only while on screen" shows up somewhere.

interface DemoKeys { keys: KeyEntry[]; onScreen: string }
const keyState = new Map<string, DemoKeys>();
const snapshots = new Map<string, { at: string; state: string }>();
const keyAt = (game: string, id: string) => `${game}|${id}`;

function demoLine(field: string, index: number, value: string): KeyLine {
  return { field, index, value, label: bindingLabel(value), original: null, originalLabel: null, off: false, pad: /^XB/i.test(value.trim()) };
}

function demoKeysOf(game: string, id: string): DemoKeys {
  const at = keyAt(game, id);
  const have = keyState.get(at);
  if (have) return have;
  const m = findMod(game, id);
  const ini = iniOf(m);
  const n = seed(m.name);
  const letter = ["J", "K", "H", "U", "J"][n % 5]!;
  const ui = /\b(ui|hud|menu|reshade|shader)\b/i.test(m.name);
  const entry = (section: string, name: string, kind: string, vars: KeyEntry["vars"], lines: KeyLine[]): KeyEntry =>
    ({ ini, section, kind, name, vars, condition: null, lines, off: false, onScreen: false });
  const keys: KeyEntry[] = ui ? [
    entry("KeyHideHud", "Hide hud", "toggle", [{ var: "hide_hud", values: ["0", "1"] }], [demoLine("key", 0, "no_modifiers VK_F6")]),
  ] : [
    entry("KeyJacket", "Jacket", "toggle", [{ var: "jacket", values: ["0", "1"] }], [demoLine("key", 0, `ctrl alt VK_${letter}`), demoLine("key", 1, "XB_LEFT_SHOULDER XB_Y")]),
    entry("KeyColor", "Color", "cycle", [{ var: "color", values: ["0", "1", "2", "3"] }], [demoLine("key", 0, "ctrl alt VK_C"), demoLine("back", 0, "ctrl alt VK_X")]),
  ];
  if (!ui && n % 3 === 0) keys.push(entry("KeyHair", "Hair", "cycle", [{ var: "hairvar", values: ["0", "1", "2", "3", "4", "5", "6"] }], [demoLine("key", 0, "VK_NUMPAD1")]));
  let onScreen = ui ? "global" : n % 4 === 1 ? "own" : n % 7 === 2 ? "cant" : "off";
  if (onScreen === "own") keys.forEach((k) => { k.condition = "$active == 1"; k.onScreen = true; });
  const s = { keys, onScreen };
  keyState.set(at, s);
  return s;
}

const NOTES: Record<string, string> = {
  own: "This mod's toggles already turn off while the character isn't on screen",
  cant: "gachamod couldn't tell which part of the mod draws the character",
  global: "This mod doesn't draw a character, so the toggles work everywhere",
};

/** A demo mod's keys as they are now (the demo key list shows the same ones, so a rebind there shows here too). */
export function demoModKeys(game: string, id: string): ModKeys {
  const s = demoKeysOf(game, id);
  const m = findMod(game, id);
  return {
    modId: id, inis: [iniOf(m)], keys: s.keys, onScreen: s.onScreen, onScreenNote: NOTES[s.onScreen] ?? null,
    changed: s.keys.some((k) => k.lines.some((l) => l.off || l.original !== null)),
  };
}

/** Change a mod's demo keys with a "backup" that puts the state from before back. */
function demoEdit(game: string, id: string, label: string, change: (s: DemoKeys) => void): KeyEdit {
  const s = demoKeysOf(game, id);
  const before = JSON.stringify(s);
  change(s);
  const changed = JSON.stringify(s) !== before;
  const note = demoDb.games.find((g) => g.id === game)?.running ? "Press F10 in game to load the change" : null;
  if (!changed) return { keys: demoModKeys(game, id), backup: null, note };
  const bid = `keys-${demoId()}`;
  snapshots.set(bid, { at: keyAt(game, id), state: before });
  const m = findMod(game, id);
  const backup: Backup = { id: bid, game, modId: id, modDir: m.path, files: [iniOf(m)], created: [], label, at: demoNow() };
  return { keys: demoModKeys(game, id), backup, note };
}

const DEMO_COMBO = (v: string) => v.toLowerCase().split(/\s+/).filter((t) => t && !t.startsWith("no_")).sort().join(" ");

function demoClashes(game: string): KeyClash[] {
  if (problemsAsked !== null && problemsAsked < 2) return [];
  const lines: Array<{ combo: string; key: ClashKey }> = [];
  for (const m of modsOf(game).filter((x) => x.enabled)) {
    const k = demoModKeys(game, m.id);
    for (const e of k.keys.filter((x) => !x.off)) {
      for (const l of e.lines.filter((x) => !x.off)) {
        lines.push({ combo: DEMO_COMBO(l.value), key: {
          modId: m.id, name: m.name, character: m.character, ini: e.ini, section: e.section, field: l.field, index: l.index,
          value: l.value, label: l.label, what: e.name, onScreen: e.onScreen, fixable: k.onScreen === "off", moves: false, to: null, toLabel: null,
        } });
      }
    }
  }
  // as the backend sorts them (keys.rs find_clashes): what waiting ends, and what only another key ends
  const same = (a: ClashKey, b: ClashKey) => a.character !== null && a.character === b.character, waits = (k: ClashKey) => k.onScreen || k.fixable;
  const out: KeyClash[] = [], used = new Set(lines.map((l) => l.combo));
  for (const combo of used) {
    const all = lines.filter((l) => l.combo === combo).map((l) => l.key);
    for (const fix of ["check", "key"] as const) {
      const hit = (a: ClashKey, b: ClashKey) => a.modId !== b.modId && (same(a, b) || !a.onScreen || !b.onScreen) && (!same(a, b) && waits(a) && waits(b)) === (fix === "check");
      const here = all.filter((k) => all.some((o) => hit(k, o)));
      if (!here.length) continue;
      const bad = here.filter((k) => (fix === "check" ? !k.onScreen : !waits(k) || here.some((o) => hit(k, o) && same(k, o))));
      const kept = here.filter((k) => !bad.includes(k)), named = new Set(bad.map((k) => k.modId));
      const others = [...new Map(kept.filter((k) => !named.has(k.modId)).map((k) => [k.modId, { modId: k.modId, name: k.name }])).values()];
      const keys = bad.map((k) => {
        if (fix === "check" || !kept.some((o) => hit(k, o))) { kept.push(k); return k; }
        const to = /\bXB/.test(k.value) ? null : NUMPAD_TO.find((v) => !used.has(DEMO_COMBO(v))) ?? null;
        if (to) used.add(DEMO_COMBO(to));
        return { ...k, moves: true, to, toLabel: to && bindingLabel(to) };
      });
      out.push({ label: all[0]!.label, keys, others, fix });
    }
  }
  return out.sort((a, b) => b.keys.length - a.keys.length || a.label.localeCompare(b.label));
}

const NUMPAD_TO = [...["ctrl", "shift", "alt"].flatMap((m) => [8, 9, 11, 7].map((f) => `${m} VK_F${f}`)).filter((v) => v !== "alt VK_F9"), "VK_F8", "VK_F9", "VK_F11"];

/** The demo's number pad lines, each with the next function key the mod doesn't use, in the pad's order. */
function demoNumpad(game: string, id: string): Array<NumpadMove & { value: string | null }> {
  const keys = demoKeysOf(game, id).keys;
  const used = new Set(keys.flatMap((k) => k.lines.map((l) => DEMO_COMBO(l.value))));
  const free = NUMPAD_TO.filter((v) => !used.has(DEMO_COMBO(v)));
  const pad = keys.flatMap((k) => k.lines.filter((l) => !l.off && /NUMPAD\d/i.test(l.value)).map((l) => ({ k, l })));
  pad.sort((a, b) => a.l.label.localeCompare(b.l.label));
  return pad.map(({ k, l }, n) => {
    const value = free[n] ?? null;
    return { ini: k.ini, section: k.section, field: l.field, index: l.index, label: l.label, value, to: value === null ? null : bindingLabel(value) };
  });
}

function gate(s: DemoKeys, on: boolean) {
  s.onScreen = on ? "on" : "off";
  for (const k of s.keys) k.onScreen = on;
}

/** What a demo fixer does to one mod. */
async function demoFixerRun(game: unknown, fileId: unknown, modId: unknown): Promise<FixerRun> {
    if (!fixerYes.has(`${game}|${fileId}`)) fail("ask_first", "gachamod hasn't asked you about this fixer yet, so it didn't run. Try again");
    await demoWait(1600);
    const g = String(game);
    const m = findMod(g, String(modId));
    const tool = (fixerFiles.get(g) ?? []).find((x) => x.fileId === fileId)?.tool ?? "The fixer";
    const key = `${g}|${m.id}`;
    const list = modsOf(g);
    if (m.id === list[7]?.id || m.id === list[8]?.id) {
      // the fixer finds nothing it knows in these two
      fixTried.set(key, { tool, at: demoNow(), changed: 0 });
      demoNoteFix(g, m, `Ran ${tool} on ${m.name}`, null, [], tool);
      return { modId: m.id, name: m.name, changed: 0, stopped: false, output: "0 files updated", backup: null };
    }
    fixDone.add(key);
    const bid = `fix-${demoId()}`;
    fixBackups.set(bid, key);
    demoNoteFix(g, m, `Ran ${tool} on ${m.name}`, bid, [iniOf(m), "Body.buf"], tool);
    return { modId: m.id, name: m.name, changed: 2, stopped: false, output: "Done",
      backup: { id: bid, game: g, modId: m.id, modDir: m.path, files: [iniOf(m)], created: [], label: `Ran ${tool} on ${m.name}`, at: demoNow() } };
}

export function registerModtoolsDemo() {
  for (const game of demoDb.mods.keys()) demoCrowd(game);
  if (!demoDb.settings.has("fixes.runs")) demoDb.settings.set("fixes.runs", demoRuns());
  registerDemo({
    keys_list: async ({ game, id }) => { await demoWait(120); return demoModKeys(String(game), String(id)); },
    keys_rebind: async ({ game, id, target, binding }) => {
      await demoWait(140);
      const t = target as KeyTarget;
      const b = String(binding).trim();
      const keysOnly = b.split(/\s+/).filter((x) => !["ctrl", "alt", "shift", "windows"].includes(x.toLowerCase()));
      if (!keysOnly.length) fail("invalid", "Pick a key. Ctrl, Alt, or Shift alone can't be a key");
      if (keysOnly.length === 1 && keysOnly[0]!.toUpperCase() === "VK_F10") fail("invalid", "F10 reloads mods in game, so a mod can't use it. Pick another key");
      const m = findMod(String(game), String(id));
      const e = demoKeysOf(String(game), String(id)).keys.find((k) => k.section === t.section);
      const l = e?.lines.find((x) => x.field === t.field && x.index === t.index) ?? fail("invalid", `[${t.section}] isn't in the mod any more. Open it again`);
      if (l.off) fail("invalid", "Turn the key on before changing it");
      const old = l.label;
      return demoEdit(String(game), String(id), `Changed ${old} to ${bindingLabel(b)} in ${m.name}`, () => {
        const back = l.original !== null && DEMO_COMBO(l.original) === DEMO_COMBO(b);
        if (!back && l.original === null && DEMO_COMBO(l.value) !== DEMO_COMBO(b)) { l.original = l.value; l.originalLabel = l.label; }
        l.value = back ? l.original! : b;
        l.label = bindingLabel(l.value);
        if (back) { l.original = null; l.originalLabel = null; }
      });
    },
    keys_rebind_many: async ({ game, id, moves }) => {
      await demoWait(140);
      const list = moves as KeyMove[], m = findMod(String(game), String(id));
      return demoEdit(String(game), String(id), `Changed ${list.length} keys in ${m.name}`, (s) => {
        for (const { target: at, binding } of list) {
          const l = s.keys.find((k) => k.section === at.section)?.lines.find((x) => x.field === at.field && x.index === at.index);
          if (!l) continue;
          if (l.original === null) { l.original = l.value; l.originalLabel = l.label; }
          l.value = binding;
          l.label = bindingLabel(binding);
        }
      });
    },
    keys_numpad: async ({ game, id }) => { await demoWait(120); return demoNumpad(String(game), String(id)); },
    keys_numpad_move: async ({ game, id }) => {
      await demoWait(140);
      const m = findMod(String(game), String(id));
      const moves = demoNumpad(String(game), String(id));
      return demoEdit(String(game), String(id), `Moved the number pad keys of ${m.name}`, (s) => {
        for (const move of moves) {
          if (move.value === null) continue;
          const l = s.keys.find((k) => k.section === move.section)?.lines.find((x) => x.field === move.field && x.index === move.index);
          if (!l) continue;
          if (l.original === null) { l.original = l.value; l.originalLabel = l.label; }
          l.value = move.value;
          l.label = bindingLabel(l.value);
        }
      });
    },
    keys_set_off: async ({ game, id, section, off }) => {
      await demoWait(120);
      const m = findMod(String(game), String(id));
      return demoEdit(String(game), String(id), `${off ? "Turned off" : "Turned on"} a toggle of ${m.name}`, (s) => {
        const e = s.keys.find((k) => k.section === section);
        if (!e) return;
        e.off = !!off;
        e.lines.forEach((l) => { l.off = !!off; });
      });
    },
    keys_put_back: async ({ game, id }) => {
      await demoWait(140);
      const m = findMod(String(game), String(id));
      const at = keyAt(String(game), String(id));
      return demoEdit(String(game), String(id), `Put back the original files of ${m.name}`, (s) => {
        // the keys the mod came with, made fresh
        keyState.delete(at);
        const fresh = demoKeysOf(String(game), String(id));
        keyState.set(at, s);
        s.keys = fresh.keys;
        s.onScreen = fresh.onScreen;
      });
    },
    keys_on_screen: async ({ game, id, on, draw }) => {
      await demoWait(180);
      const m = findMod(String(game), String(id));
      const s = demoKeysOf(String(game), String(id));
      if (on && s.onScreen === "own") return { keys: demoModKeys(String(game), String(id)), backup: null, note: "This mod already does this itself" };
      if (on && s.onScreen === "global") return { keys: demoModKeys(String(game), String(id)), backup: null, note: NOTES.global };
      if (on && s.onScreen === "cant" && !(draw as DrawRef[] | null)?.length) fail("invalid", `gachamod couldn't tell which part of ${m.name} draws the character`);
      return demoEdit(String(game), String(id), on ? `Toggles of ${m.name} work only while on screen` : `Toggles of ${m.name} work any time again`, (x) => gate(x, !!on));
    },
    keys_on_screen_all: async ({ game, on }): Promise<OnScreenAll> => {
      await demoWait(500);
      const out: OnScreenAll = { changed: [], skipped: [], already: 0 };
      for (const m of modsOf(String(game))) {
        const s = demoKeysOf(String(game), m.id);
        if (on && s.onScreen === "cant") { out.skipped.push({ modId: m.id, name: m.name, reason: "gachamod couldn't tell which part draws the character" }); continue; }
        if (on ? s.onScreen !== "off" : s.onScreen !== "on") { out.already++; continue; }
        const r = demoEdit(String(game), m.id, on ? `Toggles of ${m.name} work only while on screen` : `Toggles of ${m.name} work any time again`, (x) => gate(x, !!on));
        if (r.backup) out.changed.push({ modId: m.id, name: m.name, backup: r.backup });
      }
      return out;
    },
    keys_on_screen_mods: async ({ game }): Promise<OnScreenMod[]> => {
      await demoWait(200);
      return modsOf(String(game))
        .filter((m) => { const s = keyState.get(keyAt(String(game), m.id)); return s?.onScreen === "on" || s?.onScreen === "partial"; })
        .map((m) => ({ modId: m.id, name: m.name, character: m.character, enabled: m.enabled, partial: keyState.get(keyAt(String(game), m.id))!.onScreen === "partial" }))
        .sort((a, b) => a.name.localeCompare(b.name));
    },
    keys_clashes: async ({ game }) => { await demoWait(260); return demoClashes(String(game)); },
    keys_outline: async ({ game, id }): Promise<IniOutline[]> => {
      await demoWait(120);
      const m = findMod(String(game), String(id));
      const ini = iniOf(m);
      const base = ini.replace(/\.ini$/, "");
      return [{
        ini, namespace: null, keys: demoKeysOf(String(game), String(id)).keys.map((k) => k.section),
        sections: [
          { section: `TextureOverride${base}Body`, lines: ["hash = 1a2b3c4d", "match_first_index = 0", "ib = Resource" + base + "BodyIB"] },
          { section: `TextureOverride${base}Face`, lines: ["hash = 5e6f7a8b", "ps-t0 = Resource" + base + "FaceDiffuse"] },
          { section: `TextureOverride${base}Weapon`, lines: ["hash = 9c0d1e2f", "handling = skip", "drawindexed = auto"] },
        ],
      }];
    },
    // the keys edits above undo through their own snapshots; any other backup id answers like the shared handler
    backup_restore: ({ id }) => {
      const swapped = fixBackups.get(String(id));
      if (swapped) {
        if (fixDone.has(swapped)) fixDone.delete(swapped); else fixDone.add(swapped);
        const bid = `fix-${demoId()}`;
        fixBackups.set(bid, swapped);
        demoRestored(String(id), bid);
        const [game, modId] = swapped.split("|") as [string, string];
        return { id: bid, game, modId, modDir: "", files: [], created: [], label: "", at: demoNow() };
      }
      const dropped = conflictBackups.get(String(id));
      if (dropped) {
        if (conflictDropped.has(dropped)) conflictDropped.delete(dropped); else conflictDropped.add(dropped);
        const bid = `conflict-${demoId()}`;
        conflictBackups.set(bid, dropped);
        return { id: bid, game: dropped.split("|")[0]!, modId: "", modDir: "", files: [], created: [], label: "", at: demoNow() };
      }
      const fixed = lintBackups.get(String(id));
      if (fixed) {
        if (lintFixed.has(fixed)) lintFixed.delete(fixed); else lintFixed.add(fixed);
        const bid = `lint-${demoId()}`;
        lintBackups.set(bid, fixed);
        demoRestored(String(id), bid);
        const [game, modId] = fixed.split("|") as [string, string];
        return { id: bid, game, modId, modDir: "", files: [], created: [], label: "", at: demoNow() };
      }
      const snap = snapshots.get(String(id));
      // one from before this page load, in the history only
      const bidOld = `old-back-${demoId()}`;
      if (!snap && demoRestored(String(id), bidOld)) return { id: bidOld, game: "", modId: "", modDir: "", files: [], created: [], label: "", at: demoNow() };
      if (!snap) return { id: `${String(id)}-before`, game: "", modId: "", modDir: "", files: [], created: [], label: "", at: demoNow() };
      const [game, modId] = snap.at.split("|") as [string, string];
      const now = keyState.get(snap.at);
      const bid = `keys-${demoId()}`;
      if (now) snapshots.set(bid, { at: snap.at, state: JSON.stringify(now) });
      keyState.set(snap.at, JSON.parse(snap.state) as DemoKeys);
      return { id: bid, game, modId, modDir: "", files: [], created: [], label: "", at: demoNow() };
    },
  });
  registerDemo({
    mod_inspect: async ({ game, id }) => { await demoWait(160); return demoInspect(String(game), String(id)); },
    mod_mesh: async ({ game, id }) => {
      await demoWait(400);
      const m = modsOf(String(game)).find((x) => x.id === id);
      if (m && m.iniCount === 0) fail("invalid", "This mod doesn't draw a model gachamod can read (it may only change textures or effects)");
      return demoMesh();
    },
    mod_set_var: async ({ game, id, value }) => {
      await demoWait(120);
      if (demoDb.games.find((g) => g.id === game)?.running) fail("conflict", "Close the game first. It overwrites saved options when it closes");
      const m = findMod(String(game), String(id));
      const v = value as VarValue;
      saved.set(savedKey(String(game), m.id, v.ini, v.var), v.value);
    },
    conflicts_scan: async ({ game }) => { await demoCount("conflicts_scan", (demoDb.mods.get(String(game)) ?? []).length, 260); return demoConflicts(String(game)); },
    conflict_ignore: async ({ game, ids, on }) => {
      await demoWait(120);
      const key = `${String(game)}|${groupKey(ids as string[])}`;
      if (on) conflictIgnored.add(key); else conflictIgnored.delete(key);
    },
    conflict_ignore_groups: async ({ game, groups, on }) => {
      await demoWait(120);
      for (const ids of groups as string[][]) {
        const key = `${String(game)}|${groupKey(ids)}`;
        if (on) conflictIgnored.add(key); else conflictIgnored.delete(key);
      }
    },
    conflict_drop: async ({ game, id, hashes }) => {
      await demoWait(220);
      const m = findMod(String(game), String(id));
      const g = demoConflicts(String(game)).find((x) => x.mods.some((r) => r.modId === m.id));
      if (!g) fail("invalid", `${m.name} no longer changes those parts. Check again`);
      const key = `${String(game)}|${groupKey(g!.mods.map((r) => r.modId))}`;
      conflictDropped.add(key);
      const bid = `conflict-${demoId()}`;
      conflictBackups.set(bid, key);
      const n = (hashes as string[]).length;
      return { id: bid, game: String(game), modId: m.id, modDir: m.path, files: ["mod.ini"], created: [], label: `Took ${n === 1 ? "1 shared part" : `${n} shared parts`} out of ${m.name}`, at: demoNow() };
    },
    lint_scan: async ({ game }) => { await demoCount("lint_scan", (demoDb.mods.get(String(game)) ?? []).length, 300); return demoLint(String(game)).map((m) => ({ ...m, votes: { point: demoVotes(130, 9) } })); },
    lint_fix: async ({ game, id, fix }) => {
      await demoWait(220);
      const m = findMod(String(game), String(id));
      const f = fix as ProblemFix;
      const key = `${String(game)}|${m.id}`;
      if (lintFixed.has(key)) fail("invalid", `${m.name} changed since the last check. Check again`);
      lintFixed.add(key);
      const bid = `lint-${demoId()}`;
      lintBackups.set(bid, key);
      const label = f.kind === "keep" ? `Kept ${f.ini} on and turned off ${f.inis.length - 1} others` : f.kind === "orfix" ? `Added the ORFix call to ${f.ini}`
        : f.kind === "declare" ? `Set up the missing variables in ${f.ini}` : f.kind === "endif" ? `Closed the open if in ${f.ini}` : f.kind === "rename" ? `Gave the second sections in ${f.ini} their own names` : f.kind === "key" ? `Changed the key of [${f.inis[0]}] in ${f.ini} from ${f.from} to ${bindingLabel(f.to ?? "")}`
        : f.kind === "copies" ? (f.inis.length === 1 ? `Turned off the old copy ${f.ini}` : `Turned off ${f.inis.length} old copies`) : `${f.ini} now uses ${(f.to ?? "").replace(/\\/g, "/")}`;
      demoNoteFix(String(game), m, label, bid, f.kind === "copies" ? f.inis : [f.ini ?? ""]);
      // an ini edit needs the reload key, like the backend's: the steady line asks for it
      demoChanged(String(game));
      return { id: bid, game: String(game), modId: m.id, modDir: m.path, files: [f.ini ?? ""], created: f.kind === "copies" ? f.inis.map((i) => `DISABLED_${i}`) : [], label, at: demoNow() };
    },
    hash_lookup: async ({ game, hash }) => { await demoWait(200); return demoHash(String(game), String(hash)); },
    merged_split: async ({ game, id }): Promise<SplitResult> => {
      await demoWait(400);
      const g = String(game);
      const merged = demoInspect(g, String(id)).merged;
      const m = findMod(g, String(id));
      if (!merged) fail("invalid", `${m.name} isn't a merged mod`);
      if (merged!.blocked) fail("invalid", merged!.blocked!);
      const value = saved.get(savedKey(g, m.id, "merged.ini", "swapvar")) ?? "0";
      const on = merged!.variants.find((v) => v.value === value) ?? merged!.variants[0]!;
      return {
        backup: { id: `split-${demoId()}`, game: g, modId: `${m.id}-split`, modDir: m.path, files: ["merged.ini", ".gachamod.json"], created: [], label: `Split ${m.name} into ${merged!.variants.length} mods`, at: demoNow() },
        mods: merged!.variants.map((v) => v.name), on: m.enabled ? on.name : null, copiedFiles: merged!.copyFiles, copiedBytes: merged!.copyBytes, notes: [],
      };
    },
    fixes_info: async ({ game }): Promise<FixInfo> => {
      await demoWait(80);
      const f = FIXERS[String(game)];
      return {
        game: String(game), currentVersion: f ? "3.3" : "", pairs: f ? 778 : 0,
        sources: f ? [{ id: "demo", name: f.tool.name, author: f.tool.by ?? "", support: f.tool.support, url: f.tool.url, license: "MIT", checked: "2026-11-13", used: "data and rules", reviewed: game === "hsr" ? "" : "The fixer's own data, taken as it is", tested: "" }] : [],
        fixer: f?.tool ?? null,
        credits: game === "ef" ? [{ name: "EFMI - Version 1.1 Fix", url: "https://gamebanana.com/tools/22185", by: "Gustav0_", support: "https://ko-fi.com/gustav0_" }] : f && game === "gi" ? [f.tool] : [],
      };
    },
    fixes_health: async ({ game }) => { await demoCount("fixes_health", (demoDb.mods.get(String(game)) ?? []).length, 240); return demoHealth(String(game)); },
    fixes_apply: async ({ game, ids }): Promise<FixAll> => {
      await demoWait(400);
      const g = String(game);
      const out: FixAll = { changed: [], skipped: [] };
      for (const row of demoHealth(g).filter((r) => (ids as string[]).includes(r.modId))) {
        const m = findMod(g, row.modId);
        if (m.noAutoFix && (ids as string[]).length > 1) { out.skipped.push({ modId: m.id, name: m.name, reason: "Excluded from automatic fixes" }); continue; }
        if (row.status === "unfixable") { out.skipped.push({ modId: m.id, name: m.name, reason: row.reasons[0] ?? "" }); continue; }
        if (row.status !== "broken") continue;
        await demoWait(120);
        const key = `${g}|${m.id}`;
        fixDone.add(key);
        const bid = `fix-${demoId()}`;
        fixBackups.set(bid, key);
        const label = `Fixed ${m.name} for the game update (${row.swaps} hashes)`;
        demoNoteFix(g, m, label, bid, [iniOf(m)]);
        out.changed.push({ modId: m.id, name: m.name, backup: { id: bid, game: g, modId: m.id, modDir: m.path, files: [iniOf(m)], created: [], label, at: demoNow() } });
      }
      // one reload for the whole batch, asked for by the steady line, never pressed
      if (out.changed.length) demoChanged(g);
      return out;
    },
    fixes_history: async ({ game }) => { await demoCount("fixes_history", 40, 200); return demoHistory(String(game)); },
    fixes_vote: async ({ game, id, works }) => { await demoWait(60); demoVote(String(game), Number(id), works as boolean | null); },
    fixes_question: async ({ game, id }) => { await demoWait(60); return demoQuestion(String(game), String(id)); },
    fixes_question_close: ({ game, id }) => { demoPutAway(String(game), Number(id)); },
    fixes_facts: async ({ game, id }) => {
      await demoWait(300);
      const m = demoHistory(String(game)).find((x) => x.id === id) ?? fail("invalid", "That fix isn't in the history any more");
      const mod = modsOf(String(game)).find((x) => x.id === m.modId);
      return { fix: m.what.replaceAll(m.name, "the mod"), tool: m.tool, at: m.at, files: m.files, gameVersion: "3.3", modPage: mod?.source?.modId ?? null, modFile: null, hashesBefore: ["7a8b9c0d", "1f2e3d4c"], hashesAfter: ["0c1d2e3f", "99aabbcc"], hashes: [] };
    },
    fixers_list: async ({ game }) => { await demoWait(60); return fixerFiles.get(String(game)) ?? []; },
    fixers_github: async ({ game, source, tool }) => {
      await demoWait(1200);
      const name = String(tool).replace(/\s+/g, "_");
      const dir = ["%APPDATA%", "gachamod", "fixers", String(game), String(tool), name].join("\\");
      const f: FixerFile = { toolId: 0, fileId: 1000 + String(source).length, tool: String(tool), file: `${name}.exe`, dir, main: `${dir}\\${name}.exe`, at: demoNow(), source: String(source) };
      fixerFiles.set(String(game), [...(fixerFiles.get(String(game)) ?? []).filter((x) => x.fileId !== f.fileId), f]);
      return f;
    },
    fixers_remove: async ({ game, fileId }) => { fixerFiles.set(String(game), (fixerFiles.get(String(game)) ?? []).filter((x) => x.fileId !== fileId)); },
    fixers_question: async ({ game, fileId }): Promise<FixerQuestion | null> => {
      await demoWait(60);
      return fixerYes.has(`${game}|${fileId}`) ? null : { print: `${game}|${fileId}`, changed: false, admin: false, votes: demoVotes(27, 3) };
    },
    fixers_allow: async ({ print }) => { fixerYes.add(String(print)); },
    fixers_stop_waiting: async () => {},
    fixers_run: async ({ game, fileId, modId }) => demoFixerRun(game, fileId, modId),
    fixers_run_all: async ({ game, fileId, modIds, byHand }): Promise<FixerRun[]> => {
      // mods excluded from automatic fixes are left out, except the one the fix was started on
      const ids = (modIds as string[]).filter((id) => id === byHand || !findMod(String(game), id).noAutoFix);
      if (!ids.length && (modIds as string[]).length) throw new Error("Those mods are excluded from automatic fixes");
      const out: FixerRun[] = [];
      for (const modId of ids) out.push(await demoFixerRun(game, fileId, modId));
      return out;
    },
    fixers_download: async ({ game, req }) => {
      const r = req as FixerRequest;
      if (!/^https:\/\/([a-z0-9-]+\.)?gamebanana\.com\//i.test(r.url)) throw new Error("Fixers are only downloaded from GameBanana");
      await demoWait(1400);
      const dir = ["%APPDATA%", "gachamod", "fixers", String(game), r.tool, r.file.replace(/\.[^.]+$/, "")].join("\\");
      const main = /\.(exe|bat|cmd|py)$/i.test(r.file) ? `${dir}\\${r.file}` : `${dir}\\fix.exe`;
      const f: FixerFile = { toolId: r.toolId, fileId: r.fileId, tool: r.tool, file: r.file, dir, main, at: demoNow() };
      fixerFiles.set(String(game), [...(fixerFiles.get(String(game)) ?? []).filter((x) => x.fileId !== r.fileId), f]);
      return f;
    },
    pack_plan: async ({ req }) => { await demoWait(200); return demoPlan(req as ExportRequest); },
    pack_folders: async ({ req }) => { await demoWait(200); return demoFolders(req as ExportRequest); },
    pack_export: async ({ req }) => {
      const r = req as ExportRequest;
      if (r.files === "zip" || r.files === "folder") {
        const { size, mods } = demoFolders(r);
        await fakeProgress(size, 2400);
        if (stopPack) fail("cancelled", "Cancelled");
        return { path: r.dest, size: Math.round(size * 0.8), mods, links: 0, inside: mods, profiles: 0 };
      }
      const files: PackFiles = (r.files || "files") as PackFiles;
      const plan = demoPlan(r);
      if (!plan.mods) fail("invalid", "There are no mods to export. Pick at least one");
      const inside = files === "files" ? plan.totalSize : files === "unlinked" ? plan.unlinkedSize : 0;
      await fakeProgress(inside || 1, inside ? 1600 : 500);
      if (stopPack) fail("cancelled", "Cancelled");
      packs.set(r.dest, { title: r.title || plan.title, kind: r.scope, files, parts: demoNarrow(r) });
      const linkBytes = Math.max(2048, plan.mods * 700 + plan.profiles * 400);
      const links = files === "files" ? 0 : plan.linked;
      return { path: r.dest, size: linkBytes + Math.round(inside * 0.8), mods: plan.mods, links, inside: plan.mods - links - (files === "links" ? plan.unlinked : 0), profiles: plan.profiles };
    },
    pack_inspect: async ({ path }) => { await demoWait(300); return demoPackInspect(String(path)); },
    pack_import: ({ path, opts }) => demoPackImport(String(path), opts as ImportOptions),
    pack_goes_off: async ({ path, opts }) => { await demoWait(150); return demoGoesOff(String(path), opts as ImportOptions); },
    pack_undo: ({ undo }) => demoPackUndo(undo as DemoPackUndo[]),
    pack_stop: () => { stopPack = true; },
    pack_copy: async () => { await demoWait(120); },
    pack_code_make: async ({ req, copy }) => {
      await demoWait(200);
      const p = demoPlan(req as ExportRequest);
      const code = `GM1-eJy${"Demo0share1code".repeat(8)}`;
      // the pane a demo runs in may refuse the clipboard
      if (copy) await navigator.clipboard.writeText(code).catch(() => {});
      return { code, mods: p.linked, unlinked: p.unlinked, unlinkedNames: p.unlinkedNames.slice(0, 4), profiles: p.profiles };
    },
    pack_code_open: async () => { await demoWait(150); return "C:\\Users\\Player\\Downloads\\Ellen skins.gmod"; },
    imm_detect: async (): Promise<ImmInfo> => {
      await demoWait(150);
      return {
        found: scenario().imm || !firstScenario, dir: "%LOCALAPPDATA%\\Integrated Mod Manager (IMM)",
        games: [
          { game: "zzz", config: "configZZ.json", mods: 23, enabled: 9, withSource: 18 },
          { game: "gi", config: "configGI.json", mods: 7, enabled: 3, withSource: 7 },
        ].map((g) => (firstScenario ? { ...g, mods: demoHas(g.game, "imm").length } : g)).filter((g) => scenario().imm && !immMoved.has(g.game)),
        running: false,
      };
    },
    imm_takeover: async ({ game }): Promise<ImportResult> => {
      await demoWait(1400);
      immMoved.add(String(game));
      const came = demoBroughtIn(String(game), "imm");
      demoLog(`IMM takeover (${String(game)}): moved the mods to Mods/<Character>/<mod>, 2 restore points left`);
      const n = firstScenario ? came.length : game === "gi" ? 7 : 23;
      return { added: firstScenario ? came : Array.from({ length: n }, demoId), replaced: [], skipped: 0, profileId: null, profiles: [], queued: 0, missing: [], stopped: false, on: [], offer: null, turnedOff: [], undo: [], notes: [`Moved ${n} mods from Integrated Mod Manager`] };
    },
    nrmm_detect: async (): Promise<NrmmInfo> => {
      await demoWait(150);
      const games = [{ game: "zzz" as const, groups: 4, mods: firstScenario ? demoHas("zzz", "nrmm").length : 15, showing: 3 }].filter((g) => scenario().nrmm && !nrmmMoved.has(g.game));
      return { found: true, settings: "%APPDATA%\\com.aglg\\No Reload Mod Manager\\shared_preferences.json", games, running: false };
    },
    nrmm_takeover: async ({ game }): Promise<ImportResult> => {
      await demoWait(1400);
      nrmmMoved.add(String(game));
      const came = demoBroughtIn(String(game), "nrmm");
      demoLog(`NRMM takeover (${String(game)}): 4 groups, inis put back from .ini_managed_backup, _MANAGED_ sent to the trash`);
      const n = firstScenario ? came.length : 15;
      return { added: firstScenario ? came : Array.from({ length: n }, demoId), replaced: [], skipped: 0, profileId: null, profiles: [], queued: 0, missing: [], stopped: false, on: [], offer: null, turnedOff: [], undo: [], notes: [`Moved ${n} mods from No Reload Mod Manager`] };
    },
  });
}

// ── a model for the 3D view: a turned figure with a striped texture, so the viewer has something to show ──

const b64 = (a: Float32Array | Uint32Array) => {
  const u8 = new Uint8Array(a.buffer);
  let s = "";
  for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode(...u8.subarray(i, i + 0x8000));
  return btoa(s);
};

function demoMesh(): ModMesh {
  // radius and height down the figure's outline, from the feet up
  const outline: Array<[number, number]> = [[0, 0], [0.2, 0.02], [0.24, 0.32], [0.13, 0.72], [0.15, 0.95], [0.1, 1.1], [0.04, 1.2], [0.1, 1.26], [0.12, 1.36], [0.1, 1.46], [0, 1.52]];
  const seg = 48;
  const pos: number[] = [], uv: number[] = [], idx: number[] = [];
  outline.forEach(([r, y], i) => {
    for (let j = 0; j <= seg; j++) {
      const a = (j / seg) * Math.PI * 2;
      pos.push(Math.cos(a) * r, y, Math.sin(a) * r);
      uv.push(j / seg, i / (outline.length - 1));
    }
  });
  for (let i = 0; i < outline.length - 1; i++) {
    for (let j = 0; j < seg; j++) {
      const a = i * (seg + 1) + j, b = a + seg + 1;
      idx.push(a, b, a + 1, a + 1, b, b + 1);
    }
  }
  const c = document.createElement("canvas");
  c.width = c.height = 256;
  const g = c.getContext("2d");
  const bands = ["#2b2f3a", "#e8e2d6", "#c4473a", "#e8e2d6", "#3d6fb6", "#f0c9a8", "#2b2f3a"];
  if (g) bands.forEach((col, i) => { g.fillStyle = col; g.fillRect(0, (i * 256) / bands.length, 256, 256 / bands.length + 1); });
  const n = pos.length / 3;
  return {
    buffers: [{ name: "resourcedemoposition", count: n, positions: b64(new Float32Array(pos)), normals: null, uvs: b64(new Float32Array(uv)) }],
    parts: [{ name: "TextureOverrideDemoBody", buffer: 0, indices: b64(new Uint32Array(idx)), texture: 0 }],
    textures: [c.toDataURL("image/png")],
    up: "y",
    triangles: idx.length / 3,
    notes: [],
  };
}
