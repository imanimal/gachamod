// What the settings of mods that bring a program are called, and what each can be: for the inis named here a mod's details show controls
// (ModSettings.tsx) in place of a text file. Another mod is one more entry in KNOWN, nothing else: the backend reads and writes any ini of
// a mod's program by section and key, and keeps whatever isn't named here (gacha-core paks/code/settings.rs). Only what the mod's own
// readme or ini explains. Never a key that names a file or a program. Owner: LIBRARY area.
import type { ModIni } from "../../../lib/api";
import { t } from "../../../lib/i18n";

interface Base {
  label: string; hint?: string;
  /** Out of reach while another setting has this value: [key, value]. */
  unless?: [string, string];
  /** Only in the edition that has no such key. */
  without?: string;
}
export type SetRow = Base & (
  | { kind: "switch"; key: string }
  | { kind: "pick"; key: string; options: Array<{ value: string; label: string; title: string }> }
  /** Shown in percent: `full` is what 100% is in the file. `digits`: how many the file has after the point. */
  | { kind: "slider"; key: string; min: number; max: number; step: number; full: number; digits: number }
  /** Red, green and blue, 0 to 255 each. */
  | { kind: "colour"; keys: [string, string, string] }
);
export interface KnownIni {
  /** The file's name, however deep it lies. */
  file: string; section: string;
  /** One line about what gets in the mod's way. */
  note?: string;
  rows: SetRow[];
}

const KNOWN: KnownIni[] = [
  // GameBanana 756981 (Silver Palace), from its README.txt and the comments of the ini, versions 1.3 and 1.3.1. ChainLoadDLL is left out: it
  // loads another program
  {
    file: "SilverPalaceDualSense.ini", section: "DualSense",
    note: t("Close DS4Windows, HidHide, DualSenseX, and macro programs before you play. With them the game's anti-cheat can show a warning."),
    rows: [
      { kind: "pick", key: "TriggerMode", label: t("Triggers"), hint: t("How L2 and R2 push back, on a DualSense"), options: [
        { value: "0", label: t("Game only"), title: t("Only what the game itself sends") },
        { value: "1", label: t("Combat"), title: t("What the game sends, and resistance in combat. The author recommends this one") },
        { value: "2", label: t("Weapon click"), title: t("R2 clicks like a trigger, L2 pushes back evenly") },
        { value: "3", label: t("Off"), title: t("L2 and R2 move freely") },
      ] },
      { kind: "slider", key: "TriggerStrength", label: t("Trigger strength"), min: 0, max: 100, step: 5, full: 100, digits: 0, unless: ["TriggerMode", "3"] },
      { kind: "slider", key: "RumbleStrength", label: t("Rumble"), min: 0, max: 1.5, step: 0.1, full: 1, digits: 1 },
      { kind: "colour", keys: ["LightbarR", "LightbarG", "LightbarB"], label: t("Lightbar") },
      { kind: "slider", key: "LeftDeadzone", label: t("Left stick dead zone"), hint: t("How far the stick moves before the game feels it. More helps when it drifts"), min: 0, max: 0.4, step: 0.01, full: 1, digits: 2 },
      { kind: "slider", key: "RightDeadzone", label: t("Right stick dead zone"), min: 0, max: 0.4, step: 0.01, full: 1, digits: 2 },
      { kind: "switch", key: "TouchpadAsSpecialLeft", label: t("Touchpad opens the map") },
      { kind: "switch", key: "CreateAsSpecialLeft", label: t("Create or Share opens the map"), hint: t("Off, the button is free for screenshots") },
      { kind: "switch", key: "ForcePS5Icons", label: t("PlayStation buttons in the game"), hint: t("Also while you play with keyboard and mouse") },
      { kind: "switch", key: "PreloadPS5Icons", label: t("Load the PlayStation buttons ahead"), hint: t("So they show at once"), without: "ForcePS5Icons" },
    ],
  },
];

const low = (s: string) => s.toLowerCase();
export const valueOf = (ini: ModIni, section: string, key: string): string | undefined =>
  ini.values.find((v) => low(v.section) === low(section) && low(v.key) === low(key))?.value;
const keysOf = (r: SetRow): string[] => (r.kind === "colour" ? r.keys : [r.key]);

/** The controls for a mod's inis: the rows whose keys the file has. */
export function knownIn(inis: ModIni[]): Array<{ ini: ModIni; known: KnownIni; rows: SetRow[] }> {
  return inis.flatMap((ini) => {
    const known = KNOWN.find((k) => low(k.file) === low(ini.file.split("/").pop() ?? ""));
    if (!known) return [];
    const has = (key: string) => valueOf(ini, known.section, key) !== undefined;
    const rows = known.rows.filter((r) => keysOf(r).every(has) && !(r.without && has(r.without)));
    return rows.length ? [{ ini, known, rows }] : [];
  });
}

const channel = (v: string | undefined) => Math.max(0, Math.min(255, Math.round(Number(v) || 0)));
export const hexOf = (rgb: Array<string | undefined>) => `#${rgb.map((v) => channel(v).toString(16).padStart(2, "0")).join("")}`;
export const rgbOf = (hex: string): string[] => [1, 3, 5].map((i) => String(parseInt(hex.slice(i, i + 2), 16)));
/** A slider's value as the file has it ("0.14", "1.0"). */
export const written = (r: Extract<SetRow, { kind: "slider" }>, n: number) => Math.max(r.min, Math.min(r.max, n)).toFixed(r.digits);
