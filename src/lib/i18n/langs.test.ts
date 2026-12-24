// Which language a PC's own setting picks, and how sentences join in the languages that end them with 。
import { describe, expect, it, vi } from "vitest";

const load = async (languages: string[], saved: string | null = null) => {
  vi.stubGlobal("localStorage", { getItem: () => saved, setItem: () => {} });
  vi.stubGlobal("navigator", { languages, language: languages[0] });
  vi.resetModules();
  return import("./index");
};

describe("the language Windows uses", () => {
  it.each([
    ["zh-TW", "zh-TW"], ["zh-HK", "zh-TW"], ["zh-Hant-MO", "zh-TW"], ["zh-CN", "zh-CN"], ["zh-Hans-SG", "zh-CN"], ["zh", "zh-CN"],
    ["ja-JP", "ja"], ["ja", "ja"], ["ko-KR", "ko"], ["es-MX", "es"], ["pt-PT", "pt-BR"], ["ru-RU", "ru"], ["en-GB", "en"], ["de-DE", "en"],
  ])("%s opens gachamod in %s", async (tag, want) => { expect((await load([tag])).systemLang()).toBe(want); });

  it("goes down the list to one gachamod has", async () => { expect((await load(["fr-FR", "ko-KR"])).systemLang()).toBe("ko"); });
});

describe("sentences", () => {
  it.each([["ja", "AB", "A。B。"], ["zh-TW", "AB", "A。B。"], ["ko", "A B", "A. B."], ["en", "A B", "A. B."]])("join in %s", async (lang, joined, stopped) => {
    const i18n = await load(["en"], lang);
    expect(i18n.lang).toBe(lang);
    expect(i18n.sentences(["A", "B"])).toBe(joined);
    expect(i18n.stops(["A", "B"], true)).toBe(stopped);
  });
});
