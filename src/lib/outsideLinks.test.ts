import { afterEach, describe, expect, it, vi } from "vitest";
import { fileUrl } from "./api";
import { isPairingLink, pairingMember } from "./remoteInstall";

describe("fileUrl", () => {
  afterEach(() => { vi.unstubAllGlobals(); });
  it("never shows a picture on another computer that a mod's own details name", () => {
    vi.stubGlobal("window", { __TAURI_INTERNALS__: { convertFileSrc: (p: string) => `http://asset.localhost/${encodeURIComponent(p)}` } });
    for (const far of ["http://asset.localhost/%5C%5C203.0.113.5%5Cs%5Ca.png", "http://asset.localhost///203.0.113.5/s/a.png",
      "asset://localhost/%5C%5C203.0.113.5%5Cs%5Ca.png", "http://asset.localhost/%zz"]) expect(fileUrl(far)).toBeUndefined();
    for (const ok of ["https://images.gamebanana.com/img/ss/mods/a.jpg", "http://asset.localhost/C%3A%5CPics%5Ca.png", "data:image/png;base64,AA"]) expect(fileUrl(ok)).toBe(ok);
    // the player's own Mods folder can be on a NAS: paths gachamod lists still show
    expect(fileUrl("\\\\nas\\mods\\a.png")).toContain("asset.localhost");
  });
});

describe("pairing links", () => {
  it("name the member the question asks about", () => {
    for (const u of ["gachamod://rdl/1234567/abc", "gachamod:rdl/1234567/abc", "gachamod:rdl%2F1234567%2Fabc"]) {
      expect(isPairingLink(u)).toBe(true);
      expect(pairingMember(u)).toBe("1234567");
    }
  });
});
