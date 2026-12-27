import { describe, expect, it } from "vitest";
import { languageOf, latinOf } from "./languageOf";

describe("the language of a text", () => {
  it("goes by its letters", () => {
    for (const [text, is] of [
      ["打开 / 关闭自由视角", "zh-Hans"], ["反虚化+自由视角FreeCamDither", "zh-Hans"], ["漂泊者替换海基 | Male Rover over Hugin", "zh-Hans"], ["開啟 / 關閉外套", "zh-Hant"], ["切换", "zh-Hans"],
      ["ジャケットの切り替え", "ja"], ["帽子の表示", "ja"], ["재킷 켜기/끄기", "ko"], ["Переключить куртку", "ru"], ["Перемкнути її куртку", "uk"], ["เปิด/ปิดหมวก", "th"],
      ["F9: Toggle jacket", "latin"], ["Munin Café Knit", "latin"], ["F9 / F10", "latin"], ["", null], ["123 + 4", null], ["★☆♡", null],
    ] as const) expect(languageOf(text), text).toBe(is);
  });
  it("knows characters alone as Japanese on a Japanese page", () => { expect(languageOf("帽子", true)).toBe("ja"); expect(languageOf("Hat", true)).toBe("latin"); });
  it("tells the languages in Latin letters apart by their little words", () => {
    for (const [text, is] of [
      ["This mod changes the outfit of Munin. You can toggle the hat with F6 and it works with other mods.", "en"],
      ["Este mod cambia el traje de Munin. Puedes quitar el sombrero con F6 y funciona con los otros mods que tengas.", "es"],
      ["Este mod muda a roupa da Munin. Você pode tirar o chapéu com F6 e não precisa de mais nada para usar.", "pt"],
      ["Ce mod change la tenue de Munin. Vous pouvez enlever le chapeau avec F6 et il est compatible avec les autres.", "fr"],
      ["Diese Mod ändert das Outfit von Munin. Mit F6 wird der Hut ausgeblendet, und sie ist mit den anderen kompatibel.", "de"],
      ["Mod ini mengubah pakaian Munin. Anda bisa melepas topi dengan F6 dan tidak ada masalah untuk mod yang lain.", "id"],
    ] as const) expect(latinOf(text), text).toBe(is);
  });
  it("says nothing about a list of names or keys", () => {
    for (const text of ["Munin, Hugin, Cinderella, Gratia, Firtho, Tinsley, Rex, Feys, Susan", "F6 hat F7 jacket F8 shoes F9 hair F10 socks", "Toggle jacket"]) expect(latinOf(text), text).toBeNull();
  });
});
