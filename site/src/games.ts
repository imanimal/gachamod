// A look per game. `shader` feeds the moving background and the stages behind the pictures, `accent` is the page's one
// bright colour, `lid` tints the logo's lid and the download button's outline.
export interface Look {
  id: string;
  name: string;
  accent: string;
  onAccent: string;
  shader: [string, string, string];
  stage?: [string, string, string];
  lid: string;
}

// gachamod's own look, in the violet of the logo's lid. Every game without a theme of its own gets it, so that's its name where
// a game is picked. (The background's grain makes the weaker parts of a colour weaker still: these look grey here, and are the
// lid's violet there.)
export const DEFAULT_LOOK: Look = {
  id: "default", name: "Other games", accent: "#a99eff", onAccent: "#141029",
  shader: ["#6a6391", "#4d4969", "#121018"], stage: ["#121018", "#6a5cc9", "#2f2a55"], lid: "#8f80ff",
};

/** The games with a theme of their own in the app. Only these get a button. */
export const LOOKS: Look[] = [
  { id: "gi", name: "Genshin Impact", accent: "#e9c46a", onAccent: "#1b1405",
    shader: ["#141b2e", "#c9a24f", "#3e5f93"], lid: "#e9c46a" },
  { id: "hsr", name: "Honkai: Star Rail", accent: "#b9a6ff", onAccent: "#120c2b",
    shader: ["#0c0f22", "#6d5bd0", "#d9b981"], lid: "#a993ff" },
  { id: "zzz", name: "Zenless Zone Zero", accent: "#ff9a1f", onAccent: "#140a00",
    shader: ["#0f0f0f", "#ff7a00", "#3a3a20"], lid: "#ff8a10" },
  { id: "ww", name: "Wuthering Waves", accent: "#5fd1c2", onAccent: "#04201c",
    shader: ["#0d1216", "#2b9f93", "#b9b39a"], lid: "#46c2b2" },
  { id: "ef", name: "Arknights: Endfield", accent: "#f2e14b", onAccent: "#1a1800",
    shader: ["#111111", "#b8a920", "#7a7118"], lid: "#f2e14b" },
  { id: "nte", name: "Neverness to Everness", accent: "#ff5c9c", onAccent: "#1f0712",
    shader: ["#131214", "#c93a86", "#5b2b57"], lid: "#fe478f" },
  { id: "sp", name: "Silver Palace", accent: "#ecd27f", onAccent: "#1a1610",
    shader: ["#0f1a1b", "#b08d4c", "#35606b"], lid: "#dcb866" },
];

/** What you can pick, in the hero and on the theme screen. */
export const PICKS = [...LOOKS, DEFAULT_LOOK];

export const lookOf = (id: string | null): Look => LOOKS.find((l) => l.id === id) ?? DEFAULT_LOOK;
/** The pick a link asks for (?game=zzz), if it names a game. */
export const linkedLook = (id: string | null): Look | null => LOOKS.find((l) => l.id === id) ?? (["pgr", "idv"].includes(id ?? "") ? DEFAULT_LOOK : null);

/** The look's colours for a stage (styles.css): its dark ground, the light on it, and a second, dimmer light. */
export function stageVars(l: Look): Record<string, string> {
  const [ground, light, side] = l.stage ?? l.shader;
  return { "--ground": ground, "--light": light, "--side": side, "--lid": l.lid, "--accent": l.accent, "--on-accent": l.onAccent };
}
