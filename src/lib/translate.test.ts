import { describe, expect, it } from "vitest";
import { pageLanguage, plainer, tidy } from "./translate";

describe("words of modding", () => {
  it("are put more plainly for the translator", () => {
    expect(plainer("打开 / 关闭“去虚化”（默认是开的）", "zh-Hans")).toBe("打开 / 关闭“去除淡出效果”（默认已启用）");
    expect(plainer("开关锁定视角", "zh-Hans")).toBe("打开或关闭锁定摄像机");
    expect(plainer("外套开关", "zh-Hans")).toBe("外套开关");
    expect(plainer("有封号的风险，反作弊系统", "zh-Hans")).toBe("有被封禁账号的风险，反作弊系统");
    expect(plainer("封号", "ja")).toBe("封号");
  });
  it("keep a label a label", () => {
    expect(tidy("切换外套", "Switching coats.")).toBe("Switching coats");
    expect(tidy("已修复。", "Fixed.")).toBe("Fixed.");
    expect(tidy("等等", "And so on...")).toBe("And so on...");
    expect(tidy("修复了与其他模组的冲突", "Fixing conflicts with other modules")).toBe("Fixing conflicts with other mods");
    expect(tidy("模块", "The module")).toBe("The module");
  });
});

describe("a page", () => {
  const zh = "切换外套\n显示或隐藏帽子，按键可以在设置里修改\n安装前请先删除旧版本", en = "Toggle the jacket\nShow or hide the hat, and you can change the keys in the settings\nRemove the old version before you install this";
  it("in another language is translated", () => { expect(pageLanguage(`FreeCam\n${zh}`, false)).toMatchObject({ from: "zh-Hans", both: false }); });
  it("with the same in English is left as it is", () => { expect(pageLanguage(`${en}\n${zh}`, false)).toMatchObject({ from: "zh-Hans", both: true }); });
  it("with a word of English is still translated", () => { expect(pageLanguage(`Only for the global version of the game, and it is not for the beta.\n${zh}\n${zh}\n${zh}`, false).both).toBe(false); });
  it("in English only has nothing to translate", () => { expect(pageLanguage(en, false)).toMatchObject({ from: null, both: false }); });
});
