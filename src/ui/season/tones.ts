// The seasons' colours: a set for dark and one for light surfaces, and what each theme changes in them so the season
// looks like part of the theme. Owner: SETTINGS/AI area.

export interface Tones {
  /** Drawn on a light surface. */
  light: boolean;
  /** The edge the theme puts around shapes, and the cord things hang on. */
  line: string; cord: string;
  snow: string; snowEdge: string; bulbs: string[];
  bat: string; fog: string; ember: string; eye: string; web: string; pumpkin: string; carve: string; candle: string; stem: string;
  petals: string[]; heart: string; letter: string; letterEdge: string; seal: string;
  red: string; gold: string; warm: string; flecks: string[];
}

const DARK: Tones = {
  light: false, line: "#ffffff", cord: "#6d7480",
  snow: "#eef6ff", snowEdge: "#a9c6e4", bulbs: ["#ffd9a0", "#ff6f61", "#ffd9a0", "#6fcf97"],
  bat: "#8672c4", fog: "#8f74d8", ember: "#ff9a3c", eye: "#ffb43a", web: "#cfc8e4", pumpkin: "#f5842b", carve: "#3a1605", candle: "#ffe08a", stem: "#7d9a4a",
  petals: ["#ff8fae", "#f25f86", "#ffc2d1"], heart: "#ff6d92", letter: "#fff2ec", letterEdge: "#d9a79c", seal: "#e0405f",
  red: "#e23b30", gold: "#ffcf5a", warm: "#ffb04a", flecks: ["#e23b30", "#ffcf5a", "#ff7a4a"],
};
const LIGHT: Tones = {
  ...DARK, light: true, line: "#2a2f3a", cord: "#8b8f98",
  snow: "#86abd0", snowEdge: "#8fb0d0", bulbs: ["#e8a33a", "#df4f42", "#e8a33a", "#3f9f68"],
  bat: "#4b3a72", fog: "#8a76b5", ember: "#dd6a14", eye: "#c95a00", web: "#7f7299", pumpkin: "#ee7a1e", stem: "#66803a",
  petals: ["#e8718f", "#cf4169", "#f0a0b4"], heart: "#d6466f", letter: "#fffaf6", letterEdge: "#c98d80",
  red: "#cf2f26", gold: "#c9962a", warm: "#e88a2a", flecks: ["#cf2f26", "#d19a2a", "#e0643a"],
};

type Change = (accent: string, light: boolean) => Partial<Tones>;
const THEME: Record<string, Change> = {
  zzz: (a) => ({ line: "#0b0b0b", cord: "#0b0b0b", bulbs: [a, "#d6f900", "#35d3ff", "#ff6aa9"], snow: "#ffffff", snowEdge: "#0b0b0b",
    bat: "#7a4be0", fog: "#7a4be0", ember: a, eye: "#d6f900", web: "#d8d8d8", pumpkin: "#ff7a1c", carve: "#0b0b0b", candle: "#fff04a", stem: "#8fd400",
    petals: ["#ff6aa9", "#ff3d78", "#ffd0e4"], heart: "#ff3d88", letter: "#ffffff", letterEdge: "#0b0b0b", seal: "#ff3d78",
    red: "#ff3a2a", gold: "#ffd21a", flecks: ["#ff3a2a", "#ffd21a", "#ff7a1c"] }),
  gi: (_, light) => ({ line: light ? "#b08d4a" : "#d3bc8e", cord: light ? "#b39a62" : "#d3bc8e", snow: light ? "#7ba4c4" : "#e6f4fb", snowEdge: light ? "#a9bfd0" : "#9fd6e3",
    bulbs: ["#f2b544", "#5fb89a", "#46b4e6", "#ea7238"], bat: light ? "#6a4aa8" : "#af8ef3", fog: "#9a7ae0", web: light ? "#a08a5c" : "#d3bc8e",
    petals: light ? ["#e58a9a", "#d25f78", "#efb3b8"] : ["#ffa6b8", "#f27f9a", "#ffd3d6"], gold: light ? "#c39a45" : "#ecd08c" }),
  hsr: (_, light) => ({ line: light ? "#8a6a2c" : "#f3d9a0", cord: light ? "#9c8450" : "#a8905c", snow: light ? "#6b7fb8" : "#eaf0ff", snowEdge: light ? "#93a2cf" : "#9fb0f0",
    bulbs: light ? ["#c99a3c", "#7f8fd0", "#c99a3c", "#a07ad0"] : ["#f3d9a0", "#ffffff", "#b9c6ff", "#f3d9a0"], bat: light ? "#4d4690" : "#9c8cff", fog: "#6f62d8", web: light ? "#8d86b8" : "#c3c8ee",
    petals: light ? ["#d0608c", "#b24478", "#c99a3c"] : ["#ffb3cf", "#f58ab4", "#f3d9a0"], gold: light ? "#b88a34" : "#f3d9a0" }),
  ww: (a, light) => ({ line: light ? "#4a4a46" : "#f4ead2", cord: light ? "#8c887c" : "#8d8672", snow: light ? "#7c8ba6" : "#e9eef8", snowEdge: light ? "#97a4bb" : "#b7c2da",
    bulbs: light ? ["#d2a31a", "#8a8578", "#3fa6cc", "#c4508a"] : [a, "#fff4cf", "#6fd0f2", "#e26aa5"], bat: light ? "#8a3a66" : "#d07aa8", fog: light ? "#a06a90" : "#8a4a78", eye: light ? "#b8436f" : "#ff8fc0", web: light ? "#8c887c" : "#c9c0aa",
    petals: light ? ["#c4508a", "#a83a70", "#dc93b4"] : ["#e88ab6", "#e26aa5", "#ffd9e8"], gold: light ? "#b88f1c" : "#fdd02c" }),
  ef: (a, light) => ({ line: light ? "#1c1c1c" : "#f4f4f4", cord: light ? "#8c8c8c" : "#7c7c7c", snow: light ? "#7f8a94" : "#eef2f5", snowEdge: light ? "#a3abb2" : "#8d979f",
    bulbs: [a, light ? "#8c8c8c" : "#ffffff", a, "#ff8a1f"], bat: light ? "#2b2b2b" : "#c9c9c9", fog: "#8c8c8c", ember: light ? "#d98200" : a, eye: light ? "#d98200" : a, web: light ? "#9a9a9a" : "#b5b5b5", pumpkin: "#ff8a1f", carve: "#1c1c1c", candle: "#ffee00", stem: light ? "#4a4a4a" : "#c9c9c9",
    petals: light ? ["#e04a5e", "#c9374b", "#f08a96"] : ["#ff6a7c", "#f4f4f4", "#ff9aa6"], heart: "#ff4f64", letter: light ? "#ffffff" : "#f4f4f4", letterEdge: "#1c1c1c", seal: "#ff4f64",
    red: "#ff4436", gold: light ? "#c79a00" : a, flecks: light ? ["#ff4436", "#d93a2d", "#c79a00"] : ["#ff4436", a, "#f4f4f4"] }),
  pp: (_, light) => ({ line: light ? "#6b5240" : "#f6f0d8", cord: light ? "#a68a6c" : "#c9bf9c", snow: light ? "#9dc3da" : "#f6f4e6", snowEdge: light ? "#b9d3e0" : "#c4d6ea",
    bulbs: ["#f2b93b", "#8cc47c", "#b3a2ea", "#f08a7c"], bat: light ? "#8b7bb8" : "#c4b8ec", fog: light ? "#c4b8ec" : "#8f86d8", ember: "#f2a93b", eye: light ? "#7a5a3a" : "#fcd46c", web: light ? "#c3b08e" : "#e0d8b8", pumpkin: "#f0a14a", carve: "#6b4226", candle: "#fff0b0", stem: "#8cb06c",
    petals: ["#f5a3b5", "#ef8599", "#f9cdd4"], heart: "#ef8090", letter: "#fffaf0", letterEdge: "#d8b48c", seal: "#ef7488",
    red: "#ea6a55", gold: "#f2b93b", warm: "#f8bd62", flecks: ["#ea6a55", "#f2b93b", "#f5a78a"] }),
  hi3: (a, light) => ({ line: light ? "#2c2e4c" : "#eaf8ff", cord: light ? "#8184a6" : "#9093b6", snow: light ? "#7a9fc8" : "#f2f8ff", snowEdge: light ? "#8fb0d2" : "#86d9ef",
    bulbs: light ? [a, "#7d80a4", "#e08f12", "#c4469f"] : [a, "#ffffff", "#ffb439", "#f56fe0"], bat: light ? "#4a3cc4" : "#a99fff", fog: "#6a5fd0", ember: "#ffb439", eye: light ? "#b87400" : "#ffe14b", web: light ? "#8d90b0" : "#c6c8e0", pumpkin: "#ff9a3c", carve: "#2a1606", candle: "#ffe14b",
    petals: light ? ["#d8568f", "#b23a74", "#f19abf"] : ["#ffa3cf", "#f56fa8", "#ffd6ea"], heart: "#ff5c93", letter: "#ffffff", letterEdge: light ? "#8184a6" : "#c6c8e0", seal: "#ee235e",
    red: "#ee3a54", gold: light ? "#c98a10" : "#ffcf5a", flecks: light ? ["#ee3a54", "#c98a10", "#1d9cbf"] : ["#ee3a54", "#ffcf5a", "#8ef3ff"] }),
  sp: (_, light) => ({ line: light ? "#73561a" : "#ecd27f", cord: light ? "#9a8450" : "#8a7a4e", snow: light ? "#8d9aa6" : "#f3eee0", snowEdge: light ? "#b0a583" : "#c0ae78",
    bulbs: light ? ["#c8921f", "#3f7bab", "#a3332a", "#47795c"] : ["#f6de93", "#8dbce2", "#e98a6c", "#93c98a"], bat: light ? "#4a3d2a" : "#8f7f55", fog: light ? "#8a7a55" : "#6b5f42", ember: "#e9ad57", eye: light ? "#a87c1c" : "#f6de93", web: light ? "#9a8450" : "#c0ae78",
    petals: light ? ["#b8493f", "#96352c", "#d98f7c"] : ["#e98a78", "#c9594c", "#f3c2b4"], gold: light ? "#a87c1c" : "#ecd27f" }),
  nte: (_, light) => ({ line: light ? "#1b1b1d" : "#e3e3e5", cord: light ? "#8a8b90" : "#5d5e62", snow: light ? "#8b93a0" : "#f2f2f4", snowEdge: light ? "#a5a6ab" : "#a9a9af",
    bulbs: light ? ["#d92b72", "#c59a1f", "#1779cf", "#1b1b1d"] : ["#fe478f", "#ddbb52", "#2a9afa", "#ffffff"], bat: light ? "#6d0a30" : "#c46bff", fog: light ? "#d99ab4" : "#641a3b", ember: "#fe478f", eye: light ? "#d92b72" : "#fe478f", web: light ? "#8a8b90" : "#a9a9af",
    petals: light ? ["#e0407f", "#b81f5c", "#f3a4c1"] : ["#ff7db1", "#fe478f", "#ffd0e2"], heart: "#fe478f", gold: light ? "#a87f12" : "#ddbb52" }),
  dot: (a, light) => { const w = light ? "#16161a" : "#ffffff"; return { line: w, cord: light ? "#8a8a90" : "#77777f", snow: w, snowEdge: w, bulbs: [a, w, w, w],
    bat: w, fog: w, ember: a, eye: a, web: w, pumpkin: w, carve: light ? "#ffffff" : "#000000", candle: a, stem: w,
    petals: [w, a, w], heart: a, letter: w, letterEdge: w, seal: a, red: a, gold: w, warm: w, flecks: [a, w, w] }; },
  clay: (_, light) => ({ line: light ? "#5c4a3d" : "#e8ddcf", cord: light ? "#b3a18f" : "#8a7a6a", snow: light ? "#9fb0b8" : "#ece4d8", snowEdge: light ? "#b9c5ca" : "#b7ab9c",
    bulbs: ["#d97757", "#c9a15a", "#7d9a6b", "#d97757"], bat: light ? "#6f5a4c" : "#a8937f", fog: light ? "#b59c86" : "#7a6656", ember: "#d97757", eye: "#d97757", web: light ? "#b3a18f" : "#a3937f", pumpkin: "#d97757", carve: "#4a2618", candle: "#f3d9a4", stem: "#7d8a5a",
    petals: ["#d98a7c", "#c9604c", "#e8b7a8"], heart: "#cc6a56", letter: "#fffaf2", letterEdge: "#c9a48c", seal: "#c4553a",
    red: "#c4553a", gold: "#c9a15a", warm: "#e0a060", flecks: ["#c4553a", "#c9a15a", "#d98a5c"] }),
};

export function tones(theme: string, light: boolean, accent: string): Tones {
  return { ...(light ? LIGHT : DARK), ...THEME[theme]?.(accent, light) };
}
