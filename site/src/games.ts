// A look per game theme. `shader` feeds the background, `accent` is the page's one bright colour, `lid` tints the
// logo's lid and the download button's.
export interface Look {
  id: string;
  name: string;
  accent: string;
  onAccent: string;
  shader: [string, string, string];
  lid: string;
}

// gachamod's own look: warm graphite behind, the logo's lid colour as the one accent.
export const DEFAULT_LOOK: Look = {
  id: "default", name: "gachamod", accent: "#a99eff", onAccent: "#141029",
  shader: ["#7d746e", "#3b3641", "#121013"], lid: "#8f80ff",
};

export const LOOKS: Look[] = [
  { id: "gi", name: "Genshin Impact", accent: "#e9c46a", onAccent: "#1b1405",
    shader: ["#141b2e", "#c9a24f", "#3e5f93"], lid: "#e9c46a" },
  { id: "hsr", name: "Honkai: Star Rail", accent: "#b9a6ff", onAccent: "#120c2b",
    shader: ["#0c0f22", "#6d5bd0", "#d9b981"], lid: "#a993ff" },
  { id: "zzz", name: "Zenless Zone Zero", accent: "#ff9a1f", onAccent: "#140a00",
    shader: ["#0f0f0f", "#ff7a00", "#3a3a20"], lid: "#ff8a10" },
  { id: "ww", name: "Wuthering Waves", accent: "#5fd1c2", onAccent: "#04201c",
    shader: ["#0d1216", "#2b9f93", "#b9b39a"], lid: "#46c2b2" },
  { id: "hi3", name: "Honkai Impact 3rd", accent: "#ff79ab", onAccent: "#2a0614",
    shader: ["#170d1a", "#d9508a", "#3f9ad8"], lid: "#ff6fa3" },
  { id: "ef", name: "Arknights: Endfield", accent: "#f2e14b", onAccent: "#1a1800",
    shader: ["#111111", "#b8a920", "#5c5c5c"], lid: "#f2e14b" },
];

