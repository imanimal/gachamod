import { describe, expect, it } from "vitest";
import { parseAbout } from "../../lib/gamebanana";
import { useWords } from "./About";

const ASK = ["Redistribute this Mod on other sites", "Modify this Mod and distribute the modified Mod on GameBanana", "Modify this Mod and distribute the modified Mod on another site",
  "Use parts of this Mod in another Mod and distribute the Mod on GameBanana", "Use parts of this Mod in another Mod and distribute the Mod on another site", "Use this Mod or components of this Mod in adult/NSFW content"];

describe("what a mod's page says beyond the mod", () => {
  it("reads the licence, the credits and the rest, and nothing of a page without them", () => {
    const o = {
      _sLicense: `<a rel="license" href="http://creativecommons.org/licenses/by-nc-nd/4.0/"><img alt="Creative Commons License" src="https://x/88x31.png" /></a><br />This work is licensed under a <a href="http://creativecommons.org/licenses/by-nc-nd/4.0/">Creative Commons</a>.`,
      _aLicenseChecklist: { yes: ["Download and install this Mod"], ask: ASK, no: ["Use this Mod or components of this Mod commercially"] },
      _aCredits: [{ _sGroupName: "Modder", _aAuthors: [{ _idRow: 5, _sName: "Ann", _sRole: "Modeler" }] }, { _sGroupName: "Thanks", _aAuthors: [{ _sName: "Bo" }, { _sName: "" }] }, { _sGroupName: "Empty", _aAuthors: [] }],
      _bIsPorted: true, _aEmbeddedMedia: ["https://www.youtube.com/watch?v=GNXkXtfxvh8", "https://www.youtube.com/watch?v=S5iVoR3A9pI", "https://imgur.com/7bJv4yX", "javascript:alert(1)"],
      _sText: `<iframe src="https://www.youtube.com/embed/S5iVoR3A9pI"></iframe>`, _sFeedbackInstructions: "<b>Say it in the comments</b>", _sDevNotes: "Bones by hand",
    };
    const a = parseAbout(o);
    expect(a.licence).toEqual({ text: "CC BY-NC-ND 4.0", url: "https://creativecommons.org/licenses/by-nc-nd/4.0/" });
    expect(a.credits).toEqual([{ group: "Modder", people: [{ id: 5, name: "Ann", role: "Modeler" }] }, { group: "Thanks", people: [{ id: null, name: "Bo", role: null }] }]);
    // the video that the description has already isn't there twice, and only web links come through
    expect(a.media).toBe(`<iframe src="https://www.youtube.com/watch?v=GNXkXtfxvh8"></iframe> <p><a href="https://imgur.com/7bJv4yX">imgur.com</a></p>`);
    expect([a.ported, a.feedback, a.devNotes]).toEqual([true, "<b>Say it in the comments</b>", "Bones by hand"]);
    expect(parseAbout({ _sLicense: "GPL-3.0-only" }).licence).toEqual({ text: "GPL-3.0-only", url: null });
    expect(parseAbout({})).toEqual({ credits: [], licence: null, uses: { yes: [], ask: [], no: [] }, media: "", ported: false, feedback: "", devNotes: "" });
  });

  it("says the uses in few words, two of a kind as one", () => {
    expect(useWords(ASK)).toEqual(["share it on other sites", "share a changed version", "use parts of it in another mod", "use it in something for adults"]);
    expect(useWords([ASK[1]!, ASK[4]!, "Use this Mod or components of this Mod commercially"])).toEqual(["share a changed version on GameBanana", "use parts of it in a mod on other sites", "earn money with it"]);
    expect(useWords(["Print it on a mug"])).toEqual(["Print it on a mug"]);
  });
});
