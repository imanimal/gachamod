// Lookups in Russian, which has the most plural forms: plurals pick the right form, backend messages are matched by
// their patterns (alone and inside a longer message), and english() gives the words back.
import { beforeAll, describe, expect, it, vi } from "vitest";
import ru from "./ru.json";
import { BACKEND } from "./backend";

type I18n = typeof import("./index");
let i18n: I18n;
beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => "ru", setItem: () => {} });
  vi.resetModules();
  i18n = await import("./index");
});

const cat = ru as Record<string, string | Record<string, string>>;
const fillX = (s: string) => s.replace(/\{(\w+)\}/g, "X");

describe("i18n in Russian", () => {
  it("uses the saved language", () => { expect(i18n.lang).toBe("ru"); });

  it("translates a line and gives its English back", () => {
    const shown = i18n.t("Settings");
    expect(shown).toBe(cat.Settings);
    expect(i18n.english(shown)).toBe("Settings");
  });

  it("picks Russian plural forms", () => {
    const [key, forms] = Object.entries(cat).find(([k, v]) => typeof v === "object" && k.includes("{n}") && v.few && v.many) as [string, Record<string, string>];
    const fill = (s: string, n: number) => s.replace("{n}", String(n));
    expect(i18n.tn(1, "one", key)).toBe(fill(forms.one, 1));
    expect(i18n.tn(3, "one", key)).toBe(fill(forms.few, 3));
    expect(i18n.tn(7, "one", key)).toBe(fill(forms.many, 7));
  });

  it("matches backend messages by pattern, alone and inside a longer message", () => {
    const withNames = BACKEND.filter((k) => /\{\w+\}/.test(k) && typeof cat[k] === "string" && /[.!?]$/.test(k));
    expect(withNames.length).toBeGreaterThan(0);
    for (const key of withNames.slice(0, 40)) {
      const msg = key.replace(/\{(\w+)\}/g, "X");
      const got = i18n.tb(msg);
      // a more specific pattern listed earlier may win; either way the message is no longer English
      expect(got, key).not.toBe(msg);
    }
    const [a, b] = withNames;
    const joined = i18n.tb(`${fillX(a)} ${fillX(b)}`);
    expect(joined).toContain(fillX(cat[a] as string));
  });

  it("gives every backend message its own pattern, wherever a more general one is in the list", () => {
    const shape = (key: string) => key.replace(/\{\w+\}/g, "{}");
    const lost = BACKEND.filter((key, i) => {
      if (!/\{\w+\}/.test(key) || typeof cat[key] !== "string" || BACKEND.findIndex((k) => shape(k) === shape(key)) !== i) return false;
      const values = new Map<string, string>();
      const fill = (s: string) => s.replace(/\{(\w+)\}/g, (_, name: string) => {
        if (!values.has(name)) values.set(name, `Zq${values.size}`);
        return values.get(name)!;
      });
      return i18n.tb(fill(key)) !== fill(cat[key] as string);
    });
    expect(lost).toEqual([]);
  });

  it("translates the message that says why, one of several sentences too", () => {
    const fill = (key: string, values: Record<string, string>) => (cat[key] as string).replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const outer = "Couldn't move {mod}: {error}", why = "Windows wouldn't let gachamod rename {folder}. Close any program or File Explorer window using it, then try again";
    const error = fill(why, { folder: "Beach" });
    const failed = `Couldn't move Beach: ${why.replace("{folder}", "Beach")}`;
    expect(i18n.tb(failed)).toBe(fill(outer, { mod: "Beach", error }));
    // a note after it stays a sentence of its own
    expect(i18n.tb(`${failed}. Installed Foo`)).toBe(`${fill(outer, { mod: "Beach", error })}. ${fill("Installed {name}", { name: "Foo" })}`);
    // the full stop between two sentences is no part of a name at the end of the first
    expect(i18n.tb("Installed Foo. Installed Bar.")).toBe(`${fill("Installed {name}", { name: "Foo" })}. ${fill("Installed {name}", { name: "Bar" })}.`);
    // Windows' own words stay as they are
    expect(i18n.tb("Couldn't move Beach: Access is denied. (os error 5)")).toBe(fill(outer, { mod: "Beach", error: "Access is denied. (os error 5)" }));
  });

  it("translates a message and the one inside it, whatever that one starts with", () => {
    const show = (key: string, values: Record<string, string>) => (cat[key] as string).replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const say = (key: string, values: Record<string, string>) => key.replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const gone = "{mod}'s folder is gone. Rescan to refresh the list", full = "The drive is full. Free some space, then try again";
    const lost = "{path} isn't there anymore. It may have been moved or deleted", silent = "{site} is there, but the server with this file didn't answer. Press Retry in a few minutes, and the download goes on from where it stopped";
    // every message with another one in it, around ones that start with a name, are one sentence, and more than one
    const inside: Array<[string, Record<string, string>]> = [[gone, { mod: "Bunny" }], [lost, { path: "D:\\Mods" }], [silent, { site: "GameBanana" }], ["{mod} has no toggles", { mod: "Bunny" }], ["Cancelled", {}], [full, {}]];
    const shape = (k: string) => k.replace(/\{\w+\}/g, "{}");
    const outer = BACKEND.filter((k, i) => /\{(?:e|err|error|message|reason)\}[^{]*$/.test(k) && typeof cat[k] === "string" && BACKEND.findIndex((x) => shape(x) === shape(k)) === i);
    expect(outer.length).toBeGreaterThan(70);
    const wrong = outer.flatMap((key) => inside.flatMap(([k, v]) => {
      const names = [...key.matchAll(/\{(\w+)\}/g)].map((m) => m[1]!);
      const values = (why: string) => Object.fromEntries(names.map((name, i) => [name, /^(?:e|err|error|message|reason)$/.test(name) ? why : `Zq${i}`]));
      const got = i18n.tb(say(key, values(say(k, v)))), want = show(key, values(show(k, v)));
      return got === want ? [] : [`${key} + ${k}\n  ${got}\n  ${want}`];
    }));
    expect(wrong).toEqual([]);
    // one in another in another, with a name that has a colon in it
    const move = "Couldn't move {mod}: {error}", bring = "Couldn't import {name}: {e}";
    expect(i18n.tb(`Couldn't import Bunny: Couldn't move Re: Zero: ${full}`)).toBe(show(bring, { name: "Bunny", e: show(move, { mod: "Re: Zero", error: show(full, {}) }) }));
    // what Windows said, or a path, in brackets after it
    expect(i18n.tb(`Couldn't move Bunny: ${say(gone, { mod: "Bunny" })} (D:\\Mods)`)).toBe(`${show(move, { mod: "Bunny", error: `${show(gone, { mod: "Bunny" })} (D:\\Mods)` })}`);
    // Windows' own words stay as they are, "(os error 5)" with them
    expect(i18n.tb("Couldn't write the file (Access is denied. (os error 5))")).toBe(show("Couldn't write the file ({e})", { e: "Access is denied. (os error 5)" }));
  });

  it("leaves a name somebody gave alone, also one that is a line of the app or a game", () => {
    const show = (key: string, values: Record<string, string>) => (cat[key] as string).replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const lines: Array<[string, Record<string, string>]> = [
      ["Switched to {profile}.", { profile: "Home" }], ["Installed {name} for {character}", { name: "Settings", character: "Character" }],
      ["{mod}'s folder is gone. Rescan to refresh the list", { mod: "Downloads" }], ["Couldn't make the profile {profile}: {e}", { profile: "Genshin Impact", e: "x" }],
      ["Windows wouldn't let gachamod rename {folder}. Close any program or File Explorer window using it, then try again", { folder: "Mods" }],
      // keys have names of their own too
      ["{key} already moves up. Pick another key", { key: "Home" }], ["{label} also shows the key list", { label: "Delete" }],
      // a list is only where the backend writes one
      ["Installed {name}", { name: "Hat, Coat, and Boots" }],
    ];
    for (const [key, values] of lines) expect(i18n.tb(key.replace(/\{(\w+)\}/g, (_, name: string) => values[name]!))).toBe(show(key, values));
  });

  it("translates the app's own words and the games' names inside a message", () => {
    const show = (key: string, values: Record<string, string>) => (cat[key] as string).replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const word = (s: string) => { expect(cat[s], s).toBeTypeOf("string"); expect(cat[s], s).not.toBe(s); return cat[s] as string; };
    expect(i18n.tb("GitHub is limiting requests from this PC for a while. Try again in an hour")).toBe(show("{site} is limiting requests from this PC for a while. Try again in {wait}", { site: "GitHub", wait: word("an hour") }));
    expect(i18n.tb("The game isn't running")).toBe(show("{game} isn't running", { game: word("The game") }));
    expect(i18n.tb("Medal takes a screenshot on F9 now")).toBe(show("Medal {does} on {to} now", { does: word("takes a screenshot"), to: "F9" }));
    expect(i18n.tb("Nothing new to bring in from Another mod manager")).toBe(show("Nothing new to bring in from {manager}", { manager: word("Another mod manager") }));
    // where the backend knows no name
    expect(i18n.tb("Unpacking the mod")).toBe(show("Unpacking {name}", { name: word("the mod") }));
  });

  it("knows the messages that reached players in English", () => {
    const show = (key: string, values: Record<string, string> = {}) => (cat[key] as string | undefined)?.replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const said: Array<[string, string | undefined]> = [
      ["That fixer isn't downloaded any more", show("That fixer isn't downloaded any more")],
      ["Enka.Network is limiting requests from this PC for a while. Try again in a minute", show("{site} is limiting requests from this PC for a while. Try again in {wait}", { site: "Enka.Network", wait: show("a minute")! })],
      ["Medal has push to talk on F9 now", show("Medal {does} on {to} now", { does: show("has push to talk")!, to: "F9" })],
      ["Left 1 link in IMM's folder: it points outside IMM's store, so that mod still loads from there", show("Left 1 link in IMM's folder: it points outside IMM's store, so that mod still loads from there")],
      ["Left 3 links in IMM's folder: they point outside IMM's store, so those mods still load from there", show("Left {n} links in IMM's folder: they point outside IMM's store, so those mods still load from there", { n: "3" })],
      ["F6 also changes Bow. F6 also opens gachamod's menu", `${show("{label} also changes {mod}", { label: "F6", mod: "Bow" })}. ${show("{label} also opens gachamod's menu", { label: "F6" })}`],
      ["The archive is damaged or incomplete. Download it again (a file is bigger than the archive says)", `${show("The archive is damaged or incomplete. Download it again")} (${show("a file is bigger than the archive says")})`],
      ["Windows couldn't make the shortcut on the desktop (it stopped partway)", show("Windows couldn't make the shortcut on the desktop ({e})", { e: show("it stopped partway")! })],
      ["Couldn't unpack the installer: the installer inside setup is cut short", show("Couldn't unpack the installer: {error}", { error: show("the installer inside setup is cut short")! })],
      ["There isn't enough free space on the drive. Free some space, then try again (needs 1.2 GB, 300 MB free)",
        `${show("There isn't enough free space on the drive. Free some space, then try again")} (${show("needs {size}, {free} free", { size: "1.2 GB", free: "300 MB" })})`],

      ["Genshin Impact pre-launch command: a.bat", show("{game} pre-launch command: {command}", { game: "Genshin Impact", command: "a.bat" })],
      ["Icon of Home: D:\\a.png", show("Icon of {profile}: {path}", { profile: "Home", path: "D:\\a.png" })],
    ];
    expect(said.map(([message]) => i18n.tb(message))).toEqual(said.map(([, want]) => want));
  });

  it("joins the backend's lists the way the language does", () => {
    const fill = (key: string, values: Record<string, string>) => (cat[key] as string).replace(/\{(\w+)\}/g, (_, name: string) => values[name]!);
    const needs = "{ini} needs {n} files that aren't in the mod folder: {files}. Those parts can look wrong in game", ran = "{sections} in {ini} have no key line, so they do nothing";
    expect(i18n.tb("a.ini needs 3 files that aren't in the mod folder: a.dds, b.dds, and c.dds. Those parts can look wrong in game")).toBe(fill(needs, { ini: "a.ini", n: "3", files: "a.dds, b.dds и c.dds" }));
    expect(i18n.tb("a.ini needs 5 files that aren't in the mod folder: a.dds, b.dds, and 3 more. Those parts can look wrong in game")).toBe(fill(needs, { ini: "a.ini", n: "5", files: `a.dds, b.dds и ${(cat["{n} more"] as Record<string, string>).few!.replace("{n}", "3")}` }));
    expect(i18n.tb("[KeyA] and [KeyB] in a.ini have no key line, so they do nothing")).toBe(fill(ran, { ini: "a.ini", sections: "[KeyA] и [KeyB]" }));
    // two names or one name with the word in it: nobody can tell
    expect(i18n.tb("Installed Black and White")).toBe(fill("Installed {name}", { name: "Black and White" }));
  });

  it("leaves unknown text alone", () => {
    expect(i18n.tb("Something no pattern knows about 12345")).toBe("Something no pattern knows about 12345");
  });
});
