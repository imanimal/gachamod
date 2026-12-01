// The "theme" task: a custom theme from a description, as full as the built-in game themes. The prompt gives the
// chatbot what it needs without seeing the app: the built-in themes, every token with its value in the theme showing
// now, how the tokens relate, how a game theme is built and a map of the window's parts (lib/theme-anatomy.ts). It is
// too long for a chatbot link, so it is copied for the user to paste. The chatbot answers with a json block (name,
// base, scheme, tokens, layout) and a css block with the stylesheet; a long stylesheet can come in several css blocks
// over several answers, pasted one after another. lib/theme.ts validateCustomTheme checks it all and scopeCss scopes
// every rule to the theme, so the chatbot writes plain `.btn { }` rules. Anything that can't be used is listed as
// skipped. Applying saves the theme and uses it for the current game, with Undo. When the chatbot answers in the app,
// it also gets gachamod's real stylesheets, the screen's HTML and the custom theme showing (context.ts themeFiles).
// "theme-edit" changes one of the user's custom themes: the prompt carries it as it is, and Apply saves over it (a
// package's theme goes in a copy, since the package would bring the old one back).
// Owner: SETTINGS/AI area.
import type { AiTask } from "../../lib/ai";
import { currentGame } from "../../lib/store";
import { CUSTOM_CSS_MAX, THEMES, THEME_TOKENS, customThemesPref, themeState, validateCustomTheme, type CustomTheme } from "../../lib/theme";
import { THEME_ANATOMY, anatomyText } from "../../lib/theme-anatomy";
import { gameName } from "../../lib/games";
import { english, t, tn } from "../../lib/i18n";
import { saveTheme } from "../settings/customThemes";
import { ReplyError } from "./reply";
import type { Built, TaskInput } from "./tasks";
import { themeFiles } from "./context";
import { CUT_NOTE, parseThemeReply } from "./themeReply";

const FIELDS = ["name", "base", "scheme", "tokens", "layout", "css"];

/** The fonts the app carries (styles/fonts.css and the game themes' own), as "Rubik 400-900, Anton 400". */
function fontList(): string {
  const weights = new Map<string, Set<number>>();
  try {
    document.fonts.forEach((f) => {
      const family = f.family.replace(/^["']|["']$/g, "");
      const w = parseInt(f.weight, 10);
      if (!family || !Number.isFinite(w)) return;
      if (!weights.has(family)) weights.set(family, new Set());
      weights.get(family)!.add(w);
    });
  } catch { /* no font list */ }
  return [...weights].sort(([a], [b]) => a.localeCompare(b)).map(([family, ws]) => {
    const l = [...ws].sort((a, b) => a - b);
    const run = l.length > 2 && l.every((w, i) => i === 0 || w - l[i - 1]! === 100);
    return `${family} ${run ? `${l[0]}-${l[l.length - 1]}` : l.join("/")}`;
  }).join(", ");
}

/** The custom theme a "theme-edit" task changes, if it's still saved. */
export function themeToEdit(task: AiTask): CustomTheme | undefined {
  const raw = task.theme ? customThemesPref.get().find((x) => x.id === task.theme) : undefined;
  return raw ? validateCustomTheme(raw).theme ?? undefined : undefined;
}

/** A custom theme as the prompt shows it: its json without the stylesheet, then the stylesheet in a css block. */
function themeBlocks(th: CustomTheme): string {
  const json = JSON.stringify({ name: th.name, base: th.base, scheme: th.scheme, tokens: th.tokens, layout: th.layout }, null, 2);
  return `\`\`\`json\n${json}\n\`\`\`` + (th.css ? `\n\`\`\`css\n${th.css}\n\`\`\`` : "");
}

export async function buildThemeTask(task: AiTask, input: TaskInput): Promise<Built> {
  const want = input.text.trim();
  const editing = task.kind === "theme-edit" ? themeToEdit(task) : undefined;
  if (task.kind === "theme-edit" && !editing) throw new Error(t("That theme isn't saved any more."));
  const now = themeState();
  const nowName = english(THEMES.find((x) => x.id === now.id)?.name ?? now.id);
  const game = currentGame();
  const css = getComputedStyle(document.documentElement);
  const value = (k: string) => css.getPropertyValue(k).trim().replace(/\s+/g, " ").slice(0, 90);
  // "--bg #0c0e13: window background". Shadows, fonts, textures and easing go without their long current values, and a
  // meaning's own advice in brackets is left to the rules below.
  const tokens = Object.entries(THEME_TOKENS).map(([k, v]) => {
    const cur = v.kind === "color" || v.kind === "length" || v.kind === "time" ? value(k) : "";
    return `${k}${cur ? ` ${cur}` : ""}: ${v.meaning.replace(/\s*\((?:keep|must) [^()]*\)$/, "")}`;
  }).join("\n");
  const gameAccent = value("--game-accent");
  const fonts = fontList();
  const files = input.rich ? await themeFiles(editing) : undefined;
  const showing = !!files?.some((f) => f.path === "app/current-theme.json");
  const reference = files && [
    "Reference files come with this request: gachamod's own stylesheets and the screen showing now. Read the ones you need before writing CSS, and take selectors from them instead of guessing:",
    "- styles/base.css: the token names and text defaults. styles/themes/default.css: the Default look's token values, dark and light.",
    "- styles/kit.css: every kit part (buttons, fields, chips, toggles, panels, dialogs, menus, toasts) as the Default look draws it. styles/shell.css: the title bar, sidebar, page header and command palette.",
    "- screens/<screen>/<screen>.css: each screen's own layout (library is the Mods screen, browse is GameBanana, settings is Settings).",
    "- styles/themes/<game>*.css: the built-in game themes (zzz, gi, hsr, ww, ef, each split into kit, shell and screens files). They are complete examples of the depth asked for here: read one or two before you start.",
    "- app/screen.html: the HTML of the screen showing now, to see how the classes nest.",
    showing ? "- app/current-theme.json: the custom theme showing now. If the description asks to change it, start from it and keep what the description doesn't mention." : "",
  ].filter(Boolean).join("\n");

  const prompt = [
    editing
      ? `Change the theme "${editing.name}" for gachamod, a Windows app that manages game mods, as asked: "${want}". The theme as it is now is at the end. Keep everything the request doesn't mention, and reply with the whole theme (every field and the whole stylesheet), not only the changes.`
      : `Make a theme for gachamod, a Windows app that manages game mods, from this description: "${want}".`,
    "How themes work here: a theme is a base theme, token values, a layout and a stylesheet. The built-in game themes are 60 to 100 KB of CSS each. They define their own materials as custom properties (surfaces, ink, rims, textures made from gradients or inline SVG) and then restyle every part with them: buttons, toggles, chips, tabs, fields, panels, cards, dialogs, menus, toasts, the title bar, the sidebar, page headers, each screen, decoration and motion. Work at that depth. When the description names a style, a material, a game or a mood, give every part in the map below a deliberate look in that style, not just new colours. A small request (\"a pink accent\") only needs tokens.",
    `"base" is the built-in theme it sits on:\n${THEMES.map((x) => `${x.id}: ${x.look}`).join("\n")}\n` +
      `Use "default" unless the description asks for one of those games' looks. The game themes keep drawing their own menus (shapes, textures) under yours, so your CSS would have to override them.`,
    `Showing now: ${nowName} (${now.scheme})${game ? ` for ${game.name}` : ""}${gameAccent ? `, game colour ${gameAccent}` : ""}. Tokens (only these go in "tokens") with their current values. Colours: #hex, rgb(), hsl(), oklch(), color-mix() or var(--token).\n${tokens}`,
    [
      "Token rules:",
      "- --bg-2, --bg, --surface, --surface-2, --surface-3, --raised are one ramp in one hue with small steps: lighter each step in dark; in light --surface is lightest.",
      "- --line and --line-2 sit just past --surface-2. --text, --text-2, --text-3 go strong to faint.",
      "- With --accent also set --on-accent, --accent-soft (accent at 12-18% alpha), --accent-ink (accent readable on --surface) and --ring.",
      "- Keep --ok green, --warn amber, --bad red.",
      "- Contrast at least 7:1 for --text on --bg and --surface, 4.5:1 for --text-3 on --surface and --on-accent on --accent.",
      "- Leave out tokens the description gives no reason to change.",
    ].join("\n"),
    [
      "Stylesheet rules:",
      "- Write a plain stylesheet. gachamod scopes every rule to this theme, so `.btn { }` applies only while the theme is on and beats the base theme's rules. Don't add prefixes.",
      "- `:root` is the window's root element. Declare your materials there as custom properties (`:root { --rim: #4c4c4c; --dots: radial-gradient(circle at 1px 1px, #fff2 .8px, transparent 1px) 0 0 / 4px 4px; }`) and build every part from them. Key light and dark on its attributes: `:root[data-scheme=\"light\"] .panel { }`.",
      "- Use the tokens for colour where they fit, so the palette stays in one place.",
      "- Effects follow the description: gradients, textures, glows and patterns when the look calls for them, flat colour when it doesn't. One accent colour for state (picked, on, the main button). No purple unless asked.",
      "- Nesting, ::before and ::after, @keyframes, @font-face, @media, @supports and @container all work. No @import. url() only takes data: images and fonts; inline SVG works as url(\"data:image/svg+xml,...\") with # written as %23.",
      `- Fonts on hand: ${fonts ? `${fonts}, and ` : ""}Windows fonts like Segoe UI Variable, Bahnschrift, Georgia and Cascadia Mono.`,
      "- Icons are inline SVG drawn with currentColor: colour them with color, thicken them with --i-add (px, like --i-add: .8px), not stroke-width.",
      "- Keep every state clear: :hover, :active, :disabled, .on (picked), and a visible :focus-visible ring on anything you can press (people use the keyboard and game controllers).",
      "- Motion is short (80 to 300 ms). Under :root[data-motion=\"reduced\"] stop every animation and transition you add, and stop moving backgrounds under :root[data-motion-bg=\"off\"].",
      "- Keep the layout working: don't hide or move controls, and don't change the shell's grid, sizes or positions beyond padding, borders, corners and gaps. The layout field moves the sidebar and sets density.",
      "- A few sizes are set inline (.gbadge, .avatar, .spin, icons in toasts, where menus open): change those with !important or leave them. Everything else needs no !important.",
      "- If \"scheme\" is system, style dark and light both.",
      `- At most ${CUSTOM_CSS_MAX.toLocaleString("en-US")} characters.`,
    ].join("\n"),
    `Parts of the window:\n${anatomyText()}`,
    reference ?? "",
    editing ? `The theme "${editing.name}" as it is now:\n${themeBlocks(editing)}` : "",
    `Reply with a json code block, then a css code block with the whole stylesheet, and nothing after them. "scheme" is dark, light or system. "layout" may set density (compact, cozy, roomy), sidebar (left, right), nav (list, grid), buttons (both, icons, text), only what's asked. If you run out of room, end the css block after a complete rule and say so; when asked to go on, put the rest in a new css block.`,
    "```json\n" + `{"name":"Navy and gold","base":"default","scheme":"dark","tokens":{"--bg":"#0b1222","--surface":"#121b30","--accent":"#d8b25a","--on-accent":"#1a1408","--radius":"3px","--radius-sm":"2px"},"layout":{"density":"compact"}}` + "\n```",
    "```css\n:root { --gilt: color-mix(in srgb, var(--accent) 55%, transparent); }\n.panel { border: 1px solid var(--gilt); }\n```",
  ].filter(Boolean).join("\n\n");

  return {
    prompt,
    files,
    shares: files
      ? [t("What you typed"), t("The theme settings gachamod supports and the colours of the theme showing now"), t("gachamod's stylesheets, and the screen showing now as HTML with the text"),
          ...(editing ? [t("The theme {name} as it is now", { name: editing.name })] : showing ? [t("The custom theme showing now")] : [])]
      : [t("What you typed"), t("The theme settings gachamod supports, the colours of the theme showing now and the names of the window's parts (nothing about your mods or files)"),
          ...(editing ? [t("The theme {name} as it is now", { name: editing.name })] : [])],
    parse: parseThemeReply,
    read(parsed) {
      const { theme: reply, cut } = parsed as ReturnType<typeof parseThemeReply>;
      if (!reply || typeof reply !== "object" || Array.isArray(reply)) throw new ReplyError(t("The answer should be one theme object."));
      const extra = Object.keys(reply).filter((k) => !FIELDS.includes(k));
      if (extra.length) throw new ReplyError(t("The theme has fields that weren't asked for: {fields}.", { fields: extra.join(", ") }));
      const { theme, problems } = validateCustomTheme(reply);
      if (!theme) throw new ReplyError(problems[0] ?? t("That isn't a theme."));
      const game = currentGame();
      const base = THEMES.find((b) => b.id === theme.base)?.name ?? theme.base;
      const lay = Object.entries(theme.layout);
      const reach = theme.css ? partsStyled(theme.css) : null;
      return {
        summary: editing ? t("Changes to {name}, on {base}", { name: editing.name, base }) : t("{name}, on {base}", { name: theme.name, base }),
        rows: [
          ...(Object.keys(theme.tokens).length ? [{ title: t("Colours and sizes"), lines: Object.entries(theme.tokens).map(([k, v]) => ({ label: k, before: editing ? editing.tokens[k] ?? null : undefined, after: v })) }] : []),
          ...(lay.length ? [{ title: t("Layout"), lines: lay.map(([k, v]) => ({ label: k, after: String(v) })) }] : []),
          ...(theme.css && reach ? [{
            title: t("Stylesheet"),
            lines: [
              { label: t("Size"), after: tn(theme.css.split("\n").length, "{kb} KB, {n} line", "{kb} KB, {n} lines", { kb: Math.max(1, Math.round(theme.css.length / 1024)) }) },
              ...(reach.styled.length ? [{ label: t("Restyles"), after: reach.styled.join(", ") }] : []),
              ...(reach.left.length ? [{ label: t("Left to the base"), after: reach.left.join(", ") }] : []),
            ],
          }] : []),
        ],
        skipped: problems,
        cut: cut ? CUT_NOTE : undefined,
        text: [],
        links: [],
        apply: async () => {
          // the user's own theme is saved over, keeping where it's picked; a package's goes in a new copy
          if (editing && !editing.pkg) {
            const saved = await saveTheme({ ...theme, id: editing.id }, false, game, true);
            return [t("Saved the changes to {name}", { name: saved.name })];
          }
          const saved = await saveTheme(theme, true, game, true);
          return [t("Saved the theme {name}", { name: saved.name }), game ? t("Using it for {game}. Change it in Settings, Appearance", { game: gameName(game) }) : t("Pick it for a game in Settings, Custom themes")];
        },
      };
    },
  };
}

/** The parts map's areas as the preview names them (the prompt keeps lib/theme-anatomy.ts's English). */
const AREA_NAMES: Record<string, string> = {
  root: t("Attributes on <html>"), window: t("Window and text"), icons: t("Icons"), titlebar: t("Title bar"),
  sidebar: t("Sidebar"), header: t("Page header"), buttons: t("Buttons"), fields: t("Fields"), pickers: t("Pickers"),
  boxes: t("Boxes"), overlays: t("Overlays"), feedback: t("Feedback"), library: t("Mods screen"),
  browse: t("Browse screen"), characters: t("Characters screen"), downloads: t("Downloads screen"),
  settings: t("Settings"), home: t("Home and Profiles"), deco: t("Decoration (hidden until a theme gives it display)"),
};

/** Which areas of the parts map a stylesheet touches (it names one of their classes), and which it leaves alone. */
function partsStyled(css: string): { styled: string[]; left: string[] } {
  const styled: string[] = [], left: string[] = [];
  for (const area of THEME_ANATOMY) {
    const classes = new Set(area.parts.flatMap((p) => [...p.sel.matchAll(/\.([a-z][\w-]*)/gi)].map((m) => m[1]!)));
    if (!classes.size) continue;
    const hit = [...classes].some((c) => new RegExp(`\\.${c.replace(/-/g, "\\-")}(?![\\w-])`).test(css));
    (hit ? styled : left).push(AREA_NAMES[area.id] ?? area.name);
  }
  return { styled, left };
}
