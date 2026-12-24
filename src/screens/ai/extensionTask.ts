// The "extension" task: an extension for gachamod from what the player says. The prompt is the whole guide for making one
// (docs/extensions.md, bundled) and the shape of the answer: every file of the package in one JSON object. The backend
// checks the answer with the code that checks any package (gacha-core extensions/made.rs), so what's wrong goes back to
// the chatbot in its words. Changing one sends its files as they are and what was asked for so far. With the AI helper
// turned off the same window copies the prompt and takes the answer, and asks no chatbot by itself.
// Owner: EXTENSIONS area.
import { extensions as api, type ExtManifest, type InstalledExt } from "../../lib/api";
import { accountState } from "../../lib/account";
import type { AiTask } from "../../lib/ai";
import { extensionsNow, extName, makeExtension, setExtensionEnabled } from "../../lib/extensions";
import { agreedKeys } from "../../lib/extensionPerms";
import { gameName } from "../../lib/games";
import { t } from "../../lib/i18n";
import { allGames, currentGame, go } from "../../lib/store";
import { toast } from "../../ui/toast";
import { parseExtensionReply } from "./extensionReply";
import type { Built, Goal, Preview, TaskInput, TextDef } from "./tasks";

/** The most of an answer or a package that goes back with a change. */
const MAX_BACK = 200_000;

export const ANSWER_SHAPE = `Answer with one JSON object in one code block and nothing after it:

{ "files": { "extension.json": "...", "page.html": "...", "page.js": "...", "page.css": "..." } }

- "files" holds every file of the package: its path and its whole text. Text files only (.json .html .js .css .svg .md .txt); draw pictures as .svg.
- It must be valid JSON: write line breaks inside a file as \\n, quotes as \\", and backslashes as \\\\. No comments, no trailing commas, nothing but "files" beside it.
- Send complete files, never "the rest stays the same".
- Ask for no permission the extension doesn't use.`;

const made = (task: AiTask): InstalledExt | undefined => (task.ext ? extensionsNow().find((e) => e.id === task.ext) : undefined);

export const extensionTitle = (task: AiTask) => {
  const e = made(task);
  return e ? t("Change {name}", { name: extName(e) }) : t("Make an extension");
};

export function extensionGoals(task: AiTask): Goal[] {
  const g = currentGame();
  if (task.ext || !g) return [];
  return [{ id: "all", label: t("Every game") }, { id: g.id, label: t("Only {game}", { game: gameName(g) }) }];
}

export function extensionText(task: AiTask): TextDef {
  return task.ext
    ? { label: t("What should change?"), required: "here", examples: [t("Make the buttons bigger"), t("Add a button that turns everything off"), t("Show pictures of the characters")] }
    : { label: t("What should it do?"), required: "here", examples: [
      t("Pick a random skin for every character, with one button to wear them all"),
      t("A checklist on each character's page for the mods I still want"),
      t("A page that shows which characters have more than five mods, with a button to turn the extra ones off"),
      t("Right-click a mod to write a short note on it")] };
}

/** The guide, loaded once it's needed: 20 KB most starts never use. The part for people (linking a folder, sharing, lists)
 *  stays out. */
const guide = () => import("../../../docs/extensions.md?raw").then((m) => m.default.replace(/\r\n/g, "\n").split("\n## Making one")[0]!);

export async function buildExtensionTask(task: AiTask, { goal, text, round }: TaskInput): Promise<Built> {
  const doc = await guide();
  const e = made(task);
  const source = task.ext ? await api.made(task.ext) : null;
  const parts = [`You write extensions for gachamod, a mod manager for gacha games. This is the whole guide. Use only what it describes.\n\n<guide>\n${doc.trim()}\n</guide>`];
  const wish = text.trim();
  if (source) {
    if (source.wishes.length) parts.push(`What I asked for so far, oldest first:\n${source.wishes.map((w) => `- ${w}`).join("\n")}`);
    if (!round?.answer) parts.push(`The extension as it is now:\n\n${JSON.stringify({ files: source.files })}`);
    if (source.others.length) parts.push(`It also has these files, which stay as they are: ${source.others.join(", ")}`);
    if (wish) parts.push(`What to change now:\n${wish}`);
    parts.push(`Keep the id "${task.ext}" and raise the version.`);
  } else {
    parts.push(wish ? `What I want:\n${wish}` : "I'll tell you next what I want. Ask me one short question if you need to, then answer in the shape below.");
    if (goal && goal !== "all") parts.push(`Only for ${allGames().find((g) => g.id === goal)?.name ?? goal}: "games": ["${goal}"].`);
    parts.push(`Author: ${accountState().user?.name || "Me"}`);
  }
  const problem = round?.problem ?? task.problem;
  if (problem) {
    if (round?.answer) parts.push(`Your last answer:\n\n${round.answer.slice(0, MAX_BACK)}`);
    parts.push(`gachamod found this problem with it. Fix it, and check the rest against the guide:\n${problem}`);
  }
  parts.push(ANSWER_SHAPE);
  const same = task.ext ?? null;
  const view = async (a: Parameters<typeof api.look>[0]) => preview(await api.look(a), "files" in a ? Object.keys(a.files).length : null, () => makeExtension(a, same, wish), e);
  return {
    prompt: parts.join("\n\n"),
    shares: [
      t("The guide for making extensions"),
      ...(wish ? [t("What you wrote above")] : []),
      ...(source ? [t("The extension's files, and what you asked for so far")] : []),
      ...(problem ? [t("The problem gachamod found")] : []),
    ],
    parse: parseExtensionReply,
    read: (files) => view({ files: files as Record<string, string> }),
    readZip: (path) => view({ path }),
  };
}

function preview(m: ExtManifest, files: number | null, make: () => Promise<InstalledExt>, before?: InstalledExt): Preview {
  const adds = [
    m.page && { label: t("Page"), after: m.page.title },
    m.characterTab && { label: t("Tab on character pages"), after: m.characterTab.title },
    ...m.menus.map((x) => ({ label: x.on === "mod" ? t("In a mod's menu") : t("In a character's menu"), after: x.title })),
    m.themes.length > 0 && { label: t("Themes"), after: String(m.themes.length) },
    files !== null && { label: t("Files"), after: String(files) },
  ].filter((x): x is { label: string; after: string } => !!x);
  let ext: InstalledExt | null = null;
  return {
    summary: `${m.name} ${m.version}`,
    text: m.description ? [m.description] : [],
    rows: [{ title: t("What it adds"), lines: adds }],
    asks: { p: m.permissions, had: agreedKeys(before) },
    skipped: [], links: [],
    applyLabel: before ? t("Change it") : t("Make it"),
    applyTip: before ? t("Puts the new version in place of the old one. Undo brings it back") : t("Keeps the extension on this PC. gachamod asks before it can do anything"),
    apply: async () => { ext = await make(); return [ext.id]; },
    finish: () => { if (ext) void start(ext); },
  };
}

/** Turn a package that was just made on, once the player said yes to what it asks for, and show where it is. */
async function start(ext: InstalledExt) {
  if (!ext.enabled && !(await setExtensionEnabled(ext, true))) { go({ view: "extensions", tab: "installed" }); return; }
  const m = ext.manifest!;
  if (m.page) { go({ view: "extensions", ext: ext.id }); return; }
  if (m.characterTab) {
    go({ view: "library", tab: "roster" });
    toast(t("Open a character: the tab {title} is on every character's page now", { title: m.characterTab.title }));
  } else if (m.menus.length) {
    go({ view: "library" });
    toast(m.menus[0]!.on === "mod" ? t("Right-click a mod: {title} is in the menu now", { title: m.menus[0]!.title }) : t("Right-click a character: {title} is in the menu now", { title: m.menus[0]!.title }));
  } else go({ view: "settings", section: "themes" });
}

export const EXTENSION_NOTE = t("The chatbot writes a small web page that runs inside gachamod, cut off from your files and the internet unless you allow it.");
