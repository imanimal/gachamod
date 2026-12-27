// What each game's look brings to the first start: its colours, and the letters it writes in. Owner: THEME area.
export type Look = "default" | "zzz" | "gi" | "hsr" | "ww" | "ef" | "hi3" | "sp" | "nte";
const LOOKS: readonly string[] = ["zzz", "gi", "hsr", "ww", "ef", "hi3", "sp", "nte"];
export const lookOf = (theme: string | undefined): Look => (theme && LOOKS.includes(theme) ? (theme as Look) : "default");

/** A tile's own colours, whatever the page wears: ground, ink and what is lit, as the openings have them. */
export const TILE: Record<Look, { bg: string; ink: string; mark: string }> = {
  default: { bg: "#1b1b1f", ink: "#f2f2f3", mark: "#8b7cff" },
  zzz: { bg: "#0b0b0b", ink: "#f2f2f2", mark: "#ff7a1c" },
  gi: { bg: "#1a2340", ink: "#ece5d8", mark: "#d9bd86" },
  hsr: { bg: "#13162b", ink: "#e6e9f6", mark: "#e2c58f" },
  ww: { bg: "#0b0f19", ink: "#eceef2", mark: "#e9d58a" },
  ef: { bg: "#1f1f1e", ink: "#ebeae6", mark: "#ffee00" },
  hi3: { bg: "#1b1f3d", ink: "#f1f1f4", mark: "#4fd2f7" },
  sp: { bg: "#1a1813", ink: "#f5f0e1", mark: "#ecd27f" },
  nte: { bg: "#24121a", ink: "#f2f2f4", mark: "#fe478f" },
};

const face = (name: string, ...cuts: string[]) => cuts.map((c) => `${c} 32px "${name}"`);
/** The letters each look writes the page in, to have them before it turns into it. */
export const FACES: Record<Look, string[]> = {
  default: face("Geist", "700"), zzz: face("Rubik", "italic 900", "italic 800", "italic 700", "500", "700"), gi: face("Laila", "400", "600", "700"), hsr: face("Sofia Sans", "700"), ww: face("Lato", "400", "700"),
  ef: face("Figtree", "700"), hi3: face("Geist", "700"), sp: [...face("Source Serif 4", "700"), ...face("Source Sans 3", "400")], nte: face("Figtree", "italic 800", "700"),
};
